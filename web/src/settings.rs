//! The card "Einstellungen": the network the station is in, the Spoolman address, and
//! 2-point scale calibration, all kept in flash. The network itself is set over USB with Improv.

use std::cell::Cell;

use js_sys::{JSON, Object, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlButtonElement;

use crate::form::{on_click, on_input, set_value, value};
use crate::{el, fetch_json, get, i18n, num, post_json, set_text, text};

thread_local! {
    /// The address field was edited and not saved yet, so the status leaves it alone.
    static DIRTY: Cell<bool> = const { Cell::new(false) };
    /// The Spoolman block was opened or closed to match the first status.
    static FOLDED: Cell<bool> = const { Cell::new(false) };
    /// Sequence number of the last calibration result before our request.
    static CAL_FROM: Cell<Option<f64>> = const { Cell::new(None) };
}

pub fn start() {
    on_input("s_spoolman", || DIRTY.set(true));
    on_click("s_save", || spawn_local(save()));
    on_click("s_calibrate", || spawn_local(calibrate()));
    on_click("s_cal_reset", || spawn_local(reset_calibration()));
}

pub fn tick(s: &JsValue) {
    let settings = get(s, "settings");
    set_text(
        "s_ssid",
        &match text(&settings, "ssid") {
            Some(ssid) => ssid,
            None => i18n::pick(i18n::NONE_WORD).into(),
        },
    );
    set_text("s_ip", &text(s, "ip").unwrap_or_else(|| "–".into()));
    let version = text(s, "version");
    set_text("s_version", version.as_deref().unwrap_or("–"));
    // Below the page without the commit, which the settings show
    if let Some(release) = version.as_deref().and_then(|v| v.split('+').next()) {
        set_text("a_version", &format!("Filagram {release}"));
    }
    set_text("s_uptime", &duration(num(s, "uptime_s").unwrap_or(0.0)));
    if !DIRTY.get() {
        set_value("s_spoolman", &text(&settings, "spoolman").unwrap_or_default());
    }
    // Open only for a station that uses Spoolman; after that it is the user's to fold
    if !FOLDED.replace(true) {
        let used = text(&settings, "spoolman").is_some_and(|a| !a.is_empty());
        el("s_smbox").unchecked_into::<web_sys::HtmlDetailsElement>().set_open(used);
    }
    if let Some(cpg) = num(&settings, "counts_per_gram") {
        let calibrated = get(&settings, "calibrated").as_bool() == Some(true);
        let tag = if calibrated { i18n::pick(i18n::CAL_TAG_CAL) } else { i18n::pick(i18n::CAL_TAG_DEF) };
        set_text("s_cal_info", &format!("{cpg:.1} counts/g ({tag})"));
        el("s_cal_reset").set_hidden(!calibrated);
    }

    let last = get(s, "last_calibrate");
    if let Some(from) = CAL_FROM.get()
        && let Some(seq) = num(&last, "seq")
        && seq > from
    {
        let result = text(&last, "result");
        set_text("s_cal_note", &cal_note(result.as_deref(), num(&last, "counts_per_gram")));
        if result.as_deref() != Some("pending") {
            CAL_FROM.set(None);
        }
    }
    cal_button().set_disabled(CAL_FROM.get().is_some() || get(s, "scale_ready").as_bool() != Some(true));
}

/// The station restarted, so an open calibration gets no answer any more.
pub fn forget_requests() {
    if CAL_FROM.take().is_some() {
        set_text("s_cal_note", i18n::pick(i18n::RESTARTED));
    }
}

/// A time in the largest unit that still says something.
fn duration(seconds: f64) -> String {
    let minutes = (seconds / 60.0).floor();
    if minutes < 60.0 {
        format!("{minutes} min")
    } else if minutes < 48.0 * 60.0 {
        format!("{} h", (minutes / 60.0).floor())
    } else {
        i18n::fmt1(i18n::DAYS, &format!("{}", (minutes / 1440.0).floor()))
    }
}

async fn save() {
    let data = Object::new();
    let _ = Reflect::set(&data, &"spoolman".into(), &value("s_spoolman").trim().into());
    let Ok(body) = JSON::stringify(&data) else { return };
    set_text("s_note", i18n::pick(i18n::SAVING));
    match post_json("/api/settings", &String::from(body)).await {
        Ok(_) => {
            DIRTY.set(false);
            set_text("s_note", i18n::pick(i18n::SAVED));
        }
        Err(e) if e.as_string().as_deref() == Some("HTTP error") => set_text("s_note", i18n::pick(i18n::BAD_ADDR)),
        Err(_) => set_text("s_note", i18n::pick(i18n::NO_CONNECTION)),
    }
}

async fn calibrate() {
    let raw = value("s_cal_grams").trim().replace(',', ".");
    let Some(grams) = raw.parse::<f64>().ok().filter(|v| v.is_finite() && (50.0..=5000.0).contains(v)) else {
        set_text("s_cal_note", i18n::pick(i18n::CAL_RANGE_ERR));
        return;
    };
    let window = web_sys::window().unwrap();
    let question = i18n::fmt1(i18n::CAL_CONFIRM, &format!("{grams:.0}"));
    if !window.confirm_with_message(&question).unwrap_or(false) {
        return;
    }
    let data = Object::new();
    let _ = Reflect::set(&data, &"grams".into(), &grams.into());
    let Ok(body) = JSON::stringify(&data) else { return };
    CAL_FROM.set(Some(crate::ASKING));
    cal_button().set_disabled(true);
    set_text("s_cal_note", i18n::pick(i18n::CAL_BUSY));
    let request = async {
        let s = fetch_json("/api/status", "GET").await?;
        CAL_FROM.set(Some(num(&get(&s, "last_calibrate"), "seq").unwrap_or(0.0)));
        post_json("/api/calibrate", &String::from(body)).await
    };
    if request.await.is_err() {
        set_text("s_cal_note", i18n::pick(i18n::NO_CONNECTION));
        CAL_FROM.set(None);
    }
}

async fn reset_calibration() {
    let window = web_sys::window().unwrap();
    if !window.confirm_with_message(i18n::pick(i18n::CAL_RESET_Q)).unwrap_or(false) {
        return;
    }
    set_text("s_cal_note", i18n::pick(i18n::CAL_RESET_BUSY));
    match post_json("/api/calibrate/reset", "{}").await {
        Ok(_) => set_text("s_cal_note", i18n::pick(i18n::CAL_RESET_OK)),
        Err(_) => set_text("s_cal_note", i18n::pick(i18n::NO_CONNECTION)),
    }
}

fn cal_note(result: Option<&str>, cpg: Option<f64>) -> String {
    match result {
        Some("calibrated") => match cpg {
            Some(c) => i18n::fmt1(i18n::CAL_OK_FMT, &format!("{c:.1}")),
            None => i18n::pick(i18n::CAL_OK).into(),
        },
        Some("pending") => i18n::pick(i18n::CAL_BUSY).into(),
        Some("too_light") => i18n::pick(i18n::CAL_TOO_LIGHT).into(),
        Some("no_load") => i18n::pick(i18n::CAL_NO_LOAD).into(),
        Some("unsteady") => i18n::pick(i18n::W_UNSTEADY).into(),
        Some("read_failed") => i18n::pick(i18n::CAL_READ_ERR).into(),
        Some("flash_failed") => i18n::pick(i18n::CAL_FLASH_ERR).into(),
        Some(other) => i18n::fmt1(i18n::CAL_OTHER, other),
        None => String::new(),
    }
}

fn cal_button() -> HtmlButtonElement {
    el("s_calibrate").unchecked_into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        i18n::set_lang(i18n::Lang::De);
        assert_eq!(duration(59.0), "0 min");
        assert_eq!(duration(3599.0), "59 min");
        assert_eq!(duration(3600.0), "1 h");
        assert_eq!(duration(172_799.0), "47 h");
        assert_eq!(duration(741_939.0), "8 Tage");
    }
}
