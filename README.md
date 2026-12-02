# Spoolstation

A station next to the 3D printer that reads and writes [OpenPrintTag](https://specs.openprinttag.org)
NFC-V tags on filament spools, weighs the spool, calculates remaining filament and keeps
[Spoolman](https://github.com/Donkie/Spoolman) up to date — or works completely standalone.

## Hardware (zero-solder M5Stack Grove setup)

* **Controller:** M5Stack AtomS3 Lite (`C124`, ESP32-S3FN8)
* **Scale:** M5Stack Unit Mini Scales (`U177`, 5 kg load cell + HX711 over I²C)
* **NFC-V reader:** M5Stack Unit NFC (`U216`, ST25R3916 over I²C, ISO 15693)
* **Bus splitter:** M5Stack Grove Hub (`U006`, 1-to-3) + 3 Grove cables
* **Fasteners:** 2× `ISO 7380 M3×10` (base, `M3×12` with rubber feet) + 2× `ISO 7380 M3×8` (plate) button-head screws and the 4 M3 hex nuts included with the U177

The full shopping list with links, rough prices and shops is in [BOM.md](BOM.md).

All printable parts live in `hardware/station.scad` (`base`, `plate`, `cone`, `cover`, `cable_bridge`, and the quick `fit` test piece) and print 100 % support-free.

## Features

* **Browser setup & updates:** Flash and configure Wi-Fi straight from a browser via ESP Web Tools + Improv Serial (`install/`). Updates preserve the `nvs` partition (zero point, calibration and settings).
* **Reachable via mDNS:** Announces `http://spoolstation.local/` in addition to its DHCP address.
* **Web UI in Rust/WASM:** Gzip-compressed and ETag-cached live UI served directly from the ESP32-S3:
  * Live weight, tare and persistent **2-point scale calibration** stored in flash.
  * Remaining filament calculation using the tag's `empty_container_weight` or the embedded SpoolmanDB empty-spool fallback table.
  * Delta-only `consumed_weight` writes with full read-back verification, plus a full OpenPrintTag writer form (with `write_protection` check).
  * Optional **Spoolman** integration (IPv4 or hostname via DNS): automatic tag scan reporting, gross weight updates (`/measure`) and filling the tag writer form from linked Spoolman spools.
* **Status RGB LED:** Ambient status feedback on the AtomS3 Lite (amber offline, dim cyan ready, green OpenPrintTag, violet non-OPT tag, green/red flash on write/tare/calibration).

## Repository Layout

* `crates/openprinttag` – `no_std` OpenPrintTag decoder & encoder (NFC-V, NDEF, CBOR, UUIDv5, `set_consumed_weight`, `encode_nfcv`); field and enum tables generated from `spec/openprinttag` at build time.
* `crates/m5scales` – `no_std` I²C driver for the M5Stack Unit Mini Scales (`U177`).
* `crates/st25r3916` – `no_std` I²C driver for the ST25R3916 NFC reader (`U216`) in ISO 15693 stream mode.
* `crates/nau7802` – `no_std` driver for the NAU7802 load cell ADC (from an earlier prototype).
* `firmware` – Dual-core ESP32-S3 firmware (Core 0: scale, NFC, flash, LED; Core 1: Embassy Wi-Fi, mDNS, HTTP server, Spoolman client, Improv). Excluded from the workspace because it uses the Xtensa toolchain.
* `web` – Rust/WebAssembly live web UI, compiled into `firmware/web/` by `cargo xtask web`.
* `xtask` – Build helpers (`cargo xtask web`, `cargo xtask empty-spools`).
* `hardware/station.scad` – Parametric OpenSCAD housing for the M5Stack hardware.
* `install` – ESP Web Tools browser installer (`index.html`, `manifest.json`, `split.sh`).
* `spec/openprinttag` – Vendored OpenPrintTag specification YAML and test vectors from [prusa3d/OpenPrintTag](https://github.com/prusa3d/OpenPrintTag) (MIT).

## Development

```sh
cargo test
cargo xtask web
# Decode a tag dump (e.g. from a Proxmark 3: hf 15 dump); the UID is optional
cargo run --example info -- dump.bin E0040108662F6FBC
```
