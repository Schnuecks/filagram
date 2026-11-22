//! Reads OpenPrintTag data (<https://specs.openprinttag.org>).
//!
//! `no_std` with `alloc`, so the same code runs in the station firmware and in host tools.
//! Field and enum tables are generated from the vendored spec YAML at build time.
//!
//! ```ignore
//! let tag = openprinttag::Tag::from_nfcv(&memory)?;
//! let name = tag.main.get("material_name").and_then(|v| v.as_str());
//! ```

#![no_std]

extern crate alloc;

pub mod cbor;
mod encode;
mod fields;
mod ndef;
mod uuid;

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

pub use encode::{AUX_REGION_SIZE, encode_nfcv};
pub use fields::{
    AUX_FIELDS, EnumItem, EnumValue, FieldDef, FieldType, FieldValue, MAIN_FIELDS, META_FIELDS, Required,
};
pub use uuid::Uuid;

/// MIME type of the OpenPrintTag NDEF record.
pub const MIME_TYPE: &str = "application/vnd.openprinttag";

/// Sections may be at most this long (spec 3.1).
pub(crate) const MAX_REGION_SIZE: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Data ends in the middle of a structure.
    Truncated,
    InvalidCbor,
    /// No NFC-V capability container at the start of the memory.
    NoCapabilityContainer,
    NoNdefTlv,
    InvalidNdef,
    /// The NDEF message has no OpenPrintTag record.
    NoOpenPrintTagRecord,
    /// The meta section is missing or not a CBOR map.
    InvalidMeta,
    /// The tag has no aux section, or it is corrupt, so there is nowhere to write to.
    NoAuxRegion,
    /// The new aux section does not fit into the region the tag allocated for it.
    AuxRegionFull,
    /// The data does not fit on the tag, or the tag is too large for a short capability container.
    DoesNotFit,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Truncated => "data is truncated",
            Error::InvalidCbor => "invalid CBOR",
            Error::NoCapabilityContainer => "no NFC-V capability container",
            Error::NoNdefTlv => "no NDEF TLV",
            Error::InvalidNdef => "invalid NDEF message",
            Error::NoOpenPrintTagRecord => "no OpenPrintTag record",
            Error::InvalidMeta => "invalid meta section",
            Error::NoAuxRegion => "no usable aux section",
            Error::AuxRegionFull => "aux section is full",
            Error::DoesNotFit => "data does not fit on the tag",
        })
    }
}

impl core::error::Error for Error {}

/// Layout of the NFC-V memory around the NDEF message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootInfo {
    /// Data area size declared by the capability container, in bytes.
    pub cc_capacity: usize,
    pub ndef_tlv_payload_start: usize,
    pub ndef_tlv_payload_size: usize,
}

/// Where a region lies; offsets relative to the payload start and to the tag memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub payload_offset: usize,
    pub absolute_offset: usize,
    /// Allocated size.
    pub size: usize,
    /// Bytes taken by the section's CBOR map (0 if corrupt).
    pub used_size: usize,
    /// The region lies outside the payload or does not hold a CBOR map.
    pub corrupt: bool,
}

/// A decoded section (meta, main or aux).
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub region: Region,
    pub fields: Vec<Field>,
    /// Keys this build does not know, kept as raw CBOR (key, value).
    pub unknown: Vec<RawField>,
    /// Known keys whose value does not match the field type, kept as raw CBOR.
    pub invalid: Vec<RawField>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub def: &'static FieldDef,
    pub value: FieldValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawField {
    pub key: Vec<u8>,
    pub value: Vec<u8>,
}

impl Field {
    /// The field `name` of `table` with a value, if the table has such a field.
    pub fn new(table: &'static [FieldDef], name: &str, value: FieldValue) -> Option<Field> {
        table.iter().find(|d| d.name == name).map(|def| Field { def, value })
    }
}

impl Section {
    pub fn get(&self, name: &str) -> Option<&FieldValue> {
        self.fields.iter().find(|f| f.def.name == name).map(|f| &f.value)
    }

    fn decode(table: &'static [FieldDef], region: Region, memory: &[u8]) -> Section {
        let mut section = Section { region, fields: Vec::new(), unknown: Vec::new(), invalid: Vec::new() };
        if region.corrupt {
            return section;
        }
        match decode_map(table, memory, &mut section) {
            Ok(used) => section.region.used_size = used,
            Err(_) => {
                section = Section { region, fields: Vec::new(), unknown: Vec::new(), invalid: Vec::new() };
                section.region.corrupt = true;
            }
        }
        section
    }
}

/// Decodes the CBOR map at the start of `memory`; returns its size in bytes.
fn decode_map(table: &'static [FieldDef], memory: &[u8], section: &mut Section) -> Result<usize, Error> {
    let mut reader = cbor::Reader::new(memory);
    let len = reader.map_header()?;
    let mut index = 0u64;
    loop {
        match len {
            Some(n) if index == n => break,
            None if reader.take_break()? => break,
            _ => {}
        }
        index += 1;
        let key_start = reader.position();
        let key = reader.read()?;
        let value_start = reader.position();
        let value = reader.read()?;
        let raw = || RawField {
            key: memory[key_start..value_start].to_vec(),
            value: memory[value_start..reader.position()].to_vec(),
        };
        match fields::find(table, &key) {
            Some(def) => match def.decode(&value) {
                Some(value) => section.fields.push(Field { def, value }),
                None => section.invalid.push(raw()),
            },
            None => section.unknown.push(raw()),
        }
    }
    Ok(reader.position())
}

/// Sets `consumed_weight` in the aux section of an NFC-V memory image, in whole grams
/// (negative values become 0); the other aux fields are kept byte for byte. Returns the
/// range of `memory` that holds the aux region, which is all that changes.
pub fn set_consumed_weight(memory: &mut [u8], grams: f64) -> Result<core::ops::Range<usize>, Error> {
    let tag = Tag::from_nfcv(memory)?;
    let region = tag.aux.map(|a| a.region).filter(|r| !r.corrupt).ok_or(Error::NoAuxRegion)?;
    let range = region.absolute_offset..region.absolute_offset + region.size;
    let old = &memory[range.clone()];

    // Every pair except consumed_weight (key 0), verbatim
    let mut kept = Vec::new();
    let mut count = 1u64;
    let mut reader = cbor::Reader::new(old);
    let len = reader.map_header()?;
    let mut index = 0u64;
    loop {
        match len {
            Some(n) if index == n => break,
            None if reader.take_break()? => break,
            _ => {}
        }
        index += 1;
        let start = reader.position();
        let key = reader.read()?;
        reader.read()?;
        if key != cbor::Value::Uint(0) {
            kept.extend_from_slice(&old[start..reader.position()]);
            count += 1;
        }
    }

    let mut out = Vec::with_capacity(region.size);
    cbor::write_head(&mut out, 5, count);
    cbor::write_head(&mut out, 0, 0);
    let grams = if grams > 0.0 { (grams + 0.5) as u64 } else { 0 };
    cbor::write_head(&mut out, 0, grams);
    out.extend_from_slice(&kept);
    if out.len() > region.size {
        return Err(Error::AuxRegionFull);
    }
    out.resize(region.size, 0);
    memory[range.clone()].copy_from_slice(&out);
    Ok(range)
}

/// UUIDs of the entities on a tag, explicit or derived (spec 3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Uuids {
    pub brand: Option<Uuid>,
    pub material: Option<Uuid>,
    pub package: Option<Uuid>,
    pub instance: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    /// Present when the tag memory was parsed as NFC-V (not for a bare payload).
    pub root: Option<RootInfo>,
    /// URI record in the same NDEF message, if any.
    pub uri: Option<String>,
    /// Offset of the OpenPrintTag payload in the tag memory.
    pub payload_offset: usize,
    pub payload_size: usize,
    pub meta: Section,
    pub main: Section,
    pub aux: Option<Section>,
}

impl Tag {
    /// Parses the full memory of an NFC-V tag (capability container, TLVs, NDEF message).
    pub fn from_nfcv(memory: &[u8]) -> Result<Tag, Error> {
        let found = ndef::find_payload(memory)?;
        let payload = &memory[found.payload_offset..found.payload_offset + found.payload_size];
        let mut tag = Tag::from_payload_at(payload, found.payload_offset)?;
        tag.root = Some(found.root);
        tag.uri = found.uri;
        Ok(tag)
    }

    /// Parses a bare OpenPrintTag payload (the content of the NDEF record).
    pub fn from_payload(payload: &[u8]) -> Result<Tag, Error> {
        Tag::from_payload_at(payload, 0)
    }

    fn from_payload_at(payload: &[u8], payload_offset: usize) -> Result<Tag, Error> {
        let mut meta_values = Section {
            region: Region {
                payload_offset: 0,
                absolute_offset: payload_offset,
                size: 0,
                used_size: 0,
                corrupt: false,
            },
            fields: Vec::new(),
            unknown: Vec::new(),
            invalid: Vec::new(),
        };
        let meta_size = decode_map(META_FIELDS, payload, &mut meta_values).map_err(|_| Error::InvalidMeta)?;
        let offset = |name| meta_values.get(name).and_then(FieldValue::as_i64).and_then(|v| usize::try_from(v).ok());

        let main_offset = offset("main_region_offset").unwrap_or(meta_size);
        let main_size = offset("main_region_size");
        let aux_offset = offset("aux_region_offset");
        let aux_size = offset("aux_region_size");

        // A region without an explicit size reaches up to the next region or the payload end
        let mut stops: Vec<usize> =
            [Some(main_offset), aux_offset, Some(payload.len())].into_iter().flatten().collect();
        stops.sort_unstable();
        let region = |offset: usize, size: Option<usize>| {
            let size = size.unwrap_or_else(|| stops.iter().find(|s| **s > offset).map_or(0, |s| s - offset));
            let end = offset.saturating_add(size);
            let fits = end <= payload.len() && size > 0 && size <= MAX_REGION_SIZE;
            let memory = if fits { &payload[offset..end] } else { &[][..] };
            let region = Region {
                payload_offset: offset,
                absolute_offset: payload_offset + offset,
                size,
                used_size: 0,
                corrupt: !fits,
            };
            (region, memory)
        };

        let (meta_region, meta_memory) = region(0, None);
        let (main_region, main_memory) = region(main_offset, main_size);
        let meta = Section::decode(META_FIELDS, meta_region, meta_memory);
        let main = Section::decode(MAIN_FIELDS, main_region, main_memory);
        let aux = aux_offset.map(|offset| {
            let (aux_region, aux_memory) = region(offset, aux_size);
            Section::decode(AUX_FIELDS, aux_region, aux_memory)
        });

        Ok(Tag { root: None, uri: None, payload_offset, payload_size: payload.len(), meta, main, aux })
    }

    /// Explicit UUIDs, or derived ones where the fields allow it.
    ///
    /// `nfc_uid` is the 8-byte NFC-V UID with `0xE0` as the first byte; it is only
    /// needed for the instance UUID when the tag has no `instance_uuid` field.
    pub fn uuids(&self, nfc_uid: Option<&[u8; 8]>) -> Uuids {
        let explicit = |name| match self.main.get(name) {
            Some(FieldValue::Uuid(u)) => Some(*u),
            _ => None,
        };
        let text = |name| self.main.get(name).and_then(FieldValue::as_str);

        let brand = explicit("brand_uuid")
            .or_else(|| text("brand_name").map(|n| Uuid::v5(uuid::BRAND_NAMESPACE, &[n.as_bytes()])));
        let material = explicit("material_uuid").or_else(|| {
            let (brand, name) = (brand?, text("material_name")?);
            Some(Uuid::v5(uuid::MATERIAL_NAMESPACE, &[&brand.0, name.as_bytes()]))
        });
        let package = explicit("package_uuid").or_else(|| {
            let (brand, gtin) = (brand?, self.main.get("gtin")?.as_i64()?);
            Some(Uuid::v5(uuid::PACKAGE_NAMESPACE, &[&brand.0, alloc::format!("{gtin}").as_bytes()]))
        });
        let instance = explicit("instance_uuid").or_else(|| Some(Uuid::v5(uuid::INSTANCE_NAMESPACE, &[nfc_uid?])));

        Uuids { brand, material, package, instance }
    }

    /// Net material weight left in grams: full weight (actual, else nominal) minus `consumed_weight`.
    pub fn remaining_weight(&self) -> Option<f64> {
        let full = self
            .main
            .get("actual_netto_full_weight")
            .or_else(|| self.main.get("nominal_netto_full_weight"))?
            .as_f64()?;
        let consumed = self.aux.as_ref().and_then(|a| a.get("consumed_weight")).and_then(FieldValue::as_f64);
        Some(full - consumed.unwrap_or(0.0))
    }
}
