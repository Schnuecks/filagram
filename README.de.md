<p align="center">
  <img src="docs/assets/banner.png" alt="Filagram: liest und beschreibt den OpenPrintTag auf deiner Filamentspule und wiegt den Restbestand; die Daten bleiben auf der Spule" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/OpenPrintTag-NFC--V-FFB000?style=flat-square&labelColor=111315" alt="OpenPrintTag NFC-V">
  <img src="https://img.shields.io/badge/Waage-5%20kg-FFB000?style=flat-square&labelColor=111315" alt="Waage 5 kg">
  <img src="https://img.shields.io/badge/Spoolman-optional-FFB000?style=flat-square&labelColor=111315" alt="Spoolman optional">
  <img src="https://img.shields.io/badge/L%C3%B6ten-nein-FFB000?style=flat-square&labelColor=111315" alt="Kein Löten">
  <img src="https://img.shields.io/badge/Lizenz-AGPL--3.0-FFB000?style=flat-square&labelColor=111315" alt="AGPL-3.0">
</p>

# Filagram

[English](README.md) · Deutsch

Eine kleine Waage neben dem 3D-Drucker. Spule auflegen: Filagram liest den [OpenPrintTag](https://specs.openprinttag.org) (NFC-V), wiegt den Restbestand und schreibt das verbrauchte Gewicht direkt auf den Tag zurück.
Die Daten bleiben auf der Spule selbst, sodass jeder OpenPrintTag-Leser denselben Stand sieht – ohne Server, ohne Konto, ohne Cloud.
Wer [Spoolman](https://github.com/Donkie/Spoolman) nutzt, kann es optional anbinden.

<p align="center">
  <img src="docs/assets/modes.png" alt="01 Identify: liest und beschreibt OpenPrintTag-Tags. 02 Measure: 5-kg-Wägezelle mit 2-Punkt-Kalibrierung. 03 Keep: schreibt den Restbestand auf den Tag zurück, Spoolman optional." width="100%">
</p>

## Nachbauen

Vier steckbare M5Stack-Grove-Module, fünf supportfrei druckbare Gehäuseteile und vier Schrauben. Kein Löten nötig.

<p align="center">
  <img src="docs/assets/station-assembly.png" alt="Zusammengebaute Filagram-Station mit Wiegeplatte, Zentrierkegel, hinterer Konsole und AtomS3-Lite-Fenster" width="68%">
</p>

```text
1. TEILE BESORGEN ...... 4 M5Stack-Module + M3-Schrauben · ca. 30 € · siehe BOM.md
2. GEHÄUSE DRUCKEN ..... base, plate, cone, cover, cable_bridge · ohne Stützen · siehe PRINTING.md
3. ZUSAMMENBAUEN ....... Module einklipsen, 3 Grove-Kabel stecken, 4 Schrauben · siehe ASSEMBLY.md
4. IM BROWSER FLASHEN .. schnuecks.github.io/filagram → WLAN eintragen → http://filagram.local/
```

### 1. Teile

| Teil | SKU | Aufgabe |
|---|---|---|
| AtomS3 Lite | `C124` | Controller (ESP32-S3) |
| Mini Scales Unit | `U177` | 5-kg-Wägezelle (I²C) |
| NFC Universal Unit | `U216` | ST25R3916, liest ISO-15693- / NFC-V-Tags |
| Grove Hub 1→3 | `U006` | Verbindet die drei Module |

**[Alle vier Teile in den M5Stack-Warenkorb legen](https://shop.m5stack.com/cart/43743077957889:1,44304713744641:1,48592853205249:1,16804756291674:1)** (ca. 30 € zzgl. Versand) oder in **[BOM.md](BOM.md)** nachsehen für EU-Shops, exakte Schraubenmaße, Gummifüße und leicht verwechselbare Module.

### 2. Gedrucktes Gehäuse

Fertige STL-Dateien sowie das fertige Bambu-Studio-/OrcaSlicer-Projekt (`filagram-bambu-p2s.3mf`) gibt es im **[aktuellen Release](https://github.com/Schnuecks/filagram/releases/latest)**; für eigene Anpassungen liegen alle Teile parametrisch in [`hardware/station.scad`](hardware/station.scad).
Alle Teile drucken zu 100 % ohne Stützstruktur. Slicer-Einstellungen und das 15-Minuten-Teststück (`fit`) stehen in **[PRINTING.md](PRINTING.md)**.

### 3. Zusammenbau & Einrichtung

In **[ASSEMBLY.md](ASSEMBLY.md)** stehen der komplette Schritt-für-Schritt-Zusammenbau, die Kabelführung, das Flashen direkt im Browser über **[schnuecks.github.io/filagram](https://schnuecks.github.io/filagram/)**, die WLAN-Einrichtung (Improv Serial) und die einmalige 2-Punkt-Kalibrierung der Waage.

## Was Filagram kann

* **Wiegen und speichern:** Spule auflegen, und die Oberfläche unter `http://filagram.local/` zeigt Bruttogewicht, verbleibendes Filament und Füllstand. Ein Klick schreibt `consumed_weight` auf den Tag zurück (nur geänderte Blöcke, mit vollständigem Rücklese-Abgleich).
* **Eigene Spulen taggen:** Über ein Formular lassen sich leere ISO-15693-Tags vollständig nach OpenPrintTag beschreiben (Hersteller, Material, Typ, Farbe, Gewichte, Druck-/Betttemperatur, Dichte, Durchmesser) – mit gespeicherten Vorlagen und einer eingebauten Leerspulen-Tabelle aus SpoolmanDB. Eine leere Spule lässt sich auch direkt auf der Station abwiegen. Beim Ändern eines Tags mit demselben Filament wird nur überschrieben, was sich geändert hat; alle anderen Herstellerdaten bleiben erhalten.
* **Läuft komplett eigenständig:** Alles oben braucht nur die Station und einen Browser im selben lokalen Netz. Die Rust/WASM-Oberfläche (in DE, EN, ES, FR, IT und NL samt eingebetteter Schriften) kommt direkt vom ESP32-S3 und lädt nichts von externen Servern.
* **Browser-Setup & OTA-Updates über WLAN:** Flashen und WLAN-Einrichtung funktionieren direkt in Chrome, Edge oder Firefox (ab 151) ohne Entwicklungsumgebung. Spätere Updates lassen sich direkt auf der Einstellungsseite suchen und per Klick über WLAN installieren (nur auf Klick, kein Hintergrund-Polling) – oder offline per manuellem Upload (`filagram-app.bin`). Das Image landet im zweiten OTA-Slot, wird geprüft (Chip + SHA-256, Online-Updates auch per Signatur) und erst nach Druck auf die Taste am Gerät aktiviert. Nullpunkt, Kalibrierung und Einstellungen bleiben erhalten.

## Optional: Spoolman

Wer [Spoolman](https://github.com/Donkie/Spoolman) betreibt, trägt unter **Einstellungen → Spoolman (optional)** die Adresse ein (`http://` oder `https://` mit TLS 1.3, IP oder Hostname, optional mit Pfad). Dann:

* meldet Filagram jeden gelesenen Tag (`/tag/scan`) und verlinkt direkt auf die Spule,
* schickt beim Speichern das Bruttogewicht an die verknüpfte Spule (`/measure`),
* verknüpft im Tag-Formular eine gewählte Spule (`/spool/{id}/tag`) und füllt die Felder direkt aus Spoolman vor.

Bleibt das Feld leer, baut die Station überhaupt keine ausgehenden Verbindungen auf.

## Status-LED & Taste

Die RGB-LED und die Taste oben auf dem AtomS3 Lite bleiben durch das Fenster in der hinteren Abdeckung jederzeit sichtbar und erreichbar:

| LED-Status | Bedeutung |
|---|---|
| Dauerhaft rot | Waage nicht gefunden oder ohne Antwort – Kabel prüfen |
| Dauerhaft bernstein | Offline / wartet auf WLAN |
| Gedimmtes Cyan | Bereit im WLAN (kein Tag erkannt) |
| Dauerhaft grün | OpenPrintTag erkannt |
| Dauerhaft violett | Leerer oder fremder ISO-15693-Tag |
| Blinkend bernstein | Firmware-Update wird empfangen (langsam) oder wartet auf Bestätigung (schnell) |
| Blinkend blau | Wartet auf Tastendruck zum Freigeben von Updates ohne Bestätigung |
| 2–3× grünes Blinken | Schreiben, Nullpunkt, Kalibrierung oder Update erfolgreich |
| 3× rotes Blinken | Schreiben, Nullpunkt, Kalibrierung oder Update fehlgeschlagen |

Ein Druck auf die **Taste** setzt und speichert den Nullpunkt bei leerem Teller – oder bestätigt ein hochgeladenes WLAN-Firmware-Update, solange die Station auf Bestätigung wartet. Mit einer Spule mit Tag auf dem Teller oder bei unruhigem Gewicht bleibt der Nullpunkt, wie er ist.

## Entwicklung

```sh
cargo test
cargo xtask web
# Tag-Dump dekodieren (z. B. aus einem Proxmark 3: hf 15 dump); UID ist optional
cargo run --example info -- dump.bin E0040108662F6FBC
```

### Aufbau des Repositories

* `crates/openprinttag` – `no_std`-Decoder & -Encoder für OpenPrintTag (NFC-V, NDEF, CBOR, UUIDv5, `set_consumed_weight`, `encode_nfcv`); Feld- und Enum-Tabellen werden beim Build aus `spec/openprinttag` erzeugt.
* `crates/m5scales` – `no_std`-I²C-Treiber für die M5Stack Mini Scales Unit (`U177`).
* `crates/st25r3916` – `no_std`-I²C-Treiber für den ST25R3916-NFC-Leser (`U216`) im ISO-15693-Stream-Modus.
* `crates/espota` – `no_std`-Prüfung von ESP-IDF-OTA-Header, SHA-256 und Signatur.
* `crates/nau7802` – `no_std`-Treiber für den NAU7802-ADC.
* `firmware` – Dual-Core-Firmware für den ESP32-S3 (Core 0: Waage, NFC, Flash, LED; Core 1: Embassy-WLAN, mDNS, HTTP-Server, Spoolman-Client, Improv). Wegen der Xtensa-Toolchain außerhalb des Cargo-Workspace.
* `web` – Rust/WebAssembly-Weboberfläche, wird über `cargo xtask web` nach `firmware/web/` gebaut.
* `xtask` – Build-Helfer (`cargo xtask web`, `cargo xtask empty-spools`).
* `hardware` – Parametrisches OpenSCAD-Gehäuse (`station.scad`) und 3MF-Packer für Bambu Studio / OrcaSlicer (`make_3mf.py`).
* `install` – Browser-Installer auf Basis von ESP Web Tools (`index.html`, `manifest.json`, `split.sh`) und `sign.sh` für Online-Updates.
* `spec/openprinttag` – Eingebundene OpenPrintTag-Spezifikation und Testvektoren aus [prusa3d/OpenPrintTag](https://github.com/prusa3d/OpenPrintTag) (MIT).

## Rückmeldungen

Fehlerberichte und Ideen sind als [GitHub Issues](https://github.com/Schnuecks/filagram/issues) willkommen. Für Sicherheitslücken siehe [SECURITY.md](SECURITY.md).

## Lizenz

Copyright (C) 2026 Schnuecks

Filagram ist freie Software unter der [GNU Affero General Public License, Version 3](LICENSE) (AGPL-3.0). Du darfst sie nutzen, ändern und weitergeben. Wenn du eine geänderte Fassung weitergibst oder anderen über ein Netz bereitstellst, musst du den Quellcode deiner Fassung unter derselben Lizenz verfügbar machen. Die Software wird ohne Gewährleistung bereitgestellt.

Das Repository enthält die OpenPrintTag-Spezifikation und Testvektoren von [prusa3d/OpenPrintTag](https://github.com/prusa3d/OpenPrintTag) (MIT) sowie Teilmengen der Schriften [Chakra Petch](web/fonts/OFL-ChakraPetch.txt) und [Doto](web/fonts/OFL-Doto.txt) (SIL Open Font License 1.1). Die Weboberfläche der Station liefert Code und Schriften selbst aus und lädt nichts von fremden Servern.

Wenn dir Filagram hilft, kannst du mir auf [Ko-fi](https://ko-fi.com/schnuecks) einen Kaffee spendieren.
