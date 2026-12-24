"""The places a client's feature goes through before and after the code: reception, design, research, and the studio
that puts products together. What is said in `places.py` holds here too: a building is a place with walls, a way in
and its name on a sign.

Front (the output side) towards -Y, as everywhere; build.py merges, paints and exports them. Which seats people take
and how the `move_` parts move is in `crates/client/src/workplaces.rs`.
"""
import math
from contextlib import contextmanager

import bmesh
import bpy
from mathutils import Matrix, Vector

from library.kit import board, letters, placed
from places import chair, hatch, room
from shapes import (Ctx, bollard, box, cable, cyl, hazard_edge, limb, monitor, on_floor, pad, part, sphere, torus)

# the floor of a room, over the pad
FLOOR = 0.36


# ---------------------------------------------------------------- pieces

@contextmanager
def sized(x, y, z, k, turn=0.0):
    """What is made inside is k times as big, stands at (x, y, z) and is turned. Not for moving parts."""
    before = set(Ctx.collection.objects)
    yield
    bpy.context.view_layer.update()
    m = Matrix.Translation((x, y, z)) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Scale(k, 4)
    for o in Ctx.collection.objects:
        if o not in before:
            assert "part" not in o, "moving parts can't be sized: make them where they stand"
            o.matrix_world = m @ o.matrix_world


def cone(a, b, ra, rb, m, seg=12):
    """A cone or a stick from a to b, as thick as ra there and rb here."""
    a, b = Vector(a), Vector(b)
    o = cyl((a + b) / 2, ra, (b - a).length, m, seg=seg, r2=rb, bevel=0)
    o.rotation_euler = (b - a).to_track_quat("Z", "Y").to_euler()
    return o


def prism(x0, x1, outline, m):
    """A solid with the outline (y, z) on both sides, from x0 to x1."""
    bm = bmesh.new()
    a, b = ([bm.verts.new((x, y, z + Ctx.lift)) for (y, z) in outline] for x in (x0, x1))
    bm.faces.new(a)
    bm.faces.new(b)
    for k in range(len(outline)):
        n = (k + 1) % len(outline)
        bm.faces.new((a[k], a[n], b[n], b[k]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new("prism")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(Ctx.material(m))
    o = bpy.data.objects.new("prism", me)
    Ctx.collection.objects.link(o)
    if Ctx.part:
        o["part"] = Ctx.part


def table(x, y, w=1.8, d=0.9, top="white"):
    box((x, y, 0.735), (w, d, 0.04), top, bevel=0.01)
    for sx in (-1, 1):
        box((x + sx * (w / 2 - 0.1), y, 0.36), (0.05, d - 0.1, 0.72), "dark", bevel=0.01)


def seat(x, y, glow, who="", w=1.8, top="white"):
    """Somebody's place, facing the front: a chair at (x, y), a table and a screen (`SEAT` in workplaces.rs)."""
    chair(x, y)
    table(x, y - 0.62, w, 0.9, top)
    box((x, y - 0.87, 0.82), (0.05, 0.05, 0.16), "dark", bevel=0)
    box((x, y - 0.87, 0.76), (0.24, 0.18, 0.015), "dark", bevel=0)
    box((x, y - 0.48, 0.765), (0.44, 0.15, 0.02), "dark", bevel=0.004)
    monitor(x, y - 0.86, 1.08, glow, who)


def mug(x, y, m, z=0.755):
    cyl((x, y, z + 0.055), 0.045, 0.11, m, seg=14, bevel=0.008)


def plant(x, y, h=1.5, pot="white"):
    cyl((x, y, 0.22), 0.24, 0.44, pot, seg=18, r2=0.3, bevel=0.02)
    for k in range(9):
        a = k * 2.4
        r = 0.12 + 0.03 * k
        tip = (x + 1.5 * r * math.cos(a), y + 1.5 * r * math.sin(a), h * (1 - 0.045 * k))
        limb((x, y, 0.4), tip, 0.012, "foliage_dark", seg=5, joint=False)
        sphere(tip, 0.2, "foliage", scale=(1, 1, 0.5), seg=8)


def rope(a, b, m="red"):
    """A rope between two brass posts."""
    for (x, y) in (a, b):
        cyl((x, y, 0.5), 0.035, 1.0, "brass", seg=12, bevel=0)
        cyl((x, y, 0.03), 0.19, 0.05, "brass", seg=20, bevel=0.01)
        sphere((x, y, 1.03), 0.06, "brass", seg=10)
    cable((*a, 0.92), (*b, 0.92), sag=0.2, n=6, r=0.03, m=m)


def envelope(x, y, z, m="paper", seal="tape_red", rot=(0, 0, 0), w=0.34, h=0.22):
    """A request, seen from its back: it faces -Y. Without a seal it is only the paper, behind another one."""
    with placed(x, y, z, rot[2]):
        box((0, 0, 0), (w, 0.02, h), m, bevel=0, rot=(rot[0], rot[1], 0))
        if seal:
            for s in (-1, 1):
                limb((s * w * 0.48, -0.012, h * 0.46), (0, -0.012, -h * 0.05), 0.005, "steel", seg=4, joint=False)
            cyl((0, -0.013, -h * 0.05), 0.03, 0.008, seal, axis="Y", seg=10, bevel=0)


# ---------------------------------------------------------------- reception

SHOPS = ("paper", "sticky", "stucco_rose", "stucco_blue", "paper", "stucco_green")


def reception(canopy):
    """Reception: where the shops of Runway Row leave what they want, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "checker", bevel=0)
    canopy()
    room("RECEPTION", "jacket_yellow", back="wood", size=0.72, ink="black")
    # pigeonholes for the requests, all of them full
    with on_floor(FLOOR):
        box((-0.75, 3.3, 1.55), (4.5, 0.05, 2.9), "leather", bevel=0)
        for k in range(8):
            box((-3.0 + k * 4.5 / 7, 3.1, 1.55), (0.05, 0.42, 2.9), "wood", bevel=0)
        for r in range(6):
            z = 0.1 + r * 0.58
            box((-0.75, 3.1, z), (4.55, 0.44, 0.05), "wood", bevel=0)
            for c in range(7) if r < 5 else ():
                n = c * 5 + r * 3
                for e in range(1 + n % 3):
                    envelope(-2.68 + c * 4.5 / 7, 3.02 - 0.06 * e, z + 0.16 + 0.02 * e, SHOPS[(n + e) % 6], ("tape_red", "case_green", "jacket_blue")[n % 3] if e == n % 3 else None,
                             rot=(0, 0.25 * math.sin(n * 1.7 + e), 0), w=0.4, h=0.24)
        board("WISHES", (-0.75, 2.9, 3.28), 1.7, 0.4, "wood", "brass", font="serif", size=0.27)
        # the counter: a bend of wood and marble, with the bell nobody can leave alone
        for k in range(9):
            a = math.pi * (1.0 + 0.115 * (k + 0.68))
            with placed(-0.3 + 2.1 * math.cos(a) * 0.95, 1.55 + 1.75 * math.sin(a), 0, a + math.pi / 2):
                box((0, 0, 0.52), (0.72, 0.3, 1.04), "wood", bevel=0.01)
                box((0, 0.02, 1.07), (0.76, 0.5, 0.06), "marble", bevel=0.01)
                box((0, -0.16, 0.12), (0.72, 0.02, 0.2), "brass", bevel=0)
        cyl((-0.55, -0.22, 1.11), 0.1, 0.02, "dark", seg=20, bevel=0)
        with part("move_bell", (-0.55, -0.22, 1.12)):
            sphere((-0.55, -0.22, 1.12), 0.085, "brass", scale=(1, 1, 0.75), seg=16)
            cyl((-0.55, -0.22, 1.2), 0.012, 0.05, "steel", seg=8, bevel=0)
        with placed(0.12, -0.24, 1.1):
            box((0, 0, 0.13), (0.42, 0.02, 0.24), "paper", bevel=0, rot=(-0.15, 0, 0))
            letters("RING ONCE", (0, -0.03, 0.17), 0.065, "black", font="type", deep=0)
            letters("we heard you", (0, -0.018, 0.09), 0.05, "tape_red", font="type", deep=0)
        # what the receptionist looks at
        box((-1.2, 0.1, 1.11), (0.24, 0.18, 0.015), "dark", bevel=0)
        box((-1.2, 0.1, 1.17), (0.05, 0.04, 0.12), "dark", bevel=0)
    monitor(-1.2, 0.1, FLOOR + 1.4, "cyan")
    with on_floor(FLOOR):
        # the post comes down a tube, one after the other, into the basket
        cyl((2.6, 2.2, 3.5), 0.36, 0.9, "brass", seg=24, bevel=0.02)
        cyl((2.6, 2.2, 2.15), 0.3, 1.9, "glass", seg=24, bevel=0, caps=False)
        for z in (3.02, 1.24):
            torus((2.6, 2.2, z), 0.31, 0.04, "brass", seg=24, sides=6)
        cyl((2.6, 2.2, 0.62), 0.42, 1.2, "brass", seg=24, r2=0.34, bevel=0.02)
        with part("move_post", (2.6, 2.2, 2.0)):
            for k in range(3):
                z = 1.45 + 0.9 * k
                box((2.6, 2.2, z), (0.38, 0.02, 0.24), "sticky", bevel=0, rot=(0.15, 0.25, 0.5))
                cyl((2.61, 2.185, z), 0.035, 0.03, "tape_red", axis="Y", seg=10, bevel=0)
        board("REQUESTS\nIN", (2.6, 1.75, 0.72), 0.62, 0.42, "jacket_yellow", "black", size=0.13)
        # where one waits, and what for
        for x in (-2.95, -2.35):
            box((x, -1.5, 0.42), (0.56, 0.56, 0.12), "jacket_yellow", bevel=0.05)
            box((x, -1.22, 0.75), (0.56, 0.1, 0.6), "jacket_yellow", bevel=0.05)
        for x in (-3.2, -2.1):
            box((x, -1.45, 0.2), (0.05, 0.5, 0.4), "steel", bevel=0)
        plant(-2.95, -0.55, 1.7)
        rope((1.15, -2.6), (1.15, -1.2))
        rope((1.15, -1.2), (2.7, -1.2))
        # take a number
        cyl((2.75, -2.35, 0.5), 0.05, 1.0, "steel", seg=12, bevel=0)
        cyl((2.75, -2.35, 0.02), 0.22, 0.04, "dark", seg=20, bevel=0.01)
        box((2.75, -2.35, 1.12), (0.34, 0.26, 0.42), "red", bevel=0.04)
        box((2.75, -2.49, 1.05), (0.12, 0.05, 0.02), "black", bevel=0)
        box((2.75, -2.52, 0.98), (0.09, 0.004, 0.16), "paper", bevel=0)
    # now serving: number 3 of a great many
    box((0, -1.2, 4.0), (2.7, 0.14, 0.66), "black", bevel=0.03)
    for x in (-1.1, 1.1):
        limb((x, -1.2, 4.3), (x, -1.2, 4.6), 0.02, "steel", seg=6, joint=False)
    letters("NOW SERVING", (-0.5, -1.28, 4.0), 0.21, "white", font="narrow", deep=0)
    for k, words in enumerate(("003", "ASAP")):
        with part(f"move_number_{k}", (0.85, -1.29, 4.0)):
            letters(words, (0.85, -1.29, 4.0), 0.3 if k else 0.36, "glow_red" if k else "glow_amber", font="tech", deep=0)
    # the bell on the roof, for those who can't find the one on the counter
    y = -3.35
    for x in (-0.95, 0.95):
        limb((x, y, 4.8), (x * 0.75, y, 7.35), 0.06, "dark", seg=8, joint=False)
    limb((-0.78, y, 7.35), (0.78, y, 7.35), 0.06, "dark", seg=8)
    with part("move_big_bell", (0, y, 7.3)):
        cone((0, y, 6.45), (0, y, 6.95), 0.52, 0.34, "brass", seg=28)
        sphere((0, y, 6.95), 0.34, "brass", seg=20)
        torus((0, y, 6.45), 0.53, 0.05, "brass", seg=28, sides=8)
        sphere((0, y, 6.38), 0.13, "dark", seg=12)
    hazard_edge(8, -3.8)


# ---------------------------------------------------------------- design studio

def pencil(a, b, r):
    """A giant pencil from its rubber (a) to its point (b)."""
    a, b = Vector(a), Vector(b)
    at = lambda t: a.lerp(b, t)
    cone(at(0), at(0.06), r * 0.92, r * 0.92, "pink", seg=16)
    cone(at(0.06), at(0.14), r * 1.02, r * 1.02, "steel", seg=16)
    cone(at(0.14), at(0.86), r, r, "jacket_yellow", seg=6)
    cone(at(0.86), at(0.965), r * 0.98, r * 0.24, "cardboard", seg=12)
    cone(at(0.965), at(1), r * 0.24, 0.005, "black", seg=12)


BLUES = ("paint_blue", "jacket_blue", "stucco_blue", "teal", "jacket_blue", "tarp", "paint_blue", "jacket_blue")


def design_studio(canopy):
    """Design studio: where a story gets its looks, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "planks", bevel=0)
    canopy()
    room("DESIGN STUDIO", "pink", ins=True, back="plaster", size=0.7)
    # the wall over the hatches: forty-one blues, and one decision
    for c in range(9):
        for r in range(4):
            n = c * 3 + r * 5
            x, z = -3.0 + c * 0.42, 3.65 - r * 0.5
            box((x, 3.39, z), (0.36, 0.02, 0.44), "white", bevel=0)
            box((x, 3.375, z + 0.05), (0.32, 0.01, 0.3), BLUES[n % 8], bevel=0)
    with placed(-2.16, 3.36, 2.65):
        torus((0, -0.02, 0.05), 0.25, 0.022, "tape_red", axis="Y", seg=24, sides=6)
    board("41 BLUES", (-1.32, 3.37, 4.12), 1.5, 0.28, "white", "black", font="tall", size=0.2)
    for k, (words, m, ink) in enumerate((("MAKE IT\nPOP", "pink", "white"), ("BIGGER\nLOGO", "sticky", "black"))):
        board(words, (1.45 + 1.2 * k, 3.37, 3.15), 1.02, 1.4, m, ink, font="tall", size=0.33, frame="black")
    with on_floor(FLOOR):
        # the design itself, as tall as a person: it fills up from the wireframe to the bigger logo
        x, y = -1.75, 1.1
        for sx in (-0.7, 0.7):
            limb((x + sx, y + 0.1, 2.65), (x + sx * 1.25, y - 0.12, 0), 0.03, "wood", seg=8, joint=False)
        limb((x, y + 0.1, 2.6), (x, y + 0.95, 0), 0.03, "wood", seg=8, joint=False)
        box((x, y - 0.05, 0.62), (1.7, 0.14, 0.06), "wood", bevel=0.01)
        box((x, y, 1.65), (1.72, 0.07, 2.0), "black", bevel=0.03)
        box((x, y - 0.04, 1.65), (1.6, 0.012, 1.88), "paper", bevel=0)
        f = y - 0.052
        for (dx, dz, w, h) in ((0, 0.8, 1.5, 0.02), (0, 0.62, 1.5, 0.02), (0, -0.08, 1.5, 0.02), (-0.74, 0.27, 0.02, 0.7), (0.74, 0.27, 0.02, 0.7)):
            box((x + dx, f, 1.65 + dz), (w, 0.008, h), "steel", bevel=0)
        pieces = (((-0.35, 0.71, 0.7, 0.12, "dark"), (0.55, 0.71, 0.3, 0.12, "dark")),
                  ((0, 0.27, 1.44, 0.64, "jacket_blue"),),
                  ((-0.38, -0.3, 0.66, 0.06, "steel"), (-0.38, -0.42, 0.66, 0.06, "steel"), (-0.38, -0.54, 0.44, 0.06, "steel")),
                  ((0.38, -0.42, 0.62, 0.3, "pink"), (0, -0.78, 1.44, 0.12, "dark")))
        for k, group in enumerate(pieces):
            with part(f"move_wire_{k}", (x, f, 1.65)):
                for (dx, dz, w, h, m) in group:
                    box((x + dx, f - 0.006, 1.65 + dz), (w, 0.01, h), m, bevel=0)
        with part("move_logo", (x, f, 1.92)):
            cyl((x, f - 0.02, 1.92), 0.56, 0.02, "jacket_yellow", axis="Y", seg=32, bevel=0)
            letters("LOGO", (x, f - 0.034, 1.92), 0.36, "black", font="tall", deep=0)
        # where the designer sits: a tablet, a lamp, and paper everywhere
        seat(1.35, -0.35, "purple", w=2.2, top="wood")
        box((2.05, -0.95, 0.775), (0.52, 0.38, 0.025), "black", bevel=0.01, rot=(0, 0, -0.2))
        box((2.05, -0.95, 0.79), (0.44, 0.3, 0.004), "screen_purple", bevel=0, rot=(0, 0, -0.2))
        limb((1.95, -1.0, 0.8), (2.12, -0.84, 0.95), 0.01, "white", seg=6, joint=False)
        limb((0.42, -1.2, 0.76), (0.4, -1.1, 1.3), 0.014, "pink", seg=8)
        limb((0.4, -1.1, 1.3), (0.75, -0.95, 1.52), 0.014, "pink", seg=8)
        cone((0.75, -0.95, 1.55), (0.8, -0.92, 1.4), 0.03, 0.11, "pink", seg=16)
        cyl((0.795, -0.922, 1.405), 0.07, 0.01, "glow_lamp", seg=14, bevel=0)
        mug(0.62, -0.75, "pink")
        for k in range(8):
            a = k * 2.4
            with placed(2.45 + 0.09 * k * math.cos(a), 0.75 + 0.09 * k * math.sin(a), 0.01 + 0.002 * k, a):
                box((0, 0, 0), (0.3, 0.42, 0.004), "paper", bevel=0)
                box((0, 0.05, 0.004), (0.2, 0.18, 0.002), BLUES[k], bevel=0)
        # rolls of paper in a bin, a rug, and somewhere to wait for an idea
        cyl((3.0, 2.3, 0.3), 0.26, 0.6, "steel", seg=20, bevel=0.01)
        for k in range(5):
            a = k * 1.3
            limb((3.0 + 0.1 * math.cos(a), 2.3 + 0.1 * math.sin(a), 0.1), (3.0 + 0.24 * math.cos(a), 2.3 + 0.24 * math.sin(a), 1.0 + 0.07 * k), 0.04, ("paper", "stucco_blue", "paper", "sticky", "pink")[k], seg=10, joint=False)
        cyl((-1.9, -1.55, 0.008), 1.15, 0.012, "pink", seg=36, bevel=0)
        cyl((-1.9, -1.55, 0.012), 0.8, 0.012, "sticky", seg=32, bevel=0)
        cyl((-1.9, -1.55, 0.016), 0.42, 0.012, "jacket_blue", seg=28, bevel=0)
        sphere((-2.2, -1.35, 0.28), 0.55, "jacket_blue", scale=(1.1, 1.1, 0.6), seg=16)
        plant(-2.95, 2.55, 1.6, "pink")
    # it takes a big pencil to be taken seriously
    pencil((-3.0, -3.25, 5.75), (3.1, -3.25, 7.4), 0.34)
    for (x, z) in ((-1.9, 5.75), (1.7, 6.75)):
        box((x, -3.35, (4.8 + z) / 2), (0.14, 0.36, z - 4.8), "dark", bevel=0.02)
    hazard_edge(8, -3.8)


# ---------------------------------------------------------------- R&D lab

def flask(x, y, z, m, s=1.0):
    cone((x, y, z), (x, y, z + 0.2 * s), 0.13 * s, 0.04 * s, "glass", seg=16)
    cone((x, y, z + 0.005), (x, y, z + 0.11 * s), 0.115 * s, 0.07 * s, m, seg=16)
    cyl((x, y, z + 0.25 * s), 0.04 * s, 0.12 * s, "glass", seg=12, bevel=0)


def rnd_lab(canopy):
    """R&D lab: where papers are written, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "slabs", bevel=0)
    canopy()
    room("R&D LAB", "paint_blue", back="brick_pale", size=0.78)
    # the blackboard: the formula everybody knows, and what was added to it for the investors
    box((0, 3.3, 2.7), (6.5, 0.08, 2.6), "wood", bevel=0.02)
    box((0, 3.25, 2.7), (6.3, 0.04, 2.4), "chalkboard", bevel=0)
    box((0, 3.18, 1.36), (6.3, 0.16, 0.05), "wood", bevel=0.01)
    for (x, m) in ((-1.0, "paper"), (-0.8, "sticky"), (1.9, "paper")):
        box((x, 3.17, 1.4), (0.12, 0.03, 0.03), m, bevel=0)
    letters("E = mc² + AI", (-1.45, 3.22, 3.45), 0.62, "paper", font="script", deep=0)
    for k, (words, x, z, s) in enumerate((("where AI = hype²", -1.9, 2.92, 0.33), ("n = 1", -2.45, 2.5, 0.36), ("p < 0.05 (we tried 20 times)", -1.35, 2.1, 0.27))):
        with part(f"move_chalk_{k}", (x, 3.22, z)):
            letters(words, (x, 3.22, z), s, "paper", font="script", deep=0)
    # and the only curve that matters
    for a, b in (((0.95, 1.7), (0.95, 3.6)), ((0.95, 1.7), (2.95, 1.7))):
        limb((a[0], 3.22, a[1]), (b[0], 3.22, b[1]), 0.014, "paper", seg=4, joint=False)
    letters("papers", (2.55, 3.22, 1.55), 0.2, "paper", font="script", deep=0)
    letters("results", (1.42, 3.22, 3.6), 0.2, "paper", font="script", deep=0)
    curve = [(1.0, 3.35), (1.4, 2.7), (1.8, 2.25), (2.3, 1.95), (2.85, 1.83)]
    for a, b in zip(curve, curve[1:]):
        limb((a[0], 3.22, a[1]), (b[0], 3.22, b[1]), 0.02, "sticky", seg=5)
    with on_floor(FLOOR):
        # two places to write
        for x, who in ((-1.95, "_a"), (1.95, "_b")):
            seat(x, -0.75, "cyan", who, w=1.9)
            for k in range(7 if x < 0 else 13):
                box((x + 0.68, -1.42, 0.765 + k * 0.024), (0.3, 0.4, 0.02), "paper", bevel=0, rot=(0, 0, 0.14 * math.sin(k * 2.1)))
        mug(-2.65, -1.1, "paint_blue")
        mug(1.3, -1.45, "tape_red")
        mug(1.42, -1.6, "white")
        # the bench: serious glass, and the most important experiment of the day
        box((0.1, 1.85, 0.45), (4.6, 0.75, 0.9), "white", bevel=0.02)
        box((0.1, 1.85, 0.92), (4.75, 0.85, 0.05), "black", bevel=0.01)
        for k in range(5):
            box((-1.75 + k * 0.92, 1.46, 0.5), (0.84, 0.02, 0.72), "steel", bevel=0.01)
        flask(-1.9, 1.8, 0.945, "glow_green", 1.5)
        flask(-1.45, 1.95, 0.945, "jacket_blue", 1.15)
        flask(-1.1, 1.7, 0.945, "pink", 1.0)
        for k in range(5):
            cyl((-0.6 + 0.09 * k, 1.85, 1.1), 0.025, 0.24, ("glow_cyan", "tape_red", "sticky", "case_green", "case_purple")[k], seg=8, bevel=0)
        box((-0.42, 1.85, 1.06), (0.52, 0.12, 0.03), "wood", bevel=0)
        with part("move_bubbles", (-1.9, 1.8, 1.2)):
            for k in range(3):
                sphere((-1.9 + 0.05 * math.sin(k * 2.0), 1.8, 0.98 + 0.05 * k), 0.022, "glow_white", seg=8)
        # coffee, on a burner
        cyl((0.35, 1.8, 1.02), 0.05, 0.15, "steel", seg=12, bevel=0)
        with part("move_flame", (0.35, 1.8, 1.1)):
            cone((0.35, 1.8, 1.1), (0.35, 1.8, 1.24), 0.045, 0.008, "glow_cyan", seg=10)
        for k in range(3):
            a = k * math.tau / 3
            limb((0.35 + 0.17 * math.cos(a), 1.8 + 0.17 * math.sin(a), 0.945), (0.35 + 0.1 * math.cos(a), 1.8 + 0.1 * math.sin(a), 1.27), 0.012, "dark", seg=6, joint=False)
        torus((0.35, 1.8, 1.27), 0.12, 0.012, "dark", seg=18, sides=5)
        sphere((0.35, 1.8, 1.43), 0.17, "coffee", seg=16)
        cyl((0.35, 1.8, 1.64), 0.06, 0.16, "glass", seg=12, bevel=0)
        board("COFFEE\nv17 (stable)", (0.78, 1.55, 1.05), 0.4, 0.19, "paper", "black", font="type", size=0.055, y_deep=0.02)
        # the paper comes out of here
        box((1.75, 1.85, 1.12), (0.75, 0.6, 0.36), "white", bevel=0.04)
        box((1.75, 1.54, 1.1), (0.56, 0.02, 0.05), "black", bevel=0)
        box((1.55, 1.545, 1.23), (0.2, 0.012, 0.06), "glow_green", bevel=0)
        with part("move_paper", (1.75, 1.72, 1.1)):
            box((1.75, 1.72, 1.1), (0.46, 0.36, 0.008), "paper", bevel=0)
            for k in range(4):
                box((1.75, 1.6 + 0.07 * k, 1.106), (0.36, 0.018, 0.002), "black", bevel=0)
        # the one who always asks for one more experiment
        cyl((2.9, 3.05, 1.9), 0.34, 0.08, "wood", axis="Y", seg=28, bevel=0)
        for r, m in ((0.3, "tape_red"), (0.21, "paper"), (0.12, "tape_red")):
            cyl((2.9, 3.0 - (0.3 - r) * 0.05, 1.9), r, 0.012, m, axis="Y", seg=24, bevel=0)
        limb((2.9, 2.9, 0), (2.9, 3.1, 1.9), 0.03, "dark", seg=8, joint=False)
        board("REVIEWER 2", (2.9, 2.96, 2.36), 0.8, 0.2, "paper", "black", font="type", size=0.11, y_deep=0.02)
        for (dx, dz) in ((0.04, 0.03), (-0.09, 0.1), (0.13, -0.06)):
            limb((2.9 + dx, 2.98, 1.9 + dz), (2.9 + dx, 2.8, 1.92 + dz), 0.01, "sticky", seg=5, joint=False)
        # papers under a leg, papers in the bin
        cyl((0.0, -1.75, 0.25), 0.22, 0.5, "steel", seg=18, r2=0.26, bevel=0.01)
        for k in range(9):
            a = k * 2.4
            r = 0.12 if k < 5 else 0.48
            sphere((r * math.cos(a), -1.75 + r * math.sin(a), 0.52 if k < 5 else 0.07), 0.09, "paper", seg=6)
    # an atom, because it is that kind of place
    cyl((0, -3.35, 5.6), 0.09, 1.6, "steel", seg=14, bevel=0)
    c = Vector((0, -3.35, 6.95))
    for k, (dx, dy, dz, m) in enumerate(((0, 0, 0.16, "tape_red"), (0.17, 0, -0.08, "jacket_blue"), (-0.15, 0.08, -0.08, "tape_red"), (0, -0.16, -0.04, "jacket_blue"))):
        sphere((c.x + dx, c.y + dy, c.z + dz), 0.21, m, seg=14)
    for k in range(3):
        with part(f"move_orbit_{k}", c):
            tilt = Matrix.Rotation(k * math.tau / 6 + 0.26, 4, "Y") @ Matrix.Rotation(math.pi / 2 - 0.5, 4, "X")
            ring = torus(c, 1.0, 0.03, "steel", seg=40, sides=6)
            ring.rotation_euler = tilt.to_euler()
            sphere(c + tilt @ Vector((math.cos(k * 2.0), math.sin(k * 2.0), 0)), 0.11, "glow_cyan", seg=12)
    hazard_edge(8, -3.8)


# ---------------------------------------------------------------- product studio

def arm(x, y, z, reach, who=""):
    """A robot arm on a foot at (x, y, z) that works at `reach`: it turns (move_arm) and nods (move_fore)."""
    r = Vector(reach)
    cyl((x, y, z + 0.15), 0.5, 0.3, "dark", seg=28)
    side = 1 if r.x > x else -1
    elbow = Vector((x - 0.25 * side, y, z + 2.1))
    wrist = Vector((r.x, r.y, r.z + 0.75))
    with part(f"move_arm{who}", (x, y, z + 0.3)):
        cyl((x, y, z + 0.45), 0.36, 0.34, "yellow", seg=28)
        sphere((x, y, z + 0.65), 0.27, "dark")
        limb((x, y, z + 0.65), elbow, 0.19, "yellow")
        sphere(elbow, 0.25, "dark")
        with part(f"move_fore{who}", elbow):
            limb(elbow, wrist, 0.14, "yellow")
            limb(wrist, (r.x, r.y, r.z + 0.25), 0.07, "dark")
            for d in (-0.09, 0.09):
                box((r.x + d, r.y, r.z + 0.14), (0.04, 0.14, 0.24), "steel", bevel=0)
            with part(f"move_spark{who}", (r.x, r.y, r.z)):
                sphere((r.x, r.y, r.z), 0.08, "glow_lamp", seg=8)


def product_studio(items):
    """Product studio: puts the pieces of a product together, whatever the product is this time, 3x3 cells (12 m).
    `items`: what makes the things on show (feature, integration, app, platform), and a code block."""
    pad(12)
    F, H = -5.0, 5.7  # where the front wall is, and how high the walls are
    box((0, 0.2, 0.33), (11.0, 10.6, 0.06), "concrete", bevel=0)
    # back wall with a hatch for each belt, side walls with windows
    box((0, 5.4, 0.3 + H / 2), (11.0, 0.2, H), "cladding", bevel=0)
    for x in (-4.0, 0.0, 4.0):
        hatch(x, 5.52, 1, "teal", z=0.3)
    for s in (-1, 1):
        x = 5.4 * s
        box((x, 0.2, 1.0), (0.2, 10.4, 1.4), "cladding", bevel=0)
        box((x, 0.2, 3.3), (0.05, 10.4, 3.2), "glass", bevel=0)
        box((x, 0.2, 5.4), (0.2, 10.4, 1.2), "cladding", bevel=0)
        for k in range(5):
            box((x, F + k * 2.6, 0.3 + H / 2), (0.3, 0.24, H), "teal", bevel=0.02)
        for z in (1.72, 4.78):
            box((x, 0.2, z), (0.26, 10.4, 0.1), "teal", bevel=0)
        box((x, 0.2, 3.3), (0.1, 10.4, 0.07), "steel", bevel=0)
    # the roof of a proper factory: three teeth, glass towards the front
    step = 3.5
    for k in range(3):
        y = F - 0.2 + k * step
        z0, z1 = 0.3 + H, 2.0 + H
        for x in (-5.4, 5.4):
            prism(x - 0.1, x + 0.1, ((y, z0), (y + step, z0), (y, z1)), "cladding")
        for (x0, x1) in ((-5.6, -1.7), (-1.7, 1.7), (1.7, 5.6)):
            prism(x0, x1, ((y - 0.12, z1 + 0.08), (y - 0.12, z1 + 0.2), (y + step, z0 + 0.14), (y + step, z0 + 0.02)), "teal")
        box((0, y, (z0 + z1) / 2), (10.8, 0.05, z1 - z0), "glass", bevel=0)
        for q in range(7):
            box((-5.3 + q * 10.6 / 6, y, (z0 + z1) / 2), (0.1, 0.12, z1 - z0), "steel", bevel=0)
        box((0, y, z0 - 0.02), (11.0, 0.26, 0.26), "teal", bevel=0.02)
        # lamps under each tooth
        for x in (-3.0, 3.0):
            box((x, y + 1.4, z0 + 0.35), (2.4, 0.26, 0.1), "dark", bevel=0.01)
            box((x, y + 1.4, z0 + 0.29), (2.2, 0.18, 0.02), "glow_white", bevel=0)
            for sx in (-0.9, 0.9):
                limb((x + sx, y + 1.4, z0 + 0.4), (x + sx, y + 1.4, z0 + 1.0), 0.012, "black", seg=4, joint=False)
    # the front: a gate in the middle, a doorway beside it, shop windows for the rest
    for x in (-5.4, -1.75, 1.75, 2.95, 5.4):
        box((x, F, 0.3 + H / 2), (0.26 if abs(x) > 5 else 0.18, 0.26, H), "teal", bevel=0.02)
    box((0, F, 5.35), (11.0, 0.22, 1.3), "cladding", bevel=0)
    for (a, b) in ((-5.3, -1.85), (3.05, 5.3)):
        box(((a + b) / 2, F, 0.5), (b - a, 0.2, 0.4), "teal", bevel=0.01)
        box(((a + b) / 2, F, 2.7), (b - a, 0.05, 4.0), "glass", bevel=0)
        box(((a + b) / 2, F, 3.75), (b - a, 0.1, 0.07), "steel", bevel=0)
    box((2.35, F, 2.85), (1.1, 0.16, 0.12), "steel", bevel=0.01)
    box((2.35, F, 3.8), (1.1, 0.05, 1.8), "glass", bevel=0)
    box((2.35, F - 0.3, 3.0), (1.3, 0.7, 0.07), "teal", bevel=0.01)
    # the gate: its shutter goes up when something is finished
    box((0, F - 0.02, 4.45), (3.4, 0.5, 0.5), "steel", bevel=0.06)
    for s in (-1, 1):
        box((1.6 * s, F - 0.12, 2.25), (0.16, 0.16, 3.9), "hazard", bevel=0)
    with part("move_shutter", (0, F - 0.03, 4.25)):
        box((0, F - 0.03, 3.55), (3.05, 0.05, 1.4), "yellow", bevel=0)
        for k in range(5):
            box((0, F - 0.07, 2.98 + k * 0.27), (3.05, 0.035, 0.035), "dark", bevel=0)
    # rollers from the turntable out through the gate
    for s in (-1, 1):
        box((0.72 * s, -3.6, 0.72), (0.09, 3.4, 0.16), "teal", bevel=0.01)
        for y in (-2.4, -3.8, -5.1):
            box((0.72 * s, y, 0.48), (0.08, 0.08, 0.36), "dark", bevel=0)
    for k in range(12):
        cyl((0, -2.05 - 0.28 * k, 0.76), 0.055, 1.36, "steel", axis="X", seg=10, bevel=0)
    # the turntable, and what grows on it: five blocks, then a lid with a bow
    c = (0, 0.2)
    cyl((*c, 0.6), 2.0, 0.5, "dark", seg=48, bevel=0.03)
    with part("move_table", (*c, 0.87)):
        cyl((*c, 0.9), 1.9, 0.1, "steel", seg=48, bevel=0.01)
        for k in range(8):
            a = k * math.tau / 8
            box((c[0] + 1.62 * math.cos(a), c[1] + 1.62 * math.sin(a), 0.955), (0.36, 0.2, 0.012), "line_yellow", bevel=0, rot=(0, 0, a))
        for k, (x, y, z) in enumerate(((-0.52, -0.38, 0), (0.52, -0.38, 0), (-0.52, 0.38, 0), (0.52, 0.38, 0), (0, 0, 0.58))):
            with part(f"move_block_{k}", (c[0] + x, c[1] + y, 0.95 + z)):
                m = ("case_green", "jacket_blue", "case_purple", "case_green", "jacket_yellow")[k]
                box((c[0] + x, c[1] + y, 0.95 + z + 0.29), (1.0, 0.72, 0.56), m, bevel=0.07)
                box((c[0] + x, c[1] + y, 0.95 + z + 0.38), (1.02, 0.74, 0.04), "black", bevel=0)
                letters("</>", (c[0] + x, c[1] + y - 0.365, 0.95 + z + 0.2), 0.2, "white", deep=0)
        with part("move_bow", (c[0], c[1], 2.2)):
            for s in (-1, 1):
                torus((c[0] + 0.17 * s, c[1], 2.24), 0.14, 0.035, "tape_red", axis="Y", seg=16, sides=6)
            sphere((c[0], c[1], 2.15), 0.08, "tape_red", seg=10)
    arm(-3.0, 0.9, 0.36, (-0.75, 0.2, 2.35), "_a")
    arm(3.0, 0.9, 0.36, (0.75, 0.2, 2.35), "_b")
    # what the hatches bring in, on racks along the back
    with on_floor(FLOOR):
        for x in (-2.0, 2.0):
            for sx in (-0.85, 0.85):
                box((x + sx, 4.7, 1.3), (0.08, 0.9, 2.6), "teal", bevel=0)
            for r, z in enumerate((0.35, 1.2, 2.05)):
                box((x, 4.7, z), (1.8, 0.9, 0.06), "steel", bevel=0)
                for k in range(3):
                    m = ("case_green", "cardboard", "jacket_blue", "line_yellow")[(k + r + (x > 0)) % 4]
                    box((x - 0.55 + 0.55 * k, 4.6, z + 0.25), (0.46, 0.6, 0.42), m, bevel=0.03)
        board("NOW WITH MORE\nPRODUCT", (0, 5.22, 3.2), 2.6, 1.0, "jacket_yellow", "black", font="tall", size=0.4, frame="black")
        # the range, in the windows
        for (x, words, make, k) in ((-4.55, "FEATURE", items["feature"], 1.0), (-2.75, "INTEGRATION", items["integration"], 1.35),
                                    (3.72, "APP", items["app"], 1.15), (4.72, "PLATFORM", items["platform"], 0.8)):
            wide = 1.3 if x < 0 else 0.9
            box((x, -4.2, 0.55), (wide, 0.9, 1.1), "white", bevel=0.03)
            box((x, -4.2, 1.12), (wide - 0.1, 0.8, 0.05), "glow_white", bevel=0)
            with sized(x, -4.2, 1.15 + FLOOR, k):
                with on_floor(-FLOOR):
                    make()
            board(words, (x, -4.67, 0.72), wide - 0.12, 0.26, "teal", "white", size=0.17, y_deep=0.03)
    # the name, over the first tooth
    box((0, F - 0.34, 5.42), (7.4, 0.2, 1.05), "teal", bevel=0.05)
    letters("PRODUCT STUDIO", (0, F - 0.45, 5.42), 0.8, "white", deep=0.03, wide=6.9)
    for x in (-3.3, 3.3):
        box((x, F - 0.2, 5.42), (0.12, 0.3, 0.4), "steel", bevel=0)
    for x in (-1.75, 1.75):
        bollard((x, -5.45))
    hazard_edge(12, -5.75)


# ---------------------------------------------------------------- what rides the belts

def item_request():
    """A request: a letter with a seal, on its way in a tray with the ones before it."""
    box((0, 0, 0.05), (0.84, 0.5, 0.06), "jacket_yellow", bevel=0.015)
    for y in (-0.24, 0.24):
        box((0, y, 0.11), (0.84, 0.03, 0.12), "jacket_yellow", bevel=0.01)
    for (y, x, m) in ((0.14, 0.03, "stucco_blue"), (0.04, -0.03, "sticky")):
        box((x, y, 0.31), (0.7, 0.02, 0.44), m, bevel=0, rot=(-0.22, 0, 0))
    lean = -0.22
    box((0, -0.07, 0.3), (0.72, 0.025, 0.46), "paper", bevel=0, rot=(lean, 0, 0))

    def on_it(x, z):
        return (x, -0.07 - 0.018 * math.cos(lean) - z * math.sin(lean), 0.3 + z * math.cos(lean))
    for s in (-1, 1):
        limb(on_it(s * 0.35, 0.22), on_it(0, -0.03), 0.008, "steel", seg=5, joint=False)
    limb(on_it(0, -0.02), tuple(Vector(on_it(0, -0.02)) + Vector((0, -0.025, 0))), 0.075, "tape_red", seg=18, joint=False)


def story_board(clip="steel"):
    """The clipboard that every kind of story comes on."""
    box((0, 0, 0.03), (0.6, 0.76, 0.03), "wood", bevel=0.01)
    box((0, 0.34, 0.06), (0.22, 0.07, 0.04), clip, bevel=0.01)


def small_phone(x, y, z, lean=0.35):
    """A drawing of a screen, leaning back: what was a note now has a face."""
    with placed(x, y, z):
        box((0, 0, 0.17), (0.4, 0.03, 0.34), "white", bevel=0.01, rot=(-lean, 0, 0))
        for (dx, dz, w, h, m) in ((0, 0.12, 0.34, 0.05, "pink"), (0, 0.025, 0.34, 0.11, "jacket_blue"), (-0.06, -0.07, 0.22, 0.025, "steel"), (-0.09, -0.115, 0.16, 0.025, "steel"), (0.12, -0.1, 0.09, 0.06, "jacket_yellow")):
            box((dx, -0.017 * math.cos(lean) + dz * math.sin(lean), 0.17 + 0.017 * math.sin(lean) + dz * math.cos(lean)), (w, 0.008, h), m, bevel=0, rot=(-lean, 0, 0))


def item_designed_story():
    """A designed story: the clipboard, with a mock-up standing on it and the blue that won."""
    story_board("pink")
    box((0, -0.03, 0.05), (0.52, 0.6, 0.008), "paper", bevel=0)
    small_phone(0, 0.06, 0.05)
    for k, m in enumerate(("paint_blue", "jacket_blue", "pink", "jacket_yellow")):
        box((-0.18 + 0.12 * k, -0.25, 0.062), (0.1, 0.1, 0.014), m, bevel=0)


def paper_pile(n):
    for k in range(n):
        box((0.008 * math.sin(k * 2.1), 0.008 * math.cos(k * 1.7), 0.02 + 0.022 * k), (0.52, 0.7, 0.018), "paper", bevel=0, rot=(0, 0, 0.05 * math.sin(k * 2.3)))
    top = 0.031 + 0.022 * (n - 1)
    box((0, 0.24, top), (0.36, 0.05, 0.004), "black", bevel=0)
    for c in (-1, 1):
        for k in range(6):
            box((0.115 * c, 0.13 - 0.07 * k, top), (0.19, 0.022, 0.004), "steel", bevel=0)
    return top


def item_paper():
    """A research paper: a stack in two columns, held together by a clip and a graph that goes up."""
    top = paper_pile(7)
    box((0.115, -0.05, top + 0.003), (0.2, 0.2, 0.004), "white", bevel=0)
    pts = [(0.035, -0.12), (0.09, -0.09), (0.14, -0.04), (0.2, 0.03)]
    for a, b in zip(pts, pts[1:]):
        limb((*a, top + 0.008), (*b, top + 0.008), 0.009, "tape_red", seg=5)
    box((-0.2, 0.33, 0.09), (0.09, 0.05, 0.2), "paint_blue", bevel=0.01)


def item_reviewed_paper():
    """A reviewed paper: the same stack, with more red ink than black, and a stamp."""
    top = paper_pile(9)
    for (x, y, w, a) in ((-0.12, 0.06, 0.22, 0.1), (0.11, -0.01, 0.2, -0.12), (-0.1, -0.15, 0.24, 0.05), (0.12, -0.2, 0.18, 0.2)):
        box((x, y, top + 0.004), (w, 0.012, 0.004), "tape_red", bevel=0, rot=(0, 0, a))
    # the stamp, left standing where it came down
    cyl((0.02, 0.0, top + 0.03), 0.12, 0.05, "case_green", seg=20, bevel=0.008)
    cyl((0.02, 0.0, top + 0.12), 0.035, 0.14, "wood", seg=14, bevel=0)
    sphere((0.02, 0.0, top + 0.21), 0.065, "wood", seg=14)
