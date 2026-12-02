# Printing the housing

All parts print without supports. The STL files are already in print orientation: download them from the
[latest release](../../releases/latest), or render them from [`hardware/station.scad`](hardware/station.scad).

## Material

**PETG** is recommended: it is tougher than PLA and does not creep under the constant load of a spool.
**PLA** works too. Do not use flexible filament (TPU) for parts that carry the spool.

## Base settings

These settings apply to every part unless the table below says otherwise. They are slicer-neutral; the names
follow OrcaSlicer, Bambu Studio and PrusaSlicer.

| Setting | Value |
|---|---|
| Nozzle | 0.4 mm |
| Layer height | 0.2 mm |
| Walls (perimeters) | 3 |
| Top / bottom layers | 4 / 4 |
| Infill | 15 % gyroid |
| Supports | none |
| Brim | none |

Use the temperatures and cooling of your filament profile.

## Per part

| Part | Qty | Orientation | Changes to the base settings | Why |
|---|---|---|---|---|
| `base` | 1 | upright, as it stands | 5 top / 5 bottom layers | Makes the floor above the recessed M3 screw heads solid |
| `plate` | 1 | upside down | Bottom surface pattern: Hilbert curve (optional) | The side on the build plate is the visible top of the plate |
| `cone` | 1 | upside down | 4 walls | The split pin has to flex without breaking |
| `cover` | 1 | upside down | – | |
| `cable_bridge` | 1 | flat | – | |
| `fit` | – | flat | – | Optional test piece, see below |

## Print the fit test first

The snap pins, the AtomS3 Lite pocket and the screw seats have tight clearances. Print `fit` first (about
15 minutes) and check that the Hub, the NFC unit and the AtomS3 Lite snap in and that an M3 screw seats.
Fits differ between printers and materials; PETG usually needs a little more clearance than PLA.
If a fit is too tight, adjust the clearances at the top of `station.scad` (`cradle_play`, `atom_play`, `u177_play`)
and render the parts again.

## Tips

* **PETG on smooth PEI** can stick too well and tear the surface. Use a textured sheet or a release agent such as glue stick.
* **Transparent PETG** looks good with Hilbert curve infill or Hilbert top and bottom surfaces, because the pattern shows through.
