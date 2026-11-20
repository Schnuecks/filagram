// Spool station housing in three variants, with the same inside.
//
// variant = "lean"     least filament: a skeleton of pads and struts, a spoked plate
// variant = "solid"    closed round base with a pod for the Atom, plain plate
// variant = "premium"  tapered base under an overhanging plate, flat front with the Atom
//                      behind a press panel, tag mark as an inlay in a second colour
//
// part = "assembly"  everything in place, with stand-ins for the M5Stack parts
// part = "exploded"  the same, pulled apart
// part = "section"   assembly cut through the scale and the NFC reader
// part = "front_section"  assembly cut through the middle, to see the Atom's press panel
// part = "base"      base, printed as it stands
// part = "plate"     spool plate, printed upside down
// part = "cone"      centring cone for the spool hole
// part = "inlay"     tag mark inlay (premium only), in a second colour
// part = "lens"      light pipe for the Atom's LED (premium only), in clear or white
// part = "cable_insert"  narrows the cable notch for thin USB cables (solid, premium)
// part = "atom_fit"  test piece: back wall with the Atom mount, to check the port openings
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

// Atom near the back wall: it lies on a pedestal with its port edge towards the wall, a gap
// in front of that edge. A tunnel leads from an opening in the wall to the USB-C socket: any
// cable plugs in from behind. The Grove plug sits under the USB plug; its cable drops in the
// gap and leaves through an opening low in a tunnel side. Tunnel and opening have 45 degree
// roofs and the pedestal is solid, so nothing needs support. Port heights are estimates
// (see part = "atom_fit").
atom_ped_h = 4;         // pedestal top above the floor; keeps the tunnel roof under the plate
atom_gap = 14;          // port edge to the inner face of the wall: Grove plug and its bend
atom_usb_z = 6.5;       // centre of the USB-C socket above the Atom's underside (estimate)
atom_usb_w = 16;        // tunnel and wall opening: wide enough for thick plugs ...
atom_usb_side = 4.5;    // ... and this high above the socket centre at the sides, then a roof
atom_tunnel_t = 1.6;
atom_hold_h = 5;        // walls that keep the Atom in place
atom_cable_exit = [9, 5];   // Grove cable exit low in each tunnel side: width, height to the roof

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
prem_tab = 14;                  // press panel over the Atom's button
prem_hinge = 1.2;               // panel hinge left after the groove from inside
lens_d = 4.8;                   // light pipe: flange behind the panel ...
lens_t = 1.4;
lens_tip_d = 2.8;               // ... and the tip that fills the hole, flush outside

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

// Atom mount in front of a wall whose inner face is the plane y = 0; the Atom lies towards -Y
// with its port edge at y = -atom_gap. Everything stands on z = 0 (top of the floor).
module atom_back_mount() {
    w = atom[0] + 2 * fit;
    d = atom[1] + fit;
    t = 2;
    edge = -atom_gap;
    side = atom_ped_h + atom_usb_z + atom_usb_side;
    tt = atom_tunnel_t;
    // Solid pedestal with walls left, right and behind; none at the port edge
    translate([-w / 2 - t, edge - d - t, 0]) {
        cube([w + 2 * t, d + t, atom_ped_h]);
        translate([0, 0, atom_ped_h - e]) {
            cube([t, d + t, atom_hold_h]);
            translate([w + t, 0, 0]) cube([t, d + t, atom_hold_h]);
            cube([w + 2 * t, t, atom_hold_h * 0.6]);
        }
    }
    // Tunnel from the wall to the USB socket, open below
    difference() {
        rotate([90, 0, 0]) linear_extrude(atom_gap + e)
            house(atom_usb_w + 2 * tt, side + tt * (sqrt(2) - 1));
        translate([0, e, 0]) rotate([90, 0, 0]) linear_extrude(atom_gap + 3 * e)
            house(atom_usb_w, side, bottom = -1);
        // Exits for the Grove cable, low in both sides
        for (sx = [-1, 1]) translate([sx * (atom_usb_w / 2 + tt / 2), -atom_gap / 2, 0]) rotate([90, 0, 90])
            linear_extrude(tt + 2, center = true) house(atom_cable_exit[0], atom_cable_exit[1], bottom = -1);
    }
}

// Opening in the wall for the USB-C plug; wall inner face at y = 0, outer towards +Y
module atom_usb_cut(wall_t) {
    translate([0, wall_t + 1, 0]) rotate([90, 0, 0]) linear_extrude(wall_t + 2)
        house(atom_usb_w, atom_ped_h + atom_usb_z + atom_usb_side, bottom = atom_ped_h + atom_usb_z - atom_usb_side);
}

// Test piece: a stretch of back wall with floor and the Atom mount
module atom_fit() {
    len = 60;
    h = rim_h - floor_t;    // as high as the wall of the base
    depth = atom_gap + atom[1] + 8;
    difference() {
        union() {
            translate([-len / 2, -depth, 0]) cube([len, depth + wall, floor_t]);
            translate([-len / 2, 0, 0]) cube([len, wall, floor_t + h]);
        }
        translate([0, 0, floor_t]) atom_usb_cut(wall);
        translate([len / 2 - 4, wall - 0.6, floor_t + h - 7]) rotate([90, 0, 180])
            linear_extrude(1) text("USB", size = 5, font = "Liberation Sans:style=Bold");
    }
    translate([0, 0, floor_t - e]) atom_back_mount();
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

// The Atom stands behind the front with its button face forwards; ports to +X
prem_atom = [0, prem_front_y + wall + fit];   // centre of its front face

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
        // Press panel: a tongue cut free on three sides, hinged at the bottom
        translate([-prem_tab / 2, prem_front_y - 1, floor_t + atom[1] / 2 - prem_tab / 2]) difference() {
            cube([prem_tab, wall + 2, prem_tab]);
            translate([0.8, -e, -1]) cube([prem_tab - 1.6, wall + 2 + 2 * e, prem_tab - 0.8 + 1]);
        }
        // Groove from inside along the bottom of the panel, so it bends there
        translate([-prem_tab / 2, prem_front_y + prem_hinge, floor_t + atom[1] / 2 - prem_tab / 2 - 1])
            cube([prem_tab, wall, 2]);
        // Light pipe through the middle of the panel: hole for its tip, seat for its flange.
        // The flange rests on the button, so the pipe also passes the press on.
        translate([0, prem_front_y - 1, floor_t + atom[1] / 2]) rotate([-90, 0, 0]) {
            cylinder(d = lens_tip_d + 0.2, h = wall + 2, $fn = 32);
            translate([0, 0, 1 + wall - lens_t]) cylinder(d = lens_d + 0.2, h = lens_t + 1, $fn = 48);
        }
        // Shadow line around the body
        translate([0, 0, rim_h - 7]) difference() {
            cylinder(d = prem_top_d + 2, h = 1.2, $fn = 180);
            translate([0, 0, -e]) cylinder(d = prem_bottom_d + (prem_top_d - prem_bottom_d) * (rim_h - 7) / rim_h - 1.6, h = 2, $fn = 180);
        }
        // USB-C cable exit at the back
        usb_notch(prem_bottom_d / 2);
        feet_recesses(prem_bottom_d / 2 - 12);
    }
    inside();
    // Atom holder: stands upright behind the press panel, ports to +X
    translate([prem_atom[0], prem_atom[1], floor_t - e]) difference() {
        translate([-atom[0] / 2 - fit - 2, 0, 0]) cube([atom[0] + 2 * fit + 4, atom[2] + 2 * fit + 2, 10]);
        translate([-atom[0] / 2 - fit, -e, -e]) cube([atom[0] + 2 * fit, atom[2] + 2 * fit, 11]);
        translate([atom[0] / 2 - 2, -e, -e]) cube([10, atom[2] + 2 * fit, 11]);   // open at the ports
    }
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

module prem_lens() {
    cylinder(d = lens_d, h = lens_t, $fn = 48);
    translate([0, 0, lens_t - e]) cylinder(d = lens_tip_d, h = wall - lens_t + e, $fn = 32);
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
    if (variant == "premium")
        color("white") translate([0, prem_front_y + wall, floor_t + atom[1] / 2]) rotate([90, 0, 0]) prem_lens();
    color("darkorange")
        if (variant == "premium") translate([-atom[0] / 2, prem_atom[1] + fit, floor_t]) cube([atom[0], atom[2], atom[1]]);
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
else if (part == "lens") prem_lens();
else if (part == "atom_fit") atom_fit();
else if (part == "cable_insert") rotate([90, 0, 0]) cable_insert();
