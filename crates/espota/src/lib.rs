//! Firmware updates for ESP32 apps booted by the ESP-IDF bootloader, without the flash access:
//! the checks of an uploaded app image and the entries of the OTA data partition that select
//! the app to boot.
//!
//! * [`check_header`] looks at the first bytes of an image: magic byte, chip, appended hash and
//!   the app description, which only apps have.
//! * [`ImageHash`] hashes an image while it streams in and compares the SHA-256 the build
//!   appends as its last 32 bytes.
//! * [`select`] works out the OTA data entry that makes the bootloader start a given OTA slot,
//!   and in which of the two copies it goes.

#![no_std]

use sha2::{Digest, Sha256};

/// First byte of every ESP32 app image.
pub const IMAGE_MAGIC: u8 = 0xE9;
/// Chip ID of the ESP32-S3 in the image header.
pub const CHIP_ESP32S3: u16 = 9;
/// Bytes at the start of an image the checks need: the image header, the header of the first
/// segment and the magic word of the app description that starts that segment.
pub const HEADER_LEN: usize = 36;
/// Magic word of `esp_app_desc_t`; only apps have it, a bootloader image does not.
pub const APP_DESC_MAGIC: u32 = 0xABCD_5432;
/// Size of one entry in the OTA data partition; the two copies are a flash sector apart.
pub const ENTRY_LEN: usize = 32;
/// Offset of the second copy in the OTA data partition.
pub const SECOND_ENTRY_OFFSET: u32 = 0x1000;

/// Checks the header of an app image for `chip`.
pub fn check_header(header: &[u8], chip: u16) -> Result<(), &'static str> {
    if header.len() < HEADER_LEN {
        return Err("too_short");
    }
    if header[0] != IMAGE_MAGIC {
        return Err("not_an_app");
    }
    if u16::from_le_bytes([header[12], header[13]]) != chip {
        return Err("wrong_chip");
    }
    if header[23] != 1 {
        return Err("no_hash");
    }
    if u32::from_le_bytes([header[32], header[33], header[34], header[35]]) != APP_DESC_MAGIC {
        return Err("not_an_app");
    }
    Ok(())
}

/// SHA-256 over an image that arrives in pieces; the last 32 bytes are held back, since they
/// are the hash of everything before them.
pub struct ImageHash {
    sha: Sha256,
    tail: [u8; 32],
    tail_len: usize,
}

impl Default for ImageHash {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageHash {
    pub fn new() -> Self {
        Self { sha: Sha256::new(), tail: [0; 32], tail_len: 0 }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        // Whatever is held back moves into the hash as soon as 32 newer bytes exist
        let total = self.tail_len + data.len();
        if total <= 32 {
            self.tail[self.tail_len..total].copy_from_slice(data);
            self.tail_len = total;
            return;
        }
        let release = total - 32;
        let from_tail = release.min(self.tail_len);
        self.sha.update(&self.tail[..from_tail]);
        self.tail.copy_within(from_tail..self.tail_len, 0);
        self.tail_len -= from_tail;
        let from_data = release - from_tail;
        self.sha.update(&data[..from_data]);
        data = &data[from_data..];
        self.tail[self.tail_len..self.tail_len + data.len()].copy_from_slice(data);
        self.tail_len += data.len();
    }

    /// Whether the image ended with the SHA-256 of what came before.
    pub fn matches(self) -> bool {
        self.tail_len == 32 && self.sha.finalize().as_slice() == self.tail
    }
}

/// CRC-32 the bootloader checks the sequence number with (`esp_rom_crc32_le(UINT32_MAX, …)`).
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Sequence number of an OTA data entry, if the entry is valid.
pub fn sequence(entry: &[u8]) -> Option<u32> {
    if entry.len() < ENTRY_LEN {
        return None;
    }
    let word = |i: usize| u32::from_le_bytes(entry[i..i + 4].try_into().unwrap());
    let seq = word(0);
    (seq != u32::MAX && word(28) == crc32(&entry[..4])).then_some(seq)
}

/// An OTA data entry that selects sequence number `seq`, state undefined (no rollback).
pub fn entry(seq: u32) -> [u8; ENTRY_LEN] {
    let mut e = [0xFF; ENTRY_LEN];
    e[..4].copy_from_slice(&seq.to_le_bytes());
    e[28..].copy_from_slice(&crc32(&seq.to_le_bytes()).to_le_bytes());
    e
}

/// The entry that makes the bootloader start OTA slot `target` (0 or 1 with two slots) and
/// the copy (0 or 1) it goes in, from the sequence numbers of the two copies now.
///
/// The bootloader takes the valid copy with the higher sequence number and starts slot
/// `(seq - 1) % 2`; the new entry overwrites the other copy, so the current one stays until
/// the new one is complete.
pub fn select(current: [Option<u32>; 2], target: u8) -> ([u8; ENTRY_LEN], usize) {
    let newest = match current {
        [Some(a), Some(b)] => Some(if a >= b { (a, 0) } else { (b, 1) }),
        [Some(a), None] => Some((a, 0)),
        [None, Some(b)] => Some((b, 1)),
        [None, None] => None,
    };
    let (base, copy) = match newest {
        Some((seq, at)) => (seq, 1 - at),
        None => (0, 0),
    };
    let mut seq = base + 1;
    if (seq - 1) % 2 != u32::from(target) {
        seq += 1;
    }
    (entry(seq), copy)
}

/// The OTA slot (0 or 1) the bootloader starts with these copies, `None` without a valid one.
pub fn selected(current: [Option<u32>; 2]) -> Option<u8> {
    let seq = current[0].into_iter().chain(current[1]).max()?;
    Some(((seq - 1) % 2) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_the_rom_function() {
        // init 0, reflected, final xor: what esp_rom_crc32_le(UINT32_MAX, …) computes
        assert_eq!(crc32(b"123456789"), 0xD202_D277);
        assert_eq!(crc32(&1u32.to_le_bytes()), 0x4743_989A);
    }

    #[test]
    fn entries_round_trip() {
        assert_eq!(sequence(&entry(7)), Some(7));
        assert_eq!(sequence(&[0xFF; 32]), None);
        let mut broken = entry(7);
        broken[28] ^= 1;
        assert_eq!(sequence(&broken), None);
    }

    #[test]
    fn select_from_blank() {
        let (e, copy) = select([None, None], 1);
        assert_eq!((sequence(&e), copy), (Some(2), 0));
        let (e, copy) = select([None, None], 0);
        assert_eq!((sequence(&e), copy), (Some(1), 0));
    }

    #[test]
    fn select_alternates_copies() {
        // Slot 0 runs from sequence 1 in copy 0; the update to slot 1 goes into copy 1
        let (e, copy) = select([Some(1), None], 1);
        assert_eq!((sequence(&e), copy), (Some(2), 1));
        assert_eq!(selected([Some(1), Some(2)]), Some(1));
        // And back to slot 0 in copy 0
        let (e, copy) = select([Some(1), Some(2)], 0);
        assert_eq!((sequence(&e), copy), (Some(3), 0));
        assert_eq!(selected([Some(3), Some(2)]), Some(0));
    }

    #[test]
    fn header_checks() {
        let mut h = [0u8; HEADER_LEN];
        h[0] = IMAGE_MAGIC;
        h[12..14].copy_from_slice(&CHIP_ESP32S3.to_le_bytes());
        h[23] = 1;
        h[32..36].copy_from_slice(&APP_DESC_MAGIC.to_le_bytes());
        assert_eq!(check_header(&h, CHIP_ESP32S3), Ok(()));
        // A bootloader image: same chip and hash, but no app description
        h[32] = 0;
        assert_eq!(check_header(&h, CHIP_ESP32S3), Err("not_an_app"));
        h[32..36].copy_from_slice(&APP_DESC_MAGIC.to_le_bytes());
        assert_eq!(check_header(&h, 0), Err("wrong_chip"));
        h[23] = 0;
        assert_eq!(check_header(&h, CHIP_ESP32S3), Err("no_hash"));
        h[0] = 0;
        assert_eq!(check_header(&h, CHIP_ESP32S3), Err("not_an_app"));
        assert_eq!(check_header(&h[..10], CHIP_ESP32S3), Err("too_short"));
    }

    #[test]
    fn hash_over_pieces() {
        let body: [u8; 100] = core::array::from_fn(|i| i as u8);
        let digest = Sha256::digest(body);
        let mut image = [0u8; 132];
        image[..100].copy_from_slice(&body);
        image[100..].copy_from_slice(&digest);
        for piece in [1, 7, 31, 32, 33, 64, 132] {
            let mut h = ImageHash::new();
            for chunk in image.chunks(piece) {
                h.update(chunk);
            }
            assert!(h.matches(), "piece size {piece}");
        }
        image[5] ^= 1;
        let mut h = ImageHash::new();
        h.update(&image);
        assert!(!h.matches());
        let mut h = ImageHash::new();
        h.update(&image[..20]);
        assert!(!h.matches());
    }
}
