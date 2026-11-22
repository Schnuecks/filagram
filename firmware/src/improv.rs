//! Improv Wi-Fi over the USB serial port (<https://www.improv-wifi.com/serial/>), so a browser
//! page with ESP Web Tools can set the Wi-Fi right after flashing.
//!
//! A packet is `IMPROV`, version 1, type, data length, data and a checksum, the low byte of
//! the sum of all bytes before it. The browser finds packets only at the start of a line, so
//! each one goes out after a newline; the log lines around it do no harm. The station answers
//! the current state, device information and new Wi-Fi settings; scanning for networks is
//! left to the browser's text field.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use embassy_time::{Duration, Instant, Timer};
use esp_hal::Blocking;
use esp_hal::usb::usb_serial_jtag::UsbSerialJtag;
use esp_println::{Printer, print};

use crate::settings;

const HEADER: &[u8; 6] = b"IMPROV";
const VERSION: u8 = 1;

const TYPE_STATE: u8 = 0x01;
const TYPE_ERROR: u8 = 0x02;
const TYPE_RPC: u8 = 0x03;
const TYPE_RESULT: u8 = 0x04;

const STATE_READY: u8 = 0x02;
const STATE_PROVISIONING: u8 = 0x03;
const STATE_PROVISIONED: u8 = 0x04;

const ERROR_NONE: u8 = 0x00;
const ERROR_INVALID_RPC: u8 = 0x01;
const ERROR_UNKNOWN_RPC: u8 = 0x02;
const ERROR_UNABLE_TO_CONNECT: u8 = 0x03;

const RPC_WIFI_SETTINGS: u8 = 0x01;
const RPC_CURRENT_STATE: u8 = 0x02;
const RPC_DEVICE_INFO: u8 = 0x03;

/// The browser gives up after 30 s; connecting and DHCP have to fit in.
const CONNECT_TIMEOUT_S: u64 = 25;
const POLL_MS: u64 = 20;

/// Firmware version with the commit it was built from; the install page offers an update
/// when the manifest's `version` differs.
pub const VERSION_TEXT: &str = env!("SPOOL_VERSION");
/// Firmware name for ESP Web Tools; the manifest's `name` must be the same.
pub const FIRMWARE_NAME: &str = "Spoolstation";
const DEVICE_NAME: &str = "Spoolstation";

macro_rules! line {
    ($($arg:tt)*) => {{
        print!("{}\r\n", format_args!($($arg)*));
    }};
}

#[embassy_executor::task]
pub async fn task(usb: UsbSerialJtag<'static, Blocking>) {
    let (mut rx, _tx) = usb.split();
    let mut buffer: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 64];
    loop {
        Timer::after(Duration::from_millis(POLL_MS)).await;
        let n = rx.drain_rx_fifo(&mut chunk);
        if n == 0 {
            continue;
        }
        buffer.extend_from_slice(&chunk[..n]);
        while let Some(packet) = take_packet(&mut buffer) {
            match packet {
                Ok((TYPE_RPC, data)) => rpc(&data).await,
                Ok(_) => {}
                Err(()) => send(TYPE_ERROR, &[ERROR_INVALID_RPC]),
            }
        }
    }
}

/// The next whole packet in `buffer`, skipping anything before a header; `Err` for a packet
/// with a wrong checksum. Leaves a partial packet in place.
fn take_packet(buffer: &mut Vec<u8>) -> Option<Result<(u8, Vec<u8>), ()>> {
    loop {
        // Drop bytes until the buffer starts with (the beginning of) a header
        let start = (0..buffer.len())
            .find(|&i| {
                let rest = &buffer[i..];
                let n = rest.len().min(HEADER.len());
                rest[..n] == HEADER[..n]
            })
            .unwrap_or(buffer.len());
        buffer.drain(..start);
        if buffer.len() < 9 {
            return None;
        }
        let len = usize::from(buffer[8]);
        if buffer.len() < 10 + len {
            return None;
        }
        let packet: Vec<u8> = buffer.drain(..10 + len).collect();
        if packet[6] != VERSION {
            continue;
        }
        let checksum = packet[..9 + len].iter().fold(0u8, |sum, &b| sum.wrapping_add(b));
        if checksum != packet[9 + len] {
            return Some(Err(()));
        }
        return Some(Ok((packet[7], packet[9..9 + len].to_vec())));
    }
}

async fn rpc(data: &[u8]) {
    let (Some(&command), Some(&len)) = (data.first(), data.get(1)) else {
        send(TYPE_ERROR, &[ERROR_INVALID_RPC]);
        return;
    };
    let Some(args) = data.get(2..2 + usize::from(len)) else {
        send(TYPE_ERROR, &[ERROR_INVALID_RPC]);
        return;
    };
    match command {
        RPC_CURRENT_STATE => {
            send(TYPE_ERROR, &[ERROR_NONE]);
            match url() {
                Some(url) => {
                    send(TYPE_STATE, &[STATE_PROVISIONED]);
                    send_result(RPC_CURRENT_STATE, &[&url]);
                }
                None => send(TYPE_STATE, &[STATE_READY]),
            }
        }
        RPC_DEVICE_INFO => {
            send(TYPE_ERROR, &[ERROR_NONE]);
            send_result(RPC_DEVICE_INFO, &[FIRMWARE_NAME, VERSION_TEXT, "ESP32-S3", DEVICE_NAME]);
        }
        RPC_WIFI_SETTINGS => {
            let Some((ssid, password)) = wifi_args(args) else {
                send(TYPE_ERROR, &[ERROR_INVALID_RPC]);
                return;
            };
            send(TYPE_ERROR, &[ERROR_NONE]);
            send(TYPE_STATE, &[STATE_PROVISIONING]);
            line!("SETUP: trying network {:?}", ssid.as_str());
            let before = settings::wifi();
            let generation = settings::set_wifi(Some(ssid), password);
            match connect(generation).await {
                Some(url) => {
                    line!("SETUP: connected, storing the network");
                    settings::request_save();
                    send(TYPE_STATE, &[STATE_PROVISIONED]);
                    send_result(RPC_WIFI_SETTINGS, &[&url]);
                }
                None => {
                    line!("SETUP: could not connect, back to the previous network");
                    let (ssid, password) = match before {
                        Some((s, p)) => (Some(s), p),
                        None => (None, String::new()),
                    };
                    settings::set_wifi(ssid, password);
                    send(TYPE_ERROR, &[ERROR_UNABLE_TO_CONNECT]);
                    send(TYPE_STATE, &[STATE_READY]);
                }
            }
        }
        _ => send(TYPE_ERROR, &[ERROR_UNKNOWN_RPC]),
    }
}

/// `ssid length, ssid, password length, password`.
fn wifi_args(args: &[u8]) -> Option<(String, String)> {
    let (&ssid_len, rest) = args.split_first()?;
    let ssid = rest.get(..usize::from(ssid_len))?;
    let (&pw_len, rest) = rest.get(usize::from(ssid_len)..)?.split_first()?;
    let password = rest.get(..usize::from(pw_len))?;
    let ssid = core::str::from_utf8(ssid).ok().filter(|s| !s.is_empty())?;
    Some((ssid.into(), core::str::from_utf8(password).ok()?.into()))
}

/// Waits for the credentials of `generation` to connect and get an address; the page URL.
async fn connect(generation: u32) -> Option<String> {
    let deadline = Instant::now() + Duration::from_secs(CONNECT_TIMEOUT_S);
    while Instant::now() < deadline {
        match crate::net::connect_result(generation) {
            Some(false) => return None,
            Some(true) => {
                if let Some(url) = url() {
                    return Some(url);
                }
            }
            None => {}
        }
        Timer::after(Duration::from_millis(200)).await;
    }
    None
}

/// The station's page, once it has an address.
fn url() -> Option<String> {
    let ip = crate::state::ip()?;
    Some(format!("http://{}.{}.{}.{}/", ip[0], ip[1], ip[2], ip[3]))
}

fn send_result(command: u8, strings: &[&str]) {
    let mut data = Vec::new();
    data.push(command);
    data.push(0);
    for s in strings {
        let s = &s.as_bytes()[..s.len().min(255)];
        data.push(s.len() as u8);
        data.extend_from_slice(s);
    }
    data[1] = (data.len() - 2) as u8;
    send(TYPE_RESULT, &data);
}

/// One packet, on a line of its own, in one write so no log line gets in between.
fn send(kind: u8, data: &[u8]) {
    let mut packet = Vec::with_capacity(data.len() + 12);
    packet.push(b'\n');
    packet.extend_from_slice(HEADER);
    packet.extend_from_slice(&[VERSION, kind, data.len() as u8]);
    packet.extend_from_slice(data);
    let checksum = packet[1..].iter().fold(0u8, |sum, &b| sum.wrapping_add(b));
    packet.push(checksum);
    packet.push(b'\n');
    Printer::write_bytes(&packet);
}
