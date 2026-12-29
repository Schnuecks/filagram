//! Scale: prints the weight in grams over USB, read from an M5Stack Unit Mini Scales (U177).
//!
//! Board: M5Stack AtomS3 Lite (C124). The Grove cable from the unit plugs into the Grove
//! socket of the Atom: SDA on G2, SCL on G1, 5 V and GND come from the socket. Nothing is
//! soldered. The other pin order is found too. With the Hub (U006) on the Atom's socket the
//! scale and the Unit NFC (U216) share the bus; the scan at start names both and reads the
//! identity of the NFC chip.
//!
//! NFC: after each weight line the reader looks for an ISO 15693 tag. A new tag is printed
//! once with its UID, its system information and its memory as hex; taking it away is
//! reported too.
//!
//! Write: "Auf Tag schreiben" on the web page stores the filament on the scale in the tag,
//! as `consumed_weight` in its aux section (full weight less the filament, whole grams).
//! It needs the empty spool and full weight, a steady reading and the tag still on the
//! scale; only the changed blocks are written, then read back and compared.
//!
//! Spoolman: with a Spoolman address set, each tag laid on is reported to Spoolman, and
//! the same write sends the gross weight to the spool the tag is linked to there (see
//! `spoolman.rs`).
//!
//! Settings: Wi-Fi and the Spoolman address live in flash (`settings.rs`). Improv over USB
//! sets the Wi-Fi from a browser (`improv.rs`).
//!
//! Zero: with the spool plate on and no spool, press "Nullpunkt setzen" on the web page;
//! with the plate off, the button on top of the Atom does the same. The zero is stored in flash and used after every start, so a spool may lie on the scale
//! while it powers up. The LED in the Atom flashes green when the zero is stored. Without
//! a stored zero the weight at start becomes zero. The button on the unit sets and stores
//! the zero too.
//!
//! Update: the web page uploads a new firmware, which goes into the other OTA slot and is
//! switched to after the button confirms it (`ota.rs`). While an update or the opening of
//! updates waits for the button, a press confirms that instead of setting the zero.

#![no_std]
#![no_main]
#![cfg_attr(target_arch = "xtensa", feature(asm_experimental_arch))]

extern crate alloc;

mod empty_spools;
mod improv;
mod json;
mod mdns;
mod net;
mod ota;
mod ota_fetch;
mod settings;
mod spoolman;
mod state;
mod tagdata;

use alloc::string::String;
use core::cell::RefCell;
use core::fmt::Write as _;

use esp_backtrace as _;
use esp_bootloader_esp_idf::partitions::{
    self, AppPartitionSubType, DataPartitionSubType, FlashStorage, PARTITION_TABLE_MAX_LEN, PartitionType,
};
use esp_hal::delay::Delay;
use esp_hal::gpio::{Input, InputConfig, Pull};
use esp_hal::i2c::master::{Config, I2c};
use esp_hal::main;
use esp_hal::ram;
use esp_hal::rmt::Rmt;
use esp_hal::rng::Rng;
use esp_hal::system::Stack;
use esp_hal::time::Rate;
use esp_hal::timer::timg::TimerGroup;
use esp_hal_smartled::{RmtSmartLeds, buffer_size, color_order};
use esp_println::print;
use m5scales::{ADDRESS, MiniScales};
use openprinttag::{FieldValue, Tag};
use smart_leds_trait::{RGB8, SmartLedsWrite};
use st25r3916::{St25r3916, Uid};
use state::{ContainerSource, Lookup, MeasureRequest, ProgramRequest, ScanRequest, Spool, WriteResult};
use static_cell::{ConstStaticCell, StaticCell};

esp_bootloader_esp_idf::esp_app_desc!();

/// Minimum raw count change from zero required for a valid 2-point calibration.
const CALIBRATE_MIN_DELTA: i32 = 1000;
/// Zero tracking: a steady reading this close to zero counts as an empty scale. The load
/// cell needs a while to return after a load, the zero follows it. A spool weighs far more.
const ZERO_TRACK_G: f32 = 5.0;
/// Most spread of a steady reading.
const STEADY_G: f32 = 1.0;
/// The zero closes 1/ZERO_TRACK_STEP of the gap per steady reading.
const ZERO_TRACK_STEP: i32 = 4;
/// Readings per printed line; the unit updates its raw value about ten times per second.
const SAMPLES: usize = 5;
const TARE_SAMPLES: usize = 20;
/// Tries for a steady reading before the zero stays as it was.
const TARE_TRIES: u32 = 3;
const SAMPLE_INTERVAL_MS: u32 = 100;
/// Time for the unit's own microcontroller to start after power-up.
const STARTUP_MS: u32 = 500;
/// Marks the settings record at the start of the nvs partition ("SPS1"). The firmware
/// keeps its own record there; nothing else on the board uses that partition.
const SETTINGS_MAGIC: u32 = 0x5350_5331;
const HEAP_SIZE: usize = 96 * 1024;
/// Wi-Fi buffers; RAM the bootloader used and hands back.
const WIFI_HEAP_SIZE: usize = 64 * 1024;
const NET_STACK_SIZE: usize = 24 * 1024;
/// Below the empty spool by more than this, the scale and the tag do not fit together.
const FILAMENT_TOLERANCE_G: f32 = 20.0;
/// Largest tag memory read out; an ICODE SLIX2 holds 320 bytes.
const TAG_MEMORY_MAX: usize = 1024;
/// ST25R3916 in the M5Stack Unit NFC (U216); its I2C address is fixed.
const NFC_ADDRESS: u8 = 0x50;
/// Mode byte of a register read; the register address goes in the low six bits.
const NFC_READ: u8 = 0x40;
const NFC_REG_IC_IDENTITY: u8 = 0x3f;
/// IC type in bits 7..3 of the identity register.
const NFC_IC_TYPE: u8 = 0b00101;
/// The reader may leave requests unanswered for a while after the Atom restarts.
const NFC_PROBE_TRIES: u32 = 10;
const NFC_PROBE_RETRY_MS: u32 = 20;
const NFC_INIT_TRIES: u32 = 5;
const NFC_INIT_RETRY_MS: u32 = 200;
/// Writing the weight needs a reading at most this spread, so no hand is on the spool.
const WRITE_STEADY_G: f32 = 2.0;
/// The weight counts as settled once it stayed within this band for `SETTLE_MS`; a short
/// pause of a hand turning the spool to find the tag does not.
const SETTLE_G: f32 = 1.0;
const SETTLE_MS: u64 = 3000;
/// Writes per block before giving up; a tag moved during the write may miss one.
const WRITE_TRIES: u32 = 3;

/// `println!` with a carriage return, so serial consoles start each line at the left.
macro_rules! line {
    ($($arg:tt)*) => {{
        // One print per line: esp-println locks each call, so the cores cannot mix lines
        print!("{}\r\n", format_args!($($arg)*));
    }};
}

#[main]
fn main() -> ! {
    let mut peripherals = esp_hal::init(esp_hal::Config::default());
    // The OpenPrintTag decoder keeps strings and field lists on the heap
    esp_alloc::heap_allocator!(size: HEAP_SIZE);
    let delay = Delay::new();

    // Settings, stored zero and NVS partition address first, while only core 0 is running.
    // After core 1 starts, flash writes run through `flash_write_and_verify_sector` in IRAM
    // with core 1 cooperatively parked and ESP32-S3 caches explicitly suspended (avoiding
    // both `esp-storage`'s missing cache suspend on ESP32-S3 and `multicore_auto_park()`'s
    // hardware-STALL deadlock under `esp-rtos`, `esp-rs/esp-hal#6438`).
    let nvs_base = {
        let mut flash = FlashStorage::new(peripherals.FLASH);
        let base = nvs_partition(&mut flash)
            .filter(|e| e.offset().is_multiple_of(4096) && e.len() >= settings::OFFSET + 4096)
            .map(|e| e.offset());
        let stored = load_settings(&mut flash);
        let stored_zero = load_zero(&mut flash);
        let layout = ota_layout(&mut flash);
        match &layout {
            Some(l) => line!(
                "update: running OTA slot {}, updates go to slot {} at 0x{:x} ({} KiB)",
                l.running,
                l.target,
                l.target_addr,
                l.target_size / 1024
            ),
            None => line!("update: no OTA partitions; flash once over USB to enable updates"),
        }
        ota::init(layout);
        line!("settings: {}", if stored.is_some() { "from flash" } else { "built in" });
        settings::init(stored);
        (base, stored_zero)
    };
    let (nvs_base, stored_zero) = nvs_base;

    // Wi-Fi, the web server and Improv run on the second core; this core keeps the scale and
    // the reader. The radio starts even without a network, so Improv can set one.
    {
        esp_alloc::heap_allocator!(#[ram(reclaimed)] size: WIFI_HEAP_SIZE);
        let timg0 = TimerGroup::new(peripherals.TIMG0);
        esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);
        let rng = Rng::new();
        let seed = (u64::from(rng.random()) << 32) | u64::from(rng.random());
        let wifi = peripherals.WIFI;
        let usb = esp_hal::usb::usb_serial_jtag::UsbSerialJtag::new(peripherals.USB_DEVICE);
        static NET_STACK: ConstStaticCell<Stack<NET_STACK_SIZE>> = ConstStaticCell::new(Stack::new());
        esp_rtos::start_second_core(peripherals.CPU_CTRL, peripherals.FROM_CPU_INTR1, NET_STACK.take(), move || {
            static EXECUTOR: StaticCell<esp_rtos::embassy::Executor> = StaticCell::new();
            EXECUTOR.init(esp_rtos::embassy::Executor::new()).run(move |spawner| {
                spawner.spawn(net::start(spawner, wifi, usb, seed).unwrap());
            });
        });
    }
    delay.delay_millis(STARTUP_MS);

    // Button on top of the Atom (active low) and the LED inside it; first, so a missing scale shows
    let button = Input::new(peripherals.GPIO41, InputConfig::default().with_pull(Pull::Up));
    let rmt = Rmt::new(peripherals.RMT, Rate::from_mhz(80)).unwrap();
    let mut led = RmtSmartLeds::<{ buffer_size::<RGB8>(1) }, _, RGB8, color_order::Grb>::new(
        esp_hal_smartled::WS2812_TIMING,
        rmt.channel0,
        peripherals.GPIO35,
        Rate::from_mhz(80),
    )
    .unwrap();
    let _ = led.write([RGB8::default()]);

    // Find the unit: idle levels first, then a bus scan with both pin orders
    let swapped = loop {
        {
            let a = Input::new(peripherals.GPIO2.reborrow(), InputConfig::default().with_pull(Pull::None));
            let b = Input::new(peripherals.GPIO1.reborrow(), InputConfig::default().with_pull(Pull::None));
            line!(
                "idle level without pull-ups: G2={} G1={} (both 1 = unit powered and pulled up)",
                a.is_high() as u8,
                b.is_high() as u8
            );
        }
        let mut found_unit = None;
        for swap in [false, true] {
            let i2c =
                I2c::new(peripherals.I2C0.reborrow(), Config::default().with_frequency(Rate::from_khz(100))).unwrap();
            let mut i2c = if swap {
                i2c.with_sda(peripherals.GPIO1.reborrow()).with_scl(peripherals.GPIO2.reborrow())
            } else {
                i2c.with_sda(peripherals.GPIO2.reborrow()).with_scl(peripherals.GPIO1.reborrow())
            };
            let mut found_list = String::new();
            let mut any = false;
            let mut nfc_identity = None;
            // A one-byte read only probes the address. A write would hand the ST25R3916 a mode
            // byte, and most of those are commands. The ST25R3916 itself gets reads of its
            // identity register, a few times: after the Atom restarts, the reader keeps its
            // power and leaves some requests unanswered for a while.
            for addr in 0x08u8..0x78 {
                let found = if addr == NFC_ADDRESS {
                    nfc_identity = read_nfc_identity(&mut i2c, &delay);
                    nfc_identity.is_some()
                } else {
                    i2c.read(addr, &mut [0u8]).is_ok()
                };
                if found {
                    let _ = write!(found_list, " 0x{:02x}{}", addr, device_name(addr));
                    any = true;
                    if addr == ADDRESS {
                        found_unit = Some(swap);
                    }
                }
            }
            line!(
                "scan SDA={} SCL={}:{}",
                if swap { 1 } else { 2 },
                if swap { 2 } else { 1 },
                if any { found_list.as_str() } else { " nothing" }
            );
            if let Some(id) = nfc_identity {
                report_nfc(id);
            } else if any {
                line!("NFC: nothing at 0x{:02x}; check the Grove cable from the hub to the Unit NFC", NFC_ADDRESS);
            }
        }
        if let Some(swap) = found_unit {
            break swap;
        }
        line!("scale unit not found at 0x26, retrying");
        let _ = led.write([NO_SCALE_COLOR]);
        state::update(|s| {
            s.uptime_s = uptime_s();
            s.spoolman.configured = settings::spoolman_configured();
        });
        delay.delay_millis(2000);
    };
    let _ = led.write([RGB8::default()]);

    let i2c = I2c::new(peripherals.I2C0, Config::default().with_frequency(Rate::from_khz(100))).unwrap();
    let i2c = if swapped {
        line!("note: SDA is on G1 and SCL on G2, swapped against the plan");
        i2c.with_sda(peripherals.GPIO1).with_scl(peripherals.GPIO2)
    } else {
        i2c.with_sda(peripherals.GPIO2).with_scl(peripherals.GPIO1)
    };

    // Scale and NFC reader share the bus behind the hub
    let bus = RefCell::new(i2c);
    let mut scale = MiniScales::new(SharedI2c(&bus));
    let mut nfc = St25r3916::new(SharedI2c(&bus), Delay::new());
    // Right after the Atom restarts the reader leaves some requests unanswered; the start
    // begins with a reset of the chip, so it can simply run again
    let mut nfc_ready = false;
    for attempt in 1..=NFC_INIT_TRIES {
        match nfc.init_nfc_v() {
            Ok(()) => {
                line!("NFC: ISO 15693 reader ready, field on");
                nfc_ready = true;
                break;
            }
            Err(e) => line!("NFC: start failed (attempt {} of {}): {:?}", attempt, NFC_INIT_TRIES, e),
        }
        delay.delay_millis(NFC_INIT_RETRY_MS);
    }
    if !nfc_ready {
        line!("NFC: the scale runs without the reader");
    }
    state::update(|s| {
        s.nfc_ready = nfc_ready;
        s.spoolman.configured = settings::spoolman_configured();
    });
    let mut tag_uid: Option<Uid> = None;
    let mut spool: Option<Spool> = None;

    match scale.firmware_version() {
        Ok(v) => line!("scale unit found, firmware {}", v),
        Err(e) => line!("scale unit: version read failed: {:?}", e),
    }
    match scale.gap() {
        Ok(g) => line!("calibration: {} counts per gram", g),
        Err(e) => line!("scale unit: calibration read failed: {:?}", e),
    }
    let _ = scale.set_led(0, 16, 0);

    let mut zero = match stored_zero {
        Some(zero) => {
            line!("zero loaded from flash: raw={}", zero);
            zero
        }
        None => {
            line!("no zero stored yet: the weight now becomes zero; store one with the Atom button");
            loop {
                if let Some((raw, _)) = read_average(&mut scale, &delay, TARE_SAMPLES, || {}) {
                    break raw;
                }
                let _ = led.write([NO_SCALE_COLOR]);
                state::update(|s| s.uptime_s = uptime_s());
            }
        }
    };

    let mut was_pressed = false;
    let mut atom_pressed = false;
    // Weight and spread of the last reading, for writing to the tag
    let mut last_reading: Option<(f32, f32)> = None;
    // Weight the current settling started from, and when
    let mut settle_from: Option<(f32, u64)> = None;
    let mut write_seq = 0u32;
    let mut last_led = RGB8::default();
    loop {
        if ota::phase() == ota::Phase::Receiving {
            run_update(&button, &mut scale, &delay, &mut led);
            last_led = RGB8::default();
            continue;
        }
        let reading = read_average(&mut scale, &delay, SAMPLES, || {
            atom_pressed |= button.is_low();
        });
        if matches!(ota::phase(), ota::Phase::Receiving | ota::Phase::Confirm | ota::Phase::Activate) {
            run_update(&button, &mut scale, &delay, &mut led);
            atom_pressed = false;
            last_led = RGB8::default();
            continue;
        }
        if state::take_tare_request() {
            line!("zero requested from the web page");
            tare_and_store(&mut scale, &mut nfc, &delay, nvs_base, &mut led, &mut zero);
            last_led = RGB8::default();
            continue;
        }
        if let Some((seq, ref_grams)) = state::take_calibrate_request() {
            line!("calibration requested from the web page ({:.1} g)", ref_grams);
            let outcome = calibrate_and_store(&mut scale, &delay, nvs_base, &mut led, zero, ref_grams);
            let (result, cpg) = match outcome {
                Ok(cpg) => ("calibrated", Some(cpg)),
                Err(reason) => (reason, None),
            };
            line!("calibration: {}", result);
            state::update(|s| s.last_calibrate = Some(WriteResult { seq, result, remaining: cpg }));
            last_led = RGB8::default();
            continue;
        }
        if let Some(to_tag) = state::take_write_request() {
            write_seq += 1;
            let result = if !to_tag {
                Err("skipped")
            } else if nfc_ready {
                write_weight(&mut nfc, tag_uid.as_ref(), &mut spool, last_reading)
            } else {
                Err("no_reader")
            };
            let (result, remaining) = match result {
                Ok(remaining) => {
                    flash_led(&mut led, &delay, RGB8::new(0, 45, 0), 2);
                    ("written", Some(remaining))
                }
                Err("skipped") => ("skipped", None),
                Err(reason) => {
                    flash_led(&mut led, &delay, RGB8::new(45, 0, 0), 3);
                    (reason, None)
                }
            };
            last_led = RGB8::default();
            line!("NFC: write weight: {}", result);
            let shown = spool.clone();
            // Spoolman takes the gross weight and its own empty spool weight
            let measure = match (settings::spoolman_configured(), tag_uid, last_reading) {
                (false, ..) => None,
                (true, None, _) => Some("no_tag"),
                (true, _, None) => Some("no_weight"),
                (true, _, Some((_, spread))) if spread > WRITE_STEADY_G => Some("unsteady"),
                (true, Some(uid), Some((gross, _))) => {
                    state::request_measure(MeasureRequest { seq: write_seq, uid, gross });
                    Some("pending")
                }
            };
            state::update(|s| {
                s.last_write = Some(WriteResult { seq: write_seq, result, remaining });
                s.spool = shown;
                if let Some(result) = measure {
                    s.spoolman.last_measure = Some(WriteResult { seq: write_seq, result, remaining: None });
                }
            });
        }
        if let Some(program) = state::take_program_request() {
            let result = if nfc_ready { program_tag(&mut nfc, tag_uid.as_ref(), &program) } else { Err("no_reader") };
            let (result, remaining) = match result {
                Ok(remaining) => {
                    flash_led(&mut led, &delay, RGB8::new(0, 45, 0), 2);
                    ("written", Some(remaining))
                }
                Err(reason) => {
                    flash_led(&mut led, &delay, RGB8::new(45, 0, 0), 3);
                    (reason, None)
                }
            };
            last_led = RGB8::default();
            line!("NFC: write whole tag: {}", result);
            if result == "written" {
                // Read like a newly laid tag, so page and Spoolman see the new data
                tag_uid = None;
            }
            state::update(|s| s.last_program = Some(WriteResult { seq: program.seq, result, remaining }));
        }
        if settings::take_save_request() {
            let stored = store_settings(nvs_base, &settings::get());
            line!("settings: {}", if stored { "stored in flash" } else { "could not be stored" });
        }
        if atom_pressed {
            // Wait for release, so the hand is off the station while the zero is taken
            while button.is_low() {
                delay.delay_millis(10);
            }
            atom_pressed = false;
            if ota::open_pending() {
                open_updates(&delay, &mut led);
            } else {
                tare_and_store(&mut scale, &mut nfc, &delay, nvs_base, &mut led, &mut zero);
            }
            last_led = RGB8::default();
            continue;
        }
        if let Some((raw, spread)) = reading {
            let cpg = settings::counts_per_gram();
            let grams = (raw - zero) as f32 / cpg;
            let spread_g = spread as f32 / cpg.abs();
            if grams.abs() < ZERO_TRACK_G && spread_g < STEADY_G {
                zero += (raw - zero) / ZERO_TRACK_STEP;
            }
            // Again, now that the zero may have moved
            let grams = (raw - zero) as f32 / cpg;
            let filament = spool.as_ref().map(|s| filament_text(s, grams)).unwrap_or_default();
            line!("{:.1} g  (raw={} spread={:.1} g){}", grams, raw, spread_g, filament);
            let now_ms = esp_hal::time::Instant::now().duration_since_epoch().as_millis();
            settle_from = match settle_from {
                Some((from, since)) if spread_g <= WRITE_STEADY_G && (grams - from).abs() <= SETTLE_G => {
                    Some((from, since))
                }
                _ => Some((grams, now_ms)),
            };
            let settled = settle_from.is_some_and(|(_, since)| now_ms - since >= SETTLE_MS);
            // A weight that has not settled yet is not written anywhere
            last_reading = Some((grams, if settled { spread_g } else { f32::INFINITY }));
            state::update(|s| {
                s.weight = Some(grams);
                s.spread = spread_g;
                s.settled = settled;
                s.scale_ready = true;
            });
        } else {
            // No sample came through: the last weight says nothing about what is on the plate
            settle_from = None;
            last_reading = None;
            state::update(|s| {
                s.weight = None;
                s.spread = 0.0;
                s.settled = false;
                s.scale_ready = false;
            });
        }
        state::update(|s| {
            s.uptime_s = uptime_s();
            s.spoolman.configured = settings::spoolman_configured();
        });

        let pressed = scale.button_pressed().unwrap_or(false);
        if pressed && !was_pressed {
            if ota::open_pending() {
                open_updates(&delay, &mut led);
            } else {
                tare_and_store(&mut scale, &mut nfc, &delay, nvs_base, &mut led, &mut zero);
            }
            last_led = RGB8::default();
        }
        was_pressed = pressed;

        if nfc_ready {
            poll_tag(&mut nfc, &mut tag_uid, &mut spool, settings::spoolman_configured());
        }

        let desired_led = if ota::open_pending() {
            // Blue blinks while the button is to open updates
            if (ota::now_ms() / 500) % 2 == 0 { RGB8::new(0, 0, 45) } else { RGB8::default() }
        } else if reading.is_none() {
            NO_SCALE_COLOR
        } else {
            status_led_color(state::ip().is_some(), tag_uid.is_some(), spool.is_some())
        };
        if desired_led != last_led {
            let _ = led.write([desired_led]);
            last_led = desired_led;
        }
    }
}

/// Writes the sectors core 1 receives, waits for the button if needed, then selects the new
/// OTA slot and restarts. Returns when the update failed or ended without restarting.
fn run_update(
    button: &Input<'_>,
    scale: &mut Scale<'_, '_>,
    delay: &Delay,
    led: &mut impl SmartLedsWrite<Color = RGB8>,
) {
    let mut was_pressed = true;
    let mut last_job = ota::now_ms();
    loop {
        if let Some(job) = ota::take_job() {
            let mut check = alloc::vec![0u32; job.words.len()];
            let ok = flash_write_and_verify_sector(job.addr, &job.words, &mut check) && check == job.words;
            if !ok {
                line!("update: writing 0x{:x} failed", job.addr);
            }
            ota::job_done(ok);
            last_job = ota::now_ms();
        }
        let now = ota::now_ms();
        match ota::phase() {
            ota::Phase::Receiving => {
                let on = (now / 250) % 2 == 0;
                let _ = led.write([if on { RGB8::new(45, 25, 0) } else { RGB8::default() }]);
                // Core 1 gives up on its own; this only keeps the loop from waiting forever
                if now - last_job > 60_000 {
                    ota::fail("stalled");
                }
            }
            ota::Phase::Confirm => {
                let on = (now / 150) % 2 == 0;
                let _ = led.write([if on { RGB8::new(45, 25, 0) } else { RGB8::default() }]);
                let pressed = button.is_low() || scale.button_pressed().unwrap_or(false);
                if pressed && !was_pressed {
                    while button.is_low() {
                        delay.delay_millis(10);
                    }
                    line!("update: confirmed with the button");
                    ota::confirm();
                }
                was_pressed = pressed;
                if ota::confirm_expired() {
                    line!("update: not confirmed within a minute, discarded");
                    ota::fail("not_confirmed");
                }
            }
            ota::Phase::Activate => {
                // Time for core 1 to send its answer before the restart
                delay.delay_millis(1000);
                if activate_update() {
                    line!("update: new firmware selected, restarting");
                    let _ = led.write([RGB8::new(0, 45, 0)]);
                    delay.delay_millis(300);
                    esp_hal::system::software_reset();
                }
                line!("update: could not select the new firmware");
                ota::fail("select_failed");
            }
            ota::Phase::Idle | ota::Phase::Failed => {
                if ota::phase() == ota::Phase::Failed {
                    flash_led(led, delay, RGB8::new(45, 0, 0), 3);
                }
                return;
            }
        }
        delay.delay_millis(1);
    }
}

/// Writes the OTA data entry that makes the bootloader start the updated slot.
fn activate_update() -> bool {
    let Some(layout) = ota::layout() else {
        return false;
    };
    let (entry, copy) = espota::select(layout.seqs, layout.target);
    let words: alloc::vec::Vec<u32> =
        entry.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().unwrap())).collect();
    let mut check = alloc::vec![0u32; words.len()];
    let addr = layout.otadata_addr + copy as u32 * espota::SECOND_ENTRY_OFFSET;
    flash_write_and_verify_sector(addr, &words, &mut check) && check == words
}

/// The button was pressed while opening updates waited for it.
fn open_updates(delay: &Delay, led: &mut impl SmartLedsWrite<Color = RGB8>) {
    ota::open_done();
    settings::set_update_open(true);
    settings::request_save();
    line!("update: updates over the network no longer need the button");
    flash_led(led, delay, RGB8::new(0, 45, 0), 3);
}

/// The OTA slots from the partition table: which one runs (from the MMU) and where the other
/// one is. `None` with the old table, which has a single factory app.
fn ota_layout(flash: &mut FlashStorage<'_>) -> Option<ota::Layout> {
    let mut buffer = [0u8; PARTITION_TABLE_MAX_LEN];
    let table = partitions::read_partition_table(flash, &mut buffer).ok()?;
    let otadata = table.find_partition(PartitionType::Data(DataPartitionSubType::Ota)).ok()??;
    let slot0 = table.find_partition(PartitionType::App(AppPartitionSubType::Ota0)).ok()??;
    let slot1 = table.find_partition(PartitionType::App(AppPartitionSubType::Ota1)).ok()??;
    let booted = table.booted_partition().ok()??;
    let running = if booted.offset() == slot1.offset() { 1 } else { 0 };
    let target = if running == 0 { slot1 } else { slot0 };
    let mut seqs = [None; 2];
    for (i, seq) in seqs.iter_mut().enumerate() {
        let mut entry = [0u8; espota::ENTRY_LEN];
        otadata.as_flash_region(flash).read(i as u32 * espota::SECOND_ENTRY_OFFSET, &mut entry).ok()?;
        *seq = espota::sequence(&entry);
    }
    Some(ota::Layout {
        running,
        target: 1 - running,
        target_addr: target.offset(),
        target_size: target.len(),
        otadata_addr: otadata.offset(),
        seqs,
    })
}

type Scale<'b, 'd> = MiniScales<SharedI2c<'b, 'd>>;
type Nfc<'b, 'd> = St25r3916<SharedI2c<'b, 'd>, Delay>;

/// One I2C bus for several drivers; each transaction borrows it on its own.
struct SharedI2c<'b, 'd>(&'b RefCell<I2c<'d, esp_hal::Blocking>>);

impl embedded_hal::i2c::ErrorType for SharedI2c<'_, '_> {
    type Error = esp_hal::i2c::master::Error;
}

impl embedded_hal::i2c::I2c for SharedI2c<'_, '_> {
    fn transaction(
        &mut self,
        address: u8,
        operations: &mut [embedded_hal::i2c::Operation<'_>],
    ) -> Result<(), Self::Error> {
        embedded_hal::i2c::I2c::transaction(&mut *self.0.borrow_mut(), address, operations)
    }
}

/// Looks for a tag; a new one is read out once and printed, a removed one is reported.
fn poll_tag(nfc: &mut Nfc<'_, '_>, current: &mut Option<Uid>, spool: &mut Option<Spool>, spoolman: bool) {
    let uid = match nfc.inventory() {
        Ok(uid) => uid,
        Err(e) => {
            line!("NFC: inventory failed: {:?}", e);
            return;
        }
    };
    if uid == *current {
        return;
    }
    let Some(uid) = uid else {
        line!("NFC: tag removed");
        *current = None;
        *spool = None;
        state::request_scan(None);
        state::update(|s| {
            s.tag_uid = None;
            s.spool = None;
            s.spoolman.tag = None;
            s.spoolman.lookup = Lookup::None;
            s.spoolman.empty = None;
            s.spoolman.remaining = None;
        });
        return;
    };
    line!("NFC: tag {}", Hex(&uid));
    let info = match nfc.system_info(&uid) {
        Ok(info) => info,
        Err(e) => {
            line!("NFC: system information failed: {:?}", e);
            return;
        }
    };
    line!(
        "NFC: {} blocks of {} bytes, DSFID {:?}, AFI {:?}, IC reference {:?}",
        info.blocks,
        info.block_size,
        info.dsfid,
        info.afi,
        info.ic_reference
    );
    let mut memory = [0u8; TAG_MEMORY_MAX];
    match nfc.read_memory(&uid, &info, &mut memory) {
        Ok(len) => {
            line!("NFC: memory, {} bytes:", len);
            for (i, row) in memory[..len].chunks(16).enumerate() {
                line!("  {:03x}: {}", i * 16, Hex(row));
            }
            *spool = print_openprinttag(&memory[..len], &uid);
            let shown = spool.clone();
            if spoolman {
                state::request_scan(Some(ScanRequest { uid, memory: memory[..len].to_vec() }));
            }
            state::update(|s| {
                s.tag_uid = Some(uid);
                s.spool = shown;
                if s.spoolman.tag != Some(uid) {
                    s.spoolman.empty = None;
                    s.spoolman.remaining = None;
                }
                s.spoolman.tag = Some(uid);
                s.spoolman.lookup = if spoolman { Lookup::Pending } else { Lookup::None };
            });
            // Only a tag read in full counts as seen, so a failed read is tried again
            *current = Some(uid);
        }
        Err(e) => line!("NFC: memory read failed: {:?}", e),
    }
}

/// Writes the filament on the scale to the tag as its consumed weight; returns the filament
/// the tag holds now, or why nothing was written.
fn write_weight(
    nfc: &mut Nfc<'_, '_>,
    uid: Option<&Uid>,
    spool: &mut Option<Spool>,
    reading: Option<(f32, f32)>,
) -> Result<f32, &'static str> {
    let uid = uid.ok_or("no_tag")?;
    let s = spool.as_mut().ok_or("no_data")?;
    let container = s.container.ok_or("no_container")?;
    let full = s.full.filter(|&f| f > 0.0).ok_or("no_full")?;
    let (grams, spread) = reading.ok_or("no_weight")?;
    if spread > WRITE_STEADY_G {
        return Err("unsteady");
    }
    let filament = grams - container;
    if filament < -FILAMENT_TOLERANCE_G {
        return Err("below_container");
    }
    // The tag stores whole grams of consumed filament
    let consumed = round_half_up(full - filament.clamp(0.0, full));

    if !still_there(nfc, uid) {
        return Err("tag_gone");
    }
    let info = nfc.system_info(uid).map_err(|e| {
        line!("NFC: system information failed: {:?}", e);
        "read_failed"
    })?;
    let size = info.memory_size();
    let bs = usize::from(info.block_size);
    if bs == 0 || size > TAG_MEMORY_MAX {
        return Err("read_failed");
    }
    let mut memory = [0u8; TAG_MEMORY_MAX];
    nfc.read_memory(uid, &info, &mut memory).map_err(|e| {
        line!("NFC: memory read failed: {:?}", e);
        "read_failed"
    })?;
    let mut original = [0u8; TAG_MEMORY_MAX];
    original[..size].copy_from_slice(&memory[..size]);
    let range = openprinttag::set_consumed_weight(&mut memory[..size], f64::from(consumed)).map_err(|e| {
        line!("OPT: cannot set the consumed weight: {}", e);
        match e {
            openprinttag::Error::NoAuxRegion => "no_aux",
            openprinttag::Error::AuxRegionFull => "aux_full",
            _ => "no_data",
        }
    })?;

    write_blocks(nfc, uid, &info, &original[..size], &memory[..size], range)?;
    let remaining = full - consumed;
    line!("OPT: consumed weight {:.0} g written, {:.0} g left", consumed, remaining);
    s.tag_remaining = Some(remaining);
    Ok(remaining)
}

/// Writes the blocks of `range` that differ between `old` and `new`, then reads the tag back
/// and compares it with `new`.
fn write_blocks(
    nfc: &mut Nfc<'_, '_>,
    uid: &Uid,
    info: &st25r3916::SystemInfo,
    old: &[u8],
    new: &[u8],
    range: core::ops::Range<usize>,
) -> Result<(), &'static str> {
    let bs = usize::from(info.block_size);
    for block in range.start / bs..range.end.div_ceil(bs) {
        let at = block * bs..(block + 1) * bs;
        if new[at.clone()] == old[at.clone()] {
            continue;
        }
        let mut result = Ok(());
        for _ in 0..WRITE_TRIES {
            result = nfc.write_block(uid, block as u8, &new[at.clone()]);
            if result.is_ok() {
                break;
            }
        }
        if let Err(e) = result {
            line!("NFC: write of block {} failed: {:?}", block, e);
            return Err("write_failed");
        }
    }
    let mut check = [0u8; TAG_MEMORY_MAX];
    nfc.read_memory(uid, info, &mut check).map_err(|e| {
        line!("NFC: read back failed: {:?}", e);
        "verify_failed"
    })?;
    if check[..new.len()] != *new {
        return Err("verify_failed");
    }
    Ok(())
}

/// Whether tag `uid` answers; a tag at the edge of the field misses an inventory now and
/// then, so it gets a few tries.
fn still_there(nfc: &mut Nfc<'_, '_>, uid: &Uid) -> bool {
    (0..WRITE_TRIES).any(|_| nfc.inventory().ok().flatten().as_ref() == Some(uid))
}

/// Writes the form to the tag, as changes to what it holds or anew; returns the filament
/// the tag holds now.
fn program_tag(nfc: &mut Nfc<'_, '_>, uid: Option<&Uid>, program: &ProgramRequest) -> Result<f32, &'static str> {
    if uid != Some(&program.uid) || !still_there(nfc, &program.uid) {
        return Err("tag_gone");
    }
    let uid = &program.uid;
    let info = nfc.system_info(uid).map_err(|e| {
        line!("NFC: system information failed: {:?}", e);
        "read_failed"
    })?;
    let size = info.memory_size();
    if info.block_size == 0 || size > TAG_MEMORY_MAX || info.blocks > 256 {
        return Err("read_failed");
    }
    let mut original = [0u8; TAG_MEMORY_MAX];
    nfc.read_memory(uid, &info, &mut original).map_err(|e| {
        line!("NFC: memory read failed: {:?}", e);
        "read_failed"
    })?;
    let original = &original[..size];
    let tag = Tag::from_nfcv(original).ok();
    if tag.as_ref().is_some_and(is_write_protected) {
        line!("OPT: tag is write-protected, refusing to overwrite main region");
        return Err("write_protected");
    }
    let memory = match tag.filter(|t| program.keep && !t.main.region.corrupt) {
        Some(tag) => {
            let (main, aux) = program.data.changes(&tag);
            line!("OPT: {} main and {} aux fields change", main.len(), aux.len());
            let mut memory = original.to_vec();
            openprinttag::update_nfcv(&mut memory, &main, &aux).map(|()| memory)
        }
        None => {
            let (main, aux) = program.data.fields();
            openprinttag::encode_nfcv(size, &main, &aux)
        }
    }
    .map_err(|e| {
        line!("OPT: cannot build the tag: {}", e);
        match e {
            openprinttag::Error::NoAuxRegion => "no_aux",
            openprinttag::Error::AuxRegionFull => "aux_full",
            _ => "does_not_fit",
        }
    })?;
    write_blocks(nfc, uid, &info, original, &memory, 0..size)?;
    let remaining = Tag::from_nfcv(&memory).ok().and_then(|t| t.remaining_weight()).map(|r| r as f32);
    line!("OPT: tag written");
    Ok(remaining.unwrap_or(0.0))
}

/// Nearest whole number for values from zero up; `f32::round` needs std.
fn round_half_up(x: f32) -> f32 {
    (x + 0.5) as u32 as f32
}

/// Filament on the scale: the weight less the empty spool, against the full and the tag's
/// own remaining weight; appended to the weight line.
fn filament_text(spool: &Spool, grams: f32) -> String {
    let mut t = String::new();
    let (Some(container), Some(filament)) = (spool.container, spool.filament(grams)) else {
        t.push_str("  filament: empty spool weight unknown");
        return t;
    };
    if filament < -FILAMENT_TOLERANCE_G {
        let _ = write!(t, "  filament: scale shows less than the empty spool ({:.0} g)", container);
        return t;
    }
    let _ = write!(t, "  filament {:.0} g", filament.max(0.0));
    if let Some(full) = spool.full.filter(|&f| f > 0.0) {
        let _ = write!(t, " of {:.0} g ({:.0} %)", full, (filament.max(0.0) / full * 100.0).min(999.0));
    }
    if let Some(tag) = spool.tag_remaining {
        let _ = write!(t, ", tag says {:.0} g", tag);
    }
    t
}

/// Decodes the memory as OpenPrintTag, prints its fields and returns the spool weights.
fn print_openprinttag(memory: &[u8], uid: &Uid) -> Option<Spool> {
    let tag = match Tag::from_nfcv(memory) {
        Ok(tag) => tag,
        Err(e) => {
            line!("OPT: no OpenPrintTag data: {}", e);
            return None;
        }
    };
    if let Some(uri) = &tag.uri {
        line!("OPT: uri {}", uri);
    }
    let sections = [("meta", Some(&tag.meta)), ("main", Some(&tag.main)), ("aux", tag.aux.as_ref())];
    for (name, section) in sections {
        let Some(section) = section else { continue };
        if section.region.corrupt {
            line!("OPT: [{}] corrupt", name);
            continue;
        }
        for field in &section.fields {
            let unit = field.def.unit.map(|u| (" ", u)).unwrap_or(("", ""));
            line!("OPT: [{}] {}: {}{}{}", name, field.def.name, Value(&field.value), unit.0, unit.1);
        }
        for raw in &section.unknown {
            line!("OPT: [{}] unknown {}: {}", name, Hex(&raw.key), Hex(&raw.value));
        }
    }
    if let Some(remaining) = tag.remaining_weight() {
        line!("OPT: remaining weight {:.0} g", remaining);
    }
    let uuids = tag.uuids(Some(uid));
    for (name, uuid) in
        [("brand", uuids.brand), ("material", uuids.material), ("package", uuids.package), ("instance", uuids.instance)]
    {
        if let Some(uuid) = uuid {
            line!("OPT: {} uuid {}", name, uuid);
        }
    }
    let weight = |name| tag.main.get(name).and_then(FieldValue::as_f64).map(|g| g as f32);
    let text = |name| tag.main.get(name).and_then(FieldValue::as_str).map(String::from);
    let mut container = weight("empty_container_weight");
    let mut container_source = if container.is_some() { ContainerSource::Tag } else { ContainerSource::Unknown };
    let mut container_range = None;
    let brand = text("brand_name");
    let material_type = match tag.main.get("material_type") {
        Some(FieldValue::Enum(e)) => e.name.map(String::from),
        _ => None,
    };
    if container.is_none() {
        // The weight on the label picks the spool size; the actual weight differs by a few grams
        let label = weight("nominal_netto_full_weight").or_else(|| weight("actual_netto_full_weight"));
        if let (Some(b), Some(w)) = (brand.as_deref(), label) {
            match lookup_empty_spool(b, material_type.as_deref(), w) {
                Some((common, low, high)) => {
                    line!("OPT: empty spool {} g from the table (SpoolmanDB, {} to {} g)", common, low, high);
                    container = Some(f32::from(common));
                    container_source = ContainerSource::Table;
                    container_range = Some((f32::from(low), f32::from(high)));
                }
                None => line!("OPT: no empty spool weight on the tag or in the table for {} {:.0} g", b, w),
            }
        }
    }
    let temp_mid = |lo_key, hi_key| match (weight(lo_key), weight(hi_key)) {
        (Some(lo), Some(hi)) => Some((lo + hi) * 0.5),
        (Some(v), None) | (None, Some(v)) => Some(v),
        (None, None) => None,
    };
    Some(Spool {
        brand,
        material_name: text("material_name"),
        material_type,
        color: match tag.main.get("primary_color") {
            Some(FieldValue::ColorRgba(c)) => {
                let mut s = String::from("#");
                for b in c {
                    let _ = write!(s, "{:02x}", b);
                }
                Some(s)
            }
            _ => None,
        },
        container,
        container_source,
        container_range,
        full: weight("actual_netto_full_weight").or_else(|| weight("nominal_netto_full_weight")),
        tag_remaining: tag.remaining_weight().map(|g| g as f32),
        print_temp: temp_mid("min_print_temperature", "max_print_temperature"),
        bed_temp: temp_mid("min_bed_temperature", "max_bed_temperature"),
        density: weight("density"),
        diameter_mm: weight("filament_diameter"),
        write_protected: is_write_protected(&tag),
    })
}

fn is_write_protected(tag: &Tag) -> bool {
    matches!(tag.main.get("write_protection"), Some(FieldValue::Enum(e)) if e.key != 0)
}

/// Empty spool weight for a brand and filament weight from the SpoolmanDB table: most
/// common, lowest and highest. Brand and material match the same material first.
fn lookup_empty_spool(brand: &str, material: Option<&str>, filament_g: f32) -> Option<(u16, u16, u16)> {
    let key = |s: &str| -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() };
    let brand = key(brand);
    let material = material.map(key).unwrap_or_default();
    let weight = (filament_g + 0.5) as u16;
    let find = |m: &str| {
        empty_spools::TABLE
            .iter()
            .find(|&&(b, mm, w, ..)| b == brand && mm == m && w == weight)
            .map(|&(_, _, _, common, low, high)| (common, low, high))
    };
    (!material.is_empty()).then(|| find(&material)).flatten().or_else(|| find(""))
}

/// A field value as the reference tools print it.
struct Value<'a>(&'a FieldValue);

impl core::fmt::Display for Value<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let item = |f: &mut core::fmt::Formatter<'_>, e: &openprinttag::EnumValue| match e.name {
            Some(n) => f.write_str(n),
            None => write!(f, "{}", e.key),
        };
        match self.0 {
            FieldValue::Bool(b) => write!(f, "{}", b),
            FieldValue::Int(n) | FieldValue::Timestamp(n) => write!(f, "{}", n),
            // Half floats on the tag: 1.24 is stored as 1.240234375
            FieldValue::Number(n) => write!(f, "{:.3}", n),
            FieldValue::String(s) => write!(f, "{:?}", s.as_str()),
            FieldValue::Bytes(b) => write!(f, "{}", Hex(b)),
            FieldValue::Uuid(u) => write!(f, "{}", u),
            FieldValue::Enum(e) => item(f, e),
            FieldValue::EnumArray(items) => {
                for (i, e) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    item(f, e)?;
                }
                Ok(())
            }
            FieldValue::ColorRgba(c) => write!(f, "#{}", Hex(c)),
            FieldValue::ColorLab(lab) => write!(f, "{:.3}, {:.3}, {:.3}", lab[0], lab[1], lab[2]),
        }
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

/// Name of a device the station expects at this address, for the bus scan.
fn device_name(addr: u8) -> &'static str {
    match addr {
        ADDRESS => " (Mini Scales)",
        NFC_ADDRESS => " (Unit NFC)",
        _ => "",
    }
}

/// Reads the IC identity register of the ST25R3916, with retries.
fn read_nfc_identity(i2c: &mut I2c<'_, esp_hal::Blocking>, delay: &Delay) -> Option<u8> {
    for _ in 0..NFC_PROBE_TRIES {
        let mut id = [0u8];
        if i2c.write_read(NFC_ADDRESS, &[NFC_READ | NFC_REG_IC_IDENTITY], &mut id).is_ok() {
            return Some(id[0]);
        }
        delay.delay_millis(NFC_PROBE_RETRY_MS);
    }
    None
}

/// Prints whether the identity names an ST25R3916.
fn report_nfc(id: u8) {
    let ic_type = id >> 3;
    let revision = id & 0x07;
    if ic_type == NFC_IC_TYPE {
        line!("NFC: ST25R3916 found, revision {} (identity 0x{:02x})", revision, id);
    } else {
        line!("NFC: answers at 0x{:02x} but identity 0x{:02x} is no ST25R3916", NFC_ADDRESS, id);
    }
}

/// The raw value for a new zero, once a reading is steady enough.
fn tare(scale: &mut Scale<'_, '_>, delay: &Delay) -> Result<i32, &'static str> {
    let mut reason = "no_scale";
    for _ in 0..TARE_TRIES {
        match read_average(scale, delay, TARE_SAMPLES, || {}) {
            Some((raw, spread)) if spread as f32 / settings::counts_per_gram().abs() <= WRITE_STEADY_G => {
                return Ok(raw);
            }
            Some(_) => reason = "unsteady",
            None => reason = "no_scale",
        }
    }
    Err(reason)
}

/// The scale unit was not found or does not answer.
const NO_SCALE_COLOR: RGB8 = RGB8::new(24, 0, 0);

/// Subtle steady status colour on the Atom's RGB LED (visible outside the spool).
fn status_led_color(online: bool, has_tag: bool, has_opt: bool) -> RGB8 {
    if !online {
        RGB8::new(18, 10, 0) // amber: offline / waiting for Wi-Fi
    } else if has_opt {
        RGB8::new(0, 14, 0) // green: OpenPrintTag on scale
    } else if has_tag {
        RGB8::new(12, 0, 16) // violet: blank / non-OPT tag on scale
    } else {
        RGB8::new(0, 4, 8) // dim cyan: ready in Wi-Fi
    }
}

fn flash_led(led: &mut impl SmartLedsWrite<Color = RGB8>, delay: &Delay, color: RGB8, times: u32) {
    for _ in 0..times {
        let _ = led.write([color]);
        delay.delay_millis(140);
        let _ = led.write([RGB8::default()]);
        delay.delay_millis(140);
    }
}

/// 2-point calibration against `ref_grams` placed on the already-tared scale; persists to flash.
fn calibrate_and_store(
    scale: &mut Scale<'_, '_>,
    delay: &Delay,
    nvs_base: Option<u32>,
    led: &mut impl SmartLedsWrite<Color = RGB8>,
    zero: i32,
    ref_grams: f32,
) -> Result<f32, &'static str> {
    if !ref_grams.is_finite() || ref_grams < 50.0 {
        flash_led(led, delay, RGB8::new(45, 0, 0), 3);
        return Err("too_light");
    }
    let Some((raw, spread)) = read_average(scale, delay, TARE_SAMPLES, || {}) else {
        flash_led(led, delay, RGB8::new(45, 0, 0), 3);
        return Err("read_failed");
    };
    let delta = raw - zero;
    if delta.abs() < CALIBRATE_MIN_DELTA {
        flash_led(led, delay, RGB8::new(45, 0, 0), 3);
        return Err("no_load");
    }
    let new_cpg = delta as f32 / ref_grams;
    let spread_g = spread as f32 / new_cpg.abs();
    if spread_g > WRITE_STEADY_G {
        flash_led(led, delay, RGB8::new(45, 0, 0), 3);
        return Err("unsteady");
    }
    settings::set_counts_per_gram(Some(new_cpg));
    if !store_settings(nvs_base, &settings::get()) {
        flash_led(led, delay, RGB8::new(45, 0, 0), 3);
        return Err("flash_failed");
    }
    line!("calibration stored: {:.3} counts/g (raw={}, zero={}, ref={:.1} g)", new_cpg, raw, zero, ref_grams);
    flash_led(led, delay, RGB8::new(0, 45, 0), 3);
    Ok(new_cpg)
}

/// Sets the zero and stores it in flash; the LED flashes green when it is stored, red when
/// not. With a tag on the plate or an unsteady weight the zero stays: the spool would weigh
/// nothing from then on, also after a restart.
fn tare_and_store(
    scale: &mut Scale<'_, '_>,
    nfc: &mut Nfc<'_, '_>,
    delay: &Delay,
    nvs_base: Option<u32>,
    led: &mut impl SmartLedsWrite<Color = RGB8>,
    zero: &mut i32,
) {
    let occupied = (0..WRITE_TRIES).any(|_| matches!(nfc.inventory(), Ok(Some(_))));
    let raw = if occupied { Err("tag_on_plate") } else { tare(scale, delay) };
    let result = match raw {
        Ok(raw) => {
            line!("zero set at raw={}", raw);
            *zero = raw;
            if store_zero(nvs_base, raw) { "stored" } else { "flash_failed" }
        }
        Err(reason) => reason,
    };
    line!("zero: {}", result);
    state::update(|s| s.last_tare = Some((uptime_s(), result)));
    let color = if result == "stored" { RGB8::new(0, 45, 0) } else { RGB8::new(45, 0, 0) };
    flash_led(led, delay, color, 3);
}

fn uptime_s() -> u32 {
    (esp_hal::time::Instant::now().duration_since_epoch().as_millis() / 1000) as u32
}

unsafe extern "C" {
    fn rom_Cache_Suspend_ICache() -> u32;
    fn rom_Cache_Suspend_DCache() -> u32;
    fn Cache_Resume_ICache(autoload: u32);
    fn Cache_Resume_DCache(autoload: u32);
    fn esp_rom_spiflash_unlock() -> i32;
    fn esp_rom_spiflash_read(src_addr: u32, dest: *mut u32, len: u32) -> i32;
    fn esp_rom_spiflash_erase_sector(sector_num: u32) -> i32;
    fn esp_rom_spiflash_write(dest_addr: u32, src: *const u32, len: u32) -> i32;
}

/// Erases the 4096-byte sector at `sector_addr`, programs `words`, and reads them back into
/// `verify`. Runs entirely from IRAM with core 1 cooperatively parked, both cores' maskable
/// interrupts disabled, and ESP32-S3 caches suspended (including the FSM-idle wait for
/// `ESP_ROM_HAS_CACHE_SUSPEND_WAITI_BUG`).
#[esp_hal::ram]
fn flash_write_and_verify_sector(sector_addr: u32, words: &[u32], verify: &mut [u32]) -> bool {
    const EXTMEM_CACHE_STATE_REG: *const u32 = 0x600C_4130 as *const u32;
    if !sector_addr.is_multiple_of(4096) || words.len() != verify.len() || words.is_empty() {
        return false;
    }
    let byte_len = (words.len() as u32) << 2;
    let src = words.as_ptr();
    let dst = verify.as_mut_ptr();
    let sector = sector_addr >> 12;

    let parked = state::second_core_park_ready();
    if parked {
        state::request_flash_park();
    }

    let prev_ps: u32;
    unsafe {
        core::arch::asm!("rsil {0}, 5", out(reg) prev_ps, options(nostack));
    }

    let ok = unsafe {
        let icache = rom_Cache_Suspend_ICache();
        while (EXTMEM_CACHE_STATE_REG.read_volatile() & 0x0FFF) != 1 {}
        let dcache = rom_Cache_Suspend_DCache();
        while ((EXTMEM_CACHE_STATE_REG.read_volatile() >> 12) & 0x0FFF) != 1 {}

        let mut rc = esp_rom_spiflash_unlock();
        if rc == 0 {
            rc = esp_rom_spiflash_erase_sector(sector);
        }
        if rc == 0 {
            rc = esp_rom_spiflash_write(sector_addr, src, byte_len);
        }
        if rc == 0 {
            rc = esp_rom_spiflash_read(sector_addr, dst, byte_len);
        }

        Cache_Resume_DCache(dcache);
        Cache_Resume_ICache(icache);
        rc == 0
    };

    if parked {
        state::release_flash_park();
    }
    unsafe {
        core::arch::asm!("wsr.ps {0}", "rsync", in(reg) prev_ps, options(nostack));
    }

    ok
}

/// Settings record: magic, zero, and the zero inverted as a check, all little-endian.
fn load_zero(flash: &mut FlashStorage<'_>) -> Option<i32> {
    let entry = nvs_partition(flash)?;
    let mut record = [0u8; 12];
    entry.as_flash_region(flash).read(0, &mut record).ok()?;
    let word = |i: usize| u32::from_le_bytes(record[i..i + 4].try_into().unwrap());
    let zero = word(4);
    (word(0) == SETTINGS_MAGIC && word(8) == !zero).then_some(zero as i32)
}

fn store_zero(nvs_base: Option<u32>, zero: i32) -> bool {
    let Some(base) = nvs_base else {
        return false;
    };
    let words = [SETTINGS_MAGIC, zero as u32, !(zero as u32)];
    let mut check = [0u32; 3];
    flash_write_and_verify_sector(base, &words, &mut check) && check == words
}

fn load_settings(flash: &mut FlashStorage<'_>) -> Option<settings::Settings> {
    let entry = nvs_partition(flash)?;
    let mut record = [0u8; settings::MAX_LEN];
    entry.as_flash_region(flash).read(settings::OFFSET, &mut record).ok()?;
    settings::Settings::decode(&record)
}

fn store_settings(nvs_base: Option<u32>, settings: &settings::Settings) -> bool {
    let Some(base) = nvs_base else {
        return false;
    };
    let record = settings.encode();
    if record.len() > settings::MAX_LEN {
        return false;
    }
    let word_count = record.len().div_ceil(4);
    let mut bytes = [0xFFu8; settings::MAX_LEN];
    bytes[..record.len()].copy_from_slice(&record);
    let mut words = [0xFFFF_FFFFu32; settings::MAX_LEN / 4];
    for i in 0..word_count {
        words[i] = u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
    }
    let mut check = [0u32; settings::MAX_LEN / 4];
    flash_write_and_verify_sector(base + settings::OFFSET, &words[..word_count], &mut check[..word_count])
        && check[..word_count] == words[..word_count]
}

fn nvs_partition(flash: &mut FlashStorage<'_>) -> Option<partitions::PartitionEntry> {
    let mut table = [0u8; PARTITION_TABLE_MAX_LEN];
    let table = partitions::read_partition_table(flash, &mut table).ok()?;
    table.find_partition(PartitionType::Data(DataPartitionSubType::Nvs)).ok().flatten()
}

/// Average raw value over `count` readings and the spread between lowest and highest.
/// `on_sample` runs after each reading, to poll buttons in between.
fn read_average(
    scale: &mut Scale<'_, '_>,
    delay: &Delay,
    count: usize,
    mut on_sample: impl FnMut(),
) -> Option<(i32, i32)> {
    let mut sum = 0i64;
    let mut min = i32::MAX;
    let mut max = i32::MIN;
    let mut got = 0i64;
    for _ in 0..count {
        match scale.raw_adc() {
            Ok(raw) => {
                sum += i64::from(raw);
                min = min.min(raw);
                max = max.max(raw);
                got += 1;
            }
            Err(e) => line!("scale unit: read failed: {:?}", e),
        }
        on_sample();
        delay.delay_millis(SAMPLE_INTERVAL_MS);
    }
    (got > 0).then(|| ((sum / got) as i32, max - min))
}
