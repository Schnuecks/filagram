//! Driver for the ST25R3916 NFC reader over I2C, as in the M5Stack Unit NFC (U216).
//!
//! Only what the spool station needs: reader mode for ISO 15693 (NFC-V) tags, inventory with
//! one slot, system information, reading the tag memory and writing single blocks. Register values and the start-up
//! sequence follow M5Stack's M5Unit-NFC library (MIT), which takes them from ST's RFAL.
//!
//! The chip is polled; its IRQ line is not on the Grove cable.

#![no_std]

pub mod iso15693;

use embedded_hal::delay::DelayNs;
use embedded_hal::i2c::I2c;
use iso15693::DecodeError;

/// Fixed I2C address of the chip.
pub const ADDRESS: u8 = 0x50;
/// IC type in bits 7..3 of the identity register.
pub const IC_TYPE: u8 = 0b00101;
/// The FIFO holds this many bytes.
pub const FIFO_LEN: usize = 512;

// Registers, space A
const REG_IO_CONF1: u8 = 0x00;
const REG_IO_CONF2: u8 = 0x01;
const REG_OP_CONTROL: u8 = 0x02;
const REG_MODE: u8 = 0x03;
const REG_PASSIVE_TARGET: u8 = 0x08;
const REG_STREAM_MODE: u8 = 0x09;
const REG_AUX: u8 = 0x0a;
const REG_RX_CONF1: u8 = 0x0b;
const REG_RX_CONF2: u8 = 0x0c;
const REG_RX_CONF3: u8 = 0x0d;
const REG_RX_CONF4: u8 = 0x0e;
const REG_NO_RESPONSE_TIMER1: u8 = 0x10;
const REG_TIMER_EMV_CONTROL: u8 = 0x12;
const REG_IRQ_MASK_MAIN: u8 = 0x16;
const REG_IRQ_MAIN: u8 = 0x1a;
const REG_FIFO_STATUS1: u8 = 0x1e;
const REG_NUM_TX_BYTES1: u8 = 0x22;
const REG_ANT_TUNE1: u8 = 0x26;
const REG_ANT_TUNE2: u8 = 0x27;
const REG_TX_DRIVER: u8 = 0x28;
const REG_PT_MODULATION: u8 = 0x29;
const REG_FIELD_ON_THRESHOLD: u8 = 0x2a;
const REG_FIELD_OFF_THRESHOLD: u8 = 0x2b;
const REG_AUX_DISPLAY: u8 = 0x31;
const REG_IC_IDENTITY: u8 = 0x3f;

// Registers, space B
const REG_B_EMD_SUPPRESSION: u8 = 0x05;
const REG_B_SUBCARRIER_START: u8 = 0x06;
const REG_B_P2P_RX: u8 = 0x0b;
const REG_B_CORR_CONF1: u8 = 0x0c;
const REG_B_CORR_CONF2: u8 = 0x0d;
const REG_B_SQUELCH: u8 = 0x0f;
const REG_B_FIELD_ON_GUARD: u8 = 0x15;
const REG_B_AUX_MODULATION: u8 = 0x28;
const REG_B_TX_DRIVER_TIMING: u8 = 0x29;
const REG_B_RESISTIVE_AM: u8 = 0x2a;

// Mode bytes and direct commands
const OP_READ: u8 = 0x40;
const OP_LOAD_FIFO: u8 = 0x80;
const OP_READ_FIFO: u8 = 0x9f;
const SPACE_B: u8 = 0xfb;
const CMD_SET_DEFAULT: u8 = 0xc1;
const CMD_STOP_ALL: u8 = 0xc2;
const CMD_TRANSMIT_WITHOUT_CRC: u8 = 0xc5;
const CMD_INITIAL_FIELD_ON: u8 = 0xc8;
const CMD_ADJUST_REGULATORS: u8 = 0xd6;
const CMD_CLEAR_FIFO: u8 = 0xdb;
const CMD_TEST_ACCESS: u8 = 0xfc;

// Bits
const OP_EN: u8 = 0x80;
const OP_RX_EN: u8 = 0x40;
const OP_TX_EN: u8 = 0x08;
const OP_WAKEUP: u8 = 0x04;
const OP_FIELD_DETECTOR_AUTO: u8 = 0x03;
const IO2_SUP3V: u8 = 0x80;
const IO2_AAT_EN: u8 = 0x20;
const IO2_DRIVE_LEVEL: u8 = 0x04;
const AUX_OSC_OK: u8 = 0x10;
const NRT_STEP_4096: u8 = 0x01;
const IRQ_OSC: u8 = 0x80;
const IRQ_RXE: u8 = 0x10;
const IRQ_TXE: u8 = 0x08;
/// No-response timer expired, in the timer and NFC interrupt register.
const IRQ_NRE: u8 = 0x40;

/// AM modulation depth set at start-up, as M5Stack's default (TX driver register, upper nibble).
const AM_MODULATION_START: u8 = 13;

/// Largest block ISO 15693 allows.
pub const MAX_BLOCK_SIZE: usize = 32;
/// Longest request: flags, command, UID, block number and one block of data.
const MAX_REQUEST: usize = 2 + 8 + 1 + MAX_BLOCK_SIZE;
/// Blocks per read multiple blocks; the answer must fit into the FIFO as half-bits.
const MAX_BYTES_PER_READ: usize = 128;

const TIMEOUT_TX_MS: u32 = 20;
const TIMEOUT_SHORT_MS: u32 = 20;
const TIMEOUT_READ_MS: u32 = 100;
/// The tag answers a write once the EEPROM is programmed.
const TIMEOUT_WRITE_MS: u32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error<E> {
    I2c(E),
    /// The identity register does not name an ST25R3916 (value read).
    NotFound(u8),
    /// The oscillator did not start.
    Oscillator,
    /// The transmission did not finish in time.
    TxTimeout,
    /// No tag answered.
    NoResponse,
    Decode(DecodeError),
    /// The tag answered with its error flag; the ISO 15693 error code.
    Tag(u8),
    /// The answer is shorter than the command needs.
    ShortAnswer,
    /// The buffer for the tag memory is too small.
    BufferTooSmall,
}

impl<E> From<DecodeError> for Error<E> {
    fn from(e: DecodeError) -> Self {
        Error::Decode(e)
    }
}

/// UID of a tag, most significant byte first (`E0` first), as printed on tag lists.
pub type Uid = [u8; 8];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SystemInfo {
    pub dsfid: Option<u8>,
    pub afi: Option<u8>,
    pub blocks: u16,
    pub block_size: u8,
    pub ic_reference: Option<u8>,
}

impl SystemInfo {
    pub fn memory_size(&self) -> usize {
        usize::from(self.blocks) * usize::from(self.block_size)
    }
}

pub struct St25r3916<I, D> {
    i2c: I,
    delay: D,
    /// Interrupt bits read but not yet consumed: main, timer/NFC, error, passive target.
    pending: [u8; 4],
}

impl<I: I2c, D: DelayNs> St25r3916<I, D> {
    pub fn new(i2c: I, delay: D) -> Self {
        Self { i2c, delay, pending: [0; 4] }
    }

    pub fn release(self) -> (I, D) {
        (self.i2c, self.delay)
    }

    /// Identity register: IC type in bits 7..3, revision in bits 2..0.
    pub fn identity(&mut self) -> Result<u8, Error<I::Error>> {
        self.read_reg(REG_IC_IDENTITY)
    }

    /// Starts the chip and switches it to ISO 15693 reader mode with the field on.
    pub fn init_nfc_v(&mut self) -> Result<(), Error<I::Error>> {
        self.delay.delay_ms(50);
        let mut id = 0;
        for _ in 0..5 {
            id = self.identity()?;
            if id >> 3 == IC_TYPE && id & 0x07 != 0 {
                break;
            }
            self.delay.delay_ms(20);
        }
        if id >> 3 != IC_TYPE || id & 0x07 == 0 {
            return Err(Error::NotFound(id));
        }

        // Leftovers from an earlier run when the chip kept its power
        self.command(CMD_STOP_ALL)?;
        self.modify_reg(REG_OP_CONTROL, 0, OP_TX_EN | OP_RX_EN)?;
        self.delay.delay_ms(2);

        self.command(CMD_SET_DEFAULT)?;
        // Keeps the overheat protection from tripping below the junction temperature
        self.write(&[CMD_TEST_ACCESS, 0x04, 0x10])?;
        // I2C below 400 kHz, 3.3 V supply, stronger IO drive
        self.write(&[REG_IO_CONF1, 0x00, IO2_SUP3V | IO2_DRIVE_LEVEL])?;
        self.write_reg(REG_TX_DRIVER, AM_MODULATION_START << 4)?;
        self.modify_reg(REG_IO_CONF1, 0x07, 0x07)?; // no clock on MCU_CLK
        self.write_reg_b(REG_B_RESISTIVE_AM, 0x80)?;
        self.modify_reg(REG_IO_CONF2, IO2_AAT_EN, 0)?;
        self.write_reg_b(REG_B_RESISTIVE_AM, 0x00)?;
        self.write_reg(REG_FIELD_ON_THRESHOLD, 0x13)?;
        self.write_reg(REG_FIELD_OFF_THRESHOLD, 0x02)?;
        self.modify_reg(REG_PASSIVE_TARGET, 0x50, 0xf0)?;
        self.write_reg(REG_PT_MODULATION, 0x5f)?;
        self.write_reg_b(REG_B_EMD_SUPPRESSION, 0x40)?;
        self.write_reg(REG_ANT_TUNE1, 0x82)?;
        self.write_reg(REG_ANT_TUNE2, 0x82)?;
        self.modify_reg(REG_OP_CONTROL, OP_FIELD_DETECTOR_AUTO, 0)?;
        self.command(CMD_CLEAR_FIFO)?;

        // Oscillator, with only its interrupt and the error interrupts unmasked
        self.write(&[REG_IRQ_MASK_MAIN, 0xff, 0xff, 0x00, 0xff])?;
        self.clear_interrupts()?;
        if self.read_reg(REG_OP_CONTROL)? & OP_EN == 0 {
            self.modify_reg(REG_IRQ_MASK_MAIN, 0, IRQ_OSC)?;
            self.clear_interrupts()?;
            self.modify_reg(REG_OP_CONTROL, OP_EN, 0)?;
            // About 700 µs; the interrupt can be missed after a warm start, the display counts
            let _ = self.wait_irq(IRQ_OSC, 0, 50)?;
        }
        if self.read_reg(REG_AUX_DISPLAY)? & AUX_OSC_OK == 0 {
            return Err(Error::Oscillator);
        }
        self.write(&[REG_IRQ_MASK_MAIN, 0, 0, 0, 0])?;
        self.command(CMD_ADJUST_REGULATORS)?;
        self.delay.delay_ms(5);

        self.configure_nfc_v()
    }

    fn configure_nfc_v(&mut self) -> Result<(), Error<I::Error>> {
        self.command(CMD_STOP_ALL)?;
        self.modify_reg(REG_OP_CONTROL, 0, OP_WAKEUP)?;

        // Low pass 600 kHz, first stage zero 12 kHz, third stage zero 80 kHz; AGC on
        self.write_reg(REG_RX_CONF1, 0x13)?;
        self.write_reg(REG_RX_CONF2, 0x2d)?;
        self.write_reg(REG_RX_CONF3, 0x00)?;
        self.write_reg(REG_RX_CONF4, 0x00)?;
        self.write_reg(REG_TX_DRIVER, 0x70)?; // modulation depth for 10-30 % ASK
        self.write_reg(REG_IO_CONF1, 0x07)?;
        self.modify_reg(REG_IO_CONF2, IO2_AAT_EN, 0)?;
        self.modify_reg(REG_OP_CONTROL, OP_FIELD_DETECTOR_AUTO, 0)?;
        self.write_reg(REG_STREAM_MODE, 0x38)?; // fc/32 = 424 kHz subcarrier
        self.write_reg(REG_AUX, 0x02)?;

        self.write_reg_b(REG_B_EMD_SUPPRESSION, 0x40)?;
        self.write_reg_b(REG_B_SUBCARRIER_START, 0x14)?;
        self.write_reg_b(REG_B_P2P_RX, 0x0c)?;
        self.write_reg_b(REG_B_CORR_CONF1, 0x13)?;
        self.write_reg_b(REG_B_CORR_CONF2, 0x01)?; // 424 kHz subcarrier stream
        self.write_reg_b(REG_B_SQUELCH, 0x00)?;
        self.write_reg_b(REG_B_FIELD_ON_GUARD, 0x00)?;
        self.write_reg_b(REG_B_AUX_MODULATION, 0x10)?;
        self.write_reg_b(REG_B_TX_DRIVER_TIMING, 0x7c)?;
        self.write_reg_b(REG_B_RESISTIVE_AM, 0x80)?;

        self.write_reg(REG_MODE, 0x70)?; // subcarrier stream mode
        self.field_on()
    }

    fn field_on(&mut self) -> Result<(), Error<I::Error>> {
        if self.read_reg(REG_OP_CONTROL)? & OP_TX_EN == 0 {
            self.command(CMD_INITIAL_FIELD_ON)?;
            self.delay.delay_ms(5);
            self.modify_reg(REG_OP_CONTROL, OP_TX_EN | OP_RX_EN, 0)?;
        }
        Ok(())
    }

    /// Switches the field off; `init_nfc_v` switches it on again.
    pub fn field_off(&mut self) -> Result<(), Error<I::Error>> {
        self.command(CMD_STOP_ALL)?;
        self.modify_reg(REG_OP_CONTROL, 0, OP_TX_EN | OP_RX_EN)
    }

    /// Inventory with one slot. `Ok(None)` when no tag answers; two tags at once give a
    /// collision error.
    pub fn inventory(&mut self) -> Result<Option<Uid>, Error<I::Error>> {
        use iso15693::*;
        let request = [FLAG_HIGH_RATE | FLAG_INVENTORY | FLAG_ONE_SLOT, CMD_INVENTORY, 0x00];
        let mut answer = [0u8; 16];
        let n = match self.transceive(&request, &mut answer, TIMEOUT_SHORT_MS) {
            Err(Error::NoResponse) => return Ok(None),
            other => other?,
        };
        if n < 10 {
            return Err(Error::ShortAnswer);
        }
        Ok(Some(uid_from_wire(&answer[2..10])))
    }

    pub fn system_info(&mut self, uid: &Uid) -> Result<SystemInfo, Error<I::Error>> {
        let mut request = [0u8; MAX_REQUEST];
        let len = addressed(&mut request, iso15693::CMD_GET_SYSTEM_INFO, uid, &[]);
        let mut answer = [0u8; 20];
        let n = self.transceive(&request[..len], &mut answer, TIMEOUT_SHORT_MS)?;
        if n < 10 {
            return Err(Error::ShortAnswer);
        }
        let flags = answer[1];
        let mut at = 10;
        let mut take = |count: usize| -> Option<&[u8]> {
            let part = answer.get(at..at + count).filter(|_| at + count <= n)?;
            at += count;
            Some(part)
        };
        let mut info = SystemInfo::default();
        if flags & 0x01 != 0 {
            info.dsfid = take(1).map(|b| b[0]);
        }
        if flags & 0x02 != 0 {
            info.afi = take(1).map(|b| b[0]);
        }
        if flags & 0x04 != 0 {
            let m = take(2).ok_or(Error::ShortAnswer)?;
            info.blocks = u16::from(m[0]) + 1;
            info.block_size = (m[1] & 0x1f) + 1;
        }
        if flags & 0x08 != 0 {
            info.ic_reference = take(1).map(|b| b[0]);
        }
        Ok(info)
    }

    /// Reads `count` blocks from `first` on into `out`; returns the bytes read.
    pub fn read_blocks(
        &mut self,
        uid: &Uid,
        block_size: u8,
        first: u8,
        count: u8,
        out: &mut [u8],
    ) -> Result<usize, Error<I::Error>> {
        let want = usize::from(count) * usize::from(block_size);
        if count == 0 || out.len() < want || want > MAX_BYTES_PER_READ {
            return Err(Error::BufferTooSmall);
        }
        let mut request = [0u8; MAX_REQUEST];
        let len = if count == 1 {
            addressed(&mut request, iso15693::CMD_READ_SINGLE_BLOCK, uid, &[first])
        } else {
            addressed(&mut request, iso15693::CMD_READ_MULTIPLE_BLOCKS, uid, &[first, count - 1])
        };
        let mut answer = [0u8; 1 + MAX_BYTES_PER_READ + 2];
        let n = self.transceive(&request[..len], &mut answer, TIMEOUT_READ_MS)?;
        if n < 1 + want {
            return Err(Error::ShortAnswer);
        }
        out[..want].copy_from_slice(&answer[1..1 + want]);
        Ok(want)
    }

    /// Writes one block. `data` must be exactly one block long.
    pub fn write_block(&mut self, uid: &Uid, block: u8, data: &[u8]) -> Result<(), Error<I::Error>> {
        if data.is_empty() || data.len() > MAX_BLOCK_SIZE {
            return Err(Error::BufferTooSmall);
        }
        let mut params = [0u8; 1 + MAX_BLOCK_SIZE];
        params[0] = block;
        params[1..1 + data.len()].copy_from_slice(data);
        let mut request = [0u8; MAX_REQUEST];
        let len = addressed(&mut request, iso15693::CMD_WRITE_SINGLE_BLOCK, uid, &params[..1 + data.len()]);
        let mut answer = [0u8; 8];
        self.transceive(&request[..len], &mut answer, TIMEOUT_WRITE_MS)?;
        Ok(())
    }

    /// Reads the whole memory the system information names into `out`; returns its size.
    /// Falls back to single blocks when a tag turns down reading several at once.
    pub fn read_memory(&mut self, uid: &Uid, info: &SystemInfo, out: &mut [u8]) -> Result<usize, Error<I::Error>> {
        let size = info.memory_size();
        let bs = usize::from(info.block_size);
        if bs == 0 || out.len() < size || info.blocks > 256 {
            return Err(Error::BufferTooSmall);
        }
        let per_read = (MAX_BYTES_PER_READ / bs).max(1);
        let mut block = 0usize;
        let mut multiple = true;
        while block < usize::from(info.blocks) {
            let count = if multiple { per_read.min(usize::from(info.blocks) - block) } else { 1 };
            let at = block * bs;
            match self.read_blocks(uid, info.block_size, block as u8, count as u8, &mut out[at..]) {
                Ok(_) => block += count,
                Err(Error::Tag(_)) if multiple && count > 1 => multiple = false,
                Err(e) => return Err(e),
            }
        }
        Ok(size)
    }

    /// Sends a request (CRC added here) and decodes the answer into `answer`, without CRC.
    /// Fails with `Tag` when the tag sets its error flag.
    pub fn transceive(&mut self, request: &[u8], answer: &mut [u8], timeout_ms: u32) -> Result<usize, Error<I::Error>> {
        let mut symbols = [0u8; 1 + iso15693::encoded_len(MAX_REQUEST)];
        symbols[0] = OP_LOAD_FIFO;
        let n = iso15693::encode_request(request, &mut symbols[1..]).ok_or(Error::BufferTooSmall)?;

        self.set_no_response_timer(timeout_ms)?;
        self.clear_interrupts()?;
        self.command(CMD_CLEAR_FIFO)?;
        self.write(&symbols[..1 + n])?;
        let bits = (n as u16) << 3;
        self.write(&[REG_NUM_TX_BYTES1, (bits >> 8) as u8, bits as u8])?;
        self.command(CMD_TRANSMIT_WITHOUT_CRC)?;
        if self.wait_irq(IRQ_TXE, 0, TIMEOUT_TX_MS)? & IRQ_TXE == 0 {
            return Err(Error::TxTimeout);
        }

        // End of receive, or the no-response timer; an answer whose end the chip missed still
        // counts if the FIFO holds it
        self.wait_irq(IRQ_RXE, IRQ_NRE, timeout_ms + 10)?;
        let fifo = self.fifo_len()?;
        if fifo == 0 {
            return Err(Error::NoResponse);
        }
        let mut raw = [0u8; FIFO_LEN];
        let fifo = fifo.min(FIFO_LEN);
        self.i2c.write_read(ADDRESS, &[OP_READ_FIFO], &mut raw[..fifo]).map_err(Error::I2c)?;
        let len = iso15693::decode_answer(&raw[..fifo], answer)?;
        if len == 0 {
            return Err(Error::ShortAnswer);
        }
        if answer[0] & 0x01 != 0 {
            return Err(Error::Tag(if len > 1 { answer[1] } else { 0 }));
        }
        Ok(len)
    }

    fn set_no_response_timer(&mut self, ms: u32) -> Result<(), Error<I::Error>> {
        let step: u64 = if self.read_reg(REG_TIMER_EMV_CONTROL)? & NRT_STEP_4096 != 0 { 4096 } else { 64 };
        let nrt = (u64::from(ms) * 13_560_000).div_ceil(step * 1000).clamp(1, 0xffff) as u16;
        let [hi, lo] = nrt.to_be_bytes();
        self.write(&[REG_NO_RESPONSE_TIMER1, hi, lo])
    }

    fn fifo_len(&mut self) -> Result<usize, Error<I::Error>> {
        let mut s = [0u8; 2];
        self.read_regs(REG_FIFO_STATUS1, &mut s)?;
        Ok(usize::from(s[0]) | (usize::from(s[1] & 0xc0) << 2))
    }

    fn clear_interrupts(&mut self) -> Result<(), Error<I::Error>> {
        let mut discard = [0u8; 4];
        self.read_regs(REG_IRQ_MAIN, &mut discard)?;
        self.pending = [0; 4];
        Ok(())
    }

    /// Polls the interrupt registers until a bit of `main` (main register) or `timer` (timer
    /// and NFC register) is set or `timeout_ms` passes. Returns and consumes the main bits that
    /// were asked for and came; a timer bit ends the wait without being returned.
    fn wait_irq(&mut self, main: u8, timer: u8, timeout_ms: u32) -> Result<u8, Error<I::Error>> {
        for _ in 0..=timeout_ms {
            let mut irq = [0u8; 4];
            self.read_regs(REG_IRQ_MAIN, &mut irq)?;
            for (p, i) in self.pending.iter_mut().zip(irq) {
                *p |= i;
            }
            let hit = self.pending[0] & main;
            let ended = self.pending[1] & timer;
            if hit != 0 || ended != 0 {
                self.pending[0] &= !hit;
                self.pending[1] &= !ended;
                return Ok(hit);
            }
            self.delay.delay_ms(1);
        }
        Ok(0)
    }

    fn command(&mut self, cmd: u8) -> Result<(), Error<I::Error>> {
        self.write(&[cmd])
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), Error<I::Error>> {
        self.i2c.write(ADDRESS, bytes).map_err(Error::I2c)
    }

    fn write_reg(&mut self, reg: u8, value: u8) -> Result<(), Error<I::Error>> {
        self.write(&[reg & 0x3f, value])
    }

    fn write_reg_b(&mut self, reg: u8, value: u8) -> Result<(), Error<I::Error>> {
        self.write(&[SPACE_B, reg & 0x3f, value])
    }

    fn read_reg(&mut self, reg: u8) -> Result<u8, Error<I::Error>> {
        let mut v = [0u8];
        self.read_regs(reg, &mut v)?;
        Ok(v[0])
    }

    fn read_regs(&mut self, reg: u8, out: &mut [u8]) -> Result<(), Error<I::Error>> {
        self.i2c.write_read(ADDRESS, &[OP_READ | (reg & 0x3f)], out).map_err(Error::I2c)
    }

    fn modify_reg(&mut self, reg: u8, set: u8, clear: u8) -> Result<(), Error<I::Error>> {
        let v = self.read_reg(reg)?;
        let w = (v & !clear) | set;
        if w != v { self.write_reg(reg, w) } else { Ok(()) }
    }
}

/// Builds an addressed request: flags, command, UID least significant byte first, parameters.
fn addressed(out: &mut [u8; MAX_REQUEST], cmd: u8, uid: &Uid, params: &[u8]) -> usize {
    debug_assert!(params.len() <= MAX_REQUEST - 10);
    out[0] = iso15693::FLAG_HIGH_RATE | iso15693::FLAG_ADDRESS;
    out[1] = cmd;
    for (o, b) in out[2..10].iter_mut().zip(uid.iter().rev()) {
        *o = *b;
    }
    out[10..10 + params.len()].copy_from_slice(params);
    10 + params.len()
}

/// The UID goes over the air least significant byte first.
fn uid_from_wire(wire: &[u8]) -> Uid {
    let mut uid = [0u8; 8];
    for (u, w) in uid.iter_mut().zip(wire.iter().rev()) {
        *u = *w;
    }
    uid
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addressed_request_reverses_uid() {
        let uid = [0xe0, 0x04, 0x01, 0x08, 0x66, 0x2f, 0x6f, 0xbc];
        let mut out = [0u8; MAX_REQUEST];
        let n = addressed(&mut out, 0x23, &uid, &[0x00, 0x0f]);
        assert_eq!(n, 12);
        assert_eq!(&out[..12], &[0x22, 0x23, 0xbc, 0x6f, 0x2f, 0x66, 0x08, 0x01, 0x04, 0xe0, 0x00, 0x0f]);
        assert_eq!(uid_from_wire(&out[2..10]), uid);
    }
}
