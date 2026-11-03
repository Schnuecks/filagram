//! Scale: prints the weight in grams over USB.
//!
//! Wiring: SDA on GPIO 8, SCL on GPIO 9, VIN on 3V3. Keep the scale empty during start, the
//! weight at that moment becomes zero. Press RST to set zero again.

#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::delay::Delay;
use esp_hal::i2c::master::{Config, I2c};
use esp_hal::main;
use esp_hal::time::Rate;
use esp_println::print;
use nau7802::{ADDRESS, Nau7802};

esp_bootloader_esp_idf::esp_app_desc!();

/// ADC counts per gram, measured with 177 g and 732 g on the holder. Specific to one load cell.
const COUNTS_PER_GRAM: f32 = 430.6;
/// Samples per printed line; about one second at 10 samples per second.
const SAMPLES: usize = 10;
const TARE_SAMPLES: usize = 20;
/// Close to the end of the 24-bit range means an open or wrongly wired load cell.
const SATURATED: i32 = 8_000_000;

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
    let mut delay = Delay::new();
    let mut i2c = I2c::new(peripherals.I2C0, Config::default().with_frequency(Rate::from_khz(100)))
        .unwrap()
        .with_sda(peripherals.GPIO8)
        .with_scl(peripherals.GPIO9);

    while i2c.read(ADDRESS, &mut [0u8]).is_err() {
        line!("i2c: NAU7802 not found, check VIN, GND, SDA=8, SCL=9");
        delay.delay_millis(1000);
    }

    let mut adc = Nau7802::new(i2c);
    while let Err(e) = adc.init(&mut delay) {
        line!("nau7802: setup failed: {:?}", e);
        delay.delay_millis(1000);
    }

    let (tare, _) = read_average(&mut adc, &mut delay, TARE_SAMPLES);
    line!("scale ready, zero point {}", tare);

    loop {
        let (raw, noise) = read_average(&mut adc, &mut delay, SAMPLES);
        if raw.abs() > SATURATED {
            line!("raw={} OUT OF RANGE, check the load cell wires on E+ E- A+ A-", raw);
        } else {
            let grams = (raw - tare) as f32 / COUNTS_PER_GRAM;
            line!("{:.1} g  (raw={} noise={})", grams, raw, noise);
        }
    }
}

/// Average over `count` conversions and the spread between the lowest and highest one.
fn read_average(adc: &mut Nau7802<I2c<'_, esp_hal::Blocking>>, delay: &mut Delay, count: usize) -> (i32, i32) {
    let mut sum = 0i64;
    let mut min = i32::MAX;
    let mut max = i32::MIN;
    let mut got = 0;
    while got < count {
        match adc.data_ready() {
            Ok(true) => match adc.read_raw() {
                Ok(value) => {
                    sum += i64::from(value);
                    min = min.min(value);
                    max = max.max(value);
                    got += 1;
                }
                Err(e) => line!("nau7802: read failed: {:?}", e),
            },
            Ok(false) => delay.delay_millis(5),
            Err(e) => {
                line!("nau7802: status failed: {:?}", e);
                delay.delay_millis(1000);
            }
        }
    }
    ((sum / count as i64) as i32, max - min)
}
