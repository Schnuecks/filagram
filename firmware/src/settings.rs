//! Settings the station keeps in flash: Wi-Fi, the Spoolman address, the scale calibration
//! and whether firmware updates need the button.
//! Improv over USB and the web page change them; `wifi.conf` at build time only gives the
//! values a station starts with before anything was stored.
//!
//! The record lies in the nvs partition behind the zero, one sector on: "SPS2", the payload
//! length (u16), the payload as entries of key byte, length byte and value, then an FNV-1a
//! hash of the payload. The scale loop writes it, since it owns the flash.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use critical_section::Mutex;

/// Where the record starts in the nvs partition; the zero takes the first sector.
pub const OFFSET: u32 = 4096;
pub const MAX_LEN: usize = 512;
const MAGIC: &[u8; 4] = b"SPS2";

/// Fallback counts per gram before the scale has been calibrated on the web page.
pub const DEFAULT_COUNTS_PER_GRAM: f32 = -182.7;

const KEY_SSID: u8 = 1;
const KEY_PASSWORD: u8 = 2;
const KEY_SPOOLMAN: u8 = 3;
const KEY_COUNTS_PER_GRAM: u8 = 4;
const KEY_UPDATE_OPEN: u8 = 5;

/// From `wifi.conf` at build time.
const BUILD_SSID: Option<&str> = option_env!("SPOOL_WIFI_SSID");
const BUILD_PASSWORD: Option<&str> = option_env!("SPOOL_WIFI_PASSWORD");
const BUILD_SPOOLMAN: Option<&str> = option_env!("SPOOL_SPOOLMAN_URL");

#[derive(Clone, Default, PartialEq)]
pub struct Settings {
    pub ssid: Option<String>,
    pub password: String,
    /// `http://192.168.1.2:7912` or `http://spoolman.home.lan:7912`; `None` for off.
    pub spoolman: Option<String>,
    /// Scale calibration in raw HX711 counts per gram; `None` uses [`DEFAULT_COUNTS_PER_GRAM`].
    pub counts_per_gram: Option<f32>,
    /// Firmware updates over the network go through without pressing the button. Off by
    /// default; turning it on itself needs the button.
    pub update_open: bool,
}

impl Settings {
    /// What `wifi.conf` gave at build time.
    pub fn built_in() -> Settings {
        Settings {
            ssid: BUILD_SSID.map(String::from),
            password: BUILD_PASSWORD.unwrap_or("").into(),
            spoolman: BUILD_SPOOLMAN.map(String::from),
            counts_per_gram: None,
            update_open: false,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut payload = Vec::new();
        let mut put = |key: u8, value: &str| {
            let value = &value.as_bytes()[..value.len().min(255)];
            payload.push(key);
            payload.push(value.len() as u8);
            payload.extend_from_slice(value);
        };
        if let Some(ssid) = &self.ssid {
            put(KEY_SSID, ssid);
            put(KEY_PASSWORD, &self.password);
        }
        if let Some(url) = &self.spoolman {
            put(KEY_SPOOLMAN, url);
        }
        if let Some(cpg) = self.counts_per_gram.filter(|v| v.is_finite() && v.abs() >= 1.0) {
            put(KEY_COUNTS_PER_GRAM, &format!("{cpg:.3}"));
        }
        if self.update_open {
            put(KEY_UPDATE_OPEN, "1");
        }
        let mut record = Vec::with_capacity(payload.len() + 10);
        record.extend_from_slice(MAGIC);
        record.extend_from_slice(&(payload.len() as u16).to_le_bytes());
        record.extend_from_slice(&payload);
        record.extend_from_slice(&fnv1a(&payload).to_le_bytes());
        record
    }

    /// `None` unless `record` starts with a whole, intact record.
    pub fn decode(record: &[u8]) -> Option<Settings> {
        if record.get(..4)? != MAGIC {
            return None;
        }
        let len = usize::from(u16::from_le_bytes(record.get(4..6)?.try_into().ok()?));
        let payload = record.get(6..6 + len)?;
        let hash = u32::from_le_bytes(record.get(6 + len..10 + len)?.try_into().ok()?);
        if hash != fnv1a(payload) {
            return None;
        }
        let mut settings = Settings::default();
        let mut rest = payload;
        while let [key, len, more @ ..] = rest {
            let value = core::str::from_utf8(more.get(..usize::from(*len))?).ok()?;
            match *key {
                KEY_SSID => settings.ssid = Some(value.into()),
                KEY_PASSWORD => settings.password = value.into(),
                KEY_SPOOLMAN => settings.spoolman = Some(value.into()),
                KEY_COUNTS_PER_GRAM => {
                    settings.counts_per_gram = value.parse::<f32>().ok().filter(|v| v.is_finite() && v.abs() >= 1.0);
                }
                KEY_UPDATE_OPEN => settings.update_open = value == "1",
                _ => {}
            }
            rest = &more[usize::from(*len)..];
        }
        Some(settings)
    }
}

fn fnv1a(data: &[u8]) -> u32 {
    data.iter().fold(0x811c_9dc5u32, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

static CURRENT: Mutex<RefCell<Settings>> = Mutex::new(RefCell::new(Settings {
    ssid: None,
    password: String::new(),
    spoolman: None,
    counts_per_gram: None,
    update_open: false,
}));
/// Counts changes of the Wi-Fi credentials, so the connection task notices them.
static WIFI_GEN: AtomicU32 = AtomicU32::new(0);
/// Set when the settings are to be written to flash, taken by the scale loop.
static SAVE: AtomicBool = AtomicBool::new(false);
/// A Spoolman address is set; read often by the scale loop.
static SPOOLMAN: AtomicBool = AtomicBool::new(false);
/// Active scale calibration as `f32::to_bits`; read every sample by the scale loop.
static COUNTS_PER_GRAM_BITS: AtomicU32 = AtomicU32::new(DEFAULT_COUNTS_PER_GRAM.to_bits());

/// At start: the stored settings, or the built-in ones without a record.
pub fn init(stored: Option<Settings>) {
    let settings = stored.unwrap_or_else(Settings::built_in);
    SPOOLMAN.store(settings.spoolman.is_some(), Ordering::Relaxed);
    COUNTS_PER_GRAM_BITS
        .store(settings.counts_per_gram.unwrap_or(DEFAULT_COUNTS_PER_GRAM).to_bits(), Ordering::Relaxed);
    critical_section::with(|cs| *CURRENT.borrow_ref_mut(cs) = settings);
}

pub fn get() -> Settings {
    critical_section::with(|cs| CURRENT.borrow_ref(cs).clone())
}

/// Name and password, if a network is set.
pub fn wifi() -> Option<(String, String)> {
    critical_section::with(|cs| {
        let s = CURRENT.borrow_ref(cs);
        s.ssid.clone().map(|ssid| (ssid, s.password.clone()))
    })
}

pub fn wifi_gen() -> u32 {
    WIFI_GEN.load(Ordering::Relaxed)
}

/// New credentials, used at once; returns their generation. Not stored until
/// [`request_save`].
pub fn set_wifi(ssid: Option<String>, password: String) -> u32 {
    critical_section::with(|cs| {
        let mut s = CURRENT.borrow_ref_mut(cs);
        s.ssid = ssid;
        s.password = password;
    });
    WIFI_GEN.fetch_add(1, Ordering::Relaxed) + 1
}

pub fn spoolman_url() -> Option<String> {
    critical_section::with(|cs| CURRENT.borrow_ref(cs).spoolman.clone())
}

pub fn spoolman_configured() -> bool {
    SPOOLMAN.load(Ordering::Relaxed)
}

pub fn set_spoolman(url: Option<String>) {
    let url = url.map(|u| String::from(u.trim())).filter(|u| !u.is_empty());
    SPOOLMAN.store(url.is_some(), Ordering::Relaxed);
    critical_section::with(|cs| CURRENT.borrow_ref_mut(cs).spoolman = url);
}

pub fn counts_per_gram() -> f32 {
    f32::from_bits(COUNTS_PER_GRAM_BITS.load(Ordering::Relaxed))
}

pub fn set_counts_per_gram(value: Option<f32>) {
    let value = value.filter(|v| v.is_finite() && v.abs() >= 1.0);
    COUNTS_PER_GRAM_BITS.store(value.unwrap_or(DEFAULT_COUNTS_PER_GRAM).to_bits(), Ordering::Relaxed);
    critical_section::with(|cs| CURRENT.borrow_ref_mut(cs).counts_per_gram = value);
}

pub fn update_open() -> bool {
    critical_section::with(|cs| CURRENT.borrow_ref(cs).update_open)
}

pub fn set_update_open(open: bool) {
    critical_section::with(|cs| CURRENT.borrow_ref_mut(cs).update_open = open);
}

pub fn request_save() {
    SAVE.store(true, Ordering::Relaxed);
}

pub fn take_save_request() -> bool {
    SAVE.swap(false, Ordering::Relaxed)
}
