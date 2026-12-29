//! What the station's form does to a tag that already carries data: the firmware's own
//! `tagdata` module against the test vectors of the reference implementation.

extern crate alloc;

#[path = "../../../firmware/src/json.rs"]
#[allow(dead_code)]
mod json;
#[path = "../../../firmware/src/tagdata.rs"]
#[allow(dead_code)]
mod tagdata;

use std::path::Path;

use openprinttag::{AUX_FIELDS, Change, Error, Field, FieldValue, MAIN_FIELDS, Tag, encode_nfcv, update_nfcv};
use tagdata::TagData;

fn vector(name: &str) -> Vec<u8> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/openprinttag/tests");
    std::fs::read(dir.join(name)).unwrap()
}

fn number(name: &str, value: f64) -> Field {
    Field::new(MAIN_FIELDS, name, FieldValue::Number(value)).unwrap()
}

fn text(name: &str, value: &str) -> Field {
    Field::new(MAIN_FIELDS, name, FieldValue::String(value.into())).unwrap()
}

fn int(name: &str, value: i64) -> Field {
    Field::new(MAIN_FIELDS, name, FieldValue::Int(value)).unwrap()
}

/// A vendor's tag: exact weights, temperature ranges and fields the form does not have.
fn vendor_tag() -> Vec<u8> {
    let main = [
        int("gtin", 8594173675001),
        text("brand_name", "Vendor"),
        text("material_name", "PLA Silver"),
        text("primary_color_ral", "9006"),
        Field::new(MAIN_FIELDS, "primary_color", FieldValue::ColorRgba(vec![0xc0, 0xc1, 0xc2, 0x80])).unwrap(),
        number("nominal_netto_full_weight", 1000.0),
        number("actual_netto_full_weight", 1076.4),
        number("actual_full_length", 361.0),
        number("density", 1.2402),
        int("min_print_temperature", 205),
        int("max_print_temperature", 226),
        int("min_bed_temperature", 40),
        int("max_bed_temperature", 60),
    ];
    let aux = [Field::new(AUX_FIELDS, "consumed_weight", FieldValue::Number(210.0)).unwrap()];
    encode_nfcv(320, &main, &aux).unwrap()
}

/// The form as the page fills it from [`vendor_tag`].
const FORM: &str = r##"{"brand":"Vendor","material_name":"PLA Silver","color":"#c0c1c2","full_g":1076,
    "consumed_g":210,"density":1.24,"print_temp":216,"bed_temp":50}"##;

fn write(memory: &[u8], form: &str) -> Result<Vec<u8>, Error> {
    let tag = Tag::from_nfcv(memory).unwrap();
    let (main, aux) = TagData::from_json(form).changes(&tag);
    let mut memory = memory.to_vec();
    update_nfcv(&mut memory, &main, &aux).map(|()| memory)
}

fn main_number(tag: &Tag, name: &str) -> Option<f64> {
    tag.main.get(name).and_then(FieldValue::as_f64)
}

#[test]
fn untouched_form_only_adds_the_class() {
    let before = vendor_tag();
    let tag = Tag::from_nfcv(&write(&before, FORM).unwrap()).unwrap();
    let old = Tag::from_nfcv(&before).unwrap();
    assert_eq!(tag.main.fields[..old.main.fields.len()], old.main.fields[..]);
    assert_eq!(tag.main.fields.len(), old.main.fields.len() + 1);
    assert!(tag.main.get("material_class").is_some());
    assert_eq!(tag.aux.unwrap().fields, old.aux.unwrap().fields);
    // An empty form says nothing at all
    assert_eq!(write(&write(&before, FORM).unwrap(), "{}").unwrap(), write(&before, FORM).unwrap());
}

#[test]
fn a_new_value_replaces_only_its_own_fields() {
    let form =
        FORM.replace("\"print_temp\":216", "\"print_temp\":210").replace("\"consumed_g\":210", "\"consumed_g\":0");
    let tag = Tag::from_nfcv(&write(&vendor_tag(), &form).unwrap()).unwrap();
    assert_eq!(main_number(&tag, "min_print_temperature"), Some(210.0));
    assert_eq!(main_number(&tag, "max_print_temperature"), Some(210.0));
    assert_eq!(main_number(&tag, "min_bed_temperature"), Some(40.0));
    assert_eq!(main_number(&tag, "gtin"), Some(8594173675001.0));
    assert!((tag.remaining_weight().unwrap() - 1076.4).abs() < 0.01);
}

#[test]
fn a_new_full_weight_keeps_the_label() {
    let form = FORM.replace("\"full_g\":1076", "\"full_g\":1050");
    let tag = Tag::from_nfcv(&write(&vendor_tag(), &form).unwrap()).unwrap();
    assert_eq!(main_number(&tag, "actual_netto_full_weight"), Some(1050.0));
    assert_eq!(main_number(&tag, "nominal_netto_full_weight"), Some(1000.0));
    // The length belonged to the old weight
    assert_eq!(main_number(&tag, "actual_full_length"), None);

    // A tag of the station's own says the same weight twice; both follow
    let (main, aux) = TagData::from_json(r#"{"brand":"Own","full_g":1000}"#).fields();
    let own = encode_nfcv(320, &main, &aux).unwrap();
    let tag = Tag::from_nfcv(&write(&own, r#"{"brand":"Own","full_g":750}"#).unwrap()).unwrap();
    assert_eq!(main_number(&tag, "actual_netto_full_weight"), Some(750.0));
    assert_eq!(main_number(&tag, "nominal_netto_full_weight"), Some(750.0));
}

#[test]
fn a_new_colour_drops_its_other_names() {
    let tag = Tag::from_nfcv(&write(&vendor_tag(), &FORM.replace("#c0c1c2", "#112233")).unwrap()).unwrap();
    assert_eq!(tag.main.get("primary_color"), Some(&FieldValue::ColorRgba(vec![0x11, 0x22, 0x33, 0xff])));
    assert_eq!(tag.main.get("primary_color_ral"), None);
}

/// The vectors with all kinds of fields: whatever is not in the form survives, down to
/// the bytes around the sections and to fields this build does not know.
#[test]
fn keeps_the_rest_of_every_vector() {
    let names = ["encode_decode/01", "encode_decode/02", "encode_decode/03", "encode_decode/04", "encode_decode/05"];
    let files = names.iter().map(|n| format!("{n}_data.bin"));
    let mut written = 0;
    for file in files.chain(["specific/unknown_data_1.bin".into(), "specific/unknown_data_2.bin".into()]) {
        let before = vector(&file);
        let old = Tag::from_nfcv(&before).unwrap();
        let after = match write(&before, r#"{"bed_temp":63}"#) {
            Ok(after) => after,
            Err(e) => {
                assert_eq!(e, Error::DoesNotFit, "{file}");
                continue;
            }
        };
        written += 1;
        let tag = Tag::from_nfcv(&after).unwrap();
        assert_eq!(main_number(&tag, "max_bed_temperature"), Some(63.0), "{file}");
        assert_eq!(tag.uri, old.uri, "{file}");
        assert_eq!(tag.main.unknown, old.main.unknown, "{file}");
        assert_eq!(tag.aux.as_ref().map(|a| &a.fields), old.aux.as_ref().map(|a| &a.fields), "{file}");
        for field in old.main.fields.iter().filter(|f| !f.def.name.ends_with("_bed_temperature")) {
            assert_eq!(tag.main.get(field.def.name), Some(&field.value), "{file} {}", field.def.name);
        }
    }
    assert!(written >= 5, "only {written} vectors had room");
}

#[test]
fn a_tag_without_aux_section_gets_one_unless_that_loses_data() {
    // Meta map without fields, so main takes the whole payload
    let payload = |main: &[u8]| {
        let mut m = vec![0xe1, 0x40, 0x27, 0x01, 0x03, (3 + 28 + 1 + main.len()) as u8, 0xd2, 28, 1 + main.len() as u8];
        m.extend_from_slice(b"application/vnd.openprinttag");
        m.push(0xa0);
        m.extend_from_slice(main);
        m.push(0xfe);
        m.resize(320, 0);
        m
    };
    let form = r#"{"full_g":1000,"consumed_g":300}"#;
    // {16: 1000}
    let known = payload(&[0xa1, 0x10, 0x19, 0x03, 0xe8]);
    let tag = Tag::from_nfcv(&write(&known, form).unwrap()).unwrap();
    assert_eq!(tag.remaining_weight(), Some(700.0));
    // {16: 1000, 60000: 1}, the second field unknown
    let unknown = payload(&[0xa2, 0x10, 0x19, 0x03, 0xe8, 0x19, 0xea, 0x60, 0x01]);
    assert_eq!(write(&unknown, form), Err(Error::DoesNotFit));

    let gone = Change::new(MAIN_FIELDS, "nominal_netto_full_weight", None).unwrap();
    let mut memory = known.clone();
    update_nfcv(&mut memory, &[gone], &[]).unwrap();
    assert!(Tag::from_nfcv(&memory).unwrap().main.fields.is_empty());
}
