//! What the station writes to a tag of its own: the fields of the form on the web page,
//! which Spoolman can fill in. Weights in grams, temperatures in °C.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use openprinttag::{AUX_FIELDS, Change, EnumValue, Field, FieldDef, FieldValue, MAIN_FIELDS, Tag};

use crate::json;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct TagData {
    pub brand: Option<String>,
    pub material_name: Option<String>,
    /// Abbreviation from the OpenPrintTag material types, `PLA`, `PETG` …
    pub material_type: Option<String>,
    /// `#rrggbb` or `#rrggbbaa`.
    pub color: Option<String>,
    /// Filament on a full spool.
    pub full_g: Option<f64>,
    pub empty_g: Option<f64>,
    /// Filament used up so far.
    pub consumed_g: Option<f64>,
    pub density: Option<f64>,
    pub diameter_mm: Option<f64>,
    pub print_temp: Option<f64>,
    pub bed_temp: Option<f64>,
}

impl TagData {
    /// From the JSON the web page posts, with the member names of [`TagData::write_json`].
    pub fn from_json(obj: &str) -> TagData {
        let text = |key| json::string(obj, key).map(|s| String::from(s.trim())).filter(|s| !s.is_empty());
        let num = |key| json::number(obj, key).filter(|v| v.is_finite() && *v >= 0.0);
        TagData {
            brand: text("brand"),
            material_name: text("material_name"),
            material_type: text("material_type"),
            color: text("color"),
            full_g: num("full_g"),
            empty_g: num("empty_g"),
            consumed_g: num("consumed_g"),
            density: num("density"),
            diameter_mm: num("diameter_mm"),
            print_temp: num("print_temp"),
            bed_temp: num("bed_temp"),
        }
    }

    /// The fields for the main and the aux section.
    pub fn fields(&self) -> (Vec<Field>, Vec<Field>) {
        let mut main = Vec::new();
        let mut add = |name: &str, value: FieldValue| {
            let value = match value {
                FieldValue::String(s) => {
                    let max = def(name).and_then(|d| d.max_length).map_or(usize::MAX, |m| m as usize);
                    FieldValue::String(cut(&s, max).into())
                }
                v => v,
            };
            main.extend(Field::new(MAIN_FIELDS, name, value));
        };
        let positive = |v: Option<f64>| v.filter(|v| *v > 0.0);

        if let Some(fff) = def("material_class").and_then(|d| d.item("FFF")) {
            add("material_class", FieldValue::Enum(fff));
        }
        if let Some(t) = self.material_type.as_deref().and_then(material_type) {
            add("material_type", FieldValue::Enum(t));
        }
        if let Some(b) = &self.brand {
            add("brand_name", FieldValue::String(b.clone()));
        }
        if let Some(n) = &self.material_name {
            add("material_name", FieldValue::String(n.clone()));
        }
        if let Some(c) = self.color.as_deref().and_then(rgba) {
            add("primary_color", FieldValue::ColorRgba(c));
        }
        if let Some(w) = positive(self.full_g) {
            add("nominal_netto_full_weight", FieldValue::Number(w));
            add("actual_netto_full_weight", FieldValue::Number(w));
        }
        if let Some(w) = self.empty_g {
            add("empty_container_weight", FieldValue::Number(w.round_whole()));
        }
        if let Some(d) = positive(self.density) {
            add("density", FieldValue::Number(d));
        }
        if let Some(d) = positive(self.diameter_mm) {
            add("filament_diameter", FieldValue::Number(d));
        }
        // One temperature each, as the lower and the upper end
        if let Some(t) = positive(self.print_temp) {
            add("min_print_temperature", FieldValue::Int(t.round_whole() as i64));
            add("max_print_temperature", FieldValue::Int(t.round_whole() as i64));
        }
        if let Some(t) = positive(self.bed_temp) {
            add("min_bed_temperature", FieldValue::Int(t.round_whole() as i64));
            add("max_bed_temperature", FieldValue::Int(t.round_whole() as i64));
        }

        let mut aux = Vec::new();
        if let Some(c) = positive(self.consumed_g) {
            aux.extend(Field::new(AUX_FIELDS, "consumed_weight", FieldValue::Number(c.round_whole())));
        }
        (main, aux)
    }

    /// The data of a tag as the page fills it into the form: rounded, one temperature for
    /// both ends of a range, a colour without its alpha.
    fn shown(tag: &Tag) -> TagData {
        let text = |name| tag.main.get(name).and_then(FieldValue::as_str).map(String::from);
        let number = |name| tag.main.get(name).and_then(FieldValue::as_f64);
        let middle = |low, high| match (number(low), number(high)) {
            (Some(low), Some(high)) => Some((low + high) * 0.5),
            (low, high) => low.or(high),
        };
        let full_g = full_weight(tag).map(whole_shown);
        TagData {
            brand: text("brand_name"),
            material_name: text("material_name"),
            material_type: match tag.main.get("material_type") {
                Some(FieldValue::Enum(e)) => e.name.map(String::from),
                _ => None,
            },
            color: match tag.main.get("primary_color") {
                Some(FieldValue::ColorRgba(c)) => c.get(..3).map(|c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])),
                _ => None,
            },
            full_g,
            empty_g: number("empty_container_weight").map(whole_shown),
            consumed_g: full_g.zip(tag.remaining_weight()).map(|(full, left)| (full - whole_shown(left)).max(0.0)),
            density: number("density").map(|v| decimals_shown(v, 2)),
            diameter_mm: number("filament_diameter").map(|v| decimals_shown(v, 2)),
            print_temp: middle("min_print_temperature", "max_print_temperature").map(whole_shown),
            bed_temp: middle("min_bed_temperature", "max_bed_temperature").map(whole_shown),
        }
    }

    /// What to change on a tag of the same filament, for the main and the aux section. A
    /// value still as the page showed it leaves the tag alone, which holds it more exactly;
    /// so does an empty one, which says nothing.
    pub fn changes(&self, tag: &Tag) -> (Vec<Change>, Vec<Change>) {
        let shown = TagData::shown(tag);
        let (fields, _) = self.fields();
        let mut main = Vec::new();
        let mut set = |new: bool, names: &[&str]| {
            if new {
                let fields = fields.iter().filter(|f| names.contains(&f.def.name));
                main.extend(fields.map(|f| Change { def: f.def, value: Some(f.value.clone()) }));
            }
        };
        let new = |form: Option<f64>, shown: Option<f64>| form.is_some() && form != shown;
        let new_color = self.color.is_some() && self.color != shown.color;
        let new_full = new(self.full_g, shown.full_g);

        set(tag.main.get("material_class").is_none(), &["material_class"]);
        set(self.brand != shown.brand, &["brand_name"]);
        set(self.material_name != shown.material_name, &["material_name"]);
        set(self.material_type != shown.material_type, &["material_type"]);
        set(new_color, &["primary_color"]);
        set(new_full, &["actual_netto_full_weight"]);
        // The weight on the label stays, unless the tag knows no other one
        let label = tag.main.get("nominal_netto_full_weight").and_then(FieldValue::as_f64);
        set(new_full && (label.is_none() || label == full_weight(tag)), &["nominal_netto_full_weight"]);
        set(new(self.empty_g, shown.empty_g), &["empty_container_weight"]);
        set(new(self.density, shown.density), &["density"]);
        set(new(self.diameter_mm, shown.diameter_mm), &["filament_diameter"]);
        set(new(self.print_temp, shown.print_temp), &["min_print_temperature", "max_print_temperature"]);
        set(new(self.bed_temp, shown.bed_temp), &["min_bed_temperature", "max_bed_temperature"]);

        // Said the same in other words, which the new value makes wrong
        let mut stale = |new: bool, names: &[&str]| {
            if new {
                let names = names.iter().filter(|n| tag.main.get(n).is_some());
                main.extend(names.filter_map(|n| Change::new(MAIN_FIELDS, n, None)));
            }
        };
        stale(new_color, &["primary_color_lab", "primary_color_ral"]);
        stale(new_full, &["actual_full_length"]);

        let consumed = self.consumed_g.filter(|_| new(self.consumed_g, shown.consumed_g));
        let consumed = consumed.map(|g| Some(FieldValue::Number(g.round_whole())));
        (main, consumed.and_then(|g| Change::new(AUX_FIELDS, "consumed_weight", g)).into_iter().collect())
    }
}

/// Filament on a full spool: the actual weight, else the one on the label.
fn full_weight(tag: &Tag) -> Option<f64> {
    let weight = |name| tag.main.get(name).and_then(FieldValue::as_f64);
    weight("actual_netto_full_weight").or_else(|| weight("nominal_netto_full_weight"))
}

/// A number after its way over the status, which has `decimals` places.
fn decimals_shown(v: f64, decimals: usize) -> f64 {
    format!("{:.*}", decimals, v as f32).parse().unwrap_or(v)
}

/// A number the page shows without decimals; the status has one.
fn whole_shown(v: f64) -> f64 {
    decimals_shown(v, 1).round_whole()
}

trait RoundWhole {
    fn round_whole(self) -> f64;
}

impl RoundWhole for f64 {
    /// Nearest whole number for values from zero up; `f64::round` needs std.
    fn round_whole(self) -> f64 {
        (self + 0.5) as u64 as f64
    }
}

fn def(name: &str) -> Option<&'static FieldDef> {
    MAIN_FIELDS.iter().find(|d| d.name == name)
}

/// The material type for free text: `PLA`, then `PLA+` or `PLA Matte` as `PLA`.
pub fn material_type(material: &str) -> Option<EnumValue> {
    let d = def("material_type")?;
    let material = material.trim();
    d.item(material)
        .or_else(|| d.item(material.trim_end_matches(|c: char| !c.is_ascii_alphanumeric())))
        .or_else(|| d.item(material.split([' ', '-', '+', '/', '(']).next()?))
}

/// `RRGGBB` or `RRGGBBAA`, with or without `#`; opaque without alpha.
fn rgba(hex: &str) -> Option<Vec<u8>> {
    let hex = hex.trim().trim_start_matches('#');
    if !matches!(hex.len(), 6 | 8) || !hex.is_ascii() {
        return None;
    }
    let mut out: Vec<u8> =
        (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect::<Option<_>>()?;
    if out.len() == 3 {
        out.push(0xff);
    }
    Some(out)
}

/// At most `max` bytes, cut at a character boundary.
fn cut(s: &str, max: usize) -> &str {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}
