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
from places import chair, hatch, notes, room
from rounds import agent_desk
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


# ---------------------------------------------------------------- demo room

def theatre_seat(x, y):
    """It faces the back, where the screen is."""
    box((x, y, 0.42), (0.52, 0.5, 0.14), "tape_red", bevel=0.05)
    box((x, y - 0.27, 0.78), (0.52, 0.12, 0.72), "tape_red", bevel=0.05)
    for s in (-1, 1):
        box((x + 0.31 * s, y - 0.03, 0.36), (0.07, 0.5, 0.72), "wood", bevel=0.02)


def poster(top, words, m, ink):
    """What hangs outside where a room has no second hatch."""
    box((-2.05, -3.58, 1.02), (1.5, 0.04, 1.24), "dark", bevel=0.01)
    box((-2.05, -3.605, 1.02), (1.38, 0.02, 1.12), m, bevel=0)
    letters(top, (-2.05, -3.62, 1.45), 0.15, "tape_red", deep=0)
    letters(words, (-2.05, -3.62, 0.94), 0.25, ink, font="tall", deep=0, wide=1.2)


def demo_room(canopy):
    """Demo room: the client sees the feature before paying for it, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "carpet", bevel=0)
    canopy()
    room("", "tape_red", ins=True, back="dark", name=False, one_out=True)
    poster("NEXT WEEK", "IT WORKS\nON YOUR\nMACHINE", "sticky", "black")
    # the screen over the hatches, and the curtain that opens for every feature
    box((0, 3.34, 2.95), (5.3, 0.08, 2.25), "black", bevel=0.02)
    with part("move_show", (0, 3.29, 2.95)):
        box((0, 3.29, 2.95), (5.1, 0.01, 2.05), "screen_cyan", bevel=0)
        for k, h in enumerate((0.25, 0.4, 0.38, 0.62, 0.85, 1.25)):
            box((-2.1 + 0.36 * k, 3.28, 2.1 + h / 2), (0.24, 0.01, h), "glow_cyan" if k < 5 else "glow_green", bevel=0)
        letters("IT WORKS", (1.15, 3.28, 3.35), 0.62, "glow_white", font="tall", deep=0)
        letters("(please don't click anything)", (1.15, 3.28, 2.82), 0.19, "glow_cyan", font="type", deep=0)
        box((1.15, 3.28, 2.35), (1.1, 0.01, 0.36), "glow_amber", bevel=0)
        letters("BUY", (1.15, 3.27, 2.35), 0.26, "black", font="plain", deep=0)
    cyl((0, 3.08, 4.18), 0.045, 6.7, "brass", axis="X", seg=14, bevel=0)
    with part("move_curtain", (0, 3.08, 4.13)):
        for k in range(18):
            cyl((-2.72 + 0.32 * k, 3.08 + 0.03 * (-1) ** k, 2.92), 0.175, 2.42, "case_red", seg=10, bevel=0)
    with on_floor(FLOOR):
        # the stage, with the feature in the light
        box((0, 2.1, 0.14), (2.3, 1.7, 0.28), "wood", bevel=0.03)
        box((0, 1.24, 0.14), (2.3, 0.03, 0.1), "glow_lamp", bevel=0)
        cyl((0, 2.1, 0.63), 0.4, 0.7, "white", seg=28, bevel=0.02)
        cyl((0, 2.1, 1.0), 0.46, 0.05, "brass", seg=28, bevel=0.01)
        # the microphone nobody turns off
        cyl((-0.85, 1.6, 0.3), 0.16, 0.03, "dark", seg=18, bevel=0)
        limb((-0.85, 1.6, 0.3), (-0.85, 1.6, 1.5), 0.014, "steel", seg=8, joint=False)
        limb((-0.85, 1.6, 1.5), (-0.8, 1.68, 1.62), 0.04, "black", seg=10)
    with part("move_feature", (0, 2.1, FLOOR + 1.03)):
        box((0, 2.1, FLOOR + 1.35), (0.86, 0.66, 0.58), "cardboard", bevel=0.02)
        box((0, 2.1, FLOOR + 1.35), (0.12, 0.68, 0.6), "tape_red", bevel=0.005)
        box((0, 2.1, FLOOR + 1.35), (0.88, 0.12, 0.6), "tape_red", bevel=0.005)
    with on_floor(FLOOR):
        # stalls for the client, the client's boss and the client's boss's nephew, who knows about computers
        for x in (-2.65, -1.95, 1.95, 2.65):
            for y in (0.2, -1.15):
                theatre_seat(x, y)
        for x, y, words in ((-2.65, -1.15, "RESERVED"), (1.95, 0.2, "NEPHEW")):
            board(words, (x, y - 0.35, 0.92), 0.46, 0.17, "paper", "black", font="type", size=0.07, y_deep=0.01)
        # popcorn: demos run long
        box((3.0, -2.45, 0.5), (0.5, 0.5, 1.0), "tape_red", bevel=0.03)
        box((3.0, -2.45, 1.32), (0.46, 0.46, 0.62), "glass", bevel=0)
        for k in range(16):
            a = k * 2.4
            r = 0.05 * math.sqrt(k)
            sphere((3.0 + r * math.cos(a), -2.45 + r * math.sin(a), 1.12 + 0.012 * (16 - k)), 0.055, "sticky", seg=6)
        box((3.0, -2.45, 1.68), (0.56, 0.56, 0.12), "tape_red", bevel=0.03)
    # spotlights on the middle beam
    for x in (-1.1, 0.0, 1.1):
        limb((x, 0, 4.5), (x, 0.05, 4.25), 0.03, "dark", seg=8, joint=False)
        cone((x, -0.12, 4.3), (x * 0.9, 0.3, 4.02), 0.1, 0.17, "black", seg=16)
        cone((x * 0.9, 0.3, 4.02), (x * 0.89, 0.31, 4.01), 0.14, 0.14, "glow_lamp", seg=16)
    # told when to clap
    box((0, -3.3, 3.55), (1.36, 0.1, 0.42), "black", bevel=0.02)
    with part("move_applause", (0, -3.37, 3.55)):
        letters("APPLAUSE", (0, -3.56, 3.55), 0.25, "glow_red", deep=0)
    # the marquee
    box((0, -3.68, 5.35), (6.7, 0.3, 1.75), "case_red", bevel=0.05)
    box((0, -3.72, 5.35), (6.35, 0.3, 1.4), "white", bevel=0.03)
    letters("DEMO ROOM", (0, -3.885, 5.6), 0.82, "black", font="tall", deep=0.02, wide=5.6)
    letters("NOW SHOWING: IT WORKED THIS MORNING", (0, -3.885, 4.93), 0.27, "tape_red", font="tall", deep=0, wide=5.8)
    bulbs = [(-3.24 + 0.36 * k, z) for z in (4.57, 6.13) for k in range(19)] + [(x, 4.83 + 0.35 * k) for x in (-3.26, 3.26) for k in range(4)]
    for g in range(3):
        with part(f"move_bulbs_{g}", (0, -3.84, 5.35)):
            for k, (x, z) in enumerate(bulbs):
                if k % 3 == g:
                    sphere((x, -3.85, z), 0.062, "glow_lamp", seg=8)
    hazard_edge(8, -3.8)


# ---------------------------------------------------------------- support desk

def phone(x, y, who):
    """A red telephone that is ringing."""
    box((x, y, 0.79), (0.24, 0.24, 0.07), "tape_red", bevel=0.02)
    box((x, y - 0.02, 0.83), (0.11, 0.11, 0.012), "paper", bevel=0)
    with part(f"move_phone_{who}", (x, y, 0.84)):
        box((x, y + 0.08, 0.875), (0.34, 0.07, 0.045), "tape_red", bevel=0.015)
        for s in (-1, 1):
            box((x + 0.14 * s, y + 0.08, 0.85), (0.08, 0.085, 0.06), "tape_red", bevel=0.02)


def support_desk(canopy):
    """Support desk: where a product goes on after it was delivered, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "carpet", bevel=0)
    canopy()
    room("SUPPORT DESK", "jacket_blue", back="stucco_blue", size=0.7, frames=("jacket_blue", "jacket_yellow"), one_out=True)
    board("NEW WISHES", (2.05, -3.62, 1.68), 1.25, 0.24, "jacket_yellow", "black", size=0.17, y_deep=0.05)
    poster("ALL AGENTS ARE", "BUSY\nBEING\nHUMAN", "jacket_yellow", "black")
    # a proud record
    box((-1.2, 3.36, 3.05), (4.1, 0.08, 1.9), "white", bevel=0.03)
    letters("DAYS WITHOUT A TICKET", (-1.2, 3.31, 3.72), 0.3, "jacket_blue", deep=0, wide=3.7)
    box((-1.2, 3.32, 2.82), (1.3, 0.06, 1.2), "black", bevel=0.02)
    letters("0", (-1.2, 3.28, 2.82), 1.15, "glow_red", font="tech", deep=0)
    letters("our record: 0", (0.18, 3.31, 2.4), 0.17, "black", font="type", deep=0)
    # every ticket is important to us
    with on_floor(FLOOR):
        box((2.3, 3.3, 1.95), (2.0, 0.06, 3.0), "wood", bevel=0.01)
        for r in range(5):
            for c in range(4):
                n = r * 4 + c
                box((1.62 + 0.45 * c, 3.25 - 0.01 * (n % 2), 3.1 - 0.55 * r), (0.4, 0.012, 0.46), ("sticky", "paper", "pink", "paper", "stucco_blue")[(n * 3) % 5], bevel=0, rot=(0, 0.16 * math.sin(n * 1.9), 0))
                cyl((1.62 + 0.45 * c, 3.23, 3.28 - 0.55 * r), 0.025, 0.02, "tape_red", axis="Y", seg=8, bevel=0)
        for g in range(3):
            with part(f"move_ticket_{g}", (1.8 + 0.5 * g, 3.2, 1.6 + 0.6 * g)):
                box((1.8 + 0.5 * g, 3.2, 1.6 + 0.6 * g), (0.44, 0.012, 0.5), "tape_red", bevel=0, rot=(0, 0.2 - 0.2 * g, 0))
        # the two posts, each with a screen, a phone, and something for the nerves
        for (x, who) in ((-1.9, "a"), (1.9, "b")):
            seat(x, -0.35, "cyan", f"_{who}", w=2.1)
            phone(x + 0.72, -0.85, who)
            box((x, -1.43, 1.0), (2.1, 0.04, 0.5), "fabric", bevel=0.01)
            board("HAVE YOU TRIED\nTURNING IT OFF?" if who == "a" else "YOUR CALL IS\nIMPORTANT TO US*", (x, -1.47, 1.02), 1.5, 0.36, "jacket_yellow", "black", size=0.13, y_deep=0.02)
            mug(x - 0.75, -0.65, ("white", "tape_red")[who == "b"])
        box((-2.75, -1.0, 0.8), (0.24, 0.13, 0.09), "stucco_rose", bevel=0.01)
        box((-2.75, -1.0, 0.88), (0.08, 0.06, 0.1), "paper", bevel=0.02)
        # what one hears while waiting
        box((-0.2, 2.65, 0.4), (0.8, 0.7, 0.8), "wood", bevel=0.03)
        box((-0.2, 2.65, 0.88), (0.6, 0.5, 0.16), "leather", bevel=0.02)
        with part("move_record", (-0.2, 2.65, 0.98)):
            cyl((-0.2, 2.65, 0.98), 0.23, 0.015, "black", seg=28, bevel=0)
            cyl((-0.2, 2.65, 0.99), 0.08, 0.012, "tape_red", seg=16, bevel=0)
            box((-0.06, 2.65, 0.992), (0.05, 0.015, 0.004), "white", bevel=0)
        limb((-0.02, 2.85, 0.95), (0.12, 2.75, 1.35), 0.025, "brass", seg=8)
        cone((0.12, 2.75, 1.35), (-0.18, 2.2, 1.8), 0.04, 0.36, "brass", seg=20)
        cone((-0.176, 2.207, 1.794), (-0.18, 2.2, 1.8), 0.33, 0.33, "black", seg=20)
        board("HOLD MUSIC", (-0.2, 2.28, 0.45), 0.62, 0.16, "brass", "black", size=0.1, y_deep=0.02)
        plant(-3.0, 2.8, 1.6, "jacket_blue")
        for k in range(4):
            box((-2.1 + 0.02 * k, 2.75, 0.12 + 0.24 * k), (0.62, 0.5, 0.22), "cardboard", bevel=0.01)
        board("SOLVED", (-2.05, 2.48, 0.86), 0.42, 0.13, "paper", "case_green", font="type", size=0.09, y_deep=0.01)
    # the headset
    y, c = -3.35, 5.95
    arc = [(1.15 * math.cos(math.pi * k / 14), c + 1.15 * math.sin(math.pi * k / 14)) for k in range(15)]
    for (ax, az), (bx, bz) in zip(arc, arc[1:]):
        limb((ax, y, az), (bx, y, bz), 0.1, "dark", seg=10)
    for s in (-1, 1):
        cyl((1.15 * s, y, c - 0.1), 0.42, 0.24, "jacket_blue", axis="X", seg=24, bevel=0.04)
        cyl((0.98 * s, y, c - 0.1), 0.36, 0.18, "black", axis="X", seg=24, bevel=0.04)
        limb((1.15 * s, y, 4.85), (1.15 * s, y, c - 0.4), 0.06, "steel", seg=8, joint=False)
    limb((-1.28, y, c - 0.3), (-1.0, y - 0.42, c - 0.42), 0.035, "dark", seg=8)
    limb((-1.0, y - 0.42, c - 0.42), (-0.45, y - 0.5, c - 0.42), 0.035, "dark", seg=8)
    sphere((-0.4, y - 0.5, c - 0.42), 0.12, "black", seg=12)
    with part("move_on_air", (1.3, y, c - 0.1)):
        cyl((1.29, y, c - 0.1), 0.13, 0.04, "glow_green", axis="X", seg=16, bevel=0)
    hazard_edge(8, -3.8)


# ---------------------------------------------------------------- whiteboard room

def doodle(points, m="jacket_blue", y=3.19, r=0.022, arrow=True):
    """A line drawn by hand on the board, with a point at its end."""
    pts = [(x + 0.012 * math.sin(k * 7.0 + x), y, z + 0.012 * math.cos(k * 5.0 + z)) for k, (x, z) in enumerate(points)]
    for a, b in zip(pts, pts[1:]):
        limb(a, b, r, m, seg=4, joint=False)
    if arrow:
        a, b = Vector(pts[-2]), Vector(pts[-1])
        d = (b - a).normalized() * 0.17
        for turn in (2.6, -2.6):
            limb(b, b + Matrix.Rotation(turn, 3, "Y") @ d, r, m, seg=4, joint=False)


def bubble(x, z, w, h, words, m="black", size=0.2):
    doodle([(x - w / 2, z - h / 2), (x + w / 2, z - h / 2), (x + w / 2, z + h / 2), (x - w / 2, z + h / 2), (x - w / 2, z - h / 2)], m, arrow=False)
    letters(words, (x, 3.185, z), size, m, font="script", deep=0, wide=w * 0.86)


def whiteboard_room(canopy):
    """Whiteboard room: a senior thinks before anybody types, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "wood", bevel=0)
    canopy()
    room("Whiteboard room", "white", ins=True, back="plaster", size=0.72, ink="jacket_blue", font="script")
    doodle([(-2.4, 4.72), (-1.2, 4.76), (0.2, 4.71), (1.5, 4.76), (2.5, 4.72)], "tape_red", y=-3.79, r=0.022, arrow=False)
    # the plan. It began at the left
    box((0, 3.26, 2.9), (6.6, 0.08, 2.5), "steel", bevel=0.02)
    box((0, 3.215, 2.9), (6.45, 0.03, 2.35), "white", bevel=0)
    box((0, 3.12, 1.68), (6.0, 0.16, 0.04), "steel", bevel=0)
    for k, m in enumerate(("jacket_blue", "tape_red", "black", "case_green")):
        cyl((0.7 + 0.2 * k, 3.1, 1.715), 0.02, 0.16, m, axis="X", seg=8, bevel=0)
    bubble(-2.6, 3.35, 0.95, 0.42, "story", size=0.34)
    for k in range(5):
        with part(f"move_plan_{k}", (0, 3.19, 2.9)):
            if k == 0:
                doodle([(-2.1, 3.38), (-1.75, 3.42)])
                bubble(-1.2, 3.4, 1.0, 0.42, "plan", "jacket_blue", 0.34)
            elif k == 1:
                doodle([(-0.68, 3.4), (-0.3, 3.55)])
                bubble(0.3, 3.62, 1.1, 0.42, "plan B", "jacket_blue", 0.34)
                doodle([(-1.2, 3.17), (-1.25, 2.95), (-1.1, 2.78)])
                bubble(-0.75, 2.55, 1.2, 0.42, "it depends", "tape_red", 0.3)
            elif k == 2:
                doodle([(0.3, 3.4), (0.35, 3.1), (0.0, 2.85), (-0.13, 2.7)], "tape_red")
                doodle([(-1.37, 2.55), (-1.9, 2.55), (-2.4, 2.8), (-2.55, 3.1)], "tape_red")
                letters("(see story)", (-2.35, 3.185, 2.42), 0.19, "tape_red", font="script", deep=0)
            elif k == 3:
                doodle([(0.88, 3.62), (1.4, 3.5)], "case_green")
                bubble(2.15, 3.4, 1.4, 0.55, "simple!", "case_green", 0.42)
                doodle([(2.15, 3.1), (2.15, 2.8)], "case_green")
            else:
                bubble(2.15, 2.5, 1.0, 0.5, "code", "case_green", 0.4)
                for a, b in (((1.45, 2.15), (2.9, 2.2)), ((1.5, 2.08), (2.75, 2.12))):
                    doodle([a, b], "case_green", arrow=False)
    letters("DO NOT ERASE (2019)", (-1.9, 3.185, 1.95), 0.2, "tape_red", font="tall", deep=0)
    with on_floor(FLOOR):
        # the table, with what is left of the meeting that could have been a story
        box((0, -0.55, 0.735), (3.6, 1.3, 0.06), "white", bevel=0.02)
        for x in (-1.5, 1.5):
            box((x, -0.55, 0.36), (0.08, 1.0, 0.7), "dark", bevel=0.01)
        for x in (-1.2, 0.0, 1.2):
            chair(x, -1.6)
        for x in (-1.2, 1.2):
            chair(x, 0.5)
        box((0.9, -0.6, 0.785), (0.6, 0.42, 0.05), "pink", bevel=0.005)
        for (dx, dy, m) in ((-0.18, 0.09, "pizza"), (0.02, 0.1, "leather"), (0.2, 0.08, "pink"), (-0.1, -0.1, "pizza")):
            torus((0.9 + dx, -0.6 + dy, 0.835), 0.055, 0.03, m, seg=14, sides=6)
        for (x, y, m) in ((-1.35, -0.8, "white"), (-0.5, -0.25, "jacket_blue"), (-0.1, -0.85, "tape_red"), (1.55, -0.3, "case_green")):
            mug(x, y, m, 0.765)
        for k in range(6):
            a = k * 2.4
            box((-0.75 + 0.1 * k * math.cos(a), -0.6 + 0.07 * k * math.sin(a), 0.768 + 0.002 * k), (0.21, 0.29, 0.002), "paper", bevel=0, rot=(0, 0, a))
        # the board that had to go on wheels, once the wall was full
        for (x, y, turn, words) in ((-2.75, 0.9, 0.7, "WHY"), (2.75, 0.9, -0.7, "WHY NOT")):
            with placed(x, y, 0, turn):
                for sx in (-0.66, 0.66):
                    box((sx, 0, 0.95), (0.05, 0.05, 1.8), "steel", bevel=0)
                    box((sx, 0, 0.05), (0.06, 0.55, 0.06), "dark", bevel=0.01)
                box((0, -0.01, 1.35), (1.4, 0.05, 1.05), "white", bevel=0.01)
                letters(words, (0, -0.04, 1.62), 0.32, "black", font="script", deep=0)
                for q in range(4):
                    limb((-0.5 + 0.28 * q, -0.045, 1.05 + 0.1 * (q % 2)), (-0.24 + 0.28 * q, -0.045, 1.15 - 0.1 * (q % 2)), 0.012, "tape_red" if turn > 0 else "case_green", seg=4, joint=False)
        # markers that no longer write; nobody throws them away
        cyl((-3.0, -2.6, 0.3), 0.24, 0.6, "steel", seg=18, r2=0.28, bevel=0.01)
        for k in range(9):
            a = k * 2.4
            tip = (-3.0 + 0.2 * math.cos(a), -2.6 + 0.2 * math.sin(a), 0.78 + 0.03 * (k % 3))
            limb((-3.0 + 0.08 * math.cos(a), -2.6 + 0.08 * math.sin(a), 0.4), tip, 0.03, "white", seg=8, joint=False)
            cone(tip, Vector(tip) + Vector((0.04 * math.cos(a), 0.04 * math.sin(a), 0.1)), 0.034, 0.034, ("jacket_blue", "tape_red", "black", "case_green")[k % 4], seg=8)
        plant(3.0, -2.5, 1.5)
    # the marker, still open
    y = -3.3
    a, b = Vector((2.9, y, 7.35)), Vector((-2.6, y, 5.95))
    at = lambda t: a.lerp(b, t)
    cone(at(0), at(0.05), 0.24, 0.32, "jacket_blue", seg=24)
    cone(at(0.05), at(0.78), 0.33, 0.33, "white", seg=24)
    cone(at(0.22), at(0.56), 0.336, 0.336, "jacket_blue", seg=24)
    cone(at(0.78), at(0.9), 0.3, 0.17, "dark", seg=24)
    cone(at(0.9), at(0.97), 0.13, 0.05, "jacket_blue", seg=16)
    for (x, z) in ((-1.4, 5.95), (1.7, 6.75)):
        box((x, -3.38, (4.8 + z) / 2), (0.14, 0.3, z - 4.8), "dark", bevel=0.02)
    hazard_edge(8, -3.8)


# ---------------------------------------------------------------- alignment office

# ---------------------------------------------------------------- the pods that take over

def big_pod(words, lamp, accent, ins=True, frames=None, one_out=False, shut=False):
    """The shell of a pod as big as the place it takes over: white, with a light round the roof and a skylight. It
    has the hatches of a room, and a rack that blinks."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "slabs", bevel=0)
    room(words, "white", ins=ins, back="white", bars="white", sign=accent, size=0.66, frames=frames, one_out=one_out, shut=shut)
    top = 4.45
    for x in (-3.5, 3.5):
        for y in (-3.5, 3.5):
            cyl((x, y, 0.3 + top / 2), 0.2, top, "white", seg=20, bevel=0)
    for s in (-1, 1):
        box((0, 2.85 * s, top + 0.2), (7.4, 1.7, 0.34), "white", bevel=0.08)
        box((2.85 * s, 0, top + 0.2), (1.7, 4.2, 0.34), "white", bevel=0.05)
        box((0, 3.71 * s, top + 0.12), (7.1, 0.03, 0.08), lamp, bevel=0)
        box((3.71 * s, 0, top + 0.12), (0.03, 7.1, 0.08), lamp, bevel=0)
        box((2.3 * s, 0, top + 0.01), (0.2, 4.6, 0.04), "glow_white", bevel=0)
    box((0, 0, top + 0.22), (4.1, 4.1, 0.05), "glass", bevel=0)
    for k in (-0.7, 0.7):
        box((k, 0, top + 0.22), (0.09, 4.1, 0.14), "white", bevel=0)
    # what cools it
    for x in (-2.75, 2.75):
        box((x, 2.6, top + 0.62), (1.3, 1.3, 0.5), "steel", bevel=0.04)
        cyl((x, 2.6, top + 0.88), 0.5, 0.04, "black", seg=24, bevel=0)
    for k, x in enumerate((-2.75, 2.75)):
        with part(f"move_fan_{k}", (x, 2.6, top + 0.92)):
            for q in range(3):
                box((x, 2.6, top + 0.92), (0.92, 0.11, 0.02), "steel", bevel=0, rot=(0, 0, q * math.pi / 3))
    # the rack, by the back wall between the hatches
    box((0, 3.0, 1.3), (1.5, 0.7, 1.9), "black", bevel=0.03)
    for g in range(3):
        with part(f"move_led_{g}", (0, 2.64, 1.3)):
            for r in range(6):
                for c in range(5):
                    if (r * 2 + c) % 3 == g:
                        box((-0.5 + 0.25 * c, 2.64, 0.6 + 0.28 * r), (0.15, 0.01, 0.05), lamp, bevel=0)
    board("DO NOT UNPLUG", (0, 2.63, 2.16), 0.9, 0.16, "yellow", "black", size=0.1, y_deep=0.02)


def product_pod():
    """Product agent pod: writes what was asked for, and as much again that wasn't, 2x2 cells (8 m)."""
    big_pod("PRODUCT AGENT POD", "glow_purple", "case_purple")
    # what nobody asked for
    for k, (words, m, ink) in enumerate((("LOGIN WITH\nYOUR CAT", "sticky", "black"), ("BLOCKCHAIN\nTOASTER", "pink", "white"), ("AI FOR\nTHE AI", "jacket_blue", "white"), ("DARK MODE\nFOR INVOICES", "case_green", "white"))):
        x = -2.4 + 1.6 * k
        box((x, 3.4, 3.35), (1.4, 0.02, 1.4), "dark", bevel=0)
        with part(f"move_idea_{k}", (x, 3.37, 3.35)):
            box((x, 3.37, 3.35), (1.3, 0.02, 1.3), m, bevel=0)
            letters(words, (x, 3.355, 3.35), 0.24, ink, font="tall", deep=0, wide=1.15)
    with on_floor(FLOOR):
        agent_desk(0, -0.1, "purple")
        # the printers of notes on both sides, and where the notes went
        for s in (-1, 1):
            x = 2.25 * s
            box((x, 1.1, 0.55), (1.0, 0.9, 1.1), "white", bevel=0.05)
            box((x, 0.64, 0.8), (0.7, 0.03, 0.08), "black", bevel=0)
            cyl((x, 1.1, 1.3), 0.36, 0.7, "sticky", axis="X", seg=28, bevel=0)
            cyl((x, 1.1, 1.3), 0.1, 0.84, "dark", axis="X", seg=14, bevel=0)
            box((x, 0.55, 0.6), (0.6, 0.02, 0.42), "sticky", bevel=0, rot=(-0.25, 0, 0))
            for k in range(46):
                a, r = k * 2.4, 0.15 * math.sqrt(k)
                z = 0.36 * max(0.0, 1 - r / 0.95) + 0.006 * (k % 5) + 0.01
                box((x + r * math.cos(a) * 0.95, -0.35 + r * math.sin(a), z), (0.28, 0.28, 0.008), ("sticky", "line_yellow", "sticky", "pink", "sticky", "jacket_blue", "case_green")[k % 7], bevel=0,
                    rot=(0.35 * math.sin(k * 1.7), 0.35 * math.cos(k * 1.3), a))
            board("ASKED FOR: 1" if s > 0 else "WRITTEN: 2", (x, 0.63, 0.98), 0.86, 0.17, "case_purple", "white", size=0.11, y_deep=0.03)
    # they are all over the windows too
    notes(-2.8, -3.54, 3.9, 4, 4, step=0.42, size=0.32, seed=2)
    notes(1.35, -3.54, 3.9, 4, 5, step=0.42, size=0.32, seed=5)
    # an idea! Another one
    y = -3.3
    cyl((0, y, 5.75), 0.2, 0.5, "steel", seg=20, bevel=0)
    for k in range(3):
        torus((0, y, 5.68 + 0.13 * k), 0.24, 0.04, "steel", seg=24, sides=6)
    cone((0, y, 6.0), (0, y, 6.4), 0.24, 0.5, "glass", seg=24)
    sphere((0, y, 6.72), 0.6, "glass", seg=24)
    cyl((0, y, 5.2), 0.12, 0.9, "dark", seg=14, bevel=0)
    with part("move_idea", (0, y, 6.65)):
        sphere((0, y, 6.65), 0.34, "glow_lamp", seg=16)
        cyl((0, y, 6.25), 0.05, 0.5, "glow_lamp", seg=10, bevel=0)
    hazard_edge(8, -3.8)


def plate(outline, y0, y1, m):
    """A flat thing that stands and faces the front: its outline, without dents, is in (x, z)."""
    bm = bmesh.new()
    a, b = ([bm.verts.new((x, y, z + Ctx.lift)) for (x, z) in outline] for y in (y0, y1))
    bm.faces.new(a)
    bm.faces.new(b)
    for k in range(len(outline)):
        n = (k + 1) % len(outline)
        bm.faces.new((a[k], a[n], b[n], b[k]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new("plate")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(Ctx.material(m))
    o = bpy.data.objects.new("plate", me)
    Ctx.collection.objects.link(o)
    if Ctx.part:
        o["part"] = Ctx.part


def same_screen(x, y, z, w):
    """The design. There is one."""
    h = w * 0.78
    box((x, y, z), (w, 0.02, h), "case_purple", bevel=0)
    box((x, y - 0.012, z + h * 0.43), (w * 0.94, 0.01, h * 0.06), "white", bevel=0)
    box((x, y - 0.012, z + h * 0.16), (w * 0.7, 0.01, h * 0.12), "white", bevel=0)
    box((x, y - 0.012, z - h * 0.02), (w * 0.5, 0.01, h * 0.05), "stucco_rose", bevel=0)
    box((x, y - 0.012, z - h * 0.2), (w * 0.26, 0.01, h * 0.12), "pink", bevel=0)
    for k in range(3):
        box((x + (k - 1) * w * 0.3, y - 0.012, z - h * 0.4), (w * 0.24, 0.01, h * 0.1), "white", bevel=0)


def design_pod():
    """Design agent pod: at once, and all alike, 2x2 cells (8 m)."""
    big_pod("DESIGN AGENT POD", "glow_purple", "pink")
    for r in range(2):
        for c in range(6):
            box((-2.65 + 1.06 * c, 3.41, 3.72 - 0.86 * r), (1.0, 0.03, 0.8), "black", bevel=0)
        with part(f"move_same_{r}", (0, 3.38, 3.72 - 0.86 * r)):
            for c in range(6):
                same_screen(-2.65 + 1.06 * c, 3.38, 3.72 - 0.86 * r, 0.92)
    board("UNIQUE BY DESIGN", (0, 3.37, 2.43), 2.3, 0.2, "white", "black", font="tech", size=0.13, y_deep=0.02)
    with on_floor(FLOOR):
        agent_desk(0, -0.1, "purple", wear=lambda x, y: torus((x, y, 1.14), 0.15, 0.045, "pink", seg=18, sides=6))
        # it was awarded: twice the same prize
        for s in (-1, 1):
            x = 2.4 * s
            # easels, with the design
            for sx in (-0.6, 0.6):
                limb((x + sx * 0.5, 0.95, 2.3), (x + sx, 0.6, 0), 0.03, "white", seg=8, joint=False)
            limb((x, 1.0, 2.2), (x, 1.7, 0), 0.03, "white", seg=8, joint=False)
            box((x, 0.84, 1.45), (1.56, 0.05, 1.26), "black", bevel=0.01)
            same_screen(x, 0.8, 1.45, 1.46)
            # and a pile of it
            for k in range(6):
                box((x, -1.3, 0.05 + 0.09 * k), (0.9, 0.7, 0.07), ("case_purple", "white")[k % 2], bevel=0.005, rot=(0, 0, 0.06 * math.sin(k * 2.2)))
            box((x, -1.3, 0.56), (0.5, 0.1, 0.02), "pink", bevel=0)
            cyl((0.62 * s, 2.5, 2.1 - FLOOR), 0.12, 0.05, "wood", seg=14, bevel=0)
            cone((0.62 * s, 2.5, 2.1 - FLOOR), (0.62 * s, 2.5, 2.42 - FLOOR), 0.03, 0.12, "brass", seg=14)
    # the pointer
    y = -3.3
    limb((0, y, 4.8), (0, y, 6.1), 0.07, "dark", seg=10, joint=False)
    arrow = [(0, 1.75), (0, 0.15), (0.36, 0.5), (0.6, -0.08), (0.86, 0.03), (0.62, 0.6), (1.12, 0.62)]
    with part("move_cursor", (0, y, 6.0)):
        k = 1.05
        big = [(-0.09, 1.95), (-0.09, -0.08), (0.33, 0.33), (0.55, -0.2), (0.98, -0.02), (0.75, 0.52), (1.34, 0.54)]
        for (corners, y0, y1, m) in ((arrow, y - 0.13, y + 0.13, "white"), (big, y - 0.08, y + 0.08, "black")):
            at = [(-0.42 + k * x, 6.0 + k * z) for (x, z) in corners]
            for piece in ((0, 1, 2), (0, 2, 5), (0, 5, 6), (2, 3, 4, 5)):
                plate([at[i] for i in piece], y0, y1, m)
    hazard_edge(8, -3.8)


def speech(x, y, z, w, h, m, words="", ink="black", size=0.2, tail=1, deep=0.05, font="plain"):
    """A speech bubble that faces the front, its tail at the left (-1) or the right (1)."""
    c = min(w, h) * 0.28
    out = [(x - w / 2 + c, z - h / 2), (x + w / 2 - c, z - h / 2), (x + w / 2, z - h / 2 + c), (x + w / 2, z + h / 2 - c),
           (x + w / 2 - c, z + h / 2), (x - w / 2 + c, z + h / 2), (x - w / 2, z + h / 2 - c), (x - w / 2, z - h / 2 + c)]
    plate(out, y - deep, y + deep, m)
    t = x + tail * w * 0.22
    plate([(t - h * 0.16, z - h / 2 + 0.01), (t + h * 0.16, z - h / 2 + 0.01), (t + tail * h * 0.3, z - h * 0.8)], y - deep * 0.98, y + deep * 0.98, m)
    if words:
        letters(words, (x, y - deep - 0.006, z), size, ink, font=font, deep=0, wide=w * 0.86)


def support_chatbot():
    """Support chatbot: answers at once, whatever the question was, 2x2 cells (8 m)."""
    big_pod("SUPPORT CHATBOT", "glow_cyan", "jacket_blue", ins=False, frames=("jacket_blue", "jacket_yellow"), one_out=True)
    board("NEW WISHES", (2.05, -3.62, 1.68), 1.25, 0.24, "jacket_yellow", "black", size=0.17, y_deep=0.05)
    poster("NEW", "NO WAITING\nNO MUSIC\nNOBODY", "white", "jacket_blue")
    # everything it knows how to say
    for k, (x, z, words, m, ink) in enumerate(((-2.2, 3.55, "HAPPY TO HELP!", "jacket_blue", "white"), (0.0, 3.6, "I AM A HUMAN", "case_green", "white"),
                                               (2.2, 3.55, "HAVE YOU TRIED\nTRYING?", "jacket_yellow", "black"))):
        with part(f"move_say_{k}", (x, 3.3, z)):
            speech(x, 3.3, z, 2.0, 0.78, m, words, ink, 0.27, tail=(1, 1, -1)[k])
    for s, words in ((-1, "SATISFACTION\n100%*"), (1, "WAITING TIME\n0 s")):
        box((2.2 * s, 3.38, 1.75), (2.0, 0.06, 1.2), "black", bevel=0.02)
        letters(words, (2.2 * s, 3.34, 1.82), 0.27, "glow_cyan", font="tech", deep=0, wide=1.8)
    letters("*asked the chatbot", (-2.2, 3.34, 1.28), 0.1, "white", font="type", deep=0)
    with on_floor(FLOOR):
        def headset(x, y):
            for k in range(8):
                a, b = math.pi * k / 8, math.pi * (k + 1) / 8
                limb((x + 0.145 * math.cos(a), y, 1.35 + 0.13 * math.sin(a)), (x + 0.145 * math.cos(b), y, 1.35 + 0.13 * math.sin(b)), 0.013, "jacket_blue", seg=6, joint=False)
        agent_desk(0, -0.1, "cyan")
        headset(0, -0.1)
        # the phones it took over from, all off the hook
        for s in (-1, 1):
            for r in range(3):
                x, y = 2.35 * s, 1.75 - 1.15 * r
                box((x, y, 0.4), (0.9, 0.7, 0.8), "white", bevel=0.03)
                box((x, y, 0.85), (0.36, 0.34, 0.1), "tape_red", bevel=0.03)
                box((x, y - 0.02, 0.905), (0.15, 0.15, 0.012), "paper", bevel=0)
                box((x - 0.52 * s, y, 0.42), (0.06, 0.08, 0.34), "tape_red", bevel=0.02)
                cable((x - 0.2 * s, y, 0.86), (x - 0.52 * s, y, 0.58), sag=0.12, n=5, r=0.012, m="black")
        # a chair that is not needed any more, and its plant
        box((-2.3, -2.3, 0.25), (0.9, 0.7, 0.5), "cardboard", bevel=0.02)
        board("HUMAN\nTOUCH", (-2.3, -2.66, 0.26), 0.6, 0.3, "cardboard", "black", font="type", size=0.12, y_deep=0.01)
        sphere((-2.4, -2.25, 0.62), 0.18, "foliage", seg=8)
        box((-2.05, -2.3, 0.56), (0.22, 0.22, 0.2), "tape_red", bevel=0.02)
    # it is typing
    limb((0, -3.35, 4.8), (0, -3.35, 5.8), 0.07, "dark", seg=10, joint=False)
    speech(0, -3.35, 6.5, 2.5, 1.25, "white", deep=0.14)
    for k in range(3):
        with part(f"move_dot_{k}", (-0.6 + 0.6 * k, -3.5, 6.5)):
            cyl((-0.6 + 0.6 * k, -3.51, 6.5), 0.18, 0.06, "glow_cyan", axis="Y", seg=20, bevel=0)
    hazard_edge(8, -3.8)



def screen_star(x, z, r, m):
    """A star of five points on the back wall, flat on."""
    pts = [(x + (r if k % 2 == 0 else r * 0.42) * math.sin(math.pi * k / 5), z + (r if k % 2 == 0 else r * 0.42) * math.cos(math.pi * k / 5)) for k in range(10)]
    plate([pts[k] for k in (1, 3, 5, 7, 9)], 3.24, 3.27, m)
    for k in range(0, 10, 2):
        plate([pts[k - 1], pts[k], pts[k + 1]], 3.24, 3.27, m)


def demo_pod():
    """Demo agent pod: a robot shows a feature to a robot that claps, 2x2 cells (8 m)."""
    big_pod("DEMO AGENT POD", "glow_amber", "tape_red", one_out=True)
    poster("TONIGHT", "SOLD OUT\nEVERY\nNIGHT", "sticky", "black")
    # the screen over the hatches: what the audience thinks of it, before it is over
    box((0, 3.36, 3.35), (5.6, 0.06, 1.8), "black", bevel=0.02)
    with part("move_show", (0, 3.3, 3.75)):
        letters("THE CLIENT LOVES IT", (0, 3.3, 3.86), 0.44, "glow_white", font="tall", deep=0, wide=5.0)
        letters("(the client is an agent)", (0, 3.3, 2.7), 0.17, "glow_amber", font="type", deep=0)
    for k in range(5):
        with part(f"move_star_{k}", (-1.6 + 0.8 * k, 3.25, 3.25)):
            screen_star(-1.6 + 0.8 * k, 3.22, 0.27, "glow_amber")
    with on_floor(FLOOR):
        # the one that shows it, behind a small desk, with a bow tie
        def bow(x, y):
            for s in (-1, 1):
                cone((x, y - 0.14, 1.13), (x + 0.12 * s, y - 0.14, 1.13), 0.012, 0.055, "tape_red", seg=10)
        agent_desk(-1.75, 0.75, "red", wear=bow)
        # the stage, with the feature in the light
        cyl((1.2, 1.35, 0.14), 1.05, 0.28, "white", seg=40, bevel=0.02)
        cyl((1.2, 1.35, 0.2), 1.07, 0.05, "glow_amber", seg=40, bevel=0)
        cyl((1.2, 1.35, 0.55), 0.36, 0.55, "steel", seg=28, bevel=0.02)
        # the audience: one seat, one pair of hands
        x, y = 1.2, -1.35
        box((x, y, 0.42), (0.62, 0.6, 0.14), "tape_red", bevel=0.05)
        box((x, y - 0.33, 0.8), (0.62, 0.12, 0.76), "tape_red", bevel=0.05)
        for s in (-1, 1):
            box((x + 0.36 * s, y - 0.03, 0.36), (0.07, 0.56, 0.72), "wood", bevel=0.02)
        cyl((x, y + 0.02, 0.86), 0.17, 0.74, "white", seg=20, bevel=0.04)
        sphere((x, y + 0.04, 1.42), 0.2, "white", seg=18)
        box((x, y + 0.2, 1.43), (0.26, 0.06, 0.13), "black", bevel=0.02)
        for s in (-1, 1):
            box((x + 0.06 * s, y + 0.235, 1.44), (0.05, 0.01, 0.05), "glow_green", bevel=0)
        for s, who in ((-1, "a"), (1, "b")):
            with part(f"move_clap_{who}", (x + 0.2 * s, y + 0.05, 1.08)):
                limb((x + 0.2 * s, y + 0.05, 1.08), (x + 0.2 * s, y + 0.5, 1.12), 0.045, "steel", seg=10)
                box((x + 0.13 * s, y + 0.62, 1.14), (0.05, 0.26, 0.24), "yellow", bevel=0.02)
        board("THE AUDIENCE", (x, y - 0.41, 0.86), 0.56, 0.17, "paper", "black", font="type", size=0.075, y_deep=0.01)
        # the seats that were taken out, and what is left of the popcorn
        for k in range(4):
            box((-2.5 + 0.03 * k, -2.0, 0.12 + 0.2 * k), (0.8, 0.62, 0.17), "tape_red", bevel=0.05, rot=(0, 0, 0.12 * (-1) ** k))
        board("SURPLUS\nAUDIENCE", (-2.45, -2.36, 0.42), 0.6, 0.28, "cardboard", "black", font="type", size=0.1, y_deep=0.01)
    with part("move_feature", (1.2, 1.35, FLOOR + 0.83)):
        z = FLOOR + 1.12
        box((1.2, 1.35, z), (0.86, 0.66, 0.58), "cardboard", bevel=0.02)
        box((1.2, 1.35, z), (0.12, 0.68, 0.6), "tape_red", bevel=0.005)
        box((1.2, 1.35, z), (0.88, 0.12, 0.6), "tape_red", bevel=0.005)
    # two hands over the door, one for each second of attention
    y = -3.3
    limb((0, y, 4.8), (0, y, 5.6), 0.07, "dark", seg=10, joint=False)
    cyl((0, y, 6.35), 0.95, 0.16, "tape_red", axis="Y", seg=48, bevel=0.03)
    cyl((0, y - 0.09, 6.35), 0.82, 0.04, "white", axis="Y", seg=48, bevel=0)
    # the thumb, up
    box((0.08, y - 0.16, 6.2), (0.6, 0.12, 0.5), "yellow", bevel=0.05)
    for k in range(3):
        box((0.09, y - 0.225, 6.04 + 0.155 * k), (0.56, 0.01, 0.02), "dark", bevel=0)
    limb((-0.12, y - 0.16, 6.42), (-0.02, y - 0.16, 6.86), 0.1, "yellow", seg=14)
    box((-0.36, y - 0.16, 6.2), (0.24, 0.13, 0.58), "jacket_blue", bevel=0.02)
    hazard_edge(8, -3.8)


def research_pod():
    """Research agent pod: writes papers, reviews them and quotes itself, 2x2 cells (8 m). No belts."""
    big_pod("RESEARCH AGENT POD", "glow_cyan", "paint_blue", ins=False, shut=True)
    for (x, words) in ((-2.05, "PEER REVIEWED\nBY A PEER"), (2.05, "PLEASE CITE\nTHIS WALL")):
        box((x, -3.58, 1.02), (1.5, 0.04, 1.1), "dark", bevel=0.01)
        box((x, -3.605, 1.02), (1.4, 0.02, 1.0), "paper", bevel=0)
        letters(words, (x, -3.62, 1.02), 0.2, "black", font="serif", deep=0, wide=1.25)
    # the proof
    box((0, 3.36, 3.3), (6.2, 0.06, 1.9), "black", bevel=0.02)
    for k, (words, z) in enumerate((("LEMMA 1.  THIS PAPER IS RIGHT.", 3.9), ("PROOF.  SEE THIS PAPER.", 3.3), ("CITED BY 41,206 (ALL ME)", 2.7))):
        with part(f"move_proof_{k}", (0, 3.31, z)):
            letters(words, (0, 3.31, z), 0.38, ("glow_white", "glow_cyan", "glow_amber")[k], font="tech", deep=0, wide=5.8)
    with on_floor(FLOOR):
        def glasses(x, y):
            for s in (-1, 1):
                torus((x + 0.055 * s, y - 0.135, 1.345), 0.045, 0.008, "brass", axis="Y", seg=14, sides=5)
        agent_desk(0, -0.1, "cyan", wear=glasses)
        # the printer, and the works collected so far
        box((2.3, 1.0, 0.5), (1.2, 0.9, 1.0), "white", bevel=0.05)
        box((2.3, 0.54, 0.72), (0.7, 0.03, 0.08), "black", bevel=0)
        with part("move_paper", (2.3, 0.7, 0.72)):
            box((2.3, 0.7, 0.72), (0.56, 0.44, 0.008), "paper", bevel=0)
            for k in range(4):
                box((2.3, 0.56 + 0.09 * k, 0.726), (0.44, 0.02, 0.002), "black", bevel=0)
        for c in range(3):
            for r in range((9, 16, 23)[c]):
                box((1.55 + 0.72 * c + 0.02 * math.sin(r * 2.1), -1.35, 0.03 + 0.05 * r), (0.5, 0.66, 0.044), ("paper", "white", "paper", "stucco_blue")[(r + c) % 4], bevel=0, rot=(0, 0, 0.09 * math.sin(r * 1.7 + c)))
        board("VOL. 1 TO 900", (2.27, -1.72, 0.2), 0.9, 0.16, "paint_blue", "white", size=0.1, y_deep=0.02)
        # flasks nobody has to wash any more, in a box
        box((-2.4, -1.5, 0.3), (1.1, 0.8, 0.6), "cardboard", bevel=0.02)
        for k in range(3):
            flask(-2.7 + 0.3 * k, -1.5, 0.52, ("glow_green", "pink", "jacket_blue")[k], 1.1)
        board("HANDS NEEDED:\nNONE", (-2.4, -1.92, 0.3), 0.8, 0.28, "cardboard", "black", font="type", size=0.1, y_deep=0.01)
        # the only chair in the reading room has a server on it
        box((-2.3, 1.3, 0.42), (0.7, 0.7, 0.12), "leather", bevel=0.05)
        box((-2.3, 1.62, 0.8), (0.7, 0.12, 0.7), "leather", bevel=0.05)
        cyl((-2.3, 1.3, 0.18), 0.05, 0.36, "steel", seg=10, bevel=0)
        cyl((-2.3, 1.3, 0.03), 0.3, 0.05, "steel", seg=20, bevel=0.01)
        box((-2.3, 1.22, 0.76), (0.5, 0.5, 0.54), "black", bevel=0.03)
        for r in range(4):
            box((-2.3, 0.965, 0.58 + 0.12 * r), (0.36, 0.01, 0.03), "glow_cyan", bevel=0)
    # the atom of the lab, with a chip where its core was
    y = -3.35
    cyl((0, y, 5.45), 0.09, 1.1, "steel", seg=14, bevel=0)
    c = Vector((0, y, 6.55))
    box(c, (0.5, 0.2, 0.5), "black", bevel=0.03)
    letters("AI", (0, y - 0.12, 6.55), 0.3, "glow_cyan", font="tech", deep=0)
    for s in (-1, 1):
        for k in range(3):
            box((0.29 * s, y, 6.4 + 0.15 * k), (0.1, 0.05, 0.04), "brass", bevel=0)
            box((-0.15 + 0.15 * k, y, 6.55 + 0.29 * s), (0.04, 0.05, 0.1), "brass", bevel=0)
    for k in range(3):
        with part(f"move_orbit_{k}", c):
            tilt = Matrix.Rotation(k * math.tau / 6 + 0.26, 4, "Y") @ Matrix.Rotation(math.pi / 2 - 0.5, 4, "X")
            ring = torus(c, 0.9, 0.03, "white", seg=40, sides=6)
            ring.rotation_euler = tilt.to_euler()
            sphere(c + tilt @ Vector((0.9 * math.cos(k * 2.0), 0.9 * math.sin(k * 2.0), 0)), 0.1, "glow_cyan", seg=12)
    hazard_edge(8, -3.8)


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


def item_planned_story():
    """A planned story: the designed one, on the blueprint a senior drew for it."""
    box((0, 0, 0.03), (0.78, 0.78, 0.03), "paint_blue", bevel=0.005)
    for x in (-0.36, 0.36):
        cyl((x, 0, 0.055), 0.045, 0.78, "paint_blue", axis="Y", seg=12, bevel=0)
    for k in range(4):
        box((0, -0.3 + 0.2 * k, 0.047), (0.6, 0.012, 0.004), "white", bevel=0)
        box((-0.24 + 0.16 * k, 0, 0.047), (0.012, 0.7, 0.004), "white", bevel=0)
    small_phone(0, 0.1, 0.05)
    for (x, m) in ((-0.2, "case_green"), (0.0, "case_green"), (0.2, "sticky")):
        limb((x, -0.2, 0.05), (x, -0.2, 0.26), 0.01, "steel", seg=6, joint=False)
        box((x + 0.05, -0.2, 0.22), (0.1, 0.012, 0.07), m, bevel=0)


def item_accepted_feature(item_feature):
    """An accepted feature: the same carton, and the client's green tick on top."""
    item_feature()
    for y in (-0.02,):
        box((0, y, 0.57), (0.44, 0.34, 0.05), "white", bevel=0.01)
        limb((-0.17, y, 0.78), (-0.05, y, 0.65), 0.045, "case_green", seg=10)
        limb((-0.05, y, 0.65), (0.2, y, 0.95), 0.045, "case_green", seg=10)
        sphere((-0.17, y, 0.78), 0.045, "case_green", seg=10)


def item_ticket():
    """A support ticket: torn off, and urgent, like the others."""
    box((0, 0, 0.04), (0.6, 0.3, 0.06), "dark", bevel=0.015)
    lean = -0.18
    box((0, 0, 0.33), (0.78, 0.03, 0.5), "pink", bevel=0, rot=(lean, 0, 0))
    for s in (-1, 1):
        for k in range(5):
            z = -0.2 + 0.1 * k
            limb((0.39 * s, -0.02 - z * math.sin(lean), 0.33 + z), (0.39 * s, 0.02 - z * math.sin(lean), 0.33 + z), 0.022, "dark", seg=8, joint=False)
    with placed(0, -0.02, 0.33):
        o = letters("HELP!", (0, 0, 0), 0.23, "white", font="tall", deep=0)
        o.rotation_euler = (math.pi / 2 + lean, 0, 0)
