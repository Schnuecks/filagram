//! Generates the field and enum tables from the vendored specification YAML
//! (`spec/openprinttag/data`), so a spec update is a file copy, not a code change.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

use serde::Deserialize;

#[derive(Deserialize)]
struct FieldYaml {
    key: u32,
    // Deprecated entries keep only their key, so it is never reused
    #[serde(default)]
    name: String,
    #[serde(default, rename = "type")]
    ty: String,
    #[serde(default)]
    deprecated: bool,
    #[serde(default)]
    required: Option<serde_norway::Value>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    unit: Option<String>,
    #[serde(default)]
    max_length: Option<u32>,
    #[serde(default)]
    items_file: Option<String>,
    #[serde(default)]
    name_field: Option<String>,
}

fn main() {
    let spec = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../spec/openprinttag/data");
    println!("cargo:rerun-if-changed={}", spec.display());

    let mut out = String::new();
    // Enum tables, shared between fields that use the same file and name column
    let mut enums: BTreeMap<(String, String), String> = BTreeMap::new();

    for (table, file) in
        [("META_FIELDS", "meta_fields.yaml"), ("MAIN_FIELDS", "main_fields.yaml"), ("AUX_FIELDS", "aux_fields.yaml")]
    {
        let fields: Vec<FieldYaml> = read_yaml(&spec.join(file));
        writeln!(out, "pub static {table}: &[FieldDef] = &[").unwrap();
        for f in fields.iter().filter(|f| !f.deprecated) {
            let ty = match f.ty.as_str() {
                "bool" => "Bool",
                "int" => "Int",
                "number" => "Number",
                "string" => "String",
                "bytes" => "Bytes",
                "uuid" => "Uuid",
                "timestamp" => "Timestamp",
                "enum" => "Enum",
                "enum_array" => "EnumArray",
                "color_rgba" => "ColorRgba",
                "color_lab" => "ColorLab",
                other => panic!("{file}: field {} has unknown type {other}", f.name),
            };
            let required = match &f.required {
                None => "No",
                Some(serde_norway::Value::Bool(false)) => "No",
                Some(serde_norway::Value::Bool(true)) => "Required",
                Some(serde_norway::Value::String(s)) if s == "recommended" => "Recommended",
                Some(other) => panic!("{file}: field {} has unknown required value {other:?}", f.name),
            };
            let items = match &f.items_file {
                Some(items_file) => {
                    let name_field = f.name_field.clone().unwrap_or_else(|| "name".into());
                    let ident = format!(
                        "ENUM_{}_{}",
                        items_file.trim_end_matches(".yaml").to_uppercase(),
                        name_field.to_uppercase()
                    );
                    enums.entry((items_file.clone(), name_field)).or_insert_with(|| ident.clone());
                    ident
                }
                None => "&[]".into(),
            };
            writeln!(
                out,
                "    FieldDef {{ key: {}, name: {:?}, ty: FieldType::{ty}, required: Required::{required}, \
                 category: {:?}, unit: {:?}, max_length: {:?}, items: {items} }},",
                f.key, f.name, f.category, f.unit, f.max_length
            )
            .unwrap();
        }
        writeln!(out, "];").unwrap();
    }

    for ((items_file, name_field), ident) in &enums {
        let items: Vec<BTreeMap<String, serde_norway::Value>> = read_yaml(&spec.join(items_file));
        writeln!(out, "static {ident}: &[EnumItem] = &[").unwrap();
        for item in items {
            if item.get("deprecated").and_then(|v| v.as_bool()).unwrap_or(false) {
                continue;
            }
            let key = item["key"].as_u64().expect("enum key");
            let name = item[name_field.as_str()].as_str().expect("enum name");
            writeln!(out, "    EnumItem {{ key: {key}, name: {name:?} }},").unwrap();
        }
        writeln!(out, "];").unwrap();
    }

    let dest = PathBuf::from(env::var("OUT_DIR").unwrap()).join("fields.rs");
    fs::write(dest, out).unwrap();
}

fn read_yaml<T: for<'de> Deserialize<'de>>(path: &Path) -> T {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_norway::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
