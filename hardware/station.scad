// Spool station housing in three variants, with the same inside.
//
// variant = "lean"     least filament: a skeleton of pads and struts, a spoked plate
// variant = "solid"    closed round base with a pod for the Atom, plain plate
// variant = "premium"  tapered base under an overhanging plate, flat front, the Atom in an
//                      open backpack at the back, tag mark as an inlay in a second colour
//
// part = "assembly"  everything in place, with stand-ins for the M5Stack parts
// part = "exploded"  the same, pulled apart
// part = "section"   assembly cut through the scale and the NFC reader
// part = "front_section"  assembly cut through the middle, to see the Atom's press panel
// part = "base"      base, printed as it stands
// part = "plate"     spool plate, printed upside down
// part = "cone"      centring cone for the spool hole
// part = "inlay"     tag mark inlay (premium only), in a second colour
// part = "cable_insert"  narrows the cable notch for thin USB cables (solid, premium)
//
// In all variants the plate rests only on the load block of the Mini Scales unit, its rim
// 1 mm above overload stops of the base. The NFC reader sits on a pedestal just under the
// plate, below the tag mark, where the plate is thinner.
//
// Coordinates: origin at the centre of the plate, which is the centre of the load block.
// The scale unit lies along Y with its Grove socket towards +Y (back); -Y is the front.

variant = "solid";
part = "assembly";

// ---------- M5Stack parts, from their dimension drawings

unit_w = 24;
unit_len = 40;          // base block; Grove socket at the +Y end
unit_block_h = 8;
unit_air = 4;           // between base block and load block
load_len = 32;          // load block, flush with the -Y end of the unit
load_h = 6;
peg_pos_base = [[-8, 4], [8, 4], [-8, 36], [8, 36]];  // in the base block, from its -Y end
peg_pos_load = [[-8, 4], [8, 4]];                     // in the load block, from its -Y end
nfc = [24, 48, 8];      // Unit NFC; Grove at the +Y end
nfc_window = 16.8;      // antenna centre, from the -Y end
hub = [24, 32, 8];      // Hub; input at the +Y end, three outputs on top
atom = [24, 24, 9.5];   // AtomS3 Lite; USB-C and below it Grove on one edge, button on top

// Premium: the Atom lies in an open backpack behind the plate, button and LED on top, port
// edge facing out: USB-C plugs in freely from behind. Right behind the port edge a shaft
// takes the Grove cable down into a channel that leads into the base. The backpack is solid,
// shaft and channel have 45 degree roofs or none, so nothing needs support.
bp_h = 12;              // top of the backpack block; the Atom lies on it
bp_atom_y0 = 91;        // Atom pocket starts here, clear of the plate (radius 89)
bp_shaft = [12, 10];    // shaft for the Grove cable behind the port edge: width, depth
bp_channel = [8, 5];    // channel to the base: width, height of its sides under the roof
atom_hold_h = 5;        // walls that keep the Atom in place

// ---------- common dimensions

base_d = 170;
wall = 2.4;
floor_t = 2.4;
fit = 0.2;              // play per side around the M5Stack parts
unit_fit = 0.0;         // the scale unit sat firm with none (fit tests)
plate_t = 3;
plate_gap = 1.0;        // overload travel between plate and the stops of the base
nfc_gap = 1.5;          // between NFC reader and plate
tag_r = 42;             // tag mark from the centre: spool hole radius 26 + 16 mm
tag_skin = 1.6;         // plate left under the tag mark
peg_d = 4.8;
peg_h = 2.5;
foot_d = 10;

load_bottom = floor_t + unit_block_h + unit_air;
load_top = load_bottom + load_h;
plate_z = load_top + 9.6;       // underside of the plate; room for the hub's plugs
rim_h = plate_z - plate_gap;
nfc_top = plate_z - nfc_gap;

unit_y0 = -load_len / 2;        // -Y end of the unit
nfc_y0 = -nfc_window;           // -Y end of the NFC reader, antenna centre at y = 0
hub_pos = [40, -4];             // -Y end centre of the hub
pod_y0 = 86;                    // lean and solid: Atom behind the plate (radius 85)
e = 0.01;
$fn = 96;

// Premium
prem_bottom_d = 148;            // base tapers from this at the floor ...
prem_top_d = 170;               // ... to this under the plate
prem_plate_d = 178;             // plate overhangs the base: it seems to float
prem_front_y = -68;             // flat front face

// ---------- helpers

module rounded_box(size, r) {
    hull()
        for (x = [r, size[0] - r], y = [r, size[1] - r])
            translate([x, y, 0]) cylinder(r = r, h = size[2], $fn = 32);
}

// Walls around a footprint (x centred, y from 0), open at the +Y end when open_end
module pocket_walls(w, len, h, play, t = 2, open_end = true) {
    difference() {
        translate([-w / 2 - play - t, -play - t, 0])
            cube([w + 2 * (play + t), len + 2 * play + t + (open_end ? 0 : t), h]);
        translate([-w / 2 - play, -play, -e]) cube([w + 2 * play, len + 2 * play + (open_end ? t + 1 : 0), h + 2 * e]);
    }
}

module peg(d = peg_d, h = peg_h) {
    cylinder(d = d, h = h - 0.6, $fn = 48);
    translate([0, 0, h - 0.6]) cylinder(d1 = d, d2 = d - 1, h = 0.6, $fn = 48);
}

// Disc with chamfered edges
module chamfered_disc(d, h, top = 0, bottom = 0) {
    hull() {
        translate([0, 0, bottom]) cylinder(d = d, h = h - top - bottom, $fn = 180);
        cylinder(d = d - 2 * bottom, h = h - top, $fn = 180);
        translate([0, 0, bottom]) cylinder(d = d - 2 * top, h = h - bottom, $fn = 180);
    }
}

module strut(a, b, w = 10, h = floor_t) {
    hull() for (p = [a, b]) translate([p[0], p[1], 0]) cylinder(d = w, h = h, $fn = 32);
}

// ---------- the inside, the same in every variant

module scale_mount() {
    translate([0, unit_y0, floor_t - e]) {
        pocket_walls(unit_w, unit_len, 4, unit_fit);
        for (p = peg_pos_base) translate([p[0], p[1], 0]) peg();
    }
}

// NFC reader on a pedestal, window right under the tag mark. Open: four posts and a frame.
module nfc_pedestal(open = false) {
    ped_h = nfc_top - nfc[2];
    w = nfc[0] + 2 * (fit + 2);
    l = nfc[1] + fit + 2;
    translate([-tag_r, 0, 0]) {
        translate([-w / 2, nfc_y0 - fit - 2, 0]) difference() {
            cube([w, l, ped_h]);
            if (open) {
                // Posts at the corners, a frame on top
                translate([4, -e, -e]) cube([w - 8, l + 2 * e, ped_h - 2]);
                translate([-e, 4, -e]) cube([w + 2 * e, l - 8, ped_h - 2]);
            } else {
                for (i = [0 : 2]) translate([2, 2 + i * (l - 4) / 3, -e]) cube([w - 4, (l - 4) / 3 - 2, ped_h - 2]);
            }
        }
        translate([0, nfc_y0, ped_h - e]) pocket_walls(nfc[0], nfc[1], 3, fit);
    }
}

module hub_mount() {
    translate([hub_pos[0], hub_pos[1], floor_t - e]) pocket_walls(hub[0], hub[1], 4, fit);
}

module cable_guide() {
    for (x = [-4, 4]) translate([x, 0, 0]) cylinder(d = 3, h = 6, $fn = 24);
    translate([-5.5, -1.5, 6]) cube([11, 3, 1.2]);
}

module cable_guides() {
    for (p = [[-30, 40], [-12, 44], [12, 48], [28, 40]]) translate([p[0], p[1], floor_t - e]) cable_guide();
}

module inside() {
    scale_mount();
    nfc_pedestal(open = variant == "lean");
    hub_mount();
    if (variant != "lean") cable_guides();
}

// Cross-section of tunnel and wall opening: walls up to `side`, then a 45 degree roof
module house(w, side, bottom = 0) {
    polygon([[-w / 2, bottom], [w / 2, bottom], [w / 2, side], [0, side + w / 2], [-w / 2, side]]);
}

// ---------- lean: pads and struts

lean_feet = [[0, -80], [69.3, 40], [-69.3, 40]];   // with overload posts under the plate ring
lean_atom = [0, pod_y0 + atom[1] / 2];

module lean_base() {
    inside();
    // Pads under the parts
    translate([-unit_w / 2 - 4, unit_y0 - 4, 0]) cube([unit_w + 8, unit_len + 8, floor_t]);
    translate([hub_pos[0] - hub[0] / 2 - 4, hub_pos[1] - 4, 0]) cube([hub[0] + 8, hub[1] + 8, floor_t]);
    translate([-tag_r - nfc[0] / 2 - 4, nfc_y0 - 4, 0]) cube([nfc[0] + 8, nfc[1] + 8, floor_t]);
    // Struts from the centre to the feet, the reader, the hub and the Atom
    for (f = lean_feet) strut([0, 4], f);
    strut([0, 4], [-tag_r, 8]);
    strut([0, 4], [hub_pos[0], hub_pos[1] + 16]);
    strut([0, 24], lean_atom);
    // Feet with overload posts
    for (f = lean_feet) translate([f[0], f[1], 0]) {
        cylinder(d = 16, h = floor_t);
        cylinder(d = 8, h = rim_h);
    }
    // Atom cradle behind the plate: pad, low corners to hold it, ports towards the scale
    translate([0, pod_y0, 0]) {
        translate([-atom[0] / 2 - 4, -4, 0]) cube([atom[0] + 8, atom[1] + 8, floor_t]);
        translate([0, 0, floor_t - e]) difference() {
            pocket_walls(atom[0], atom[1], 4, fit, 2, false);
            translate([-atom[0] / 2 - 5, -5, -e]) cube([atom[0] + 10, 6, 10]);   // open towards the ports
        }
    }
}

module lean_plate() {
    ring = 9;
    difference() {
        union() {
            translate([0, 0, plate_z]) {
                // Outer ring and inner hub carry the spool flange
                difference() {
                    cylinder(d = base_d, h = plate_t, $fn = 180);
                    translate([0, 0, -e]) cylinder(d = base_d - 2 * ring, h = plate_t + 2 * e, $fn = 180);
                }
                cylinder(d = 64, h = plate_t);
                // Six spokes, one of them to the tag pad
                for (a = [0 : 60 : 300]) rotate([0, 0, a + 180]) translate([0, -4, 0]) cube([base_d / 2 - 2, 8, plate_t]);
                translate([-tag_r, 0, 0]) cylinder(d = 34, h = plate_t);
            }
            plate_boss();
        }
        plate_cuts();
        // Spare the hub's middle
        translate([0, 0, plate_z - e]) difference() {
            cylinder(d = 52, h = plate_t - 1.2 + e);
            cylinder(d = 16, h = plate_t);
            translate([-14, -18, 0]) cube([28, 36, plate_t]);
        }
    }
    plate_pegs();
}

// ---------- solid: closed round base, Atom in a pod behind the plate

usb_exit_angle = 50;    // cable exit in the round wall, degrees from +Y towards +X

module solid_outline(h) {
    cylinder(d = base_d, h = h, $fn = 180);
    translate([-(atom[0] / 2 + fit + wall), base_d / 2 - 12, 0])
        rounded_box([atom[0] + 2 * (fit + wall), pod_y0 + atom[1] + 2 * fit + wall - (base_d / 2 - 12), h], 4);
}

module solid_base() {
    pod_h = floor_t + atom[2];
    difference() {
        union() {
            // Floor with a chamfered foot edge
            hull() {
                cylinder(d = base_d - 3, h = e, $fn = 180);
                translate([0, 0, 1.5]) cylinder(d = base_d, h = floor_t - 1.5, $fn = 180);
            }
            solid_outline(floor_t);
            difference() {
                cylinder(d = base_d, h = rim_h, $fn = 180);
                translate([0, 0, -e]) cylinder(d = base_d - 2 * wall, h = rim_h + 2 * e, $fn = 180);
            }
            // Pod wall, as high as the Atom so its top with the button stays free
            difference() {
                solid_outline(pod_h);
                translate([0, 0, -e]) cylinder(d = base_d - e, h = pod_h + 2 * e, $fn = 180);
                translate([-atom[0] / 2 - fit, pod_y0 - 20, floor_t]) cube([atom[0] + 2 * fit, atom[1] + 2 * fit + 20, pod_h]);
            }
        }
        // Passage from the pod into the base for the USB-C and Grove plugs
        translate([-atom[0] / 2 - fit, base_d / 2 - 2 * wall - 6, floor_t]) cube([atom[0] + 2 * fit, 20, atom[2] + 3]);
        // USB cable exit in the round wall
        rotate([0, 0, -usb_exit_angle]) usb_notch(base_d / 2);
        feet_recesses(base_d / 2 - 14);
    }
    inside();
}

module solid_plate() {
    difference() {
        union() {
            translate([0, 0, plate_z]) chamfered_disc(base_d, plate_t, top = 1.2);
            plate_boss();
        }
        plate_cuts();
    }
    plate_pegs();
}

// ---------- premium: tapered base, flat front, Atom inside behind a press panel

module prem_shell(inset = 0, h = rim_h) {
    // Tapered round body cut flat at the front
    intersection() {
        cylinder(d1 = prem_bottom_d - 2 * inset, d2 = prem_top_d - 2 * inset, h = h, $fn = 180);
        translate([-200, prem_front_y + inset, -1]) cube([400, 400, h + 2]);
    }
}

module prem_base() {
    difference() {
        union() {
            difference() {
                prem_shell();
                translate([0, 0, floor_t]) prem_shell(inset = wall, h = rim_h);
            }
            backpack();
        }
        backpack_cuts();
        // Shadow line around the body
        translate([0, 0, rim_h - 7]) difference() {
            cylinder(d = prem_top_d + 2, h = 1.2, $fn = 180);
            translate([0, 0, -e]) cylinder(d = prem_bottom_d + (prem_top_d - prem_bottom_d) * (rim_h - 7) / rim_h - 1.6, h = 2, $fn = 180);
        }
        feet_recesses(prem_bottom_d / 2 - 12);
    }
    inside();
}

// Backpack: a tongue that grows out of the back of the base, with the same taper. The Atom
// is sunk into it and stands 2 mm proud; a rounded bay behind its port edge takes the plugs,
// a shaft in the floor of the bay takes the Grove cable down into the base.
bp_atom_y1 = bp_atom_y0 + atom[1] + fit;            // port edge
bp_bay_len = 16;                                     // bay behind the port edge
bp_y1 = bp_atom_y1 + bp_bay_len + 4;                 // back end of the tongue
bp_w = atom[0] + 2 * fit + 2 * 5;                    // tongue width at the top
bp_top = bp_h + atom[2] - 2;                         // tongue top; the Atom stands 2 mm proud

// Footprint: the round base plus a tongue of constant width with round back corners, joined
// by a fillet; only the part outside the base shows.
bp_fillet = 14;
module tongue_2d(inset = 0) {
    offset(r = -inset) offset(r = -bp_fillet) offset(r = bp_fillet) union() {
        circle(d = prem_bottom_d, $fn = 180);
        hull() {
            translate([-bp_w / 2, prem_bottom_d / 2 - 20]) square([bp_w, 1]);
            for (x = [-bp_w / 2 + 10, bp_w / 2 - 10]) translate([x, bp_y1 - 10]) circle(r = 10, $fn = 64);
        }
    }
}

module backpack() {
    difference() {
        // Upright sides from the filleted footprint; round edge on top
        union() {
            linear_extrude(bp_top - 1.5) tongue_2d(0);
            translate([0, 0, bp_top - 1.5 - e]) linear_extrude(0.75 + e) tongue_2d(0.25);
            translate([0, 0, bp_top - 0.75 - e]) linear_extrude(0.75 + e) tongue_2d(0.75);
        }
        // Keep the inside of the base free
        translate([0, 0, floor_t]) prem_shell(inset = wall, h = rim_h);
    }
}

module backpack_cuts() {
    // Pocket the Atom sinks into, open towards the bay
    translate([-atom[0] / 2 - fit, bp_atom_y0, bp_h]) rounded_box([atom[0] + 2 * fit, atom[1] + fit + 1, 20], 1.5);
    // Bay behind the port edge for the USB-C and Grove plugs, open at the back
    translate([-9, bp_atom_y1 - 1, bp_h]) rounded_box([18, bp_bay_len + 20, 20], 3);
    // Shaft in the floor of the bay, down to the channel
    translate([-bp_shaft[0] / 2, bp_atom_y1 + 1, floor_t]) rounded_box([bp_shaft[0], bp_shaft[1], bp_h], 2);
    // Channel from the shaft through the round wall into the base, 45 degree roof
    translate([0, bp_atom_y1 + 1 + bp_shaft[1], floor_t]) rotate([90, 0, 0])
        linear_extrude(bp_atom_y1 + 1 + bp_shaft[1] - (prem_bottom_d / 2 - 2 * wall - 6))
            house(bp_channel[0], bp_channel[1], bottom = -e);
}

module prem_plate() {
    difference() {
        union() {
            translate([0, 0, plate_z]) chamfered_disc(prem_plate_d, plate_t + 0.5, top = 1.0, bottom = 1.5);
            plate_boss();
        }
        plate_cuts(plate_t + 0.5);
        // Pocket for the inlay ring
        translate([-tag_r, 0, plate_z + plate_t + 0.5 - 0.8]) difference() {
            cylinder(d = 26, h = 1);
            translate([0, 0, -e]) cylinder(d = 18, h = 1.2);
        }
    }
    plate_pegs();
}

module prem_inlay() {
    difference() {
        cylinder(d = 26 - 0.3, h = 0.8);
        translate([0, 0, -e]) cylinder(d = 18 + 0.3, h = 1);
    }
}

// ---------- plate parts shared by the variants

module plate_boss() {
    boss_w = unit_w + 2 * 2.4;
    translate([-boss_w / 2, unit_y0 - 2.4, load_top]) cube([boss_w, load_len + 2.4, plate_z - load_top + e]);
    translate([0, unit_y0, load_top - 5]) pocket_walls(unit_w, load_len, 5 + e, unit_fit, 2.4);
}

module plate_cuts(t = plate_t) {
    // Thinner under the tag mark, so the reader reaches the tag
    translate([-tag_r, 0, plate_z - e]) cylinder(d = 34, h = t - tag_skin + e);
    // Tag mark: ring groove on top (premium: the inlay pocket instead)
    if (variant != "premium")
        translate([-tag_r, 0, plate_z + t - 0.4]) difference() {
            cylinder(d = 24, h = 1);
            translate([0, 0, -e]) cylinder(d = 20, h = 1.2);
        }
    // Socket for the centring cone
    translate([0, 0, plate_z + t - 6]) cylinder(d = 8.4, h = 6 + e, $fn = 48);
}

module plate_pegs() {
    for (p = peg_pos_load) translate([p[0], unit_y0 + p[1], load_top + e]) mirror([0, 0, 1]) peg();
}

// Cable exit open to the bottom: the cable is pressed in from below, no plug has to pass. A
// channel through the floor leads it down to the table. Sized for the thickest cable; the
// insert narrows it for thin ones.
usb_cable_d = 7.0;              // thickest USB cable
usb_thin_d = 4.0;               // thin cable, held by the insert
usb_notch_w = usb_cable_d + 0.5;
usb_notch_h = usb_cable_d + 2;
module usb_notch(r) {
    w = usb_notch_w;
    translate([-w / 2, r - wall - 22, -e]) cube([w, 40, usb_notch_h]);
    // Funnel inside, so the cable finds the channel
    translate([0, r - wall - 22, -e]) cylinder(d = w + 4, h = floor_t + 2 * e, $fn = 32);
}

// Clamped into the floor channel just inside the wall; holds a thin cable
module cable_insert() {
    difference() {
        cube([usb_notch_w - 0.3, 6, usb_notch_h - 0.3]);
        translate([(usb_notch_w - 0.3 - (usb_thin_d + 0.6)) / 2, -e, -e]) cube([usb_thin_d + 0.6, 6 + 2 * e, usb_thin_d + 1]);
    }
}

module feet_recesses(r) {
    for (a = [45, 135, 225, 315]) rotate([0, 0, a]) translate([0, r, -e]) cylinder(d = foot_d, h = 1 + e);
}

// ---------- cone

module cone() {
    // Seats spool holes from 52 to 56 mm; the spool lies on the plate, not on the cone
    difference() {
        union() {
            cylinder(d = 51.5, h = 3);
            translate([0, 0, 3 - e]) cylinder(d1 = 51.5, d2 = 42, h = 9);
        }
        if (variant == "lean") translate([0, 0, 1.6]) cylinder(d1 = 48, d2 = 38.6, h = 10.4 + e);
    }
    translate([0, 0, -5]) cylinder(d = 8, h = 5 + e, $fn = 48);
}

// ---------- dispatch

module base() {
    if (variant == "lean") lean_base();
    else if (variant == "premium") prem_base();
    else solid_base();
}

module plate() {
    if (variant == "lean") lean_plate();
    else if (variant == "premium") prem_plate();
    else solid_plate();
}

plate_top = plate_z + plate_t + (variant == "premium" ? 0.5 : 0);

// Stand-ins for the M5Stack parts
module parts() {
    color("dimgray") translate([-unit_w / 2, unit_y0, floor_t]) {
        cube([unit_w, unit_len, unit_block_h]);
        translate([0, 0, unit_block_h + unit_air]) cube([unit_w, load_len, load_h]);
    }
    color("steelblue") translate([-tag_r - nfc[0] / 2, nfc_y0, nfc_top - nfc[2]]) cube(nfc);
    color("seagreen") translate([hub_pos[0] - hub[0] / 2, hub_pos[1], floor_t]) cube(hub);
    color("darkorange")
        if (variant == "premium") translate([-atom[0] / 2, bp_atom_y0, bp_h]) cube(atom);
        else translate([-atom[0] / 2, pod_y0, floor_t]) cube(atom);
}

module assembly(lift = 0) {
    color(variant == "premium" ? "#3a3d42" : "gainsboro") base();
    parts();
    translate([0, 0, lift]) {
        color(variant == "premium" ? "#e9e6df" : "lightsteelblue", lift > 0 ? 1 : 0.6) plate();
        if (variant == "premium") color("#c8a35a") translate([-tag_r, 0, plate_top - 0.8 + e]) prem_inlay();
        else color("white") translate([-tag_r, 0, plate_top]) cylinder(d = 20, h = 0.6);
    }
    color(variant == "premium" ? "#3a3d42" : "tan") translate([0, 0, plate_top + 1.6 * lift]) cone();
}

if (part == "assembly") assembly();
else if (part == "exploded") assembly(lift = 45);
else if (part == "section") difference() {
    assembly();
    translate([-200, 0, -10]) cube([400, 200, 100]);
}
else if (part == "front_section") difference() {
    assembly();
    translate([0, -200, -10]) cube([200, 400, 100]);
}
else if (part == "base") base();
else if (part == "plate") translate([0, 0, plate_top]) rotate([180, 0, 0]) plate();
// Upside down: the flat top on the bed, the peg pointing up
else if (part == "cone") translate([0, 0, 12]) rotate([180, 0, 0]) cone();
else if (part == "inlay") prem_inlay();
else if (part == "cable_insert") rotate([90, 0, 0]) cable_insert();
