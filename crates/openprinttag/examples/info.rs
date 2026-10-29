//! Prints the content of an OpenPrintTag memory dump, e.g. from `pm3 hf 15 dump`.
//!
//! cargo run --example info -- hf-15-E004010866…-dump.bin [UID]

use std::{env, fs, process};

use openprinttag::{FieldValue, Section, Tag};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!("usage: info <dump.bin> [nfc uid as 16 hex digits, E0 first]");
        process::exit(2);
    };
    let memory = fs::read(path).unwrap_or_else(|e| fail(&format!("{path}: {e}")));
    let tag = Tag::from_nfcv(&memory).unwrap_or_else(|e| fail(&format!("{path}: {e}")));
    let uid = args.get(1).map(|s| parse_uid(s).unwrap_or_else(|| fail("UID needs 16 hex digits")));

    if let Some(uri) = &tag.uri {
        println!("uri: {uri}");
    }
    print_section("meta", &tag.meta);
    print_section("main", &tag.main);
    if let Some(aux) = &tag.aux {
        print_section("aux", aux);
    }
    if let Some(remaining) = tag.remaining_weight() {
        println!("remaining weight: {remaining} g");
    }
    let uuids = tag.uuids(uid.as_ref());
    for (name, uuid) in
        [("brand", uuids.brand), ("material", uuids.material), ("package", uuids.package), ("instance", uuids.instance)]
    {
        if let Some(uuid) = uuid {
            println!("{name} uuid: {uuid}");
        }
    }
}

fn print_section(name: &str, section: &Section) {
    let r = &section.region;
    println!(
        "[{name}] offset {} size {} used {}{}",
        r.absolute_offset,
        r.size,
        r.used_size,
        if r.corrupt { " CORRUPT" } else { "" }
    );
    for field in &section.fields {
        let unit = field.def.unit.map(|u| format!(" {u}")).unwrap_or_default();
        println!("  {}: {}{unit}", field.def.name, show(&field.value));
    }
    for raw in &section.unknown {
        println!("  unknown {}: {}", hex(&raw.key), hex(&raw.value));
    }
    for raw in &section.invalid {
        println!("  invalid {}: {}", hex(&raw.key), hex(&raw.value));
    }
}

fn show(value: &FieldValue) -> String {
    let item = |e: &openprinttag::EnumValue| e.name.map_or_else(|| e.key.to_string(), String::from);
    match value {
        FieldValue::Bool(b) => b.to_string(),
        FieldValue::Int(n) | FieldValue::Timestamp(n) => n.to_string(),
        // Half floats on the tag: 1.24 is stored as 1.240234375, so round like the reference tools
        FieldValue::Number(f) => round3(*f),
        FieldValue::String(s) => format!("{s:?}"),
        FieldValue::Bytes(b) => hex(b),
        FieldValue::Uuid(u) => u.to_string(),
        FieldValue::Enum(e) => item(e),
        FieldValue::EnumArray(items) => items.iter().map(item).collect::<Vec<_>>().join(", "),
        FieldValue::ColorRgba(c) => format!("#{}", hex(c)),
        FieldValue::ColorLab(lab) => lab.iter().map(|v| round3(*v)).collect::<Vec<_>>().join(", "),
    }
}

fn round3(f: f64) -> String {
    let s = format!("{f:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn parse_uid(s: &str) -> Option<[u8; 8]> {
    let bytes: Vec<u8> =
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect::<Option<_>>()?;
    bytes.try_into().ok()
}

fn fail(msg: &str) -> ! {
    eprintln!("{msg}");
    process::exit(1);
}
