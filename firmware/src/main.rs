//! Scale bring-up: finds the NAU7802 and prints readings over USB.
//!
//! Wiring: SDA on GPIO 8, SCL on GPIO 9, VIN on 3V3. The status repeats every second, so it
//! does not matter when the serial console connects.

#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::delay::Delay;
use esp_hal::i2c::master::{Config, I2c};
use esp_hal::main;
use esp_hal::time::Rate;
use esp_println::println;
use nau7802::{ADDRESS, Nau7802};

esp_bootloader_esp_idf::esp_app_desc!();

/// Samples per printed line; about one second at 10 samples per second.
const SAMPLES: usize = 10;
const TARE_SAMPLES: usize = 20;
/// Close to the end of the 24-bit range means an open or wrongly wired load cell.
const SATURATED: i32 = 8_000_000;

#[main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());
    let mut delay = Delay::new();
    let mut i2c = I2c::new(peripherals.I2C0, Config::default().with_frequency(Rate::from_khz(100)))
        .unwrap()
        .with_sda(peripherals.GPIO8)
        .with_scl(peripherals.GPIO9);

    loop {
        // Scan first: "nothing found" and "another device found" point to different wiring faults
        let mut found = false;
        let mut others = 0u32;
        for address in 0x08..0x78u8 {
            if i2c.read(address, &mut [0u8]).is_ok() {
                if address == ADDRESS {
                    found = true;
                } else {
                    others += 1;
                    println!("i2c: device at 0x{:02x}", address);
                }
            }
        }
        if found {
            break;
        }
        println!("i2c: NAU7802 not found ({} other devices), check VIN, GND, SDA=8, SCL=9", others);
        delay.delay_millis(1000);
    }

    let mut adc = Nau7802::new(i2c);
    while let Err(e) = adc.init(&mut delay) {
        println!("nau7802: setup failed: {:?}", e);
        delay.delay_millis(1000);
    }
    let revision = adc.revision().unwrap_or(0);

    let (tare, _) = read_average(&mut adc, &mut delay, TARE_SAMPLES);
    println!("nau7802: ready, revision 0x{:x}, zero point {}", revision, tare);

    loop {
        let (raw, noise) = read_average(&mut adc, &mut delay, SAMPLES);
        if raw.abs() > SATURATED {
            println!("raw={} OUT OF RANGE, check the load cell wires on E+ E- A+ A-", raw);
        } else {
            println!("raw={} change={} noise={} rev=0x{:x}", raw, raw - tare, noise, revision);
        }
    }
}

/// Average over `count` conversions and the spread between the lowest and highest one.
fn read_average(
    adc: &mut Nau7802<I2c<'_, esp_hal::Blocking>>,
    delay: &mut Delay,
    count: usize,
) -> (i32, i32) {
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
                Err(e) => println!("nau7802: read failed: {:?}", e),
            },
            Ok(false) => delay.delay_millis(5),
            Err(e) => {
                println!("nau7802: status failed: {:?}", e);
                delay.delay_millis(1000);
            }
        }
    }
    ((sum / count as i64) as i32, max - min)
}
