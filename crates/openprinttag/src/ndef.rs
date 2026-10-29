//! NFC-V (Type 5 tag) memory layout: capability container, TLVs and the NDEF message.

use alloc::string::String;

use crate::{Error, MIME_TYPE, RootInfo};

pub(crate) struct Found {
    pub root: RootInfo,
    pub payload_offset: usize,
    pub payload_size: usize,
    pub uri: Option<String>,
}

const TNF_WELL_KNOWN: u8 = 0x01;
const TNF_MIME: u8 = 0x02;

pub(crate) fn find_payload(memory: &[u8]) -> Result<Found, Error> {
    let byte = |i: usize| memory.get(i).copied().ok_or(Error::Truncated);

    // Capability container: magic E1 (or E2), version, data area size / 8, features.
    // A size byte of 0 means the 8-byte form with the size in bytes 6..8.
    if !matches!(byte(0)?, 0xe1 | 0xe2) {
        return Err(Error::NoCapabilityContainer);
    }
    let (cc_capacity, mut pos) = match byte(2)? {
        0 => ((usize::from(byte(6)?) << 8 | usize::from(byte(7)?)) * 8, 8),
        n => (usize::from(n) * 8, 4),
    };

    // Walk the TLVs up to the NDEF one (0x03); 0x00 is padding without a length
    let (start, len) = loop {
        let tag = byte(pos)?;
        pos += 1;
        match tag {
            0x00 => continue,
            0xfe => return Err(Error::NoNdefTlv),
            _ => {}
        }
        let mut len = usize::from(byte(pos)?);
        pos += 1;
        if len == 0xff {
            len = usize::from(byte(pos)?) << 8 | usize::from(byte(pos + 1)?);
            pos += 2;
        }
        if tag == 0x03 {
            break (pos, len);
        }
        pos += len;
    };
    let message = memory.get(start..start + len).ok_or(Error::Truncated)?;

    let mut uri = None;
    let mut rec = 0;
    while rec < message.len() {
        let header = message[rec];
        let get = |i: usize| message.get(i).copied().ok_or(Error::InvalidNdef);
        let short = header & 0x10 != 0;
        let has_id = header & 0x08 != 0;
        let chunked = header & 0x20 != 0;
        let tnf = header & 0x07;

        let type_len = usize::from(get(rec + 1)?);
        let mut p = rec + 2;
        let payload_len = if short {
            p += 1;
            usize::from(get(p - 1)?)
        } else {
            p += 4;
            (0..4).try_fold(0usize, |acc, i| Ok::<_, Error>(acc << 8 | usize::from(get(rec + 2 + i)?)))?
        };
        let id_len = if has_id {
            p += 1;
            usize::from(get(p - 1)?)
        } else {
            0
        };
        let record_type = message.get(p..p + type_len).ok_or(Error::InvalidNdef)?;
        let payload_start = p + type_len + id_len;
        let payload = message.get(payload_start..payload_start + payload_len).ok_or(Error::InvalidNdef)?;

        // The spec forbids chunking the OpenPrintTag record, so chunks are never it
        if !chunked {
            if tnf == TNF_WELL_KNOWN && record_type == b"U" {
                uri = decode_uri(payload);
            } else if tnf == TNF_MIME && record_type == MIME_TYPE.as_bytes() {
                return Ok(Found {
                    root: RootInfo { cc_capacity, ndef_tlv_payload_start: start, ndef_tlv_payload_size: len },
                    payload_offset: start + payload_start,
                    payload_size: payload_len,
                    uri,
                });
            }
        }
        if header & 0x40 != 0 {
            break; // message end
        }
        rec = payload_start + payload_len;
    }
    Err(Error::NoOpenPrintTagRecord)
}

/// URI record: one prefix code byte, then the rest of the URI (NFC Forum URI RTD).
fn decode_uri(payload: &[u8]) -> Option<String> {
    const PREFIXES: [&str; 36] = [
        "",
        "http://www.",
        "https://www.",
        "http://",
        "https://",
        "tel:",
        "mailto:",
        "ftp://anonymous:anonymous@",
        "ftp://ftp.",
        "ftps://",
        "sftp://",
        "smb://",
        "nfs://",
        "ftp://",
        "dav://",
        "news:",
        "telnet://",
        "imap:",
        "rtsp://",
        "urn:",
        "pop:",
        "sip:",
        "sips:",
        "tftp:",
        "btspp://",
        "btl2cap://",
        "btgoep://",
        "tcpobex://",
        "irdaobex://",
        "file://",
        "urn:epc:id:",
        "urn:epc:tag:",
        "urn:epc:pat:",
        "urn:epc:raw:",
        "urn:epc:",
        "urn:nfc:",
    ];
    let (code, rest) = payload.split_first()?;
    let prefix = PREFIXES.get(usize::from(*code)).copied().unwrap_or("");
    let rest = core::str::from_utf8(rest).ok()?;
    Some(alloc::format!("{prefix}{rest}"))
}
