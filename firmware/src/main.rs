//! Scale: prints the weight in grams over USB, read from an M5Stack Unit Mini Scales (U177).
//!
//! Wiring with the Grove cable: black GND, red 5V, white SDA on GPIO 8, yellow SCL on
//! GPIO 9. The unit runs on 5 V, its I2C lines on 3.3 V, so they connect directly to the
//! ESP32-S3. Keep the scale empty during start, the weight at that moment becomes zero.
//! Press RST on the board or the button on the unit to set zero again.

#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::delay::Delay;
use esp_hal::i2c::master::{Config, I2c};
use esp_hal::main;
use esp_hal::time::Rate;
use esp_println::print;
use m5scales::{ADDRESS, MiniScales};

esp_bootloader_esp_idf::esp_app_desc!();

/// Readings per printed line; the unit updates its value about ten times per second.
const SAMPLES: i32 = 5;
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
    let peripherals = esp_hal::init(esp_hal::Config::default());
    let delay = Delay::new();
    let mut i2c = I2c::new(peripherals.I2C0, Config::default().with_frequency(Rate::from_khz(100)))
        .unwrap()
        .with_sda(peripherals.GPIO8)
        .with_scl(peripherals.GPIO9);

    delay.delay_millis(STARTUP_MS);
    while i2c.read(ADDRESS, &mut [0u8]).is_err() {
        line!("i2c: scale unit not found at 0x26, check GND, 5V, SDA=8, SCL=9 (swap 8 and 9 if unsure)");
        delay.delay_millis(1000);
    }

    let mut scale = MiniScales::new(i2c);
    match scale.firmware_version() {
        Ok(v) => line!("scale unit found, firmware {}", v),
        Err(e) => line!("scale unit: version read failed: {:?}", e),
    }
    let _ = scale.set_led(0, 16, 0);
    tare(&mut scale, &delay);

    let mut was_pressed = false;
    loop {
        let mut sum = 0i32;
        let mut min = i32::MAX;
        let mut max = i32::MIN;
        let mut raw = 0;
        let mut got = 0;
        for _ in 0..SAMPLES {
            match scale.weight_centigrams() {
                Ok(cg) => {
                    sum += cg;
                    min = min.min(cg);
                    max = max.max(cg);
                    got += 1;
                }
                Err(e) => line!("scale unit: read failed: {:?}", e),
            }
            delay.delay_millis(SAMPLE_INTERVAL_MS);
        }
        if let Ok(r) = scale.raw_adc() {
            raw = r;
        }
        if got > 0 {
            let avg = sum / got;
            line!(
                "{}{}.{} g  (raw={} spread={}.{} g)",
                if avg < 0 { "-" } else { "" },
                avg.unsigned_abs() / 100,
                avg.unsigned_abs() % 100 / 10,
                raw,
                (max - min) / 100,
                (max - min) % 100 / 10
            );
        }

        let pressed = scale.button_pressed().unwrap_or(false);
        if pressed && !was_pressed {
            tare(&mut scale, &delay);
        }
        was_pressed = pressed;
    }
}

fn tare(scale: &mut MiniScales<I2c<'_, esp_hal::Blocking>>, delay: &Delay) {
    match scale.tare() {
        Ok(()) => line!("zero set"),
        Err(e) => line!("scale unit: tare failed: {:?}", e),
    }
    // The unit averages a few readings before the new zero applies
    delay.delay_millis(500);
}
