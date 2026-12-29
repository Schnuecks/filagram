# Assembly & First Setup

Four plug-in M5Stack units, five printed parts, four screws and no soldering. All you need is a **2 mm hex key** (for ISO 7380 M3 button-head screws).

<p align="center">
  <img src="docs/assets/station-exploded.png" alt="Exploded view of Filagram: base housing, M5Stack units, cable bridge, rear cover, weighing plate and centring cone" width="85%">
</p>

## Before you start

Make sure you have everything from [BOM.md](BOM.md) and all printed parts from [PRINTING.md](PRINTING.md):

* **Electronics:** AtomS3 Lite (`C124`), Mini Scales Unit (`U177`), NFC Universal Unit (`U216`), Grove Hub 1→3 (`U006`), and the three Grove cables included with `U177`, `U216` and `U006`
* **Fasteners:** 2× ISO 7380 `M3×10` (`M3×12` only if you attach rubber feet), 2 (diagonal) or 4× ISO 7380 `M3×8`, and 4 M3 hex nuts (included with `U177`; add 2 more nuts if you want to use all 4 plate screws)
* **Printed parts:** `base`, `plate`, `cone`, `cover`, `cable_bridge` (and optionally the `fit` test piece)
* **Power:** USB-C cable and a 5 V USB power supply

## 1. Check clearances with `fit` (recommended)

If you printed the optional `fit` test piece, test all three fits before assembling the housing:

1. Snap the Grove Hub (`U006`) or NFC Unit (`U216`) onto the twin split-collet pins.
2. Snap the AtomS3 Lite (`C124`) into the square pocket under the latch clip.
3. Check that an ISO 7380 M3 screw drops cleanly into the recessed counterbore.

<p align="center">
  <img src="docs/assets/station-fit.png" alt="Fit test piece with LEGO snap-pin cradle, AtomS3 Lite snap pocket and M3 screw seat" width="70%">
</p>

## 2. Attach the rubber feet (optional)

If you use self-adhesive rubber feet (Ø 10 mm or less), stick them into the four round recesses on the underside of `base` now.

> **Screw length note:** Without rubber feet, use `M3×10` for the base screws so the heads stay recessed. `M3×12` screws only sit clear of the table when rubber feet are fitted.

## 3. Mount the Mini Scales Unit (`U177`) and insert its nuts

1. Place the `U177` into the central alignment collar of `base`:
   * The **higher end with the red Grove socket** faces the rear console and snaps onto the **two split-collet LEGO pins** inside the collar.
   * The **flat front ledge** (with the small button) sits over the two screw holes at the front of the collar.
   * The collar only has a Grove cutout at the rear, so the scale only fits one way.
2. Insert **2× ISO 7380 `M3×10`** (or `M3×12` with rubber feet) from underneath `base` through the flat ledge of the `U177` and secure them with 2 M3 nuts on top of the ledge. Tighten snugly without crushing the plastic.
3. With the housing upright and the `U177` bolted down, slide the remaining M3 hex nuts sideways into the captive nut slots of the **upper load block** (while there is still plenty of room on both sides before installing `U216` and `U006`):
   * With the 4 nuts included with the `U177`, insert **2 nuts diagonally** into the upper load block.
   * If you have 2 extra M3 nuts, you can populate all 4 slots of the upper load block.

## 4. Snap in the remaining modules

All three remaining M5Stack units click into place without screws:

1. **Grove Hub (`U006`):** Press it onto the twin snap-pins in the recessed right-hand cradle of `base`. The single **Grove input socket** faces the rear console (towards the AtomS3 Lite); the three vertical sockets face up.
2. **NFC Universal Unit (`U216`):** Press it onto the twin snap-pins on the raised left-hand pedestal. The **Grove socket** faces the rear console. This aligns the NFC antenna directly under the tag zone of the weighing plate.
3. **AtomS3 Lite (`C124`):** Press it into the rear-right console pocket with the **button/LED facing up** and the **USB-C (upper) and Grove (lower) ports facing left** into the open cable bay. The front cantilever latch clicks over the edge to lock it in.

## 5. Wire the Grove and USB-C cables

Use the three Grove cables included with `U177`, `U216` and `U006`:

1. **AtomS3 Lite → Hub (`U006`) input** (plug the lower Grove cable into the AtomS3 Lite *first*, before the USB-C cable above it, then connect it to the single horizontal socket on the rear edge of the Hub).
2. **Hub (`U006`) vertical outputs → `U177` (scale) and `U216` (NFC)**. It does not matter which two of the three Hub outputs you use—both units share the I²C bus on different addresses.
3. **Tuck away slack:** Lay excess Grove cable flat in the open space between the scale and the rear console, then snap **`cable_bridge`** onto the two low retaining posts.
4. **USB-C cable:** Plug your USB-C cable into the upper port of the AtomS3 Lite and sweep it gently around the rear guide posts out through the rectangular slot in the back wall.

> **Important for accurate weighing:** Make sure no Grove cable loops upwards where it could touch the underside of the weighing plate.

## 6. Fit the rear cover (`cover`)

Press `cover` straight down onto the rear console until its outer skirt sits flush against the rim of `base`:

* The inner collet sleeve grips the rear guide post automatically.
* The rear tab closes the top of the USB-C cutout around the cable.
* The AtomS3 Lite button and RGB LED remain directly accessible through the cutout window.

## 7. Mount the weighing plate (`plate`) and centring cone (`cone`)

<p align="center">
  <img src="docs/assets/station-section-x.png" alt="Cross-section through the station showing the NFC unit on the left, the load cell and weighing plate in the centre, and the Grove Hub on the right" width="80%">
</p>

1. Set **`plate`** onto the upper load block of the `U177`.
   * **Orientation matters:** Align the **subtle circular groove** on top of the plate to the **left**, directly above the NFC unit (`U216`).
2. Fasten the plate from above with **2 (diagonal) or 4× ISO 7380 `M3×8`** screws into the captive nuts you placed in step 3.
   * **Do not use `M3×10` here:** longer screws can reach into the air gap of the `U177` and press against the load beam, which prevents accurate weighing.
3. Check that the plate floats freely all the way around with a uniform gap to the housing rim and rear cover, and that nothing rubs underneath when you gently press on the plate.
4. Press **`cone`** into the centre bore of the plate. Its split-collet pin snaps in place, hides the plate screws and centres standard 52 mm spool hubs over the antenna.

## 8. Flash firmware and connect to Wi-Fi

1. Connect the station's USB-C cable to a computer.
2. Open the browser installer at **[schnuecks.github.io/filagram](https://schnuecks.github.io/filagram/)** in Chrome, Edge, or Firefox (version 151 or newer).
3. Click **Install** and pick the station's serial port (usually shown as *USB JTAG/serial debug unit*).
4. Once flashing finishes, enter your Wi-Fi network name and password in the prompt (Improv Serial).
5. The installer shows a link to open the station's web page—or open **`http://filagram.local/`** in any browser on the same network.

From now on, unplug the station from your computer and power it from any 5 V USB power supply next to your printer.

## 9. Tare and calibrate the scale

Do this once after assembly on a flat, rigid surface:

1. **Set zero (tare):** Make sure the weighing plate is empty, then click **Set zero** on the web page (or press the button on top of the AtomS3 Lite). The LED flashes green three times and the zero point is saved to flash.
2. **2-point calibration:** Open **Settings → Scale calibration**, place a known reference weight between **50 g and 5000 g** (for example a 1 kg calibration weight or a spool weighed on an accurate kitchen scale) steadily on the plate, enter its weight in grams and click **Calibrate**.
3. **Optional Spoolman link:** If you run [Spoolman](https://github.com/Donkie/Spoolman), open **Settings → Spoolman (optional)**, enter your Spoolman URL (`http://` or `https://`, IP or hostname) and click **Save**. Leave it blank to use Filagram completely standalone.

## Status LED & button reference

The RGB LED inside the AtomS3 Lite is visible through the window in the rear cover even with a 200 mm spool on the plate:

| LED state | Meaning |
|---|---|
| Steady red | Scale not found or not answering—check the Grove cable to the `U177` |
| Steady amber | Offline / waiting for Wi-Fi |
| Dim cyan | Ready and connected to Wi-Fi (no tag on plate) |
| Steady green | OpenPrintTag detected |
| Steady violet | Blank or non-OpenPrintTag ISO 15693 tag detected |
| Blinking amber | Firmware update receiving (slow) or waiting for button confirmation (fast) |
| Blinking blue | Waiting for button press to allow unattended firmware updates |
| 2–3× green flash | Action succeeded (tag written, zero stored, calibration saved, or update confirmed) |
| 3× red flash | Action failed (tag moved, write error, unsteady weight, or failed update) |

**AtomS3 Lite button:**
* During normal operation, pressing the button sets and stores the zero point. The plate must be empty: with a tagged spool on it or an unsteady weight the LED flashes red and the zero point stays as it is.
* While a firmware update uploaded via the web UI is waiting for confirmation (or when unlocking unattended updates), pressing the button confirms that action instead of taring.
