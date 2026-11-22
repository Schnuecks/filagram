//! Minimal CBOR decoder (RFC 8949), just enough for OpenPrintTag sections.
//!
//! Supports definite and indefinite containers and half, single and double floats.
//! The reader tracks byte positions, so callers can keep unknown items verbatim.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::Error;

/// Nesting limit; OpenPrintTag data is at most two levels deep (map of arrays).
const MAX_DEPTH: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Uint(u64),
    /// Negative integer, stored as `n` for the value `-1 - n`.
    Nint(u64),
    Bytes(Vec<u8>),
    Text(String),
    Array(Vec<Value>),
    Map(Vec<(Value, Value)>),
    Tag(u64, Box<Value>),
    Bool(bool),
    Null,
    Undefined,
    Simple(u8),
    Float(f64),
}

impl Value {
    pub fn as_i64(&self) -> Option<i64> {
        match *self {
            Value::Uint(n) => i64::try_from(n).ok(),
            Value::Nint(n) => i64::try_from(n).ok().map(|n| -1 - n),
            _ => None,
        }
    }

    /// Integers and floats as `f64`.
    pub fn as_f64(&self) -> Option<f64> {
        match *self {
            Value::Uint(n) => Some(n as f64),
            Value::Nint(n) => Some(-1.0 - n as f64),
            Value::Float(f) => Some(f),
            _ => None,
        }
    }
}

/// Appends the head of an item: major type and its argument, in the shortest form.
pub fn write_head(out: &mut Vec<u8>, major: u8, arg: u64) {
    let major = major << 5;
    match arg {
        0..=23 => out.push(major | arg as u8),
        24..=0xff => out.extend_from_slice(&[major | 24, arg as u8]),
        0x100..=0xffff => {
            out.push(major | 25);
            out.extend_from_slice(&(arg as u16).to_be_bytes());
        }
        0x1_0000..=0xffff_ffff => {
            out.push(major | 26);
            out.extend_from_slice(&(arg as u32).to_be_bytes());
        }
        _ => {
            out.push(major | 27);
            out.extend_from_slice(&arg.to_be_bytes());
        }
    }
}

pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn read(&mut self) -> Result<Value, Error> {
        self.read_value(0)
    }

    /// Start of a map: `Some(len)` for definite maps, `None` for indefinite ones.
    pub fn map_header(&mut self) -> Result<Option<u64>, Error> {
        let (major, arg) = self.header()?;
        match (major, arg) {
            (5, Arg::Len(n)) => Ok(Some(n)),
            (5, Arg::Indefinite) => Ok(None),
            _ => Err(Error::InvalidCbor),
        }
    }

    /// Consumes a break byte (end of an indefinite container) if one is next.
    pub fn take_break(&mut self) -> Result<bool, Error> {
        match self.data.get(self.pos) {
            Some(0xff) => {
                self.pos += 1;
                Ok(true)
            }
            Some(_) => Ok(false),
            None => Err(Error::Truncated),
        }
    }

    fn byte(&mut self) -> Result<u8, Error> {
        let b = *self.data.get(self.pos).ok_or(Error::Truncated)?;
        self.pos += 1;
        Ok(b)
    }

    fn bytes(&mut self, len: u64) -> Result<&'a [u8], Error> {
        let len = usize::try_from(len).map_err(|_| Error::Truncated)?;
        let end = self.pos.checked_add(len).ok_or(Error::Truncated)?;
        let slice = self.data.get(self.pos..end).ok_or(Error::Truncated)?;
        self.pos = end;
        Ok(slice)
    }

    fn uint(&mut self, size: usize) -> Result<u64, Error> {
        Ok(self.bytes(size as u64)?.iter().fold(0u64, |acc, b| (acc << 8) | u64::from(*b)))
    }

    fn header(&mut self) -> Result<(u8, Arg), Error> {
        let initial = self.byte()?;
        let major = initial >> 5;
        let info = initial & 0x1f;
        let arg = match info {
            0..=23 => Arg::Len(u64::from(info)),
            24 => Arg::Len(self.uint(1)?),
            25 => Arg::Len(self.uint(2)?),
            26 => Arg::Len(self.uint(4)?),
            27 => Arg::Len(self.uint(8)?),
            31 if matches!(major, 2..=5 | 7) => Arg::Indefinite,
            _ => return Err(Error::InvalidCbor),
        };
        // Floats need the width, which the argument value alone does not tell
        if major == 7 && (25..=27).contains(&info) {
            let Arg::Len(bits) = arg else { unreachable!() };
            let f = match info {
                25 => f16_to_f64(bits as u16),
                26 => f64::from(f32::from_bits(bits as u32)),
                _ => f64::from_bits(bits),
            };
            return Ok((major, Arg::Float(f)));
        }
        Ok((major, arg))
    }

    fn read_value(&mut self, depth: usize) -> Result<Value, Error> {
        if depth > MAX_DEPTH {
            return Err(Error::InvalidCbor);
        }
        let (major, arg) = self.header()?;
        Ok(match (major, arg) {
            (0, Arg::Len(n)) => Value::Uint(n),
            (1, Arg::Len(n)) => Value::Nint(n),
            (2, Arg::Len(n)) => Value::Bytes(self.bytes(n)?.to_vec()),
            (2, Arg::Indefinite) => Value::Bytes(self.chunks(2)?),
            (3, Arg::Len(n)) => Value::Text(text(self.bytes(n)?.to_vec())?),
            (3, Arg::Indefinite) => Value::Text(text(self.chunks(3)?)?),
            (4, Arg::Len(n)) => {
                let mut items = Vec::new();
                for _ in 0..n {
                    items.push(self.read_value(depth + 1)?);
                }
                Value::Array(items)
            }
            (4, Arg::Indefinite) => {
                let mut items = Vec::new();
                while !self.take_break()? {
                    items.push(self.read_value(depth + 1)?);
                }
                Value::Array(items)
            }
            (5, Arg::Len(n)) => {
                let mut entries = Vec::new();
                for _ in 0..n {
                    let key = self.read_value(depth + 1)?;
                    entries.push((key, self.read_value(depth + 1)?));
                }
                Value::Map(entries)
            }
            (5, Arg::Indefinite) => {
                let mut entries = Vec::new();
                while !self.take_break()? {
                    let key = self.read_value(depth + 1)?;
                    entries.push((key, self.read_value(depth + 1)?));
                }
                Value::Map(entries)
            }
            (6, Arg::Len(tag)) => Value::Tag(tag, Box::new(self.read_value(depth + 1)?)),
            (7, Arg::Float(f)) => Value::Float(f),
            (7, Arg::Len(20)) => Value::Bool(false),
            (7, Arg::Len(21)) => Value::Bool(true),
            (7, Arg::Len(22)) => Value::Null,
            (7, Arg::Len(23)) => Value::Undefined,
            (7, Arg::Len(n)) if n < 256 && n != 31 => Value::Simple(n as u8),
            _ => return Err(Error::InvalidCbor),
        })
    }

    /// Concatenates the chunks of an indefinite byte or text string.
    fn chunks(&mut self, major: u8) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        while !self.take_break()? {
            match self.header()? {
                (m, Arg::Len(n)) if m == major => out.extend_from_slice(self.bytes(n)?),
                _ => return Err(Error::InvalidCbor),
            }
        }
        Ok(out)
    }
}

enum Arg {
    Len(u64),
    Indefinite,
    Float(f64),
}

fn text(bytes: Vec<u8>) -> Result<String, Error> {
    String::from_utf8(bytes).map_err(|_| Error::InvalidCbor)
}

fn f16_to_f64(bits: u16) -> f64 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = i32::from((bits >> 10) & 0x1f);
    let mant = f64::from(bits & 0x3ff);
    sign * match exp {
        0 => mant * pow2(-24),
        31 if mant == 0.0 => f64::INFINITY,
        31 => f64::NAN,
        _ => (1.0 + mant / 1024.0) * pow2(exp - 15),
    }
}

/// `2^exp` without `std` (`f64::powi` needs it).
fn pow2(exp: i32) -> f64 {
    f64::from_bits(((exp + 1023) as u64) << 52)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(bytes: &[u8]) -> Value {
        Reader::new(bytes).read().unwrap()
    }

    #[test]
    fn integers() {
        assert_eq!(decode(&[0x17]), Value::Uint(23));
        assert_eq!(decode(&[0x19, 0x03, 0xe8]), Value::Uint(1000));
        assert_eq!(decode(&[0x38, 0x63]).as_i64(), Some(-100));
    }

    #[test]
    fn half_floats() {
        // 1.0, 1.5, 65504, 5.960464477539063e-8 (smallest subnormal), -2.0
        assert_eq!(decode(&[0xf9, 0x3c, 0x00]), Value::Float(1.0));
        assert_eq!(decode(&[0xf9, 0x3e, 0x00]), Value::Float(1.5));
        assert_eq!(decode(&[0xf9, 0x7b, 0xff]), Value::Float(65504.0));
        assert_eq!(decode(&[0xf9, 0x00, 0x01]), Value::Float(5.960464477539063e-8));
        assert_eq!(decode(&[0xf9, 0xc0, 0x00]), Value::Float(-2.0));
    }

    #[test]
    fn indefinite_containers() {
        // {_ 1: [_ 2, 3], 4: (_ "ab" "c")}
        let v = decode(&[0xbf, 0x01, 0x9f, 0x02, 0x03, 0xff, 0x04, 0x7f, 0x62, b'a', b'b', 0x61, b'c', 0xff, 0xff]);
        assert_eq!(
            v,
            Value::Map(alloc::vec![
                (Value::Uint(1), Value::Array(alloc::vec![Value::Uint(2), Value::Uint(3)])),
                (Value::Uint(4), Value::Text("abc".into())),
            ])
        );
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(Reader::new(&[0x19, 0x03]).read(), Err(Error::Truncated));
        assert_eq!(Reader::new(&[0x1c]).read(), Err(Error::InvalidCbor));
        assert_eq!(Reader::new(&[0x62, 0xff, 0xfe]).read(), Err(Error::InvalidCbor));
    }
}
