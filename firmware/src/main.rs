//! Scale: prints the weight in grams over USB, read from an M5Stack Unit Mini Scales (U177).
//!
//! Wiring with the Grove cable: black GND, red 3V3, white SDA on GPIO 8, yellow SCL on
//! GPIO 9; the other order is found too. Red goes to 3V3: the 5Vin pin of the board only
//! takes power in. The unit works on 3.3 V, its I2C lines too, so they connect directly to
//! the ESP32-S3. Keep the scale empty during start, the weight at that moment becomes zero.
//! Press RST on the board or the button on the unit to set zero again.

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

/// Raw counts per gram, measured with 433 g on the unit lying loose; specific to one unit.
/// The raw value falls under load, hence the sign. The unit's own calibration read 3.6 % low.
const COUNTS_PER_GRAM: f32 = -181.7;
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
            let a = Input::new(
                peripherals.GPIO8.reborrow(),
                InputConfig::default().with_pull(Pull::None),
            );
            let b = Input::new(
                peripherals.GPIO9.reborrow(),
                InputConfig::default().with_pull(Pull::None),
            );
            line!(
                "idle level without pull-ups: GPIO8={} GPIO9={} (both 1 = unit powered and pulled up)",
                a.is_high() as u8,
                b.is_high() as u8
            );
        }
        let mut found_unit = None;
        for swap in [false, true] {
            let i2c = I2c::new(
                peripherals.I2C0.reborrow(),
                Config::default().with_frequency(Rate::from_khz(100)),
            )
            .unwrap();
            let mut i2c = if swap {
                i2c.with_sda(peripherals.GPIO9.reborrow())
                    .with_scl(peripherals.GPIO8.reborrow())
            } else {
                i2c.with_sda(peripherals.GPIO8.reborrow())
                    .with_scl(peripherals.GPIO9.reborrow())
            };
            print!(
                "scan SDA={} SCL={}:",
                if swap { 9 } else { 8 },
                if swap { 8 } else { 9 }
            );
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

    let i2c = I2c::new(
        peripherals.I2C0,
        Config::default().with_frequency(Rate::from_khz(100)),
    )
    .unwrap();
    let i2c = if swapped {
        line!("note: SDA is on GPIO 9 and SCL on GPIO 8, swapped against the plan");
        i2c.with_sda(peripherals.GPIO9).with_scl(peripherals.GPIO8)
    } else {
        i2c.with_sda(peripherals.GPIO8).with_scl(peripherals.GPIO9)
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
            line!(
                "{:.1} g  (raw={} spread={:.1} g)",
                grams,
                raw,
                spread as f32 / -COUNTS_PER_GRAM
            );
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
