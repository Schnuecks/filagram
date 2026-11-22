//! The card "Einstellungen": the network the station is in, and the Spoolman address, which
//! the station keeps in flash. The network itself is set over USB with Improv.

use std::cell::Cell;

use js_sys::{JSON, Object, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

use crate::form::{on_click, on_input, set_value, value};
use crate::{get, post_json, set_text, text};

thread_local! {
    /// The address field was edited and not saved yet, so the status leaves it alone.
    static DIRTY: Cell<bool> = const { Cell::new(false) };
}

pub fn start() {
    on_input("s_spoolman", || DIRTY.set(true));
    on_click("s_save", || spawn_local(save()));
}

pub fn tick(s: &JsValue) {
    let settings = get(s, "settings");
    set_text(
        "s_ssid",
        &match text(&settings, "ssid") {
            Some(ssid) => ssid,
            None => "keins".into(),
        },
    );
    if !DIRTY.get() {
        set_value("s_spoolman", &text(&settings, "spoolman").unwrap_or_default());
    }
}

async fn save() {
    let data = Object::new();
    let _ = Reflect::set(&data, &"spoolman".into(), &value("s_spoolman").trim().into());
    let Ok(body) = JSON::stringify(&data) else { return };
    set_text("s_note", "Wird gespeichert …");
    match post_json("/api/settings", &String::from(body)).await {
        Ok(_) => {
            DIRTY.set(false);
            set_text("s_note", "Gespeichert.");
        }
        Err(e) if e.as_string().as_deref() == Some("HTTP error") => set_text(
            "s_note",
            "Adresse nicht verstanden: IP-Adresse mit Port, z. B. http://192.168.1.10:7912 (noch ohne HTTPS).",
        ),
        Err(_) => set_text("s_note", "Keine Verbindung zur Station."),
    }
}
