//! The form "Tag beschreiben": writes a tag of the station's own, from what the tag says,
//! what Spoolman says or by hand. The empty spool can be weighed on the station or taken
//! from the SpoolmanDB table built into the page, so nothing but the station is needed.

use std::cell::{Cell, RefCell};

use js_sys::{JSON, Object, Reflect};
use openprinttag::MAIN_FIELDS;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlButtonElement;

use crate::{el, esc, fetch_json, get, grams, num, post_json, set_text, text};

#[path = "../../firmware/src/empty_spools.rs"]
#[allow(dead_code)]
mod empty_spools;

thread_local! {
    /// Last status from the station.
    static STATUS: RefCell<JsValue> = const { RefCell::new(JsValue::NULL) };
    /// Number of the last tag write before the request; a higher one answers it.
    static PROGRAM_FROM: Cell<Option<f64>> = const { Cell::new(None) };
    /// Number of the last Spoolman request before this one; a higher one answers it.
    static FILL_FROM: Cell<Option<f64>> = const { Cell::new(None) };
    /// The colour field holds a chosen colour, not the browser's black default.
    static COLOR_SET: Cell<bool> = const { Cell::new(false) };
    /// Empty spool weight the table suggests for the form.
    static SUGGESTION: Cell<Option<f64>> = const { Cell::new(None) };
}

pub fn start() {
    let mut options = String::from(r#"<option value="">–</option>"#);
    if let Some(def) = MAIN_FIELDS.iter().find(|d| d.name == "material_type") {
        for item in def.items {
            options += &format!(r#"<option value="{0}">{0}</option>"#, esc(item.name));
        }
    }
    el("f_type").set_inner_html(&options);

    on_click("tagsummary", opened);
    on_click("f_fromtag", from_tag);
    on_click("f_fromspoolman", || spawn_local(fill()));
    on_click("f_weigh", weigh);
    on_click("f_usesuggest", use_suggestion);
    on_click("f_fromscale", from_scale);
    on_click("f_write", || spawn_local(write()));
    for id in ["f_brand", "f_type", "f_full"] {
        on_input(id, suggest);
    }
    on_input("f_color", || COLOR_SET.set(true));
}

/// A tag write or a Spoolman request is under way.
pub fn busy() -> bool {
    PROGRAM_FROM.get().is_some() || FILL_FROM.get().is_some()
}

/// Brings the form up to date with a new status.
pub fn tick(s: &JsValue, other_busy: bool) {
    STATUS.with(|st| *st.borrow_mut() = s.clone());
    let tag = text(s, "tag_uid");
    let sm = get(s, "spoolman");
    let linked = get(&sm, "configured").as_bool() == Some(true)
        && tag.is_some()
        && text(&sm, "lookup").as_deref() == Some("linked");
    el("f_fromspoolman").set_hidden(!linked);
    button("f_fromtag").set_disabled(!get(s, "spool").is_object());

    let last = get(s, "last_program");
    if let Some(from) = PROGRAM_FROM.get()
        && let Some(seq) = num(&last, "seq")
        && seq > from
    {
        let result = text(&last, "result");
        set_text("formnote", &program_note(result.as_deref(), num(&last, "remaining_g")));
        if result.as_deref() != Some("pending") {
            PROGRAM_FROM.set(None);
        }
    }
    let fill = get(s, "spoolman_fill");
    if let Some(from) = FILL_FROM.get()
        && let Some(seq) = num(&fill, "seq")
        && seq > from
        && text(&fill, "result").as_deref() != Some("pending")
    {
        FILL_FROM.set(None);
        let result = text(&fill, "result");
        if result.as_deref() == Some("filled") {
            apply(&get(&fill, "data"));
            let id = num(&fill, "spool_id").map(|id| format!(" (Spule #{id})")).unwrap_or_default();
            set_text("formnote", &format!("Aus Spoolman übernommen{id}. Prüfen und auf den Tag schreiben."));
        } else {
            set_text("formnote", &fill_note(result.as_deref()));
        }
    }

    let spool = get(s, "spool");
    let write_protected = spool.is_object() && get(&spool, "write_protected").as_bool() == Some(true);
    button("f_fromspoolman").set_disabled(busy() || other_busy);
    button("f_write").set_disabled(busy() || other_busy || tag.is_none() || write_protected);
    if tag.is_none() && !busy() {
        set_text("f_tagnote", "Zum Schreiben eine Spule mit Tag auflegen.");
    } else if write_protected && !busy() {
        set_text(
            "f_tagnote",
            "Dieser Tag ist schreibgeschützt (Hersteller-Tag). Das Restgewicht oben kann trotzdem gespeichert werden.",
        );
    } else {
        set_text("f_tagnote", "");
    }
}

/// Opening the form fills it from the tag, if it is still empty.
fn opened() {
    if value("f_brand").is_empty() && value("f_name").is_empty() {
        from_tag();
    }
}

fn from_tag() {
    let p = status(|s| get(s, "spool"));
    if !p.is_object() {
        return;
    }
    set_value("f_brand", &text(&p, "brand").unwrap_or_default());
    set_value("f_name", &text(&p, "material_name").unwrap_or_default());
    set_value("f_type", &text(&p, "material_type").unwrap_or_default());
    match text(&p, "color") {
        Some(color) => {
            set_value("f_color", crate::prefix(&color, 7));
            COLOR_SET.set(true);
        }
        None => {
            set_value("f_color", "#808080");
            COLOR_SET.set(false);
        }
    }
    set_number("f_full", num(&p, "full_g"));
    set_number("f_empty", num(&p, "container_g"));
    set_number("f_rest", num(&p, "tag_remaining_g"));
    set_number("f_print", num(&p, "print_temp"));
    set_number("f_bed", num(&p, "bed_temp"));
    set_value("f_density", &num(&p, "density").map(|v| format!("{v}")).unwrap_or_default());
    set_value("f_diameter", &num(&p, "diameter_mm").map(|v| format!("{v}")).unwrap_or_else(|| "1.75".into()));
    suggest();
    set_text("formnote", "Vom Tag übernommen.");
}

/// Form data from Spoolman, as the station reports it.
fn apply(d: &JsValue) {
    set_value("f_brand", &text(d, "brand").unwrap_or_default());
    set_value("f_name", &text(d, "material_name").unwrap_or_default());
    set_value("f_type", &text(d, "material_type").unwrap_or_default());
    match text(d, "color") {
        Some(color) => {
            set_value("f_color", crate::prefix(&color, 7));
            COLOR_SET.set(true);
        }
        None => {
            set_value("f_color", "#808080");
            COLOR_SET.set(false);
        }
    }
    let full = num(d, "full_g");
    set_number("f_full", full);
    set_number("f_empty", num(d, "empty_g"));
    set_number("f_rest", full.map(|f| (f - num(d, "consumed_g").unwrap_or(0.0)).max(0.0)));
    set_number("f_print", num(d, "print_temp"));
    set_number("f_bed", num(d, "bed_temp"));
    set_value("f_density", &num(d, "density").map(|v| format!("{v}")).unwrap_or_default());
    set_value("f_diameter", &num(d, "diameter_mm").map(|v| format!("{v}")).unwrap_or_else(|| "1.75".into()));
    suggest();
}

async fn fill() {
    let from = status(|s| num(&get(s, "spoolman_fill"), "seq")).unwrap_or(0.0);
    FILL_FROM.set(Some(from));
    set_text("formnote", "Wird aus Spoolman geholt …");
    if post_json("/api/spoolman/fill", "").await.is_err() {
        set_text("formnote", "Keine Verbindung zur Station.");
        FILL_FROM.set(None);
    }
}

/// The weight on the scale as the empty spool.
fn weigh() {
    let (weight, spread) = status(|s| (num(s, "weight_g"), num(s, "spread_g")));
    match weight {
        Some(w) if spread.is_some_and(|s| s <= 2.0) && w > 0.0 => {
            set_number("f_empty", Some(w));
            set_text(
                "formnote",
                &format!("Leerspule: {} g gewogen. Jetzt die Spule mit dem Tag auflegen.", grams(Some(w))),
            );
        }
        Some(_) => set_text("formnote", "Gewicht nicht ruhig oder leer, bitte noch einmal."),
        None => set_text("formnote", "Noch kein Gewicht gemessen."),
    }
}

/// The filament on the scale as what is left: weight minus empty spool.
fn from_scale() {
    let weight = status(|s| num(s, "weight_g"));
    match (weight, number("f_empty")) {
        (Some(w), Some(empty)) => set_number("f_rest", Some((w - empty).max(0.0))),
        (None, _) => set_text("formnote", "Noch kein Gewicht gemessen."),
        (_, None) => set_text("formnote", "Erst das Leerspulengewicht eintragen oder wiegen."),
    }
}

/// Looks up the empty spool for brand, type and full weight in the SpoolmanDB table.
fn suggest() {
    let found = number("f_full").and_then(|full| empty_spool(&value("f_brand"), &value("f_type"), full));
    SUGGESTION.set(found.map(|(common, ..)| f64::from(common)));
    el("f_usesuggest").set_hidden(found.is_none());
    set_text(
        "f_suggest",
        &match found {
            Some((common, low, high)) if low != high => {
                format!("SpoolmanDB: meist {common} g, Spanne {low}–{high} g")
            }
            Some((common, ..)) => format!("SpoolmanDB: {common} g"),
            None => String::new(),
        },
    );
}

fn use_suggestion() {
    if let Some(g) = SUGGESTION.get() {
        set_number("f_empty", Some(g));
    }
}

/// Most common, lowest and highest empty spool for a brand, material type and full weight;
/// matched as the firmware does, without case and punctuation.
pub fn empty_spool(brand: &str, material: &str, full_g: f64) -> Option<(u16, u16, u16)> {
    let key = |s: &str| -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() };
    let (brand, material) = (key(brand), key(material));
    if brand.is_empty() || !(0.0..65535.0).contains(&full_g) {
        return None;
    }
    let weight = (full_g + 0.5) as u16;
    let find = |m: &str| {
        empty_spools::TABLE
            .iter()
            .find(|&&(b, mm, w, ..)| b == brand && mm == m && w == weight)
            .map(|&(_, _, _, common, low, high)| (common, low, high))
    };
    (!material.is_empty()).then(|| find(&material)).flatten().or_else(|| find(""))
}

async fn write() {
    if status(|s| text(s, "tag_uid")).is_none() {
        return;
    }
    let full = number("f_full");
    let empty = number("f_empty");
    let rest = number("f_rest");
    let data = Object::new();
    let put = |k: &str, v: JsValue| {
        let _ = Reflect::set(&data, &k.into(), &v);
    };
    for (k, id) in [("brand", "f_brand"), ("material_name", "f_name"), ("material_type", "f_type")] {
        let v = value(id);
        if !v.trim().is_empty() {
            put(k, v.trim().into());
        }
    }
    if COLOR_SET.get() {
        put("color", value("f_color").into());
    }
    let numbers = [
        ("full_g", full),
        ("empty_g", empty),
        ("consumed_g", full.zip(rest).map(|(f, r)| (f - r).max(0.0))),
        ("density", number("f_density")),
        ("diameter_mm", number("f_diameter")),
        ("print_temp", number("f_print")),
        ("bed_temp", number("f_bed")),
    ];
    for (k, v) in numbers {
        if let Some(v) = v {
            put(k, v.into());
        }
    }

    let name = [value("f_brand"), value("f_name")].join(" ");
    let mut summary = vec![if name.trim().is_empty() { "ohne Namen".to_string() } else { name.trim().to_string() }];
    summary.extend(full.map(|f| format!("{} g voll", grams(Some(f)))));
    summary.extend(empty.map(|e| format!("Leerspule {} g", grams(Some(e)))));
    summary.extend(rest.map(|r| format!("{} g übrig", grams(Some(r)))));
    let question =
        format!("Tag neu beschreiben?\n\n{}\n\nWas bisher auf dem Tag steht, wird überschrieben.", summary.join(", "));
    if !web_sys::window().unwrap().confirm_with_message(&question).unwrap_or(false) {
        return;
    }
    let Ok(body) = JSON::stringify(&data) else { return };
    let from = status(|s| num(&get(s, "last_program"), "seq")).unwrap_or(0.0);
    PROGRAM_FROM.set(Some(from));
    button("f_write").set_disabled(true);
    set_text("formnote", "Wird geschrieben … Spule nicht bewegen.");
    if post_json("/api/tag", &String::from(body)).await.is_err() {
        set_text("formnote", "Keine Verbindung zur Station.");
        PROGRAM_FROM.set(None);
    }
    // Keeps the status fresh for the next tick
    let _ = fetch_json("/api/status", "GET").await;
}

/// What the station answered to writing the tag, in words.
pub fn program_note(result: Option<&str>, remaining: Option<f64>) -> String {
    match result {
        Some("written") => match remaining {
            Some(r) => format!("Tag beschrieben: {} g übrig.", grams(Some(r))),
            None => "Tag beschrieben.".into(),
        },
        Some("pending") => "Wird geschrieben … Spule nicht bewegen.".into(),
        Some("no_tag" | "tag_gone") => "Kein Tag auf der Waage.".into(),
        Some("write_protected") => {
            "Der Tag ist schreibgeschützt (Hersteller-Tag). Nur das Restgewicht kann gespeichert werden.".into()
        }
        Some("does_not_fit") => "Die Daten passen nicht auf den Tag.".into(),
        Some("no_reader") => "NFC-Leser nicht verfügbar.".into(),
        Some("read_failed") => "Tag konnte nicht gelesen werden.".into(),
        Some("write_failed") => "Schreiben fehlgeschlagen, Spule ruhig liegen lassen und noch einmal.".into(),
        Some("verify_failed") => "Prüfen nach dem Schreiben fehlgeschlagen, bitte noch einmal.".into(),
        Some(other) => format!("Nicht geschrieben ({other})."),
        None => String::new(),
    }
}

/// Why Spoolman gave nothing for the form, in words.
pub fn fill_note(result: Option<&str>) -> String {
    match result {
        Some("no_tag") => "Kein Tag auf der Waage.".into(),
        Some("not_linked") => "Tag mit keiner Spule in Spoolman verknüpft.".into(),
        Some("offline") => "Station ohne Netz.".into(),
        Some("unreachable") => "Spoolman nicht erreichbar.".into(),
        Some("http_error") => "Spoolman hat die Spule nicht geliefert.".into(),
        Some("no_spool_data") => "Spoolman lieferte keine lesbaren Spulendaten.".into(),
        Some(other) => format!("Nichts aus Spoolman ({other})."),
        None => String::new(),
    }
}

fn status<T>(f: impl FnOnce(&JsValue) -> T) -> T {
    STATUS.with(|s| f(&s.borrow()))
}

fn button(id: &str) -> HtmlButtonElement {
    el(id).unchecked_into()
}

pub(crate) fn on_click(id: &str, f: impl FnMut() + 'static) {
    let c = Closure::<dyn FnMut()>::new(f);
    el(id).set_onclick(Some(c.as_ref().unchecked_ref()));
    c.forget();
}

pub(crate) fn on_input(id: &str, f: impl FnMut() + 'static) {
    let c = Closure::<dyn FnMut()>::new(f);
    el(id).set_oninput(Some(c.as_ref().unchecked_ref()));
    c.forget();
}

/// The `value` of an input or select.
pub(crate) fn value(id: &str) -> String {
    Reflect::get(&el(id), &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default()
}

pub(crate) fn set_value(id: &str, v: &str) {
    let _ = Reflect::set(&el(id), &"value".into(), &v.into());
}

/// A number field; a comma works as the decimal point too.
fn number(id: &str) -> Option<f64> {
    value(id).trim().replace(',', ".").parse().ok().filter(|v: &f64| v.is_finite() && *v >= 0.0)
}

/// Whole grams or degrees; empty for `None`.
fn set_number(id: &str, v: Option<f64>) {
    set_value(id, &v.map(|v| grams(Some(v))).unwrap_or_default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_spool_table() {
        assert_eq!(empty_spool("eSun", "PLA", 1000.0), Some((170, 153, 240)));
        assert_eq!(empty_spool("Bambu Lab", "", 1000.0), Some((250, 250, 250)));
        assert_eq!(empty_spool("Polymaker", "PLA", 1000.0), Some((140, 140, 250)));
        assert_eq!(empty_spool("Nobody", "PLA", 1000.0), None);
        assert_eq!(empty_spool("", "PLA", 1000.0), None);
    }
}
