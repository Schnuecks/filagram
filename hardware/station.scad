// Spoolstation Housing — single, mechanically solid design for the M5Stack Grove hardware.
//
// Hardware:
//   - M5Stack Unit Mini Scales (U177): 40 x 24 x 18 mm, bolted with M3 screws + included M3 nuts
//   - M5Stack Unit NFC (U216, ST25R3916): 48 x 24 x 8 mm, antenna centre 16.8 mm from -Y end
//   - M5Stack Grove Hub (U006): 32 x 24 x 10.8 mm (1 input on short end, 3 outputs on top)
//   - M5Stack AtomS3 Lite (C124): 24 x 24 x 9.5 mm (USB-C above Grove on one edge, button on top)
//
// Fasteners (all identical, ISO 7380 button-head M3x10 — M3x12 also fits safely):
//   - 4 x ISO 7380 M3x10 button-head screws for the weighing plate -> U177 load block
//   - 2 to 4 x ISO 7380 M3x10 button-head screws for the base floor -> U177 base block
//   - 4 x M3 hex nuts (included with U177) + 2..4 extra M3 nuts for the base
//
// Design principles:
//   1. Zero-play bolted load path: U177 is bolted rigidly to both base and weighing plate.
//   2. Plate cannot rub or bottom out: 4.5 mm air gap over the base rim, 3.0 mm over the NFC
//      reader, 2.5 mm over four inner overload stops, and Hub + Atom sit completely outside the
//      170 mm plate footprint in the rear console.
//   3. Tolerance-forgiving mounts: NFC, Hub and Atom sit in +0.30 mm datum pockets with tall
//      vertical cantilever flexure springs (~2.5 N grip, absorbs ±0.5 mm tolerance, 100% support-free).
//   4. 100% support-free printing for every part.
//
// Parts:
//   part = "assembly"       full station with M5Stack stand-ins, connectors and 200 mm spool ghost
//   part = "exploded"       assembly pulled apart vertically
//   part = "section_x"      cut along Y = 0 (scale + NFC reader + plate + cone)
//   part = "section_y"      cut along X = 0 (scale + rear console + plate + cone)
//   part = "section_atom"   cut along X = +28 (AtomS3 Lite + USB-C/Grove exit + 200 mm spool)
//   part = "section_hub"    cut along X = -28 (Hub U006 + vertical Grove plugs + 200 mm spool)
//   part = "base"           main housing, printed upright as it stands
//   part = "plate"          weighing plate, printed upside down
//   part = "cone"           centring cone with split-collet pin, printed upside down
//   part = "cable_bridge"   snap-in floor retainer that keeps Grove cables flat under the plate
//   part = "fit"            quick ~15 min test print: vertical flexure pocket, M3 seat, cone collet

part = "assembly";
show_spool = true;          // show 200 mm spool ghost in assembly / section views

// ---------- M5Stack dimensions (from datasheets)

u177_w = 24.0;
u177_len = 40.0;            // base block; Grove socket at +Y end
u177_base_h = 8.0;
u177_air = 4.0;             // gap between base block and load block
u177_load_len = 32.0;       // load block, flush with -Y end of base block
u177_load_h = 6.0;
// Corner holes (8 mm LEGO grid / M3); middle rows of load block hold internal screws
u177_base_holes = [[-8, 4], [8, 4], [-8, 36], [8, 36]];
u177_load_holes = [[-8, 4], [8, 4], [-8, 28], [8, 28]];

nfc_size = [24.0, 48.0, 8.0];
nfc_antenna_y = 16.8;       // antenna centre from -Y end

hub_size = [32.0, 24.0, 10.8];  // rotated in rear bay: 32 along X, 24 along Y, input at +X

atom_size = [24.0, 24.0, 9.5];  // USB-C (upper) and Grove (lower) on -X edge (facing inward!)

// ---------- core geometry & clearances

floor_t = 4.2;              // rigid base floor; holds recessed ISO 7380 heads (2.2 mm) + 2.0 mm clamping web
wall_t = 2.4;
base_d = 156.0;             // smaller than plate (170) -> clean 7 mm overhang, zero edge rubbing
base_h = 20.2;              // 4.5 mm clear below plate underside!

plate_d = 170.0;            // compact for 180+ mm beds, stably carries 200 mm spools
plate_t = 3.5;              // stiff disc
plate_boss_h = 2.5;         // raised centre pad meeting U177 load block
tag_r = 42.0;               // OpenPrintTag radius (52 mm hole -> 26 + 16 mm)
tag_skin = 1.6;             // thin window over NFC antenna

// Vertical stack
u177_y0 = -u177_load_len / 2;                    // -16 -> load block centred at (0, 0)
load_bottom = floor_t + u177_base_h + u177_air;  // 16.2
load_top = load_bottom + u177_load_h;            // 22.2
plate_z = load_top + plate_boss_h;               // 24.7 (underside of plate)
plate_top = plate_z + plate_t;                   // 28.2 (top surface of plate)

// Safety clearances
overload_gap = 2.5;         // overload stops sit 2.5 mm below plate (never hit during weighing)
nfc_gap = 3.0;              // air gap between NFC top and plate underside (total to spool: 6.5 mm)
nfc_top = plate_z - nfc_gap;                     // 21.7
nfc_ped_h = nfc_top - nfc_size[2];               // 13.7
nfc_y0 = -nfc_antenna_y;                         // -16.8 -> antenna centred at (-42, 0)

// Rear electronics console (smoothly tangent to circular base; Atom outside 200 mm spool)
console_w = 108.0;          // X = -54 .. +54
console_y_back = 132.0;     // overall footprint 156 x 210 mm
console_r = 12.0;           // rear corner radius

// Hub U006: flat on recessed floor (2.4 mm), 32 mm along X, 24 mm along Y, input facing +X
hub_floor_z = 2.4;
hub_pos = [-44.0, 91.0];    // X = -44..-12, Y = 91..115 -> closest corner R = 91.8 mm (6.8 mm outside plate!)

// AtomS3 Lite: outside 200 mm spool (R > 105 mm), top flush at Z = 20.2 mm,
// ports facing -X (inward toward centre bay): Grove stays 100% inside to Hub, USB-C sweeps gently out rear!
atom_pos = [20.0, 104.0];   // X = +20..+44, Y = 104..128 -> closest corner R = 105.9 mm!
atom_ped_h = base_h - atom_size[2];              // 10.7 -> Atom top flush with console rim

// Tolerance-forgiving vertical cantilever flexure parameters
mod_play = 0.20;            // easy drop-in offset on rigid datum walls (opposite side is spring-loaded)
flex_preload = 0.70;        // contact ridge intrusion (~0.50 mm effective deflection -> crisp hold)

// Fasteners (ISO 7380 M3 button head: head Ø max 5.7 mm, height max 1.65 mm)
m3_hole_d = 3.4;
m3_head_d = 6.4;            // 5.7 mm max head + 0.7 mm clearance
m3_cb_base = 2.2;           // base counterbore depth (head recessed 0.55 mm; 2.0 mm web -> M3x10 flush!)
m3_cb_plate = 2.4;          // plate counterbore depth (head recessed 0.75 mm; 3.6 mm web -> M3x10 ideal!)
bridge_step = 0.25;         // per-step height for support-free stepped counterbore bridge

// Centring cone (split-collet pin, covers the 4 plate screws cleanly)
cone_pin_d = 14.0;
cone_hole_d = 14.2;
cone_pin_h = 4.8;           // fits inside 5.2 mm deep plate centre bore (0.8 mm closed floor)

foot_d = 10.5;
foot_depth = 1.0;

e = 0.01;
$fn = 96;

// ---------- helpers

// Support-free stepped counterbore for ISO 7380 M3 button-head screws.
// Uses the 2-layer rectangular bridge trick so the transition from Ø 6.4 mm to Ø 3.4 mm prints
// cleanly without supports and without any sacrificial membrane to drill out.
//   total_h     : total thickness of the part at this hole
//   cb_depth    : depth of the Ø 6.4 mm head pocket
//   from_bottom : true = head pocket opens at z = 0; false = opens at z = total_h
module m3_iso7380_cut(total_h, cb_depth, from_bottom = false) {
    module cut_up() {
        translate([0, 0, -e]) cylinder(d = m3_head_d, h = cb_depth + e, $fn = 36);
        // Step 1: rectangular bridge slot across the circular pocket
        translate([-m3_head_d / 2, -m3_hole_d / 2, cb_depth - e])
            cube([m3_head_d, m3_hole_d, bridge_step + 2 * e]);
        // Step 2: perpendicular square narrowing to hole diameter
        translate([-m3_hole_d / 2, -m3_hole_d / 2, cb_depth + bridge_step - e])
            cube([m3_hole_d, m3_hole_d, bridge_step + 2 * e]);
        // Through-hole
        translate([0, 0, -e]) cylinder(d = m3_hole_d, h = total_h + 2 * e, $fn = 36);
    }
    if (from_bottom) {
        cut_up();
    } else {
        translate([0, 0, total_h]) mirror([0, 0, 1]) cut_up();
    }
}

// Vertical cantilever spring tab anchored at z = 0, flexing in +X away from a module whose edge
// sits at x = 0 (module occupies x <= 0). Completely support-free and bends elastically ~1 mm!
//   total_h   : cantilever height from base floor to top of contact ridge (11..15 mm is ideal)
//   seat_z    : height of the module's bottom surface above z = 0
//   tab_w     : width of the tab along Y
//   tab_t     : leaf thickness (1.0..1.2 mm)
module vertical_flex_tab(total_h, seat_z, tab_w = 8.0, tab_t = 1.2) {
    // Leaf sits 0.8 mm outside nominal edge (1.3 mm clear of the inset pedestal) so it never fuses
    // during FDM slicing; only the upper rounded ridge touches the module.
    leaf_x = 0.80;
    // Slight root fillet at z = 0 for fatigue strength
    translate([leaf_x, -tab_w / 2, 0]) cube([tab_t, tab_w, total_h]);
    translate([leaf_x, -tab_w / 2, 0]) hull() {
        cube([tab_t + 1.0, tab_w, e]);
        translate([0, 0, 1.8]) cube([tab_t, tab_w, e]);
    }
    // Contact ridge near top (pressing inward by flex_preload) with 45 deg lead-in ramp on top
    ridge_z = max(seat_z + 2.5, total_h - 3.0);
    ridge_in = -flex_preload;
    hull() {
        translate([leaf_x, -tab_w / 2, ridge_z - 1.5]) cube([tab_t, tab_w, 0.2]);
        translate([ridge_in, -tab_w / 2, ridge_z]) cube([leaf_x + tab_t - ridge_in, tab_w, 1.2]);
        translate([leaf_x, -tab_w / 2, total_h - 0.2]) cube([tab_t, tab_w, 0.2]);
    }
}

// Rigid L-shaped datum walls on -X and -Y with a 2.5 mm inner corner relief so rounded M5Stack
// corners never bind against a sharp 90-degree printed corner.
module datum_l_walls(w, l, h) {
    difference() {
        union() {
            translate([-mod_play - wall_t, -mod_play - wall_t, 0])
                cube([wall_t, l + mod_play + wall_t, h]);
            // Matches pedestal X width (w - 0.5) so zero overhang at the +X tip
            translate([-mod_play - wall_t, -mod_play - wall_t, 0])
                cube([w - 0.5 + mod_play + wall_t, wall_t, h]);
        }
        // Cylindrical relief at the inner (-X, -Y) corner
        translate([-mod_play, -mod_play, -e]) cylinder(r = 1.6, h = h + 2 * e, $fn = 24);
    }
}

// ---------- base shell 2D profile (single smooth tangent outline, zero creases!)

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

        // Recess floor cleanly under Hub U006 + its rear flexure tab so the tab flexes freely
        translate([hub_pos[0] - mod_play, hub_pos[1] - mod_play, hub_floor_z])
            cube([hub_size[0] + 2 * mod_play, hub_size[1] + 2 * mod_play + 4.0, floor_t]);

        // Centered open-top USB-C cable exit in the rear wall (X = -10..+2, 12 mm wide, down to Z = 10 mm):
        // Plug USB-C straight into Atom's inward-facing -X port (plenty of room!), then lay the cable
        // gently out the back — no threading, no 180-deg hairpin, and the Grove cable stays 100% inside!
        translate([-10.0, console_y_back - wall_t - 4, 10.0])
            cube([12.0, wall_t + 8, base_h]);

        // 4 x ISO 7380 M3x10 button-head screw holes for U177 base block (recessed from underneath)
        for (p = u177_base_holes)
            translate([p[0], u177_y0 + p[1], 0])
                m3_iso7380_cut(floor_t, m3_cb_base, from_bottom = true);

        // 4 x silicone feet recesses (2 front on circle, 2 rear under console corners)
        for (fp = [[-48, -50], [48, -50], [-38, console_y_back - 14], [38, console_y_back - 14]])
            translate([fp[0], fp[1], -e]) cylinder(d = foot_d, h = foot_depth + e, $fn = 36);
    }

    // --- Internal mounts (all 100% support-free, generous clearances + true vertical flexures)

    // 1. U177 Mini Scales: low, loose (+0.35 mm) locating collar only for alignment before M3 bolting
    u177_play = 0.35;
    translate([-u177_w / 2, u177_y0, floor_t - e]) {
        translate([-u177_play - 2.0, -u177_play - 2.0, 0]) cube([2.0, u177_len + u177_play + 2.0, 3.5]);
        translate([u177_w + u177_play, -u177_play - 2.0, 0]) cube([2.0, u177_len + u177_play + 2.0, 3.5]);
        translate([-u177_play - 2.0, -u177_play - 2.0, 0]) cube([u177_w + 2 * u177_play + 4.0, 2.0, 3.5]);
    }

    // 2. Unit NFC (U216) at (-42, 0): solid pedestal (slicer infill) + datum L-walls + tall vertical flexures
    translate([-tag_r - nfc_size[0] / 2, nfc_y0, floor_t - 0.2]) {
        ped_h = nfc_ped_h - floor_t + 0.2;
        // Solid pedestal stops 0.5 mm short of +X edge -> 1.3 mm air gap to the vertical flexures
        translate([-mod_play - wall_t, -mod_play - wall_t, 0])
            cube([nfc_size[0] - 0.5 + mod_play + wall_t, nfc_size[1] + mod_play + wall_t, ped_h]);
        translate([0, 0, ped_h - 0.5])
            datum_l_walls(nfc_size[0], nfc_size[1], 5.0);
        // Two tall vertical cantilever springs rising straight from floor_t (14 mm tall -> silky ~2.5 N grip!)
        for (sy = [12, 36])
            translate([nfc_size[0], sy, 0])
                vertical_flex_tab(total_h = ped_h + 5.0, seat_z = ped_h, tab_w = 8.0, tab_t = 1.2);
    }

    // 3. Hub U006 in rear left bay: 32 mm along X, 24 mm along Y, input facing +X
    //    Rigid datum L-walls on -Y (Y = 91) and -X (X = -44); vertical flexure tab on +Y (Y = 115)
    translate([hub_pos[0], hub_pos[1], hub_floor_z - 0.2]) {
        datum_l_walls(hub_size[0], hub_size[1], 7.2);
        // Vertical cantilever spring on +Y side (11.5 mm tall, 1.0 mm thick -> ~2.4 N grip!)
        translate([hub_size[0] / 2, hub_size[1], 0]) rotate([0, 0, 90])
            vertical_flex_tab(total_h = 11.7, seat_z = 0.2, tab_w = 10.0, tab_t = 1.0);
    }

    // 4. AtomS3 Lite in rear right bay, rotated 90 deg so ports face -X (inward to centre bay!):
    //    Solid pedestal + rigid datum L-walls on +X and +Y (against rear corner) + tall vertical flexure on -Y.
    translate([atom_pos[0], atom_pos[1], floor_t - 0.2]) {
        ped_h = atom_ped_h - floor_t + 0.2;
        // Solid pedestal stops 0.5 mm short of -Y edge -> 1.3 mm air gap to the vertical flexure
        translate([0, 0.5, 0])
            cube([atom_size[0] + mod_play + wall_t, atom_size[1] - 0.5 + mod_play + wall_t, ped_h]);
        // Rigid datum L-walls on +X and +Y (rotated 180 deg from standard -X/-Y; flush with pedestal at Y = 0.5)
        translate([atom_size[0], atom_size[1], ped_h - 0.5]) rotate([0, 0, 180])
            datum_l_walls(atom_size[0], atom_size[1] - 0.5, 7.0);
        // Tall vertical cantilever spring on -Y side rising from floor_t (13.0 mm tall -> ~2.5 N grip!)
        translate([atom_size[0] / 2, 0, 0]) rotate([0, 0, -90])
            vertical_flex_tab(total_h = ped_h + 6.5, seat_z = ped_h, tab_w = 9.0, tab_t = 1.2);
    }

    // 5. Four subtle overload stop posts (R = 62 mm, top at Z = 22.0 -> 2.5 mm clear of plate!)
    stop_h = plate_z - overload_gap - floor_t + e;
    for (a = [42, 138, 222, 318])
        rotate([0, 0, a]) translate([0, 62, floor_t - e])
            cylinder(d1 = 10, d2 = 7, h = stop_h, $fn = 32);

    // 6. Low cable-bridge snap posts on the right open floor (X = +44, Y = -18..+16)
    //    Completely clear of overload stops; keeps excess Grove cable slack flat below Z = 12 mm!
    for (y = [-18, 16])
        translate([44, y, floor_t - e]) {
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

// ---------- WEIGHING PLATE (bolted to U177 load block with 4 x M3 countersunk screws)

module plate() {
    difference() {
        union() {
            // Main disc with clean chamfered rim
            translate([0, 0, plate_z]) hull() {
                cylinder(d = plate_d - 2.0, h = plate_t, $fn = 180);
                translate([0, 0, 1.0]) cylinder(d = plate_d, h = plate_t - 2.0, $fn = 180);
            }
            // Rigid centre mounting boss meeting the U177 load block (Z = 22.0 .. 24.5)
            // Tapered outwards toward the plate for stiffness and zero overhang when printed upside down
            hull() {
                translate([-u177_w / 2, -u177_load_len / 2, load_top])
                    cube([u177_w, u177_load_len, e]);
                translate([-(u177_w + 6) / 2, -(u177_load_len + 6) / 2, plate_z + e])
                    cube([u177_w + 6, u177_load_len + 6, e]);
            }
        }

        // 4 x ISO 7380 M3x10 button-head screw holes through plate & boss into U177 load block
        for (p = u177_load_holes)
            translate([p[0], u177_y0 + p[1], load_top])
                m3_iso7380_cut(plate_boss_h + plate_t, m3_cb_plate, from_bottom = false);

        // Centre through-bore for centring cone's split-collet pin (zero overhang when printed upside down;
        // pin is 4.8 mm long inside 6.0 mm stack -> stays 1.2 mm clear of the U177 load block!)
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

// ---------- CENTRING CONE (split-collet pin; covers the 4 plate screws cleanly)

module cone_pin_geom() {
    difference() {
        union() {
            translate([0, 0, -cone_pin_h]) cylinder(d = cone_pin_d, h = cone_pin_h + e, $fn = 64);
            // Gentle retention bead near tip (+0.20 mm radial -> flexes easily thanks to split slot)
            translate([0, 0, -cone_pin_h + 0.8])
                cylinder(d1 = cone_pin_d, d2 = cone_pin_d + 0.40, h = 1.0, $fn = 64);
            translate([0, 0, -cone_pin_h + 1.8])
                cylinder(d1 = cone_pin_d + 0.40, d2 = cone_pin_d, h = 1.0, $fn = 64);
        }
        // Central flex slot + hollow core so the two halves spring gently inward
        translate([-cone_pin_d, -1.2, -cone_pin_h - e]) cube([2 * cone_pin_d, 2.4, cone_pin_h - 0.8]);
        translate([0, 0, -cone_pin_h - e]) cylinder(d = 7.5, h = cone_pin_h - 0.8, $fn = 36);
    }
}

module cone() {
    // Fits standard 52..56 mm spool centre holes; spool flange rests on the plate, not the cone
    cylinder(d = 51.0, h = 3.0, $fn = 96);
    translate([0, 0, 2.9]) cylinder(d1 = 51.0, d2 = 40.0, h = 9.1, $fn = 96);
    cone_pin_geom();
}

// ---------- QUICK FIT TEST (~15 min print: vertical flexure clip, M3 seat & cone collet)

module fit_test() {
    // 1. Exact AtomS3 Lite mount (solid pedestal + datum L-walls + tall vertical cantilever flexure)
    translate([0, 0, 0]) {
        ped_h = atom_ped_h - floor_t;
        translate([-mod_play - wall_t, -mod_play - wall_t, 0])
            cube([atom_size[0] + mod_play + wall_t + 6.5, atom_size[1] + mod_play + wall_t, 2.0]);
        translate([-mod_play - wall_t, -mod_play - wall_t, 1.8])
            cube([atom_size[0] - 0.5 + mod_play + wall_t, atom_size[1] + mod_play + wall_t, ped_h + 0.2]);
        translate([0, 0, 2.0 + ped_h - 0.5])
            datum_l_walls(atom_size[0], atom_size[1], 7.0);
        translate([atom_size[0], atom_size[1] / 2, 1.8])
            vertical_flex_tab(total_h = ped_h + 6.7, seat_z = ped_h + 0.2, tab_w = 9.0, tab_t = 1.2);
    }
    // 2. ISO 7380 M3x10 button-head test plate (same 6.0 mm stack as weighing plate boss + disc;
    //    one hole wide-down like on the print bed, one wide-up so you can inspect the bridge)
    translate([38, 0, 0]) difference() {
        cube([24, 24, plate_boss_h + plate_t]);
        translate([6, 6, 0]) m3_iso7380_cut(plate_boss_h + plate_t, m3_cb_plate, from_bottom = true);
        translate([18, 18, 0]) m3_iso7380_cut(plate_boss_h + plate_t, m3_cb_plate, from_bottom = false);
    }
    // 3. Cone collet socket (through-hole, zero overhang) + loose pin
    translate([76, 12, 0]) difference() {
        cylinder(d = 22, h = 6.0, $fn = 48);
        translate([0, 0, -e]) cylinder(d = cone_hole_d, h = 6.0 + 2 * e, $fn = 48);
    }
    translate([104, 12, 0]) {
        cylinder(d = 22, h = 2.0, $fn = 48);
        // cone_pin_geom() sits at z = -cone_pin_h..0, so mirror([0,0,1]) puts its base at z = 0!
        translate([0, 0, 1.8]) mirror([0, 0, 1]) cone_pin_geom();
    }
}

// ---------- STAND-INS FOR VISUAL VERIFICATION (M5Stack units, plugs & 200 mm spool)

module grove_plug_horiz() {
    // HY2.0-4P plug sticking out ~11 mm
    color("gold") translate([-5, 0, -2.5]) cube([10, 11, 5]);
}

module standins() {
    // U177 Mini Scales + Grove plug at +Y
    color("dimgray") translate([-u177_w / 2, u177_y0, floor_t]) {
        cube([u177_w, u177_len, u177_base_h]);
        translate([0, 0, u177_base_h + u177_air]) cube([u177_w, u177_load_len, u177_load_h]);
    }
    translate([0, u177_y0 + u177_len, floor_t + 4]) grove_plug_horiz();

    // Unit NFC (U216) + Grove plug at +Y
    color("steelblue") translate([-tag_r - nfc_size[0] / 2, nfc_y0, nfc_ped_h])
        cube(nfc_size);
    translate([-tag_r, nfc_y0 + nfc_size[1], nfc_ped_h + 4]) grove_plug_horiz();

    // Hub U006 + input plug at +X + 3 vertical output plugs on top (11 mm plug)
    color("seagreen") translate([hub_pos[0], hub_pos[1], hub_floor_z])
        cube(hub_size);
    translate([hub_pos[0] + hub_size[0], hub_pos[1] + hub_size[1] / 2, hub_floor_z + 5])
        rotate([0, 0, -90]) grove_plug_horiz();
    for (x = [6, 16, 26])
        color("gold") translate([hub_pos[0] + x - 3, hub_pos[1] + 7, hub_floor_z + hub_size[2]])
            cube([6, 10, 11]);

    // AtomS3 Lite + USB-C plug (upper) & Grove plug (lower) facing -X (inward to centre bay!)
    color("darkorange") translate([atom_pos[0], atom_pos[1], atom_ped_h])
        cube(atom_size);
    // USB-C plug overmold pointing -X (into 38 mm open bay, then sweeps out rear slot)
    color("crimson") translate([atom_pos[0] - 20, atom_pos[1] + atom_size[1] / 2 - 5.5, atom_ped_h + 4.5])
        cube([20, 11, 5.5]);
    // Grove plug directly below USB-C pointing -X straight toward Hub input!
    translate([atom_pos[0], atom_pos[1] + atom_size[1] / 2, atom_ped_h + 1.5])
        rotate([0, 0, 90]) grove_plug_horiz();

    // Cable bridge in position on right floor
    color("slategray") translate([44, -18, floor_t + 7.0]) cable_bridge();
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
else if (part == "section_hub") difference() {
    assembly();
    translate([hub_pos[0] + hub_size[0] / 2, -150, -10]) cube([200, 320, 120]);
}
else if (part == "base") base();
else if (part == "plate") translate([0, 0, plate_top]) rotate([180, 0, 0]) plate();
else if (part == "cone") translate([0, 0, 12]) rotate([180, 0, 0]) cone();
else if (part == "cable_bridge") cable_bridge();
else if (part == "fit") fit_test();
