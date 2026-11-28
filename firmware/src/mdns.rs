//! Minimal mDNS responder (RFC 6762) so the station is reachable at `http://spoolstation.local/`
//! without looking up its DHCP address. Answers A and ANY queries for `spoolstation.local` and
//! announces the address whenever DHCP comes up.

use alloc::vec;

use embassy_futures::select::{Either, select};
use embassy_net::udp::{PacketMetadata, UdpSocket};
use embassy_net::{IpAddress, IpEndpoint, Ipv4Address, Stack};
use embassy_time::{Duration, Timer};
use esp_println::print;

const MDNS_ADDR: Ipv4Address = Ipv4Address::new(224, 0, 0, 251);
const MDNS_PORT: u16 = 5353;
const HOST_LABEL: &[u8] = b"spoolstation";
const LOCAL_LABEL: &[u8] = b"local";
const TYPE_A: u16 = 1;
const TYPE_ANY: u16 = 255;
const TTL_SECS: u32 = 120;

macro_rules! line {
    ($($arg:tt)*) => {{
        print!("{}\r\n", format_args!($($arg)*));
    }};
}

#[embassy_executor::task]
pub async fn task(stack: Stack<'static>) {
    // Buffers on the heap to keep the task's future small on core 1
    let mut rx_meta = vec![PacketMetadata::EMPTY; 4];
    let mut rx_buf = vec![0u8; 1024];
    let mut tx_meta = vec![PacketMetadata::EMPTY; 2];
    let mut tx_buf = vec![0u8; 256];
    let mut packet = vec![0u8; 512];

    let mut socket = UdpSocket::new(stack, &mut rx_meta, &mut rx_buf, &mut tx_meta, &mut tx_buf);
    if socket.bind(MDNS_PORT).is_err() {
        line!("MDNS: could not bind port {}", MDNS_PORT);
        return;
    }

    let multicast = IpEndpoint::new(IpAddress::Ipv4(MDNS_ADDR), MDNS_PORT);
    loop {
        stack.wait_config_up().await;
        let Some(config) = stack.config_v4() else {
            Timer::after(Duration::from_millis(500)).await;
            continue;
        };
        let ip = config.address.address().octets();
        if let Err(e) = stack.join_multicast_group(IpAddress::Ipv4(MDNS_ADDR)) {
            line!("MDNS: join multicast failed: {:?}", e);
        }
        let reply = build_response(ip);
        // Announce twice briefly apart so nearby hosts update their cache quickly
        let _ = socket.send_to(&reply, multicast).await;
        Timer::after(Duration::from_millis(250)).await;
        let _ = socket.send_to(&reply, multicast).await;

        loop {
            match select(socket.recv_from(&mut packet), stack.wait_config_down()).await {
                Either::First(Ok((n, meta))) => {
                    if let Some(unicast) = matches_our_query(&packet[..n]) {
                        let dest = if unicast { meta.endpoint } else { multicast };
                        let _ = socket.send_to(&reply, dest).await;
                    }
                }
                Either::First(Err(_)) => Timer::after(Duration::from_millis(100)).await,
                Either::Second(()) => break,
            }
        }
    }
}

/// Checks if `msg` is an mDNS query asking for `spoolstation.local` (A or ANY).
/// Returns `Some(true)` if the unicast-response (QU) bit was set, `Some(false)` for multicast.
fn matches_our_query(msg: &[u8]) -> Option<bool> {
    if msg.len() < 12 {
        return None;
    }
    // QR bit (0x80) must be 0 (query) and opcode (0x78) must be 0 (standard query)
    if msg[2] & 0xf8 != 0 {
        return None;
    }
    let qdcount = u16::from_be_bytes([msg[4], msg[5]]);
    let mut pos = 12usize;
    for _ in 0..qdcount {
        let (matched, next) = match_name(msg, pos)?;
        if next + 4 > msg.len() {
            return None;
        }
        let qtype = u16::from_be_bytes([msg[next], msg[next + 1]]);
        let qclass = u16::from_be_bytes([msg[next + 2], msg[next + 3]]);
        pos = next + 4;
        if matched && matches!(qtype, TYPE_A | TYPE_ANY) && (qclass & 0x7fff == 1 || qclass & 0x7fff == 255) {
            return Some(qclass & 0x8000 != 0);
        }
    }
    None
}

/// Walks a DNS name at `start` (supporting compression pointers) and reports whether it equals
/// `spoolstation.local`, together with the offset right after the name in the question section.
fn match_name(msg: &[u8], start: usize) -> Option<(bool, usize)> {
    let mut pos = start;
    let mut after = None;
    let mut hops = 0usize;
    let mut label_idx = 0usize;
    let mut matched = true;

    loop {
        if hops > 16 || pos >= msg.len() {
            return None;
        }
        let b = msg[pos];
        if b == 0 {
            let next = after.unwrap_or(pos + 1);
            return Some((matched && label_idx == 2, next));
        }
        if b & 0xc0 == 0xc0 {
            if pos + 1 >= msg.len() {
                return None;
            }
            if after.is_none() {
                after = Some(pos + 2);
            }
            pos = (usize::from(b & 0x3f) << 8) | usize::from(msg[pos + 1]);
            hops += 1;
            continue;
        }
        if b & 0xc0 != 0 {
            return None;
        }
        let len = usize::from(b);
        let label = msg.get(pos + 1..pos + 1 + len)?;
        matched &= match label_idx {
            0 => label.eq_ignore_ascii_case(HOST_LABEL),
            1 => label.eq_ignore_ascii_case(LOCAL_LABEL),
            _ => false,
        };
        label_idx += 1;
        pos += 1 + len;
    }
}

/// Authoritative mDNS A-record answer for `spoolstation.local`.
fn build_response(ip: [u8; 4]) -> [u8; 46] {
    let mut out = [0u8; 46];
    // Header: ID = 0, QR = 1 | AA = 1 (0x8400), ANCOUNT = 1
    out[2] = 0x84;
    out[7] = 1;
    // Name: \x0cspoolstation\x05local\x00
    let mut i = 12;
    out[i] = HOST_LABEL.len() as u8;
    i += 1;
    out[i..i + HOST_LABEL.len()].copy_from_slice(HOST_LABEL);
    i += HOST_LABEL.len();
    out[i] = LOCAL_LABEL.len() as u8;
    i += 1;
    out[i..i + LOCAL_LABEL.len()].copy_from_slice(LOCAL_LABEL);
    i += LOCAL_LABEL.len();
    out[i] = 0;
    i += 1;
    // Type A (1), Class IN + cache-flush (0x8001), TTL, RDLENGTH = 4, RDATA = IPv4
    out[i..i + 2].copy_from_slice(&TYPE_A.to_be_bytes());
    out[i + 2..i + 4].copy_from_slice(&0x8001u16.to_be_bytes());
    out[i + 4..i + 8].copy_from_slice(&TTL_SECS.to_be_bytes());
    out[i + 8..i + 10].copy_from_slice(&4u16.to_be_bytes());
    out[i + 10..i + 14].copy_from_slice(&ip);
    out
}
