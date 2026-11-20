//! ISO/IEC 15693 framing for the ST25R3916 stream modes.
//!
//! The chip has no ISO 15693 framing of its own. Requests go out in "subcarrier stream" mode
//! as pulse-position symbols that the chip sends bit by bit; answers come back as raw
//! Manchester half-bits. This module turns frames into symbols and half-bits back into frames.
//! Coding and decoding follow M5Stack's M5Unit-NFC library (MIT).

/// Request flag: high data rate (26.48 kbit/s).
pub const FLAG_HIGH_RATE: u8 = 0x02;
/// Request flag: inventory request; changes the meaning of the upper flags.
pub const FLAG_INVENTORY: u8 = 0x04;
/// Request flag (no inventory): the request carries the UID of one tag.
pub const FLAG_ADDRESS: u8 = 0x20;
/// Request flag (inventory): one slot instead of 16.
pub const FLAG_ONE_SLOT: u8 = 0x20;

pub const CMD_INVENTORY: u8 = 0x01;
pub const CMD_READ_SINGLE_BLOCK: u8 = 0x20;
pub const CMD_WRITE_SINGLE_BLOCK: u8 = 0x21;
pub const CMD_READ_MULTIPLE_BLOCKS: u8 = 0x23;
pub const CMD_GET_SYSTEM_INFO: u8 = 0x2b;

const SOF_1OF4: u8 = 0x21;
const EOF: u8 = 0x04;
/// Symbols for the bit pairs 00, 01, 10, 11 in 1-of-4 coding.
const PAIR_1OF4: [u8; 4] = [0x02, 0x08, 0x20, 0x80];
/// Half-bits of the answer's start of frame, in the low five bits of the first byte.
const SOF_VICC: u8 = 0x17;
/// Collisions (invalid half-bit pairs) are tolerated in this many leading bits.
const IGNORE_BITS: usize = 16;

/// ISO 15693 CRC (CRC-16/X-25): reflected 0x1021, start 0xFFFF, inverted, sent low byte first.
pub fn crc(data: &[u8]) -> u16 {
    let mut crc = 0xffffu16;
    for &b in data {
        crc ^= u16::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0x8408 } else { crc >> 1 };
        }
    }
    !crc
}

/// Symbols needed for a request of `len` bytes: SOF, four per byte plus CRC, EOF.
pub const fn encoded_len(len: usize) -> usize {
    1 + (len + 2) * 4 + 1
}

/// Encodes a request in 1-of-4 coding with CRC, SOF and EOF, for subcarrier stream mode.
/// Returns the number of symbols written, or `None` if `out` is too short.
pub fn encode_request(request: &[u8], out: &mut [u8]) -> Option<usize> {
    let n = encoded_len(request.len());
    if out.len() < n || request.is_empty() {
        return None;
    }
    let crc = crc(request).to_le_bytes();
    out[0] = SOF_1OF4;
    let mut i = 1;
    for &byte in request.iter().chain(crc.iter()) {
        let mut b = byte;
        for _ in 0..4 {
            out[i] = PAIR_1OF4[usize::from(b & 0x03)];
            b >>= 2;
            i += 1;
        }
    }
    out[i] = EOF;
    Some(n)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// The answer does not start with the start of frame.
    Framing,
    /// Invalid half-bit pair (two tags answering at once, or noise).
    Collision,
    /// The bits do not end on a byte boundary.
    BitBoundary,
    /// Too short to hold anything besides the CRC.
    TooShort,
    Crc,
    /// The decoded frame does not fit into the output buffer.
    Overflow,
}

/// Decodes an answer from Manchester half-bits (LSB first) into bytes and checks its CRC.
/// Returns the length of the frame without the CRC.
pub fn decode_answer(raw: &[u8], out: &mut [u8]) -> Result<usize, DecodeError> {
    if raw.is_empty() || raw[0] & 0x1f != SOF_VICC {
        return Err(DecodeError::Framing);
    }
    out.fill(0);
    let half_bits = raw.len() * 8;
    let half_bit = |p: usize| (raw[p / 8] >> (p % 8)) & 1;
    let mut bits = 0usize;
    let mut mp = 5usize; // the start of frame takes five half-bits
    while mp + 2 < half_bits {
        let pair = half_bit(mp) | (half_bit(mp + 1) << 1);
        let mut eof = false;
        match pair {
            1 => bits += 1,
            2 => {
                let byte = bits / 8;
                if byte >= out.len() {
                    return Err(DecodeError::Overflow);
                }
                out[byte] |= 1 << (bits % 8);
                bits += 1;
            }
            _ => {}
        }
        if bits.is_multiple_of(8) {
            let at = mp / 8;
            if at + 1 < raw.len() && raw[at] & 0xe0 == 0xa0 && raw[at + 1] == 0x03 {
                eof = true;
            }
        }
        if (pair == 0 || pair == 3) && !eof {
            if bits >= IGNORE_BITS {
                return Err(DecodeError::Collision);
            }
            bits += 1;
        }
        if eof || bits >= out.len() * 8 {
            break;
        }
        mp += 2;
    }
    if !bits.is_multiple_of(8) {
        return Err(DecodeError::BitBoundary);
    }
    let len = bits / 8;
    if len <= 2 {
        return Err(DecodeError::TooShort);
    }
    let got = u16::from_le_bytes([out[len - 2], out[len - 1]]);
    if crc(&out[..len - 2]) != got {
        return Err(DecodeError::Crc);
    }
    Ok(len - 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_check_value() {
        // CRC-16/X-25 check value
        assert_eq!(crc(b"123456789"), 0x906e);
    }

    #[test]
    fn encodes_inventory() {
        let request = [FLAG_HIGH_RATE | FLAG_INVENTORY | FLAG_ONE_SLOT, CMD_INVENTORY, 0x00];
        let mut out = [0u8; encoded_len(3)];
        assert_eq!(encode_request(&request, &mut out), Some(22));
        assert_eq!(out[0], SOF_1OF4);
        assert_eq!(out[21], EOF);
        // 0x26 = 00 10 01 10 from the low pair up: 10, 01, 10, 00
        assert_eq!(&out[1..5], &[0x20, 0x08, 0x20, 0x02]);
    }

    /// Builds what the chip would put into the FIFO for an answer: start of frame, two
    /// half-bits per bit (01 for 0, 10 for 1, LSB first), end of frame.
    fn manchester(frame: &[u8]) -> ([u8; 64], usize) {
        let mut raw = [0u8; 64];
        let mut p = 0usize;
        let mut push = |raw: &mut [u8; 64], bit: u8| {
            raw[p / 8] |= bit << (p % 8);
            p += 1;
        };
        for bit in [1, 1, 1, 0, 1] {
            push(&mut raw, bit); // 0x17 in the low five bits
        }
        for &byte in frame {
            for i in 0..8 {
                let (a, b) = if byte >> i & 1 == 0 { (1, 0) } else { (0, 1) };
                push(&mut raw, a);
                push(&mut raw, b);
            }
        }
        // End of frame as the chip stores it: half-bits 1 0 1 1 1, then zeros. The last data
        // bit ends on bit 4 of a byte, so this reads as 0bx101_xxxx followed by 0x03.
        for bit in [1, 0, 1, 1, 1] {
            push(&mut raw, bit);
        }
        (raw, p.div_ceil(8))
    }

    #[test]
    fn decodes_answer_with_crc() {
        let mut frame = [0x00, 0x0d, 0x01, 0x02, 0x03, 0x04, 0, 0];
        let c = crc(&frame[..6]).to_le_bytes();
        frame[6] = c[0];
        frame[7] = c[1];
        let (raw, len) = manchester(&frame);
        let mut out = [0u8; 32];
        assert_eq!(decode_answer(&raw[..len], &mut out), Ok(6));
        assert_eq!(&out[..6], &frame[..6]);
    }

    #[test]
    fn rejects_bad_crc() {
        let frame = [0x00, 0x0d, 0x01, 0x02, 0x12, 0x34];
        let (raw, len) = manchester(&frame);
        let mut out = [0u8; 32];
        assert_eq!(decode_answer(&raw[..len], &mut out), Err(DecodeError::Crc));
    }

    #[test]
    fn rejects_missing_sof() {
        let mut out = [0u8; 8];
        assert_eq!(decode_answer(&[0x00, 0x00], &mut out), Err(DecodeError::Framing));
    }
}
