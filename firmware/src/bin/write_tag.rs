//! Writes an OpenPrintTag test image to a blank ISO 15693 tag on the station.
//!
//! The image is test vector 01 of the reference implementation (Prusament PLA Prusa Galaxy
//! Black, 1012 g), 312 bytes with its capability container. Only a tag whose memory is all
//! zero gets written, so a tag that holds anything is left alone. After writing, the memory
//! is read back and compared. Flash the station firmware again afterwards.
//!
//! Board and wiring as for the station: AtomS3 Lite, Hub on the Grove socket, Unit NFC on
//! the hub, SDA on G2, SCL on G1.

#![no_std]
#![no_main]

use esp_alloc as _;
use esp_backtrace as _;
use esp_hal::delay::Delay;
use esp_hal::i2c::master::{Config, I2c};
use esp_hal::main;
use esp_hal::time::Rate;
use esp_println::print;
use st25r3916::{St25r3916, Uid};

esp_bootloader_esp_idf::esp_app_desc!();

static IMAGE: &[u8] = include_bytes!("../../../spec/openprinttag/tests/encode_decode/01_data.bin");

const STARTUP_MS: u32 = 500;
const INIT_TRIES: u32 = 5;
const INIT_RETRY_MS: u32 = 200;
const POLL_MS: u32 = 300;
const MEMORY_MAX: usize = 1024;
/// Writes per block before giving up; a tag moved during the write may miss one.
const WRITE_TRIES: u32 = 3;

macro_rules! line {
    ($($arg:tt)*) => {{
        print!("{}\r\n", format_args!($($arg)*));
    }};
}

#[main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());
    let delay = Delay::new();
    delay.delay_millis(STARTUP_MS);

    let i2c = I2c::new(peripherals.I2C0, Config::default().with_frequency(Rate::from_khz(100)))
        .unwrap()
        .with_sda(peripherals.GPIO2)
        .with_scl(peripherals.GPIO1);
    let mut nfc = St25r3916::new(i2c, Delay::new());

    line!("write-tag: OpenPrintTag test image, {} bytes", IMAGE.len());
    let mut ready = false;
    for attempt in 1..=INIT_TRIES {
        match nfc.init_nfc_v() {
            Ok(()) => {
                ready = true;
                break;
            }
            Err(e) => line!("NFC: start failed (attempt {} of {}): {:?}", attempt, INIT_TRIES, e),
        }
        delay.delay_millis(INIT_RETRY_MS);
    }
    if !ready {
        line!("NFC: reader not available, nothing to do");
        loop {
            delay.delay_millis(1000);
        }
    }
    line!("NFC: ready; put a blank tag on the mark");

    let mut handled: Option<Uid> = None;
    loop {
        delay.delay_millis(POLL_MS);
        let uid = match nfc.inventory() {
            Ok(uid) => uid,
            Err(e) => {
                line!("NFC: inventory failed: {:?}", e);
                continue;
            }
        };
        if uid == handled {
            continue;
        }
        let Some(uid) = uid else {
            line!("NFC: tag removed; put the next one on the mark");
            handled = None;
            continue;
        };
        line!("NFC: tag {}", Hex(&uid));
        if handle(&mut nfc, &uid) {
            handled = Some(uid);
        }
    }
}

/// Writes the image to a blank tag. Returns true when the tag needs no further attempt.
fn handle<I: embedded_hal::i2c::I2c>(nfc: &mut St25r3916<I, Delay>, uid: &Uid) -> bool
where
    I::Error: core::fmt::Debug,
{
    let info = match nfc.system_info(uid) {
        Ok(info) => info,
        Err(e) => {
            line!("NFC: system information failed: {:?}", e);
            return false;
        }
    };
    let size = info.memory_size();
    let bs = usize::from(info.block_size);
    line!("NFC: {} blocks of {} bytes", info.blocks, info.block_size);
    if size < IMAGE.len() || bs == 0 || size > MEMORY_MAX {
        line!("NFC: tag memory of {} bytes does not suit the image, left alone", size);
        return true;
    }

    let mut memory = [0u8; MEMORY_MAX];
    if let Err(e) = nfc.read_memory(uid, &info, &mut memory) {
        line!("NFC: read failed: {:?}", e);
        return false;
    }
    if memory[..IMAGE.len()] == *IMAGE {
        line!("NFC: tag already holds the image");
        return true;
    }
    // Blank, or written in part by an earlier attempt: every block is empty or holds the image
    let blocks = IMAGE.len().div_ceil(bs);
    let image_block = |block: usize| -> [u8; st25r3916::MAX_BLOCK_SIZE] {
        let mut data = [0u8; st25r3916::MAX_BLOCK_SIZE];
        if block < blocks {
            let chunk = &IMAGE[block * bs..IMAGE.len().min((block + 1) * bs)];
            data[..chunk.len()].copy_from_slice(chunk);
        }
        data
    };
    let writable = memory[..size]
        .chunks(bs)
        .enumerate()
        .all(|(block, have)| have.iter().all(|&b| b == 0) || *have == image_block(block)[..bs]);
    if !writable {
        line!("NFC: tag is not blank, left alone");
        return true;
    }

    line!("NFC: writing {} blocks", blocks);
    for block in 0..blocks {
        let data = image_block(block);
        let mut result = Ok(());
        for _ in 0..WRITE_TRIES {
            result = nfc.write_block(uid, block as u8, &data[..bs]);
            if result.is_ok() {
                break;
            }
        }
        if let Err(e) = result {
            line!("NFC: write of block {} failed: {:?}; keep the tag still and put it on again", block, e);
            return false;
        }
    }

    if let Err(e) = nfc.read_memory(uid, &info, &mut memory) {
        line!("NFC: read back failed: {:?}", e);
        return false;
    }
    if memory[..IMAGE.len()] == *IMAGE {
        line!("NFC: written and verified; flash the station firmware again to read it");
        true
    } else {
        let first = memory.iter().zip(IMAGE).position(|(a, b)| a != b).unwrap_or(0);
        line!("NFC: read back differs from byte {} on; put the tag on again", first);
        false
    }
}

/// Bytes as lower case hex without separators.
struct Hex<'a>(&'a [u8]);

impl core::fmt::Display for Hex<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        for b in self.0 {
            write!(f, "{:02x}", b)?;
        }
        Ok(())
    }
}
