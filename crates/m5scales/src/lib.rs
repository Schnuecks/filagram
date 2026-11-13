//! Driver for the M5Stack Unit Mini Scales (U177).
//!
//! The unit has its own microcontroller next to the HX711 and comes with a 5 kg load cell,
//! ready wired with a Grove connector. It runs from 5 V or 3.3 V; its I2C lines work at 3.3 V.
//! Register map from M5Stack's Arduino library: multi-byte values are big-endian, except
//! the calibration weight, which is little-endian.

#![no_std]

use embedded_hal::i2c::I2c;

/// Default I2C address of the unit.
pub const ADDRESS: u8 = 0x26;

const REG_RAW_ADC: u8 = 0x10;
/// Weight in hundredths of a gram.
const REG_WEIGHT: u8 = 0x14;
const REG_BUTTON_STATUS: u8 = 0x22;
const REG_TARE: u8 = 0x24;
const REG_CAL_ZERO: u8 = 0x30;
const REG_CAL_WEIGHT: u8 = 0x32;
const REG_LED: u8 = 0x50;
const REG_FW_VERSION: u8 = 0xfe;

pub struct MiniScales<I> {
    i2c: I,
    address: u8,
}

impl<I: I2c> MiniScales<I> {
    pub fn new(i2c: I) -> Self {
        Self { i2c, address: ADDRESS }
    }

    pub fn with_address(i2c: I, address: u8) -> Self {
        Self { i2c, address }
    }

    pub fn release(self) -> I {
        self.i2c
    }

    pub fn firmware_version(&mut self) -> Result<u8, I::Error> {
        let mut buf = [0u8];
        self.read_reg(REG_FW_VERSION, &mut buf)?;
        Ok(buf[0])
    }

    /// Weight in hundredths of a gram, as the unit computes it from its own calibration.
    pub fn weight_centigrams(&mut self) -> Result<i32, I::Error> {
        self.read_i32(REG_WEIGHT)
    }

    /// Raw HX711 reading.
    pub fn raw_adc(&mut self) -> Result<i32, I::Error> {
        self.read_i32(REG_RAW_ADC)
    }

    /// Takes the current load as zero.
    pub fn tare(&mut self) -> Result<(), I::Error> {
        self.i2c.write(self.address, &[REG_TARE, 1])
    }

    /// Calibration step 1: the scale is empty.
    pub fn calibrate_zero(&mut self) -> Result<(), I::Error> {
        self.i2c.write(self.address, &[REG_CAL_ZERO, 0, 0])
    }

    /// Calibration step 2: a known weight in grams lies on the scale.
    pub fn calibrate_weight(&mut self, grams: u16) -> Result<(), I::Error> {
        let [lo, hi] = grams.to_le_bytes();
        self.i2c.write(self.address, &[REG_CAL_WEIGHT, lo, hi])
    }

    /// True while the button on the unit is held down.
    pub fn button_pressed(&mut self) -> Result<bool, I::Error> {
        let mut buf = [0u8];
        self.read_reg(REG_BUTTON_STATUS, &mut buf)?;
        Ok(buf[0] == 0)
    }

    pub fn set_led(&mut self, red: u8, green: u8, blue: u8) -> Result<(), I::Error> {
        self.i2c.write(self.address, &[REG_LED, red, green, blue, 0])
    }

    fn read_i32(&mut self, reg: u8) -> Result<i32, I::Error> {
        let mut buf = [0u8; 4];
        self.read_reg(reg, &mut buf)?;
        Ok(i32::from_be_bytes(buf))
    }

    /// Register pointer and read as two transfers with a stop in between, like M5Stack's
    /// library does; a repeated start returns garbage from the unit.
    fn read_reg(&mut self, reg: u8, buf: &mut [u8]) -> Result<(), I::Error> {
        self.i2c.write(self.address, &[reg])?;
        self.i2c.read(self.address, buf)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use core::convert::Infallible;
    use embedded_hal::i2c::{ErrorType, Operation};
    use std::vec::Vec;

    use super::*;

    /// Register file of the unit; records every write.
    struct FakeUnit {
        regs: [u8; 256],
        pointer: usize,
        writes: Vec<Vec<u8>>,
    }

    impl ErrorType for FakeUnit {
        type Error = Infallible;
    }

    impl I2c for FakeUnit {
        fn transaction(&mut self, address: u8, operations: &mut [Operation<'_>]) -> Result<(), Infallible> {
            assert_eq!(address, ADDRESS);
            let pointer = &mut self.pointer;
            for op in operations {
                match op {
                    Operation::Write(bytes) => {
                        *pointer = bytes[0] as usize;
                        self.writes.push(bytes.to_vec());
                        for (i, b) in bytes[1..].iter().enumerate() {
                            self.regs[*pointer + i] = *b;
                        }
                    }
                    Operation::Read(buf) => {
                        let len = buf.len();
                        buf.copy_from_slice(&self.regs[*pointer..*pointer + len]);
                    }
                }
            }
            Ok(())
        }
    }

    fn unit() -> FakeUnit {
        FakeUnit { regs: [0; 256], pointer: 0, writes: Vec::new() }
    }

    #[test]
    fn reads_weight_big_endian_and_negative() {
        let mut fake = unit();
        fake.regs[0x14..0x18].copy_from_slice(&17_712i32.to_be_bytes());
        fake.regs[0x10..0x14].copy_from_slice(&(-1234i32).to_be_bytes());
        fake.regs[0xfe] = 4;
        let mut scale = MiniScales::new(fake);
        assert_eq!(scale.weight_centigrams(), Ok(17_712));
        assert_eq!(scale.raw_adc(), Ok(-1234));
        assert_eq!(scale.firmware_version(), Ok(4));
    }

    #[test]
    fn writes_commands() {
        let mut scale = MiniScales::new(unit());
        scale.tare().unwrap();
        scale.calibrate_zero().unwrap();
        scale.calibrate_weight(732).unwrap();
        scale.set_led(1, 2, 3).unwrap();
        let writes = scale.release().writes;
        assert_eq!(
            writes,
            [std::vec![0x24, 1], std::vec![0x30, 0, 0], std::vec![0x32, 0xdc, 0x02], std::vec![0x50, 1, 2, 3, 0],]
        );
    }

    #[test]
    fn button_is_active_low() {
        let mut fake = unit();
        fake.regs[0x22] = 1;
        let mut scale = MiniScales::new(fake);
        assert_eq!(scale.button_pressed(), Ok(false));
    }
}
