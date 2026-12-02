//! The part "Firmware-Update" of the settings card: uploads `filagram-app.bin` to the
//! station, shows how far it got, and whether an update needs the button on the station.

use std::cell::{Cell, RefCell};

use js_sys::Reflect;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{HtmlButtonElement, HtmlInputElement, RequestCache, RequestInit, Response};

use crate::form::on_click;
use crate::{el, get, num, post_json, set_text, text};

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
        set_text("u_mode", "Noch nicht möglich");
        set_text(
            "u_note",
            "Diese Station braucht einmal ein Update per USB über die Installationsseite. Danach geht es hier.",
        );
        return;
    }
    set_text("u_mode", if open { "Ohne Tastendruck" } else { "Mit Tastendruck an der Station" });
    set_text("u_toggle", if open { "Tastendruck verlangen" } else { "Ohne Tastendruck erlauben" });

    let version = text(s, "version");
    if let Some(from) = FROM_VERSION.with_borrow(Clone::clone)
        && version.is_some()
        && version != Some(from)
    {
        FROM_VERSION.set(None);
        ACTIVE.set(false);
        set_text("u_note", &format!("Neue Firmware läuft: {}.", version.unwrap_or_default()));
        return;
    }

    if get(&u, "open_pending").as_bool() == Some(true) {
        set_text(
            "u_note",
            "Jetzt die Taste an der Station drücken (LED blinkt blau), um Updates ohne Tastendruck zu erlauben.",
        );
        return;
    }
    if !ACTIVE.get() {
        return;
    }
    match text(&u, "phase").as_deref() {
        Some("receiving") => {
            let received = num(&u, "received").unwrap_or(0.0);
            let total = num(&u, "total").unwrap_or(0.0).max(1.0);
            set_text("u_note", &format!("Wird übertragen … {:.0} %", received / total * 100.0));
        }
        Some("confirm") => set_text(
            "u_note",
            &format!(
                "Übertragen und geprüft. Jetzt die Taste an der Station drücken (noch {} s), dann startet die neue Firmware.",
                num(&u, "confirm_left_s").unwrap_or(0.0)
            ),
        ),
        Some("restarting") => set_text("u_note", "Neue Firmware wird gestartet …"),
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
        set_text("u_note", "Bitte zuerst die Datei filagram-app.bin wählen.");
        return;
    };
    let window = web_sys::window().unwrap();
    let question = format!(
        "Firmware „{}“ aufspielen?\n\nEinstellungen, Nullpunkt und Kalibrierung bleiben erhalten.",
        file.name()
    );
    if !window.confirm_with_message(&question).unwrap_or(false) {
        return;
    }
    let version = crate::fetch_json("/api/status", "GET").await.ok().and_then(|s| text(&s, "version"));
    FROM_VERSION.set(version);
    ACTIVE.set(true);
    upload_button().set_disabled(true);
    set_text("u_note", "Wird übertragen …");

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
                set_text(
                    "u_note",
                    "Übertragen und geprüft. Jetzt die Taste an der Station drücken, dann startet die neue Firmware.",
                );
            } else {
                set_text("u_note", "Übertragen und geprüft. Neue Firmware wird gestartet …");
            }
        }
        Ok(j) => {
            ACTIVE.set(false);
            FROM_VERSION.set(None);
            set_text("u_note", &error_text(text(&j, "error").as_deref()));
        }
        // The station restarts right after its answer; a lost answer then is fine
        Err(_) => set_text("u_note", "Keine Antwort der Station. Läuft sie neu an, erscheint gleich die neue Version."),
    }
}

async fn toggle() {
    let Ok(s) = crate::fetch_json("/api/status", "GET").await else {
        set_text("u_note", "Keine Verbindung zur Station.");
        return;
    };
    let open = get(&get(&s, "update"), "open").as_bool() == Some(true);
    let body = if open { r#"{"open":false}"# } else { r#"{"open":true}"# };
    match post_json("/api/update/open", body).await {
        Ok(j) if get(&j, "button").as_bool() == Some(true) => {
            set_text("u_note", "Jetzt innerhalb einer Minute die Taste an der Station drücken (LED blinkt blau).")
        }
        Ok(_) if open => set_text("u_note", "Updates brauchen wieder den Tastendruck an der Station."),
        Ok(_) => set_text("u_note", "Updates gehen ohne Tastendruck."),
        Err(_) => set_text("u_note", "Keine Verbindung zur Station."),
    }
}

fn error_text(error: Option<&str>) -> String {
    match error {
        Some("unavailable") => "Diese Station braucht einmal ein Update per USB über die Installationsseite.".into(),
        Some("busy") => "Es läuft schon ein Update.".into(),
        Some("too_large" | "too_short" | "not_an_app" | "wrong_chip" | "no_hash") => {
            "Das ist keine Firmware für Filagram. Gebraucht wird filagram-app.bin.".into()
        }
        Some("bad_hash") => "Datei beschädigt (Prüfsumme stimmt nicht). Nichts geändert.".into(),
        Some("flash_failed" | "select_failed") => {
            "Schreiben in den Flash fehlgeschlagen. Die bisherige Firmware läuft weiter.".into()
        }
        Some("not_confirmed") => "Nicht innerhalb einer Minute bestätigt. Update verworfen.".into(),
        Some("connection_lost" | "stalled") => "Verbindung abgebrochen. Update verworfen.".into(),
        Some(other) => format!("Update fehlgeschlagen ({other})."),
        None => "Update fehlgeschlagen.".into(),
    }
}

fn upload_button() -> HtmlButtonElement {
    el("u_upload").unchecked_into()
}

fn toggle_button() -> HtmlButtonElement {
    el("u_toggle").unchecked_into()
}
