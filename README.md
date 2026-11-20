# Spoolstation

A station next to the printer that reads and writes [OpenPrintTag](https://specs.openprinttag.org)
NFC tags on filament spools, weighs the spool and keeps [Spoolman](https://github.com/Donkie/Spoolman)
up to date. Hardware: ESP32-S3, PN5180 (NFC-V) and a load cell with an NAU7802.

## Layout

- `crates/openprinttag` – `no_std` library that decodes OpenPrintTag data: NFC-V memory, NDEF,
  the meta, main and aux sections, UUID derivation and the remaining weight. Field and enum tables
  are generated from the spec YAML at build time.
- `crates/nau7802` – `no_std` driver for the load cell ADC.
- `crates/st25r3916` – `no_std` driver for the ST25R3916 NFC reader (M5Stack Unit NFC) over
  I2C: ISO 15693 inventory, system information and reading the tag memory.
- `firmware` – firmware for the ESP32-S3, not part of the Cargo workspace because it needs the
  Xtensa toolchain. CI builds it and uploads a flash image as an artifact.
- `spec/openprinttag` – data files and test vectors from the
  [reference implementation](https://github.com/prusa3d/OpenPrintTag) (MIT), see its README.

## Development

```sh
cargo test
# Decode a tag dump (e.g. from a Proxmark 3: hf 15 dump); the UID is optional
cargo run --example info -- dump.bin E0040108662F6FBC
```
