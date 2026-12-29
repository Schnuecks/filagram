<p align="center">
  <img src="docs/assets/banner.png" alt="Filagram: reads and writes the OpenPrintTag on your filament and weighs what is left; the data stays on the spool" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/OpenPrintTag-NFC--V-FFB000?style=flat-square&labelColor=111315" alt="OpenPrintTag NFC-V">
  <img src="https://img.shields.io/badge/scale-5%20kg-FFB000?style=flat-square&labelColor=111315" alt="Scale 5 kg">
  <img src="https://img.shields.io/badge/Spoolman-optional-FFB000?style=flat-square&labelColor=111315" alt="Spoolman optional">
  <img src="https://img.shields.io/badge/soldering-none-FFB000?style=flat-square&labelColor=111315" alt="No soldering">
  <img src="https://img.shields.io/badge/license-AGPL--3.0-FFB000?style=flat-square&labelColor=111315" alt="AGPL-3.0">
</p>

# Filagram

English · [Deutsch](README.de.md)

A smart scale next to your 3D printer. Place a spool on it: Filagram reads its [OpenPrintTag](https://specs.openprinttag.org) NFC-V tag, weighs how much filament is left, and writes the updated amount straight back to the tag.
The data stays on the spool itself, so any OpenPrintTag reader sees the same number—no server, no account, no cloud.
If you run [Spoolman](https://github.com/Donkie/Spoolman), you can connect it optionally.

<p align="center">
  <img src="docs/assets/modes.png" alt="01 Identify: reads and writes OpenPrintTag tags. 02 Measure: 5 kg load cell with 2-point calibration. 03 Keep: writes what is left back to the tag, Spoolman optional." width="100%">
</p>

## Build your own

Four plug-in M5Stack Grove modules, five support-free printed parts and four screws. No soldering required.

<p align="center">
  <img src="docs/assets/station-assembly.png" alt="Assembled Filagram station showing the weighing plate, centring cone, rear console and AtomS3 Lite window" width="68%">
</p>

```text
1. GET PARTS ........... 4 M5Stack units + M3 screws · ~30 € · see BOM.md
2. PRINT HOUSING ....... base, plate, cone, cover, cable_bridge · no supports · see PRINTING.md
3. ASSEMBLE ............ snap in modules, plug 3 Grove cables, 4 screws · see ASSEMBLY.md
4. FLASH VIA BROWSER ... schnuecks.github.io/filagram → enter Wi-Fi → http://filagram.local/
```

### 1. Parts

| Part | SKU | Role |
|---|---|---|
| AtomS3 Lite | `C124` | Controller (ESP32-S3) |
| Mini Scales Unit | `U177` | 5 kg load cell (I²C) |
| NFC Universal Unit | `U216` | ST25R3916, reads ISO 15693 / NFC-V tags |
| Grove Hub 1→3 | `U006` | Connects the three units |

**[Add all four to the M5Stack cart](https://shop.m5stack.com/cart/43743077957889:1,44304713744641:1,48592853205249:1,16804756291674:1)** (about 30 € before shipping) or check **[BOM.md](BOM.md)** for EU resellers, exact screw sizes, rubber feet, and similar-looking modules to avoid.

### 2. Printed housing

Download ready-to-print STL files or the ready-to-slice Bambu Studio / OrcaSlicer project (`filagram-bambu-p2s.3mf`) from the **[latest release](https://github.com/Schnuecks/filagram/releases/latest)**, or customise [`hardware/station.scad`](hardware/station.scad) in OpenSCAD.
Every part prints 100 % support-free; slicer settings and the 15-minute `fit` test piece are in **[PRINTING.md](PRINTING.md)**.

### 3. Assembly & first setup

Follow **[ASSEMBLY.md](ASSEMBLY.md)** for the step-by-step build, cable routing, browser flashing via **[schnuecks.github.io/filagram](https://schnuecks.github.io/filagram/)**, Wi-Fi setup (Improv Serial), and the one-time 2-point scale calibration.

## What it does

* **Weigh and keep:** Place a tagged spool on the plate and the web UI at `http://filagram.local/` shows gross weight, remaining filament and fill bar. One click writes the updated `consumed_weight` back to the tag (delta-only block write with full read-back verification).
* **Tag your own spools:** Write complete OpenPrintTag records (brand, material, type, colour, weights, print/bed temperatures, density, diameter) onto blank ISO 15693 tags, with saved browser templates and a built-in table of empty spool weights from SpoolmanDB—or weigh the empty spool right on the station. Changing a tag of the same filament touches only what you changed; everything else a vendor stored on it stays.
* **Works completely standalone:** Everything above needs only the station and a browser on the same local network. The Rust/WASM web interface (available in DE, EN, ES, FR, IT and NL, with embedded fonts) is served directly from the ESP32-S3 with no external requests.
* **Browser setup & Wi-Fi OTA updates:** Flash and configure Wi-Fi from Chrome, Edge or Firefox (151+) without installing toolchains. Later updates can be checked and installed directly over Wi-Fi from the station's settings page (on click only—no background polling), or uploaded manually from a release (`filagram-app.bin`). The image streams into the inactive OTA slot, is verified (chip + SHA-256, online updates also by their signature) and only activates after you press the physical button on the station. Updates preserve zero point, calibration and settings.

## Optional: Spoolman

If you run [Spoolman](https://github.com/Donkie/Spoolman), enter its URL in **Settings → Spoolman (optional)** (`http://` or `https://` with TLS 1.3, IP address or hostname, optional sub-path). Filagram then:

* Reports scanned tags (`/tag/scan`) and shows a direct link to the spool.
* Sends the gross weight (`/measure`) to the linked spool whenever you save.
* Lets you pick or enter a Spoolman spool in the tag writer to link the tag (`/spool/{id}/tag`) and pre-fill the tag fields from Spoolman.

Leave the Spoolman address empty and the station makes no outbound network requests at all.

## Status LED & button

The RGB LED and button on top of the AtomS3 Lite stay visible and accessible through the rear cover window:

| LED state | Meaning |
|---|---|
| Steady red | Scale not found or not answering—check its cable |
| Steady amber | Offline / waiting for Wi-Fi |
| Dim cyan | Ready in Wi-Fi (no tag detected) |
| Steady green | OpenPrintTag on the scale |
| Steady violet | Blank or non-OpenPrintTag ISO 15693 tag |
| Blinking amber | Firmware update receiving (slow) or waiting for button confirmation (fast) |
| Blinking blue | Waiting for button press to allow unattended firmware updates |
| 2–3× green flash | Write, tare, calibration or update succeeded |
| 3× red flash | Write, tare, calibration or update failed |

Pressing the **button** sets and stores the zero point (tare) with an empty plate—or confirms a pending Wi-Fi firmware update while the station is waiting for confirmation. With a tagged spool on the plate or an unsteady weight the zero point stays as it is.

## Development

```sh
cargo test
cargo xtask web
# Decode a raw ISO 15693 tag dump (e.g. from a Proxmark 3: hf 15 dump); UID is optional
cargo run --example info -- dump.bin E0040108662F6FBC
```

### Repository layout

* `crates/openprinttag` – `no_std` OpenPrintTag decoder & encoder (NFC-V, NDEF, CBOR, UUIDv5, `set_consumed_weight`, `encode_nfcv`); field and enum tables generated from `spec/openprinttag` at build time.
* `crates/m5scales` – `no_std` I²C driver for the M5Stack Mini Scales Unit (`U177`).
* `crates/st25r3916` – `no_std` I²C driver for the ST25R3916 NFC reader (`U216`) in ISO 15693 stream mode.
* `crates/espota` – `no_std` ESP-IDF OTA image header, SHA-256 & signature verifier.
* `crates/nau7802` – `no_std` driver for the NAU7802 load cell ADC.
* `firmware` – Dual-core ESP32-S3 firmware (Core 0: scale, NFC, flash, LED; Core 1: Embassy Wi-Fi, mDNS, HTTP server, Spoolman client, Improv). Excluded from the workspace because it builds with the Xtensa toolchain.
* `web` – Rust/WebAssembly live web UI, built into `firmware/web/` by `cargo xtask web`.
* `xtask` – Build helpers (`cargo xtask web`, `cargo xtask empty-spools`).
* `hardware` – Parametric OpenSCAD housing (`station.scad`) and Bambu Studio / OrcaSlicer 3MF packager (`make_3mf.py`).
* `install` – ESP Web Tools browser installer (`index.html`, `manifest.json`, `split.sh`) and `sign.sh` for online updates.
* `spec/openprinttag` – Vendored OpenPrintTag specification YAML and test vectors from [prusa3d/OpenPrintTag](https://github.com/prusa3d/OpenPrintTag) (MIT).

## Feedback

Bug reports and ideas are welcome as [GitHub issues](https://github.com/Schnuecks/filagram/issues). For security issues, see [SECURITY.md](SECURITY.md).

## License

Copyright (C) 2026 Schnuecks

Filagram is free software under the [GNU Affero General Public License, version 3](LICENSE) (AGPL-3.0). You may use, modify and share it. If you distribute a modified version or offer it to others over a network, you must make the source code of your version available to them under the same license. The program is provided without any warranty.

The repository includes the OpenPrintTag specification and test vectors from [prusa3d/OpenPrintTag](https://github.com/prusa3d/OpenPrintTag) (MIT) and subsets of the [Chakra Petch](web/fonts/OFL-ChakraPetch.txt) and [Doto](web/fonts/OFL-Doto.txt) fonts (SIL Open Font License 1.1). The station's web UI embeds its fonts and code directly and loads nothing from third-party servers.

If Filagram is useful to you, you can [buy me a coffee on Ko-fi](https://ko-fi.com/schnuecks).
