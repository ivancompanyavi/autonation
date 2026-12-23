"""Builds the 3D game's models in Blender and exports them as glTF into crates/game3d/assets/models/.

The look is "clean industrial" (Ivan's pick, 2026-12-21): painted steel and corrugated cladding with
scanned CC0 textures (see textures.py), bevelled edges, pipes, bolts and railings. Every model is a
script, so a change is a code change: edit, run, commit the .gltf/.bin it writes.

What moves in the game (fans, arms, screens, people) is made inside `with part("move_...", pivot):`. This file
only says what the parts are; how they move is decided in `crates/client/src/motion.rs`, and a client test
checks that both name the same parts.

    pip install bpy==5.3.1 pillow numpy      # Blender as a Python module (Python 3.13)
    python crates/game3d/models/textures.py  # once, or after changing a surface
    python crates/game3d/models/build.py [name ...]

A model's origin is the centre of its footprint on the ground; its front (the output side) faces -Z
in glTF, as `crates/client/src/models.rs` expects. Parts are merged into one mesh per material, with
box-projected UVs in metres so the shared textures tile at real size.
"""
import fcntl
import json
import math
import os
import sys

import bpy  # noqa: I001 (bpy must come first: it makes bmesh importable)
import bmesh
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import backroom  # noqa: E402
import campus  # noqa: E402
import city  # noqa: E402
import library  # noqa: E402
import library.kit  # noqa: E402
import links  # noqa: E402
import plants  # noqa: E402
import room  # noqa: E402
import rounds  # noqa: E402
import shapes  # noqa: E402
from shapes import (Ctx, bollard, box, cable, cyl, desk, drum, flange, gauge, hazard_edge, lamp_wall, lattice,  # noqa: E402
                    limb, monitor, on_floor, pad, part, pipe, railing, robot, sphere, text, torus, tree, valve)

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.normpath(os.path.join(HERE, "..", "assets", "models"))
TEX = os.path.join(OUT, "textures")

# ---------------------------------------------------------------- materials

BELT_WIDTH = 1.2
# textured surfaces: metres per texture repeat, and the scan its normal map comes from
TEXTURED = {
    "cladding": (2.0, "corrugated_iron"), "teal": (1.5, "blue_metal_plate"), "dark": (1.5, "blue_metal_plate"),
    "yellow": (1.5, "blue_metal_plate"), "red": (1.5, "blue_metal_plate"), "white": (1.5, "blue_metal_plate"),
    "steel": (1.0, "blue_metal_plate"), "concrete": (4.0, "concrete_floor_worn_001"), "wood": (1.5, "wood_table_001"),
    "carpet": (1.5, "dirty_carpet"), "fabric": (1.2, "rough_linen"), "chair": (0.6, "rough_linen"),
    "hazard": (0.6, None), "brick": (2.0, "red_brick_03"),
    "asphalt": (4.0, "asphalt_02"), "paving": (3.0, "rectangular_paving"), "bark": (1.0, "bark_brown_02"),
    # what is seen from the pavement (library/)
    "stucco": (3.0, "white_stucco_02"), "stucco_rose": (3.0, "white_stucco_02"), "stucco_blue": (3.0, "white_stucco_02"),
    "stucco_green": (3.0, "white_stucco_02"), "stucco_dark": (3.0, "white_stucco_02"),
    "brick_dark": (2.0, "dark_brick_wall"), "brick_pale": (2.0, "white_sandstone_bricks_03"), "stone": (2.4, "large_sandstone_blocks_01"),
    "planks": (2.0, "dark_planks"), "cobble": (2.5, "cobblestone_floor_08"), "slabs": (3.0, "large_grey_tiles"),
    "checker": (2.4, "checkered_pavement_tiles"), "roof_tiles": (3.0, "clay_roof_tiles_02"), "marble": (2.0, "marble_01"),
    # walls with windows (scenery_textures.py): four floors by eight bays; they have no scan
    "front_glass": ((12.0, 14.0), None), "front_ribbon": ((12.0, 14.0), None), "front_brick": ((12.0, 14.0), None),
    "front_flats": ((12.0, 14.0), None),
    # a belt's running surface: the picture is one cell long and as wide as the belt, so it can scroll
    "belt": ((BELT_WIDTH, 4.0), None),
}
# flat surfaces: sRGB colour, metalness, roughness
FLAT = {
    "black": ((0.06, 0.065, 0.07), 0.3, 0.5), "rubber": ((0.13, 0.13, 0.14), 0.0, 0.7),
    "window": ((0.05, 0.09, 0.12), 0.5, 0.1),
    "shoe": ((0.05, 0.04, 0.04), 0.0, 0.5), "cardboard": ((0.62, 0.45, 0.26), 0.0, 0.85),
    "foliage": ((0.22, 0.38, 0.09), 0.0, 0.6), "foliage_dark": ((0.11, 0.21, 0.05), 0.0, 0.75),
    "leaf": ((0.25, 0.45, 0.18), 0.0, 0.7), "paper": ((0.92, 0.92, 0.9), 0.0, 0.8),
    "coal": ((0.05, 0.05, 0.05), 0.0, 0.9), "bug": ((0.70, 0.10, 0.08), 0.0, 0.35),
    "coffee": ((0.25, 0.14, 0.07), 0.0, 0.3), "pizza": ((0.85, 0.55, 0.20), 0.0, 0.8),
    "case_green": ((0.16, 0.55, 0.28), 0.0, 0.45), "case_red": ((0.78, 0.14, 0.10), 0.0, 0.45),
    "case_purple": ((0.36, 0.17, 0.68), 0.0, 0.4),
    "jacket_yellow": ((0.92, 0.70, 0.08), 0.0, 0.55), "jacket_blue": ((0.12, 0.35, 0.80), 0.0, 0.55),
    "tape_red": ((0.75, 0.10, 0.08), 0.0, 0.5), "sticky": ((0.98, 0.85, 0.25), 0.0, 0.85),
    "tarp": ((0.30, 0.36, 0.42), 0.0, 0.7), "leather": ((0.36, 0.17, 0.08), 0.0, 0.45),
    "pipe_red": ((0.62, 0.08, 0.05), 0.0, 0.4), "line_yellow": ((0.85, 0.62, 0.08), 0.0, 0.7),
    "road_white": ((0.78, 0.78, 0.75), 0.0, 0.7), "gravel": ((0.42, 0.40, 0.37), 0.0, 0.95),
    "paint_red": ((0.55, 0.07, 0.05), 0.1, 0.3), "paint_blue": ((0.07, 0.16, 0.36), 0.1, 0.3), "paint_green": ((0.10, 0.25, 0.16), 0.1, 0.3),
    "paint_silver": ((0.62, 0.64, 0.66), 0.4, 0.3), "tyre": ((0.05, 0.05, 0.05), 0.0, 0.8),
    "plaster": ((0.86, 0.85, 0.82), 0.0, 0.85), "brass": ((0.80, 0.58, 0.22), 1.0, 0.25),
}
# plants and hills: their colour is in the mesh, corner by corner (plants.py); roughness
TINTED = {"blades": 0.8, "hills": 1.0}
# pictures with holes in them: roughness
CUTOUT = {"leaves": 0.7}
# see-through surfaces: sRGB colour, roughness, opacity
CLEAR = {"glass": ((0.62, 0.74, 0.76), 0.08, 0.16)}
GLOW = {
    "glow_cyan": (0.2, 0.85, 1.0), "glow_green": (0.2, 1.0, 0.4), "glow_amber": (1.0, 0.55, 0.1),
    "glow_white": (1.0, 0.95, 0.85), "glow_red": (1.0, 0.12, 0.08), "glow_purple": (0.6, 0.3, 1.0),
    "glow_lamp": (1.0, 0.86, 0.66), "glow_neon": (0.25, 0.95, 1.0), "glow_fire": (1.0, 0.32, 0.05),
    "glow_cool": (0.86, 0.94, 1.0),
    # the lit background of a screen, behind what it shows
    "screen_cyan": (0.02, 0.10, 0.16), "screen_green": (0.02, 0.12, 0.05), "screen_red": (0.16, 0.03, 0.02),
    "screen_purple": (0.08, 0.03, 0.16),
}
# how strongly they glow (the lamps and the neon outshine a status light)
GLOW_STRENGTH = {"glow_lamp": 14.0, "glow_neon": 6.0, "glow_fire": 9.0, "glow_cool": 12.0, "screen_cyan": 2.0, "screen_green": 2.0,
                 "screen_red": 2.0, "screen_purple": 2.0}
# surfaces that collect grime toward the ground on buildings (baked into vertex colours)
GRIMY = {"cladding", "teal", "dark", "yellow", "red", "white", "steel"}

_mats = {}
_images = {}


def lin(c):
    return tuple(x ** 2.2 for x in c)


def image(name, color):
    if name not in _images:
        im = bpy.data.images.load(os.path.join(TEX, name))
        if not color:
            im.colorspace_settings.name = "Non-Color"
        _images[name] = im
    return _images[name]


def material(key):
    if key in _mats:
        return _mats[key]
    m = bpy.data.materials.new(key)
    m.use_nodes = True
    nt = m.node_tree
    b = nt.nodes["Principled BSDF"]
    if key in TINTED:
        b.inputs["Base Color"].default_value = (1, 1, 1, 1)
        b.inputs["Roughness"].default_value = TINTED[key]
        b.inputs["Specular IOR Level"].default_value = 0.2
    elif key in CUTOUT:
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = image(f"{key}.png", True)
        nt.links.new(t.outputs["Color"], b.inputs["Base Color"])
        nt.links.new(t.outputs["Alpha"], b.inputs["Alpha"])
        b.inputs["Roughness"].default_value = CUTOUT[key]
        b.inputs["Specular IOR Level"].default_value = 0.25
    elif key in TEXTURED:
        _, scan = TEXTURED[key]
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = image(f"{key}_color.jpg", True)
        nt.links.new(t.outputs["Color"], b.inputs["Base Color"])
        if scan or key.startswith("front_"):
            orm = nt.nodes.new("ShaderNodeTexImage")
            orm.image = image(f"{key}_orm.jpg", False)
            sep = nt.nodes.new("ShaderNodeSeparateColor")
            nt.links.new(orm.outputs["Color"], sep.inputs["Color"])
            nt.links.new(sep.outputs["Green"], b.inputs["Roughness"])
            nt.links.new(sep.outputs["Blue"], b.inputs["Metallic"])
        if scan:
            nor = nt.nodes.new("ShaderNodeTexImage")
            nor.image = image(f"{scan}_normal.jpg", False)
            nm = nt.nodes.new("ShaderNodeNormalMap")
            nt.links.new(nor.outputs["Color"], nm.inputs["Color"])
            nt.links.new(nm.outputs["Normal"], b.inputs["Normal"])
        elif not key.startswith("front_"):
            b.inputs["Roughness"].default_value = 0.6
    elif key in FLAT:
        c, metal, rough = FLAT[key]
        b.inputs["Base Color"].default_value = (*lin(c), 1)
        b.inputs["Metallic"].default_value = metal
        b.inputs["Roughness"].default_value = rough
    elif key in CLEAR:
        c, rough, alpha = CLEAR[key]
        b.inputs["Base Color"].default_value = (*lin(c), 1)
        b.inputs["Roughness"].default_value = rough
        b.inputs["Alpha"].default_value = alpha
    else:
        c = GLOW[key]
        b.inputs["Base Color"].default_value = (*c, 1)
        b.inputs["Emission Color"].default_value = (*c, 1)
        b.inputs["Emission Strength"].default_value = GLOW_STRENGTH.get(key, 4.0)
    _mats[key] = m
    return m


# ---------------------------------------------------------------- models (front towards -Y here)

def generator():
    """Coal power station, 2x2 cells (8 m)."""
    pad(8)
    box((0, 1.0, 2.1), (5.6, 4.2, 3.6), "cladding")
    box((0, 1.0, 4.0), (5.9, 4.5, 0.25), "teal")
    railing(-2.9, 2.9, -1.2, 3.2, 4.12)
    # turbine with bolted rings
    cyl((0, -2.1, 1.35), 1.05, 4.4, "steel", axis="X", seg=40)
    for x in (-2.2, -0.8, 0.8, 2.2):
        cyl((x, -2.1, 1.35), 1.15, 0.18, "teal", axis="X", seg=40)
        for k in range(16):
            a = k * math.tau / 16
            sphere((x + (0.1 if x > 0 else -0.1), -2.1 + 1.12 * math.cos(a), 1.35 + 1.12 * math.sin(a)), 0.035, "steel", seg=6)
    cyl((2.65, -2.1, 1.35), 0.6, 0.6, "dark", axis="X", seg=32)
    # the rotor, open to view between two rings
    with part("move_rotor", (0, -2.1, 1.35)):
        cyl((0, -2.1, 1.35), 1.08, 0.8, "dark", axis="X", seg=40, bevel=0.01)
        for k in range(12):
            a = k * math.tau / 12
            box((0, -2.1 + 1.13 * math.cos(a), 1.35 + 1.13 * math.sin(a)), (0.74, 0.16, 0.05), "yellow" if k % 3 == 0 else "steel",
                bevel=0.01, rot=(a, 0, 0))
    # the furnace door, with the fire behind its bars
    box((-2.0, -1.14, 1.3), (1.1, 0.1, 1.1), "black", bevel=0.02)
    with part("move_fire", (-2.0, -1.2, 1.3)):
        box((-2.0, -1.2, 1.3), (0.9, 0.02, 0.8), "glow_fire", bevel=0)
    for k in range(5):
        box((-2.36 + k * 0.18, -1.23, 1.3), (0.05, 0.04, 0.95), "dark", bevel=0.01)
    for x in (-1.8, 1.8):
        box((x, -2.1, 0.55), (0.5, 1.6, 0.5), "dark")
    # stacks with platforms and ladders
    for x in (-1.5, 1.5):
        cyl((x, 1.9, 6.0), 0.55, 8.0, "white", seg=32)
        cyl((x, 1.9, 9.9), 0.62, 0.25, "teal", seg=32)
        cyl((x, 1.9, 9.6), 0.56, 0.4, "black", seg=32, bevel=0)
        for z in (5.0, 7.5):
            cyl((x, 1.9, z), 0.6, 0.12, "dark", seg=32)
        cyl((x, 1.9, 6.4), 1.05, 0.08, "dark", seg=32, bevel=0.01)
        for k in range(10):
            a = k * math.tau / 10
            limb((x + math.cos(a), 1.9 + math.sin(a), 6.44), (x + math.cos(a), 1.9 + math.sin(a), 7.4), 0.018, "yellow", seg=6, joint=False)
        torus((x, 1.9, 7.4), 1.0, 0.025, "yellow", seg=32)
        torus((x, 1.9, 6.95), 1.0, 0.018, "yellow", seg=32)
        for z in range(16):
            box((x, 1.28, 4.15 + z * 0.3), (0.4, 0.04, 0.035), "steel", bevel=0)
        for sx in (-0.2, 0.2):
            box((x + sx, 1.28, 5.3), (0.04, 0.04, 2.4), "steel", bevel=0)
    # louvres on the hall front, steam lines, valves, gauges
    box((0, -1.12, 3.15), (3.5, 0.05, 1.45), "black", bevel=0.01)
    for k in range(5):
        box((0, -1.13, 2.6 + k * 0.26), (3.2, 0.1, 0.1), "dark", bevel=0.02, rot=(0.5, 0, 0))
    for x in (-0.6, 0.6):
        pipe([(x, -1.1, 3.2), (x, -1.7, 3.2), (x, -1.7, 2.45)], 0.13)
        valve((x, -1.95, 3.2))
    for x in (-0.95, 0.95):
        gauge((x, -1.17, 1.9))
    # turbine ventilators on the roof
    for i, (x, y) in enumerate(((-2.2, 0.0), (2.2, 0.0), (0, 2.8))):
        cyl((x, y, 4.35), 0.2, 0.5, "steel", seg=16, bevel=0)
        with part(f"move_vent_{i}", (x, y, 4.75)):
            cyl((x, y, 4.75), 0.3, 0.32, "dark", seg=16, bevel=0)
            cyl((x, y, 4.96), 0.36, 0.1, "steel", seg=16, r2=0.1, bevel=0)
            for k in range(10):
                a = k * math.tau / 10
                box((x + 0.33 * math.cos(a), y + 0.33 * math.sin(a), 4.75), (0.12, 0.02, 0.32), "steel", bevel=0, rot=(0, 0, a + 0.6))
    # coal hopper and the conveyor that feeds it
    cyl((2.9, 1.6, 3.9), 0.35, 1.8, "steel", r2=1.0, seg=24)
    cyl((2.9, 1.6, 4.82), 1.0, 0.06, "black", seg=24, bevel=0)
    for sx in (-0.6, 0.6):
        for sy in (-0.6, 0.6):
            box((2.9 + sx, 1.6 + sy, 1.6), (0.15, 0.15, 3.0), "dark", bevel=0.02)
    a, b = Vector((2.9, -3.3, 0.9)), Vector((2.9, 0.9, 4.9))
    d = b - a
    tilt = (math.atan2(d.z, d.y), 0, 0)
    box(tuple((a + b) / 2), (0.7, d.length, 0.12), "rubber", bevel=0.01, rot=tilt)
    for sx in (-0.38, 0.38):
        box(tuple((a + b) / 2 + Vector((sx, 0, 0.05))), (0.06, d.length, 0.25), "teal", bevel=0.01, rot=tilt)
    # coal riding up; the game moves the row one gap at a time (0.12 of the way, see motion.rs)
    with part("move_coal", a):
        for k in range(8):
            p = a.lerp(b, 0.02 + k * 0.12) + Vector((0, 0, 0.13))
            for (dx, dy, r) in ((-0.12, 0.0, 0.14), (0.12, 0.1, 0.12), (0.02, -0.14, 0.11)):
                sphere((p.x + dx, p.y + dy, p.z + dy), r, "coal", scale=(1.1, 1, 0.8), seg=6)
    for t in (0.15, 0.5, 0.82):
        p = a.lerp(b, t)
        for sx in (-0.35, 0.35):
            limb((p.x + sx, p.y, 0.3), (p.x + sx, p.y, p.z - 0.05), 0.04, "steel", seg=8, joint=False)
    # transformer with insulators and fins, control panel, bollards, drums, ladder
    box((-2.9, -3.0, 0.95), (1.4, 1.0, 1.3), "teal")
    for k in range(6):
        box((-2.2, -3.25 + k * 0.1, 0.95), (0.25, 0.03, 1.0), "teal", bevel=0)
    for k in range(3):
        for r in range(4):
            cyl((-3.4 + k * 0.5, -3.0, 1.7 + r * 0.12), 0.09, 0.05, "white", seg=12, bevel=0)
        cyl((-3.4 + k * 0.5, -3.0, 1.95), 0.03, 0.6, "steel", seg=8, bevel=0)
    box((-2.9, -3.51, 1.35), (0.5, 0.01, 0.28), "white", bevel=0)
    box((1.6, -3.3, 0.85), (1.2, 0.5, 1.1), "dark")
    monitor(1.6, -3.56, 1.05, "cyan", w=0.9, h=0.5, facing=-1)
    for k in range(3):
        sphere((1.3 + k * 0.3, -3.56, 0.7), 0.045, "black", seg=8)
        with part(f"move_led_{k}", (1.3 + k * 0.3, -3.57, 0.7)):
            sphere((1.3 + k * 0.3, -3.565, 0.7), 0.047, ["glow_green", "glow_amber", "glow_red"][k], seg=8)
    for (x, y) in ((-3.75, -3.75), (-1.9, -3.75)):
        bollard((x, y))
    for i, (x, y) in enumerate(((3.2, 3.2), (2.6, 3.3), (3.3, 2.6))):
        drum((x, y), "teal" if i != 1 else "yellow")
    for z in range(10):
        box((-3.0, 2.0, 0.6 + z * 0.38), (0.05, 0.5, 0.04), "steel", bevel=0)
    for sy in (1.75, 2.25):
        box((-3.0, sy, 2.4), (0.05, 0.05, 3.8), "steel", bevel=0)
    hazard_edge(8, -3.75)


# The Garage's roof (crates/client/src/room.rs), and how far its flues reach over it.
ROOF, OVER = 14.3, 2.2


def generator_flue():
    """What a generator's stacks need under the Garage's roof: pipes that go on through it, so the smoke
    leaves the room."""
    for x in (-1.5, 1.5):
        # a cone over the mouth of the stack, then the pipe, in lengths bolted together
        cyl((x, 1.9, 10.35), 0.66, 0.7, "steel", r2=0.42, seg=32, bevel=0)
        cyl((x, 1.9, (10.7 + ROOF + OVER - 0.35) / 2), 0.4, ROOF + OVER - 0.35 - 10.7, "steel", seg=32, bevel=0)
        for z in (10.72, 12.2, 13.7):
            cyl((x, 1.9, z), 0.47, 0.09, "dark", seg=32, bevel=0.01)
        # the collar where it goes through the roof, inside and out
        cyl((x, 1.9, ROOF - 0.05), 0.72, 0.12, "dark", seg=32, bevel=0.02)
        cyl((x, 1.9, ROOF + 0.55), 0.75, 0.5, "dark", r2=0.45, seg=32, bevel=0)
        # its hat
        cyl((x, 1.9, ROOF + OVER - 0.05), 0.7, 0.3, "dark", r2=0.1, seg=32, bevel=0)
        for k in range(4):
            a = (k + 0.5) * math.tau / 4
            limb((x + 0.38 * math.cos(a), 1.9 + 0.38 * math.sin(a), ROOF + OVER - 0.5), (x + 0.5 * math.cos(a), 1.9 + 0.5 * math.sin(a), ROOF + OVER - 0.15),
                 0.02, "steel", seg=6, joint=False)
    # a brace between the two, with a gauge that nobody reads
    for z in (11.4, 13.1):
        box((0, 1.9, z), (2.3, 0.08, 0.12), "dark", bevel=0.01)
    limb((-1.15, 1.9, 11.4), (1.15, 1.9, 13.1), 0.025, "steel", seg=6, joint=False)


def fan(c, r, blades=5):
    """Fan blades around a hub, lying flat."""
    x, y, z = c
    cyl((x, y, z), r * 0.22, 0.06, "steel", seg=12, bevel=0)
    for k in range(blades):
        a = k * math.tau / blades
        box((x + 0.58 * r * math.cos(a), y + 0.58 * r * math.sin(a), z), (r * 0.8, r * 0.34, 0.015), "teal" if k == 0 else "steel", bevel=0, rot=(0.35, 0, a))


def assembler():
    """Feature assembly hall, 3x3 cells (12 m)."""
    H = 5.6
    pad(12)
    box((0, 0.6, 0.3 + H / 2), (10.0, 9.4, H), "cladding")
    for x in (-5.05, 5.05):
        for y in (-4.15, 5.35):
            box((x, y, 0.3 + (H + 0.6) / 2), (0.45, 0.45, H + 0.6), "teal")
    for x in (-5.03, 5.03):
        box((x, 0.6, 4.3), (0.08, 8.0, 0.8), "window", bevel=0.01)
    box((0, 0.6, 0.3 + H + 0.2), (10.6, 10.0, 0.4), "teal")
    box((0, 1.0, H + 1.3), (5.0, 4.0, 1.4), "cladding")
    box((0, 1.0, H + 2.05), (5.4, 4.4, 0.15), "teal")
    box((0, -1.02, H + 1.3), (4.6, 0.05, 0.9), "window", bevel=0)
    railing(-5.0, 5.0, -4.2, 5.4, 6.3)
    for x in (-3.6, 3.6):
        box((x, 3.0, H + 1.0), (1.8, 2.4, 0.9), "steel")
        cyl((x, 3.0, H + 1.47), 0.6, 0.06, "black", seg=24, bevel=0)
        with part("move_fan_0" if x < 0 else "move_fan_1", (x, 3.0, H + 1.52)):
            fan((x, 3.0, H + 1.52), 0.55)
    # roller door with hazard frame, sign, lamps
    box((0, -4.15, 2.1), (4.2, 0.1, 3.6), "black", bevel=0.01)
    # what is being built inside, seen when the shutter is up
    box((0, -4.19, 1.1), (3.6, 0.02, 0.08), "glow_amber", bevel=0)
    for x in (-1.1, 0.0, 1.1):
        box((x, -4.18, 0.75), (0.7, 0.04, 0.6), "cardboard", bevel=0.01)
    with part("move_shutter", (0, -4.22, 3.7)):
        for k in range(14):
            box((0, -4.235, 0.45 + k * 0.24), (3.9, 0.06, 0.2), "steel", bevel=0.02)
        box((0, -4.225, 2.02), (3.9, 0.02, 3.3), "dark", bevel=0)
    for (cx, cz, sx, sz) in ((-2.2, 2.1, 0.25, 3.9), (2.2, 2.1, 0.25, 3.9), (0, 4.05, 4.65, 0.25)):
        box((cx, -4.22, cz), (sx, 0.12, sz), "hazard", bevel=0.02)
    box((0, -4.25, 4.85), (4.6, 0.12, 0.9), "teal")
    text("ASSEMBLER", (0, -4.33, 4.85), 0.6, "white")
    for x in (-1.5, 1.5):
        box((x, -4.35, 4.25), (0.4, 0.2, 0.08), "dark", bevel=0.01)
        box((x, -4.35, 4.2), (0.32, 0.14, 0.02), "glow_white", bevel=0)
    # personnel door, awning, exit sign, wall lamps, fire cabinet
    box((-3.5, -4.17, 1.4), (1.2, 0.08, 2.3), "dark", bevel=0.02)
    box((-3.5, -4.21, 1.35), (1.0, 0.04, 2.15), "steel", bevel=0.01)
    box((-3.5, -4.6, 2.75), (1.6, 0.9, 0.08), "teal", bevel=0.02, rot=(-0.12, 0, 0))
    box((-3.5, -4.22, 3.05), (0.5, 0.04, 0.2), "glow_green", bevel=0)
    for x in (-4.2, 4.2):
        lamp_wall((x, -4.17, 4.6))
    box((2.9, -4.2, 1.4), (0.5, 0.12, 0.7), "red", bevel=0.02)
    box((2.9, -4.27, 1.4), (0.4, 0.01, 0.55), "white", bevel=0)
    # gutter and downspouts, louvres, duct, ladder
    box((0, -4.42, 6.05), (10.6, 0.18, 0.15), "dark", bevel=0.02)
    for x in (-4.7, 4.7):
        limb((x, -4.45, 6.0), (x, -4.45, 0.55), 0.07, "dark")
    for x in (-5.06, 5.06):
        for y in (-2.0, 2.5):
            box((x, y, 2.4), (0.08, 1.4, 1.0), "dark", bevel=0.01)
            for k in range(6):
                box((x + (0.05 if x > 0 else -0.05), y, 2.0 + k * 0.16), (0.06, 1.3, 0.05), "steel", bevel=0, rot=(0, 0.5 if x > 0 else -0.5, 0))
    box((5.4, 3.0, 3.2), (0.7, 0.7, 5.8), "steel", bevel=0.03)
    box((4.6, 3.0, 6.3), (1.8, 0.7, 0.7), "steel", bevel=0.03)
    for z in range(16):
        box((-5.15, 4.2, 0.6 + z * 0.37), (0.05, 0.45, 0.035), "steel", bevel=0)
    for sy in (-0.22, 0.22):
        box((-5.15, 4.2 + sy, 3.3), (0.05, 0.04, 6.0), "steel", bevel=0)
    # robot arm on the pad
    rx, ry = 3.9, -5.0
    cyl((rx, ry, 0.55), 0.5, 0.5, "dark", seg=32)
    with part("move_arm", (rx, ry, 0.8)):
        cyl((rx, ry, 0.95), 0.38, 0.3, "yellow", seg=32)
        sphere((rx, ry, 1.1), 0.26, "dark")
        limb((rx, ry, 1.0), (rx - 0.4, ry + 0.2, 2.6), 0.2, "yellow")
        sphere((rx - 0.4, ry + 0.2, 2.6), 0.26, "dark")
        with part("move_fore", (rx - 0.4, ry + 0.2, 2.6)):
            limb((rx - 0.4, ry + 0.2, 2.6), (rx - 1.5, ry - 0.2, 2.2), 0.15, "yellow")
            limb((rx - 1.5, ry - 0.2, 2.2), (rx - 1.6, ry - 0.2, 1.7), 0.08, "dark")
            for d in (-0.08, 0.08):
                box((rx - 1.6 + d, ry - 0.2, 1.55), (0.04, 0.12, 0.2), "steel", bevel=0)
            with part("move_spark", (rx - 1.6, ry - 0.2, 1.42)):
                sphere((rx - 1.6, ry - 0.2, 1.42), 0.07, "glow_lamp", seg=8)
    # the feature it is welding, on a stand
    box((rx - 1.6, ry - 0.2, 0.6), (0.9, 0.7, 0.6), "dark", bevel=0.03)
    box((rx - 1.6, ry - 0.2, 1.12), (0.7, 0.55, 0.44), "cardboard", bevel=0.02)
    hazard_edge(12, -5.75)


def server():
    """Server room under a roof, 2x2 cells (8 m), open at the front."""
    pad(8)
    box((0, 0, 0.33), (6.6, 6.6, 0.06), "concrete", bevel=0)
    for x in (-3.4, 3.4):
        for y in (-3.4, 3.4):
            box((x, y, 2.0), (0.3, 0.3, 3.4), "teal")
    box((0, 0, 3.85), (7.4, 7.4, 0.3), "cladding")
    box((0, 3.4, 2.0), (6.5, 0.12, 3.4), "cladding")
    for x in (-3.4, 3.4):
        box((x, 0.6, 2.0), (0.12, 5.4, 3.4), "cladding")
    n = 0
    for x in (-1.8, 1.8):
        box((x, 0.3, 4.45), (2.6, 2.6, 0.9), "steel")
        for fx in (-0.6, 0.6):
            for fy in (-0.6, 0.6):
                cyl((x + fx, 0.3 + fy, 4.91), 0.45, 0.04, "black", seg=20, bevel=0)
                with part(f"move_fan_{n}", (x + fx, 0.3 + fy, 4.95)):
                    fan((x + fx, 0.3 + fy, 4.95), 0.42)
                n += 1
        # big extractor fans on the front of the cooling units, seen from the floor
        with part("move_front_0" if x < 0 else "move_front_1", (x, -1.04, 4.45)):
            cyl((x, -1.04, 4.45), 0.08, 0.06, "dark", axis="Y", seg=12, bevel=0)
            for k in range(6):
                a = k * math.tau / 6
                box((x + 0.21 * math.cos(a), -1.04, 4.45 + 0.21 * math.sin(a)), (0.3, 0.02, 0.13), "teal" if k == 0 else "steel", bevel=0, rot=(0.0, -a, 0))
        cyl((x, -1.01, 4.45), 0.4, 0.02, "black", axis="Y", seg=24, bevel=0)
        torus((x, -1.05, 4.45), 0.4, 0.03, "dark", axis="Y")
    lights = []
    for ry in (-1.4, 1.4):
        for k in range(5):
            x = -2.4 + k * 1.2
            box((x, ry, 1.45), (1.05, 1.1, 2.3), "black", bevel=0.02)
            box((x, ry - 0.56, 1.45), (0.9, 0.02, 2.1), "dark", bevel=0)
            box((x + 0.38, ry - 0.58, 1.45), (0.03, 0.03, 0.5), "steel", bevel=0)
            for r in range(7):
                lights.append(((x - 0.25, ry - 0.575, 0.6 + r * 0.28), "glow_green" if (k + r) % 3 else "glow_cyan"))
            for j, m in enumerate(("teal", "yellow", "black")):
                cable((x - 0.25 + j * 0.2, ry, 2.62), (x - 0.25 + j * 0.2, 0, 2.98), sag=-0.15, n=4, r=0.02, m=m)
    # disk lights, in groups that blink each to its own beat
    for g in range(5):
        with part(f"move_leds_{g}", (0, 0, 1.45)):
            for i, ((x, y, z), glow) in enumerate(lights):
                if (i * 7 + i // 5) % 5 == g:
                    for d in range(3):
                        box((x - 0.1 + d * 0.1, y, z), (0.07, 0.01, 0.03), glow, bevel=0)
    box((0, 0, 3.0), (6.4, 0.4, 0.08), "steel", bevel=0)
    for k, m in enumerate(("white", "steel")):
        pipe([(-1.8 + k * 0.3, 0.3, 4.0), (-1.8 + k * 0.3, 3.1, 4.0), (-1.8 + k * 0.3, 3.1, 0.4)], 0.09, m, flanges=(k == 1))
    box((2.9, -3.55, 0.8), (0.9, 0.4, 1.0), "teal")
    monitor(2.9, -3.75, 0.98, "cyan", w=0.6, h=0.36, facing=-1)
    for x in (-2.5, -0.8, 0.8):
        bollard((x, -3.7))
    lamp_wall((0, -3.35, 3.4))
    hazard_edge(8, -3.75)


def office(top="white", extra=None):
    """A person at a desk in a cubicle, 1 cell (4 m)."""
    desk(top=top)
    # pedestal, desk lamp, papers, sticky notes, plant, pinned papers
    box((0.55, -0.45, 0.35), (0.4, 0.6, 0.6), "white", bevel=0.01)
    limb((-0.65, -0.7, 0.76), (-0.6, -0.6, 1.15), 0.012, "dark", seg=6)
    limb((-0.6, -0.6, 1.15), (-0.45, -0.5, 1.12), 0.012, "dark", seg=6)
    cyl((-0.45, -0.5, 1.08), 0.07, 0.08, "dark", r2=0.03, seg=16, bevel=0)
    cyl((-0.65, -0.7, 0.765), 0.08, 0.02, "dark", seg=16, bevel=0)
    for k in range(4):
        box((-0.35, -0.3, 0.76 + k * 0.006), (0.21, 0.29, 0.005), "paper", bevel=0, rot=(0, 0, 0.1 * k))
    for (x, z) in ((-0.22, 1.2), (0.27, 0.95)):
        box((x, -0.68, z), (0.07, 0.005, 0.07), "yellow", bevel=0)
    cyl((0.62, -0.62, 0.84), 0.07, 0.16, "teal", seg=16, bevel=0.01)
    for k in range(6):
        a = k * math.tau / 6
        sphere((0.62 + 0.07 * math.cos(a), -0.62 + 0.07 * math.sin(a), 1.0), 0.07, "leaf", scale=(1, 1, 1.4), seg=8)
    for k in range(4):
        box((-1.2 + k * 0.32, 1.66, 1.0 + (k % 2) * 0.12), (0.21, 0.01, 0.29), "paper", bevel=0)
    if extra:
        extra()


def copilot_extra():
    # a small robot helper on the desk
    cyl((-0.52, -0.42, 0.775), 0.09, 0.04, "dark", seg=16, bevel=0)
    with part("move_bot", (-0.52, -0.42, 0.8)):
        box((-0.52, -0.42, 0.93), (0.24, 0.22, 0.26), "white", bevel=0.04)
        box((-0.52, -0.304, 0.95), (0.18, 0.012, 0.09), "black", bevel=0.003)
        for dx in (-0.045, 0.045):
            box((-0.52 + dx, -0.297, 0.95), (0.045, 0.006, 0.045), "glow_cyan", bevel=0)


def senior_extra():
    # two monitors and a mug that has seen things
    monitor(-0.59, -0.68, 1.06, "purple", who="_2", w=0.48, h=0.32)


def label_extra():
    for k in range(6):
        box((-0.55, -0.45, 0.77 + k * 0.03), (0.3, 0.22, 0.025), "paper", bevel=0, rot=(0, 0, 0.05 * k))


def coder(reviewer=False):
    """An AI agent at a desk, 1 cell (4 m)."""
    desk("green")
    robot(0, 0.12)
    box((0.55, -0.45, 0.32), (0.25, 0.5, 0.55), "black", bevel=0.01)
    for k in range(3):
        with part(f"move_led_{k}", (0.55, -0.195, 0.2 + k * 0.15)):
            box((0.55, -0.195, 0.2 + k * 0.15), (0.2, 0.006, 0.03), "glow_green", bevel=0)
    cable((0.55, -0.2, 0.5), (0.05, 0.25, 0.9), sag=0.3, n=6, r=0.015, m="black")
    box((-0.9, 1.66, 1.0), (0.5, 0.01, 0.22), "yellow", bevel=0)
    text("DO NOT UNPLUG", (-0.9, 1.65, 1.0), 0.07, "black")
    if reviewer:
        # a magnifying glass on the desk
        torus((0.5, -0.35, 0.79), 0.09, 0.015, "black", axis="Z")
        limb((0.5, -0.26, 0.79), (0.5, -0.05, 0.79), 0.015, "black", seg=6)


def sheet(c, size, m):
    """A flat rectangle facing up."""
    bm = bmesh.new()
    w, d = size[0] / 2, size[1] / 2
    bm.faces.new([bm.verts.new((x, y, 0)) for (x, y) in ((-w, -d), (w, -d), (w, d), (-w, d))])
    me = bpy.data.meshes.new("sheet")
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new("sheet", me)
    o.location = c
    return shapes._link(o, m, 0)


def belt_surface(points, uvs):
    """The running surface along a path: a left and a right point for each step of it, and how far along the
    cell each step is. The picture follows the path, so that it runs the way the things on it do."""
    bm = bmesh.new()
    path = bm.loops.layers.uv.new("path")
    rows = [[bm.verts.new((*p, BELT_Z + 0.08)) for p in row] for row in points]
    for k in range(len(rows) - 1):
        # (across, along) of each corner, as `merged` would give them to a straight belt
        corners = [(rows[k][0], (-0.5, uvs[k])), (rows[k][1], (0.5, uvs[k])), (rows[k + 1][1], (0.5, uvs[k + 1])), (rows[k + 1][0], (-0.5, uvs[k + 1]))]
        f = bm.faces.new([v for v, _ in corners])
        for loop, (_, uv) in zip(f.loops, corners):
            loop[path].uv = uv
        f.normal_update()
        if f.normal.z < 0:
            f.normal_flip()
    me = bpy.data.meshes.new("surface")
    bm.to_mesh(me)
    bm.free()
    return shapes._link(bpy.data.objects.new("surface", me), "belt", 0)


def arc_bar(side, inner, outer, z0, z1, m, steps=16):
    """A bar bent around the corner of the cell between the side `side` (x) and the front."""
    bm = bmesh.new()
    rings = []
    for k in range(steps + 1):
        a = k / steps * math.pi / 2
        rings.append([bm.verts.new((side * (2 - r * math.sin(a)), -2 + r * math.cos(a), z)) for (r, z) in ((inner, z0), (outer, z0), (outer, z1), (inner, z1))])
    for a, b in zip(rings, rings[1:]):
        for q in range(4):
            bm.faces.new((a[q], a[(q + 1) % 4], b[(q + 1) % 4], b[q]))
    bm.faces.new(rings[0])
    bm.faces.new(rings[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new("arc")
    bm.to_mesh(me)
    bm.free()
    return shapes._link(bpy.data.objects.new("arc", me), m, 0)


BELT_Z = 0.16
RAILS = ["yellow", "teal", "red"]
# the sides of a belt (x) as somebody riding it sees them: it runs towards -Y
BELT_LEFT, BELT_RIGHT = 1, -1


def belt_turn(tier, side):
    """A belt cell that things come into from `side` only: a quarter of a circle from there to the front."""
    z = BELT_Z
    for r in (2 - 0.68, 2 + 0.68):
        arc_bar(side, r - 0.05, r + 0.05, z - 0.1, z + 0.1, RAILS[tier])
    arc_bar(side, 2 - BELT_WIDTH / 2, 2 + BELT_WIDTH / 2, z + 0.015, z + 0.075, "rubber")
    steps = 16
    edges = (2 + BELT_WIDTH / 2, 2 - BELT_WIDTH / 2) if side == BELT_RIGHT else (2 - BELT_WIDTH / 2, 2 + BELT_WIDTH / 2)
    turn = [k / steps * math.pi / 2 for k in range(steps + 1)]
    # the whole picture fits in the bend, which is shorter: a thing takes as long over it as over a straight cell
    belt_surface([[(side * (2 - r * math.sin(a)), -2 + r * math.cos(a)) for r in edges] for a in turn], [k / steps - 0.5 for k in range(steps + 1)])
    for q in (-0.6, 0.6):
        box((side * 1.6, q, 0.03), (0.2, 0.2, 0.06), "steel", bevel=0.01)
        box((q, -1.6, 0.03), (0.2, 0.2, 0.06), "steel", bevel=0.01)
    cyl((side * 1.6, 0, z - 0.03), 0.05, 1.25, "steel", axis="Y", seg=10, bevel=0)
    cyl((0, -1.6, z - 0.03), 0.05, 1.25, "steel", axis="X", seg=10, bevel=0)


def belt_join(tier, sides):
    """A straight belt cell that others run into from `sides`: the rail is open there, and a short belt brings
    things across from the edge of the cell."""
    z = BELT_Z
    edge, gap = BELT_WIDTH / 2, 0.73
    for x in (BELT_LEFT, BELT_RIGHT):
        if x not in sides:
            box((x * 0.68, 0, z), (0.1, 4.0, 0.2), RAILS[tier], bevel=0.02)
            continue
        for y in (-1, 1):
            box((x * 0.68, y * (2 + gap) / 2, z), (0.1, 2 - gap, 0.2), RAILS[tier], bevel=0.02)
            box((x * (2 + edge) / 2, y * 0.68, z), (2 - edge, 0.1, 0.2), RAILS[tier], bevel=0.02)
            box((x * 1.6, y * 0.6, 0.03), (0.2, 0.2, 0.06), "steel", bevel=0.01)
        box((x * (2 + edge) / 2, 0, z + 0.045), (2 - edge, BELT_WIDTH, 0.06), "rubber", bevel=0)
        left = x * edge  # of somebody who comes in from there
        belt_surface([[(x * d, left), (x * d, -left)] for d in (2, edge)], [-0.5, -0.5 + (2 - edge) / 4])
        # the roller that hands things over
        cyl((x * edge, 0, z + 0.05), 0.045, 1.24, "steel", axis="Y", seg=12, bevel=0)
    box((0, 0, z + 0.045), (BELT_WIDTH, 4.0, 0.06), "rubber", bevel=0)
    belt_surface([[(edge, y), (-edge, y)] for y in (2, -2)], [-0.5, 0.5])
    for y in (-1.6, 1.6):
        for x in (-0.6, 0.6):
            box((x, y, 0.03), (0.2, 0.2, 0.06), "steel", bevel=0.01)
        cyl((0, y, z - 0.03), 0.05, 1.25, "steel", axis="X", seg=10, bevel=0)


def belt(tier):
    """One 4 m belt cell, low to the ground (items ride at 0.24 m). Rails show the tier."""
    rail = RAILS[tier]
    length = 4.0
    z = BELT_Z
    for x in (-0.68, 0.68):
        box((x, 0, z), (0.1, length, 0.2), rail, bevel=0.02)
    box((0, 0, z + 0.045), (BELT_WIDTH, length, 0.06), "rubber", bevel=0)
    # the running surface: the game scrolls its picture (one chevron a cell, and nothing else that repeats, or
    # it would seem to run backwards at the speed belts run)
    sheet((0, 0, z + 0.08), (BELT_WIDTH, length), "belt")
    for y in (-length / 2 + 0.4, length / 2 - 0.4):
        for x in (-0.6, 0.6):
            box((x, y, 0.03), (0.2, 0.2, 0.06), "steel", bevel=0.01)
        cyl((0, y, z - 0.03), 0.05, 1.25, "steel", axis="X", seg=10, bevel=0)


def coal_mine():
    """Coal mine: a headframe over the shaft, a winding house and a coal heap, 2x2 cells (8 m)."""
    pad(8)
    lattice(-0.8, 0.8, 2.6, 8.0, "teal", r=0.09)
    with part("move_sheave", (-0.8, 0.8, 8.4)):
        torus((-0.8, 0.8, 8.4), 0.9, 0.08, "dark", axis="X", seg=32)
        cyl((-0.8, 0.8, 8.4), 0.16, 0.24, "steel", axis="X", seg=16)
        for k in range(8):
            a = k * math.tau / 8
            limb((-0.8, 0.8, 8.4), (-0.8, 0.8 + 0.9 * math.cos(a), 8.4 + 0.9 * math.sin(a)), 0.04, "yellow" if k == 0 else "dark", seg=6, joint=False)
    # the skip that brings the coal up inside the tower, and the rope it hangs on
    limb((-0.8, 0.8, 1.7), (-0.8, 0.8, 8.0), 0.025, "dark", seg=6, joint=False)
    with part("move_skip", (-0.8, 0.8, 2.6)):
        box((-0.8, 0.8, 2.6), (1.5, 1.5, 1.3), "yellow", bevel=0.05)
        box((-0.8, 0.8, 3.4), (1.6, 1.6, 0.1), "dark", bevel=0.02)
        for k in range(6):
            a = k * math.tau / 6
            sphere((-0.8 + 0.4 * math.cos(a), 0.8 + 0.4 * math.sin(a), 3.42), 0.3, "coal", scale=(1, 1, 0.7), seg=6)
    box((-0.8, 0.8, 8.05), (3.0, 3.0, 0.15), "dark")
    railing(-2.3, 0.7, -0.7, 2.3, 8.12)
    box((-0.8, 0.8, 1.0), (2.2, 2.2, 1.4), "cladding")
    box((-0.8, -0.32, 0.9), (1.2, 0.05, 1.1), "black", bevel=0)
    box((2.4, 2.4, 1.6), (2.6, 2.6, 2.6), "cladding")
    box((2.4, 2.4, 3.0), (2.8, 2.8, 0.2), "teal")
    cable((2.4, 1.2, 2.6), (-0.8, 0.8, 8.3), sag=0.2, n=8, r=0.03, m="dark")
    for k in range(5):
        box((2.4, 1.08, 1.0 + k * 0.3), (1.6, 0.06, 0.08), "dark", bevel=0, rot=(0.5, 0, 0))
    # the heap of coal and a chute down to the output
    cyl((1.8, -1.9, 0.9), 1.7, 1.3, "coal", r2=0.2, seg=24, bevel=0)
    a, b = Vector((-0.8, -0.4, 2.6)), Vector((-0.8, -3.6, 0.5))
    d = b - a
    box(tuple((a + b) / 2), (0.8, d.length, 0.1), "steel", bevel=0.01, rot=(math.atan2(-d.z, -d.y), 0, 0))
    # coal sliding down it, one gap at a time (0.12 of the way)
    with part("move_coal", a):
        for k in range(8):
            p = a.lerp(b, 0.02 + k * 0.12) + Vector((0, 0, 0.14))
            for (dx, dy, r) in ((-0.16, 0.0, 0.16), (0.14, 0.1, 0.13), (0.02, -0.15, 0.12)):
                sphere((p.x + dx, p.y + dy, p.z + dy * 0.6), r, "coal", scale=(1.1, 1, 0.8), seg=6)
    for (x, y) in ((-3.6, -3.6), (3.6, -3.6)):
        bollard((x, y))
    hazard_edge(8, -3.75)


def data_mine():
    """Data mine: a drilling rig that pulls data out of the ground, with storage tanks, 2x2 cells (8 m)."""
    pad(8)
    lattice(-1.2, 0.6, 2.0, 9.0, "yellow", r=0.08, step=1.5)
    box((-1.2, 0.6, 9.1), (2.4, 2.4, 0.2), "dark")
    # the drill string with its screw thread, and the drive that rides up and down on it
    with part("move_drill", (-1.2, 0.6, 4.5)):
        cyl((-1.2, 0.6, 4.5), 0.2, 8.0, "steel", seg=16)
        for k in range(90):
            a = k * math.tau / 12
            box((-1.2 + 0.28 * math.cos(a), 0.6 + 0.28 * math.sin(a), 0.7 + k * 0.085), (0.2, 0.16, 0.03), "yellow" if k % 12 < 2 else "steel", bevel=0, rot=(0, 0, a))
    with part("move_ram", (-1.2, 0.6, 6.9)):
        box((-1.2, 0.6, 6.9), (1.2, 1.2, 1.3), "black")
        for z in (6.5, 6.9, 7.3):
            box((-1.2, -0.01, z), (0.9, 0.02, 0.06), "glow_cyan", bevel=0)
    cyl((-1.2, 0.6, 0.5), 0.9, 0.4, "dark", seg=24)
    for i, z in enumerate((0.9, 1.6, 2.3, 3.0)):
        for (x, y) in ((2.0, 2.0), (2.0, -0.4)):
            cyl((x, y, z), 1.015, 0.08, "dark", seg=32, bevel=0)
        # data rising in the tanks: the rings light up in turn
        with part(f"move_ring_{i}", (2.0, 0.8, z)):
            for (x, y) in ((2.0, 2.0), (2.0, -0.4)):
                cyl((x, y, z), 1.03, 0.06, "glow_cyan", seg=32, bevel=0)
    for (x, y) in ((2.0, 2.0), (2.0, -0.4)):
        cyl((x, y, 1.9), 1.0, 3.2, "white", seg=32)
        cyl((x, y, 3.55), 1.0, 0.15, "teal", seg=32, r2=0.6)
        pipe([(x - 1.0, y, 1.0), (-0.5, y, 1.0)], 0.1, flanges=False)
    box((-1.6, -2.6, 1.2), (2.2, 1.6, 1.8), "cladding")
    box((-1.6, -3.41, 1.4), (1.6, 0.04, 0.6), "window", bevel=0)
    box((-1.6, -2.6, 2.15), (2.4, 1.8, 0.1), "teal")
    hazard_edge(8, -3.75)


def ship_it():
    """Ship it: a rocket on a launch pad that sends features to customers, 2x2 cells (8 m)."""
    pad(8)
    cyl((0.4, 0.4, 0.5), 2.2, 0.4, "concrete", seg=40)
    with part("move_rocket", (0.4, 0.4, 0.7)):
        cyl((0.4, 0.4, 4.2), 0.9, 7.0, "white", seg=40)
        cyl((0.4, 0.4, 8.5), 0.9, 1.6, "red", r2=0.05, seg=40)
        for z in (2.0, 6.0):
            cyl((0.4, 0.4, z), 0.92, 0.15, "dark", seg=40)
        cyl((0.4, -0.5, 5.4), 0.25, 0.05, "window", axis="Y", seg=24, bevel=0)
        text("v1.0", (0.4, -0.52, 4.2), 0.35, "black")
        for k in range(4):
            a = k * math.tau / 4 + math.pi / 4
            box((0.4 + math.cos(a) * 1.05, 0.4 + math.sin(a) * 1.05, 1.5), (0.08, 0.9, 1.6), "red", bevel=0.02, rot=(0, 0, a + math.pi / 2))
        cyl((0.4, 0.4, 0.8), 0.45, 0.5, "dark", seg=24, r2=0.7, bevel=0)
        with part("move_flame", (0.4, 0.4, 0.74)):
            cyl((0.4, 0.4, 0.74), 0.42, 0.1, "glow_fire", seg=24, bevel=0)
    # gantry tower with an arm to the rocket
    lattice(-2.6, 2.6, 1.4, 9.0, "steel", r=0.07)
    with part("move_gantry", (-2.6, 2.6, 7.0)):
        box((-1.5, 1.5, 7.0), (2.6, 0.5, 0.25), "teal", rot=(0, 0, -math.pi / 4))
        box((-0.55, 0.55, 7.0), (0.3, 0.8, 0.6), "dark", rot=(0, 0, -math.pi / 4))
    box((-2.6, 2.6, 9.1), (1.8, 1.8, 0.15), "dark")
    sphere((-2.6, 2.6, 9.4), 0.12, "dark", seg=8)
    with part("move_beacon", (-2.6, 2.6, 9.4)):
        sphere((-2.6, 2.6, 9.4), 0.15, "glow_red", seg=8)
    # a countdown board at the front
    box((2.6, -3.3, 1.2), (1.6, 0.2, 1.0), "dark")
    box((2.6, -3.41, 1.25), (1.4, 0.02, 0.7), "black", bevel=0)
    with part("move_count", (2.6, -3.43, 1.25)):
        text("T-0", (2.6, -3.43, 1.25), 0.45, "glow_amber")
    for (x, y) in ((-3.6, -3.6), (-1.0, -3.6)):
        bollard((x, y))
    hazard_edge(8, -3.75)


def trash():
    """Trash: a skip for rejected work, 1 cell (4 m)."""
    box((0, 0, 0.1), (3.6, 3.6, 0.2), "dark", bevel=0.03)
    box((0, 0.3, 1.0), (2.8, 2.0, 1.6), "teal", bevel=0.06)
    with part("move_lid", (0, 1.34, 1.84)):
        box((0, 0.3, 1.84), (2.9, 2.1, 0.06), "dark", bevel=0.02)
        box((0, -0.72, 1.92), (0.8, 0.06, 0.1), "yellow", bevel=0.02)
    for x in (-1.0, 0, 1.0):
        box((x, -0.71, 1.0), (0.12, 0.04, 1.5), "teal", bevel=0.01)
    box((0, -0.73, 1.4), (1.2, 0.02, 0.4), "white", bevel=0)
    text("REJECTS", (0, -0.75, 1.4), 0.2, "black")
    for (x, y) in ((-1.1, -0.6), (1.1, -0.6), (-1.1, 1.2), (1.1, 1.2)):
        cyl((x, y, 0.28), 0.1, 0.12, "rubber", axis="X", seg=12, bevel=0)
    cyl((-1.3, -1.3, 0.55), 0.35, 0.9, "steel", seg=20)
    sphere((1.0, -1.3, 0.35), 0.25, "paper", scale=(1, 1, 0.7), seg=8)


# the sides of a junction: things come in at the back
FRONT, BACK, LEFT, RIGHT = (0, -1), (0, 1), (-1, 0), (1, 0)


def junction(colour, name, ins, outs):
    """The housing the belt junctions share, 1 cell (4 m): a gate on every side, high enough for people.

    `ins` and `outs` are the sides (dx, dy) things come in and go out by, for the arrows on the roof."""
    box((0, 0, 0.06), (3.96, 3.96, 0.12), "dark", bevel=0.02)
    box((0, 0, 0.17), (3.5, 3.5, 0.1), "rubber", bevel=0.01)
    for (x, y) in ((-1, -1), (1, -1), (-1, 1), (1, 1)):
        box((1.5 * x, 1.5 * y, 1.2), (0.84, 0.84, 2.16), colour, bevel=0.06)
        box((1.5 * x, 1.5 * y, 0.32), (0.9, 0.9, 0.4), "hazard", bevel=0.02)
        for k in range(3):  # a vent, low on the outside
            box((1.5 * x, 1.925 * y, 0.95 + k * 0.12), (0.5, 0.02, 0.05), "black", bevel=0)
    box((0, 0, 2.4), (3.9, 3.9, 0.3), colour, bevel=0.06)
    box((0, 0, 2.58), (3.5, 3.5, 0.08), "dark", bevel=0.02)
    # strip curtains: people and boxes push through
    for k in range(7):
        a = -0.93 + k * 0.31
        for s in (-1, 1):
            box((a, 1.72 * s + 0.02 * (k % 2), 1.3), (0.29, 0.02, 1.94), "tarp", bevel=0)
            box((1.72 * s + 0.02 * (k % 2), a, 1.3), (0.02, 0.29, 1.94), "tarp", bevel=0)
    for (dx, dy) in (FRONT, BACK, LEFT, RIGHT):
        o = text(name, (1.97 * dx, 1.97 * dy, 2.4), 0.24, "black" if colour in ("yellow", "white") else "paper")
        o.rotation_euler = (math.pi / 2, 0, math.atan2(dy, dx) + math.pi / 2)
    for (sides, way, m) in ((ins, -1, "paper"), (outs, 1, "line_yellow")):
        for (dx, dy) in sides:
            arrow(1.25 * dx, 1.25 * dy, math.atan2(dy * way, dx * way), m)


def arrow(x, y, angle, m):
    """An arrow painted on a junction's roof, pointing at `angle`."""
    c, s = math.cos(angle), math.sin(angle)
    box((x - 0.06 * c, y - 0.06 * s, 2.63), (0.66, 0.16, 0.02), m, bevel=0, rot=(0, 0, angle))
    for side in (-1, 1):
        # the two halves of the head meet at the tip, 0.35 ahead
        a = angle + side * 0.75
        box((x + 0.35 * c - 0.2 * math.cos(a), y + 0.35 * s - 0.2 * math.sin(a), 2.632), (0.44, 0.14, 0.02), m, bevel=0, rot=(0, 0, a))


def gate_light(k, dx, dy, glow):
    """The light over a gate, which blinks when it is that gate's turn."""
    with part(f"move_led_{k}", (1.97 * dx, 1.97 * dy, 2.12)):
        box((1.93 * dx, 1.93 * dy, 2.2), (0.1 if dx else 0.9, 0.1 if dy else 0.9, 0.08), glow, bevel=0.01)


def splitter():
    """Splitter: deals what comes in out to three sides in turn; the pointer on its roof goes round."""
    junction("teal", "SPLITTER", [BACK], [LEFT, FRONT, RIGHT])
    for k, side in enumerate((LEFT, FRONT, RIGHT)):
        gate_light(k, *side, "glow_green")
    cyl((0, 0, 2.68), 0.62, 0.14, "steel", seg=28)
    with part("move_pointer", (0, 0, 2.75)):
        cyl((0, 0, 2.79), 0.5, 0.1, "white", seg=28, bevel=0.01)
        box((-0.1, 0, 2.87), (0.7, 0.14, 0.06), "red", bevel=0.01)
        cyl((-0.52, 0, 2.87), 0.2, 0.06, "red", seg=3, bevel=0).rotation_euler = (0, 0, math.pi)


def merger():
    """Merger: three belts in, one out, each in its turn; two rollers on the roof draw them together."""
    junction("yellow", "MERGER", [LEFT, BACK, RIGHT], [FRONT])
    for k, side in enumerate((LEFT, BACK, RIGHT)):
        gate_light(k, *side, "glow_amber")
    box((0, 0, 2.66), (1.2, 0.9, 0.1), "steel", bevel=0.02)
    for s, n in ((-1, "a"), (1, "b")):
        box((0.56 * s, 0, 2.86), (0.08, 0.5, 0.4), "dark", bevel=0.02)
        with part(f"move_roller_{n}", (0, 0.22 * s, 2.9)):
            cyl((0, 0.22 * s, 2.9), 0.18, 1.0, "red", axis="X", seg=20, bevel=0.01)
            for q in range(4):  # ribs, so that one sees it turn
                a = q * math.pi / 2
                box((0, 0.22 * s + 0.18 * math.cos(a), 2.9 + 0.18 * math.sin(a)), (0.98, 0.05, 0.05), "white", bevel=0)


def filter_splitter():
    """Filter splitter: looks at each thing and sends the chosen kind straight on, the rest to the sides.
    The game stands the chosen thing on the plinth."""
    junction("white", "FILTER", [BACK], [FRONT, LEFT, RIGHT])
    gate_light(0, *FRONT, "glow_cyan")
    cyl((0, 0, 2.7), 0.8, 0.18, "dark", seg=32)
    cyl((0, 0, 2.8), 0.7, 0.04, "steel", seg=32, bevel=0.01)
    with part("move_ring", (0, 0, 2.76)):
        torus((0, 0, 2.79), 0.78, 0.035, "glow_cyan", seg=36, sides=6)
    # the scanner over the way in
    for x in (-0.95, 0.95):
        box((x, 1.9, 1.2), (0.1, 0.08, 1.9), "dark", bevel=0.01)
    with part("move_scan", (0, 1.9, 0.5)):
        box((0, 1.9, 0.5), (1.8, 0.05, 0.05), "glow_red", bevel=0)
        for x in (-0.95, 0.95):
            box((x, 1.9, 0.5), (0.14, 0.14, 0.16), "steel", bevel=0.01)


def university():
    """University: a lecture hall with columns where juniors are trained, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0.8, 2.2), (6.4, 4.4, 3.8), "white")
    box((0, 0.8, 4.2), (6.8, 4.8, 0.25), "dark")
    # pediment and columns
    for x in [-2.6 + k * 1.04 for k in range(6)]:
        cyl((x, -2.0, 2.15), 0.22, 3.6, "white", seg=20)
        box((x, -2.0, 0.42), (0.5, 0.5, 0.15), "white", bevel=0.02)
        box((x, -2.0, 3.93), (0.5, 0.5, 0.12), "white", bevel=0.02)
    box((0, -1.3, 4.15), (6.6, 1.9, 0.35), "white")
    o = box((0, -1.3, 4.65), (6.6, 1.9, 0.9), "white", rot=(0, 0, 0))
    text("UNIVERSITY", (0, -2.27, 4.15), 0.32, "black")
    for k in range(3):
        box((0, -2.6 - k * 0.3, 0.38 - k * 0.04), (5.6 - k * 0.3, 0.6, 0.12), "concrete", bevel=0.02)
    box((0, -1.42, 1.5), (1.4, 0.04, 2.4), "black", bevel=0)
    for sx, side in ((-1, "l"), (1, "r")):
        with part(f"move_door_{side}", (0.7 * sx, -1.47, 1.5)):
            box((0.35 * sx, -1.47, 1.5), (0.69, 0.06, 2.4), "wood", bevel=0.02)
            sphere((0.08 * sx, -1.53, 1.45), 0.04, "steel", seg=8)
    for x in (-2.3, -1.3, 1.3, 2.3):
        box((x, -1.43, 2.4), (0.7, 0.04, 1.2), "window", bevel=0)
    # mortarboard on the roof, a tree, a student
    with part("move_cap", (0, 0.8, 4.4)):
        box((0, 0.8, 4.62), (1.6, 1.6, 0.1), "black", bevel=0.01, rot=(0, 0, math.pi / 4))
        cyl((0, 0.8, 4.45), 0.5, 0.3, "black", seg=20, bevel=0)
        limb((0, 0.8, 4.68), (0.0, -0.28, 4.7), 0.02, "yellow", seg=6)
        limb((0.0, -0.28, 4.7), (0.0, -0.3, 4.4), 0.035, "yellow", seg=6, joint=False)
    tree(-2.8, 2.8, 4.5)
    hazard_edge(8, -3.75)


def product_owner():
    """Product owner: a person in front of a wall of sticky notes, writing stories, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "carpet", bevel=0)
    box((0, 3.3, 2.0), (7.2, 0.3, 3.4), "cladding")
    for x in (-3.5, 3.5):
        box((x, 0, 2.0), (0.25, 0.25, 3.4), "teal")
    box((0, 0, 3.8), (7.6, 7.6, 0.25), "teal")
    # the kanban board
    box((0, 3.1, 1.9), (5.6, 0.08, 2.2), "white", bevel=0.01)
    colours = ["yellow", "paper", "leaf", "yellow", "red"]
    for col in range(4):
        box((-2.1 + col * 1.4, 3.05, 2.85), (1.2, 0.01, 0.12), "dark", bevel=0)
        for row in range(4):
            box((-2.3 + col * 1.4 + (row % 2) * 0.35, 3.05, 2.5 - row * 0.42), (0.3, 0.01, 0.3), colours[(col + row) % 5], bevel=0)
    # the story being written: its notes go up on the board one by one
    for k in range(4):
        with part(f"move_note_{k}", (1.0 + (k % 2) * 0.36, 3.03, 2.35 - (k // 2) * 0.36)):
            box((1.0 + (k % 2) * 0.36, 3.03, 2.35 - (k // 2) * 0.36), (0.32, 0.01, 0.32), "sticky", bevel=0)
    with on_floor(0.36):
        # a meeting table with laptops
        box((-1.0, -0.6, 0.78), (3.0, 1.2, 0.06), "wood", bevel=0.01)
        for (x, y) in ((-2.3, -1.0), (0.3, -1.0), (-2.3, -0.2), (0.3, -0.2)):
            box((x, y, 0.4), (0.06, 0.06, 0.74), "dark", bevel=0)
        for x in (-1.8, -0.2):
            box((x, -0.6, 0.83), (0.36, 0.26, 0.02), "dark", bevel=0.005)
            box((x, -0.5, 0.95), (0.36, 0.02, 0.24), "dark", bevel=0.005, rot=(-0.3, 0, 0))
    for (x, y) in ((-2.6, 0.6), (2.8, 0.4)):
        cyl((x, y, 0.6), 0.25, 0.5, "teal", seg=16)
        for k in range(5):
            a = k * math.tau / 5
            sphere((x + 0.15 * math.cos(a), y + 0.15 * math.sin(a), 1.1), 0.2, "leaf", scale=(1, 1, 1.5), seg=8)
    hazard_edge(8, -3.75)


def stool(x, y):
    cyl((x, y, 0.44), 0.2, 0.06, "chair", seg=20, bevel=0.02)
    cyl((x, y, 0.23), 0.03, 0.4, "steel", seg=10, bevel=0)
    cyl((x, y, 0.02), 0.2, 0.03, "steel", seg=20, bevel=0)


def canopy(top=4.4):
    """A steel frame roof over an open floor, so a 2x2 space still dwarfs a person."""
    for x in (-3.5, 3.5):
        for y in (-3.5, 3.5):
            box((x, y, 0.33 + top / 2), (0.22, 0.22, top), "steel", bevel=0.02)
            box((x, y, 0.42), (0.4, 0.4, 0.18), "concrete", bevel=0.02)
    for x in (-3.5, 3.5):
        box((x, 0, top + 0.25), (0.25, 7.25, 0.4), "teal", bevel=0.02)
    for y in (-3.5, 0.0, 3.5):
        box((0, y, top + 0.25), (7.25, 0.22, 0.35), "teal" if abs(y) > 1 else "steel", bevel=0.02)
    for x in (-1.5, 1.5):
        for y in (-1.75, 1.75):
            limb((x, y, top + 0.1), (x, y, top - 0.6), 0.01, "black", seg=4, joint=False)
            cyl((x, y, top - 0.65), 0.28, 0.12, "dark", seg=16)
            cyl((x, y, top - 0.72), 0.24, 0.02, "glow_white", seg=16, bevel=0)


def bug_bash():
    """Bug bash: people hunting bugs around a bug zapper, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "carpet", bevel=0)
    # two people at one desk, and a second desk behind them
    with on_floor(0.36):
        for y in (-0.6, 1.9):
            box((0, y, 0.735), (3.0, 0.8, 0.04), "white", bevel=0.01)
            for x in (-1.4, 1.4):
                box((x, y, 0.36), (0.05, 0.7, 0.72), "dark", bevel=0.01)
        for (x, who) in ((-0.8, "_a"), (0.8, "_b")):
            stool(x, 0.0)
            box((x, -0.87, 0.82), (0.05, 0.05, 0.16), "dark", bevel=0)
            box((x, -0.87, 0.76), (0.24, 0.18, 0.015), "dark", bevel=0)
            box((x, -0.48, 0.765), (0.44, 0.15, 0.02), "dark", bevel=0.004)
            monitor(x, -0.86, 1.08, "red", who)
    # the zapper
    cyl((2.4, 2.6, 0.6), 0.4, 0.6, "dark", seg=20)
    cyl((2.4, 2.6, 2.0), 0.3, 2.2, "window", seg=20)
    with part("move_zap", (2.4, 2.6, 2.0)):
        cyl((2.4, 2.6, 2.0), 0.35, 2.2, "glow_purple", seg=20)
    for k in range(12):
        a = k * math.tau / 12
        limb((2.4 + 0.45 * math.cos(a), 2.6 + 0.45 * math.sin(a), 0.9), (2.4 + 0.45 * math.cos(a), 2.6 + 0.45 * math.sin(a), 3.1), 0.015, "steel", seg=4, joint=False)
    cyl((2.4, 2.6, 3.2), 0.55, 0.15, "dark", seg=20)
    # bugs on the floor and on the desks
    for i, (x, y, z) in enumerate(((-2.6, 2.4, 0.47), (-2.2, 0.9, 0.47), (0.9, 1.9, 1.22), (-2.8, -2.4, 0.47), (2.7, -1.6, 0.47))):
        with part(f"move_bug_{i}", (x, y, z)):
            sphere((x, y, z), 0.18, "bug", scale=(0.8, 1.2, 0.6), seg=10)
            sphere((x, y - 0.21, z), 0.08, "black", seg=8)
            for k in (-1, 1):
                for dy in (-0.1, 0.0, 0.1):
                    limb((x, y + dy, z), (x + 0.24 * k, y + dy * 1.6, z - 0.1), 0.012, "black", seg=4, joint=False)
    box((-2.0, 3.3, 1.6), (3.0, 0.08, 1.4), "white", bevel=0.01)
    text("BUGS FOUND: 0", (-2.0, 3.25, 1.6), 0.25, "red")
    box((-2.0, 3.4, 0.8), (0.1, 0.1, 1.6), "dark", bevel=0)
    canopy()
    hazard_edge(8, -3.75)


def hackathon():
    """Hackathon: a long night at a long table, pizza included, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "carpet", bevel=0)
    with on_floor(0.36):
        box((0, -0.6, 0.735), (4.0, 1.0, 0.04), "wood", bevel=0.01)
        for x in (-1.9, 1.9):
            box((x, -0.6, 0.36), (0.06, 0.9, 0.72), "dark", bevel=0.01)
        for (x, who) in ((-0.9, "_a"), (0.9, "_b")):
            stool(x, 0.1)
            box((x, -0.38, 0.765), (0.4, 0.26, 0.02), "steel", bevel=0.005)
            monitor(x, -0.52, 0.91, "cyan", who, w=0.42, h=0.28)
        for x in (-1.6, 0.0, 1.55):
            box((x, -0.8, 0.775), (0.45, 0.45, 0.04), "cardboard", bevel=0.005)
        cyl((0.0, -0.8, 0.8), 0.19, 0.015, "pizza", seg=20, bevel=0)
        for k in range(5):
            cyl((-1.2 + k * 0.5, -1.0, 0.815), 0.035, 0.12, "red" if k % 2 else "teal", seg=10, bevel=0)
    # a banner on a frame and beanbags
    for x in (-3.0, 3.0):
        box((x, 2.8, 1.5), (0.1, 0.1, 3.0), "steel", bevel=0)
    box((0, 2.8, 2.7), (6.0, 0.04, 0.8), "teal", bevel=0)
    text("HACKATHON", (0, 2.77, 2.7), 0.5, "white")
    for (x, y, m) in ((-2.6, 1.8, "red"), (2.6, 1.6, "yellow")):
        sphere((x, y, 0.62), 0.55, m, scale=(1.1, 1.1, 0.6), seg=12)
    canopy()
    hazard_edge(8, -3.75)


def coffee_machine():
    """Coffee machine: an espresso bar that keeps the people going, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "concrete", bevel=0)
    box((0, 0.8, 0.85), (5.0, 1.0, 1.0), "wood", bevel=0.02)
    box((0, 0.8, 1.38), (5.2, 1.1, 0.06), "dark", bevel=0.01)
    # the machine
    box((0.6, 1.0, 1.85), (2.2, 0.8, 0.9), "steel", bevel=0.04)
    for x in (-0.1, 0.6, 1.3):
        cyl((x, 0.56, 1.7), 0.08, 0.15, "dark", axis="Y", seg=12)
        cyl((x, 0.5, 1.55), 0.05, 0.12, "dark", seg=10, bevel=0)
    for x in (0.1, 1.1):
        gauge((x, 0.58, 2.1))
        with part("move_needle_0" if x < 1 else "move_needle_1", (x, 0.55, 2.08)):
            box((x, 0.548, 2.115), (0.012, 0.004, 0.07), "red", bevel=0)
    # the pour, and the cup under it
    cyl((0.6, 0.5, 1.45), 0.05, 0.09, "white", seg=12, bevel=0)
    with part("move_pour", (0.6, 0.5, 1.52)):
        cyl((0.6, 0.5, 1.5), 0.012, 0.12, "coffee", seg=8, bevel=0)
    cyl((1.9, 1.0, 2.6), 0.35, 1.4, "white", seg=20)
    cyl((1.9, 1.0, 3.4), 0.4, 0.2, "dark", seg=20)
    for k in range(4):
        cyl((-1.8 + k * 0.25, 0.5, 1.47), 0.05, 0.1, "white", seg=10, bevel=0)
        cyl((-1.8 + k * 0.25, 0.5, 1.52), 0.045, 0.005, "coffee", seg=10, bevel=0)
    # sacks of beans and a chalk menu
    for (x, y) in ((-3.0, 2.8), (-2.4, 3.0), (-2.7, 2.3)):
        sphere((x, y, 0.65), 0.35, "cardboard", scale=(1, 0.8, 0.9), seg=10)
    box((0, 3.4, 2.2), (3.0, 0.1, 1.6), "black", bevel=0.02)
    text("COFFEE 0.00", (0, 3.34, 2.4), 0.3, "white")
    text("(paid in sleep)", (0, 3.34, 1.9), 0.18, "white")
    for x in (-1.5, 0.0, 1.5):
        cyl((x, -0.4, 0.75), 0.22, 0.06, "dark", seg=16)
        cyl((x, -0.4, 0.5), 0.04, 0.45, "steel", seg=8, bevel=0)
    canopy()
    hazard_edge(8, -3.75)


def ai_lab():
    """AI lab: a clean room where features get AI put in them, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.2, 7.2, 0.06), "paper", bevel=0)
    # white shell with rounded corner posts, glass at the front and the sides
    box((0, 3.4, 2.4), (7.0, 0.25, 4.2), "white")
    for x in (-3.45, 3.45):
        for y in (-3.3, 3.4):
            cyl((x, y, 2.4), 0.2, 4.2, "white", seg=20)
        box((x, 0.05, 0.75), (0.16, 6.5, 0.8), "white", bevel=0.03)
        box((x, 0.05, 2.7), (0.05, 6.4, 3.1), "glass", bevel=0)
        box((x, 0.05, 2.7), (0.1, 0.08, 3.1), "steel", bevel=0.01)
    for x in (-2.45, 2.45):
        box((x, -3.3, 2.35), (1.8, 0.05, 3.9), "glass", bevel=0)
        box((x * 0.63, -3.3, 2.35), (0.1, 0.12, 3.9), "steel", bevel=0.02)
        for z in (1.0, 3.0):
            box((x, -3.34, z), (1.7, 0.02, 0.12), "case_purple", bevel=0)
    box((0, 0, 4.65), (7.4, 7.3, 0.35), "white", bevel=0.1)
    box((0, -3.62, 4.65), (7.1, 0.05, 0.1), "glow_purple", bevel=0)
    # the sign on the roof edge
    box((0, -3.2, 5.3), (4.4, 0.25, 0.95), "case_purple", bevel=0.05)
    text("AI LAB", (0, -3.34, 5.3), 0.75, "white")
    for x in (-1.6, 1.6):
        box((x, -3.0, 4.95), (0.12, 0.12, 0.4), "steel", bevel=0)
    # air handling on the roof, a clean room breathes a lot
    for x in (-2.0, 2.0):
        box((x, 1.5, 5.25), (2.2, 2.4, 0.9), "steel")
        cyl((x, 1.5, 5.71), 0.75, 0.05, "black", seg=28, bevel=0)
        with part("move_fan_0" if x < 0 else "move_fan_1", (x, 1.5, 5.76)):
            fan((x, 1.5, 5.76), 0.7, blades=7)
    # the model itself: a glowing core that hangs in two turning rings, over the bench
    cyl((0, 0.6, 4.2), 0.5, 0.5, "steel", seg=28, r2=0.8)
    cyl((0, 0.6, 3.85), 0.14, 0.5, "dark", seg=16, bevel=0)
    sphere((0, 0.6, 3.0), 0.42, "window", seg=24)
    with part("move_core", (0, 0.6, 3.0)):
        sphere((0, 0.6, 3.0), 0.5, "glow_purple", seg=20)
    with part("move_ring_0", (0, 0.6, 3.0)):
        torus((0, 0.6, 3.0), 0.95, 0.045, "steel", seg=40)
        for k in range(6):
            a = k * math.tau / 6
            box((0.95 * math.cos(a), 0.6 + 0.95 * math.sin(a), 3.0), (0.14, 0.14, 0.14), "case_purple" if k % 2 else "white", bevel=0.02)
    with part("move_ring_1", (0, 0.6, 3.0)):
        torus((0, 0.6, 3.0), 0.75, 0.035, "yellow", axis="Y", seg=36)
        for sx in (-1, 1):
            sphere((0.75 * sx, 0.6, 3.0), 0.09, "glow_cyan", seg=10)
    # the bench: a carton gets a chip put on its lid by the head that comes down from the core
    box((0, 0.6, 0.75), (2.4, 1.6, 0.8), "white", bevel=0.05)
    box((0, 0.6, 1.17), (2.2, 1.4, 0.05), "steel", bevel=0.01)
    box((0, 0.6, 1.45), (0.8, 0.62, 0.52), "cardboard", bevel=0.02)
    box((0, 0.6, 1.45), (0.1, 0.64, 0.54), "case_purple", bevel=0.005)
    with part("move_chip", (0, 0.6, 1.74)):
        box((0, 0.6, 1.74), (0.28, 0.28, 0.05), "glow_purple", bevel=0)
    with part("move_head_tool", (0, 0.6, 2.5)):
        cyl((0, 0.6, 2.3), 0.07, 0.5, "steel", seg=12, bevel=0)
        cyl((0, 0.6, 2.02), 0.16, 0.1, "dark", seg=16, bevel=0.01)
    for x in (-0.95, 0.95):
        limb((x, 0.6, 1.2), (x, 0.6, 1.75), 0.03, "steel", seg=8)
        sphere((x, 0.6, 1.78), 0.07, "glow_cyan", seg=10)
    # racks along the back wall
    lights = []
    for k in range(4):
        x = -2.55 + k * 1.7
        box((x, 2.8, 1.55), (1.3, 0.8, 2.4), "black", bevel=0.03)
        for r in range(6):
            box((x, 2.39, 0.65 + r * 0.36), (1.1, 0.02, 0.26), "dark", bevel=0)
            lights.append((x - 0.4, 0.65 + r * 0.36, "glow_purple" if (k + r) % 3 else "glow_cyan"))
        cable((x, 2.7, 2.75), (0, 0.7, 4.3), sag=0.25, n=6, r=0.035, m="case_purple")
    for g in range(3):
        with part(f"move_led_{g}", (0, 2.37, 1.5)):
            for i, (x, z, glow) in enumerate(lights):
                if (i * 5 + i // 6) % 3 == g:
                    for d in range(4):
                        box((x + d * 0.14, 2.37, z), (0.08, 0.01, 0.05), glow, bevel=0)
    # a standing desk by the door, for the researcher (`crew` in the client's people.rs)
    with on_floor(0.36):
        box((-1.05, -2.2, 0.55), (0.9, 0.5, 1.1), "white", bevel=0.04)
        box((2.4, -1.4, 0.4), (0.9, 1.6, 0.8), "cardboard", bevel=0.03)
        box((2.4, -1.4, 0.4), (0.92, 0.12, 0.82), "tape_red", bevel=0)
    monitor(-1.05, -2.3, 1.42, "purple", w=0.62, h=0.37)
    box((-1.05, -2.3, 1.2), (0.06, 0.05, 0.1), "dark", bevel=0)
    for x in (-3.0, 3.0):
        lamp_wall((x, -3.4, 4.1))
    for x in (-1.45, 1.45):
        bollard((x, -3.72))
    hazard_edge(8, -3.75)


def roof_sign(words, y, z, w, m, size=0.75):
    """A name on the roof edge, on two posts."""
    box((0, y, z), (w, 0.25, 0.95), m, bevel=0.05)
    text(words, (0, y - 0.14, z), size, "white")
    for x in (-w * 0.36, w * 0.36):
        box((x, y + 0.2, z - 0.35), (0.12, 0.12, 0.4), "steel", bevel=0)


def work_table(x, y, w, d, m="white"):
    """A table with its top at 0.755 m, like the ones in the other rooms."""
    box((x, y, 0.735), (w, d, 0.04), m, bevel=0.01)
    for sx in (-1, 1):
        box((x + sx * (w / 2 - 0.1), y, 0.36), (0.05, d - 0.1, 0.72), "dark", bevel=0.01)


def work_place(x, y, glow, who):
    """A stool at (x, y) with a keyboard and a screen on the table in front of it (`STOOL` in people.rs)."""
    stool(x, y)
    box((x, y - 0.87, 0.82), (0.05, 0.05, 0.16), "dark", bevel=0)
    box((x, y - 0.87, 0.76), (0.24, 0.18, 0.015), "dark", bevel=0)
    box((x, y - 0.48, 0.765), (0.44, 0.15, 0.02), "dark", bevel=0.004)
    monitor(x, y - 0.86, 1.08, glow, who)


def integration_desk():
    """Integration desk: a wall of sockets where everything gets plugged into everything, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "carpet", bevel=0)
    # the frame: a tall switchboard at the back, a light roof on two posts at the front
    box((0, 3.2, 2.7), (7.0, 0.5, 4.7), "dark", bevel=0.05)
    for x in (-3.4, 3.4):
        box((x, -3.3, 2.6), (0.22, 0.22, 4.5), "steel", bevel=0.02)
        box((x, 0, 4.95), (0.25, 7.0, 0.3), "yellow", bevel=0.02)
        box((x, -3.3, 0.45), (0.42, 0.42, 0.2), "concrete", bevel=0.02)
    box((0, 0.9, 5.12), (7.3, 5.0, 0.14), "cladding", bevel=0.02)
    box((0, -3.3, 4.95), (7.0, 0.22, 0.3), "yellow", bevel=0.02)
    roof_sign("INTEGRATIONS", -3.2, 5.6, 6.0, "teal", 0.68)
    # the switchboard: panels of sockets, each lit when something talks to it
    sockets = []
    for px in range(4):
        x0 = -2.55 + px * 1.7
        box((x0, 2.93, 2.8), (1.5, 0.06, 3.7), "steel", bevel=0.02)
        for i in range(4):
            for k in range(7):
                p = (x0 - 0.51 + i * 0.34, 2.87, 1.3 + k * 0.5)
                sockets.append(p)
                cyl(p, 0.09, 0.05, "black", axis="Y", seg=10, bevel=0)
    for g in range(4):
        glow = ("glow_cyan", "glow_green", "glow_amber", "glow_cyan")[g]
        with part(f"move_led_{g}", (0, 2.86, 2.8)):
            for i, (x, y, z) in enumerate(sockets):
                if (i * 5 + i // 7) % 4 == g:
                    box((x, 2.88, z + 0.17), (0.12, 0.012, 0.05), glow, bevel=0)
    # patch cables in loops from socket to socket: the more integrations, the less anybody dares to touch it
    colours = ("line_yellow", "jacket_blue", "tape_red", "case_green", "case_purple", "white")
    for k in range(26):
        a, b = sockets[(k * 37 + 5) % len(sockets)], sockets[(k * 53 + 31) % len(sockets)]
        out = 0.12 + 0.05 * (k % 4)
        cable((a[0], a[1] - 0.04, a[2]), (b[0], b[1] - 0.04, b[2]), sag=0.25 + 0.1 * (k % 3), n=6, r=0.028, m=colours[k % 6])
        for p in (a, b):
            cyl((p[0], p[1] - 0.08, p[2]), 0.05, out, colours[k % 6], axis="Y", seg=8, bevel=0)
    # cables come down from a tray and into the desk
    box((0, 0.6, 4.55), (6.6, 0.5, 0.08), "steel", bevel=0)
    for k in range(6):
        cable((-1.8 + k * 0.72, 0.6, 4.5), (-1.5 + k * 0.6, -0.45, 1.2), sag=0.1, n=5, r=0.03, m=colours[k])
    with on_floor(0.36):
        # two people who know where every cable goes, back to the wall of them
        work_table(0, -0.6, 4.0, 0.9)
        for (x, who) in ((-1.0, "_a"), (1.0, "_b")):
            work_place(x, 0.0, "cyan", who)
        # the adapter being made, on the middle of the desk
        box((0, -0.55, 0.84), (0.5, 0.34, 0.16), "dark", bevel=0.03)
        with part("move_plug", (0, -0.55, 1.2)):
            box((0, -0.55, 1.2), (0.3, 0.22, 0.2), "line_yellow", bevel=0.03)
            for sx in (-0.08, 0.08):
                box((sx, -0.55, 1.05), (0.04, 0.09, 0.12), "steel", bevel=0)
        # reels of cable waiting by the side
        for (x, y, m) in ((2.9, 1.2, "line_yellow"), (2.9, 0.2, "jacket_blue"), (-2.9, 1.1, "case_purple")):
            cyl((x, y, 0.4), 0.28, 0.4, m, axis="X", seg=20, bevel=0)
            for d in (-0.22, 0.22):
                cyl((x + d, y, 0.4), 0.4, 0.04, "wood", axis="X", seg=20, bevel=0)
    for x in (-2.6, 2.6):
        bollard((x, -3.72))
    hazard_edge(8, -3.75)


def app_studio():
    """App studio: a glass studio around one enormous phone, 3x3 cells (12 m)."""
    pad(12)
    box((0, 0, 0.33), (11.2, 11.2, 0.06), "wood", bevel=0)
    # back and side walls, glass at the front, a roof with a skylight
    box((0, 5.3, 3.2), (11.0, 0.3, 5.8), "teal", bevel=0.03)
    for x in (-5.4, 5.4):
        box((x, 2.9, 3.2), (0.25, 5.0, 5.8), "teal", bevel=0.03)
        box((x, -2.4, 3.2), (0.06, 5.4, 5.6), "glass", bevel=0)
        for y in (-5.2, -2.4, 0.35):
            box((x, y, 3.2), (0.2, 0.2, 5.8), "steel", bevel=0.02)
        box((x * 0.7, -5.25, 3.2), (3.0, 0.06, 5.6), "glass", bevel=0)
        for k in (2.35, 5.2):
            box((x / 5.4 * k, -5.25, 3.2), (0.16, 0.16, 5.8), "steel", bevel=0.02)
        box((x * 0.7, -5.25, 2.2), (3.0, 0.1, 0.1), "steel", bevel=0)
    for (x, sx) in ((-3.9, 3.6), (3.9, 3.6)):
        box((x, 0, 6.2), (sx, 11.2, 0.35), "white", bevel=0.06)
    for (y, sy) in ((-4.4, 2.4), (4.4, 2.4)):
        box((0, y, 6.2), (4.3, sy, 0.35), "white", bevel=0.06)
    box((0, 0, 6.25), (4.3, 6.5, 0.06), "glass", bevel=0)
    for y in (-1.6, 0.0, 1.6):
        box((0, y, 6.25), (4.3, 0.12, 0.2), "steel", bevel=0)
    roof_sign("APP STUDIO", -5.1, 6.9, 5.6, "jacket_blue", 0.8)
    # the phone: it hangs from a gantry over a round table and fills up with icons as the app gets made
    cyl((0, 1.4, 0.5), 1.7, 0.3, "white", seg=48, bevel=0.03)
    cyl((0, 1.4, 0.67), 1.5, 0.05, "glow_cyan", seg=48, bevel=0)
    cyl((0, 1.4, 0.7), 1.42, 0.05, "dark", seg=48, bevel=0)
    with on_floor(0.36):
        box((0, 1.4, 2.6), (2.0, 0.22, 4.0), "black", bevel=0.1)
        box((0, 1.4, 2.6), (2.06, 0.14, 4.06), "steel", bevel=0.07)
        with part("move_glass", (0, 1.28, 2.6)):
            box((0, 1.285, 2.6), (1.84, 0.01, 3.7), "screen_cyan", bevel=0)
        colours = ("glow_cyan", "glow_green", "glow_amber", "glow_purple", "glow_red", "glow_white")
        for row in range(5):
            with part(f"move_icons_{row}", (0, 1.27, 3.95 - row * 0.62)):
                for col in range(3):
                    x = -0.56 + col * 0.56
                    box((x, 1.275, 3.95 - row * 0.62), (0.4, 0.014, 0.4), colours[(row * 2 + col * 5) % 6], bevel=0)
        box((0, 1.275, 0.86), (0.6, 0.014, 0.04), "glow_white", bevel=0)
    for x in (-1.5, 1.5):
        box((x, 1.4, 3.3), (0.18, 0.3, 5.4), "yellow", bevel=0.02)
    box((0, 1.4, 5.75), (3.4, 0.4, 0.3), "yellow", bevel=0.02)
    # the print head that runs across the glass, line by line
    with part("move_head_tool", (0, 1.05, 4.6)):
        box((0, 1.05, 4.6), (3.1, 0.14, 0.12), "steel", bevel=0.02)
        box((0, 0.98, 4.6), (0.4, 0.22, 0.3), "yellow", bevel=0.03)
        box((0, 1.12, 4.6), (1.9, 0.02, 0.04), "glow_cyan", bevel=0)
    # two designers, who disagree about the corners
    with on_floor(0.36):
        for (x, who) in ((-3.0, "_a"), (3.0, "_b")):
            work_table(x, -2.0, 2.2, 0.9)
            work_place(x, -1.4, "cyan", who)
            box((x + 0.75, -1.85, 0.84), (0.1, 0.18, 0.16), "jacket_yellow", bevel=0.01)
        # moodboards on both sides of the phone
        for side in (-1, 1):
            for k in range(6):
                x, z = side * (2.6 + (k % 3) * 0.85), 1.7 + (k // 3) * 1.25
                box((x, 5.12, z), (0.7, 0.03, 1.05), "black", bevel=0.01)
                box((x, 5.1, z), (0.6, 0.012, 0.92), ("sticky", "jacket_blue", "tape_red", "leaf", "case_purple", "paper")[(k + (side > 0) * 2) % 6], bevel=0)
        # a lounge corner: beanbags and a plant that the art direction asked for
        for (x, y, m) in ((-4.3, -4.0, "tape_red"), (-3.1, -4.3, "jacket_yellow"), (4.2, -4.1, "jacket_blue")):
            sphere((x, y, 0.3), 0.5, m, scale=(1, 1, 0.62), seg=18)
            sphere((x, y + 0.22, 0.58), 0.32, m, scale=(1, 0.7, 0.8), seg=14)
        for (x, y) in ((-4.6, 3.9), (4.6, 3.9)):
            cyl((x, y, 0.35), 0.35, 0.7, "white", seg=20)
            for k in range(6):
                a = k * math.tau / 6
                sphere((x + 0.25 * math.cos(a), y + 0.25 * math.sin(a), 1.1 + 0.25 * (k % 2)), 0.3, "leaf", scale=(1, 1, 1.5), seg=8)
    for x in (-3.6, 3.6):
        for y in (-3.0, 3.0):
            cyl((x, y, 5.85), 0.4, 0.14, "dark", seg=18)
            cyl((x, y, 5.77), 0.34, 0.02, "glow_white", seg=18, bevel=0)
    for x in (-2.0, 2.0):
        bollard((x, -5.72))
    hazard_edge(12, -5.75)


def eval_bench():
    """Eval bench: a test tunnel that shows every block a question it hasn't seen, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "concrete", bevel=0)
    # the tunnel the blocks go through, from side to side: two white blocks with a window between them
    for x in (-2.3, 2.3):
        box((x, -1.2, 1.75), (2.2, 2.6, 2.8), "white", bevel=0.12)
        box((x, -1.2, 0.5), (2.3, 2.7, 0.3), "dark", bevel=0.03)
        box((x + math.copysign(1.11, x), -1.2, 1.35), (0.03, 1.4, 1.2), "black", bevel=0)
        box((x, -2.52, 2.75), (2.0, 0.03, 0.18), "yellow", bevel=0)
    box((0, -1.2, 3.35), (6.9, 2.8, 0.45), "yellow", bevel=0.06)
    box((0, -1.2, 0.75), (2.4, 1.3, 0.5), "steel", bevel=0.03)
    box((0, -1.2, 1.02), (2.4, 0.95, 0.06), "rubber", bevel=0)
    box((0, -2.45, 2.05), (2.4, 0.04, 1.9), "glass", bevel=0)
    # the block under test, and the ring that reads it
    box((0, -1.2, 1.32), (0.8, 0.56, 0.46), "dark", bevel=0.05)
    text("</>", (0, -1.49, 1.32), 0.24, "white")
    with part("move_scan", (-0.75, -1.2, 1.6)):
        torus((-0.75, -1.2, 1.6), 0.78, 0.07, "steel", axis="X", seg=36)
        torus((-0.75, -1.2, 1.6), 0.7, 0.03, "glow_cyan", axis="X", seg=36)
    # a big dial on top: how sure the model was, against how right it was
    box((0, -1.0, 4.65), (2.9, 0.5, 2.1), "dark", bevel=0.08)
    cyl((0, -1.27, 4.4), 0.95, 0.04, "paper", axis="Y", seg=40, bevel=0)
    box((0, -1.27, 3.9), (2.2, 0.06, 0.8), "dark", bevel=0)
    for k in range(9):
        a = math.pi * k / 8
        box((0.8 * math.cos(a), -1.3, 4.4 + 0.8 * math.sin(a)), (0.16, 0.012, 0.05), "case_red" if k > 5 else ("line_yellow" if k > 3 else "case_green"),
            bevel=0, rot=(0, -a, 0))
    with part("move_needle", (0, -1.32, 4.4)):
        box((0, -1.32, 4.75), (0.05, 0.015, 0.7), "case_red", bevel=0)
        cyl((0, -1.32, 4.4), 0.09, 0.03, "black", axis="Y", seg=16, bevel=0)
    text("EVALS", (0, -1.31, 3.97), 0.36, "white")
    # pass and fail, on a mast each
    for (x, name, glow) in ((-3.0, "move_led_0", "glow_red"), (3.0, "move_led_1", "glow_green")):
        cyl((x, -1.9, 3.95), 0.07, 0.8, "steel", seg=12, bevel=0)
        cyl((x, -1.9, 4.38), 0.2, 0.08, "dark", seg=20, bevel=0.01)
        cyl((x, -1.9, 4.6), 0.16, 0.36, "window", seg=20)
        with part(name, (x, -1.9, 4.6)):
            cyl((x, -1.9, 4.6), 0.18, 0.38, glow, seg=20, bevel=0)
    # the back: a wall of recorded runs, and the printer that writes the report
    box((0, 2.9, 1.9), (6.6, 1.0, 3.1), "teal", bevel=0.05)
    for k in range(6):
        box((-2.7 + k * 1.08, 2.37, 2.1), (0.95, 0.03, 2.4), "dark", bevel=0.01)
        cyl((-2.7 + k * 1.08, 2.33, 2.65), 0.33, 0.05, "steel", axis="Y", seg=20, bevel=0.01)
        with part(f"move_reel_{k}", (-2.7 + k * 1.08, 2.29, 2.65)):
            for q in range(3):
                a = q * math.tau / 3
                box((-2.7 + k * 1.08 + 0.17 * math.cos(a), 2.29, 2.65 + 0.17 * math.sin(a)), (0.16, 0.02, 0.09), "black", bevel=0, rot=(0, -a, 0))
        box((-2.7 + k * 1.08, 2.33, 1.5), (0.7, 0.04, 0.5), "black", bevel=0)
    for g in range(2):
        with part(f"move_bars_{g}", (0, 2.3, 1.5)):
            for k in range(6):
                if k % 2 == g:
                    for q in range(5):
                        h = 0.12 + 0.07 * ((k * 3 + q * 2) % 5)
                        box((-2.96 + k * 1.08 + q * 0.13, 2.3, 1.28 + h / 2), (0.08, 0.01, h), "glow_green" if (k + q) % 4 else "glow_red", bevel=0)
    with on_floor(0.36):
        box((2.7, 0.9, 0.55), (1.3, 0.9, 1.1), "white", bevel=0.05)
        box((2.7, 0.44, 0.75), (0.8, 0.04, 0.08), "black", bevel=0)
        box((2.7, 0.25, 0.62), (0.9, 0.5, 0.04), "dark", bevel=0.01)
        with part("move_sheet", (2.7, 0.24, 0.67)):
            box((2.7, 0.24, 0.67), (0.6, 0.44, 0.02), "paper", bevel=0)
            box((2.7, 0.24, 0.683), (0.4, 0.05, 0.006), "case_green", bevel=0)
    pipe([(-3.2, 2.0, 3.3), (-3.2, 0.0, 3.5)], 0.1, "steel", flanges=False)
    pipe([(3.2, 2.0, 3.3), (3.2, 0.0, 3.5)], 0.1, "steel", flanges=False)
    for x in (-1.3, 1.3):
        bollard((x, -3.72))
    hazard_edge(8, -3.75)


def platform_team():
    """Platform team: a real platform, on legs, with the team on top and other people's apps bolted under it, 3x3 cells (12 m)."""
    pad(12)
    box((0, 0, 0.33), (11.3, 11.3, 0.06), "concrete", bevel=0)
    top = 4.0
    # legs, beams and the deck
    for x in (-5.0, 0.0, 5.0):
        for y in (-4.6, 4.6):
            box((x, y, 0.33 + (top - 0.33) / 2), (0.4, 0.4, top - 0.33), "steel", bevel=0.03)
            box((x, y, 0.45), (0.75, 0.75, 0.24), "concrete", bevel=0.03)
            box((x, y, 2.2), (0.46, 0.46, 0.3), "yellow", bevel=0)
    for y in (-4.6, 4.6):
        box((0, y, top - 0.3), (10.8, 0.3, 0.45), "teal", bevel=0.02)
        for x in (-5.0, 0.0):
            limb((x + 0.2, y, 3.1), (x + 0.9, y, top - 0.4), 0.06, "steel", seg=8, joint=False)
            limb((x + 4.8, y, 3.1), (x + 4.1, y, top - 0.4), 0.06, "steel", seg=8, joint=False)
    for x in (-5.0, -1.7, 1.7, 5.0):
        box((x, 0, top - 0.3), (0.3, 9.4, 0.4), "teal", bevel=0.02)
    box((0, 0, top), (11.0, 10.0, 0.2), "dark", bevel=0.03)
    box((0, 0, top + 0.115), (10.6, 9.6, 0.03), "carpet", bevel=0)
    box((0, -5.02, top), (11.0, 0.05, 0.26), "glow_cyan", bevel=0)
    railing(-5.35, 5.35, -4.85, 4.85, top + 0.1)
    box((0, -5.15, top + 0.75), (5.4, 0.14, 0.95), "teal", bevel=0.05)
    text("PLATFORM", (0, -5.24, top + 0.75), 0.78, "white")
    # stairs up the side
    for k in range(12):
        box((5.55, -3.9 + k * 0.42, 0.62 + k * 0.29), (0.7, 0.4, 0.06), "steel", bevel=0)
    for x in (5.22, 5.88):
        limb((x, -4.1, 0.5), (x, 0.9, 4.0), 0.05, "yellow", seg=8, joint=False)
    # under the deck: the apps, in racks, all plugged into one login
    for (x, m, words) in ((-3.3, "jacket_blue", "APP 1"), (3.3, "case_green", "APP 2")):
        box((x, 0.6, 1.75), (2.4, 4.6, 2.7), "white", bevel=0.08)
        box((x, -1.72, 1.75), (2.0, 0.04, 2.3), m, bevel=0.01)
        text(words, (x, -1.75, 2.3), 0.5, "white")
        for q in range(3):
            box((x, -1.75, 1.0 + q * 0.3), (1.5, 0.02, 0.12), "paper", bevel=0)
        pipe([(x, 0.6, 3.05), (x, 0.6, 3.75)], 0.18, "steel", flanges=False)
    cyl((0, 0.4, 1.9), 0.85, 3.1, "dark", seg=32)
    cyl((0, 0.4, 0.55), 1.1, 0.4, "steel", seg=32)
    for k in range(4):
        with part(f"move_ring_{k}", (0, 0.4, 0.95 + k * 0.62)):
            cyl((0, 0.4, 0.95 + k * 0.62), 0.88, 0.2, "glow_cyan", seg=32, bevel=0)
    for x in (-1, 1):
        for z in (1.2, 2.3):
            pipe([(x * 0.8, 0.4, z), (x * 2.1, 0.4, z)], 0.12, "yellow", flanges=False)
    # on top: a round of desks, a screen everybody can see, and an antenna
    with on_floor(top + 0.13):
        for (x, y, who) in ((-2.9, -1.4, "_a"), (0.0, -1.4, "_b"), (2.9, -1.4, "_c")):
            work_table(x, y - 0.6, 2.0, 0.9)
            work_place(x, y, "cyan", who)
        box((0, 3.6, 1.7), (6.6, 0.25, 2.6), "dark", bevel=0.05)
        for x in (-2.6, 2.6):
            box((x, 3.75, 0.4), (0.25, 0.4, 0.8), "steel", bevel=0.02)
        box((0, 3.46, 1.75), (6.3, 0.02, 2.3), "screen_cyan", bevel=0)
        # the map of who depends on whom
        nodes = [(-2.4, 1.3), (-1.3, 2.3), (0.0, 1.6), (1.2, 2.5), (2.4, 1.4), (1.1, 1.0), (-1.0, 0.95)]
        for a, b in ((0, 2), (1, 2), (2, 3), (2, 4), (2, 5), (2, 6), (3, 4), (0, 1), (5, 4)):
            (ax, az), (bx, bz) = nodes[a], nodes[b]
            limb((ax, 3.44, az), (bx, 3.44, bz), 0.015, "glow_white", seg=4, joint=False)
        for g in range(3):
            with part(f"move_node_{g}", (0, 3.42, 1.7)):
                for i, (x, z) in enumerate(nodes):
                    if i % 3 == g:
                        cyl((x, 3.42, z), 0.17 if i != 2 else 0.3, 0.03, ("glow_green", "glow_amber", "glow_cyan")[g], axis="Y", seg=20, bevel=0)
        lattice(-4.4, 3.8, 0.7, 4.0, "steel", r=0.04)
        with part("move_dish", (-4.4, 3.8, 4.15)):
            cyl((-4.4, 3.8, 4.15), 0.1, 0.3, "dark", seg=12, bevel=0)
            cyl((-4.4, 3.55, 4.55), 0.12, 0.3, "white", axis="Y", seg=28, r2=0.75, bevel=0)
            limb((-4.4, 3.5, 4.55), (-4.4, 3.0, 4.55), 0.02, "steel", seg=6)
        with part("move_beacon", (4.6, 3.9, 2.2)):
            sphere((4.6, 3.9, 2.2), 0.13, "glow_red", seg=10)
        limb((4.6, 3.9, 0), (4.6, 3.9, 2.1), 0.04, "steel", seg=8, joint=False)
    for x in (-2.0, 2.0):
        lamp_wall((x, -4.4, top - 0.65))
        bollard((x, -5.72))
    hazard_edge(12, -5.75)


def binder(x, y, z, m, rot=0.0):
    """A thick ring binder lying down: 0.7 x 0.55 m."""
    box((x, y, z), (0.7, 0.55, 0.13), "paper", bevel=0, rot=(0, 0, rot))
    for d in (-0.075, 0.075):
        box((x, y, z + d), (0.74, 0.6, 0.02), m, bevel=0, rot=(0, 0, rot))


def summarizer():
    """Summarizer: a press that squeezes a tower of binders into one line, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "concrete", bevel=0)
    # the press: four columns, a head on top, and a ram that comes down on the binders
    for x in (-1.9, 1.9):
        for y in (-1.9, 0.9):
            cyl((x, y, 2.4), 0.16, 4.1, "steel", seg=20, bevel=0)
            cyl((x, y, 0.5), 0.32, 0.3, "dark", seg=20, bevel=0.02)
    box((0, -0.5, 4.65), (4.7, 3.7, 0.9), "teal", bevel=0.1)
    box((0, -0.5, 0.75), (4.5, 3.5, 0.75), "teal", bevel=0.08)
    box((0, -0.5, 1.16), (3.0, 2.4, 0.08), "steel", bevel=0.02)
    text("TL;DR", (0, -2.37, 4.65), 0.72, "glow_white")
    box((0, -2.27, 0.75), (4.5, 0.02, 0.16), "hazard", bevel=0)
    cyl((0, -0.5, 5.4), 0.55, 0.7, "dark", seg=28, bevel=0.03)
    pipe([(0.5, -0.5, 5.5), (2.0, -0.5, 5.5), (2.0, 2.4, 5.5), (2.0, 2.4, 3.4)], 0.11, "steel", flanges=False)
    with part("move_ram", (0, -0.5, 3.6)):
        cyl((0, -0.5, 4.0), 0.32, 2.1, "steel", seg=28, bevel=0)
        box((0, -0.5, 3.0), (3.0, 2.3, 0.3), "yellow", bevel=0.05)
        box((0, -0.5, 2.83), (2.8, 2.1, 0.06), "dark", bevel=0.01)
    colours = ("jacket_blue", "tape_red", "case_green", "line_yellow", "case_purple")
    for k in range(5):
        binder(-0.7 + 0.05 * (k % 2), -0.5, 1.29 + k * 0.17, colours[k], 0.12 * (k % 3 - 1))
        if k < 4:
            binder(0.55, -0.45, 1.29 + k * 0.17, colours[(k + 2) % 5], -0.1 * (k % 3 - 1))
    # the backlog, on pallets, higher than it should be
    for (x, y, n) in ((-2.6, 2.7, 13), (-1.5, 2.8, 9), (-0.4, 2.7, 15)):
        box((x, y, 0.43), (0.95, 0.85, 0.14), "wood", bevel=0.01)
        for k in range(n):
            binder(x + 0.04 * math.sin(k * 2.1), y + 0.04 * math.cos(k * 1.7), 0.6 + k * 0.17, colours[(k * 3 + n) % 5], 0.1 * math.sin(k * 1.3))
    # what is left of it: one drive, under a lamp
    box((2.4, 2.4, 1.85), (2.0, 1.7, 3.0), "white", bevel=0.08)
    box((2.4, 1.53, 2.45), (1.5, 0.04, 1.0), "black", bevel=0.01)
    with part("move_line", (2.4, 1.5, 2.45)):
        box((2.3, 1.5, 2.45), (0.9, 0.01, 0.07), "glow_cyan", bevel=0)
    for k in range(3):
        with part(f"move_led_{k}", (1.9 + k * 0.5, 1.5, 1.65)):
            box((1.9 + k * 0.5, 1.5, 1.65), (0.16, 0.03, 0.08), ("glow_green", "glow_amber", "glow_cyan")[k], bevel=0)
    box((2.4, 1.35, 0.85), (1.2, 0.7, 0.06), "steel", bevel=0.01)
    with part("move_drive", (2.4, 1.3, 1.0)):
        box((2.4, 1.3, 1.0), (0.6, 0.4, 0.2), "dark", bevel=0.03)
        box((2.4, 1.09, 1.0), (0.5, 0.02, 0.08), "glow_cyan", bevel=0)
    for x in (-1.3, 1.3):
        bollard((x, -3.72))
    hazard_edge(8, -3.75)


def fine_tuning_rig():
    """Fine-tuning rig: a gym for a model. It lifts its own weights, round after round, 3x3 cells (12 m)."""
    pad(12)
    box((0, 0, 0.33), (11.3, 11.3, 0.06), "rubber", bevel=0)
    top = 7.0
    # the frame, like the machine at the gym that nobody knows how to use
    for x in (-5.0, -1.9, 1.9, 5.0):
        for y in (-0.6, 2.6):
            box((x, y, 0.33 + top / 2), (0.34, 0.34, top), "yellow", bevel=0.03)
            box((x, y, 0.45), (0.8, 0.8, 0.22), "dark", bevel=0.03)
    for y in (-0.6, 2.6):
        box((0, y, top + 0.3), (10.5, 0.4, 0.5), "yellow", bevel=0.04)
    for x in (-5.0, -1.9, 1.9, 5.0):
        box((x, 1.0, top + 0.3), (0.3, 3.0, 0.36), "dark", bevel=0.02)
    roof_sign("FINE-TUNING", -0.95, 7.95, 7.4, "case_purple", 0.8)
    # the model in the middle: a bright core in a cage of rings
    cyl((0, 1.0, 0.85), 1.5, 1.0, "dark", seg=48, bevel=0.05)
    cyl((0, 1.0, 1.38), 1.3, 0.06, "glow_purple", seg=48, bevel=0)
    with part("move_core", (0, 1.0, 3.6)):
        sphere((0, 1.0, 3.6), 0.85, "glow_purple", seg=28)
    sphere((0, 1.0, 3.6), 0.74, "black", seg=20)
    for k, (r, axis) in enumerate(((1.35, "X"), (1.55, "Y"))):
        with part(f"move_ring_{k}", (0, 1.0, 3.6)):
            torus((0, 1.0, 3.6), r, 0.07, "steel", axis=axis, seg=44)
            for a in range(4):
                v = r * math.cos(a * math.pi / 2 + 0.4), r * math.sin(a * math.pi / 2 + 0.4)
                at = (0, 1.0 + v[0], 3.6 + v[1]) if axis == "X" else (v[0], 1.0, 3.6 + v[1])
                box(at, (0.26, 0.26, 0.26), "white", bevel=0.04)
    for (z, r2) in ((1.75, 0.45), (5.75, 1.0)):
        cyl((0, 1.0, z), 1.0 if z < 3 else 0.45, 0.7, "steel", seg=32, r2=r2, bevel=0)
    cyl((0, 1.0, 6.6), 0.3, 1.2, "dark", seg=20, bevel=0)
    # the weights: two stacks on rods, taking turns; the plates count in billions
    for side, tag in ((-1, 0), (1, 1)):
        x = side * 3.45
        for d in (-0.75, 0.75):
            cyl((x + d, 1.0, 3.8), 0.06, 6.6, "steel", seg=14, bevel=0)
        box((x, 1.0, 0.55), (2.5, 1.8, 0.4), "dark", bevel=0.04)
        for k in range(3):
            box((x, 1.0, 0.95 + k * 0.36), (2.2, 1.4, 0.32), "dark", bevel=0.05)
            text(("400B", "200B", "100B")[k], (x, 0.27, 0.95 + k * 0.36), 0.24, "white")
        with part(f"move_weights_{tag}", (x, 1.0, 2.4)):
            for k in range(4):
                box((x, 1.0, 2.03 + k * 0.36), (2.2, 1.4, 0.32), ("tape_red", "jacket_blue", "line_yellow", "case_green")[k], bevel=0.05)
                text(("70B", "30B", "7B", "1B")[k], (x, 0.27, 2.03 + k * 0.36), 0.24, "white")
            box((x, 1.0, 3.5), (1.9, 0.5, 0.2), "steel", bevel=0.03)
            cyl((x, 1.0, 5.2), 0.03, 3.3, "black", seg=8, bevel=0)
        cyl((x, 1.0, top + 0.1), 0.42, 0.16, "steel", axis="Y", seg=28, bevel=0.02)
        cable((x - side * 0.35, 1.0, top + 0.35), (side * 0.3, 1.0, 6.9), sag=0.05, n=4, r=0.03)
    # the desk where it is tuned: sliders nobody dares to touch, and the loss going down
    with on_floor(0.36):
        box((0, -2.9, 0.55), (6.0, 1.5, 1.1), "white", bevel=0.06)
        box((0, -2.95, 1.16), (5.7, 1.2, 0.12), "dark", bevel=0.02, rot=(0.14, 0, 0))
        for g in range(4):
            for k in range(3):
                x = -2.5 + (k * 4 + g) * 0.455
                box((x, -2.95, 1.235), (0.05, 0.95, 0.01), "black", bevel=0, rot=(0.14, 0, 0))
            with part(f"move_slider_{g}", (0, -2.95, 1.27)):
                for k in range(3):
                    x = -2.5 + (k * 4 + g) * 0.455
                    y = -3.2 + 0.16 * ((k * 2 + g) % 3)
                    box((x, y, 1.29 + (y + 2.95) * 0.14), (0.2, 0.12, 0.1), ("glow_cyan", "glow_purple", "glow_amber")[k], bevel=0.01)
        for x in (-2.0, 2.0):
            box((x, -1.95, 1.3), (0.12, 0.12, 2.0), "steel", bevel=0)
        box((0, -2.05, 2.15), (5.2, 0.18, 1.3), "black", bevel=0.04)
        with part("move_glass", (0, -2.15, 2.15)):
            box((0, -2.15, 2.15), (5.0, 0.01, 1.12), "screen_purple", bevel=0)
        heights = (0.95, 0.66, 0.5, 0.4, 0.3, 0.24, 0.2, 0.16)
        for g in range(4):
            with part(f"move_loss_{g}", (0, -2.16, 2.15)):
                for k in (2 * g, 2 * g + 1):
                    h = heights[k]
                    box((-2.1 + k * 0.6, -2.165, 1.63 + h / 2), (0.42, 0.01, h), "glow_purple" if k < 6 else "glow_green", bevel=0)
        # chalk, water, and a towel it will never need
        cyl((-4.2, -3.6, 0.2), 0.35, 0.4, "steel", seg=24, bevel=0.02)
        cyl((-4.2, -3.6, 0.41), 0.3, 0.03, "paper", seg=24, bevel=0)
        for x in (3.9, 4.2, 4.5):
            cyl((x, -3.6, 0.2), 0.09, 0.4, "jacket_blue", seg=14, bevel=0.02)
            cyl((x, -3.6, 0.43), 0.05, 0.07, "white", seg=12, bevel=0)
    # a rack of compute at the back, which it eats
    for k in range(5):
        x = -4.0 + k * 2.0
        box((x, 4.7, 1.9), (1.7, 1.2, 3.1), "dark", bevel=0.05)
        for r in range(5):
            box((x, 4.09, 0.8 + r * 0.55), (1.45, 0.02, 0.36), "black", bevel=0)
        cable((x, 4.6, 3.4), (x * 0.25, 1.3, 6.6), sag=0.5, n=8, r=0.05, m="case_purple")
    for g in range(3):
        with part(f"move_led_{g}", (0, 4.07, 1.9)):
            for k in range(5):
                for r in range(5):
                    if (k * 2 + r) % 3 == g:
                        box((-4.4 + k * 2.0, 4.07, 0.8 + r * 0.55), (0.4, 0.02, 0.07), "glow_purple" if r % 2 else "glow_cyan", bevel=0)
    for x in (-2.0, 2.0):
        bollard((x, -5.72))
    hazard_edge(12, -5.75)


def boardroom():
    """Boardroom: where a factory gets called a company. One of the seats is taken by the product, 3x3 cells (12 m)."""
    pad(12)
    box((0, 0, 0.33), (11.4, 11.4, 0.06), "carpet", bevel=0)
    H = 6.4
    # stone behind, glass in front, columns that say it has always been here
    box((0, 5.3, H / 2 + 0.1), (11.2, 0.4, H - 0.3), "wood", bevel=0.03)
    for x in (-5.45, 5.45):
        box((x, 3.0, H / 2 + 0.1), (0.3, 4.8, H - 0.3), "wood", bevel=0.03)
        box((x, -2.3, H / 2 + 0.1), (0.06, 5.6, H - 0.4), "glass", bevel=0)
        for y in (-5.2, -2.3, 0.6):
            box((x, y, H / 2 + 0.1), (0.2, 0.2, H - 0.3), "steel", bevel=0.02)
    for x in (-5.0, -1.8, 1.8, 5.0):
        cyl((x, -5.2, H / 2 + 0.1), 0.34, H - 0.5, "white", seg=28, bevel=0)
        for z in (0.5, H - 0.25):
            box((x, -5.2, z), (0.95, 0.95, 0.28), "white", bevel=0.03)
    for x in (-3.4, 3.4):
        box((x, -5.2, H / 2 + 0.1), (2.5, 0.05, H - 0.6), "glass", bevel=0)
    # the roof has a skylight, so that everybody can look down on it
    for x in (-4.7, 4.7):
        box((x, 0, H + 0.15), (2.2, 11.6, 0.5), "white", bevel=0.06)
    for (y, d) in ((-4.6, 2.4), (4.6, 2.4)):
        box((0, y, H + 0.15), (7.3, d, 0.5), "white", bevel=0.06)
    box((0, 0, H + 0.2), (7.3, 6.9, 0.06), "glass", bevel=0)
    for x in (-1.8, 1.8):
        box((x, 0, H + 0.2), (0.14, 6.9, 0.24), "line_yellow", bevel=0)
    box((0, -5.5, H + 0.52), (11.6, 0.6, 0.3), "line_yellow", bevel=0.04)
    # the name over the door, in gold, on a pediment
    for (w, z) in ((9.6, 0.0), (7.2, 0.5), (4.6, 0.95)):
        box((0, -5.45, H + 1.1 + z), (w, 0.4, 0.55), "dark", bevel=0.03)
    text("THE BOARD", (0, -5.68, H + 1.12), 0.74, "glow_amber")
    text("$", (0, -5.68, H + 1.85), 0.8, "glow_amber")
    # the table, and those who decide: a person, the product, a person
    with on_floor(0.36):
        box((-1.0, 0.0, 0.7), (7.4, 1.7, 0.1), "wood", bevel=0.03)
        for x in (-3.6, 1.6):
            box((x, 0.0, 0.33), (0.5, 1.1, 0.66), "dark", bevel=0.03)
        for (x, who) in ((-3.4, "_a"), (1.4, "_b")):
            stool(x, 0.85)
            box((x, 0.37, 0.765), (0.44, 0.15, 0.02), "dark", bevel=0.004)
            box((x, 0.0, 0.78), (0.24, 0.18, 0.06), "dark", bevel=0)
            monitor(x, 0.0, 1.0, "cyan", who, w=0.5, h=0.3)
        robot(-1.0, 0.85)
        box((-1.0, 1.4, 0.95), (0.9, 0.14, 1.5), "leather", bevel=0.05)
        box((-1.0, 1.1, 0.4), (0.8, 0.5, 0.12), "leather", bevel=0.04)
        box((-1.0, -0.82, 0.84), (0.8, 0.05, 0.18), "line_yellow", bevel=0.01)
        text("CHAIR", (-1.0, -0.85, 0.84), 0.15, "black")
        for x in (-2.3, 0.3):
            cyl((x, -0.4, 0.86), 0.05, 0.2, "glass", seg=12, bevel=0)
        # the chart behind them only goes one way
        box((-1.0, 5.02, 3.3), (7.0, 0.14, 3.4), "black", bevel=0.05)
        with part("move_glass", (-1.0, 4.94, 3.3)):
            box((-1.0, 4.94, 3.3), (6.7, 0.01, 3.1), "screen_green", bevel=0)
        for g in range(4):
            with part(f"move_bars_{g}", (-1.0, 4.92, 3.3)):
                for k in (2 * g, 2 * g + 1):
                    h = 0.3 + 0.045 * k * k
                    box((-3.75 + k * 0.78, 4.92, 1.95 + h / 2), (0.5, 0.01, h), "glow_green", bevel=0)
        # the company: it goes up floor by floor as the board agrees
        cyl((3.7, -1.9, 0.35), 1.15, 0.7, "white", seg=40, bevel=0.04)
        cyl((3.7, -1.9, 0.72), 1.0, 0.04, "glow_amber", seg=40, bevel=0)
        for k in range(5):
            w = 1.15 - 0.15 * k
            with part(f"move_floor_{k}", (3.7, -1.9, 0.75 + k * 0.62)):
                box((3.7, -1.9, 1.05 + k * 0.62), (w, w, 0.58), "teal" if k % 2 else "white", bevel=0.02)
                for r in range(2):
                    box((3.7, -1.9, 0.95 + k * 0.62 + r * 0.22), (w + 0.02, w + 0.02, 0.09), "glow_lamp" if (k + r) % 2 else "window", bevel=0)
        # the bell that gets rung on the day
        for x in (-4.6, -3.4):
            box((x, -2.6, 0.9), (0.12, 0.12, 1.8), "wood", bevel=0.01)
        box((-4.0, -2.6, 1.85), (1.5, 0.16, 0.14), "wood", bevel=0.01)
        with part("move_bell", (-4.0, -2.6, 1.78)):
            cyl((-4.0, -2.6, 1.45), 0.42, 0.55, "line_yellow", seg=28, r2=0.2, bevel=0)
            cyl((-4.0, -2.6, 1.16), 0.45, 0.06, "line_yellow", seg=28, bevel=0.01)
            sphere((-4.0, -2.6, 1.1), 0.09, "dark", seg=12)
    for x in (-3.0, 3.0):
        cyl((x, -1.0, H - 0.2), 0.5, 0.14, "dark", seg=22)
        cyl((x, -1.0, H - 0.28), 0.42, 0.02, "glow_white", seg=22, bevel=0)
    # a red carpet out of the front
    box((0, -4.7, 0.375), (2.4, 2.0, 0.02), "tape_red", bevel=0)
    for x in (-2.0, 2.0):
        bollard((x, -5.72))
    hazard_edge(12, -5.75)


# ---------------------------------------------------------------- items on belts (origin at the bottom)


def item_coal():
    """A heap of coal lumps."""
    import random
    rnd = random.Random(3)
    for k in range(9):
        a = k * 2.4
        r = 0.0 if k == 0 else 0.22 + 0.06 * (k % 3)
        x, y = r * math.cos(a), r * math.sin(a)
        s = 0.2 + rnd.random() * 0.08
        z = (0.3 if k == 0 else 0.2) + rnd.random() * 0.04
        o = sphere((x, y, z), s, "coal", scale=(1.0 + rnd.random() * 0.3, 0.9, 0.75), seg=6)
        o.rotation_euler = (rnd.random(), rnd.random(), rnd.random())


def item_data():
    """A rugged data drive: a dark sled with a blue bezel and a row of lights."""
    box((0, 0, 0.12), (0.5, 0.7, 0.2), "dark", bevel=0.03)
    box((0, -0.36, 0.12), (0.54, 0.06, 0.24), "jacket_blue", bevel=0.02)
    for k in range(4):
        box((-0.15 + k * 0.1, -0.395, 0.17), (0.05, 0.01, 0.03), "glow_cyan", bevel=0)
    box((0, 0.05, 0.225), (0.36, 0.4, 0.01), "paper", bevel=0)
    for k in range(3):
        box((0, -0.05 + k * 0.1, 0.232), (0.28, 0.025, 0.004), "black", bevel=0)
    for x in (-0.21, 0.21):
        box((x, 0.1, 0.12), (0.06, 0.5, 0.05), "steel", bevel=0.01)


def item_code(colour):
    """A code block: a rugged hard case with latches and a handle."""
    box((0, 0, 0.21), (0.72, 0.5, 0.4), colour, bevel=0.06)
    box((0, 0, 0.27), (0.74, 0.52, 0.03), "black", bevel=0.01)
    for x in (-0.22, 0.22):
        box((x, -0.26, 0.27), (0.09, 0.04, 0.12), "steel", bevel=0.01)
    limb((-0.14, 0, 0.42), (-0.14, 0, 0.47), 0.02, "black", seg=6, joint=False)
    limb((0.14, 0, 0.42), (0.14, 0, 0.47), 0.02, "black", seg=6, joint=False)
    limb((-0.14, 0, 0.47), (0.14, 0, 0.47), 0.025, "black", seg=8, joint=False)
    text("</>", (0, -0.255, 0.14), 0.13, "white")
    for x in (-0.3, 0.3):
        for y in (-0.2, 0.2):
            cyl((x, y, 0.01), 0.04, 0.02, "rubber", seg=10, bevel=0)


def item_feature():
    """A feature: a shipping carton with a red strap and a label."""
    box((0, 0, 0.28), (0.8, 0.62, 0.52), "cardboard", bevel=0.02)
    box((0, 0, 0.28), (0.1, 0.64, 0.54), "tape_red", bevel=0.005)
    box((0, 0, 0.28), (0.82, 0.1, 0.54), "tape_red", bevel=0.005)
    box((-0.25, -0.312, 0.36), (0.18, 0.005, 0.12), "paper", bevel=0)
    box((0, 0, 0.545), (0.6, 0.06, 0.01), "cardboard", bevel=0)


def item_ai_feature():
    """An AI feature: the same carton, with a purple strap, a chip on the lid and a higher price."""
    box((0, 0, 0.28), (0.8, 0.62, 0.52), "paper", bevel=0.02)
    box((0, 0, 0.28), (0.12, 0.64, 0.54), "case_purple", bevel=0.005)
    box((0, 0, 0.28), (0.82, 0.12, 0.54), "case_purple", bevel=0.005)
    text("AI", (-0.24, -0.312, 0.4), 0.17, "case_purple")
    text("AI", (0.24, -0.312, 0.4), 0.17, "case_purple")
    box((0, 0, 0.57), (0.34, 0.34, 0.06), "black", bevel=0.01)
    box((0, 0, 0.605), (0.2, 0.2, 0.02), "glow_purple", bevel=0)
    for k in (-0.1, 0.0, 0.1):
        for d in (-1, 1):
            box((k, 0.2 * d, 0.56), (0.03, 0.08, 0.02), "steel", bevel=0)
            box((0.2 * d, k, 0.56), (0.08, 0.03, 0.02), "steel", bevel=0)


def item_integration():
    """An integration: an adapter with a different plug on every side, and a cable that is too short."""
    box((0, 0, 0.17), (0.56, 0.42, 0.28), "line_yellow", bevel=0.05)
    box((0, 0, 0.32), (0.4, 0.28, 0.02), "black", bevel=0)
    box((0, 0, 0.335), (0.3, 0.05, 0.012), "glow_cyan", bevel=0)
    for x in (-0.09, 0.09):
        box((0.35, x, 0.17), (0.16, 0.05, 0.1), "steel", bevel=0.005)
        cyl((x, -0.27, 0.17), 0.035, 0.14, "steel", axis="Y", seg=10, bevel=0)
    cyl((-0.33, 0, 0.17), 0.09, 0.12, "black", axis="X", seg=14, bevel=0.01)
    # the cable, coiled on the floor behind it
    for k in range(3):
        torus((-0.38, 0, 0.035 + k * 0.05), 0.13 - 0.015 * k, 0.025, "black", seg=20, sides=6)


def item_app():
    """An app: a phone that shows its icon, on a little stand."""
    box((0, 0.06, 0.03), (0.44, 0.4, 0.06), "white", bevel=0.02)
    tilt = -0.2
    box((0, 0.02, 0.47), (0.5, 0.07, 0.86), "black", bevel=0.035, rot=(tilt, 0, 0))

    def on_glass(x, z, w, h, m, d=0.0):
        """Something flat on the tilted screen, (x, z) from its middle."""
        up = 0.47 + z * math.cos(tilt) + 0.038 * math.sin(-tilt) * -1
        back = 0.02 - (0.038 + d) * math.cos(tilt) - z * math.sin(tilt)
        box((x, back, up), (w, 0.006, h), m, bevel=0, rot=(tilt, 0, 0))
    on_glass(0, 0, 0.44, 0.78, "screen_cyan")
    on_glass(0, 0.1, 0.28, 0.28, "glow_cyan", 0.004)
    on_glass(0, 0.1, 0.12, 0.12, "glow_white", 0.008)
    for k in range(3):
        on_glass(-0.14 + k * 0.14, -0.27, 0.09, 0.09, ("glow_green", "glow_amber", "glow_purple")[k], 0.004)


def item_eval_report():
    """An eval report: a thick bound printout with a chart and a green tick."""
    box((0, 0, 0.05), (0.54, 0.7, 0.1), "paper", bevel=0.004)
    box((0, 0, 0.105), (0.56, 0.72, 0.012), "jacket_blue", bevel=0)
    box((-0.25, 0, 0.055), (0.07, 0.73, 0.12), "black", bevel=0.01)
    box((0.03, 0.05, 0.114), (0.4, 0.46, 0.006), "paper", bevel=0)
    for k in range(4):
        h = (0.1, 0.17, 0.13, 0.24)[k]
        box((-0.1 + k * 0.08, -0.13 + h / 2, 0.119), (0.05, h, 0.006), "case_red" if k == 2 else "case_green", bevel=0)
    limb((0.08, 0.2, 0.125), (0.12, 0.16, 0.125), 0.014, "case_green", seg=6)
    limb((0.12, 0.16, 0.125), (0.2, 0.26, 0.125), 0.014, "case_green", seg=6)


def item_platform():
    """A platform: two apps on one deck, with a login in front."""
    box((0, 0, 0.3), (1.0, 0.72, 0.07), "teal", bevel=0.015)
    box((0, 0, 0.342), (0.94, 0.66, 0.012), "dark", bevel=0)
    for x in (-0.42, 0.42):
        for y in (-0.28, 0.28):
            box((x, y, 0.14), (0.07, 0.07, 0.27), "steel", bevel=0.005)
            box((x, y, 0.015), (0.13, 0.13, 0.03), "dark", bevel=0)
    box((0, -0.365, 0.3), (0.96, 0.012, 0.03), "glow_cyan", bevel=0)
    for (x, m, glow) in ((-0.24, "jacket_blue", "glow_cyan"), (0.24, "case_green", "glow_green")):
        box((x, 0.06, 0.5), (0.36, 0.3, 0.3), m, bevel=0.04)
        box((x, -0.095, 0.53), (0.18, 0.01, 0.14), glow, bevel=0)
    cyl((0, 0.06, 0.6), 0.03, 0.5, "steel", seg=8, bevel=0)
    sphere((0, 0.06, 0.87), 0.05, "glow_amber", seg=10)


def item_agent_suite():
    """An agent suite: three agents in one case, who have already met."""
    box((0, 0, 0.13), (0.96, 0.56, 0.24), "case_purple", bevel=0.04)
    box((0, 0, 0.255), (0.88, 0.48, 0.02), "black", bevel=0)
    box((0, -0.285, 0.16), (0.24, 0.02, 0.06), "steel", bevel=0.005)
    for (x, z, glow) in ((-0.29, 0.0, "glow_cyan"), (0.0, 0.1, "glow_purple"), (0.29, 0.0, "glow_green")):
        cyl((x, 0, 0.32 + z / 2), 0.05, 0.12 + z, "steel", seg=12, bevel=0)
        box((x, 0, 0.5 + z), (0.25, 0.22, 0.23), "white", bevel=0.05)
        box((x, -0.112, 0.51 + z), (0.19, 0.01, 0.1), "black", bevel=0)
        for e in (-0.045, 0.045):
            box((x + e, -0.119, 0.515 + z), (0.04, 0.008, 0.04), glow, bevel=0)
        cyl((x, 0, 0.65 + z), 0.01, 0.08, "steel", seg=8, bevel=0)
        sphere((x, 0, 0.7 + z), 0.025, glow, seg=8)


def item_company():
    """A company: a headquarters with a flag on it, small enough to sell."""
    box((0, 0, 0.03), (0.9, 0.7, 0.06), "concrete", bevel=0.01)
    for (x, w, h, m) in ((-0.22, 0.34, 0.6, "teal"), (0.16, 0.38, 0.95, "white")):
        box((x, 0.03, 0.06 + h / 2), (w, 0.4, h), m, bevel=0.01)
        for k in range(int(h / 0.15) - 1):
            box((x, 0.03, 0.2 + k * 0.15), (w + 0.01, 0.41, 0.06), "glow_lamp" if (k + (x > 0)) % 3 else "window", bevel=0)
    box((0.16, -0.2, 0.13), (0.14, 0.02, 0.14), "dark", bevel=0)
    text("$", (0.16, -0.18, 0.85), 0.16, "line_yellow")
    cyl((0.16, 0.03, 1.15), 0.012, 0.3, "steel", seg=8, bevel=0)
    box((0.25, 0.03, 1.24), (0.17, 0.01, 0.1), "tape_red", bevel=0)


def item_docs():
    """Docs: a stack of ring binders with sticky notes, tied up with string. Nobody asked for it."""
    for k, m in enumerate(("jacket_blue", "paper", "tape_red", "line_yellow")):
        binder(0.02 * (k % 2), 0.015 * (k % 3), 0.085 + k * 0.17, m, 0.08 * (k % 3 - 1))
    box((0, 0, 0.35), (0.05, 0.64, 0.71), "cardboard", bevel=0)
    box((0.12, -0.02, 0.69), (0.34, 0.26, 0.015), "paper", bevel=0, rot=(0, 0, 0.2))
    for (x, z, m) in ((-0.25, 0.42, "sticky"), (0.2, 0.25, "sticky"), (0.28, 0.6, "case_green")):
        box((x, -0.31, z), (0.09, 0.03, 0.06), m, bevel=0)


def item_story():
    """A story: a clipboard with sticky notes."""
    box((0, 0, 0.03), (0.5, 0.68, 0.03), "wood", bevel=0.01)
    box((0, 0.3, 0.06), (0.2, 0.06, 0.04), "steel", bevel=0.01)
    box((0, 0.02, 0.05), (0.42, 0.56, 0.008), "paper", bevel=0)
    for (x, y, a) in ((-0.1, 0.12, 0.1), (0.1, 0.1, -0.15), (-0.08, -0.14, -0.05), (0.11, -0.13, 0.2)):
        box((x, y, 0.058), (0.16, 0.16, 0.006), "sticky", bevel=0, rot=(0, 0, a))


def item_coffee():
    """Coffee: a pump airpot."""
    cyl((0, 0, 0.03), 0.17, 0.06, "black", seg=24, bevel=0.01)
    cyl((0, 0, 0.29), 0.15, 0.46, "steel", seg=24, bevel=0.01)
    cyl((0, 0, 0.55), 0.155, 0.08, "black", seg=24, bevel=0.01)
    cyl((0, 0, 0.61), 0.06, 0.05, "black", seg=16, bevel=0.01)
    limb((0, -0.12, 0.6), (0, -0.24, 0.58), 0.02, "black", seg=6, joint=False)
    limb((0, 0.15, 0.5), (0, 0.22, 0.4), 0.02, "black", seg=6)
    limb((0, 0.22, 0.4), (0, 0.15, 0.2), 0.02, "black", seg=6)
    box((0, -0.151, 0.3), (0.12, 0.004, 0.12), "coffee", bevel=0)


def item_bug():
    """A bug: a big red beetle."""
    sphere((0, 0, 0.2), 0.26, "bug", scale=(0.8, 1.2, 0.6), seg=14)
    sphere((0, -0.33, 0.2), 0.12, "black", seg=10)
    box((0, 0.02, 0.33), (0.01, 0.5, 0.02), "black", bevel=0)
    for k in (-1, 1):
        for dy in (-0.15, 0.0, 0.15):
            limb((0.12 * k, dy, 0.18), (0.34 * k, dy + 0.06, 0.1), 0.018, "black", seg=4, joint=False)
            limb((0.34 * k, dy + 0.06, 0.1), (0.38 * k, dy + 0.1, 0.0), 0.014, "black", seg=4, joint=False)
        limb((0.05 * k, -0.42, 0.24), (0.14 * k, -0.6, 0.36), 0.01, "black", seg=4, joint=False)


# ---------------------------------------------------------------- power and compute lines
# A line cell is a junction box at its centre and a cable tray run towards each neighbour it joins.
# The run is drawn towards -Y from the box (the game turns it per neighbour); it is half a cell long.

LINE = {"power": ("yellow", "jacket_yellow", "glow_amber", "PWR"), "compute": ("teal", "jacket_blue", "glow_cyan", "NET")}


def line_hub(kind, tier):
    paint, jacket, glow, label = LINE[kind]
    box((0, 0, 0.03), (0.6, 0.6, 0.06), "steel", bevel=0.01)
    box((0, 0, 0.22), (0.46, 0.4, 0.32), paint, bevel=0.03)
    box((0, 0, 0.39), (0.5, 0.44, 0.03), "dark", bevel=0.01)
    box((0, -0.201, 0.2), (0.34, 0.004, 0.2), "dark", bevel=0)
    text(label, (0, -0.205, 0.25), 0.07, "white")
    for k in range(tier + 1):
        box((-0.12 + k * 0.08, -0.205, 0.15), (0.05, 0.004, 0.03), glow, bevel=0)
    for (x, y) in ((-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)):
        cyl((x, y, 0.07), 0.02, 0.02, "steel", seg=8, bevel=0)


def line_run(kind, tier):
    _, jacket, _, _ = LINE[kind]
    w = 0.16 + 0.07 * tier
    a, b = -0.2, -2.0
    length = a - b
    mid = (a + b) / 2
    box((0, mid, 0.05), (w + 0.04, length, 0.012), "steel", bevel=0)
    for x in (-(w / 2 + 0.02), w / 2 + 0.02):
        box((x, mid, 0.085), (0.012, length, 0.08), "steel", bevel=0)
    for y in (-0.7, -1.7):
        box((0, y, 0.02), (w + 0.12, 0.08, 0.04), "dark", bevel=0.005)
    n = tier + 1
    r = 0.03 + 0.008 * tier
    for k in range(n):
        x = (k - (n - 1) / 2) * (2 * r + 0.012)
        cyl((x, mid, 0.056 + r), r, length, jacket, axis="Y", seg=10, bevel=0)


MODELS = {
    "generator": (generator, True),
    "generator_flue": (generator_flue, False),
    "assembler": (assembler, True),
    "server": (server, True),
    "office": (office, False),
    "copilot_desk": (lambda: office("teal", copilot_extra), False),
    "senior_desk": (lambda: office("white", senior_extra), False),
    "label_desk": (lambda: office("white", label_extra), False),
    "coder": (lambda: coder(), False),
    "reviewer": (lambda: coder(True), False),
    "coal_mine": (coal_mine, True),
    "data_mine": (data_mine, True),
    "ship_it": (ship_it, True),
    "trash": (trash, True),
    "splitter": (splitter, True),
    "merger": (merger, True),
    "filter_splitter": (filter_splitter, True),
    "university": (university, True),
    "product_owner": (product_owner, True),
    "bug_bash": (bug_bash, True),
    "hackathon": (hackathon, True),
    "coffee_machine": (coffee_machine, True),
    "ai_lab": (ai_lab, True),
    "integration_desk": (integration_desk, True),
    "app_studio": (app_studio, True),
    "eval_bench": (eval_bench, True),
    "platform_team": (platform_team, True),
    "summarizer": (summarizer, True),
    "fine_tuning_rig": (fine_tuning_rig, True),
    "boardroom": (boardroom, True),
    "overflow_splitter": (lambda: rounds.overflow(junction, gate_light), True),
    "manager": (rounds.manager, True),
    "turbine_hall": (rounds.turbine_hall, True),
    "gpu_hall": (rounds.gpu_hall, True),
    "swarm": (rounds.swarm, True),
    "finisher": (rounds.finisher, True),
    "compliance": (rounds.compliance, True),
    "simplifier": (rounds.simplifier, True),
    "belt_0": (lambda: belt(0), False),
    "belt_1": (lambda: belt(1), False),
    "belt_2": (lambda: belt(2), False),
    **{f"belt_{t}_{name}": ((lambda t=t, side=side: belt_turn(t, side)), False) for t in range(3) for name, side in (("left", BELT_LEFT), ("right", BELT_RIGHT))},
    **{f"belt_{t}_from_{name}": ((lambda t=t, sides=sides: belt_join(t, sides)), False)
       for t in range(3) for name, sides in (("left", (BELT_LEFT,)), ("right", (BELT_RIGHT,)), ("both", (BELT_LEFT, BELT_RIGHT)))},
    "item_coal": (item_coal, False),
    "item_data": (item_data, False),
    "item_code": (lambda: item_code("case_green"), False),
    "item_code_bad": (lambda: item_code("case_red"), False),
    "item_code_todo": (lambda: rounds.item_code_todo(item_code), False),
    "item_code_over": (lambda: rounds.item_code_over(item_code), False),
    "item_data_signed": (lambda: rounds.item_data_signed(item_data), False),
    "item_feature": (item_feature, False),
    "item_ai_feature": (item_ai_feature, False),
    "item_integration": (item_integration, False),
    "item_app": (item_app, False),
    "item_eval_report": (item_eval_report, False),
    "item_platform": (item_platform, False),
    "item_agent_suite": (item_agent_suite, False),
    "item_company": (item_company, False),
    "item_docs": (item_docs, False),
    "item_story": (item_story, False),
    "item_coffee": (item_coffee, False),
    "item_bug": (item_bug, False),
}
for _kind in LINE:
    for _tier in range(3):
        MODELS[f"line_{_kind}_{_tier}_hub"] = ((lambda k, t: lambda: line_hub(k, t))(_kind, _tier), False)
        MODELS[f"line_{_kind}_{_tier}_run"] = ((lambda k, t: lambda: line_run(k, t))(_kind, _tier), False)

MODELS.update({name: (fn, True) for name, fn in links.MODELS.items()})
MODELS.update({name: (fn, False) for name, fn in backroom.MODELS.items()})
MODELS.update({name: (fn, False) for name, fn in {**room.MODELS, **campus.MODELS, **city.MODELS, **plants.MODELS}.items()})

LIBRARY = {}  # library model -> what it is
for _m in library.modules():
    FLAT.update(getattr(_m, "FLAT", {}))
    GLOW.update(getattr(_m, "GLOW", {}))
    for _name, (_about, _fn) in _m.MODELS.items():
        assert _name not in MODELS, f"{_name} is made twice"
        MODELS[_name], LIBRARY[_name] = (_fn, False), (_m.__name__.split(".")[-1], _about)

# ---------------------------------------------------------------- merge, UVs, grime, export

TURN = Matrix.Rotation(math.pi, 4, "Z")  # front -Y here becomes -Z in glTF


def frame_of(name):
    """Where a moving part's node sits, in export space: at its pivot, facing the way the part faces."""
    pivot, _, back = Ctx.parts[name]
    return Matrix.Translation(TURN @ pivot) @ Matrix.Rotation(math.pi if back else 0.0, 4, "Z")


def merged(objects, grimy):
    """One mesh per material, for the still body and for each moving part (around its pivot)."""
    deps = bpy.context.evaluated_depsgraph_get()
    groups = {}
    out = []
    for o in objects:
        if "finished" in o:
            # plants bring their own texture coordinates, colours and normals: they only turn round
            me = o.data.copy()
            me.transform(TURN @ o.matrix_world)
            out.append(bpy.data.objects.new(o.data.materials[0].name, me))
            continue
        ev = o.evaluated_get(deps)
        me = ev.to_mesh()
        key = o.data.materials[0].name if o.type == "MESH" else o.data.materials[0].name
        bm = groups.setdefault((o.get("part"), key), bmesh.new())
        tmp = bpy.data.meshes.new("tmp")
        tmp.from_pydata([], [], [])
        piece = bmesh.new()
        piece.from_mesh(me)
        place = o.matrix_world
        if "about" in o:
            x, y = o["about"]
            place = Matrix.Translation((2 * x, 2 * y, 0)) @ TURN @ place
        bmesh.ops.transform(piece, matrix=TURN @ place, verts=piece.verts)
        piece.to_mesh(tmp)
        piece.free()
        bm.from_mesh(tmp)
        bpy.data.meshes.remove(tmp)
        ev.to_mesh_clear()
    for (owner, key), bm in groups.items():
        bmesh.ops.triangulate(bm, faces=bm.faces)
        tile = TEXTURED.get(key, (1.0, None))[0]
        tile_u, tile_v = tile if isinstance(tile, tuple) else (tile, tile)
        uv = bm.loops.layers.uv.new("UVMap")
        path = bm.loops.layers.uv.get("path")  # a belt that bends brings its own
        for f in bm.faces:
            n = f.normal
            ax = max(range(3), key=lambda i: abs(n[i]))
            for loop in f.loops:
                c = loop.vert.co
                u, v = {0: (c.y, c.z), 1: (c.x, c.z), 2: (c.x, c.y)}[ax]
                loop[uv].uv = loop[path].uv if path else (u / tile_u, v / tile_v)
        if path:
            bm.loops.layers.uv.remove(path)
        me = bpy.data.meshes.new(key)
        bm.to_mesh(me)
        bm.free()
        if grimy and key in GRIMY:
            attr = me.color_attributes.new("Color", "BYTE_COLOR", "CORNER")
            for li, loop in enumerate(me.loops):
                z = me.vertices[loop.vertex_index].co.z
                t = min(1.0, max(0.0, z / 3.0))
                g = 0.62 + 0.38 * (t * t * (3 - 2 * t))
                attr.data[li].color = (g, g, g, 1.0)
            me.color_attributes.active_color = attr
        me.materials.append(material(key))
        ob = bpy.data.objects.new(key, me)
        if owner:
            ob["part"] = owner
            me.transform(frame_of(owner).inverted())
        out.append(ob)
    return out


def mend_tangents(path):
    """Slivers export tangents of length zero, which the engine turns into black smears: give them any
    direction along the surface."""
    gltf = json.load(open(path))
    data = bytearray(open(path[:-4] + "bin", "rb").read())

    def floats(prim, name, n):
        acc = gltf["accessors"][prim["attributes"][name]]
        view = gltf["bufferViews"][acc["bufferView"]]
        return np.frombuffer(data, "<f4", acc["count"] * n, view.get("byteOffset", 0) + acc.get("byteOffset", 0)).reshape(-1, n)
    mended = 0
    for mesh in gltf["meshes"]:
        for prim in mesh["primitives"]:
            if "TANGENT" not in prim["attributes"]:
                continue
            tan, nor = floats(prim, "TANGENT", 4), floats(prim, "NORMAL", 3)
            for i in np.nonzero(~(np.linalg.norm(tan[:, :3], axis=1) > 0.5))[0]:
                t = np.cross(nor[i], [1.0, 0, 0] if abs(nor[i][0]) < 0.9 else [0, 1.0, 0])
                tan[i] = (*(t / np.linalg.norm(t)), 1.0)
                mended += 1
    if mended:
        open(path[:-4] + "bin", "wb").write(data)


def cut_out(path):
    """The exporter has materials with holes blend with what is behind them, which is slow and draws them in
    the wrong order: a leaf is there or it isn't."""
    gltf = json.load(open(path))
    for m in gltf.get("materials", []):
        if m["name"] in CUTOUT:
            m["alphaMode"], m["alphaCutoff"] = "MASK", 0.4
        if m["name"] in CUTOUT or m["name"] in TINTED:
            # both sides of a leaf are there, and are lit alike
            m["doubleSided"] = False
    json.dump(gltf, open(path, "w"), indent="\t", separators=(",", ":"))


CARDS = os.path.normpath(os.path.join(HERE, "..", "..", "client", "src", "library.json"))


def file_card(name, tris, parts):
    """Note what the game must know of a library model, in its own directions (-Z is the front)."""
    from library.kit import Card
    module, about = LIBRARY[name]
    corners = [o.matrix_world @ v.co for o in parts for v in o.data.vertices]
    lo, hi = ([round(f(c[i] for c in corners), 2) for i in range(3)] for f in (min, max))
    card = {
        "about": about, "module": module, "triangles": tris,
        "lo": [lo[0], lo[2], -hi[1]], "hi": [hi[0], hi[2], -lo[1]],
        "solids": [[round(v, 3) for v in (-x1, z0, y0, -x0, z1, y1)] for (x0, x1, y0, y1, z0, z1) in Card.solids],
        "people": [[round(v, 3) for v in (-x, z, y, facing)] for (x, y, z, facing) in Card.people],
    }
    with open(CARDS, "a+") as f:
        fcntl.flock(f, fcntl.LOCK_EX)  # several builds may run at once
        f.seek(0)
        cards = json.loads(f.read() or "{}")
        cards[name] = card
        f.seek(0)
        f.truncate()
        f.write("{\n" + ",\n".join(f'"{k}": {json.dumps(cards[k])}' for k in sorted(cards)) + "\n}\n")


def build(name):
    fn, grimy = MODELS[name]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    _mats.clear()
    _images.clear()
    scene = bpy.context.scene
    work = bpy.data.collections.new("work")
    scene.collection.children.link(work)
    Ctx.collection = work
    Ctx.material = material
    Ctx.part, Ctx.parts = None, {}
    library.kit.Card.solids, library.kit.Card.people = [], []
    fn()
    if name in LIBRARY:
        # there are many of these in one view: one step round an edge is enough
        for o in work.objects:
            for mod in o.modifiers:
                mod.segments = 1
    parts = merged(list(work.objects), grimy)
    for o in list(work.objects):
        bpy.data.objects.remove(o)
    final = bpy.data.collections.new("final")
    scene.collection.children.link(final)
    pivots = {}
    for part_name, (_, outer, _) in Ctx.parts.items():
        node = pivots[part_name] = bpy.data.objects.new(part_name, None)
        final.objects.link(node)
        local = frame_of(outer).inverted() @ frame_of(part_name) if outer else frame_of(part_name)
        node.rotation_mode = "QUATERNION"
        node.location, node.rotation_quaternion, _ = local.decompose()
        node.parent = pivots.get(outer)
        node.select_set(True)
    for o in parts:
        final.objects.link(o)
        o.parent = pivots.get(o.get("part"))
        o.select_set(True)
    bpy.context.view_layer.update()
    path = os.path.join(OUT, f"{name}.gltf")
    bpy.ops.export_scene.gltf(
        filepath=path, export_format="GLTF_SEPARATE", use_selection=True, export_keep_originals=True,
        export_tangents=True, export_vertex_color="ACTIVE", export_yup=True, export_extras=False,
    )
    mend_tangents(path)
    if any(o.data.materials[0].name in {*CUTOUT, *TINTED} for o in parts):
        cut_out(path)
    top = max((o.matrix_world @ v.co).z for o in parts for v in o.data.vertices)
    tris = sum(len(p.vertices) - 2 for o in parts for p in o.data.polygons)
    if name in LIBRARY:
        file_card(name, tris, parts)
    print(f"{name}: {len(parts)} meshes, {len(pivots)} moving parts, {tris} triangles, {top:.2f} m tall")


def main():
    names = sys.argv[1:] or list(MODELS)
    for n in names:
        build(n)


if __name__ == "__main__":
    main()
