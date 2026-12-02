#!/usr/bin/env python3
"""Pack the rendered STL files into ready-to-slice 3MF projects.

Usage: make_3mf.py <stl dir> <out dir>

Writes two files with every part and the per-part settings from PRINTING.md
stored as per-object settings:

  spoolstation-prusaslicer.3mf   PrusaSlicer (Metadata/Slic3r_PE_model.config); works
                                 with any printer and filament profile the user picks
  spoolstation-bambu-p2s.3mf     Bambu Studio / OrcaSlicer project for a Bambu Lab P2S
                                 with 0.4 mm nozzle and Bambu PETG Basic, one plate per
                                 group of parts. Bambu Studio only reads settings and
                                 plates from its own projects, so the printer, process and
                                 filament settings come from hardware/bambu/project_settings.config,
                                 saved from Bambu Studio. Other printers with a 256 x 256 mm
                                 bed can switch the printer after opening.

Only the Python standard library is used.
"""

import struct
import sys
import uuid
import zipfile
from pathlib import Path
from xml.sax.saxutils import quoteattr

# Base settings for every part (PRINTING.md), then the changes per part.
# Keys: (PrusaSlicer, Bambu Studio / OrcaSlicer).
BASE = {
    "layer_height": ("0.2", "0.2"),
    "walls": ("3", "3"),
    "top": ("4", "4"),
    "bottom": ("4", "4"),
    "infill_density": ("15%", "15%"),
    "infill_pattern": ("gyroid", "gyroid"),
    "support": ("0", "0"),
    "brim": ("0", "no_brim"),
}
KEYS = {
    "layer_height": ("layer_height", "layer_height"),
    "walls": ("perimeters", "wall_loops"),
    "top": ("top_solid_layers", "top_shell_layers"),
    "bottom": ("bottom_solid_layers", "bottom_shell_layers"),
    "infill_density": ("fill_density", "sparse_infill_density"),
    "infill_pattern": ("fill_pattern", "sparse_infill_pattern"),
    "support": ("support_material", "enable_support"),
    "brim": ("brim_width", "brim_type"),
    "bottom_pattern": ("bottom_fill_pattern", "bottom_surface_pattern"),
}
PARTS = [
    ("base", {"top": ("5", "5"), "bottom": ("5", "5")}),
    ("plate", {"bottom_pattern": ("hilbertcurve", "hilbertcurve")}),
    ("cone", {"walls": ("4", "4")}),
    ("cover", {}),
    ("cable_bridge", {}),
]
GAP = 10.0  # mm between parts in the row they are placed in (PrusaSlicer)

# Bambu project: one plate per group, positions of the part centres on a 256 x 256 mm bed
BED = 256.0
PLATES = [
    ("base", [("base", 128, 128)]),
    ("plate", [("plate", 128, 128)]),
    ("small parts", [("cover", 128, 178), ("cone", 88, 78), ("cable_bridge", 168, 78)]),
]
PLATE_GAP = 1.0 / 5.0  # Bambu Studio lays plates out with a gap of a fifth of the bed
NS = uuid.UUID("6f1c7c52-5b1e-4f3e-9a51-53706f6f6c73")


def read_stl(path):
    """Return (vertices, triangles) of an ASCII or binary STL, vertices deduplicated."""
    data = path.read_bytes()
    facets = []
    if data[:5] == b"solid" and b"facet" in data[:1024]:
        coords = []
        for line in data.decode("ascii", "replace").splitlines():
            parts = line.split()
            if parts and parts[0] == "vertex":
                coords.append(tuple(float(v) for v in parts[1:4]))
        facets = [coords[i:i + 3] for i in range(0, len(coords) - len(coords) % 3, 3)]
    else:
        (count,) = struct.unpack_from("<I", data, 80)
        for i in range(count):
            v = struct.unpack_from("<12f", data, 84 + i * 50)
            facets.append([v[3:6], v[6:9], v[9:12]])
    index, vertices, triangles = {}, [], []
    for facet in facets:
        tri = []
        for v in facet:
            key = tuple(round(c, 5) for c in v)
            if key not in index:
                index[key] = len(vertices)
                vertices.append(key)
            tri.append(index[key])
        if len(set(tri)) == 3:
            triangles.append(tri)
    if not triangles:
        raise SystemExit(f"{path}: no triangles")
    return vertices, triangles


def centre(vertices):
    """Move the mesh so its footprint is centred on the origin and it stands on z = 0."""
    xs, ys, zs = zip(*vertices)
    cx, cy, z0 = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2, min(zs)
    moved = [(x - cx, y - cy, z - z0) for x, y, z in vertices]
    return moved, max(xs) - min(xs)


def mesh_xml(vertices, triangles):
    out = ["<mesh><vertices>"]
    out += [f'<vertex x="{x:.5f}" y="{y:.5f}" z="{z:.5f}"/>' for x, y, z in vertices]
    out.append("</vertices><triangles>")
    out += [f'<triangle v1="{a}" v2="{b}" v3="{c}"/>' for a, b, c in triangles]
    out.append("</triangles></mesh>")
    return "".join(out)


CONTENT_TYPES = """<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
 <Default Extension="config" ContentType="text/xml"/>
</Types>
"""
RELS = """<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"""


def settings(changes, which):
    merged = dict(BASE, **changes)
    return [(KEYS[k][which], v[which]) for k, v in merged.items()]


def model_xml(objects):
    """The 3MF core model: one object per part, placed in a row along x."""
    items, resources, x = [], [], 0.0
    for oid, (name, vertices, triangles, width) in enumerate(objects, start=1):
        resources.append(f'<object id="{oid}" name={quoteattr(name)} type="model">{mesh_xml(vertices, triangles)}</object>')
        tx = x + width / 2
        items.append(f'<item objectid="{oid}" transform="1 0 0 0 1 0 0 0 1 {tx:.3f} 0 0" printable="1"/>')
        x += width + GAP
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">\n'
        '<metadata name="Title">Spoolstation</metadata>\n'
        f'<resources>{"".join(resources)}</resources>\n'
        f'<build>{"".join(items)}</build>\n'
        "</model>\n"
    )


def prusa_config(objects):
    out = ['<?xml version="1.0" encoding="UTF-8"?>', "<config>"]
    for oid, (name, _, triangles, _) in enumerate(objects, start=1):
        changes = dict(PARTS)[name]
        out.append(f' <object id="{oid}" instances_count="1">')
        out.append(f'  <metadata type="object" key="name" value={quoteattr(name)}/>')
        for key, value in settings(changes, 0):
            out.append(f'  <metadata type="object" key="{key}" value={quoteattr(value)}/>')
        out.append(f'  <volume firstid="0" lastid="{len(triangles) - 1}">')
        out.append(f'   <metadata type="volume" key="name" value={quoteattr(name)}/>')
        out.append('   <metadata type="volume" key="volume_type" value="ModelPart"/>')
        out.append("  </volume>")
        out.append(" </object>")
    out.append("</config>")
    return "\n".join(out) + "\n"


def plate_origin(index, count):
    """Where Bambu Studio puts plate <index> (0-based) when there are <count> plates."""
    cols = 1
    while cols * cols < count:
        cols += 1
    row, col = divmod(index, cols)
    stride = BED * (1 + PLATE_GAP)
    return col * stride, -row * stride


def bambu_files(objects, project_settings):
    """The files of a Bambu Studio project: model, one file per object, settings and plates."""
    meshes = {name: (vertices, triangles) for name, vertices, triangles, _ in objects}
    ids = {}  # part name -> (outer object id, mesh object id, identify id)
    placement = {}  # part name -> (x, y, plate index)
    for index, (_, parts) in enumerate(PLATES):
        ox, oy = plate_origin(index, len(PLATES))
        for name, x, y in parts:
            placement[name] = (ox + x, oy + y, index)
    order = [name for name, _ in PARTS]
    for n, name in enumerate(order, start=1):
        ids[name] = (2 * n, 2 * n - 1, 100 + n)

    def uid(*parts):
        return str(uuid.uuid5(NS, "/".join(str(p) for p in parts)))

    head = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" '
        'xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" '
        'xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">\n'
    )
    files = {}
    resources, items, rels = [], [], []
    for name in order:
        outer, inner, _ = ids[name]
        vertices, triangles = meshes[name]
        path = f"3D/Objects/object_{outer // 2}.model"
        files[path] = (
            head + ' <metadata name="BambuStudio:3mfVersion">1</metadata>\n <resources>\n'
            f'  <object id="{inner}" p:UUID="{uid("mesh", name)}" type="model">{mesh_xml(vertices, triangles)}</object>\n'
            ' </resources>\n <build/>\n</model>\n'
        )
        rels.append(f' <Relationship Target="/{path}" Id="rel-{outer}" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>')
        resources.append(
            f'  <object id="{outer}" p:UUID="{uid("object", name)}" type="model">\n'
            f'   <components>\n    <component p:path="/{path}" objectid="{inner}" p:UUID="{uid("component", name)}" '
            'transform="1 0 0 0 1 0 0 0 1 0 0 0"/>\n   </components>\n  </object>'
        )
        x, y, _ = placement[name]
        items.append(
            f'  <item objectid="{outer}" p:UUID="{uid("item", name)}" '
            f'transform="1 0 0 0 1 0 0 0 1 {x:.3f} {y:.3f} 0" printable="1"/>'
        )
    files["3D/3dmodel.model"] = (
        head
        + ' <metadata name="Application">BambuStudio-02.09.02.62</metadata>\n'
        ' <metadata name="BambuStudio:3mfVersion">1</metadata>\n'
        ' <metadata name="Title">Spoolstation</metadata>\n'
        ' <resources>\n' + "\n".join(resources) + "\n </resources>\n"
        f' <build p:UUID="{uid("build")}">\n' + "\n".join(items) + "\n </build>\n</model>\n"
    )
    files["3D/_rels/3dmodel.model.rels"] = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">\n'
        + "\n".join(rels) + "\n</Relationships>\n"
    )

    out = ['<?xml version="1.0" encoding="UTF-8"?>', "<config>"]
    for name in order:
        outer, inner, _ = ids[name]
        triangles = meshes[name][1]
        out.append(f'  <object id="{outer}">')
        out.append(f'    <metadata key="name" value={quoteattr(name)}/>')
        out.append('    <metadata key="extruder" value="1"/>')
        for key, value in settings(dict(PARTS)[name], 1):
            out.append(f'    <metadata key="{key}" value={quoteattr(value)}/>')
        out.append(f'    <part id="{inner}" subtype="normal_part">')
        out.append(f'      <metadata key="name" value={quoteattr(name)}/>')
        out.append('      <metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>')
        out.append(f'      <metadata key="source_file" value="station-{name}.stl"/>')
        out.append('      <metadata key="source_object_id" value="0"/>')
        out.append('      <metadata key="source_volume_id" value="0"/>')
        out.append(f'      <mesh_stat face_count="{len(triangles)}" edges_fixed="0" degenerate_facets="0" facets_removed="0" facets_reversed="0" backwards_edges="0"/>')
        out.append("    </part>")
        out.append("  </object>")
    for index, (plate_name, parts) in enumerate(PLATES):
        out.append("  <plate>")
        out.append(f'    <metadata key="plater_id" value="{index + 1}"/>')
        out.append(f'    <metadata key="plater_name" value={quoteattr(plate_name)}/>')
        out.append('    <metadata key="locked" value="false"/>')
        out.append('    <metadata key="filament_map_mode" value="Auto For Flush"/>')
        out.append('    <metadata key="filament_maps" value="1"/>')
        for name, _, _ in parts:
            outer, _, identify = ids[name]
            out.append("    <model_instance>")
            out.append(f'      <metadata key="object_id" value="{outer}"/>')
            out.append('      <metadata key="instance_id" value="0"/>')
            out.append(f'      <metadata key="identify_id" value="{identify}"/>')
            out.append("    </model_instance>")
        out.append("  </plate>")
    out.append("  <assemble>")
    for name in order:
        outer = ids[name][0]
        x, y, _ = placement[name]
        out.append(f'   <assemble_item object_id="{outer}" instance_id="0" transform="1 0 0 0 1 0 0 0 1 {x:.3f} {y:.3f} 0" offset="0 0 0" />')
    out.append("  </assemble>")
    out.append("</config>")
    files["Metadata/model_settings.config"] = "\n".join(out) + "\n"
    files["Metadata/project_settings.config"] = project_settings
    return files


def write(path, model, config_name, config):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", CONTENT_TYPES)
        z.writestr("_rels/.rels", RELS)
        z.writestr("3D/3dmodel.model", model)
        z.writestr(f"Metadata/{config_name}", config)


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    stl_dir, out_dir = Path(sys.argv[1]), Path(sys.argv[2])
    out_dir.mkdir(parents=True, exist_ok=True)
    objects = []
    for name, _ in PARTS:
        vertices, triangles = read_stl(stl_dir / f"station-{name}.stl")
        vertices, width = centre(vertices)
        objects.append((name, vertices, triangles, width))
        print(f"{name}: {len(vertices)} vertices, {len(triangles)} triangles")
    model = model_xml(objects)
    write(out_dir / "spoolstation-prusaslicer.3mf", model, "Slic3r_PE_model.config", prusa_config(objects))
    project_settings = (Path(__file__).parent / "bambu" / "project_settings.config").read_text()
    with zipfile.ZipFile(out_dir / "spoolstation-bambu-p2s.3mf", "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", CONTENT_TYPES)
        z.writestr("_rels/.rels", RELS)
        for path, text in bambu_files(objects, project_settings).items():
            z.writestr(path, text)


if __name__ == "__main__":
    main()
