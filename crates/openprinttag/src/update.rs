//! Changes single fields of a tag and leaves everything else on it as it is.

use alloc::vec;
use alloc::vec::Vec;

use crate::cbor::{Reader, Value, write_head};
use crate::encode::encode_value;
use crate::{Error, Field, FieldDef, FieldValue, Region, Section, Tag, encode_nfcv};

/// A new value for one field, or `None` to take the field off the tag.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub def: &'static FieldDef,
    pub value: Option<FieldValue>,
}

impl Change {
    /// A change of the field `name` of `table`, if the table has such a field.
    pub fn new(table: &'static [FieldDef], name: &str, value: Option<FieldValue>) -> Option<Change> {
        table.iter().find(|d| d.name == name).map(|def| Change { def, value })
    }
}

/// Applies changes to the main and the aux section of an NFC-V memory image. All other
/// fields keep their bytes, whether this build knows them or not, and so does everything
/// around the sections, such as a URI record.
///
/// If a section has no room for the changes, the tag is laid out anew with the same fields;
/// where that would lose something, the memory stays as it is and the error says why.
pub fn update_nfcv(memory: &mut [u8], main: &[Change], aux: &[Change]) -> Result<(), Error> {
    let tag = Tag::from_nfcv(memory)?;
    if tag.main.region.corrupt {
        return Err(Error::InvalidCbor);
    }
    let sections = rewrite_region(memory, &tag.main.region, main).and_then(|new_main| {
        let new_aux = match tag.aux.as_ref().filter(|a| !a.region.corrupt) {
            Some(a) => Some((a.region, rewrite_region(memory, &a.region, aux).map_err(aux_full)?)),
            None if aux.is_empty() => None,
            None => return Err(Error::NoAuxRegion),
        };
        Ok((new_main, new_aux))
    });
    match sections {
        Ok((new_main, new_aux)) => {
            put(memory, &tag.main.region, &new_main);
            if let Some((region, new_aux)) = new_aux {
                put(memory, &region, &new_aux);
            }
            Ok(())
        }
        Err(reason) => {
            let known = |s: &Section| s.unknown.is_empty() && s.invalid.is_empty();
            if tag.uri.is_some() || !known(&tag.main) || !tag.aux.as_ref().is_none_or(known) {
                return Err(reason);
            }
            let main = apply(&tag.main.fields, main);
            let aux = apply(tag.aux.as_ref().map_or(&[], |a| &a.fields), aux);
            memory.copy_from_slice(&encode_nfcv(memory.len(), &main, &aux).map_err(|_| reason)?);
            Ok(())
        }
    }
}

/// The new content of a region: its CBOR map with the changes, every other pair verbatim,
/// padded with zeros to the size of the region.
pub(crate) fn rewrite_region(memory: &[u8], region: &Region, changes: &[Change]) -> Result<Vec<u8>, Error> {
    let old = &memory[region.absolute_offset..region.absolute_offset + region.size];
    if changes.is_empty() {
        return Ok(old.to_vec());
    }
    let mut pairs = Vec::with_capacity(region.size);
    let mut count = 0u64;
    let mut done = vec![false; changes.len()];
    let mut put = |pairs: &mut Vec<u8>, count: &mut u64, i: usize| {
        let first = !core::mem::replace(&mut done[i], true);
        if let Some(value) = changes[i].value.as_ref().filter(|_| first) {
            write_head(pairs, 0, u64::from(changes[i].def.key));
            encode_value(pairs, value);
            *count += 1;
        }
    };

    let mut reader = Reader::new(old);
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
        match changes.iter().position(|c| key == Value::Uint(u64::from(c.def.key))) {
            Some(i) => put(&mut pairs, &mut count, i),
            None => {
                pairs.extend_from_slice(&old[start..reader.position()]);
                count += 1;
            }
        }
    }
    // Fields the section did not have yet
    for i in 0..changes.len() {
        put(&mut pairs, &mut count, i);
    }

    let mut out = Vec::with_capacity(region.size);
    write_head(&mut out, 5, count);
    out.extend_from_slice(&pairs);
    if out.len() > region.size {
        return Err(Error::DoesNotFit);
    }
    out.resize(region.size, 0);
    Ok(out)
}

/// An aux section that does not fit has its own error.
pub(crate) fn aux_full(e: Error) -> Error {
    if e == Error::DoesNotFit { Error::AuxRegionFull } else { e }
}

fn put(memory: &mut [u8], region: &Region, content: &[u8]) {
    memory[region.absolute_offset..region.absolute_offset + region.size].copy_from_slice(content);
}

fn apply(fields: &[Field], changes: &[Change]) -> Vec<Field> {
    let changed = |f: &&Field| !changes.iter().any(|c| c.def.key == f.def.key);
    let new = changes.iter().filter_map(|c| Some(Field { def: c.def, value: c.value.clone()? }));
    fields.iter().filter(changed).cloned().chain(new).collect()
}
