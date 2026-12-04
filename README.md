<p align="center">
  <img src="docs/assets/banner.png" alt="Filagram: reads and writes the OpenPrintTag on your filament and weighs what is left; the data stays on the spool" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/OpenPrintTag-NFC--V-FFB000?style=flat-square&labelColor=111315" alt="OpenPrintTag NFC-V">
  <img src="https://img.shields.io/badge/scale-5%20kg-FFB000?style=flat-square&labelColor=111315" alt="Scale 5 kg">
  <img src="https://img.shields.io/badge/Spoolman-optional-FFB000?style=flat-square&labelColor=111315" alt="Spoolman optional">
  <img src="https://img.shields.io/badge/soldering-none-FFB000?style=flat-square&labelColor=111315" alt="No soldering">
</p>

# Filagram

A station next to the 3D printer. Put a spool on it: it reads the
[OpenPrintTag](https://specs.openprinttag.org) NFC-V tag, weighs the spool and writes what is left back to the tag.
The data lives on the spool itself, so every OpenPrintTag reader can use it: no server, no account, no cloud.
[Spoolman](https://github.com/Donkie/Spoolman) can be connected if you use it.

<img src="docs/assets/modes.png" alt="01 Identify: reads and writes OpenPrintTag tags. 02 Measure: 5 kg load cell with 2-point calibration. 03 Keep: writes what is left back to the tag, Spoolman optional." width="100%">

## Build one

Four plug-in M5Stack units, a printed housing and four screws. No soldering.

| Part | SKU | Role |
|---|---|---|
| AtomS3 Lite | `C124` | Controller (ESP32-S3) |
| Mini Scales Unit | `U177` | 5 kg load cell + HX711 |
| NFC Universal Unit | `U216` | ST25R3916, reads ISO 15693 tags |
| Grove Hub 1→3 | `U006` | Connects the three units |

**[Put all four in the M5Stack cart](https://shop.m5stack.com/cart/43743077957889:1,44304713744641:1,48592853205249:1,16804756291674:1)** (about 30 €) or see **[BOM.md](BOM.md)** for EU shops, screws, rubber feet and parts that are easy to confuse.

Screws: 2× `ISO 7380 M3×10` for the base (`M3×12` with rubber feet) and 2× `ISO 7380 M3×8` for the plate. The 4 M3 nuts come with the U177.

All printable parts live in `hardware/station.scad` (`base`, `plate`, `cone`, `cover`, `cable_bridge`, and the quick `fit` test piece) and print 100 % support-free. Releases include ready STL files; [PRINTING.md](PRINTING.md) has the slicer settings for each part.

## Set up

```text
> PRINT HOUSING ........ base, plate, cone, cover · PLA or PETG · no supports
> CONNECT GROVE ........ Atom → Hub → scale + NFC · 4 screws
> FLASH VIA BROWSER .... install page, then enter your Wi-Fi
> FILAGRAM.LOCAL ....... READY
```

## What it does

* **Weigh and keep:** Put a spool on the plate and the page shows the filament left. One press writes it to the tag, so the next printer, the next station or your phone reads the same number.
* **Tag your own spools:** A form writes complete OpenPrintTag tags (maker, material, colour, weights, temperatures) to blank ISO 15693 tags, with saved templates and a built-in table of empty spool weights from SpoolmanDB. The empty spool can also be weighed on the station.
* **Works on its own:** Everything above needs nothing but the station and a browser in the same network.

## Optional: Spoolman

If you run [Spoolman](https://github.com/Donkie/Spoolman), enter its address in the station's settings (HTTP or HTTPS, IP or hostname). The station then reports every tag it reads and sends the weight to the linked spool when you save it. To link a tag, enter the spool's number in the tag form: the station links the tag in Spoolman and fills the form from that spool, ready to write. Leave the address empty and the station never contacts Spoolman.

## Features

* **Browser setup & updates:** Flash and configure Wi-Fi straight from a browser via ESP Web Tools + Improv Serial (`install/`). Updates preserve the `nvs` partition (zero point, calibration and settings).
* **Updates over Wi-Fi:** Upload `filagram-app.bin` from a release on the station's web page. It goes into the second app slot, is checked (chip, SHA-256) and only then switched to; a failed upload leaves the running firmware in place. By default the station waits for a press of its button before it switches, so nobody else on the network can replace the firmware; turning that off needs the button as well. Stations flashed before this feature need one more update over USB to get the two app slots.
* **Reachable via mDNS:** Announces `http://filagram.local/` in addition to its DHCP address.
* **Web UI in Rust/WASM:** Gzip-compressed and ETag-cached live UI served directly from the ESP32-S3:
  * Live weight, tare and persistent **2-point scale calibration** stored in flash.
  * Remaining filament calculation using the tag's `empty_container_weight` or the embedded SpoolmanDB empty-spool fallback table.
  * Delta-only `consumed_weight` writes with full read-back verification, plus a full OpenPrintTag writer form (with `write_protection` check).
  * Optional **Spoolman** client (IPv4 or hostname via DNS, HTTP or TLS 1.3): tag scans (`/tag/scan`), gross weight updates (`/measure`) and tag linking (`/spool/{id}/tag`).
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
