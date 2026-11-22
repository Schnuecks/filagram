//! Field definitions (generated from the spec YAML) and typed field values.

use alloc::string::String;
use alloc::vec::Vec;

use crate::cbor::Value;
use crate::uuid::Uuid;

include!(concat!(env!("OUT_DIR"), "/fields.rs"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    Bool,
    Int,
    Number,
    String,
    Bytes,
    Uuid,
    Timestamp,
    Enum,
    EnumArray,
    ColorRgba,
    ColorLab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Required {
    No,
    Recommended,
    Required,
}

#[derive(Debug, PartialEq)]
pub struct FieldDef {
    pub key: u32,
    pub name: &'static str,
    pub ty: FieldType,
    pub required: Required,
    /// `fff`, `sla`, `user_data` …; `None` for general fields.
    pub category: Option<&'static str>,
    pub unit: Option<&'static str>,
    pub max_length: Option<u32>,
    /// Known items of `enum` and `enum_array` fields.
    pub items: &'static [EnumItem],
}

#[derive(Debug, PartialEq)]
pub struct EnumItem {
    pub key: u32,
    pub name: &'static str,
}

/// An enum item; items newer than this build have no name but keep their key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnumValue {
    pub key: u32,
    pub name: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    Bool(bool),
    Int(i64),
    Number(f64),
    String(String),
    Bytes(Vec<u8>),
    Uuid(Uuid),
    /// Unix time in seconds.
    Timestamp(i64),
    Enum(EnumValue),
    EnumArray(Vec<EnumValue>),
    /// 3 (RGB) or 4 (RGBA) bytes.
    ColorRgba(Vec<u8>),
    ColorLab([f64; 3]),
}

impl FieldValue {
    pub fn as_i64(&self) -> Option<i64> {
        match *self {
            FieldValue::Int(n) | FieldValue::Timestamp(n) => Some(n),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match *self {
            FieldValue::Int(n) | FieldValue::Timestamp(n) => Some(n as f64),
            FieldValue::Number(f) => Some(f),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            FieldValue::String(s) => Some(s),
            _ => None,
        }
    }
}

impl FieldDef {
    /// Decodes a CBOR value according to the field type; `None` if it does not fit.
    pub(crate) fn decode(&self, value: &Value) -> Option<FieldValue> {
        Some(match self.ty {
            FieldType::Bool => match value {
                Value::Bool(b) => FieldValue::Bool(*b),
                _ => return None,
            },
            FieldType::Int => FieldValue::Int(value.as_i64()?),
            FieldType::Timestamp => FieldValue::Timestamp(value.as_i64()?),
            FieldType::Number => FieldValue::Number(value.as_f64()?),
            FieldType::String => match value {
                Value::Text(s) => FieldValue::String(s.clone()),
                _ => return None,
            },
            FieldType::Bytes => match value {
                Value::Bytes(b) => FieldValue::Bytes(b.clone()),
                _ => return None,
            },
            FieldType::Uuid => match value {
                Value::Bytes(b) => FieldValue::Uuid(Uuid(b.as_slice().try_into().ok()?)),
                _ => return None,
            },
            FieldType::Enum => FieldValue::Enum(self.enum_value(value)?),
            FieldType::EnumArray => match value {
                Value::Array(items) => {
                    FieldValue::EnumArray(items.iter().map(|v| self.enum_value(v)).collect::<Option<_>>()?)
                }
                _ => return None,
            },
            FieldType::ColorRgba => match value {
                Value::Bytes(b) if (3..=4).contains(&b.len()) => FieldValue::ColorRgba(b.clone()),
                _ => return None,
            },
            FieldType::ColorLab => match value {
                Value::Array(items) if items.len() == 3 => {
                    FieldValue::ColorLab([items[0].as_f64()?, items[1].as_f64()?, items[2].as_f64()?])
                }
                _ => return None,
            },
        })
    }

    /// The enum item called `name`, ignoring case.
    pub fn item(&self, name: &str) -> Option<EnumValue> {
        let item = self.items.iter().find(|i| i.name.eq_ignore_ascii_case(name))?;
        Some(EnumValue { key: item.key, name: Some(item.name) })
    }

    fn enum_value(&self, value: &Value) -> Option<EnumValue> {
        // Unknown items stay usable as long as they are in the spec's 0..=65535 range
        let key = u32::try_from(value.as_i64()?).ok().filter(|k| *k <= 65535)?;
        let name = self.items.iter().find(|i| i.key == key).map(|i| i.name);
        Some(EnumValue { key, name })
    }
}

pub(crate) fn find(table: &'static [FieldDef], key: &Value) -> Option<&'static FieldDef> {
    let key = u32::try_from(key.as_i64()?).ok()?;
    table.iter().find(|f| f.key == key)
}
