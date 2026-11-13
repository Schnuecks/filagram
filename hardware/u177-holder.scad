// Screwless holder for the M5Stack Unit Mini Scales (U177): two round plates.
//
// part = "base"  bottom plate; a frame holds the unit's base block, pegs sit in its holes
// part = "top"   spool plate; its frame drops over the unit's load block from above
// part = "fit"   small test frame to check the fit before printing the plates
// part = "box"   station variant: round box for the ESP32-S3 board and the PN5180 reader
// part = "lid"   station variant: bottom plate as the lid of the box, with a cable hole
//
// Station variant: print box, lid and top. The PN5180 lies antenna up right under the lid,
// beside the unit; the mark on the spool plate shows where the spool's tag belongs. The
// ESP32-S3 lies on two ledges with its USB sockets towards an opening in the wall. Both
// boards have their pins pointing down, Dupont cables plugged from below.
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
top_wall_h = 3;     // half the load block
peg_d = min(4.8, 4.6 + 2 * (0.15 - clearance));  // into the 4.85 mm holes
peg_h = 2.5;
peg_pos = [[-8, 4], [8, 4], [-8, 36], [8, 36]];
pegs = true;        // set false if the pegs do not match your unit

disc_d = 140;
disc_t = 4;

// Station variant. Box coordinates match the lid: origin at the centre of the unit,
// unit along Y, Grove end towards +Y. The spool centre is the centre of the load block.
lid_d = 150;
box_floor = 2;
box_wall = 3;           // below the ledge the lid rests on
rim = 2;                // around the lid
rim_h = 3;
box_h = 36;             // floor to the underside of the lid
spool_y = load_len / 2 - unit_len / 2;   // spool centre in box coordinates
tag_r = 42;             // tag distance from the spool centre: hole radius ~26 + 15 mm

pn_len = 70;
pn_w = 40;
pn_antenna = 42;        // antenna part at one end, header at the other
pn_top = 2.5;           // header plastic above the board, pressed by the lid
pcb_t = 1.6;
esp_len = 62.74;
esp_w = 25.4;
esp_lift = 26;          // room for Dupont plugs and their wires under the board
board_gap = 0.3;
usb_w = 28;             // both USB-C sockets
usb_h = 10;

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


// Lid: the bottom plate, larger, with a hole for the Grove cable beside the unit.
module lid() {
    difference() {
        union() {
            cylinder(d = lid_d, h = disc_t, $fn = 180);
            translate([0, -unit_len / 2, disc_t - e]) frame(unit_len, base_wall_h + e);
            if (pegs)
                for (p = peg_pos) translate([p[0], p[1] - unit_len / 2, disc_t - e]) peg();
        }
        translate([-31, unit_len / 2 + 1, -e]) cube([14, 10, disc_t + 2 * e]);
    }
}

// Where the boards sit, in box coordinates
pn_x0 = -tag_r - pn_antenna / 2;          // antenna end, centred under the tag circle
pn_y0 = spool_y - pn_w / 2;
pn_z = box_h - board_gap - pn_top - pcb_t; // underside of the PN5180 board
esp_x0 = -10;
esp_y0 = unit_len / 2 - 1;
esp_z = box_floor + esp_lift;

module box() {
    inner_r = lid_d / 2 - box_wall;
    difference() {
        union() {
            cylinder(d = lid_d + 2 * clearance + 2 * rim + 0.4, h = box_h + rim_h, $fn = 180);
        }
        // Inside below the ledge, and the seat for the lid above it
        translate([0, 0, box_floor]) cylinder(r = inner_r, h = box_h, $fn = 180);
        translate([0, 0, box_h]) cylinder(d = lid_d + 0.4, h = rim_h + e, $fn = 180);
        // Tunnel to the USB sockets
        translate([esp_x0 + esp_len - 1, esp_y0 + esp_w / 2 - usb_w / 2, esp_z - 2])
            cube([lid_d, usb_w, usb_h]);
    }
    // PN5180: two rails under the long edges of the antenna part, end wall at the antenna end
    for (y = [pn_y0 - board_gap - wall, pn_y0 + pn_w + board_gap])
        translate([pn_x0, y, box_floor - e]) cube([pn_antenna, wall, pn_z + pcb_t - box_floor + e]);
    for (y = [pn_y0, pn_y0 + pn_w - 3])
        translate([pn_x0, y, box_floor - e]) cube([pn_antenna, 3, pn_z - box_floor + e]);
    translate([pn_x0 - board_gap - wall, pn_y0 - board_gap - wall, box_floor - e])
        cube([wall, pn_w + 2 * board_gap + 2 * wall, pn_z + pcb_t - box_floor + e]);
    // ESP32-S3: ledges under both short ends, side guides, end wall away from USB
    for (x = [esp_x0, esp_x0 + esp_len - 3])
        translate([x, esp_y0, box_floor - e]) cube([3, esp_w, esp_lift + e]);
    for (x = [esp_x0, esp_x0 + esp_len - 6])
        for (y = [esp_y0 - board_gap - wall, esp_y0 + esp_w + board_gap])
            translate([x, y, box_floor - e]) cube([6, wall, esp_lift + pcb_t + 1 + e]);
    translate([esp_x0 - board_gap - wall, esp_y0 - board_gap - wall, box_floor - e])
        cube([wall, esp_w + 2 * board_gap + 2 * wall, esp_lift + pcb_t + 1 + e]);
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
else if (part == "box") box();
else if (part == "lid") lid();
else fit();
