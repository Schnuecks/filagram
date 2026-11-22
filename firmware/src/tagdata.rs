//! What the station writes to a tag of its own: the fields of the form on the web page,
//! which Spoolman can fill in. Weights in grams, temperatures in °C.

use alloc::string::String;
use alloc::vec::Vec;

use openprinttag::{AUX_FIELDS, EnumValue, Field, FieldDef, FieldValue, MAIN_FIELDS};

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
