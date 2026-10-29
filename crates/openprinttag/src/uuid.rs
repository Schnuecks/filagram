//! UUIDs and their derivation (spec section 3.2: UUIDv5 over brand-specific IDs).

use core::fmt;

use sha1::{Digest, Sha1};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Uuid(pub [u8; 16]);

pub(crate) const BRAND_NAMESPACE: Uuid = Uuid(hex16("5269dfb71559440a85beaba5f3eff2d2"));
pub(crate) const MATERIAL_NAMESPACE: Uuid = Uuid(hex16("616fc86d7d99495396c746d2836b9be9"));
pub(crate) const PACKAGE_NAMESPACE: Uuid = Uuid(hex16("6f7d485edb8d4979904ea231cd6602b2"));
pub(crate) const INSTANCE_NAMESPACE: Uuid = Uuid(hex16("31062f81b5bd4f86a5f846367e841508"));

impl Uuid {
    /// UUIDv5 (SHA-1) of the namespace and the concatenated parts (RFC 4122, 4.3).
    pub fn v5(namespace: Uuid, parts: &[&[u8]]) -> Uuid {
        let mut hasher = Sha1::new();
        hasher.update(namespace.0);
        for part in parts {
            hasher.update(part);
        }
        let hash = hasher.finalize();
        let mut bytes = [0u8; 16];
        bytes.copy_from_slice(&hash[..16]);
        bytes[6] = (bytes[6] & 0x0f) | 0x50;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Uuid(bytes)
    }
}

impl fmt::Display for Uuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, b) in self.0.iter().enumerate() {
            if matches!(i, 4 | 6 | 8 | 10) {
                f.write_str("-")?;
            }
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Uuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

const fn hex16(s: &str) -> [u8; 16] {
    const fn nibble(c: u8) -> u8 {
        match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => panic!("not a hex digit"),
        }
    }
    let s = s.as_bytes();
    let mut out = [0u8; 16];
    let mut i = 0;
    while i < 16 {
        out[i] = (nibble(s[2 * i]) << 4) | nibble(s[2 * i + 1]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;

    #[test]
    fn spec_example_brand() {
        // From the spec, section 3.2.1
        let brand = Uuid::v5(BRAND_NAMESPACE, &[b"Prusament"]);
        assert_eq!(brand.to_string(), "ae5ff34e-298e-50c9-8f77-92a97fb30b09");
    }
}
