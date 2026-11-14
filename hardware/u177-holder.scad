// Screwless holder for the M5Stack Unit Mini Scales (U177): two round plates.
//
// part = "base"  bottom plate; a frame holds the unit's base block, pegs sit in its holes
// part = "top"   spool plate; its frame drops over the unit's load block from above
// part = "fit"   small test frame to check the fit before printing the plates
// part = "station"  bottom plate of the station: unit, NFC reader, hub and AtomS3 Lite
//
// Station: print station and top. Everything plugs together with Grove cables, nothing
// is soldered. The Unit NFC (U216) lies window up under the spool plate, right below the
// mark where the spool's tag belongs. AtomS3 Lite (C124) and Hub (U006) sit on a tongue
// that sticks out from under the spool plate, so the button stays reachable and the hub's
// upward plugs stay clear of the plate.
//
// The unit (from M5Stack's dimension drawing): base block 24 x 40 x 8 mm with the Grove
// socket at one short end, 4 mm air, then the load block 24 x 32 x 6 mm, flush with the
// other short end. Only the load block may touch the spool plate and only the base block
// the bottom plate. Both plates print flat side down without supports.
//
// Coordinates: unit across X (-12..12), along Y (0..40, Grove end at 40).

part = "fit";

unit_w = 24;
unit_len = 40;
load_len = 32;      // load block, from the end opposite the Grove socket
clearance = 0.00;   // per side; 0.15 wobbled, 0.00 fit best of 0.00/0.05/0.10

wall = 2.4;
base_wall_h = 4;    // half the base block; stays well below the 4 mm air gap
top_wall_h = 5;     // of the 6 mm load block; 3 mm let the plate sit loose
top_pegs = true;    // two pegs into the 4.85 mm holes 4 mm from the load block's end
peg_d = min(4.8, 4.6 + 2 * (0.15 - clearance));  // into the 4.85 mm holes
peg_h = 2.5;
peg_pos = [[-8, 4], [8, 4], [-8, 36], [8, 36]];
pegs = true;        // set false if the pegs do not match your unit

disc_d = 140;
disc_t = 4;

// Station. Coordinates: origin at the centre of the unit, unit along Y, Grove end
// towards +Y. The spool centre is the centre of the load block.
spool_y = load_len / 2 - unit_len / 2;
tag_r = 42;             // tag distance from the spool centre: hole radius 26 + 15 mm

// M5Stack parts, from their dimension drawings
nfc = [24, 48, 8];      // Unit NFC; Grove at one short end
nfc_window = 16.8;      // centre of the antenna window, from the end opposite the Grove
atom = [24, 24, 9.5];   // AtomS3 Lite; USB-C and Grove on the same edge
hub = [24, 32, 8];      // Hub; input at one short end, three outputs on the top face
part_wall_h = 3;
tongue = [64, 46];      // beyond the spool plate, towards +Y

hole_w = unit_w + 2 * clearance;
e = 0.01;

// Frame with side walls and one end wall at y = 0; open at y = len.
module frame(len, h) {
    difference() {
        translate([-hole_w / 2 - wall, -clearance - wall, 0])
            cube([hole_w + 2 * wall, len + clearance + wall, h]);
        translate([-hole_w / 2, -clearance, -e]) cube([hole_w, len + e, h + 2 * e]);
    }
}

module peg() {
    // Chamfered tip so it finds the hole
    cylinder(d = peg_d, h = peg_h - 0.6, $fn = 48);
    translate([0, 0, peg_h - 0.6]) cylinder(d1 = peg_d, d2 = peg_d - 1, h = 0.6, $fn = 48);
}

module base() {
    // Plate centred under the base block
    translate([0, unit_len / 2, 0]) cylinder(d = disc_d, h = disc_t, $fn = 180);
    // Open at the Grove end, so the cable and the socket stay free
    translate([0, 0, disc_t - e]) frame(unit_len, base_wall_h + e);
    if (pegs)
        for (p = peg_pos) translate([p[0], p[1], disc_t - e]) peg();
}

module top() {
    // Printed upside down: plate on the bed, frame pointing up. Centred over the load block.
    translate([0, load_len / 2, 0]) cylinder(d = disc_d, h = disc_t, $fn = 180);
    // Open at the end towards the Grove socket, so the load block length does not matter
    translate([0, 0, disc_t - e]) frame(load_len, top_wall_h + e);
    if (top_pegs)
        for (x = [-8, 8]) translate([x, 4, disc_t - e]) peg();
}

module fit() {
    // Thin floor with a window to look through, away from the peg
    difference() {
        translate([-hole_w / 2 - wall - 3, -clearance - wall - 3, 0])
            cube([hole_w + 2 * wall + 6, 14 + wall + 3, 1.2]);
        translate([-4, 3, -e]) cube([8, 8, 1.2 + 2 * e]);
        // Clearance engraved inside the frame, to tell the test prints apart
        translate([-3, 11.6, 0.7]) linear_extrude(1) text(str(clearance), size = 2.2, font = "Liberation Sans:style=Bold");
    }
    translate([0, 0, 1.2 - e]) frame(14, base_wall_h);
    if (pegs) translate([-8, 4, 1.2 - e]) peg();
}


module station() {
    tongue_y = spool_y + disc_d / 2 - 4;
    // Plate under the spool plate plus the tongue
    translate([0, spool_y, 0]) cylinder(d = disc_d, h = disc_t, $fn = 180);
    hull() {
        for (x = [-tongue[0] / 2 + 6, tongue[0] / 2 - 6])
            for (y = [tongue_y - 20, tongue_y + tongue[1] - 6])
                translate([x, y, 0]) cylinder(r = 6, h = disc_t, $fn = 48);
    }
    // Unit frame and pegs, open towards the Grove socket
    translate([0, -unit_len / 2, disc_t - e]) frame(unit_len, base_wall_h + e);
    if (pegs)
        for (p = peg_pos) translate([p[0], p[1] - unit_len / 2, disc_t - e]) peg();
    // Unit NFC along Y beside the unit, window under the tag mark, Grove towards +Y
    translate([-tag_r, spool_y - nfc_window, disc_t - e]) frame(nfc[1], part_wall_h + e);
    // Hub, input end towards +Y; AtomS3 Lite beside it, USB and Grove towards +Y
    translate([-(hub[0] / 2 + 4), tongue_y + 8, disc_t - e]) frame(hub[1], part_wall_h + e);
    translate([atom[0] / 2 + 4, tongue_y + tongue[1] - 6 - atom[1] + 0.5, disc_t - e])
        frame(atom[1] - 0.5, part_wall_h + e);
}

// Spool plate with the tag mark: a ring groove on the spool side at the tag position.
// Printed upside down and flipped over its Y axis, so the mark sits at +X in print.
module top_marked() {
    difference() {
        top();
        translate([tag_r, load_len / 2, -e]) difference() {
            cylinder(d = 22, h = 0.6, $fn = 64);
            translate([0, 0, -e]) cylinder(d = 19, h = 1, $fn = 64);
        }
    }
}

if (part == "base") base();
else if (part == "top") top_marked();
else if (part == "station") station();
else fit();
