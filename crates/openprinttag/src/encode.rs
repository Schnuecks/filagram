//! Writes a complete OpenPrintTag NFC-V memory image.

use alloc::vec::Vec;

use crate::cbor::write_head;
use crate::{Error, Field, FieldValue, MAX_REGION_SIZE, MIME_TYPE};

/// Room kept for the aux section, enough for the consumed weight and a workgroup.
pub const AUX_REGION_SIZE: usize = 32;

const TNF_MIME: u8 = 0x02;
const NDEF_MB_ME: u8 = 0xc0;
const NDEF_SR: u8 = 0x10;

/// Builds the memory of an NFC-V tag of `memory_size` bytes: capability container, an
/// NDEF message with one OpenPrintTag record holding `main` and `aux`, terminator TLV and
/// zeros. The main region takes all space up to an aux region of [`AUX_REGION_SIZE`] at the
/// end of the payload, so the main section can grow later.
pub fn encode_nfcv(memory_size: usize, main: &[Field], aux: &[Field]) -> Result<Vec<u8>, Error> {
    // Capability container with the data area in units of 8 bytes, as the reference writes it
    let units = memory_size.saturating_sub(4) / 8;
    let units = u8::try_from(units).map_err(|_| Error::DoesNotFit)?;
    let data_area = usize::from(units) * 8;

    let main = encode_map(main);
    let aux = encode_map(aux);
    if aux.len() > AUX_REGION_SIZE {
        return Err(Error::AuxRegionFull);
    }

    // Data area: NDEF TLV head, record head, record type, payload, terminator
    let record_type = MIME_TYPE.as_bytes();
    let available = data_area.checked_sub(1).ok_or(Error::DoesNotFit)?;
    let short_record = 3 + record_type.len();
    let long = available.saturating_sub(4 + 6 + record_type.len());
    let mut payload_len = if long > 0xff {
        long
    } else {
        // Short record; the TLV length takes one byte while the message stays below 255
        let one = available.saturating_sub(2 + short_record);
        if short_record + one < 0xff { one } else { available.saturating_sub(4 + short_record).min(0xff) }
    };

    // Meta section: only the aux offset; main follows it and reaches up to aux
    let meta_len = |aux_offset: usize| {
        let mut meta = Vec::new();
        write_head(&mut meta, 5, 1);
        write_head(&mut meta, 0, 2);
        write_head(&mut meta, 0, aux_offset as u64);
        meta
    };
    let mut aux_offset = payload_len.checked_sub(AUX_REGION_SIZE).ok_or(Error::DoesNotFit)?;
    let mut meta = meta_len(aux_offset);
    // Larger tags: a region may be at most 512 bytes, so the payload stops after it
    if aux_offset - meta.len() > MAX_REGION_SIZE {
        aux_offset = meta.len() + MAX_REGION_SIZE;
        meta = meta_len(aux_offset);
        aux_offset = meta.len() + MAX_REGION_SIZE;
        payload_len = aux_offset + AUX_REGION_SIZE;
    }
    if meta.len() + main.len() > aux_offset {
        return Err(Error::DoesNotFit);
    }

    let mut payload = Vec::with_capacity(payload_len);
    payload.extend_from_slice(&meta);
    payload.extend_from_slice(&main);
    payload.resize(aux_offset, 0);
    payload.extend_from_slice(&aux);
    payload.resize(payload_len, 0);

    let mut message = Vec::with_capacity(payload_len + 40);
    if payload_len <= 0xff {
        message.extend_from_slice(&[NDEF_MB_ME | NDEF_SR | TNF_MIME, record_type.len() as u8, payload_len as u8]);
    } else {
        message.extend_from_slice(&[NDEF_MB_ME | TNF_MIME, record_type.len() as u8]);
        message.extend_from_slice(&(payload_len as u32).to_be_bytes());
    }
    message.extend_from_slice(record_type);
    message.extend_from_slice(&payload);

    let mut memory = Vec::with_capacity(memory_size);
    memory.extend_from_slice(&[0xe1, 0x40, units, 0x01, 0x03]);
    if message.len() < 0xff {
        memory.push(message.len() as u8);
    } else {
        memory.push(0xff);
        memory.extend_from_slice(&(message.len() as u16).to_be_bytes());
    }
    memory.extend_from_slice(&message);
    memory.push(0xfe);
    if memory.len() > 4 + data_area {
        return Err(Error::DoesNotFit);
    }
    memory.resize(memory_size, 0);
    Ok(memory)
}

/// A CBOR map with the fields in key order.
fn encode_map(fields: &[Field]) -> Vec<u8> {
    let mut sorted: Vec<&Field> = fields.iter().collect();
    sorted.sort_by_key(|f| f.def.key);
    sorted.dedup_by_key(|f| f.def.key);
    let mut out = Vec::new();
    write_head(&mut out, 5, sorted.len() as u64);
    for field in sorted {
        write_head(&mut out, 0, u64::from(field.def.key));
        encode_value(&mut out, &field.value);
    }
    out
}

pub(crate) fn encode_value(out: &mut Vec<u8>, value: &FieldValue) {
    match value {
        FieldValue::Bool(b) => out.push(if *b { 0xf5 } else { 0xf4 }),
        FieldValue::Int(n) | FieldValue::Timestamp(n) => encode_int(out, *n),
        FieldValue::Number(f) => encode_number(out, *f),
        FieldValue::String(s) => {
            write_head(out, 3, s.len() as u64);
            out.extend_from_slice(s.as_bytes());
        }
        FieldValue::Bytes(b) | FieldValue::ColorRgba(b) => {
            write_head(out, 2, b.len() as u64);
            out.extend_from_slice(b);
        }
        FieldValue::Uuid(u) => {
            write_head(out, 2, 16);
            out.extend_from_slice(&u.0);
        }
        FieldValue::Enum(e) => write_head(out, 0, u64::from(e.key)),
        FieldValue::EnumArray(items) => {
            write_head(out, 4, items.len() as u64);
            for e in items {
                write_head(out, 0, u64::from(e.key));
            }
        }
        FieldValue::ColorLab(lab) => {
            write_head(out, 4, 3);
            for v in lab {
                encode_number(out, *v);
            }
        }
    }
}

fn encode_int(out: &mut Vec<u8>, n: i64) {
    if n >= 0 {
        write_head(out, 0, n as u64);
    } else {
        write_head(out, 1, (-1 - n) as u64);
    }
}

/// Whole numbers as integers, others as single precision floats.
fn encode_number(out: &mut Vec<u8>, f: f64) {
    let whole = f as i64;
    if whole as f64 == f && whole.unsigned_abs() < 1 << 53 {
        encode_int(out, whole);
    } else {
        out.push(0xfa);
        out.extend_from_slice(&(f as f32).to_be_bytes());
    }
}
