//! Scale: prints the weight in grams over USB, read from an M5Stack Unit Mini Scales (U177).
//!
//! Board: M5Stack AtomS3 Lite (C124). The Grove cable from the unit plugs into the Grove
//! socket of the Atom: SDA on G2, SCL on G1, 5 V and GND come from the socket. Nothing is
//! soldered. The other pin order is found too. Keep the scale empty during start, the
//! weight at that moment becomes zero. Press the reset button on the side of the Atom or
//! the button on the unit to set zero again.

#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Input, InputConfig, Pull};
use esp_hal::i2c::master::{Config, I2c};
use esp_hal::main;
use esp_hal::time::Rate;
use esp_println::print;
use m5scales::{ADDRESS, MiniScales};

esp_bootloader_esp_idf::esp_app_desc!();

/// Raw counts per gram, measured with 433 g against the mean of the zero before and after;
/// specific to one unit. The raw value falls under load, hence the sign. The unit's own
/// calibration read 3.6 % low.
const COUNTS_PER_GRAM: f32 = -182.7;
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
const SAMPLE_INTERVAL_MS: u32 = 100;
/// Time for the unit's own microcontroller to start after power-up.
const STARTUP_MS: u32 = 500;

/// `println!` with a carriage return, so serial consoles start each line at the left.
macro_rules! line {
    ($($arg:tt)*) => {{
        print!($($arg)*);
        print!("\r\n");
    }};
}

#[main]
fn main() -> ! {
    let mut peripherals = esp_hal::init(esp_hal::Config::default());
    let delay = Delay::new();
    delay.delay_millis(STARTUP_MS);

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
            print!("scan SDA={} SCL={}:", if swap { 1 } else { 2 }, if swap { 2 } else { 1 });
            let mut any = false;
            for addr in 0x08u8..0x78 {
                if i2c.write(addr, &[0xfe]).is_ok() {
                    print!(" 0x{:02x}", addr);
                    any = true;
                    if addr == ADDRESS {
                        found_unit = Some(swap);
                    }
                }
            }
            line!("{}", if any { "" } else { " nothing" });
        }
        if let Some(swap) = found_unit {
            break swap;
        }
        line!("scale unit not found at 0x26, retrying");
        delay.delay_millis(2000);
    };

    let i2c = I2c::new(peripherals.I2C0, Config::default().with_frequency(Rate::from_khz(100))).unwrap();
    let i2c = if swapped {
        line!("note: SDA is on G1 and SCL on G2, swapped against the plan");
        i2c.with_sda(peripherals.GPIO1).with_scl(peripherals.GPIO2)
    } else {
        i2c.with_sda(peripherals.GPIO2).with_scl(peripherals.GPIO1)
    };

    let mut scale = MiniScales::new(i2c);
    match scale.firmware_version() {
        Ok(v) => line!("scale unit found, firmware {}", v),
        Err(e) => line!("scale unit: version read failed: {:?}", e),
    }
    match scale.gap() {
        Ok(g) => line!("calibration: {} counts per gram", g),
        Err(e) => line!("scale unit: calibration read failed: {:?}", e),
    }
    let _ = scale.set_led(0, 16, 0);
    let mut zero = tare(&mut scale, &delay);

    let mut was_pressed = false;
    loop {
        if let Some((raw, spread)) = read_average(&mut scale, &delay, SAMPLES) {
            let grams = (raw - zero) as f32 / COUNTS_PER_GRAM;
            let spread_g = spread as f32 / -COUNTS_PER_GRAM;
            if grams.abs() < ZERO_TRACK_G && spread_g < STEADY_G {
                zero += (raw - zero) / ZERO_TRACK_STEP;
            }
            line!("{:.1} g  (raw={} spread={:.1} g)", (raw - zero) as f32 / COUNTS_PER_GRAM, raw, spread_g);
        }

        let pressed = scale.button_pressed().unwrap_or(false);
        if pressed && !was_pressed {
            zero = tare(&mut scale, &delay);
        }
        was_pressed = pressed;
    }
}

type Scale<'a> = MiniScales<I2c<'a, esp_hal::Blocking>>;

/// The current raw value becomes zero.
fn tare(scale: &mut Scale<'_>, delay: &Delay) -> i32 {
    loop {
        if let Some((raw, _)) = read_average(scale, delay, TARE_SAMPLES) {
            line!("zero set at raw={}", raw);
            return raw;
        }
    }
}

/// Average raw value over `count` readings and the spread between lowest and highest.
fn read_average(scale: &mut Scale<'_>, delay: &Delay, count: usize) -> Option<(i32, i32)> {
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
        delay.delay_millis(SAMPLE_INTERVAL_MS);
    }
    (got > 0).then(|| ((sum / got) as i32, max - min))
}
