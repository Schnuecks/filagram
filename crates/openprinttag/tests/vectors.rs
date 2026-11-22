//! Checks the decoder against the test vectors of the OpenPrintTag reference implementation
//! (`spec/openprinttag/tests`): binary tag dumps with the expected `rec_info` output.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use openprinttag::{FieldValue, Section, Tag};
use serde_norway::Value;

fn spec_tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/openprinttag/tests")
}

fn yaml(path: &Path) -> Value {
    serde_norway::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn usize_at(v: &Value, key: &str) -> usize {
    v[key].as_u64().unwrap_or_else(|| panic!("missing {key}")) as usize
}

/// The reference prints numbers rounded to 3 decimals and integral ones as integers.
fn number_matches(expected: &Value, actual: f64) -> bool {
    expected.as_f64().is_some_and(|e| (e - actual).abs() < 0.0005)
}

fn value_matches(expected: &Value, actual: &FieldValue) -> bool {
    let enum_matches = |e: &Value, a: &openprinttag::EnumValue| match a.name {
        Some(name) => e.as_str() == Some(name),
        None => e.as_u64() == Some(u64::from(a.key)),
    };
    match actual {
        FieldValue::Bool(b) => expected.as_bool() == Some(*b),
        FieldValue::Int(n) | FieldValue::Timestamp(n) => expected.as_i64() == Some(*n),
        FieldValue::Number(f) => number_matches(expected, *f),
        // Unquoted YAML like `270 30 20` or `334c54f088` is still a string, but a GTIN-like
        // string of digits would parse as a number
        FieldValue::String(s) => match expected {
            Value::String(e) => e == s,
            Value::Number(n) => n.to_string() == *s,
            _ => false,
        },
        FieldValue::Bytes(b) => expected.as_str() == Some(&hex(b)),
        FieldValue::Uuid(u) => expected.as_str() == Some(&u.to_string()),
        FieldValue::Enum(e) => enum_matches(expected, e),
        FieldValue::EnumArray(items) => expected
            .as_sequence()
            .is_some_and(|seq| seq.len() == items.len() && seq.iter().zip(items).all(|(e, a)| enum_matches(e, a))),
        FieldValue::ColorRgba(c) => expected.as_str() == Some(&format!("#{}", hex(c))),
        FieldValue::ColorLab(lab) => expected
            .as_sequence()
            .is_some_and(|seq| seq.len() == 3 && seq.iter().zip(lab).all(|(e, a)| number_matches(e, *a))),
    }
}

fn check_section(case: &str, name: &str, section: &Section, info: &Value) {
    let region = &info["regions"][name];
    let ctx = format!("{case} {name}");
    assert_eq!(section.region.payload_offset, usize_at(region, "payload_offset"), "{ctx} payload_offset");
    assert_eq!(section.region.absolute_offset, usize_at(region, "absolute_offset"), "{ctx} absolute_offset");
    assert_eq!(section.region.size, usize_at(region, "size"), "{ctx} size");
    assert_eq!(section.region.used_size, usize_at(region, "used_size"), "{ctx} used_size");
    assert_eq!(section.region.corrupt, region["is_corrupt"].as_bool().unwrap_or(false), "{ctx} corrupt");

    let expected = info["data"][name].as_mapping().unwrap();
    let expected_names: BTreeSet<&str> = expected.keys().map(|k| k.as_str().unwrap()).collect();
    let actual_names: BTreeSet<&str> = section.fields.iter().map(|f| f.def.name).collect();
    assert_eq!(actual_names, expected_names, "{ctx} field names");
    for field in &section.fields {
        let e = &expected[field.def.name];
        assert!(value_matches(e, &field.value), "{ctx} {}: expected {e:?}, got {:?}", field.def.name, field.value);
    }
    assert!(section.invalid.is_empty(), "{ctx} has invalid fields: {:?}", section.invalid);

    let unknown: BTreeSet<(String, String)> = section.unknown.iter().map(|u| (hex(&u.key), hex(&u.value))).collect();
    let expected_unknown: BTreeSet<(String, String)> = info["unknown_fields"][name]
        .as_mapping()
        .map(|m| m.iter().map(|(k, v)| (k.as_str().unwrap().into(), v.as_str().unwrap().into())).collect())
        .unwrap_or_default();
    assert_eq!(unknown, expected_unknown, "{ctx} unknown fields");
}

fn check_case(dir: &Path, case: &str, data_file: &str, info_file: &str, input_file: Option<&str>) {
    let data = fs::read(dir.join(data_file)).unwrap();
    let info = yaml(&dir.join(info_file));

    // All dumps are full NFC-V memory; some infos leave out the root details
    let root = &info["root"];
    let tag = Tag::from_nfcv(&data).unwrap_or_else(|e| panic!("{case}: {e}"));
    if root.get("cc_capacity").is_some() {
        let r = tag.root.as_ref().unwrap();
        assert_eq!(r.cc_capacity, usize_at(root, "cc_capacity"), "{case} cc_capacity");
        assert_eq!(r.ndef_tlv_payload_start, usize_at(root, "ndef_tlv_payload_start"), "{case} tlv start");
        assert_eq!(r.ndef_tlv_payload_size, usize_at(root, "ndef_tlv_payload_size"), "{case} tlv size");
    }
    assert_eq!(tag.payload_size, usize_at(root, "payload_size"), "{case} payload_size");
    assert_eq!(tag.uri.as_deref(), info["uri"].as_str(), "{case} uri");

    check_section(case, "meta", &tag.meta, &info);
    check_section(case, "main", &tag.main, &info);
    match (&tag.aux, info["regions"].get("aux")) {
        (Some(aux), Some(_)) => check_section(case, "aux", aux, &info),
        (None, None) => {}
        (a, e) => panic!("{case}: aux present {} vs expected {}", a.is_some(), e.is_some()),
    }

    if let Some(expected) = info["opt_check"].get("uuids") {
        let uid =
            input_file.and_then(|f| yaml(&dir.join(f))["test_config"]["tag_uid"].as_str().map(String::from)).map(|s| {
                let bytes: Vec<u8> =
                    (0..16).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
                <[u8; 8]>::try_from(bytes).unwrap()
            });
        let uuids = tag.uuids(uid.as_ref());
        for (name, actual) in [
            ("brand_uuid", uuids.brand),
            ("material_uuid", uuids.material),
            ("package_uuid", uuids.package),
            ("instance_uuid", uuids.instance),
        ] {
            assert_eq!(actual.map(|u| u.to_string()).as_deref(), expected[name].as_str(), "{case} {name}");
        }
    }
}

#[test]
fn encode_decode_vectors() {
    let dir = spec_tests().join("encode_decode");
    let mut cases = 0;
    for n in 1.. {
        let case = format!("{n:02}");
        if !dir.join(format!("{case}_data.bin")).exists() {
            break;
        }
        check_case(
            &dir,
            &case,
            &format!("{case}_data.bin"),
            &format!("{case}_info.yaml"),
            Some(&format!("{case}_input.yaml")),
        );
        cases += 1;
    }
    assert!(cases >= 5, "only {cases} vectors found");
}

#[test]
fn unknown_field_vectors() {
    let dir = spec_tests().join("specific");
    for n in 1..=2 {
        check_case(
            &dir,
            &format!("unknown {n}"),
            &format!("unknown_data_{n}.bin"),
            &format!("unknown_info_{n}.yaml"),
            None,
        );
    }
}

#[test]
fn remaining_weight() {
    let dir = spec_tests().join("encode_decode");
    // 03: actual 1050 g, consumed 444 g
    let tag = Tag::from_nfcv(&fs::read(dir.join("03_data.bin")).unwrap()).unwrap();
    assert_eq!(tag.remaining_weight(), Some(606.0));
    // 01: nothing consumed yet
    let tag = Tag::from_nfcv(&fs::read(dir.join("01_data.bin")).unwrap()).unwrap();
    assert_eq!(tag.remaining_weight(), Some(1012.0));
}

#[test]
fn sets_consumed_weight() {
    let dir = spec_tests().join("encode_decode");
    // 01: empty aux section; only the aux region may change
    let before = fs::read(dir.join("01_data.bin")).unwrap();
    let mut memory = before.clone();
    let range = openprinttag::set_consumed_weight(&mut memory, 211.6).unwrap();
    assert_eq!(range, 276..311);
    assert_eq!(memory[..range.start], before[..range.start]);
    assert_eq!(memory[range.end..], before[range.end..]);
    let tag = Tag::from_nfcv(&memory).unwrap();
    assert_eq!(tag.remaining_weight(), Some(800.0));
    assert_eq!(tag.main, Tag::from_nfcv(&before).unwrap().main);

    // 03: consumed weight and workgroup; the workgroup stays
    let mut memory = fs::read(dir.join("03_data.bin")).unwrap();
    openprinttag::set_consumed_weight(&mut memory, 50.0).unwrap();
    let tag = Tag::from_nfcv(&memory).unwrap();
    let aux = tag.aux.as_ref().unwrap();
    assert_eq!(aux.get("consumed_weight").and_then(FieldValue::as_f64), Some(50.0));
    assert_eq!(aux.get("workgroup").and_then(FieldValue::as_str), Some("myhome"));
    assert_eq!(aux.fields.len(), 2);
    assert_eq!(tag.remaining_weight(), Some(1000.0));

    // More filament than the label says: nothing consumed
    openprinttag::set_consumed_weight(&mut memory, -12.0).unwrap();
    assert_eq!(Tag::from_nfcv(&memory).unwrap().remaining_weight(), Some(1050.0));
}

#[test]
fn rejects_non_tags() {
    assert_eq!(Tag::from_nfcv(&[]), Err(openprinttag::Error::Truncated));
    assert_eq!(Tag::from_nfcv(&[0u8; 64]), Err(openprinttag::Error::NoCapabilityContainer));
    // Valid CC, terminator TLV right away
    assert_eq!(Tag::from_nfcv(&[0xe1, 0x40, 0x27, 0x01, 0xfe]), Err(openprinttag::Error::NoNdefTlv));
}

#[test]
fn encodes_whole_tags() {
    let dir = spec_tests().join("encode_decode");
    let mut small = 0;
    for n in 1..=5 {
        let original = Tag::from_nfcv(&fs::read(dir.join(format!("{n:02}_data.bin"))).unwrap()).unwrap();
        let aux = original.aux.as_ref().map(|a| a.fields.clone()).unwrap_or_default();
        for size in [320, 512, 2048] {
            let memory = match openprinttag::encode_nfcv(size, &original.main.fields, &aux) {
                Ok(memory) => memory,
                // Some vectors carry more data than a small tag holds
                Err(openprinttag::Error::DoesNotFit) if size < 2048 => continue,
                Err(e) => panic!("{n:02} at {size} bytes: {e}"),
            };
            assert_eq!(memory.len(), size);
            small += usize::from(size == 320);
            let tag = Tag::from_nfcv(&memory).unwrap_or_else(|e| panic!("{n:02} at {size} bytes: {e}"));
            assert!(!tag.main.region.corrupt && tag.main.invalid.is_empty() && tag.main.unknown.is_empty());
            assert_eq!(tag.main.fields.len(), original.main.fields.len(), "{n:02} at {size} bytes");
            for (a, b) in tag.main.fields.iter().zip(&original.main.fields) {
                assert_eq!(a.def.name, b.def.name);
                match (&a.value, &b.value) {
                    (FieldValue::Number(x), FieldValue::Number(y)) => assert!((x - y).abs() < 1e-4 * y.abs().max(1.0)),
                    (FieldValue::ColorLab(x), FieldValue::ColorLab(y)) => {
                        assert!(x.iter().zip(y).all(|(x, y)| (x - y).abs() < 1e-3))
                    }
                    (x, y) => assert_eq!(x, y, "{n:02} {}", a.def.name),
                }
            }
            let new_aux = tag.aux.as_ref().unwrap();
            assert_eq!(new_aux.region.size, openprinttag::AUX_REGION_SIZE);
            assert_eq!(tag.remaining_weight(), original.remaining_weight());
            // The aux section can still be written afterwards
            let mut memory = memory;
            openprinttag::set_consumed_weight(&mut memory, 100.0).unwrap();
        }
    }
    // The station's tags have 320 bytes; the first vector is one of those
    assert!(small >= 1, "no vector fits 320 bytes");
}

#[test]
fn builds_fields_by_name() {
    use openprinttag::{Field, MAIN_FIELDS};
    let def = MAIN_FIELDS.iter().find(|d| d.name == "material_type").unwrap();
    let pla = def.item("pla").unwrap();
    let fields = [
        Field::new(MAIN_FIELDS, "material_type", FieldValue::Enum(pla)).unwrap(),
        Field::new(MAIN_FIELDS, "brand_name", FieldValue::String("eSun".into())).unwrap(),
        Field::new(MAIN_FIELDS, "actual_netto_full_weight", FieldValue::Number(1000.0)).unwrap(),
    ];
    assert!(Field::new(MAIN_FIELDS, "no_such_field", FieldValue::Int(1)).is_none());
    let memory = openprinttag::encode_nfcv(320, &fields, &[]).unwrap();
    let tag = Tag::from_nfcv(&memory).unwrap();
    assert_eq!(tag.main.get("brand_name").and_then(FieldValue::as_str), Some("eSun"));
    assert_eq!(tag.remaining_weight(), Some(1000.0));
    assert_eq!(tag.aux.unwrap().fields.len(), 0);
}
