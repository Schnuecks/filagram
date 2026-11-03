//! Scale diagnostics: finds the NAU7802 and repeats a set of measurements over USB.
//!
//! Wiring: SDA on GPIO 8, SCL on GPIO 9, VIN on 3V3. Leave the load cell unloaded. The set
//! repeats, so it does not matter when the serial console connects.
//!
//! - gain: a real input doubles with each gain step.
//! - polarity: swapping the inputs inside the chip flips a real signal, not the chip's offset.
//! - supply: a powered bridge scales with the ADC reference, so its reading stays the same at
//!   any supply voltage. An input that is not fed from the supply changes with it.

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

const SETTLE_SAMPLES: usize = 5;
const SAMPLES: usize = 20;
const LDO_3V0: u8 = 0b101;
const LDO_2V7: u8 = 0b110;
const LDO_2V4: u8 = 0b111;
const GAIN_128: u8 = 7;

/// `println!` with a carriage return, so serial consoles start each line at the left.
macro_rules! line {
    ($($arg:tt)*) => {{
        print!($($arg)*);
        print!("\r\n");
    }};
}

type Adc<'a> = Nau7802<I2c<'a, esp_hal::Blocking>>;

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
    let mut round = 0u32;
    loop {
        round += 1;
        line!("--- round {} (leave the load cell unloaded) ---", round);
        if let Err(e) = adc.init(&mut delay) {
            line!("setup failed: {:?}", e);
            delay.delay_millis(1000);
            continue;
        }
        print_registers(&mut adc);

        for (code, gain) in [(7u8, 128), (6, 64), (5, 32), (4, 16)] {
            let _ = adc.set_gain_code(code);
            let value = measure(&mut adc, &mut delay);
            line!("gain x{}: {}", gain, value);
        }
        let _ = adc.set_gain_code(GAIN_128);

        let normal = measure(&mut adc, &mut delay);
        let _ = adc.set_input_inverted(true);
        let inverted = measure(&mut adc, &mut delay);
        let _ = adc.set_input_inverted(false);
        line!("polarity: normal {} inverted {} signal {} offset {}", normal, inverted, (normal - inverted) / 2, (normal + inverted) / 2);

        for (code, name) in [(LDO_3V0, "3.0"), (LDO_2V7, "2.7"), (LDO_2V4, "2.4")] {
            let _ = adc.set_ldo_code(code);
            delay.delay_millis(100);
            let value = measure(&mut adc, &mut delay);
            line!("supply {} V: {}", name, value);
        }
        line!("--- end of round {} ---", round);
    }
}

fn print_registers(adc: &mut Adc<'_>) {
    for (name, reg) in [("PU_CTRL", 0x00), ("CTRL1", 0x01), ("CTRL2", 0x02), ("ADC", 0x15), ("PGA", 0x1b), ("PGA_PWR", 0x1c), ("REV", 0x1f)] {
        match adc.read_register(reg) {
            Ok(value) => line!("{} = 0x{:02x}", name, value),
            Err(e) => line!("{} read failed: {:?}", name, e),
        }
    }
}

/// Calibrates after a settings change, drops the first conversions and averages the rest.
fn measure(adc: &mut Adc<'_>, delay: &mut Delay) -> i32 {
    if let Err(e) = adc.calibrate(delay) {
        line!("calibration failed: {:?}", e);
    }
    let mut sum = 0i64;
    let mut got = 0;
    while got < SETTLE_SAMPLES + SAMPLES {
        match adc.data_ready() {
            Ok(true) => {
                if let Ok(value) = adc.read_raw() {
                    if got >= SETTLE_SAMPLES {
                        sum += i64::from(value);
                    }
                    got += 1;
                }
            }
            _ => delay.delay_millis(5),
        }
    }
    (sum / SAMPLES as i64) as i32
}
