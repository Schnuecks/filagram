//! The form "Tag beschreiben": writes a tag of the station's own, from what the tag says,
//! what Spoolman says or by hand. The empty spool can be weighed on the station or taken
//! from the SpoolmanDB table built into the page, so nothing but the station is needed.

use std::cell::{Cell, RefCell};

use js_sys::{Array, JSON, Object, Reflect};
use openprinttag::MAIN_FIELDS;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlButtonElement;

use crate::{el, esc, fetch_json, get, grams, i18n, num, post_json, set_text, storage_get, storage_set, text};

const TEMPLATES_KEY: &str = "spoolstation_templates";
const MAX_TEMPLATES: usize = 8;
/// The inputs that hold the data for the tag.
const FIELDS: [&str; 11] = [
    "f_brand",
    "f_name",
    "f_type",
    "f_color",
    "f_full",
    "f_empty",
    "f_rest",
    "f_print",
    "f_bed",
    "f_density",
    "f_diameter",
];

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
    /// The tag whose data fills the form, from the tag itself or from its spool in Spoolman.
    static FORM_TAG: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The form was changed since it was filled.
    static EDITED: Cell<bool> = const { Cell::new(false) };
    /// The spool number was typed in, so the status does not overwrite it.
    static SPOOL_TYPED: Cell<bool> = const { Cell::new(false) };
    /// The form waits for a settled weight to fill in.
    static SETTLING: Cell<bool> = const { Cell::new(false) };
    /// The spool list from Spoolman is being loaded.
    static LIST_LOADING: Cell<bool> = const { Cell::new(false) };
    /// The tag the spool number was filled in for.
    static SPOOL_TAG: RefCell<Option<String>> = const { RefCell::new(None) };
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
    on_click("f_clear", clear_form);
    on_click("f_tplsave", save_template);
    on_click("f_tpldel", delete_template);
    on_change("f_tpl", apply_selected_template);
    on_click("f_fromtag", from_tag);
    on_click("f_link", || spawn_local(link(false)));
    on_input("f_spool", || SPOOL_TYPED.set(true));
    crate::pick::start(|_| SPOOL_TYPED.set(true));
    on_click("f_weigh", weigh);
    on_click("f_usesuggest", use_suggestion);
    on_click("f_fromscale", from_scale);
    on_click("f_write", || spawn_local(write()));
    for id in FIELDS {
        on_input(id, move || {
            EDITED.set(true);
            match id {
                "f_brand" | "f_type" | "f_full" => suggest(),
                "f_color" => COLOR_SET.set(true),
                _ => {}
            }
        });
    }
    render_templates("");
}

/// Refreshes translated form elements after a language change.
pub fn on_lang_change() {
    render_templates(&value("f_tpl"));
    suggest();
    crate::pick::show(&value("f_spool"));
    set_text(
        "f_spoollabel",
        if el("f_pick").hidden() { i18n::pick(i18n::F_SPOOL_NR) } else { i18n::pick(i18n::F_SPOOL_WORD) },
    );
}

/// A tag write or a Spoolman request is under way.
pub fn busy() -> bool {
    PROGRAM_FROM.get().is_some() || FILL_FROM.get().is_some() || SETTLING.get()
}

/// The station restarted, so open requests get no answer any more.
pub fn forget_requests() {
    if PROGRAM_FROM.take().is_some() || FILL_FROM.take().is_some() {
        set_text("formnote", i18n::pick(i18n::RESTARTED));
    }
}

/// Brings the form up to date with a new status.
pub fn tick(s: &JsValue, other_busy: bool) {
    STATUS.with(|st| *st.borrow_mut() = s.clone());
    let tag = text(s, "tag_uid");
    let sm = get(s, "spoolman");
    spool_row(&sm, tag.as_deref());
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
        if result.as_deref() == Some("written") {
            filled_for(tag.clone());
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
        let id = num(&fill, "spool_id");
        match result.as_deref() {
            Some(r @ ("filled" | "linked")) => {
                let data = get(&fill, "data");
                apply(&data);
                filled_for(tag.clone());
                SPOOL_TYPED.set(false);
                let id = id.map(|id| format!(" {}", i18n::fmt1(i18n::SPOOL_NUM, &format!("{id}")))).unwrap_or_default();
                let what =
                    if r == "linked" { i18n::pick(i18n::F_LINKED_HEAD) } else { i18n::pick(i18n::F_FILLED_HEAD) };
                // What is left comes from the scale once it settled, not from what Spoolman
                // counted, so the form shows the same number as the net weight at the top
                let counted = number("f_rest");
                let head = format!("{what}{id}.");
                match num(&data, "empty_g") {
                    Some(empty) if s.is_object() && num(s, "weight_g").is_some_and(|w| w > empty) => {
                        let full = num(&data, "full_g");
                        spawn_local(async move {
                            if let Some(now) = settled_weight().await {
                                let w = num(&now, "weight_g").unwrap_or(empty);
                                let rest = (w - empty).max(0.0).min(full.unwrap_or(f64::MAX));
                                set_number("f_rest", Some(rest));
                                let counted = match counted {
                                    Some(c) if (rest - c).abs() >= 1.0 => {
                                        i18n::fmt1(i18n::F_SM_COUNTED, &grams(Some(c)))
                                    }
                                    _ => String::new(),
                                };
                                set_text(
                                    "formnote",
                                    &i18n::fmt3(i18n::F_FILLED_SCALE, &head, &grams(Some(rest)), &counted),
                                );
                            } else {
                                set_text("formnote", &i18n::fmt1(i18n::F_FILLED_UNSETTLED, &head));
                            }
                        });
                    }
                    _ => set_text("formnote", &i18n::fmt1(i18n::F_FILLED_CHECK, &head)),
                }
            }
            Some("conflict") => {
                let holder = id
                    .map(|id| i18n::fmt1(i18n::SPOOL_NUM, &format!("{id}")))
                    .unwrap_or_else(|| i18n::pick(i18n::F_A_FILAMENT).into());
                let question = i18n::fmt2(i18n::F_CONFLICT_Q, &holder, &value("f_spool"));
                if web_sys::window().unwrap().confirm_with_message(&question).unwrap_or(false) {
                    spawn_local(link(true));
                } else {
                    set_text("formnote", &i18n::fmt1(i18n::F_CONFLICT_KEPT, &holder));
                }
            }
            _ => set_text("formnote", &fill_note(result.as_deref())),
        }
    }

    let spool = get(s, "spool");
    // Another spool than the one the form was filled for: take over its data, unless
    // something was typed in
    let mut other_spool = tag.is_some() && FORM_TAG.with_borrow(|t| t.is_some() && *t != tag);
    if other_spool && spool.is_object() && !EDITED.get() && !busy() && !other_busy {
        from_tag();
        other_spool = false;
    }
    let write_protected = spool.is_object() && get(&spool, "write_protected").as_bool() == Some(true);
    button("f_link").set_disabled(busy() || other_busy || tag.is_none());
    button("f_write").set_disabled(busy() || other_busy || tag.is_none() || write_protected);
    for id in ["f_weigh", "f_fromscale"] {
        button(id).set_disabled(busy() || num(s, "weight_g").is_none());
    }
    if tag.is_none() && !busy() {
        set_text("f_tagnote", i18n::pick(i18n::F_NEED_TAG));
    } else if write_protected && !busy() {
        set_text("f_tagnote", i18n::pick(i18n::F_PROTECTED_SHORT));
    } else if other_spool {
        set_text("f_tagnote", i18n::pick(i18n::F_OTHER_SPOOL));
    } else {
        set_text("f_tagnote", "");
    }
}

/// The form now holds the data for `tag`, unchanged.
fn filled_for(tag: Option<String>) {
    FORM_TAG.set(tag);
    EDITED.set(false);
}

/// Opening the form fills it from the tag, if it is still empty.
/// Opens "Tag beschreiben", with `scroll` also bringing it into view.
pub fn open_card(scroll: bool) {
    let card: web_sys::HtmlDetailsElement = el("tagcard").unchecked_into();
    if !card.open() {
        card.set_open(true);
        opened();
    }
    if scroll {
        card.scroll_into_view();
    }
}

fn opened() {
    if value("f_brand").is_empty() && value("f_name").is_empty() {
        from_tag();
    }
    let configured = status(|s| get(&get(s, "spoolman"), "configured").as_bool() == Some(true));
    if configured && !LIST_LOADING.get() {
        spawn_local(load_list());
    }
}

/// Loads the spools from Spoolman into the choice; the number field stays if that fails.
async fn load_list() {
    LIST_LOADING.set(true);
    if el("f_pick").hidden() && el("f_spool").hidden() {
        el("f_spool").set_hidden(false);
    }
    el("f_picktext").set_text_content(Some(i18n::pick(i18n::F_LOADING_LIST)));
    let mut list = JsValue::NULL;
    if post_json("/api/spoolman/list", "").await.is_ok() {
        // The station fetches it a page at a time over the network; that takes a few seconds
        for _ in 0..90 {
            crate::sleep(700).await;
            match fetch_json("/api/spoolman/list", "GET").await {
                Ok(l) if text(&l, "state").as_deref() == Some("loading") => {}
                Ok(l) => {
                    list = l;
                    break;
                }
                Err(_) => {}
            }
        }
    }
    LIST_LOADING.set(false);
    let spools: Vec<JsValue> = get(&list, "spools").dyn_into::<Array>().map(|a| a.iter().collect()).unwrap_or_default();
    if text(&list, "state").as_deref() != Some("ready") || spools.is_empty() {
        el("f_pick").set_hidden(true);
        el("f_spool").set_hidden(false);
        set_text("f_spoollabel", i18n::pick(i18n::F_SPOOL_NR));
        return;
    }
    // By spool number, as Spoolman counts them
    let mut items: Vec<(f64, crate::pick::Item)> = spools
        .iter()
        .filter_map(|s| {
            let id = num(s, "id")?;
            let name = [text(s, "vendor"), text(s, "name")].into_iter().flatten().collect::<Vec<_>>().join(" ");
            let mut label = format!("#{id}");
            for part in [Some(name), text(s, "material")].into_iter().flatten().filter(|p| !p.is_empty()) {
                label += &format!(" · {part}");
            }
            if let Some(r) = num(s, "remaining_g") {
                label += &format!(" · {} g", grams(Some(r)));
            }
            Some((id, crate::pick::Item { id: format!("{id}"), label, color: text(s, "color") }))
        })
        .collect();
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    crate::pick::set_items(items.into_iter().map(|(_, item)| item).collect());
    el("f_pick").set_hidden(false);
    el("f_spool").set_hidden(true);
    set_text("f_spoollabel", i18n::pick(i18n::F_SPOOL_WORD));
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
    filled_for(status(|s| text(s, "tag_uid")));
    set_text("formnote", i18n::pick(i18n::F_FROM_TAG_OK));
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
    set_number("f_rest", num(d, "rest_g").or_else(|| full.map(|f| (f - num(d, "consumed_g").unwrap_or(0.0)).max(0.0))));
    set_number("f_print", num(d, "print_temp"));
    set_number("f_bed", num(d, "bed_temp"));
    set_value("f_density", &num(d, "density").map(|v| format!("{v}")).unwrap_or_default());
    set_value("f_diameter", &num(d, "diameter_mm").map(|v| format!("{v}")).unwrap_or_else(|| "1.75".into()));
    suggest();
}

fn clear_form() {
    for id in ["f_brand", "f_name", "f_type", "f_full", "f_empty", "f_rest", "f_print", "f_bed", "f_density"] {
        set_value(id, "");
    }
    set_value("f_color", "#808080");
    COLOR_SET.set(false);
    set_value("f_diameter", "1.75");
    set_value("f_tpl", "");
    el("f_tpldel").set_hidden(true);
    filled_for(None);
    suggest();
    set_text("formnote", i18n::pick(i18n::F_CLEARED));
}

fn load_templates() -> Array {
    storage_get(TEMPLATES_KEY)
        .and_then(|raw| JSON::parse(&raw).ok())
        .and_then(|v| v.dyn_into::<Array>().ok())
        .unwrap_or_default()
}

fn save_templates(arr: &Array) {
    if let Ok(json) = JSON::stringify(arr) {
        storage_set(TEMPLATES_KEY, &String::from(json));
    }
}

fn render_templates(selected: &str) {
    let arr = load_templates();
    let mut html = format!(r#"<option value="">{}</option>"#, esc(i18n::pick(i18n::F_TPL_CHOOSE)));
    for i in 0..arr.length() {
        let entry = arr.get(i);
        if let Some(label) = text(&entry, "label") {
            let sel = if label == selected { " selected" } else { "" };
            html += &format!(r#"<option value="{0}"{sel}>{0}</option>"#, esc(&label));
        }
    }
    el("f_tpl").set_inner_html(&html);
    if !selected.is_empty() {
        set_value("f_tpl", selected);
    }
    el("f_tpldel").set_hidden(value("f_tpl").is_empty());
}

fn save_template() {
    let label = template_label(&value("f_brand"), &value("f_name"), &value("f_type"));
    if label.is_empty() {
        set_text("formnote", i18n::pick(i18n::F_TPL_NEED));
        return;
    }
    let data = form_object(true);
    let entry = Object::new();
    let _ = Reflect::set(&entry, &"label".into(), &label.as_str().into());
    let _ = Reflect::set(&entry, &"data".into(), &data);

    let old = load_templates();
    let next = Array::new();
    next.push(&entry);
    for i in 0..old.length() {
        if next.length() as usize >= MAX_TEMPLATES {
            break;
        }
        let item = old.get(i);
        if text(&item, "label").as_deref() != Some(label.as_str()) {
            next.push(&item);
        }
    }
    save_templates(&next);
    render_templates(&label);
    set_text("formnote", &i18n::fmt1(i18n::F_TPL_SAVED, &label));
}

fn apply_selected_template() {
    let selected = value("f_tpl");
    el("f_tpldel").set_hidden(selected.is_empty());
    if selected.is_empty() {
        return;
    }
    let arr = load_templates();
    for i in 0..arr.length() {
        let item = arr.get(i);
        if text(&item, "label").as_deref() == Some(selected.as_str()) {
            apply(&get(&item, "data"));
            filled_for(None);
            set_text("formnote", &i18n::fmt1(i18n::F_TPL_LOADED, &selected));
            return;
        }
    }
}

fn delete_template() {
    let selected = value("f_tpl");
    if selected.is_empty() {
        return;
    }
    let old = load_templates();
    let next = Array::new();
    for i in 0..old.length() {
        let item = old.get(i);
        if text(&item, "label").as_deref() != Some(selected.as_str()) {
            next.push(&item);
        }
    }
    save_templates(&next);
    render_templates("");
    set_text("formnote", &i18n::fmt1(i18n::F_TPL_DELETED, &selected));
}

fn template_label(brand: &str, name: &str, kind: &str) -> String {
    let parts: Vec<&str> = [brand.trim(), name.trim()].into_iter().filter(|s| !s.is_empty()).collect();
    if !parts.is_empty() {
        return parts.join(" ");
    }
    kind.trim().into()
}

fn form_object(for_template: bool) -> Object {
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
        // Nothing entered as left means full, as the empty field says
        ("consumed_g", if for_template { None } else { full.map(|f| (f - rest.unwrap_or(f)).max(0.0)) }),
        ("rest_g", if for_template { rest } else { None }),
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
    data
}

/// The row "Spule Nr.": shown with Spoolman set up, in place of the templates; holds the
/// spool the tag is linked to until a number is typed in.
fn spool_row(sm: &JsValue, tag: Option<&str>) {
    let configured = get(sm, "configured").as_bool() == Some(true);
    el("f_sm").set_hidden(!configured);
    // With Spoolman the spool number brings the data; templates are for standalone use
    el("f_tplbox").set_hidden(configured);
    if !configured {
        return;
    }
    let linked = match text(sm, "lookup").as_deref() {
        Some("linked") => num(sm, "spool_id"),
        _ => None,
    };
    let tag = tag.map(String::from);
    if SPOOL_TAG.with_borrow(|t| *t != tag) {
        SPOOL_TAG.set(tag.clone());
        SPOOL_TYPED.set(false);
    }
    if !SPOOL_TYPED.get() {
        set_value("f_spool", &linked.map(|id| format!("{id}")).unwrap_or_default());
        crate::pick::show(&value("f_spool"));
    }
    let typed = spool_number();
    let same = typed.is_some() && typed == linked;
    set_text("f_link", if same { i18n::pick(i18n::APPLY_BTN) } else { i18n::pick(i18n::LINK_BTN) });
    let hint = match (tag, text(sm, "lookup").as_deref(), linked) {
        (None, _, _) => i18n::pick(i18n::F_HINT_NO_TAG).into(),
        (Some(_), _, Some(id)) if same => i18n::fmt1(i18n::F_HINT_SAME, &format!("{id}")),
        (Some(_), _, Some(id)) => i18n::fmt1(i18n::F_HINT_DIFF, &format!("{id}")),
        (Some(_), Some("unlinked"), None) => i18n::pick(i18n::F_HINT_UNLINKED).into(),
        (Some(_), Some("pending"), None) => i18n::pick(i18n::F_HINT_ASKING).into(),
        (Some(_), _, None) => i18n::pick(i18n::F_HINT_UNREACH).into(),
    };
    set_text("f_spoolhint", &hint);
}

/// The spool number typed in, if it is one.
fn spool_number() -> Option<f64> {
    value("f_spool").trim().parse::<f64>().ok().filter(|n| n.fract() == 0.0 && *n >= 1.0)
}

/// Fetches the spool for the form; a typed-in spool gets the tag on the scale first.
/// `take_over` moves a tag that another spool or a filament holds.
async fn link(take_over: bool) {
    let body = match spool_number() {
        Some(n) => format!(r#"{{"spool":{n},"move":{take_over}}}"#),
        None if value("f_spool").trim().is_empty() => String::new(),
        None => {
            set_text("formnote", i18n::pick(i18n::F_CHOOSE_SPOOL_ERR));
            return;
        }
    };
    let from = status(|s| num(&get(s, "spoolman_fill"), "seq")).unwrap_or(0.0);
    FILL_FROM.set(Some(from));
    set_text("formnote", i18n::pick(i18n::F_HINT_ASKING));
    if post_json("/api/spoolman/fill", &body).await.is_err() {
        set_text("formnote", i18n::pick(i18n::NO_CONNECTION));
        FILL_FROM.set(None);
    }
}

/// The weight on the scale as the empty spool.
fn weigh() {
    spawn_local(async {
        let Some(now) = settled_weight().await else {
            return;
        };
        match num(&now, "weight_g") {
            Some(w) if w > 0.0 => {
                set_number("f_empty", Some(w));
                EDITED.set(true);
                set_text("formnote", &i18n::fmt1(i18n::F_WEIGHED_EMPTY, &grams(Some(w))));
            }
            Some(_) => set_text("formnote", i18n::pick(i18n::F_SCALE_EMPTY)),
            None => set_text("formnote", i18n::pick(i18n::W_NO_WEIGHT)),
        }
    });
}

/// The filament on the scale as what is left: weight minus empty spool.
fn from_scale() {
    let Some(empty) = number("f_empty") else {
        set_text("formnote", i18n::pick(i18n::F_NEED_EMPTY));
        return;
    };
    spawn_local(async move {
        let Some(now) = settled_weight().await else {
            return;
        };
        match num(&now, "weight_g") {
            Some(w) => {
                set_number("f_rest", Some((w - empty).max(0.0)));
                EDITED.set(true);
                set_text("formnote", &i18n::fmt1(i18n::F_FROM_SCALE_OK, &grams(Some((w - empty).max(0.0)))));
            }
            None => set_text("formnote", i18n::pick(i18n::W_NO_WEIGHT)),
        }
    });
}

/// The status once the weight settled, with the form locked meanwhile.
async fn settled_weight() -> Option<JsValue> {
    SETTLING.set(true);
    let now = crate::wait_settled("formnote").await;
    SETTLING.set(false);
    now
}

/// Looks up the empty spool for brand, type and full weight in the SpoolmanDB table.
fn suggest() {
    // A linked Spoolman spool brings its own empty weight; a second one from the table only confuses
    let from_spoolman = status(|s| {
        let sm = get(s, "spoolman");
        text(&sm, "lookup").as_deref() == Some("linked") && num(&sm, "empty_g").is_some()
    });
    let found = number("f_full")
        .filter(|_| !from_spoolman)
        .and_then(|full| empty_spool(&value("f_brand"), &value("f_type"), full));
    SUGGESTION.set(found.map(|(common, ..)| f64::from(common)));
    el("f_usesuggest").set_hidden(found.is_none());
    set_text(
        "f_suggest",
        &match found {
            Some((common, low, high)) if low != high => {
                i18n::fmt3(i18n::F_SUGGEST_RANGE, &format!("{common}"), &format!("{low}"), &format!("{high}"))
            }
            Some((common, ..)) => format!("SpoolmanDB: {common} g"),
            None => String::new(),
        },
    );
}

fn use_suggestion() {
    if let Some(g) = SUGGESTION.get() {
        set_number("f_empty", Some(g));
        EDITED.set(true);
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
    let Some(uid) = status(|s| text(s, "tag_uid")).filter(|_| !busy()) else {
        return;
    };
    let full = number("f_full");
    let new = summary(&value("f_brand"), &value("f_name"), full, number("f_empty"), number("f_rest").or(full));
    let p = status(|s| get(s, "spool"));
    let keep = p.is_object() && same_filament(&p);
    let question = if p.is_object() {
        let on_tag = |key| text(&p, key).unwrap_or_default();
        let empty = num(&p, "container_g").filter(|_| on_tag("container_source") == "tag");
        let old =
            summary(&on_tag("brand"), &on_tag("material_name"), num(&p, "full_g"), empty, num(&p, "tag_remaining_g"));
        let change = if old == new { new } else { format!("{old}\n→ {new}") };
        i18n::fmt1(if keep { i18n::F_CHANGE_Q } else { i18n::F_REPLACE_Q }, &change)
    } else {
        i18n::fmt1(i18n::F_OVERWRITE_Q, &new)
    };
    if !web_sys::window().unwrap().confirm_with_message(&question).unwrap_or(false) {
        return;
    }
    let data = form_object(false);
    // The tag this was confirmed for, in case another spool lies there by now
    let _ = Reflect::set(&data, &"uid".into(), &uid.into());
    let _ = Reflect::set(&data, &"keep".into(), &keep.into());
    let Ok(body) = JSON::stringify(&data) else { return };
    let from = status(|s| num(&get(s, "last_program"), "seq")).unwrap_or(0.0);
    PROGRAM_FROM.set(Some(from));
    button("f_write").set_disabled(true);
    set_text("formnote", i18n::pick(i18n::F_WRITING));
    if post_json("/api/tag", &String::from(body)).await.is_err() {
        set_text("formnote", i18n::pick(i18n::NO_CONNECTION));
        PROGRAM_FROM.set(None);
    }
    // Keeps the status fresh for the next tick
    let _ = fetch_json("/api/status", "GET").await;
}

/// A spool in one line for the question before writing.
fn summary(brand: &str, name: &str, full: Option<f64>, empty: Option<f64>, rest: Option<f64>) -> String {
    let name = template_label(brand, name, "");
    let mut parts = vec![if name.is_empty() { i18n::pick(i18n::F_UNNAMED).into() } else { name }];
    parts.extend(full.map(|f| i18n::fmt1(i18n::F_SUM_FULL, &grams(Some(f)))));
    parts.extend(empty.map(|e| i18n::fmt1(i18n::F_SUM_EMPTY, &grams(Some(e)))));
    parts.extend(rest.map(|r| i18n::fmt1(i18n::F_SUM_REST, &grams(Some(r)))));
    parts.join(", ")
}

/// The form describes the filament on the tag, so what else the tag holds stays true.
fn same_filament(spool: &JsValue) -> bool {
    [("brand", "f_brand"), ("material_name", "f_name"), ("material_type", "f_type")]
        .iter()
        .all(|(key, id)| agrees(&text(spool, key).unwrap_or_default(), &value(id)))
}

/// Whether two names go together: the same but for case, or one of them says nothing.
fn agrees(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim(), b.trim());
    a.is_empty() || b.is_empty() || a.to_lowercase() == b.to_lowercase()
}

/// What the station answered to writing the tag, in words.
pub fn program_note(result: Option<&str>, remaining: Option<f64>) -> String {
    match result {
        Some("written") => match remaining {
            Some(r) => i18n::fmt1(i18n::P_WRITTEN_REM, &grams(Some(r))),
            None => i18n::pick(i18n::P_WRITTEN).into(),
        },
        Some("pending") => i18n::pick(i18n::F_WRITING).into(),
        Some("no_tag") => i18n::pick(i18n::W_NO_TAG).into(),
        Some("tag_gone") => i18n::pick(i18n::W_TAG_GONE).into(),
        Some("other_tag") => i18n::pick(i18n::P_OTHER_TAG).into(),
        Some("no_aux") => i18n::pick(i18n::W_NO_AUX).into(),
        Some("aux_full") => i18n::pick(i18n::W_AUX_FULL).into(),
        Some("write_protected") => i18n::pick(i18n::P_PROTECTED).into(),
        Some("does_not_fit") => i18n::pick(i18n::P_NO_FIT).into(),
        Some("no_reader") => i18n::pick(i18n::W_NO_READER).into(),
        Some("read_failed") => i18n::pick(i18n::W_READ_FAILED).into(),
        Some("write_failed") => i18n::pick(i18n::W_WRITE_FAILED).into(),
        Some("verify_failed") => i18n::pick(i18n::W_VERIFY_FAILED).into(),
        Some(other) => i18n::fmt1(i18n::W_OTHER, other),
        None => String::new(),
    }
}

/// Why Spoolman gave nothing for the form, in words.
pub fn fill_note(result: Option<&str>) -> String {
    match result {
        Some("no_tag") => i18n::pick(i18n::W_NO_TAG).into(),
        Some("not_linked") => i18n::pick(i18n::FILL_NOT_LINKED).into(),
        Some("no_spool") => i18n::pick(i18n::FILL_NO_SPOOL).into(),
        Some("not_configured") => i18n::pick(i18n::FILL_NOT_CFG).into(),
        Some("offline") => i18n::pick(i18n::FILL_OFFLINE).into(),
        Some("unreachable") => i18n::pick(i18n::FILL_UNREACH).into(),
        Some("http_error") => i18n::pick(i18n::FILL_HTTP_ERR).into(),
        Some("no_spool_data") => i18n::pick(i18n::FILL_NO_DATA).into(),
        Some(other) => i18n::fmt1(i18n::FILL_OTHER, other),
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

fn on_change(id: &str, f: impl FnMut() + 'static) {
    let c = Closure::<dyn FnMut()>::new(f);
    el(id).set_onchange(Some(c.as_ref().unchecked_ref()));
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

    #[test]
    fn names_that_agree() {
        assert!(agrees("Prusament", "prusament "));
        assert!(agrees("", "PLA"));
        assert!(agrees("PLA", ""));
        assert!(!agrees("Prusament", "Polymaker"));
    }

    #[test]
    fn summaries() {
        i18n::set_lang(i18n::Lang::En);
        assert_eq!(
            summary("Prusament", "PLA", Some(1000.0), Some(193.0), Some(812.4)),
            "Prusament PLA, 1000 g full, empty spool 193 g, 812 g left"
        );
        assert_eq!(summary("", " ", None, None, None), "unnamed");
    }

    #[test]
    fn template_labels() {
        assert_eq!(template_label("Prusament", "Galaxy Black", "PLA"), "Prusament Galaxy Black");
        assert_eq!(template_label("", "Matte Black", "PLA"), "Matte Black");
        assert_eq!(template_label("", "", "PETG"), "PETG");
        assert_eq!(template_label("  ", " ", ""), "");
    }
}
