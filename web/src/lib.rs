//! Live page of the station: polls `/api/status` once a second and shows weight, spool and
//! filament; "Nullpunkt setzen" posts to `/api/tare`, "Gewicht speichern" to `/api/write`,
//! which writes the tag and, with Spoolman set up, sends the weight there too. The form
//! "Tag beschreiben" (module `form`) writes a whole tag through `/api/tag`.
//!
//! The markup and styles are in `index.html`; `cargo xtask web` builds this crate for
//! WebAssembly and puts it next to the page in `firmware/web/`.

mod form;
mod i18n;
mod pick;
mod settings;
mod update;

use std::cell::{Cell, RefCell};
use std::fmt::Write as _;

use js_sys::{Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{AbortController, HtmlButtonElement, HtmlElement, RequestCache, RequestInit, Response};

const POLL_MS: i32 = 1000;
/// The shown weight changes only once the reading is this far from it.
const HYSTERESIS_G: f64 = 0.7;
/// Maximum spread in grams accepted as steady for writing to a tag.
const WRITE_STEADY_G: f64 = 2.0;
/// This far below zero the zero itself is wrong, taken with something on the plate.
const BELOW_ZERO_G: f64 = -20.0;
/// The station answers within a fraction of a second; one switched off never does.
const REQUEST_TIMEOUT_MS: i32 = 4000;
/// Without an answer for this long the values on the page count as old.
const OFFLINE_AFTER_MS: f64 = 3500.0;
/// Set while a request is on its way, instead of the number of the last result before it.
/// No result is above it, so none is taken for the answer.
pub(crate) const ASKING: f64 = f64::INFINITY;
const FAST_WRITE_KEY: &str = "spoolstation_fastwrite";

thread_local! {
    /// Browser time of the last answer to a status request.
    static LAST_OK: Cell<Option<f64>> = const { Cell::new(None) };
    /// Uptime in the last status; a lower one means that the station restarted.
    static LAST_UPTIME: Cell<Option<f64>> = const { Cell::new(None) };
    /// Whole grams on display.
    static SHOWN: Cell<Option<f64>> = const { Cell::new(None) };
    /// Uptime when the zero was requested; a zero taken at or after it answers the request.
    static TARE_FROM: Cell<Option<f64>> = const { Cell::new(None) };
    /// Number of the last write result before the request; a higher one answers it.
    static WRITE_FROM: Cell<Option<f64>> = const { Cell::new(None) };
    /// Filament on display, offered for writing; `None` while it cannot be written.
    static WRITABLE: Cell<Option<f64>> = const { Cell::new(None) };
    /// Spoolman is set up and a tag lies on the scale, so a weight can go there.
    static SPOOLMAN_READY: Cell<bool> = const { Cell::new(false) };
    /// Number of the write whose Spoolman result is still to come.
    static MEASURE_FOR: Cell<Option<f64>> = const { Cell::new(None) };
    /// The tag the notes under the save button belong to.
    static NOTES_FOR: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The last tag write seen, so the notes go once the tag is written anew.
    static PROGRAM_SEEN: Cell<Option<f64>> = const { Cell::new(None) };
    /// A tag without spool data whose form was opened once already.
    static BLANK_OPENED: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[wasm_bindgen(start)]
pub fn start() {
    i18n::init(|| {
        form::on_lang_change();
    });
    let tare = Closure::<dyn FnMut()>::new(|| spawn_local(tare()));
    button().set_onclick(Some(tare.as_ref().unchecked_ref()));
    tare.forget();
    let write = Closure::<dyn FnMut()>::new(|| spawn_local(write()));
    write_button().set_onclick(Some(write.as_ref().unchecked_ref()));
    write.forget();
    form::on_click("gotag", || form::open_card(true));
    init_fast_write();
    form::start();
    settings::start();
    update::start();
    spawn_local(async {
        loop {
            let answered = tick().await.is_ok();
            let now = js_sys::Date::now();
            if answered {
                LAST_OK.set(Some(now));
            } else if LAST_OK.get().is_none_or(|at| now - at > OFFLINE_AFTER_MS) {
                show_offline();
            }
            sleep(POLL_MS).await;
        }
    });
}

/// Without the station the values on the page are old and its buttons do nothing.
fn show_offline() {
    body().set_class_name("offline");
    show_state("err", "Offline");
    set_text("scalenote", i18n::pick(i18n::NO_CONNECTION));
    for id in ["tare", "write", "f_link", "f_weigh", "f_fromscale", "f_write", "s_calibrate"] {
        el(id).unchecked_into::<HtmlButtonElement>().set_disabled(true);
    }
}

/// The state of the station in the header, with a dot of class `dot`.
fn show_state(dot: &str, state: &str) {
    el("foot").set_inner_html(&format!(r#"<span class="dot {dot}"></span>{state}"#));
}

/// After a restart the station counts its results from zero again, so requests still open
/// get no answer any more.
fn forget_requests() {
    if TARE_FROM.take().is_some() {
        set_text("tarenote", i18n::pick(i18n::RESTARTED));
    }
    if WRITE_FROM.take().is_some() || MEASURE_FOR.take().is_some() {
        set_text("writenote", i18n::pick(i18n::RESTARTED));
        set_text("spoolmannote", "");
    }
    form::forget_requests();
    settings::forget_requests();
}

async fn tick() -> Result<(), JsValue> {
    let s = fetch_json("/api/status", "GET").await?;
    body().set_class_name("");
    let uptime = num(&s, "uptime_s");
    if let Some((now, before)) = uptime.zip(LAST_UPTIME.replace(uptime))
        && now < before
    {
        forget_requests();
    }
    let scale_ready = get(&s, "scale_ready").as_bool() == Some(true);
    let nfc_ready = get(&s, "nfc_ready").as_bool() == Some(true);
    if scale_ready && nfc_ready {
        show_state("ok", i18n::pick(i18n::STATE_READY));
    } else {
        show_state("err", i18n::pick(i18n::STATE_ERROR));
    }
    let weight = num(&s, "weight_g");
    let w = steady(weight);
    set_text("weight", &grams(w));
    let settled = get(&s, "settled").as_bool() == Some(true);
    set_text(
        "scalenote",
        match weight {
            _ if !scale_ready => i18n::pick(i18n::SCALE_MISSING),
            Some(w) if settled && w < BELOW_ZERO_G => i18n::pick(i18n::BELOW_ZERO),
            _ => "",
        },
    );
    el("spread").set_inner_html(&match (weight, num(&s, "spread_g")) {
        (Some(_), Some(spread)) if settled => {
            format!(r#"<span class="dot ok"></span>{}"#, i18n::fmt1(i18n::SPREAD_STEADY, &format!("{spread:.1}")))
        }
        (Some(_), Some(spread)) if spread <= WRITE_STEADY_G => {
            format!(r#"<span class="dot wait"></span>{}"#, i18n::fmt1(i18n::SPREAD_SETTLING, &format!("{spread:.1}")))
        }
        (Some(_), Some(spread)) => {
            format!(r#"<span class="dot wait"></span>{}"#, i18n::fmt1(i18n::SPREAD_MOVING, &format!("{spread:.1}")))
        }
        _ => String::new(),
    });

    let tag = text(&s, "tag_uid");
    // Notes from saving belong to one tag and to what it held then
    let program_seq = num(&get(&s, "last_program"), "seq");
    let rewritten = PROGRAM_SEEN.replace(program_seq).is_some_and(|seen| program_seq != Some(seen));
    if rewritten || NOTES_FOR.with_borrow(|t| t != &tag) {
        NOTES_FOR.set(tag.clone());
        if TARE_FROM.get().is_none() {
            set_text("tarenote", "");
        }
        if WRITE_FROM.get().is_none() && MEASURE_FOR.get().is_none() {
            set_text("writenote", "");
            set_text("spoolmannote", "");
        }
    }
    let sm = get(&s, "spoolman");
    // Spoolman's empty spool weight for a linked spool; it wins over the tag's
    let sm_empty = match text(&sm, "lookup").as_deref() {
        Some("linked") => num(&sm, "empty_g"),
        _ => None,
    };
    let mut rows = row(
        i18n::pick(i18n::ROW_TAG),
        Some(tag.as_deref().map(esc).unwrap_or_else(|| i18n::pick(i18n::NO_TAG_VAL).into())),
    );
    let p = get(&s, "spool");
    if p.is_object() {
        let raw_color = text(&p, "color");
        show_swatch(raw_color.as_deref().and_then(valid_hex_color))?;
        let color = raw_color
            .as_deref()
            .map(|c| format!(r#"<span class="swatch" style="background:{}"></span>{}"#, esc(prefix(c, 7)), esc(c)));
        let source = match text(&p, "container_source").as_deref() {
            Some("tag") => i18n::pick(i18n::SRC_TAG),
            Some("table") => i18n::pick(i18n::SRC_TABLE),
            _ => i18n::pick(i18n::UNKNOWN),
        };
        let container = num(&p, "container_g");
        let range = get(&p, "container_range_g");
        let spread = match (num(&range, "0"), num(&range, "1")) {
            (Some(low), Some(high)) if low != high => {
                i18n::fmt2(i18n::RANGE_FMT, &grams(Some(low)), &grams(Some(high)))
            }
            _ => String::new(),
        };
        let full = num(&p, "full_g");
        let material_type = text(&p, "material_type");
        let tag_remaining = num(&p, "tag_remaining_g");
        rows += &row(i18n::pick(i18n::ROW_BRAND), text(&p, "brand").map(|v| esc(&v)));
        rows += &row(i18n::pick(i18n::ROW_MATERIAL), text(&p, "material_name").map(|v| esc(&v)));
        rows += &row(i18n::pick(i18n::ROW_TYPE), material_type.as_deref().map(esc));
        rows += &row(i18n::pick(i18n::ROW_COLOR), color);
        rows += &row(
            i18n::pick(i18n::ROW_EMPTY),
            Some(match container {
                Some(c) => format!("{} g ({source}{spread})", grams(Some(c))),
                None => i18n::pick(i18n::UNKNOWN).into(),
            }),
        );
        rows += &row(i18n::pick(i18n::ROW_FULL), full.map(|v| format!("{} g", grams(Some(v)))));
        rows += &row(i18n::pick(i18n::ROW_TAG_REM), tag_remaining.map(|v| format!("{} g", grams(Some(v)))));

        // The tag's empty spool differs from Spoolman's: the tag holds older data
        let stale = matches!((sm_empty, container), (Some(e), Some(c)) if (e - c).abs() >= 1.0);
        let empty = sm_empty.or(container);
        set_text(
            "emptynote",
            &match (sm_empty, container) {
                (Some(e), Some(c)) if stale => i18n::fmt2(i18n::EMPTY_SM_STALE, &grams(Some(e)), &grams(Some(c))),
                (Some(e), _) => i18n::fmt1(i18n::EMPTY_SM, &grams(Some(e))),
                // Without Spoolman the table below names the empty spool
                (None, _) => String::new(),
            },
        );
        let filament = w.zip(empty).map(|(w, c)| w - c);
        // The station writes the tag with the tag's own empty spool, so not while it is stale
        WRITABLE.set(match (filament, full) {
            _ if stale => None,
            (Some(f), Some(full)) if full > 0.0 && f >= -20.0 => Some(f.clamp(0.0, full)),
            _ => None,
        });
        set_text("filament", &grams(filament.map(|f| f.max(0.0))));
        let percent = match (filament, full) {
            (Some(f), Some(full)) if full != 0.0 => (f / full * 100.0).clamp(0.0, 100.0),
            _ => 0.0,
        };
        el("bar").style().set_property("width", &format!("{percent}%"))?;

        let delta_el = el("delta");
        match (filament, tag_remaining) {
            _ if stale => {
                delta_el.set_class_name("badge warn");
                delta_el.set_text_content(Some(i18n::pick(i18n::BADGE_STALE)));
                delta_el.set_hidden(false);
            }
            (Some(f), Some(tr)) if f >= -20.0 => {
                let (cls, label) = tag_delta(f, tr);
                delta_el.set_class_name(cls);
                delta_el.set_text_content(Some(&label));
                delta_el.set_hidden(false);
            }
            _ => delta_el.set_hidden(true),
        }

        let meters = filament
            .filter(|&f| f >= 0.0)
            .and_then(|f| remaining_meters(f, num(&p, "density"), material_type.as_deref(), num(&p, "diameter_mm")));
        let meter_suffix = meters.map(|m| format!(" · ~{} m", grams(Some(m)))).unwrap_or_default();
        set_text(
            "filamentnote",
            &match (filament, full) {
                // The scale card says what is wrong
                _ if w.is_none() => String::new(),
                (None, _) => i18n::pick(i18n::NOTE_NO_CONTAINER).into(),
                (Some(f), _) if f < -20.0 => i18n::pick(i18n::NOTE_BELOW_CONTAINER).into(),
                (Some(_), Some(full)) if full != 0.0 => {
                    i18n::fmt3(i18n::NOTE_PCT_OF, &grams(Some(percent)), &grams(Some(full)), &meter_suffix)
                }
                (Some(_), _) => meters.map(|m| format!("~{} m", grams(Some(m)))).unwrap_or_default(),
            },
        );
    } else {
        WRITABLE.set(None);
        set_text("filament", "–");
        set_text("emptynote", "");
        el("delta").set_hidden(true);
        el("bar").style().set_property("width", "0")?;
        show_swatch(None)?;
        set_text(
            "filamentnote",
            match tag {
                Some(_) => i18n::pick(i18n::NOTE_BLANK_TAG),
                None if nfc_ready => i18n::pick(i18n::NOTE_NO_SPOOL),
                // The reader starts after the scale was found
                None if !scale_ready => "",
                None => i18n::pick(i18n::NFC_MISSING),
            },
        );
    }
    // A tag without spool data needs writing first; saving a weight comes after that
    let blank = tag.is_some() && !p.is_object();
    el("gotag").set_hidden(!blank);
    el("write").set_hidden(blank);
    el("fastwritebox").set_hidden(blank);
    let spoolman_url = text(&get(&s, "settings"), "spoolman");
    let configured = get(&sm, "configured").as_bool() == Some(true);
    if configured && tag.is_some() {
        rows += &row(
            "Spoolman",
            Some(lookup_text(text(&sm, "lookup").as_deref(), num(&sm, "spool_id"), spoolman_url.as_deref())),
        );
    }
    SPOOLMAN_READY.set(configured && tag.is_some() && weight.is_some());
    el("spool").set_inner_html(&rows);

    let last = get(&s, "last_tare");
    if let (Some(at), Some(from)) = (num(&last, "uptime_s"), TARE_FROM.get())
        && at >= from
    {
        set_text("tarenote", tare_note(text(&last, "result").as_deref()));
        TARE_FROM.set(None);
    }
    button().set_disabled(TARE_FROM.get().is_some() || !scale_ready);

    let last = get(&s, "last_write");
    if let Some(from) = WRITE_FROM.get()
        && num(&last, "seq").unwrap_or(0.0) > from
    {
        let note = match text(&last, "result").as_deref() {
            // Sent to Spoolman only, as asked: nothing to say about the tag
            Some("skipped") => String::new(),
            result => {
                let note = write_note(result, num(&last, "remaining_g"));
                if configured { format!("{}: {note}", i18n::pick(i18n::ROW_TAG)) } else { note }
            }
        };
        set_text("writenote", &note);
        WRITE_FROM.set(None);
        MEASURE_FOR.set(num(&last, "seq"));
    }
    let measure = get(&sm, "last_measure");
    if let Some(seq) = MEASURE_FOR.get()
        && num(&measure, "seq") == Some(seq)
    {
        let result = text(&measure, "result");
        set_text("spoolmannote", &measure_note(result.as_deref(), num(&measure, "remaining_g")));
        if result.as_deref() != Some("pending") {
            MEASURE_FOR.set(None);
        }
    }
    let busy = WRITE_FROM.get().is_some() || MEASURE_FOR.get().is_some();
    write_button().set_text_content(Some(if WRITABLE.get().is_none() && SPOOLMAN_READY.get() {
        i18n::pick(i18n::SEND_SPOOLMAN)
    } else {
        i18n::pick(i18n::SAVE_WEIGHT)
    }));
    write_button().set_disabled(busy || form::busy() || (WRITABLE.get().is_none() && !SPOOLMAN_READY.get()));
    form::tick(&s, busy);
    // After the form has the status, so it knows whether Spoolman is there
    if blank && BLANK_OPENED.with_borrow(|t| t != &tag) {
        BLANK_OPENED.set(tag.clone());
        form::open_card(false);
    }
    settings::tick(&s);
    update::tick(&s);
    Ok(())
}

async fn tare() {
    if TARE_FROM.get().is_some() {
        return;
    }
    // The station refuses this too; here it needs no question first
    if NOTES_FOR.with_borrow(Option::is_some) {
        set_text("tarenote", i18n::pick(i18n::TARE_TAG));
        return;
    }
    let window = web_sys::window().unwrap();
    if !window.confirm_with_message(i18n::pick(i18n::TARE_CONFIRM)).unwrap_or(false) {
        return;
    }
    TARE_FROM.set(Some(ASKING));
    button().set_disabled(true);
    set_text("tarenote", i18n::pick(i18n::TARE_BUSY));
    let request = async {
        let s = fetch_json("/api/status", "GET").await?;
        TARE_FROM.set(num(&s, "uptime_s"));
        fetch_json("/api/tare", "POST").await
    };
    if request.await.is_err() {
        set_text("tarenote", i18n::pick(i18n::NO_CONNECTION));
        TARE_FROM.set(None);
    }
}

async fn write() {
    if WRITE_FROM.get().is_some() || MEASURE_FOR.get().is_some() {
        return;
    }
    let to_tag = WRITABLE.get().is_some();
    let question = match (WRITABLE.get(), SPOOLMAN_READY.get()) {
        (Some(f), true) => i18n::fmt1(i18n::WRITE_CONFIRM_BOTH, &grams(Some(f))),
        (Some(f), false) => i18n::fmt1(i18n::WRITE_CONFIRM_TAG, &grams(Some(f))),
        (None, true) => i18n::pick(i18n::WRITE_CONFIRM_SM).into(),
        (None, false) => return,
    };
    if !fast_write_enabled() {
        let window = web_sys::window().unwrap();
        if !window.confirm_with_message(&question).unwrap_or(false) {
            return;
        }
    }
    // From here on, or a second click while the weight settles would save once more
    WRITE_FROM.set(Some(ASKING));
    write_button().set_disabled(true);
    set_text("spoolmannote", "");
    // A hand that just let go of the spool still moves it a little: wait for a settled weight
    if wait_settled("writenote").await.is_none() {
        WRITE_FROM.set(None);
        return;
    }
    set_text("writenote", i18n::pick(i18n::WRITE_BUSY));
    let request = async {
        let s = fetch_json("/api/status", "GET").await?;
        WRITE_FROM.set(Some(num(&get(&s, "last_write"), "seq").unwrap_or(0.0)));
        post_json("/api/write", &format!(r#"{{"tag":{to_tag}}}"#)).await
    };
    if request.await.is_err() {
        set_text("writenote", i18n::pick(i18n::NO_CONNECTION));
        WRITE_FROM.set(None);
    }
}

/// The spool in Spoolman, in words (as a link when the Spoolman URL is known).
fn lookup_text(lookup: Option<&str>, spool_id: Option<f64>, spoolman_url: Option<&str>) -> String {
    match (lookup, spool_id) {
        (Some("linked"), Some(id)) => spoolman_link(spoolman_url, id),
        (Some("unlinked"), _) => i18n::pick(i18n::SM_UNLINKED).into(),
        (Some("pending"), _) => i18n::pick(i18n::SM_PENDING).into(),
        (Some("failed"), _) => i18n::pick(i18n::SM_FAILED).into(),
        _ => "–".into(),
    }
}

fn spoolman_link(base_url: Option<&str>, id: f64) -> String {
    let label = i18n::fmt1(i18n::SPOOL_NUM, &format!("{id:.0}"));
    let Some(base) = base_url.map(str::trim).filter(|u| u.starts_with("http://") || u.starts_with("https://")) else {
        return label;
    };
    let href = format!("{}/spool/show/{id:.0}", base.trim_end_matches('/'));
    format!(r#"<a href="{}" target="_blank" rel="noopener">{label} ↗</a>"#, esc(&href))
}

fn valid_hex_color(s: &str) -> Option<&str> {
    let hex = prefix(s.trim(), 7);
    (hex.len() == 7 && hex.starts_with('#') && hex[1..].bytes().all(|b| b.is_ascii_hexdigit())).then_some(hex)
}

/// Typical filament density in g/cm³ when the tag omits `density`.
fn default_density(material_type: Option<&str>) -> Option<f64> {
    match material_type?.to_ascii_uppercase().as_str() {
        "PLA" => Some(1.24),
        "PETG" => Some(1.27),
        "ABS" | "HIPS" => Some(1.04),
        "ASA" => Some(1.07),
        "TPU" => Some(1.21),
        "TPE" => Some(1.15),
        "PA" | "PA6" | "PA11" | "PA12" | "NYLON" | "BVOH" => Some(1.14),
        "PC" => Some(1.20),
        "PMMA" => Some(1.18),
        "PVA" | "PCTG" => Some(1.23),
        "PP" => Some(0.90),
        "PET" => Some(1.38),
        "PPS" => Some(1.35),
        "PEEK" => Some(1.30),
        "PEI" => Some(1.27),
        "POM" => Some(1.41),
        _ => None,
    }
}

/// Estimated remaining filament length in meters from mass (g), density (g/cm³) and diameter (mm).
fn remaining_meters(
    filament_g: f64,
    density: Option<f64>,
    material_type: Option<&str>,
    diameter_mm: Option<f64>,
) -> Option<f64> {
    if !filament_g.is_finite() || filament_g < 0.0 {
        return None;
    }
    let rho = density.filter(|&d| d.is_finite() && d > 0.1).or_else(|| default_density(material_type))?;
    let d = diameter_mm.filter(|&v| v.is_finite() && v > 0.5).unwrap_or(1.75);
    let r = d * 0.5;
    let grams_per_m = rho * std::f64::consts::PI * r * r;
    (grams_per_m > 0.0).then_some(filament_g / grams_per_m)
}

/// Difference badge between weighed filament and the remaining weight stored on the tag.
fn tag_delta(filament_g: f64, tag_remaining_g: f64) -> (&'static str, String) {
    let diff = round(filament_g.max(0.0)) - round(tag_remaining_g.max(0.0));
    if diff.abs() <= 5.0 {
        ("badge ok", i18n::pick(i18n::BADGE_OK).into())
    } else if diff < 0.0 {
        ("badge warn", i18n::fmt1(i18n::BADGE_MINUS, &format!("{}", (-diff) as i64)))
    } else {
        ("badge warn", i18n::fmt1(i18n::BADGE_PLUS, &format!("{}", diff as i64)))
    }
}

fn init_fast_write() {
    let saved = storage_get(FAST_WRITE_KEY).as_deref() == Some("1");
    let _ = Reflect::set(&el("fastwrite"), &"checked".into(), &JsValue::from_bool(saved));
    let on_change = Closure::<dyn FnMut()>::new(|| {
        storage_set(FAST_WRITE_KEY, if fast_write_enabled() { "1" } else { "0" });
    });
    el("fastwrite").set_onchange(Some(on_change.as_ref().unchecked_ref()));
    on_change.forget();
}

fn fast_write_enabled() -> bool {
    Reflect::get(&el("fastwrite"), &"checked".into()).ok().and_then(|v| v.as_bool()) == Some(true)
}

pub(crate) fn storage_get(key: &str) -> Option<String> {
    web_sys::window()?.local_storage().ok()??.get_item(key).ok()?
}

pub(crate) fn storage_set(key: &str, value: &str) {
    if let Some(Ok(Some(s))) = web_sys::window().map(|w| w.local_storage()) {
        let _ = s.set_item(key, value);
    }
}

/// What Spoolman answered to a weight, in words.
fn measure_note(result: Option<&str>, remaining: Option<f64>) -> String {
    match result {
        Some("measured") => match remaining {
            Some(r) => i18n::fmt1(i18n::MEAS_REM, &grams(Some(r))),
            None => i18n::pick(i18n::MEAS_OK).into(),
        },
        Some("pending") => i18n::pick(i18n::MEAS_PENDING).into(),
        Some("not_linked") => i18n::pick(i18n::MEAS_NOT_LINKED).into(),
        Some("no_tag") => i18n::pick(i18n::MEAS_NO_TAG).into(),
        Some("no_weight") => i18n::pick(i18n::MEAS_NO_WEIGHT).into(),
        Some("unsteady") => i18n::pick(i18n::MEAS_UNSTEADY).into(),
        Some("offline") => i18n::pick(i18n::MEAS_OFFLINE).into(),
        Some("unreachable") => i18n::pick(i18n::MEAS_UNREACHABLE).into(),
        Some("http_error") => i18n::pick(i18n::MEAS_HTTP_ERR).into(),
        Some(other) => i18n::fmt1(i18n::MEAS_OTHER, other),
        None => String::new(),
    }
}

/// What the station answered to setting the zero, in words.
fn tare_note(result: Option<&str>) -> &'static str {
    i18n::pick(match result {
        Some("stored") => i18n::TARE_OK,
        Some("tag_on_plate") => i18n::TARE_TAG,
        Some("unsteady") => i18n::TARE_UNSTEADY,
        Some("no_scale") => i18n::SCALE_MISSING,
        _ => i18n::TARE_NOT_STORED,
    })
}

/// What the station answered to a write, in words.
fn write_note(result: Option<&str>, remaining: Option<f64>) -> String {
    match result {
        Some("written") => i18n::fmt1(i18n::W_WRITTEN, &grams(remaining)),
        Some("no_reader") => i18n::pick(i18n::W_NO_READER).into(),
        Some("no_tag") => i18n::pick(i18n::W_NO_TAG).into(),
        Some("tag_gone") => i18n::pick(i18n::W_TAG_GONE).into(),
        Some("no_data") => i18n::pick(i18n::W_NO_DATA).into(),
        Some("no_container") => i18n::pick(i18n::NOTE_NO_CONTAINER).into(),
        Some("no_full") => i18n::pick(i18n::W_NO_FULL).into(),
        Some("no_weight") => i18n::pick(i18n::W_NO_WEIGHT).into(),
        Some("unsteady") => i18n::pick(i18n::W_UNSTEADY).into(),
        Some("below_container") => i18n::pick(i18n::NOTE_BELOW_CONTAINER).into(),
        Some("no_aux") => i18n::pick(i18n::W_NO_AUX).into(),
        Some("aux_full") => i18n::pick(i18n::W_AUX_FULL).into(),
        Some("read_failed") => i18n::pick(i18n::W_READ_FAILED).into(),
        Some("write_failed") => i18n::pick(i18n::W_WRITE_FAILED).into(),
        Some("verify_failed") => i18n::pick(i18n::W_VERIFY_FAILED).into(),
        Some(other) => i18n::fmt1(i18n::W_OTHER, other),
        None => i18n::pick(i18n::W_NONE).into(),
    }
}

/// Whole grams; the value on display moves only once the reading leaves the hysteresis.
fn steady(weight: Option<f64>) -> Option<f64> {
    let shown = match (weight, SHOWN.get()) {
        (None, _) => None,
        (Some(w), Some(s)) if (w - s).abs() <= HYSTERESIS_G => Some(s),
        (Some(w), _) => Some(round(w)),
    };
    SHOWN.set(shown);
    shown
}

/// Half up, as on a scale; never -0.
fn round(x: f64) -> f64 {
    (x + 0.5).floor() + 0.0
}

pub(crate) fn grams(v: Option<f64>) -> String {
    match v {
        Some(v) => format!("{}", round(v)),
        None => "–".into(),
    }
}

fn row(name: &str, value: Option<String>) -> String {
    match value {
        Some(v) if !v.is_empty() => format!("<tr><td>{name}</td><td>{v}</td></tr>"),
        _ => String::new(),
    }
}

pub(crate) fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => {
                let _ = out.write_char(c);
            }
        }
    }
    out
}

/// The first `n` characters.
pub(crate) fn prefix(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map_or(s, |(i, _)| &s[..i])
}

/// POST with a JSON body, answered with JSON.
pub(crate) async fn post_json(url: &str, body: &str) -> Result<JsValue, JsValue> {
    let init = RequestInit::new();
    init.set_method("POST");
    init.set_cache(RequestCache::NoStore);
    init.set_headers(&json_headers());
    init.set_body(&JsValue::from_str(body));
    request(url, &init).await
}

pub(crate) async fn fetch_json(url: &str, method: &str) -> Result<JsValue, JsValue> {
    let init = RequestInit::new();
    init.set_method(method);
    init.set_cache(RequestCache::NoStore);
    if method == "POST" {
        init.set_headers(&json_headers());
    }
    request(url, &init).await
}

/// Sends a request and reads the JSON answer, giving up after `REQUEST_TIMEOUT_MS`.
async fn request(url: &str, init: &RequestInit) -> Result<JsValue, JsValue> {
    let window = web_sys::window().unwrap();
    let abort = AbortController::new()?;
    init.set_signal(Some(&abort.signal()));
    let give_up = Closure::<dyn FnMut()>::new(move || abort.abort());
    let timer = window
        .set_timeout_with_callback_and_timeout_and_arguments_0(give_up.as_ref().unchecked_ref(), REQUEST_TIMEOUT_MS)?;
    let answer = async {
        let response: Response = JsFuture::from(window.fetch_with_str_and_init(url, init)).await?.dyn_into()?;
        if !response.ok() {
            return Err(JsValue::from_str("HTTP error"));
        }
        JsFuture::from(response.json()?).await
    }
    .await;
    window.clear_timeout_with_handle(timer);
    answer
}

fn json_headers() -> JsValue {
    let headers = js_sys::Object::new();
    let _ = Reflect::set(&headers, &"Content-Type".into(), &"application/json".into());
    headers.into()
}

/// Waits up to 15 s for a settled weight, telling so in `note`; the status with it, or
/// `None` if it did not settle.
pub(crate) async fn wait_settled(note: &str) -> Option<JsValue> {
    let mut lost = 0;
    for i in 0..30 {
        match fetch_json("/api/status", "GET").await {
            Ok(s) if get(&s, "settled").as_bool() == Some(true) => return Some(s),
            Ok(_) => lost = 0,
            Err(_) => lost += 1,
        }
        if lost == 3 {
            set_text(note, i18n::pick(i18n::NO_CONNECTION));
            return None;
        }
        if i == 0 {
            set_text(note, i18n::pick(i18n::WAIT_SETTLE));
        }
        sleep(500).await;
    }
    set_text(note, i18n::pick(i18n::NOT_SETTLED));
    None
}

pub(crate) async fn sleep(ms: i32) {
    let promise = Promise::new(&mut |resolve, _| {
        let _ = web_sys::window().unwrap().set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    });
    let _ = JsFuture::from(promise).await;
}

pub(crate) fn get(v: &JsValue, key: &str) -> JsValue {
    if v.is_object() { Reflect::get(v, &JsValue::from_str(key)).unwrap_or(JsValue::NULL) } else { JsValue::NULL }
}

pub(crate) fn num(v: &JsValue, key: &str) -> Option<f64> {
    get(v, key).as_f64()
}

pub(crate) fn text(v: &JsValue, key: &str) -> Option<String> {
    get(v, key).as_string()
}

pub(crate) fn el(id: &str) -> HtmlElement {
    web_sys::window().unwrap().document().unwrap().get_element_by_id(id).unwrap().unchecked_into()
}

fn body() -> HtmlElement {
    web_sys::window().unwrap().document().unwrap().body().unwrap()
}

/// The filament colour next to the bar, which keeps its own: black filament would not show.
fn show_swatch(color: Option<&str>) -> Result<(), JsValue> {
    let swatch = el("barswatch");
    swatch.set_hidden(color.is_none());
    swatch.style().set_property("background", color.unwrap_or("none"))
}

fn button() -> HtmlButtonElement {
    el("tare").unchecked_into()
}

fn write_button() -> HtmlButtonElement {
    el("write").unchecked_into()
}

pub(crate) fn set_text(id: &str, text: &str) {
    el(id).set_text_content(Some(text));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding() {
        assert_eq!(grams(Some(-0.2)), "0");
        assert_eq!(grams(Some(12.5)), "13");
        assert_eq!(grams(Some(-12.6)), "-13");
        assert_eq!(grams(None), "–");
    }

    #[test]
    fn hysteresis() {
        assert_eq!(steady(Some(12.4)), Some(12.0));
        assert_eq!(steady(Some(12.6)), Some(12.0));
        assert_eq!(steady(Some(12.8)), Some(13.0));
        assert_eq!(steady(None), None);
    }

    #[test]
    fn escapes() {
        assert_eq!(esc(r#"<a href="x">&"#), "&lt;a href=&quot;x&quot;&gt;&amp;");
        assert_eq!(prefix("#ff8800aa", 7), "#ff8800");
        assert_eq!(prefix("#f", 7), "#f");
    }

    #[test]
    fn meters_and_delta() {
        let pla = remaining_meters(1000.0, None, Some("PLA"), None).unwrap();
        assert!((pla - 335.3).abs() < 1.0, "expected ~335 m, got {pla}");
        let pmma = remaining_meters(818.0, Some(1.17), Some("PMMA"), Some(1.75)).unwrap();
        assert!((pmma - 290.7).abs() < 1.0, "expected ~291 m, got {pmma}");
        assert!(remaining_meters(500.0, None, None, None).is_none());

        i18n::set_lang(i18n::Lang::De);
        assert_eq!(tag_delta(818.0, 815.0), ("badge ok", "Tag aktuell ✓".into()));
        assert_eq!(tag_delta(818.0, 1000.0), ("badge warn", "−182 g seit Tag-Stand".into()));
        assert_eq!(tag_delta(900.0, 850.0), ("badge warn", "+50 g über Tag-Stand".into()));

        i18n::set_lang(i18n::Lang::En);
        assert_eq!(tag_delta(818.0, 815.0), ("badge ok", "Tag up to date ✓".into()));
    }

    #[test]
    fn spoolman_links_and_colors() {
        i18n::set_lang(i18n::Lang::De);
        assert_eq!(
            spoolman_link(Some("http://192.168.1.10:7912/"), 42.0),
            r#"<a href="http://192.168.1.10:7912/spool/show/42" target="_blank" rel="noopener">Spule #42 ↗</a>"#
        );
        assert_eq!(spoolman_link(Some("javascript:alert(1)"), 7.0), "Spule #7");
        assert_eq!(spoolman_link(None, 7.0), "Spule #7");
        i18n::set_lang(i18n::Lang::En);
        assert_eq!(spoolman_link(None, 7.0), "Spool #7");
        assert_eq!(valid_hex_color("#271616ff"), Some("#271616"));
        assert_eq!(valid_hex_color("red"), None);
    }
}
