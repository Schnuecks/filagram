// Screwless holder for a bar load cell: both ends sit in tight sockets.
//
// part = "base"  socket for the fixed end with a foot to clamp to a table
// part = "top"   socket for the free end with a round spool platform
// part = "fit"   short test socket to check the fit before printing the others
//
// The cell lies along X. Its small screw holes point up and down, the large oval hole
// runs through it sideways. Parts are oriented for printing without supports.

part = "fit";

cell_w = 12.7;      // across, side to side
cell_h = 12.7;      // top to bottom
cell_len = 80;
clearance = 0.15;   // per side; print the fit test first

socket_len = 20;    // must stop short of the oval hole
stop = 3;           // end wall that keeps the cell from sliding through
wall = 4;
lift = 10;          // air under the socket, so the free end hangs clear of the table
foot_w = 90;        // across the cell, room for a clamp on both sides
foot_t = 6;
gap = 5;            // air between the platform and the base socket
disc_d = 120;
disc_t = 5;

hole_w = cell_w + 2 * clearance;
hole_h = cell_h + 2 * clearance;
outer_w = hole_w + 2 * wall;
outer_h = hole_h + 2 * wall;
e = 0.01;

// Solid block with the cell socket, open at x = 0, closed by the stop wall behind it.
module socket(height_below = wall) {
    total = socket_len + stop;
    difference() {
        translate([0, -outer_w / 2, 0]) cube([total, outer_w, height_below + hole_h + wall]);
        translate([-e, -hole_w / 2, height_below]) cube([socket_len + e, hole_w, hole_h]);
        // Lead-in chamfer at the opening
        translate([-e, 0, height_below + hole_h / 2]) rotate([0, 90, 0])
            linear_extrude(height = 1.2, scale = hole_h / (hole_h + 1.6))
                square([hole_h + 1.6, hole_w + 1.6], center = true);
    }
}

module base() {
    total = socket_len + stop;
    socket(lift);
    // Foot for the clamp, with gussets against tipping
    translate([0, -foot_w / 2, 0]) cube([total, foot_w, foot_t]);
    for (side = [-1, 1]) hull() {
        translate([0, side * (outer_w / 2 - e) - 1.5, foot_t - e]) cube([total, 3, lift + hole_h / 2 - foot_t]);
        translate([0, side * (outer_w / 2 + 18) - 1.5, foot_t - e]) cube([total, 3, e]);
    }
}

// Built upside down: platform on the print bed, socket on top of it.
module top() {
    neck = gap + 3;
    total = socket_len + stop;
    // Platform centre sits above the middle of the cell; the free end rests against x = stop
    centre_x = stop + cell_len / 2;
    difference() {
        translate([centre_x, 0, 0]) cylinder(d = disc_d, h = disc_t, $fn = 180);
        // Shallow ring that marks the centre for a 52 mm spool hole
        translate([centre_x, 0, -e]) difference() {
            cylinder(d = 52.8, h = 0.4, $fn = 120);
            translate([0, 0, -e]) cylinder(d = 52, h = 0.5, $fn = 120);
        }
    }
    translate([0, -outer_w / 2, disc_t - e]) cube([total, outer_w, neck + e]);
    // Socket flipped upside down: open towards the cell middle, closed at x = total
    translate([0, 0, disc_t + neck - e + outer_h]) mirror([0, 0, 1]) mirror([1, 0, 0]) translate([-total, 0, 0]) socket();
}

module fit() {
    difference() {
        translate([0, -outer_w / 2, 0]) cube([12, outer_w, outer_h]);
        translate([-e, -hole_w / 2, wall]) cube([12 + 2 * e, hole_w, hole_h]);
    }
}

if (part == "base") base();
else if (part == "top") top();
else fit();
