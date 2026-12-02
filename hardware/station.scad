// Spoolstation Housing — single, mechanically solid design for the M5Stack Grove hardware.
//
// Hardware:
//   - M5Stack Unit Mini Scales (U177): 40 x 24 x 18 mm, bolted with M3 screws + included M3 nuts
//   - M5Stack Unit NFC (U216, ST25R3916): 48 x 24 x 8 mm, antenna centre 16.8 mm from -Y end,
//     2 x Ø 4.8 mm LEGO holes at ±8 mm from X centre, 12 mm from +Y Grove end
//   - M5Stack Grove Hub (U006): 32 x 24 x 8 mm body (~11 mm at vertical sockets),
//     2 x Ø 4.8 mm LEGO holes at ±8 mm from width centre, 12 mm from Grove input end
//   - M5Stack AtomS3 Lite (C124): 24 x 24 x 9.5 mm (USB-C above Grove on one edge, button on top)
//
// Fasteners (ISO 7380 button-head M3):
//   - 2 x M3x10 (M3x12 only with rubber feet) for the base floor -> U177 flat -Y ledge (+ 2 integrated LEGO snap-pins on the high +Y Grove end!)
//   - 2 (diagonal) or 4 x M3x8 for the weighing plate -> U177 load block's middle captive M3 nut slots (±8, ±4 mm)
//   - 4 to 6 x M3 hex nuts (4 included with U177 cover 2 base + 2 diagonal plate screws; add 2 extra for all 4 plate screws)
//
// Design principles:
//   1. Zero-play bolted load path: U177 sits in a snug alignment collar and bolts cleanly at +Y (base)
//      and all 4 corners (plate) with zero nut collision in the 4 mm air gap.
//   2. Hidden, tidy wiring: Hub U006 sits flat inside the round base under the weighing plate with 6 mm
//      vertical clearance above plugged-in Grove connectors; all Grove cables stay hidden inside, leaving
//      the rear console completely clear for AtomS3 Lite's USB-C and Grove cable sweep.
//   3. Positive mechanical retention: Hub and NFC lock onto twin Ø 4.8 mm split-collet LEGO snap-pins
//      plus snug 4-sided cradles; AtomS3 Lite snaps into a 4-sided pocket with an over-the-top latch clip.
//   4. 100% support-free printing for every part.
//
// Parts:
//   part = "assembly"       full station with M5Stack stand-ins, connectors and 200 mm spool ghost
//   part = "exploded"       assembly pulled apart vertically
//   part = "section_x"      cut along Y = 0 (scale + NFC + Hub + plate + cone)
//   part = "section_y"      cut along X = 0 (scale + rear console + plate + cone)
//   part = "section_atom"   cut along Atom centre (AtomS3 Lite + USB-C/Grove exit + 200 mm spool)
//   part = "base"           main housing, printed upright as it stands
//   part = "plate"          weighing plate, printed upside down
//   part = "cone"           centring cone with split-collet pin, printed upside down
//   part = "cable_bridge"   snap-in floor retainer for excess Grove cable slack
//   part = "cover"          drop-in rear console cover with direct AtomS3 Lite access window (printed upside down)
//   part = "fit"            quick ~15 min test print: LEGO-pin mount (Hub/NFC), Atom snap pocket, M3 seat

part = "assembly";
show_spool = true;          // show 200 mm spool ghost in assembly / section views

// ---------- M5Stack dimensions (verified on physical hardware)

u177_w = 24.0;
u177_len = 40.0;            // base block; red Grove socket at +Y (high/double) end, flat ledge + button at -Y end
u177_base_h = 8.0;
u177_air = 4.0;             // gap between base block and load block
u177_load_len = 32.0;       // load block, flush with +Y (Grove) end of base block (y = 8..40 from -Y end!)
u177_load_h = 6.0;
// Base block: 2 x M3x10 screws (M3x12 only with rubber feet) at open flat -Y ledge (y = 4) + 2 x LEGO snap-pins at high +Y Grove end (y = 36)
u177_base_holes = [[-8, 4], [8, 4]];
u177_base_pins = [[-8, 36], [8, 36]];
// Load block (y = 8..40, centre y = 24): 4 official middle M3 holes with built-in side-loading hex nut pockets!
u177_load_holes = [[-8, 20], [8, 20], [-8, 28], [8, 28]];

nfc_size = [24.0, 48.0, 8.0];
nfc_antenna_y = 16.8;       // antenna centre from -Y end

// Hub U006: 24 mm along X, 32 mm along Y, 8 mm body (3 vertical sockets stick up ~3 mm more); Grove input at +Y
hub_size = [24.0, 32.0, 8.0];
hub_socket_extra_h = 3.0;

// M5Stack standard LEGO hole grid (both Hub U006 & Unit NFC U216): ±8 mm across 24 mm width, 12 mm from Grove end
lego_hole_pitch = 16.0;
lego_from_grove = 12.0;
lego_pin_d = 4.76;          // shaft diameter for Ø 4.85 mm LEGO hole
lego_bead_d = 4.94;         // subtle retention bead (+0.09 mm radial) flexing via 1.3 mm split slot

atom_size = [24.0, 24.0, 9.5];  // USB-C (upper) and Grove (lower) on -X edge (facing inward into open rear bay!)

// ---------- core geometry & clearances

floor_t = 4.2;              // rigid base floor; holds recessed ISO 7380 heads (2.2 mm) + 2.0 mm clamping web
wall_t = 2.4;
base_d = 156.0;             // smaller than plate (170) -> clean 7 mm overhang, zero edge rubbing

plate_d = 170.0;            // compact for 180+ mm beds, stably carries 200 mm spools
plate_t = 3.5;              // stiff disc
plate_boss_h = 6.5;         // raises plate to Z = 28.7 mm so Hub + vertical Grove plugs hide cleanly underneath!
tag_r = 42.0;               // OpenPrintTag radius (52 mm hole -> 26 + 16 mm)
tag_skin = 1.6;             // thin window over NFC antenna

// Vertical stack
u177_y0 = -(u177_len - u177_load_len / 2);       // -24 -> load block (y = 8..40) centred at (0, 0), flat ledge at -Y!
load_bottom = floor_t + u177_base_h + u177_air;  // 16.2
load_top = load_bottom + u177_load_h;            // 22.2
plate_z = load_top + plate_boss_h;               // 28.7 (underside of plate)
plate_top = plate_z + plate_t;                   // 32.2 (top surface of plate)
base_h = plate_z - 4.5;                          // 24.2 (4.5 mm clear air gap below plate!)

// Safety clearances
overload_gap = 2.5;         // overload stops sit 2.5 mm below plate (never hit during weighing)
nfc_gap = 3.0;              // air gap between NFC top and plate underside (total to spool: 6.5 mm)
nfc_top = plate_z - nfc_gap;                     // 25.7
nfc_ped_h = nfc_top - nfc_size[2];               // 17.7
nfc_y0 = -nfc_antenna_y;                         // -16.8 -> antenna centred at (-42, 0)

// Hub U006: flat inside circular base on right side (recessed floor Z = 2.2 mm -> 26.5 mm below plate!)
// 24 mm along X (X = 30..54), 32 mm along Y (Y = -14..+18), Grove input at +Y facing Atom!
hub_floor_z = 2.2;
hub_pos = [30.0, -14.0];

// Sleek rear console for AtomS3 Lite + spacious open cable channel (Hub is now hidden inside!)
console_w = 92.0;           // X = -46 .. +46
console_y_back = 131.5;     // overall footprint 156 x 209.5 mm; fuses Atom +Y wall cleanly into rear wall
console_r = 12.0;           // rear corner radius

// AtomS3 Lite: outside 200 mm spool (R > 103.7 mm), top flush with console rim (Z = 24.2 mm),
// ports facing -X into a wide 55 mm empty bay so USB-C sweeps gently out the rear and Grove runs to Hub!
atom_pos = [12.0, 103.0];   // X = +12..+36, Y = 103..127
atom_ped_h = base_h - atom_size[2];              // 14.7

// Proven printer fits (from user's physical fit prints)
cradle_play = 0.08;         // snug 4-sided rim around LEGO-pinned Hub & NFC
atom_play = 0.00;           // zero-play pocket for AtomS3 Lite (matches user's printer calibration)
u177_play = 0.08;           // snug base alignment collar around U177 (prevents twist around the 2 +Y screws)

// Fasteners (ISO 7380 M3 button head: head Ø max 5.7 mm, height max 1.65 mm)
m3_hole_d = 3.4;
m3_head_d = 6.4;            // 5.7 mm max head + 0.7 mm clearance
m3_cb_base = 2.4;           // base counterbore depth; M3x10 holds, M3x12 sticks out below and needs rubber feet
m3_cb_plate = 5.5;          // plate counterbore inside 10.0 mm stack -> 4.5 mm web (M3x8 engages side nut, clears beam!)
bridge_step = 0.25;         // per-step height for support-free stepped counterbore bridge

// Centring cone (Ø 8 mm split-collet pin leaves 1.64 mm solid wall to all 4 middle M3 plate screws!)
cone_pin_d = 8.0;
cone_hole_d = 8.2;
cone_pin_h = 6.0;           // sits cleanly in the 10.0 mm plate centre bore

foot_d = 10.5;
foot_depth = 1.0;

e = 0.01;
$fn = 96;

// ---------- helpers

// Support-free stepped counterbore for ISO 7380 M3 button-head screws.
module m3_iso7380_cut(total_h, cb_depth, from_bottom = false) {
    module cut_up() {
        translate([0, 0, -e]) cylinder(d = m3_head_d, h = cb_depth + e, $fn = 36);
        translate([-m3_head_d / 2, -m3_hole_d / 2, cb_depth - e])
            cube([m3_head_d, m3_hole_d, bridge_step + 2 * e]);
        translate([-m3_hole_d / 2, -m3_hole_d / 2, cb_depth + bridge_step - e])
            cube([m3_hole_d, m3_hole_d, bridge_step + 2 * e]);
        translate([0, 0, -e]) cylinder(d = m3_hole_d, h = total_h + 2 * e, $fn = 36);
    }
    if (from_bottom) {
        cut_up();
    } else {
        translate([0, 0, total_h]) mirror([0, 0, 1]) cut_up();
    }
}

// Vertical split-collet LEGO snap-pin anchored at z = 0, rising into an M5Stack Ø 4.85 mm LEGO hole.
// 100% support-free; the two D-shaped halves flex cleanly and lock the module in X, Y and Z!
module lego_snap_pin(h = 8.4) {
    difference() {
        union() {
            // Solid root fillet for strength
            cylinder(d1 = lego_pin_d + 0.8, d2 = lego_pin_d, h = 0.8, $fn = 36);
            // Main shaft
            cylinder(d = lego_pin_d, h = h - 1.0, $fn = 36);
            // Gentle retention bead near upper half (flexes inward via split slot)
            translate([0, 0, h - 3.0]) cylinder(d1 = lego_pin_d, d2 = lego_bead_d, h = 1.0, $fn = 36);
            translate([0, 0, h - 2.0]) cylinder(d1 = lego_bead_d, d2 = lego_pin_d, h = 1.0, $fn = 36);
            // Lead-in chamfer at tip for effortless press-in
            translate([0, 0, h - 1.0]) cylinder(d1 = lego_pin_d, d2 = lego_pin_d - 1.1, h = 1.0, $fn = 36);
        }
        // Central 1.3 mm split slot down to 0.8 mm above root so the two halves flex smoothly without cracking
        translate([-lego_bead_d, -0.65, 0.8]) cube([2 * lego_bead_d, 1.3, h]);
    }
}

// 4-sided snug cradle + twin LEGO snap-pins for an M5Stack 24 mm-wide unit (Hub U006 or Unit NFC U216).
// Local coordinates: module occupies X = 0..w (24 mm), Y = 0..l, bottom at Z = 0, Grove port centred at Y = l (+Y).
module lego_unit_mount(w, l, rim_h = 4.0, pin_h = 8.4, wall = 2.0) {
    // 4-sided perimeter rim with corner reliefs + 12.5 mm cutout only for the +Y Grove socket
    difference() {
        translate([-cradle_play - wall, -cradle_play - wall, -0.4])
            cube([w + 2 * (cradle_play + wall), l + 2 * (cradle_play + wall), rim_h + 0.4]);
        translate([-cradle_play, -cradle_play, -0.5])
            cube([w + 2 * cradle_play, l + 2 * cradle_play, rim_h + 1.0]);
        // Inner corner reliefs so rounded M5Stack corners never bind
        for (cx = [-cradle_play, w + cradle_play], cy = [-cradle_play, l + cradle_play])
            translate([cx, cy, -0.5]) cylinder(r = 1.0, h = rim_h + 1.0, $fn = 20);
        // Grove plug cutout at +Y centre (12.5 mm wide, full depth down to Z = 0)
        translate([w / 2 - 6.25, l - 1.0, -0.5])
            cube([12.5, wall + cradle_play + 3.0, rim_h + 1.0]);
    }
    // Twin vertical LEGO split-collet snap-pins at exact M5Stack hole coordinates
    for (sx = [-lego_hole_pitch / 2, lego_hole_pitch / 2])
        translate([w / 2 + sx, l - lego_from_grove, -0.2])
            lego_snap_pin(h = pin_h + 0.2);
}

// Pedestal + full 4-sided snug pocket + calibrated over-the-top snap-latch for AtomS3 Lite (24 x 24 x 9.5 mm).
// Local coordinates: pedestal rests on Z = 0, Atom rests on Z = ped_h occupying X = 0..24, Y = 0..24, ports at -X.
//   +X, +Y, and -X corner pillars lock Atom against cable pulls; -Y latch rises from a 4.5 mm U-channel in the
//   pedestal (L = 14 mm, t = 1.4 mm -> crisp ~5 N thumb snap, well below PLA yield, 100% support-free!).
module atom_snap_mount(ped_h = 10.5, wall = 2.2) {
    w = atom_size[0];
    l = atom_size[1];
    h = atom_size[2];
    p = atom_play;
    latch_w = 10.0;
    latch_t = 1.4;
    latch_drop = 4.5;       // free cantilever depth below Atom floor -> L = 14.0 mm
    latch_over = 0.65;      // positive top overhang locking Atom down (45 deg nose -> support-free!)

    // Solid pedestal flush with all 4 outer pocket walls (zero overhang!), with front U-channel for the snap latch
    difference() {
        translate([-p - wall, -p - wall, 0])
            cube([w + 2 * (p + wall), l + 2 * (p + wall), ped_h]);
        // Vertical U-channel at -Y centre giving the latch beam 4.5 mm of free flexing depth + 0.8 mm rear clearance
        translate([w / 2 - latch_w / 2 - 1.4, -p - wall - 0.5, ped_h - latch_drop])
            cube([latch_w + 2.8, wall + p + 1.3, latch_drop + 0.5]);
    }

    // 3 rigid walls (+X, +Y, and -X with 13 mm centre port slot) + side cheeks on -Y flanking the snap-latch
    translate([0, 0, ped_h]) difference() {
        union() {
            // +X wall (full height)
            translate([w + p, -p - wall, -0.4]) cube([wall, l + 2 * (p + wall), h + 0.4]);
            // +Y wall (full height)
            translate([-p - wall, l + p, -0.4]) cube([w + 2 * (p + wall), wall, h + 0.4]);
            // -X wall (split by 13 mm central slot for USB-C + Grove plugs, leaving solid 5.5 mm corner pillars!)
            translate([-p - wall, -p - wall, -0.4]) cube([wall, l + 2 * (p + wall), h + 0.4]);
            // -Y outer cheeks (flanking the central snap-latch with 1.4 mm relief slots on each side)
            cheek_w = (w - latch_w) / 2 - 1.4;
            translate([-p - wall, -p - wall, -0.4]) cube([cheek_w + p + wall, wall, h - 1.0 + 0.4]);
            translate([w - cheek_w, -p - wall, -0.4]) cube([cheek_w + p + wall, wall, h - 1.0 + 0.4]);
        }
        // Central 13.0 mm open-top slot in -X wall for USB-C (upper) and Grove (lower) plugs
        translate([-p - wall - 1.0, l / 2 - 6.5, -0.5])
            cube([wall + 2.0, 13.0, h + 2.0]);
        // Inner corner reliefs at all 4 corners so Atom's rounded corners seat flush
        for (cx = [-p, w + p], cy = [-p, l + p])
            translate([cx, cy, -0.5]) cylinder(r = 1.1, h = h + 2.0, $fn = 20);
    }

    // Calibrated cantilever snap-latch rising cleanly from the solid floor of the pedestal U-channel
    translate([w / 2 - latch_w / 2, -p - latch_t, ped_h]) {
        // Stem anchored into pedestal below U-channel floor (Z = -latch_drop - 0.6 .. h)
        translate([0, 0, -latch_drop - 0.6]) cube([latch_w, latch_t, h + latch_drop + 0.6]);
        // Support-free 45 deg snap-over nose: grabs top edge at Z = h + 0.15 mm, easy push-in ramp on top
        hull() {
            translate([0, 0, h - 1.2]) cube([latch_w, latch_t, 0.2]);
            translate([0, 0, h + 0.15]) cube([latch_w, latch_t + latch_over, 0.7]);
            translate([0, 0, h + 1.55]) cube([latch_w, latch_t, 0.2]);
        }
    }
}

// ---------- base shell 2D profile (clean round base + sleek rear console)

module base_footprint_2d() {
    hull() {
        circle(d = base_d, $fn = 180);
        translate([-console_w / 2 + console_r, console_y_back - console_r]) circle(r = console_r, $fn = 48);
        translate([console_w / 2 - console_r, console_y_back - console_r]) circle(r = console_r, $fn = 48);
    }
}

// ---------- BASE (printed upright, Z = 0 on print bed)

module base() {
    difference() {
        union() {
            // Solid floor with subtle 1.2 mm bottom chamfer
            hull() {
                linear_extrude(e) offset(delta = -1.2) base_footprint_2d();
                translate([0, 0, 1.2]) linear_extrude(floor_t - 1.2) base_footprint_2d();
            }
            // Outer rim up to base_h (4.5 mm clear below the weighing plate!)
            difference() {
                linear_extrude(base_h) base_footprint_2d();
                translate([0, 0, floor_t - e])
                    linear_extrude(base_h) offset(delta = -wall_t) base_footprint_2d();
            }
        }

        // Recess floor under Hub U006 down to Z = 2.2 mm for maximum headroom under the plate
        // (1.6 mm margin fuses cleanly into the 2.0 mm cradle wall -> zero micro-trench around Hub!)
        translate([hub_pos[0] - cradle_play - 1.6, hub_pos[1] - cradle_play - 1.6, hub_floor_z])
            cube([hub_size[0] + 2 * (cradle_play + 1.6), hub_size[1] + 2 * (cradle_play + 1.6), floor_t]);

        // Open-top USB-C cable exit in rear console wall (X = -32..-18, 14 mm wide, down to Z = 12 mm):
        // Atom ports sit at X = +12 facing -X into a completely empty 55 mm rear bay -> relaxed 25+ mm bend radius!
        translate([-32.0, console_y_back - wall_t - 4, 12.0])
            cube([14.0, wall_t + 8, base_h]);

        // 2 x ISO 7380 M3x10 screw holes for U177 flat -Y ledge (open on top, zero collision with upper block!)
        for (p = u177_base_holes)
            translate([p[0], u177_y0 + p[1], 0])
                m3_iso7380_cut(floor_t, m3_cb_base, from_bottom = true);

        // 4 x silicone feet recesses (2 front on circle, 2 rear under console corners)
        for (fp = [[-48, -50], [48, -50], [-30, console_y_back - 14], [30, console_y_back - 14]])
            translate([fp[0], fp[1], -e]) cylinder(d = foot_d, h = foot_depth + e, $fn = 36);
    }

    // --- Internal mounts (positive mechanical retention, 100% support-free)

    // 1. U177 Mini Scales: snug (+0.08 mm) 4-sided alignment collar (5.5 mm tall) with +Y Grove cutout
    //    + 2 x LEGO snap-pins (7.0 mm tall) into the +Y Grove-end base holes -> all 4 corners locked solid!
    translate([-u177_w / 2, u177_y0, floor_t - 0.2]) difference() {
        translate([-u177_play - 2.0, -u177_play - 2.0, 0])
            cube([u177_w + 2 * (u177_play + 2.0), u177_len + 2 * (u177_play + 2.0), 5.7]);
        translate([-u177_play, -u177_play, -0.5])
            cube([u177_w + 2 * u177_play, u177_len + 2 * u177_play, 6.5]);
        // Inner corner reliefs
        for (cx = [-u177_play, u177_w + u177_play], cy = [-u177_play, u177_len + u177_play])
            translate([cx, cy, -0.5]) cylinder(r = 1.0, h = 6.5, $fn = 20);
        // Grove plug cutout at +Y centre
        translate([u177_w / 2 - 6.25, u177_len - 1.0, -0.5])
            cube([12.5, 4.0, 6.5]);
    }
    for (p = u177_base_pins)
        translate([p[0], u177_y0 + p[1], floor_t - 0.2])
            lego_snap_pin(h = 7.2);

    // 2. Unit NFC (U216) at (-42, 0): solid pedestal + 4-sided cradle + twin Ø 4.8 mm LEGO snap-pins!
    translate([-tag_r - nfc_size[0] / 2, nfc_y0, floor_t - 0.2]) {
        ped_h = nfc_ped_h - floor_t + 0.2;
        translate([-cradle_play - 2.0, -cradle_play - 2.0, 0])
            cube([nfc_size[0] + 2 * (cradle_play + 2.0), nfc_size[1] + 2 * (cradle_play + 2.0), ped_h]);
        translate([0, 0, ped_h])
            lego_unit_mount(nfc_size[0], nfc_size[1], rim_h = 4.0, pin_h = 8.4, wall = 2.0);
    }

    // 3. Hub U006 inside right floor (X = 30..54, Y = -14..+18): completely hidden under weighing plate!
    //    Twin Ø 4.8 mm LEGO snap-pins + 4-sided cradle; Grove input faces +Y straight toward Atom!
    translate([hub_pos[0], hub_pos[1], hub_floor_z])
        lego_unit_mount(hub_size[0], hub_size[1], rim_h = 5.0, pin_h = 8.4, wall = 2.0);

    // 4. AtomS3 Lite in rear right console (X = 12..36, Y = 103..127), ports facing -X into open 55 mm bay:
    //    Solid pedestal with integrated latch U-channel + full 4-sided pocket + calibrated over-the-top snap-latch!
    translate([atom_pos[0], atom_pos[1], floor_t - 0.2])
        atom_snap_mount(ped_h = atom_ped_h - floor_t + 0.2, wall = 2.2);

    // 5. Rear cable-guide posts separating USB-C (rear sweep) from Atom->Hub Grove cable (forward sweep)
    //    Keeps the Grove wire neatly routed forward without tangling with the USB-C plug!
    translate([-8.0, 96.0, floor_t - 0.2]) cylinder(d = 6.0, h = 11.0, $fn = 24);
    translate([6.0, 74.0, floor_t - 0.2]) cylinder(d = 6.0, h = 11.0, $fn = 24);

    // 6. Four overload stop posts (R = 64 mm at ±30° / ±150° -> completely clear of U177, NFC and Hub!)
    stop_h = plate_z - overload_gap - floor_t + e;
    for (a = [30, 150, 210, 330])
        rotate([0, 0, a]) translate([0, 64, floor_t - e])
            cylinder(d1 = 10, d2 = 7, h = stop_h, $fn = 32);

    // 7. Low cable-bridge snap posts in open rear-centre floor (X = -14..+20, Y = 48)
    //    Holds excess Grove cable slack from U177/NFC/Atom cleanly flat below Z = 13 mm!
    for (x = [-14, 20])
        translate([x, 48, floor_t - e]) {
            cylinder(d = 6.0, h = 7.0, $fn = 24);
            translate([0, 0, 7.0 - e]) cylinder(d = 3.2, h = 2.5, $fn = 24);
        }
}

// ---------- CABLE BRIDGE (flat snap-on retainer for Grove cable slack)

module cable_bridge() {
    difference() {
        hull() {
            translate([0, 0, 0]) cylinder(d = 9, h = 2.4, $fn = 32);
            translate([0, 34, 0]) cylinder(d = 9, h = 2.4, $fn = 32);
        }
        for (y = [0, 34])
            translate([0, y, -e]) cylinder(d = 3.5, h = 2.4 + 2 * e, $fn = 24);
    }
}

// ---------- WEIGHING PLATE (bolted to U177 load block with 2 diagonal or 4 x M3x8 screws from top)

module plate() {
    difference() {
        union() {
            // Main disc with clean chamfered rim
            translate([0, 0, plate_z]) hull() {
                cylinder(d = plate_d - 2.0, h = plate_t, $fn = 180);
                translate([0, 0, 1.0]) cylinder(d = plate_d, h = plate_t - 2.0, $fn = 180);
            }
            // Rigid centre mounting boss meeting the U177 load block (Z = 22.2 .. 28.7)
            // Tapered outwards toward the plate for stiffness and zero overhang when printed upside down
            hull() {
                translate([-u177_w / 2, -u177_load_len / 2, load_top])
                    cube([u177_w, u177_load_len, e]);
                translate([-(u177_w + 10) / 2, -(u177_load_len + 10) / 2, plate_z + e])
                    cube([u177_w + 10, u177_load_len + 10, e]);
            }
        }

        // 4 x ISO 7380 M3x8 screw holes through plate & boss into U177 middle captive nut slots (4.5 mm web)
        for (p = u177_load_holes)
            translate([p[0], u177_y0 + p[1], load_top])
                m3_iso7380_cut(plate_boss_h + plate_t, m3_cb_plate, from_bottom = false);

        // Centre through-bore for centring cone's split-collet pin (zero overhang when printed upside down)
        translate([0, 0, load_top - e])
            cylinder(d = cone_hole_d, h = plate_boss_h + plate_t + 2 * e, $fn = 64);

        // Thinned underside pocket directly above the NFC antenna (-42, 0)
        translate([-tag_r, 0, plate_z - e])
            cylinder(d = 36, h = plate_t - tag_skin + e, $fn = 64);

        // Subtle ring groove on top marking the OpenPrintTag placement zone
        translate([-tag_r, 0, plate_top - 0.5]) difference() {
            cylinder(d = 24, h = 1.0, $fn = 64);
            translate([0, 0, -e]) cylinder(d = 20, h = 1.2, $fn = 64);
        }
    }
}

// ---------- CENTRING CONE (Ø 8 mm split-collet pin; covers the 4 middle plate screws cleanly)

module cone_pin_geom() {
    difference() {
        union() {
            translate([0, 0, -cone_pin_h]) cylinder(d = cone_pin_d, h = cone_pin_h + e, $fn = 48);
            // Subtle retention bead (+0.05 mm over Ø 8.2 mm bore) + lead-in chamfer at tip
            translate([0, 0, -cone_pin_h + 1.0])
                cylinder(d1 = cone_pin_d, d2 = cone_pin_d + 0.25, h = 1.0, $fn = 48);
            translate([0, 0, -cone_pin_h + 2.0])
                cylinder(d1 = cone_pin_d + 0.25, d2 = cone_pin_d, h = 1.0, $fn = 48);
        }
        // Lead-in chamfer at tip (1.0 mm)
        translate([0, 0, -cone_pin_h - e]) difference() {
            cylinder(d = cone_pin_d + 1.0, h = 0.8 + e, $fn = 48);
            cylinder(d1 = cone_pin_d - 1.2, d2 = cone_pin_d + 0.2, h = 0.8 + 2 * e, $fn = 48);
        }
        // Split slot (1.4 mm wide) + 3.0 mm centre relief bore for smooth elastic snap-in
        translate([-cone_pin_d, -0.7, -cone_pin_h - e]) cube([2 * cone_pin_d, 1.4, cone_pin_h - 0.8]);
        translate([0, 0, -cone_pin_h - e]) cylinder(d = 3.0, h = cone_pin_h - 0.8, $fn = 24);
    }
}

module cone() {
    cylinder(d = 51.0, h = 3.0, $fn = 96);
    translate([0, 0, 2.9]) cylinder(d1 = 51.0, d2 = 40.0, h = 9.1, $fn = 96);
    cone_pin_geom();
}

// ---------- REAR CONSOLE COVER (shoe-box U-channel cap + Ø 6 mm post collet sleeve, support-free)

cover_t = 3.0;              // cover top at Z = base_h + cover_t = 27.2 mm (1.5 mm below weighing plate!)
cover_skirt_t = 1.6;        // outer wrap-around cap thickness (wraps 3.5 mm down outside base wall!)
cover_skirt_h = 3.5;        // outer skirt drop below base_h (Z = 20.7 .. 24.2)
cover_skirt_play = 0.05;    // tight outer cap clearance -> 2.47 mm U-channel around 2.40 mm base wall
cover_lip_h = 5.0;          // inner wall of U-channel (Z = 19.2 .. 24.2)
cover_lip_play = 0.02;      // tight inner wall clearance
cover_lip_t = 1.8;          // inner lip thickness
cover_plate_gap = 1.5;      // concentric shadow gap around Ø 170 mm weighing plate (R = 86.5 mm)

module cover_2d() {
    // Extended outer cap footprint (+1.65 mm around base wall) with R = 3 mm rounded front tips
    offset(r = 3.0, $fn = 36) offset(r = -3.0, $fn = 36) difference() {
        offset(delta = cover_skirt_t + cover_skirt_play) base_footprint_2d();
        circle(r = plate_d / 2 + cover_plate_gap, $fn = 180);
        translate([-base_d, -base_d]) square([2 * base_d, base_d]);
    }
}

module cover_outer_skirt_2d() {
    difference() {
        intersection() {
            cover_2d();
            // Start outer skirt cleanly behind the rounded front tips
            translate([-base_d, 72.0]) square([2 * base_d, base_d]);
        }
        offset(delta = cover_skirt_play) base_footprint_2d();
        // Clear the rear USB-C cable opening below the top lid (X = -32.2..-17.8)
        translate([-32.2, console_y_back - 2.0]) square([14.4, 8.0]);
    }
}

module cover_lip_ring_2d(extra_play = 0) {
    difference() {
        intersection() {
            offset(delta = -wall_t - cover_lip_play - extra_play) base_footprint_2d();
            // Keep inner lips cleanly behind the rounded front tips
            translate([-base_d, 74.0]) square([2 * base_d, base_d]);
        }
        offset(delta = -wall_t - cover_lip_play - cover_lip_t) base_footprint_2d();
        // Clear rear USB-C cable exit (X = -32..-18)
        translate([-33.5, console_y_back - 10]) square([17.0, 15.0]);
        // Clear AtomS3 Lite pocket & walls (X = 9.8..38.2, Y = 100.8..129.2) all the way past the right wall
        translate([8.8, 98.5]) square([70.0, 45.0]);
    }
}

module cover() {
    difference() {
        union() {
            // Top lid resting on base_h (Z = 24.2 .. 27.2) with crisp 0.8 mm top chamfer along outer console walls
            translate([0, 0, base_h]) intersection() {
                linear_extrude(cover_t) cover_2d();
                union() {
                    linear_extrude(cover_t - 0.8) offset(delta = cover_skirt_t + cover_skirt_play) base_footprint_2d();
                    translate([0, 0, cover_t - 0.8 - e]) hull() {
                        linear_extrude(e) offset(delta = cover_skirt_t + cover_skirt_play) base_footprint_2d();
                        translate([0, 0, 0.8 + e])
                            linear_extrude(e) offset(delta = cover_skirt_t + cover_skirt_play - 0.8) base_footprint_2d();
                    }
                }
            }

            // Outer shoe-box skirt wrapping 3.5 mm down around the outside of the 2.4 mm base wall
            translate([0, 0, base_h - cover_skirt_h])
                linear_extrude(cover_skirt_h + 0.4) cover_outer_skirt_2d();

            // Inner wall of the U-channel (5.0 mm deep, 0.8 mm lead-in bevel) -> clamps 2.4 mm wall from BOTH sides!
            translate([0, 0, base_h - cover_lip_h + 0.8])
                linear_extrude(cover_lip_h - 0.8 + 0.4) cover_lip_ring_2d(0);
            translate([0, 0, base_h - cover_lip_h])
                linear_extrude(0.8 + e) cover_lip_ring_2d(0.45);

            // Rear USB-C slot key-tab (X = -31.85..-18.15, 3.5 mm tall): locks cover dead-solid in X and -Y
            // while leaving 8.7 mm x 14.0 mm clear pass-through underneath for the USB-C cable!
            translate([-31.85, console_y_back - wall_t, base_h - 3.5]) {
                translate([0, 0, 0.6]) cube([13.7, wall_t - 0.2, 3.5 - 0.6 + 0.4]);
                translate([0.3, 0, 0]) cube([13.1, wall_t - 0.5, 0.6 + e]);
            }

            // Twin front Atom-pocket anchor tabs resting against the Atom's -Y cheeks (clear of central snap-latch!)
            for (tx = [atom_pos[0] - 1.8, atom_pos[0] + 18.8])
                translate([tx, atom_pos[1] - 4.3, base_h - 4.5]) {
                    translate([0, 0, 0.8]) cube([7.0, 2.0, 4.5 - 0.8 + 0.4]);
                    translate([0, 0, 0]) cube([7.0, 1.5, 0.8 + e]);
                }

            // Split-collet clamping sleeve reaching straight down onto the free Ø 6.0 mm guide post at (-8, 96)!
            // Grabs the top 4.5 mm of the post (Z = 10.5..15.0), well above the Grove cable at Z = 4.2..8.5 mm!
            translate([-8.0, 96.0, 0]) difference() {
                union() {
                    // Main sleeve column anchored solidly into the cover roof (Z = 10.5 .. 26.2)
                    translate([0, 0, 10.5]) cylinder(d = 9.4, h = 15.7, $fn = 48);
                    // Root reinforcement fillet at cover roof (Z = 24.2 .. 26.0)
                    translate([0, 0, 24.2]) cylinder(d1 = 9.4, d2 = 12.0, h = 1.8, $fn = 48);
                }
                // Snug Ø 5.95 mm collet bore (5.1 mm deep -> 0.6 mm clearance above post top at Z = 15.0)
                translate([0, 0, 10.5 - e]) cylinder(d = 5.95, h = 5.1 + e, $fn = 48);
                // 45 deg self-centring lead-in funnel at bottom tip (Z = 10.5 .. 11.5)
                translate([0, 0, 10.5 - e]) cylinder(d1 = 7.3, d2 = 5.95, h = 1.0 + e, $fn = 48);
                // 4-way split slots (1.0 mm wide, 6.0 mm tall) for smooth elastic snap-grip on the Ø 6 mm post
                translate([-6.0, -0.5, 10.5 - e]) cube([12.0, 1.0, 6.0 + e]);
                translate([-0.5, -6.0, 10.5 - e]) cube([1.0, 12.0, 6.0 + e]);
            }
        }

        // Direct access window over AtomS3 Lite (24.6 x 24.6 mm, rounded corners + 0.8 mm top finger chamfer)
        atom_win_play = 0.3;
        translate([atom_pos[0] - atom_win_play, atom_pos[1] - atom_win_play, base_h - 1.0]) {
            linear_extrude(cover_t + 2.0)
                offset(r = 2.0, $fn = 24) offset(r = -2.0, $fn = 24)
                    square([atom_size[0] + 2 * atom_win_play, atom_size[1] + 2 * atom_win_play]);
        }
        // Subtle 45 deg finger chamfer at top of Atom window (support-free when printed upside down!)
        translate([atom_pos[0] - atom_win_play, atom_pos[1] - atom_win_play, base_h + cover_t - 0.8])
            hull() {
                linear_extrude(e)
                    offset(r = 2.0, $fn = 24) offset(r = -2.0, $fn = 24)
                        square([atom_size[0] + 2 * atom_win_play, atom_size[1] + 2 * atom_win_play]);
                translate([0, 0, 0.9]) linear_extrude(e)
                    offset(r = 2.8, $fn = 24) offset(r = -2.0, $fn = 24)
                        square([atom_size[0] + 2 * atom_win_play, atom_size[1] + 2 * atom_win_play]);
            }

        // Underside clearance pocket over Atom's -Y snap-latch nose (nose reaches Z = 25.95 -> clear to Z = 26.2)
        translate([atom_pos[0] + 6.0, atom_pos[1] - 3.0, base_h - e])
            cube([12.0, 4.0, 2.0 + e]);

        // Underside headroom pocket over USB-C plug & cable sweep (clear to Z = 25.7, stays behind post sleeve!)
        translate([-36.0, 102.5, base_h - e])
            cube([47.2, 24.3, 1.5 + e]);
    }
}

// ---------- QUICK FIT TEST (~15 min print: LEGO-pin mount for Hub & NFC + Atom snap pocket + M3 plate seat)

module fit_test() {
    // 1. Hub U006 LEGO-pin cradle (24 x 32 mm, twin Ø 4.8 mm split-collet pins + 4-sided rim):
    //    Test Hub directly; NFC uses identical pin spacing (16 mm) and Grove distance (12 mm)!
    translate([0, 0, 0]) {
        translate([-cradle_play - 2.0, -cradle_play - 2.0, 0])
            cube([hub_size[0] + 2 * (cradle_play + 2.0), hub_size[1] + 2 * (cradle_play + 2.0), 2.2]);
        translate([0, 0, 2.2])
            lego_unit_mount(hub_size[0], hub_size[1], rim_h = 5.0, pin_h = 8.4, wall = 2.0);
    }

    // 2. AtomS3 Lite 4-sided snap pocket (zero play + -X port pillars + calibrated over-the-top -Y snap latch!)
    translate([38, 0, 0])
        atom_snap_mount(ped_h = 6.5, wall = 2.2);

    // 3. Updated weighing-plate ISO 7380 M3x8 test block (10.0 mm stack, 4.5 mm clamping web for captive U177 nuts)
    translate([76, 4, 0]) difference() {
        cube([24, 24, plate_boss_h + plate_t]);
        translate([12, 12, 0]) m3_iso7380_cut(plate_boss_h + plate_t, m3_cb_plate, from_bottom = true);
    }
}

// ---------- STAND-INS FOR VISUAL VERIFICATION (M5Stack units, plugs & 200 mm spool)

module grove_plug_horiz() {
    color("gold") translate([-5, 0, -2.5]) cube([10, 11, 5]);
}

module standins() {
    // U177 Mini Scales: flat ledge + button at -Y (y = 0..8), load block flush with +Y Grove end (y = 8..40)
    color("dimgray") translate([-u177_w / 2, u177_y0, floor_t]) {
        cube([u177_w, u177_len, u177_base_h]);
        translate([0, u177_len - u177_load_len, u177_base_h + u177_air]) cube([u177_w, u177_load_len, u177_load_h]);
    }
    translate([0, u177_y0 + u177_len, floor_t + 4]) grove_plug_horiz();

    // Unit NFC (U216) + Grove plug at +Y
    color("steelblue") translate([-tag_r - nfc_size[0] / 2, nfc_y0, nfc_ped_h])
        cube(nfc_size);
    translate([-tag_r, nfc_y0 + nfc_size[1], nfc_ped_h + 4]) grove_plug_horiz();

    // Hub U006 inside right floor + input plug at +Y + 3 vertical output plugs on top (still 6 mm below plate!)
    color("seagreen") translate([hub_pos[0], hub_pos[1], hub_floor_z]) {
        cube(hub_size);
        // 3 vertical sockets sticking 3 mm above body
        for (x = [4, 12, 20])
            translate([x - 3, 2, hub_size[2]]) cube([6, 10, hub_socket_extra_h]);
    }
    translate([hub_pos[0] + hub_size[0] / 2, hub_pos[1] + hub_size[1], hub_floor_z + 4])
        grove_plug_horiz();
    for (x = [4, 12, 20])
        color("gold") translate([hub_pos[0] + x - 2.5, hub_pos[1] + 3, hub_floor_z + hub_size[2] + 1.5])
            cube([5, 8, 11]);

    // AtomS3 Lite + USB-C plug (upper) & Grove plug (lower) facing -X into completely empty 52 mm bay!
    color("darkorange") translate([atom_pos[0], atom_pos[1], atom_ped_h])
        cube(atom_size);
    color("crimson") translate([atom_pos[0] - 20, atom_pos[1] + atom_size[1] / 2 - 5.5, atom_ped_h + 4.5])
        cube([20, 11, 5.5]);
    translate([atom_pos[0], atom_pos[1] + atom_size[1] / 2, atom_ped_h + 1.5])
        rotate([0, 0, 90]) grove_plug_horiz();

    // Cable bridge in position on rear-centre floor (rotated along X across X = -14..+20)
    color("slategray") translate([20, 48, floor_t + 7.0]) rotate([0, 0, 90]) cable_bridge();
}

module spool_ghost(lift = 0) {
    if (show_spool)
        color([0.3, 0.7, 0.9, 0.18]) translate([0, 0, plate_top + lift]) difference() {
            cylinder(d = 200, h = 64, $fn = 120);
            translate([0, 0, -e]) cylinder(d = 53, h = 64 + 2 * e, $fn = 64);
        }
}

module assembly(lift = 0) {
    color("#3a3d42") base();
    standins();
    color("#525c68", lift > 0 ? 1 : 0.92) translate([0, 0, 0.45 * lift]) cover();
    translate([0, 0, lift]) {
        color("#e9e6df", lift > 0 ? 1 : 0.75) plate();
        color("#c8a35a") translate([0, 0, plate_top + 0.8 * lift]) cone();
    }
    spool_ghost(lift * 1.5);
}

// ---------- dispatch

if (part == "assembly") assembly();
else if (part == "exploded") assembly(lift = 35);
else if (part == "section_x") difference() {
    assembly();
    translate([-150, -150, -10]) cube([300, 150, 120]);
}
else if (part == "section_y") difference() {
    assembly();
    translate([0, -150, -10]) cube([150, 320, 120]);
}
else if (part == "section_atom") difference() {
    assembly();
    translate([atom_pos[0] + atom_size[0] / 2, -150, -10]) cube([150, 320, 120]);
}
else if (part == "base") base();
else if (part == "plate") translate([0, 0, plate_top]) rotate([180, 0, 0]) plate();
else if (part == "cone") translate([0, 0, 12]) rotate([180, 0, 0]) cone();
else if (part == "cable_bridge") cable_bridge();
else if (part == "cover") translate([0, 0, base_h + cover_t]) rotate([180, 0, 0]) cover();
else if (part == "fit") fit_test();
