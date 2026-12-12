//! The spool choice on the form: a list with a colour swatch per spool, which a plain
//! `<select>` cannot show. A search field on top narrows it down; arrow keys, Enter and
//! Escape work as in a select.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use web_sys::{Element, Event, HtmlElement, KeyboardEvent};

use crate::form::{set_value, value};
use crate::{el, esc, i18n};

/// One spool in the list.
pub struct Item {
    pub id: String,
    pub label: String,
    /// `rrggbb` or `rrggbbaa`, as Spoolman has it.
    pub color: Option<String>,
}

/// What happens when a spool is picked.
type Chosen = Rc<dyn Fn(String)>;

thread_local! {
    static ITEMS: RefCell<Vec<Item>> = const { RefCell::new(Vec::new()) };
    static CHOSEN: RefCell<Option<Chosen>> = const { RefCell::new(None) };
}

/// Wires up the list; `chosen` gets the id of a spool picked from it.
pub fn start(chosen: impl Fn(String) + 'static) {
    CHOSEN.set(Some(Rc::new(chosen)));
    crate::form::on_click("f_pickbtn", || if is_open() { close(true) } else { open() });
    crate::form::on_input("f_pickq", render);

    let on_click = Closure::<dyn FnMut(Event)>::new(|e: Event| {
        if let Some(id) = item_of(&e) {
            choose(id);
        }
    });
    el("f_picklist").set_onclick(Some(on_click.as_ref().unchecked_ref()));
    on_click.forget();

    let on_key = Closure::<dyn FnMut(KeyboardEvent)>::new(|e: KeyboardEvent| keys(&e));
    el("f_pick").set_onkeydown(Some(on_key.as_ref().unchecked_ref()));
    on_key.forget();

    // A click anywhere else closes the list
    let outside = Closure::<dyn FnMut(Event)>::new(|e: Event| {
        let inside =
            e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.closest("#f_pick").ok().flatten());
        if inside.is_none() && is_open() {
            close(false);
        }
    });
    let _ = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .add_event_listener_with_callback("mousedown", outside.as_ref().unchecked_ref());
    outside.forget();
}

pub fn set_items(items: Vec<Item>) {
    ITEMS.set(items);
    show(&value("f_spool"));
    if is_open() {
        render();
    }
}

/// Shows spool `id` on the button (nothing chosen for an empty or unknown id).
pub fn show(id: &str) {
    let (label, color) = ITEMS.with_borrow(|items| match items.iter().find(|i| i.id == id) {
        Some(i) => (i.label.clone(), i.color.clone()),
        None => (i18n::pick(i18n::PICK_CHOOSE).into(), None),
    });
    el("f_picktext").set_text_content(Some(&label));
    let dot = el("f_pickdot");
    let _ = dot.set_attribute("style", &swatch_style(color.as_deref()));
    dot.set_class_name(if color.is_some() { "swatch" } else { "swatch none" });
}

fn is_open() -> bool {
    !el("f_pickpop").hidden()
}

fn open() {
    set_value("f_pickq", "");
    render();
    el("f_pickpop").set_hidden(false);
    let _ = el("f_pickbtn").set_attribute("aria-expanded", "true");
    focus("f_pickq");
}

fn close(back_to_button: bool) {
    el("f_pickpop").set_hidden(true);
    let _ = el("f_pickbtn").set_attribute("aria-expanded", "false");
    if back_to_button {
        focus("f_pickbtn");
    }
}

fn choose(id: String) {
    set_value("f_spool", &id);
    show(&id);
    close(true);
    if let Some(chosen) = CHOSEN.with_borrow(Clone::clone) {
        chosen(id);
    }
}

/// The spools that match the search, with the chosen one marked.
fn render() {
    let query = value("f_pickq").trim().to_lowercase();
    let chosen = value("f_spool");
    let mut html = String::new();
    ITEMS.with_borrow(|items| {
        for i in items.iter().filter(|i| query.is_empty() || i.label.to_lowercase().contains(&query)) {
            let class = if i.color.is_some() { "swatch" } else { "swatch none" };
            html += &format!(
                r#"<li role="option" tabindex="-1" data-id="{}" aria-selected="{}"><span class="{class}" style="{}"></span>{}</li>"#,
                esc(&i.id),
                i.id == chosen,
                swatch_style(i.color.as_deref()),
                esc(&i.label)
            );
        }
    });
    if html.is_empty() {
        html = format!(r#"<li class="empty">{}</li>"#, esc(i18n::pick(i18n::PICK_EMPTY)));
    }
    el("f_picklist").set_inner_html(&html);
}

fn keys(e: &KeyboardEvent) {
    if !is_open() {
        if e.key() == "ArrowDown" {
            e.prevent_default();
            open();
        }
        return;
    }
    let active = web_sys::window().unwrap().document().unwrap().active_element();
    let on_item = active.as_ref().filter(|a| a.tag_name() == "LI");
    match e.key().as_str() {
        "Escape" => {
            e.prevent_default();
            close(true);
        }
        "ArrowDown" => {
            e.prevent_default();
            let next = match on_item {
                Some(li) => li.next_element_sibling(),
                None => el("f_picklist").first_element_child(),
            };
            focus_item(next);
        }
        "ArrowUp" => {
            e.prevent_default();
            match on_item.and_then(Element::previous_element_sibling) {
                Some(prev) => focus_item(Some(prev)),
                None => focus("f_pickq"),
            }
        }
        "Enter" => {
            e.prevent_default();
            let item = on_item.cloned().or_else(|| el("f_picklist").first_element_child());
            if let Some(id) = item.and_then(|li| li.get_attribute("data-id")) {
                choose(id);
            }
        }
        _ => {}
    }
}

fn item_of(e: &Event) -> Option<String> {
    let target = e.target()?.dyn_into::<Element>().ok()?;
    target.closest("li[data-id]").ok().flatten()?.get_attribute("data-id")
}

fn focus_item(li: Option<Element>) {
    if let Some(li) = li.and_then(|l| l.dyn_into::<HtmlElement>().ok()) {
        let _ = li.focus();
    }
}

fn focus(id: &str) {
    let _ = el(id).focus();
}

/// The swatch colour; only hex digits get into the style.
fn swatch_style(color: Option<&str>) -> String {
    match color.map(|c| c.trim_start_matches('#')) {
        Some(c) if matches!(c.len(), 6 | 8) && c.bytes().all(|b| b.is_ascii_hexdigit()) => {
            format!("background:#{}", &c[..6])
        }
        _ => String::new(),
    }
}
