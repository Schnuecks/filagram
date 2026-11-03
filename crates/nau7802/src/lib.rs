//! Driver for the NAU7802 24-bit load cell ADC.
//!
//! Set up for a load cell on channel 1: internal 3.0 V supply (so it works from a 3.3 V
//! board), gain 128 and 10 samples per second.

#![no_std]

use embedded_hal::delay::DelayNs;
use embedded_hal::i2c::I2c;

/// Fixed I2C address of the chip.
pub const ADDRESS: u8 = 0x2a;

const REG_PU_CTRL: u8 = 0x00;
const REG_CTRL1: u8 = 0x01;
const REG_CTRL2: u8 = 0x02;
const REG_ADCO_B2: u8 = 0x12;
const REG_ADC: u8 = 0x15;
const REG_PGA: u8 = 0x1b;
const REG_PGA_PWR: u8 = 0x1c;
const REG_REVISION: u8 = 0x1f;

// PU_CTRL
const RR: u8 = 1 << 0;
const PUD: u8 = 1 << 1;
const PUA: u8 = 1 << 2;
const PUR: u8 = 1 << 3;
const CS: u8 = 1 << 4;
const CR: u8 = 1 << 5;
const AVDDS: u8 = 1 << 7;
// CTRL1: VLDO 3.0 V (0b101 << 3), gain 128 (0b111)
const CTRL1_3V0_GAIN_128: u8 = (0b101 << 3) | 0b111;
// CTRL2
const CALS: u8 = 1 << 2;
const CAL_ERR: u8 = 1 << 3;
const CRS_MASK: u8 = 0b111 << 4; // 0 = 10 SPS
// CTRL1
const GAIN_MASK: u8 = 0b111;
const VLDO_MASK: u8 = 0b111 << 3;
// PGA
const PGA_INV: u8 = 1 << 3;
// ADC: turn the clock chopper off, as the power-on sequence in the datasheet asks for
const ADC_CLK_CHP_OFF: u8 = 0b11 << 4;
// PGA_PWR: decoupling capacitor on channel 2, which stays unused
const PGA_CAP_EN: u8 = 1 << 7;

const POLL_INTERVAL_MS: u32 = 10;
const POWER_UP_TIMEOUT_MS: u32 = 1000;
const CALIBRATION_TIMEOUT_MS: u32 = 3000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error<E> {
    I2c(E),
    /// The chip did not report power-ready in time.
    PowerUpTimeout,
    CalibrationTimeout,
    /// The chip reported a failed offset calibration.
    CalibrationFailed,
}

impl<E> From<E> for Error<E> {
    fn from(e: E) -> Self {
        Error::I2c(e)
    }
}

pub struct Nau7802<I2C> {
    i2c: I2C,
}

impl<I2C: I2c> Nau7802<I2C> {
    pub fn new(i2c: I2C) -> Self {
        Self { i2c }
    }

    /// Gives the bus back, e.g. to scan it again after a failed setup.
    pub fn release(self) -> I2C {
        self.i2c
    }

    /// Resets the chip, configures it and runs the internal offset calibration.
    pub fn init(&mut self, delay: &mut impl DelayNs) -> Result<(), Error<I2C::Error>> {
        self.write(REG_PU_CTRL, RR)?;
        delay.delay_ms(1);
        self.write(REG_PU_CTRL, PUD | PUA)?;
        let mut waited = 0;
        while self.read(REG_PU_CTRL)? & PUR == 0 {
            if waited >= POWER_UP_TIMEOUT_MS {
                return Err(Error::PowerUpTimeout);
            }
            delay.delay_ms(POLL_INTERVAL_MS);
            waited += POLL_INTERVAL_MS;
        }
        self.write(REG_PU_CTRL, PUD | PUA | CS | AVDDS)?;
        self.write(REG_CTRL1, CTRL1_3V0_GAIN_128)?;
        let ctrl2 = self.read(REG_CTRL2)? & !CRS_MASK;
        self.write(REG_CTRL2, ctrl2)?;
        let adc = self.read(REG_ADC)?;
        self.write(REG_ADC, adc | ADC_CLK_CHP_OFF)?;
        let pga_pwr = self.read(REG_PGA_PWR)?;
        self.write(REG_PGA_PWR, pga_pwr | PGA_CAP_EN)?;
        self.calibrate(delay)
    }

    /// Internal offset calibration; also needed after larger temperature changes.
    pub fn calibrate(&mut self, delay: &mut impl DelayNs) -> Result<(), Error<I2C::Error>> {
        let ctrl2 = self.read(REG_CTRL2)?;
        self.write(REG_CTRL2, ctrl2 | CALS)?;
        let mut waited = 0;
        loop {
            let ctrl2 = self.read(REG_CTRL2)?;
            if ctrl2 & CALS == 0 {
                return if ctrl2 & CAL_ERR != 0 { Err(Error::CalibrationFailed) } else { Ok(()) };
            }
            if waited >= CALIBRATION_TIMEOUT_MS {
                return Err(Error::CalibrationTimeout);
            }
            delay.delay_ms(POLL_INTERVAL_MS);
            waited += POLL_INTERVAL_MS;
        }
    }

    /// Gain as its register code: 0 = x1, 1 = x2, ... 7 = x128. Calibrate again afterwards.
    pub fn set_gain_code(&mut self, code: u8) -> Result<(), Error<I2C::Error>> {
        let ctrl1 = self.read(REG_CTRL1)? & !GAIN_MASK;
        Ok(self.write(REG_CTRL1, ctrl1 | (code & GAIN_MASK))?)
    }

    /// Supply voltage as its register code: 0b100 = 3.3 V, 0b101 = 3.0 V, 0b110 = 2.7 V, 0b111 = 2.4 V.
    pub fn set_ldo_code(&mut self, code: u8) -> Result<(), Error<I2C::Error>> {
        let ctrl1 = self.read(REG_CTRL1)? & !VLDO_MASK;
        Ok(self.write(REG_CTRL1, ctrl1 | ((code & 0b111) << 3))?)
    }

    /// Swaps the input polarity inside the chip. A real input signal changes sign, the
    /// chip's own offset does not, which tells the two apart.
    pub fn set_input_inverted(&mut self, inverted: bool) -> Result<(), Error<I2C::Error>> {
        let pga = self.read(REG_PGA)?;
        Ok(self.write(REG_PGA, if inverted { pga | PGA_INV } else { pga & !PGA_INV })?)
    }

    /// Raw register access for diagnostics.
    pub fn read_register(&mut self, reg: u8) -> Result<u8, Error<I2C::Error>> {
        Ok(self.read(reg)?)
    }

    /// Silicon revision; the low nibble is 0xF on known chips.
    pub fn revision(&mut self) -> Result<u8, Error<I2C::Error>> {
        Ok(self.read(REG_REVISION)? & 0x0f)
    }

    pub fn data_ready(&mut self) -> Result<bool, Error<I2C::Error>> {
        Ok(self.read(REG_PU_CTRL)? & CR != 0)
    }

    /// The latest conversion result as a signed 24-bit value.
    pub fn read_raw(&mut self) -> Result<i32, Error<I2C::Error>> {
        let mut bytes = [0u8; 3];
        self.i2c.write_read(ADDRESS, &[REG_ADCO_B2], &mut bytes)?;
        Ok(sign_extend(bytes))
    }

    fn read(&mut self, reg: u8) -> Result<u8, I2C::Error> {
        let mut value = [0u8];
        self.i2c.write_read(ADDRESS, &[reg], &mut value)?;
        Ok(value[0])
    }

    fn write(&mut self, reg: u8, value: u8) -> Result<(), I2C::Error> {
        self.i2c.write(ADDRESS, &[reg, value])
    }
}

fn sign_extend(bytes: [u8; 3]) -> i32 {
    i32::from_be_bytes([bytes[0], bytes[1], bytes[2], 0]) >> 8
}

#[cfg(test)]
mod tests {
    extern crate std;

    use core::convert::Infallible;
    use embedded_hal::i2c::{ErrorType, Operation};
    use std::vec::Vec;

    use super::*;

    /// A register file behaving like the chip for what the driver touches.
    struct FakeChip {
        regs: [u8; 32],
        cal_error: bool,
        ready_after_polls: u32,
        writes: Vec<(u8, u8)>,
    }

    impl FakeChip {
        fn new() -> Self {
            Self { regs: [0; 32], cal_error: false, ready_after_polls: 3, writes: Vec::new() }
        }

        fn read_reg(&mut self, reg: u8) -> u8 {
            if reg == REG_PU_CTRL && self.regs[0] & PUD != 0 && self.ready_after_polls == 0 {
                self.regs[0] |= PUR;
            } else if reg == REG_PU_CTRL && self.ready_after_polls > 0 {
                self.ready_after_polls -= 1;
            }
            self.regs[reg as usize]
        }

        fn write_reg(&mut self, reg: u8, value: u8) {
            self.writes.push((reg, value));
            self.regs[reg as usize] = value;
            // Calibration finishes at once
            if reg == REG_CTRL2 && value & CALS != 0 {
                let mut v = value & !CALS;
                if self.cal_error {
                    v |= CAL_ERR;
                }
                self.regs[reg as usize] = v;
            }
        }
    }

    impl ErrorType for FakeChip {
        type Error = Infallible;
    }

    impl I2c for FakeChip {
        fn transaction(&mut self, address: u8, ops: &mut [Operation<'_>]) -> Result<(), Infallible> {
            assert_eq!(address, ADDRESS);
            let mut pointer = 0u8;
            for op in ops {
                match op {
                    Operation::Write(bytes) => {
                        pointer = bytes[0];
                        if let [reg, value] = **bytes {
                            self.write_reg(reg, value);
                        }
                    }
                    Operation::Read(buf) => {
                        for (i, b) in buf.iter_mut().enumerate() {
                            *b = self.read_reg(pointer + i as u8);
                        }
                    }
                }
            }
            Ok(())
        }
    }

    struct NoDelay;
    impl DelayNs for NoDelay {
        fn delay_ns(&mut self, _: u32) {}
    }

    #[test]
    fn init_configures_the_chip() {
        let mut adc = Nau7802::new(FakeChip::new());
        adc.init(&mut NoDelay).unwrap();
        let chip = adc.release();
        assert_eq!(chip.writes[0], (REG_PU_CTRL, RR));
        assert_eq!(chip.regs[REG_CTRL1 as usize], CTRL1_3V0_GAIN_128);
        assert_eq!(chip.regs[REG_ADC as usize] & ADC_CLK_CHP_OFF, ADC_CLK_CHP_OFF);
        assert_eq!(chip.regs[REG_PGA_PWR as usize] & PGA_CAP_EN, PGA_CAP_EN);
        let pu_ctrl = chip.regs[REG_PU_CTRL as usize];
        assert_eq!(pu_ctrl & (PUD | PUA | CS | AVDDS), PUD | PUA | CS | AVDDS);
        assert_eq!(pu_ctrl & RR, 0);
    }

    #[test]
    fn init_reports_a_failed_calibration() {
        let mut chip = FakeChip::new();
        chip.cal_error = true;
        assert_eq!(Nau7802::new(chip).init(&mut NoDelay), Err(Error::CalibrationFailed));
    }

    #[test]
    fn init_times_out_without_power_ready() {
        let mut chip = FakeChip::new();
        chip.ready_after_polls = u32::MAX;
        assert_eq!(Nau7802::new(chip).init(&mut NoDelay), Err(Error::PowerUpTimeout));
    }

    #[test]
    fn settings_only_touch_their_own_bits() {
        let mut adc = Nau7802::new(FakeChip::new());
        adc.init(&mut NoDelay).unwrap();
        adc.set_gain_code(0).unwrap();
        assert_eq!(adc.read_register(REG_CTRL1), Ok(0b101 << 3));
        adc.set_ldo_code(0b111).unwrap();
        assert_eq!(adc.read_register(REG_CTRL1), Ok(0b111 << 3));
        adc.set_input_inverted(true).unwrap();
        assert_eq!(adc.read_register(REG_PGA), Ok(PGA_INV));
        adc.set_input_inverted(false).unwrap();
        assert_eq!(adc.read_register(REG_PGA), Ok(0));
    }

    #[test]
    fn raw_values_are_signed_24_bit() {
        assert_eq!(sign_extend([0x00, 0x00, 0x01]), 1);
        assert_eq!(sign_extend([0xff, 0xff, 0xff]), -1);
        assert_eq!(sign_extend([0x7f, 0xff, 0xff]), 8_388_607);
        assert_eq!(sign_extend([0x80, 0x00, 0x00]), -8_388_608);
    }

    #[test]
    fn reads_the_three_result_bytes_in_order() {
        let mut chip = FakeChip::new();
        chip.regs[REG_ADCO_B2 as usize..REG_ADCO_B2 as usize + 3].copy_from_slice(&[0x01, 0x02, 0x03]);
        assert_eq!(Nau7802::new(chip).read_raw(), Ok(0x010203));
    }
}
