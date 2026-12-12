# Bill of Materials

Everything plugs together with Grove cables. No soldering is needed.

Prices are rough estimates from December 2026 and change often.

## Quick order

* **M5Stack official store:** [put all four parts in the cart](https://shop.m5stack.com/cart/43743077957889:1,44304713744641:1,48592853205249:1,16804756291674:1) with one click. Ships from China: plan for shipping time and cost, and possibly import fees.
* **One EU shop for everything:** [TinyTronics](https://www.tinytronics.nl/) (NL) carries all four parts, see the links in the table below.

If a part is sold out, search for its SKU (for example `U216`) at the other shops in [Where to buy](#where-to-buy).

## Electronics

| Qty | Part | SKU | Approx. price | Do not confuse with |
|---|---|---|---|---|
| 1 | AtomS3 Lite (ESP32-S3 controller)<br>[M5Stack](https://shop.m5stack.com/products/atoms3-lite-esp32s3-dev-kit) · [TinyTronics](https://www.tinytronics.nl/en/development-boards/microcontroller-boards/with-wi-fi/m5stack-atom-s3-lite-esp32-s3-development-board) | `C124` | 8 – 20 € | **Atom Lite** (`C008`, older ESP32, does not run this firmware) and **AtomS3** with display (`C123`) |
| 1 | Mini Scales Unit (5 kg load cell + HX711, I²C)<br>[M5Stack](https://shop.m5stack.com/products/mini-scales-unit-hx711) · [TinyTronics](https://www.tinytronics.nl/en/sensors/weight-pressure-force/load-cells/m5stack-mini-scales-unit-5kg-hx711-i2c) | `U177` | 7 – 15 € | **Weight Unit** (HX711 board only, no load cell) and **Scales Unit 20 kg** |
| 1 | NFC Universal Unit (ST25R3916, ISO 15693)<br>[M5Stack](https://shop.m5stack.com/products/nfc-universal-unit-st25r3916) · [TinyTronics](https://www.tinytronics.nl/en/platforms-and-systems/m5stack/unit/m5stack-nfc-unit-st25r3916) | `U216` | 7 – 12 € | **RFID 2 Unit** (WS1850S) and other RFID units: they cannot read OpenPrintTag (ISO 15693) tags |
| 1 | 1 to 3 HUB Expansion Unit (Grove hub)<br>[M5Stack](https://shop.m5stack.com/products/mini-hub-module) · [TinyTronics](https://www.tinytronics.nl/en/cables-and-connectors/connectors/grove-compatible/m5stack-1-3-hub-unit) | `U006` | 3 – 5 € | **PaHUB** and **PbHUB** (not needed, the units have different I²C addresses) |

Each product page has photos. Compare them with the part in your cart if you are unsure.

The U177, U216 and U006 each come with a Grove cable. These three cables are all the station needs.

## Power

| Qty | Part | Notes |
|---|---|---|
| 1 | USB-C cable | To the AtomS3 Lite |
| 1 | USB power supply, 5 V | Any phone charger works |

## Fasteners and feet

| Qty | Part | Notes |
|---|---|---|
| 2 | ISO 7380 M3×10 button-head screw | Base floor to U177. Use M3×12 only if the station stands on rubber feet. |
| 2 (diagonal) or 4 | ISO 7380 M3×8 button-head screw | Weighing plate to U177 |
| 4 (or 6) | M3 hex nut | 4 are included with the U177 (enough for 2 base + 2 diagonal plate screws); add 2 extra if using all 4 plate screws |
| 4 | Self-adhesive rubber feet, Ø 10 mm or less | Optional, recommended. The base has 4 recesses for them. |

Any hardware store or online marketplace sells these. An **ISO 7380 M3 button-head screw assortment** is the easiest option: it contains M3×8, M3×10 and M3×12.

## Printed parts

Download the ready STL files from the [latest release](../../releases/latest). If you want to change the design, all parts are in [`hardware/station.scad`](hardware/station.scad).

Everything prints without supports. PETG is recommended, PLA works too. Do not use flexible filament (TPU) for parts that carry the spool. Slicer settings for each part are in [PRINTING.md](PRINTING.md).

| Part | Notes |
|---|---|
| `base` | Main housing, printed upright |
| `plate` | Weighing plate, printed upside down |
| `cone` | Centring cone, printed upside down |
| `cover` | Rear console cover, printed upside down |
| `cable_bridge` | Holds spare Grove cable |
| `fit` | Optional test piece to check fits on your printer first |

## Tags

OpenPrintTag NFC tags (ISO 15693 / NFC-V). Spools that already carry an OpenPrintTag work as they are. For other spools you can buy blank OpenPrintTag tags and write them from the station's web page.

## Where to buy

* [M5Stack official store](https://shop.m5stack.com/): cheapest parts, ships from China.
* EU resellers, for example [TinyTronics](https://www.tinytronics.nl/) (NL) and [BerryBase](https://www.berrybase.de/) (DE).
* Electronics distributors such as [DigiKey](https://www.digikey.com/), [Mouser](https://www.mouser.com/) and [RobotShop](https://www.robotshop.com/).
* Amazon and similar marketplaces: check that the seller offers the original M5Stack part.

**Rough total:** about 30 € for the electronics from the M5Stack store before shipping, or about 35 – 50 € from EU resellers. Add a few euros for screws, feet and filament.

Once you have the parts, continue with [PRINTING.md](PRINTING.md) and [ASSEMBLY.md](ASSEMBLY.md).
