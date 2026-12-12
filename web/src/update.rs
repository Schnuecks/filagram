//! The part "Firmware-Update" of the settings card: uploads `filagram-app.bin` to the
//! station, shows how far it got, and whether an update needs the button on the station.

use std::cell::{Cell, RefCell};

use js_sys::Reflect;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{HtmlButtonElement, HtmlInputElement, RequestCache, RequestInit, Response};

use crate::form::on_click;
use crate::{el, get, i18n, num, post_json, set_text, text};

thread_local! {
    /// The firmware that ran when the upload started; a different one after the restart
    /// means the update worked.
    static FROM_VERSION: RefCell<Option<String>> = const { RefCell::new(None) };
    /// An upload of ours is on its way, so the status may speak about it.
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

pub fn start() {
    on_click("u_upload", || spawn_local(upload()));
    on_click("u_toggle", || spawn_local(toggle()));
}

pub fn tick(s: &JsValue) {
    let u = get(s, "update");
    let available = get(&u, "available").as_bool() == Some(true);
    let open = get(&u, "open").as_bool() == Some(true);
    upload_button().set_disabled(!available || ACTIVE.get());
    toggle_button().set_disabled(!available);
    if !available {
        set_text("u_mode", i18n::pick(i18n::U_UNAVAIL_MODE));
        set_text("u_note", i18n::pick(i18n::U_UNAVAIL_NOTE));
        return;
    }
    set_text("u_mode", if open { i18n::pick(i18n::U_MODE_OPEN) } else { i18n::pick(i18n::U_MODE_BTN) });
    set_text("u_toggle", if open { i18n::pick(i18n::U_TOGGLE_REQ) } else { i18n::pick(i18n::U_TOGGLE_ALLOW) });

    let version = text(s, "version");
    if let Some(from) = FROM_VERSION.with_borrow(Clone::clone)
        && version.is_some()
        && version != Some(from)
    {
        FROM_VERSION.set(None);
        ACTIVE.set(false);
        set_text("u_note", &i18n::fmt1(i18n::U_RUNNING_NEW, &version.unwrap_or_default()));
        return;
    }

    if get(&u, "open_pending").as_bool() == Some(true) {
        set_text("u_note", i18n::pick(i18n::U_OPEN_PENDING));
        return;
    }
    if !ACTIVE.get() {
        return;
    }
    match text(&u, "phase").as_deref() {
        Some("receiving") => {
            let received = num(&u, "received").unwrap_or(0.0);
            let total = num(&u, "total").unwrap_or(0.0).max(1.0);
            set_text("u_note", &i18n::fmt1(i18n::U_RECEIVING, &format!("{:.0}", received / total * 100.0)));
        }
        Some("confirm") => set_text(
            "u_note",
            &i18n::fmt1(i18n::U_CONFIRM_LEFT, &format!("{}", num(&u, "confirm_left_s").unwrap_or(0.0))),
        ),
        Some("restarting") => set_text("u_note", i18n::pick(i18n::U_RESTARTING)),
        Some("failed") => {
            ACTIVE.set(false);
            FROM_VERSION.set(None);
            set_text("u_note", &error_text(text(&u, "error").as_deref()));
        }
        _ => {}
    }
}

async fn upload() {
    let input: HtmlInputElement = el("u_file").unchecked_into();
    let Some(file) = input.files().and_then(|f| f.get(0)) else {
        set_text("u_note", i18n::pick(i18n::U_PICK_FILE));
        return;
    };
    let window = web_sys::window().unwrap();
    let question = i18n::fmt1(i18n::U_UPLOAD_Q, &file.name());
    if !window.confirm_with_message(&question).unwrap_or(false) {
        return;
    }
    let version = crate::fetch_json("/api/status", "GET").await.ok().and_then(|s| text(&s, "version"));
    FROM_VERSION.set(version);
    ACTIVE.set(true);
    upload_button().set_disabled(true);
    set_text("u_note", i18n::pick(i18n::U_UPLOADING));

    let init = RequestInit::new();
    init.set_method("POST");
    init.set_cache(RequestCache::NoStore);
    let headers = js_sys::Object::new();
    let _ = Reflect::set(&headers, &"Content-Type".into(), &"application/octet-stream".into());
    init.set_headers(&headers);
    init.set_body(&file);
    let answer = async {
        let response: Response =
            JsFuture::from(window.fetch_with_str_and_init("/api/update", &init)).await?.dyn_into()?;
        JsFuture::from(response.json()?).await
    };
    match answer.await {
        Ok(j) if get(&j, "ok").as_bool() == Some(true) => {
            if get(&j, "button").as_bool() == Some(true) {
                set_text("u_note", i18n::pick(i18n::U_CONFIRM_NOW));
            } else {
                set_text("u_note", i18n::pick(i18n::U_STARTING_NOW));
            }
        }
        Ok(j) => {
            ACTIVE.set(false);
            FROM_VERSION.set(None);
            set_text("u_note", &error_text(text(&j, "error").as_deref()));
        }
        // The station restarts right after its answer; a lost answer then is fine
        Err(_) => set_text("u_note", i18n::pick(i18n::U_NO_ANSWER)),
    }
}

async fn toggle() {
    let Ok(s) = crate::fetch_json("/api/status", "GET").await else {
        set_text("u_note", i18n::pick(i18n::NO_CONNECTION));
        return;
    };
    let open = get(&get(&s, "update"), "open").as_bool() == Some(true);
    let body = if open { r#"{"open":false}"# } else { r#"{"open":true}"# };
    match post_json("/api/update/open", body).await {
        Ok(j) if get(&j, "button").as_bool() == Some(true) => set_text("u_note", i18n::pick(i18n::U_OPEN_WAIT)),
        Ok(_) if open => set_text("u_note", i18n::pick(i18n::U_BTN_REQUIRED)),
        Ok(_) => set_text("u_note", i18n::pick(i18n::U_BTN_NOT_REQUIRED)),
        Err(_) => set_text("u_note", i18n::pick(i18n::NO_CONNECTION)),
    }
}

fn error_text(error: Option<&str>) -> String {
    match error {
        Some("unavailable") => i18n::pick(i18n::U_ERR_UNAVAIL).into(),
        Some("busy") => i18n::pick(i18n::U_ERR_BUSY).into(),
        Some("too_large" | "too_short" | "not_an_app" | "wrong_chip" | "no_hash") => {
            i18n::pick(i18n::U_ERR_BAD_FILE).into()
        }
        Some("bad_hash") => i18n::pick(i18n::U_ERR_HASH).into(),
        Some("flash_failed" | "select_failed") => i18n::pick(i18n::U_ERR_FLASH).into(),
        Some("not_confirmed") => i18n::pick(i18n::U_ERR_TIMEOUT).into(),
        Some("connection_lost" | "stalled") => i18n::pick(i18n::U_ERR_LOST).into(),
        Some(other) => i18n::fmt1(i18n::U_ERR_OTHER, other),
        None => i18n::pick(i18n::U_ERR_NONE).into(),
    }
}

fn upload_button() -> HtmlButtonElement {
    el("u_upload").unchecked_into()
}

fn toggle_button() -> HtmlButtonElement {
    el("u_toggle").unchecked_into()
}
