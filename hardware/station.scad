// Spool station housing in three variants, with the same inside.
//
// variant = "lean"     least filament: a skeleton of pads and struts, a spoked plate
// variant = "solid"    closed round base with a pod for the Atom, plain plate
// variant = "premium"  tapered base under an overhanging plate, flat front, the Atom inside,
//                      one opening at the back for the USB cable, tag mark as an inlay
//
// part = "assembly"  everything in place, with stand-ins for the M5Stack parts
// part = "exploded"  the same, pulled apart
// part = "section"   assembly cut through the scale and the NFC reader
// part = "front_section"  assembly cut through the middle, to see the Atom's press panel
// part = "base"      base, printed as it stands
// part = "plate"     spool plate, printed upside down
// part = "cone"      centring cone for the spool hole
// part = "inlay"     tag mark inlay (premium only), in a second colour
// part = "fit_base"  test piece: hub, Atom and NFC pockets and the USB opening, to print first
// part = "fit_plate" test piece: plate skirt and pegs over the load block
// part = "fit"       all test pieces on one bed
// part = "fit_cable" test piece (solid): floor and wall with the cable exit and the labyrinth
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
peg_pos_load = [for (x = [-8, 8]) for (y = [4, 28]) [x, y]];  // corner holes of the load block, from its -Y end; the middle rows hold screws
nfc = [24, 48, 8];      // Unit NFC; Grove at the +Y end
nfc_window = 16.8;      // antenna centre, from the -Y end
hub = [24, 32, 8];      // Hub; input at the +Y end, three outputs on top
atom = [24, 24, 9.5];   // AtomS3 Lite; USB-C and below it Grove on one edge, button on top

// Premium: the Atom lies inside on the floor, front right, its port edge towards the middle,
// so the USB-C and Grove plugs have room. The USB cable comes in through one opening low in
// the back wall that any USB-C plug passes; lift the plate off to plug it in. Zeroing works
// by pressing on the empty plate or from the web page (firmware), no button needed.
prem_atom_c = [32, -38];        // centre of the Atom
prem_usb_open = [15, 10];       // opening in the back wall: width, height; USB-C overmolds up to 13 x 8
atom_hold_h = 4;

// ---------- common dimensions

base_d = 170;
wall = 2.4;
floor_t = 2.4;
fit = -0.05;            // play per side around the M5Stack parts; 0.2 was loose, -0.05 the compromise (fit test 3)
unit_fit = 0.0;         // the scale unit sat firm with none in the base (fit test 1)
plate_fit = -0.1;       // plate skirt on the load block; 0.0 was loose (fit test 2)
cone_pin_d = 8;
cone_fit = 0.0;         // cone pin in the plate; -0.05 was very stiff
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

module inside() {
    scale_mount();
    nfc_pedestal(open = variant == "lean");
    hub_mount();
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
    // Labyrinth on the floor between the passage from the Atom and the cable exit
    funnel = (base_d / 2 - wall - usb_funnel_in) * [sin(usb_exit_angle), cos(usb_exit_angle)];
    passage = [0, base_d / 2 - 2 * wall - 6];
    to = passage - funnel;
    translate([funnel[0], funnel[1], floor_t - e]) rotate([0, 0, atan2(to[1], to[0]) + 90]) labyrinth();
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
        }
        prem_usb_cut();
        feet_recesses(prem_bottom_d / 2 - 12);
    }
    inside();
    prem_atom_holder();
}

// Opening low in the back wall for the USB cable; flat bottom, upright sides, 45 degree
// corners at the top, so it prints without support
module prem_usb_cut() {
    w = prem_usb_open[0];
    h = prem_usb_open[1];
    translate([0, prem_bottom_d / 2 + 10, floor_t]) rotate([90, 0, 0]) linear_extrude(30)
        polygon([[-w / 2, 0], [w / 2, 0], [w / 2, h - 4], [w / 2 - 4, h], [-w / 2 + 4, h], [-w / 2, h - 4]]);
}

// Atom holder on the floor, open towards the middle where the plugs go
module prem_atom_holder() {
    translate([prem_atom_c[0] + atom[1] / 2, prem_atom_c[1], floor_t - e]) rotate([0, 0, 90])
        translate([0, 0, 0]) pocket_walls(atom[0], atom[1], atom_hold_h, fit);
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
    translate([0, unit_y0, load_top - 5]) pocket_walls(unit_w, load_len, 5 + e, plate_fit, 2.4);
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
    translate([0, 0, plate_z + t - 6]) cylinder(d = cone_pin_d + 2 * cone_fit, h = 6 + e, $fn = 48);
}

module plate_pegs() {
    for (p = peg_pos_load) translate([p[0], unit_y0 + p[1], load_top + e]) mirror([0, 0, 1]) peg();
}

// Cable exit open to the bottom: the cable is pressed in from below, no plug has to pass. A
// channel through the floor leads it down to the table. Sized for the thickest cable; any
// thinner one is held by the labyrinth in front of it, not by the channel.
usb_cable_d = 7.0;              // thickest USB cable
usb_notch_w = usb_cable_d + 0.5;
usb_notch_h = usb_cable_d + 2;
usb_funnel_in = 22;             // funnel inside the wall, from the wall's inner face
module usb_notch(r) {
    w = usb_notch_w;
    translate([-w / 2, r - wall - usb_funnel_in, -e]) cube([w, 40, usb_notch_h]);
    // Funnel inside, so the cable finds the channel
    translate([0, r - wall - usb_funnel_in, -e]) cylinder(d = w + 4, h = floor_t + 2 * e, $fn = 32);
}

// Strain relief for any cable from 3 to 7 mm: staggered ribs on the floor that the cable is
// laid through in an S, so the bends hold it, not a clamp of one size. Ribs along -Y from the
// origin, which sits on the funnel; each rib reaches `lab_bite` past the cable's line.
lab_ribs = 3;
lab_first = 12;         // first rib from the funnel centre, its foot clear of the funnel
lab_pitch = 15;         // rib to rib; leaves 9 mm, room for a 7 mm cable to change sides
lab_t = 6;              // rib thickness, with round ends
lab_len = 13;
lab_h = 10;             // on the floor; the plate is far higher
lab_bite = 2.5;
// Straight flanks with a slight outward curve near the top, so the cable lies under a
// small lip and does not slide out upwards; at most about 20 degrees, printable without
// supports. Below the lip the gap between ribs stays as it was.
lab_lip = 0.8;
module rib() {
    r = lab_t / 2;
    // Height and radius of the rounded outline, from the foot (a fillet against breaking
    // off at the floor) up to the lip and its rounded top edge
    profile = [
        [0, r + 2], [2, r],
        [lab_h - 3.5, r], [lab_h - 2.6, r + 0.25 * lab_lip], [lab_h - 1.7, r + 0.6 * lab_lip],
        [lab_h - 0.8, r + lab_lip], [lab_h, r + 0.6 * lab_lip]
    ];
    for (i = [0 : len(profile) - 2]) hull() {
        outline(profile[i][1], profile[i][0]);
        outline(profile[i + 1][1], profile[i + 1][0] - e);
    }
    module outline(radius, z) {
        translate([0, 0, z]) hull() for (x = [r, lab_len - r]) translate([x, 0, 0]) cylinder(r = radius, h = e, $fn = 40);
    }
}
module labyrinth() {
    for (k = [0 : lab_ribs - 1]) {
        side = k % 2 == 0 ? 1 : -1;
        // From the outside in, so the tip ends lab_bite over the line
        translate([side * (lab_len - lab_bite), -(lab_first + k * lab_pitch), 0])
            mirror([side > 0 ? 1 : 0, 0, 0]) rib();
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
    translate([0, 0, -5]) cylinder(d = cone_pin_d, h = 5 + e, $fn = 48);
}

// ---------- test pieces: print these first, they hold the critical fits of the full parts

// Hub pocket, Atom holder, NFC frame and a stretch of wall with the USB opening, side by side
module fit_base() {
    t = 1.2;
    translate([-18, -6, 0]) cube([146, 60, t]);
    translate([0, 0, t - e]) pocket_walls(hub[0], hub[1], 4, fit);
    translate([34, 0, t - e]) pocket_walls(atom[0], atom[1], atom_hold_h, fit);
    translate([68, 0, t - e]) pocket_walls(nfc[0], nfc[1], 3, fit);
    // Socket for the cone's pin
    translate([101, 6, 0]) difference() {
        cylinder(d = 14, h = 6, $fn = 48);
        translate([0, 0, t]) cylinder(d = cone_pin_d + 2 * cone_fit, h = 6, $fn = 48);
    }
    // The pin stands apart from the plate, to be put into the socket
    translate([101, -16, 0]) {
        cylinder(d = 14, h = t, $fn = 48);
        translate([0, 0, t - e]) cylinder(d = cone_pin_d, h = 5 + e, $fn = 48);
    }
    // Wall with the USB opening, as in the back of the premium base
    if (variant == "premium") translate([92, 20, 0]) difference() {
        cube([34, wall, prem_usb_open[1] + 6]);
        translate([17, wall + 1, t]) rotate([90, 0, 0]) linear_extrude(wall + 2) {
            w = prem_usb_open[0];
            h = prem_usb_open[1];
            polygon([[-w / 2, 0], [w / 2, 0], [w / 2, h - 4], [w / 2 - 4, h], [-w / 2 + 4, h], [-w / 2, h - 4]]);
        }
    }
}

// Solid: a stretch of floor and wall with the cable exit and the labyrinth in front of it
module fit_cable() {
    l = usb_funnel_in + 4;                          // funnel to the wall's inner face, and a bit
    inner = lab_first + (lab_ribs - 1) * lab_pitch + lab_t / 2 + 5;   // past the last rib
    funnel_y = l + wall - wall - usb_funnel_in;
    difference() {
        union() {
            translate([-20, funnel_y - inner, 0]) cube([40, l - funnel_y + inner, floor_t]);
            translate([-20, l, 0]) cube([40, wall, usb_notch_h + 4]);
        }
        usb_notch(l + wall);
    }
    translate([0, funnel_y, floor_t - e]) labyrinth();
}

// Scale pocket with its pegs, as on the floor of the base
module fit_scale() {
    t = 1.2;
    translate([-unit_w / 2 - 4, -4, 0]) cube([unit_w + 8, unit_len + 8, t]);
    translate([0, 0, t - e]) {
        pocket_walls(unit_w, unit_len, 4, unit_fit);
        for (p = peg_pos_base) translate([p[0], p[1], 0]) peg();
    }
}

// Plate skirt and pegs that sit on the load block, low
module fit_plate() {
    t = 1.2;
    translate([-unit_w / 2 - 4, -4, 0]) cube([unit_w + 8, load_len + 8, t]);
    translate([0, 0, t - e]) {
        pocket_walls(unit_w, load_len, 5, plate_fit, 2.4);
        for (p = peg_pos_load) translate([p[0], p[1], 0]) peg();
    }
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
        if (variant == "premium") translate([prem_atom_c[0] - atom[1] / 2, prem_atom_c[1] - atom[0] / 2, floor_t]) cube(atom);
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
else if (part == "fit_base") fit_base();
else if (part == "fit") {
    fit_base();
    translate([40, 68, 0]) fit_plate();
    translate([105, 68, 0]) fit_scale();
    if (variant == "solid") translate([-6, 120, 0]) fit_cable();
}
// Cable exit test (solid): floor and wall with the channel, and the labyrinth
else if (part == "fit_cable") fit_cable();
// Upside down like the plate
else if (part == "fit_plate") fit_plate();

