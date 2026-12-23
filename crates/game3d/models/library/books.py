"""A bookshop in Runway Row: a tall Victorian house of dark brick, and three tenants for its ground floor.

`row_books` has two stone oriels under crow-stepped gables. `_people` is DOG-EARED BOOKS, crammed to the ceiling, with a
cat; `_closing` is its last chapter; `_ai` is TL;DR, where every book is one line long. The cat stays through all three.
`book_row`, `book_pile`, `cat`, `armchair` and `cart` are worth using elsewhere.
"""
import math
import random

import bpy
import bmesh

from library import kit
from shapes import Ctx, box, cyl, limb, part, sphere, torus

FLAT = {
    "books_slate": ((0.17, 0.19, 0.23), 0.0, 0.55),
    "books_paint": ((0.09, 0.14, 0.27), 0.0, 0.32),
    "books_cream": ((0.93, 0.87, 0.73), 0.0, 0.65),
    "books_rust": ((0.76, 0.36, 0.11), 0.0, 0.7),
}
W, D = 8.0, 18.0
TOP = 14.0
SPINES = ("tape_red", "books_paint", "books_paint", "paint_green", "paint_green", "leather", "leather", "books_cream", "books_cream", "books_rust")


# ---------------------------------------------------------------- shapes

def mesh(verts, faces, m):
    me = bpy.data.meshes.new("books")
    me.from_pydata(verts, [], faces)
    o = bpy.data.objects.new("books", me)
    o.location.z = Ctx.lift
    Ctx.collection.objects.link(o)
    if Ctx.part:
        o["part"] = Ctx.part
    me.materials.append(Ctx.material(m))
    return o


def prism(low, high, z0, z1, m):
    """A solid between two outlines (lists of (x, y), counter-clockwise from above), one at z0 and one at z1."""
    n = len(low)
    faces = [tuple(reversed(range(n))), tuple(range(n, 2 * n))]
    faces += [(k, (k + 1) % n, n + (k + 1) % n, n + k) for k in range(n)]
    o = mesh([(*p, z0) for p in low] + [(*p, z1) for p in high], faces, m)
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(o.data)
    bm.free()
    return o


# ---------------------------------------------------------------- the house

def sash(x, z, w, h, y=0.0, deep=0.17, trim=True, blind=None, sill=True):
    """A tall sash window: the upper half stands in front of the lower one, one upright bar in each."""
    f = 0.065
    box((x, y + deep + 0.05, z + h / 2), (w, 0.02, h), "window", bevel=0)
    for s in (-1, 1):
        box((x + s * (w / 2 - f / 2), y + deep, z + h / 2), (f, 0.13, h), "white", bevel=0)
    for zz, t in ((z + 0.05, 0.1), (z + h - 0.035, 0.07)):
        box((x, y + deep, zz), (w - 2 * f, 0.12, t), "white", bevel=0)
    box((x, y + deep - 0.02, z + h * 0.52), (w - 2 * f, 0.07, 0.06), "white", bevel=0)
    box((x, y + deep + 0.01, z + h / 2), (0.032, 0.05, h - 0.15), "white", bevel=0)
    if blind:
        box((x, y + deep + 0.032, z + h * (1 - blind / 2)), (w - 0.12, 0.012, h * blind), "books_cream", bevel=0)
    if sill:
        box((x, y - 0.02, z - 0.06), (w + 0.26, 0.32, 0.12), "stone", bevel=0)
    if trim:  # a flat arch of stone with a keystone, on a surround
        for s in (-1, 1):
            box((x + s * (w / 2 + 0.07), y - 0.01, z + h / 2), (0.14, 0.09, h), "stone", bevel=0)
        box((x, y - 0.015, z + h + 0.13), (w + 0.5, 0.12, 0.26), "stone", bevel=0)
        box((x, y - 0.05, z + h + 0.16), (0.2, 0.16, 0.36), "stone", bevel=0.012)
        box((x, y - 0.06, z + h + 0.3), (w + 0.62, 0.2, 0.07), "stone", bevel=0)


def oriel(x, storeys, z0, half=1.75, flat=1.05, out=0.82):
    """A canted bay of stone that hangs on the wall. storeys: (bottom, top) of the windows in each; z0: its underside."""
    def ring(grow=0.0, scale=1.0):
        b, f, o = half * scale + grow, flat * scale + grow * 0.6, out * scale + grow
        return [(x - b, 0.08), (x - f, -o), (x + f, -o), (x + b, 0.08)]

    def slab(a, b, grow, m="stone"):
        prism(ring(grow), ring(grow), a, b, m)

    slant = math.hypot(half - flat, out)
    angle = math.atan2(out, half - flat)
    faces = ((x, -out, 0, 2 * flat), (x - (half + flat) / 2, -out / 2, -angle, slant), (x + (half + flat) / 2, -out / 2, angle, slant))
    # the corbel it rests on
    z = z0
    for scale, grown, h in ((0.3, 0.55, 0.22), (0.62, 0.85, 0.22), (0.9, 1.0, 0.16)):
        prism(ring(0, scale), ring(0, grown), z, z + h, "stone")
        z += h
    for lo, hi in storeys:
        slab(z, lo - 0.1, 0)
        slab(z, z + 0.1, 0.06)
        slab(lo - 0.1, lo, 0.08)
        for fx, fy, turn, w in faces:
            with kit.placed(fx, fy, 0, turn):
                zz, ph = (z + 0.1 + lo - 0.1) / 2, lo - z - 0.36
                if ph > 0.15:  # a painted panel under each window
                    box((0, -0.004, zz), (w - 0.34, 0.05, ph), "books_paint", bevel=0.012)
                for s in (-1, 1):
                    box((s * (w / 2 - 0.05), 0.05, (lo + hi) / 2), (0.15, 0.16, hi - lo), "stone", bevel=0)
                if w > 1.5:
                    box((0, 0.05, (lo + hi) / 2), (0.14, 0.14, hi - lo), "stone", bevel=0)
                    for s in (-1, 1):
                        sash(s * (w / 4 - 0.01), lo, w / 2 - 0.2, hi - lo, 0, 0.09, trim=False, sill=False)
                else:
                    sash(0, lo, w - 0.22, hi - lo, 0, 0.09, trim=False, sill=False, blind=0.35 if fx < x and lo > 8 else None)
        slab(hi, hi + 0.2, 0)
        z = hi + 0.2
    slab(z, z + 0.1, 0.09)
    slab(z + 0.1, z + 0.2, 0.18)
    prism(ring(0.08), ring(0, 0.45), z + 0.2, z + 0.62, "books_slate")
    prism(ring(0, 0.47), ring(0, 0.47), z + 0.6, z + 0.67, "stone")


def slates(x0, x1, y0, z0, y1, z1, n=17):
    """A slope of slates rising from (y0, z0) to (y1, z1), in courses that overlap."""
    run, rise = y1 - y0, z1 - z0
    tilt = math.atan2(rise, run)
    long = math.hypot(run, rise) / n
    for k in range(n):
        t = (k + 0.5) / n
        box(((x0 + x1) / 2, y0 + run * t, z0 + rise * t), (x1 - x0, long * 1.12, 0.045), "books_slate", bevel=0, rot=(tilt - 0.09, 0, 0))


def gable_roof(x, half, y0, y1, z0, z1, n=12):
    """A small roof whose ridge runs back from the street."""
    tilt, long = math.atan2(z1 - z0, half), math.hypot(half, z1 - z0) / n
    for s in (-1, 1):
        for k in range(n):
            t = (k + 0.5) / n
            box((x + s * half * (1 - t), (y0 + y1) / 2, z0 + (z1 - z0) * t), (long * 1.12, y1 - y0, 0.045), "books_slate", bevel=0,
                rot=(0, s * (tilt - 0.09), 0))
    box((x, (y0 + y1) / 2, z1 + 0.03), (0.2, y1 - y0, 0.1), "dark", bevel=0)


def stepped_gable(x, z):
    """A brick gable that climbs in steps, each with a stone cap, round the attic's window."""
    steps = ((2.9, 0.9), (2.35, 0.75), (1.75, 0.8), (1.15, 0.75), (0.6, 0.7))
    hole = (x - 0.55, x + 0.55, z + 0.7, z + 2.3)
    for k, (hw, h) in enumerate(steps):
        kit.wall(x - hw, x + hw, z, z + h, "brick_dark", [hole], thick=0.36)
        inner = steps[k + 1][0] if k + 1 < len(steps) else 0
        for s in (-1, 1) if inner else (0,):
            w = hw - inner + 0.09 if inner else 2 * hw + 0.16
            box((x + s * (hw + 0.07 - w / 2) if s else x, 0.18, z + h + 0.05), (w, 0.52, 0.1), "stone", bevel=0.012)
        z += h
    sash(x, hole[2], 1.1, 1.6)
    box((x, -0.02, hole[3] + 0.9), (0.95, 0.1, 0.46), "stone", bevel=0.015)
    box((x, 0.18, z + 0.22), (0.42, 0.42, 0.26), "stone", bevel=0.02)
    sphere((x, 0.18, z + 0.52), 0.2, "stone", seg=10)


def chimney(x, y, z, h, pots=3):
    box((x, y, z + h / 2), (0.75, 1.9, h), "brick_dark", bevel=0)
    for zz, g in ((h - 0.45, 0.08), (h - 0.08, 0.16)):
        box((x, y, z + zz), (0.75 + g, 1.9 + g, 0.14), "stone", bevel=0.01)
    for k in range(pots):
        cyl((x, y + (k - (pots - 1) / 2) * 0.55, z + h + 0.3), 0.15, 0.65, "stucco_rose", r2=0.12, seg=10, bevel=0)


def house():
    middle = [(x, z, 1.0, h) for z, h in ((5.65, 2.15), (8.95, 2.0), (12.0, 1.35)) for x in (-1.25, 1.25)]
    upper = [(s * 4.7 + d, 12.0, 0.95, 1.35) for s in (-1, 1) for d in (-0.72, 0.72)]
    windows = middle + upper
    kit.wall(-W, W, 4.6, TOP, "brick_dark", [(x - w / 2, x + w / 2, z, z + h) for x, z, w, h in windows])
    for k, (x, z, w, h) in enumerate(windows):
        sash(x, z, w, h, blind={1: 0.5, 2: 0.3, 7: 0.6}.get(k))
    for s in (-1, 1):
        oriel(s * 4.7, ((5.75, 7.85), (8.95, 10.95)), 4.72)
    # flowers on the first floor
    for x in (-1.25, 1.25):
        box((x, -0.16, 5.77), (0.95, 0.2, 0.2), "dark", bevel=0.01)
        for k in range(6):
            sphere((x - 0.4 + k * 0.16, -0.16, 5.9), 0.12, "foliage", scale=(1, 0.9, 0.8 + 0.3 * (k % 2)), seg=5)
        for k in range(7):
            box((x - 0.39 + k * 0.13, -0.25 + 0.04 * (k % 3), 5.97 + 0.03 * (k * 2 % 3)), (0.06, 0.06, 0.05), "books_cream", bevel=0, rot=(0.6, 0.5, k))
    # bands of stone tie it together, corner stones hold the ends
    for z, h, y in ((8.2, 0.24, -0.03), (8.56, 0.09, -0.012), (11.3, 0.24, -0.03), (11.66, 0.09, -0.012), (6.9, 0.09, -0.012), (10.1, 0.09, -0.012)):
        for a, b in ((-W, -6.35), (-3.05, 3.05), (6.35, W)):
            cuts = [(a, b)] if z in (8.2, 8.56, 11.3, 11.66) or abs(a) > 4 else [(a, -1.9), (-0.6, 0.6), (1.9, b)]
            for p, q in cuts:
                box(((p + q) / 2, y + 0.05, z), (q - p, 0.16, h), "stone", bevel=0)
    for s in (-1, 1):
        for k in range(17):
            w = 0.62 if k % 2 else 0.4
            box((s * (W - w / 2), 0.03, 4.98 + k * 0.53), (w, 0.14 if k % 2 else 0.13, 0.42), "stone", bevel=0)
    # the piers either side of the shop, their brackets, and the stone beam over it
    for s in (-1, 1):
        box((s * 7.5, 0.17, 2.1), (0.96, 0.4, 4.2), "brick_dark", bevel=0)
        box((s * 7.5, 0.15, 0.35), (1.0, 0.5, 0.7), "stone", bevel=0.02)
        for z in (1.6, 2.6):
            box((s * 7.5, 0.16, z), (0.99, 0.44, 0.14), "stone", bevel=0.01)
        box((s * 7.5, 0.13, 3.42), (1.0, 0.52, 0.16), "stone", bevel=0.015)
        box((s * 7.5, 0.05, 3.84), (0.6, 0.5, 0.68), "stone", bevel=0.03)
        box((s * 7.5, -0.21, 3.98), (0.44, 0.12, 0.3), "stone", bevel=0.03)
        kit.solid(s * 7, s * 8, -0.1, 0.4, 4)
    box((0, 0.1, 4.4), (16, 0.62, 0.42), "stone", bevel=0.015)
    box((0, 0.04, 4.65), (16, 0.72, 0.1), "stone", bevel=0.015)
    kit.plain_sides(-W, W, 0.35, D, TOP, "brick_dark")
    box((0, D / 2, 4.3), (15.4, D - 0.9, 0.2), "dark", bevel=0)
    box((0, 3.6, 2.1), (15.4, 0.1, 4.2), "dark", bevel=0)
    kit.cornice(-7.8, 7.8, TOP - 0.42, "stone", out=0.36, h=0.42)
    # the roof: slates between two stepped gables, a dormer in the middle, a chimney on each side wall
    high = TOP + 3.7
    slates(-7.95, 7.95, 0.35, TOP + 0.05, 3.3, high)
    for s in (-1, 1):
        kit.gable(s * (W - 0.15), 0.3, 3.35, TOP, high + 0.02, "brick_dark", thick=0.28)
        stepped_gable(s * 4.7, TOP)
        gable_roof(s * 4.7, 2.7, 0.3, 3.3, TOP + 0.1, TOP + 3.45)
        chimney(s * 7.5, 3.4, TOP + 1.5, 4.0)
        box((s * 7.8, 0.17, TOP + 0.25), (0.36, 0.34, 0.5), "stone", bevel=0.01)
    kit.letters("1887", (-4.7, -0.075, TOP + 3.2), 0.36, "books_paint", "serif", deep=0.005)
    kit.letters("A - Z", (4.7, -0.075, TOP + 3.2), 0.36, "books_paint", "serif", deep=0.005)
    for k in range(9):  # a balustrade before the dormer
        box((-1.44 + k * 0.36, 0.17, TOP + 0.32), (0.13, 0.13, 0.5), "stone", bevel=0)
    box((0, 0.17, TOP + 0.04), (3.6, 0.3, 0.1), "stone", bevel=0)
    box((0, 0.17, TOP + 0.62), (3.6, 0.3, 0.11), "stone", bevel=0.01)
    box((0, 1.95, TOP + 1.65), (1.5, 1.9, 1.7), "books_slate", bevel=0)
    sash(0, TOP + 0.95, 1.1, 1.4, 0.9, 0.05, trim=False)
    for s in (-1, 1):
        box((s * 0.66, 0.97, TOP + 1.6), (0.18, 0.12, 1.6), "white", bevel=0)
    gable_roof(0, 0.95, 0.8, 3.0, TOP + 2.45, TOP + 3.25, n=3)
    prism([(-0.8, 0.86), (0.8, 0.86), (0.8, 0.95), (-0.8, 0.95)], [(-0.02, 0.86), (0.02, 0.86), (0.02, 0.95), (-0.02, 0.95)], TOP + 2.42, TOP + 3.12, "white")
    kit.plain_sides(-W, W, 3.3, D, high, "brick_dark", z0=TOP)
    kit.flat_roof(-W, W, 3.2, D, high, edge="brick_dark", high=0.25)
    # rain pipes with their hoppers
    for x in (-2.6, 2.6):
        box((x, -0.12, 13.2), (0.3, 0.2, 0.3), "dark", bevel=0.02)
        limb((x, -0.12, 4.7), (x, -0.12, 13.1), 0.05, "dark", seg=8, joint=False)
        for z in (6.2, 9.5, 12.4):
            box((x, -0.08, z), (0.18, 0.18, 0.05), "dark", bevel=0)
    kit.solid(-8, 8, 0.0, D, 4)


# ---------------------------------------------------------------- books, and those who like them

def book_row(x0, x1, y, z, high=0.3, seed=1, full=1.0, thick=(0.045, 0.105), tops=True):
    """Books upright on a shelf, spines to the street at y. Only what can be seen of them (2 to 6 triangles each).
    full: how much of the shelf is taken; books keep together in clumps."""
    rnd = random.Random(seed)
    quads = {}
    x, gone = x0, False
    while x < x1 - 0.03:
        if full < 1 and rnd.random() < 0.13:
            gone = rnd.random() > full
        w = min(rnd.uniform(*thick), x1 - x)
        if not gone:
            h, m = high * rnd.uniform(0.66, 1.0), rnd.choice(SPINES)
            yy = y + rnd.uniform(0, 0.025)
            a, b = x + 0.002, x + w - 0.002
            v = quads.setdefault(m, [])
            v.append([(a, yy, z), (b, yy, z), (b, yy, z + h), (a, yy, z + h)])
            if tops:
                v.append([(a, yy, z + h), (b, yy, z + h), (b, y + 0.2, z + h), (a, y + 0.2, z + h)])
            if w > 0.068 and m != "books_cream" and rnd.random() < 0.6:  # a label on the spine
                s = z + h * rnd.choice((0.6, 0.74, 0.2))
                quads.setdefault("books_cream", []).append([(a + 0.006, yy - 0.004, s), (b - 0.006, yy - 0.004, s), (b - 0.006, yy - 0.004, s + h * 0.13), (a + 0.006, yy - 0.004, s + h * 0.13)])
        x += w
    for m, qs in quads.items():
        mesh([p for q in qs for p in q], [tuple(range(4 * k, 4 * k + 4)) for k in range(len(qs))], m)


def book_pile(x, y, z, n, seed=1, size=0.26):
    """Books lying on each other, some with their pages towards the street. Returns the height of the top."""
    rnd = random.Random(seed)
    for k in range(n):
        t, w, d = rnd.uniform(0.03, 0.065), size * rnd.uniform(0.85, 1.1), size * rnd.uniform(0.6, 0.75)
        with kit.placed(x, y, z, rnd.uniform(-0.3, 0.3)):
            box((0, 0, t / 2), (w, d, t - 0.003), rnd.choice(SPINES), bevel=0)
            if rnd.random() < 0.45:
                q = -d / 2 - 0.003
                mesh([(-w / 2 + 0.01, q, 0.007), (w / 2 - 0.01, q, 0.007), (w / 2 - 0.01, q, t - 0.01), (-w / 2 + 0.01, q, t - 0.01)], [(0, 1, 2, 3)], "books_cream")
        z += t
    return z


def show_book(title, x, y, z, m, ink="books_cream", w=0.46, h=0.66):
    """A book stood up in the window with its cover to the street."""
    with kit.placed(x, y, z, 0):
        box((0, 0, h / 2), (w, 0.05, h), m, bevel=0.006)
        box((0.008, 0.002, h / 2), (w - 0.002, 0.038, h - 0.03), "books_cream", bevel=0)
        for zz in (0.05, h - 0.05):
            box((0, -0.027, zz), (w - 0.08, 0.006, 0.012), ink, bevel=0)
        kit.letters(title, (0, -0.031, h / 2), 0.13, ink, "narrow", deep=0.002, wide=w - 0.08)


def cat(x, y, z, m="books_rust"):
    """A cat asleep, curled up, its head to the left; 0.5 m across."""
    sphere((x + 0.04, y, z + 0.1), 0.2, m, scale=(1.15, 0.8, 0.56), seg=12)
    sphere((x + 0.14, y - 0.02, z + 0.11), 0.14, m, scale=(1, 1, 0.85), seg=10)
    sphere((x - 0.17, y - 0.08, z + 0.09), 0.088, m, scale=(1, 0.95, 0.85), seg=10)
    sphere((x - 0.19, y - 0.155, z + 0.07), 0.035, "books_cream", scale=(1.1, 0.8, 0.8), seg=6)
    for s in (-1, 1):
        cyl((x - 0.17 + s * 0.05, y - 0.075, z + 0.175), 0.032, 0.06, m, r2=0.003, seg=5, bevel=0)
        box((x - 0.185 + s * 0.035, y - 0.158, z + 0.098), (0.03, 0.006, 0.005), "black", bevel=0)
    pts = [(0.24, 0.02), (0.22, -0.11), (0.12, -0.18), (0.0, -0.195), (-0.09, -0.18)]
    for a, b in zip(pts, pts[1:]):
        limb((x + a[0], y + a[1], z + 0.04), (x + b[0], y + b[1], z + 0.04), 0.034, m, seg=6)
    for k in range(3):
        torus((x + 0.02 + k * 0.08, y, z + 0.1), 0.112 - 0.004 * k, 0.008, "leather", axis="X", seg=12, sides=3)


def armchair(x, y, turn=0.0, m="leather"):
    """A deep old reading chair, 0.85 m wide; it looks to -Y before it is turned."""
    with kit.placed(x, y, 0, turn):
        box((0, 0, 0.27), (0.8, 0.75, 0.24), m, bevel=0.04)
        box((0, -0.05, 0.44), (0.52, 0.62, 0.14), m, bevel=0.05)
        box((0, 0.32, 0.72), (0.66, 0.18, 0.8), m, bevel=0.07, rot=(-0.14, 0, 0))
        for s in (-1, 1):
            box((s * 0.35, -0.02, 0.46), (0.16, 0.74, 0.36), m, bevel=0.06)
            for yy in (-0.3, 0.3):
                cyl((s * 0.33, yy, 0.075), 0.025, 0.15, "wood", seg=6, bevel=0)


def reading_lamp(x, y, h=1.65):
    cyl((x, y, 0.06), 0.14, 0.03, "brass", seg=14, bevel=0)
    limb((x, y, 0.06), (x, y, h), 0.014, "brass", seg=6, joint=False)
    cyl((x, y, h), 0.2, 0.24, "books_cream", r2=0.12, seg=14, bevel=0)
    cyl((x, y, h - 0.123), 0.17, 0.01, "glow_lamp", seg=14, bevel=0)


def pendant(x, y, z, top):
    limb((x, y, z), (x, y, top), 0.008, "black", seg=4, joint=False)
    cyl((x, y, z), 0.2, 0.16, "books_paint", r2=0.05, seg=14, bevel=0)
    sphere((x, y, z - 0.08), 0.07, "glow_lamp", seg=8)


def bookcases(x0, x1, y, n, full=1.0, h=3.0, seed=10, rows=7):
    """A wall of shelves from x0 to x1 in n cases, filled as far as `full` says."""
    w = (x1 - x0) / n
    for i in range(n):
        x = x0 + (i + 0.5) * w
        zs = kit.shelves(x, y, w, h, rows, d=0.26, back="planks")
        for j, z in enumerate(zs[:-1]):
            book_row(x - w / 2 + 0.05, x + w / 2 - 0.05, y - 0.11, z, 0.36, seed + 31 * i + j, full, tops=0.6 < z < 1.4)
    box(((x0 + x1) / 2, y - 0.02, h + 0.04), (x1 - x0 + 0.08, 0.34, 0.09), "wood", bevel=0.01)


def cart(x, y, words, seed=3, w=1.3):
    """A barrow of cheap books on wheels, for the pavement."""
    for s in (-1, 1):
        for sy in (-0.18, 0.18):
            limb((x + s * (w / 2 - 0.06), y + sy, 0.12), (x + s * (w / 2 - 0.06), y + sy, 1.1), 0.02, "wood", seg=5, joint=False)
            cyl((x + s * (w / 2 - 0.06), y + sy, 0.07), 0.07, 0.035, "black", axis="X", seg=10, bevel=0)
    for k, z in enumerate((0.3, 0.74)):
        box((x, y, z), (w, 0.46, 0.03), "wood", bevel=0)
        box((x, y - 0.22, z + 0.045), (w, 0.02, 0.06), "wood", bevel=0)
        book_row(x - w / 2 + 0.07, x + w / 2 - 0.07, y - 0.17, z + 0.016, 0.3, seed + k)
        box((x, y + 0.13, z + 0.12), (w - 0.1, 0.18, 0.2), "leather", bevel=0)
    kit.board(words, (x, y - 0.02, 1.29), w, 0.44, "books_cream", "books_paint", "tall")
    kit.solid(x - w / 2, x + w / 2, y - 0.25, y + 0.25, 1.4)


def crate_of_books(x, y, z, s=0.55, seed=5, turn=0.0, words=None):
    """An open cardboard box, full."""
    with kit.placed(x, y, z, turn):
        h = s * 0.7
        for a in (-1, 1):
            box((a * s / 2, 0, h / 2), (0.012, s * 0.8, h), "cardboard", bevel=0)
            box((0, a * s * 0.4, h / 2), (s, 0.012, h), "cardboard", bevel=0)
            box((a * (s / 2 + 0.07), 0, h - 0.04), (0.18, s * 0.78, 0.01), "cardboard", bevel=0, rot=(0, a * 0.7, 0))
        box((0, 0, h * 0.4), (s - 0.03, s * 0.78, h * 0.7), "leather", bevel=0)
        for k in (-1, 1):
            book_row(-s / 2 + 0.03, s / 2 - 0.03, k * s * 0.2 - 0.1, h * 0.75, h * 0.45, seed + k)
        if words:
            kit.letters(words, (0, -s * 0.4 - 0.009, h * 0.5), 0.13, "black", "type", deep=0.002, wide=s - 0.06)


# ---------------------------------------------------------------- the tenants

def thrift():
    """Last thing in a tenant: single panes instead of glass blocks (clearer, and half the price), no backs on
    what stands behind the window (nobody gets in), no bevels too fine to see, no more corners on letters than needed."""
    bpy.context.view_layer.update()
    for o in list(Ctx.collection.objects):
        if o.type == "FONT":
            o.data.resolution_u = 1
            if o.data.extrude:  # raised letters: nobody sees their backs either
                bpy.context.view_layer.update()
                flat = bpy.data.objects.new("txt", bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())))
                flat.matrix_world = o.matrix_world
                bm = bmesh.new()
                bm.from_mesh(flat.data)
                bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.normal.z < -0.5], context="FACES")
                bm.to_mesh(flat.data)
                bm.free()
                Ctx.collection.objects.link(flat)
                bpy.data.objects.remove(o)
            continue
        inside = o.matrix_world.translation.y > 0.2 and "part" not in o
        for mod in list(o.modifiers):
            if mod.width < (0.03 if inside else 0.0101):
                o.modifiers.remove(mod)
        glass = o.data.materials[0].name == "glass"
        if not (inside or glass):
            continue
        turn = o.matrix_world.to_3x3().inverted().transposed()
        bm = bmesh.new()
        bm.from_mesh(o.data)
        gone = []
        for f in bm.faces:
            n = (turn @ f.normal).normalized()
            z = (o.matrix_world @ f.calc_center_median()).z
            if n.y > (-0.5 if glass else 0.35) or (n.z < -0.7 and z < 1.3):
                gone.append(f)
        bmesh.ops.delete(bm, geom=gone, context="FACES")
        bm.to_mesh(o.data)
        bm.free()


def side_cases(full=1.0, seed=400):
    """Shelves on the two side walls, seen when one looks in at an angle."""
    for s in (-1, 1):
        with kit.placed(s * 6.8, 1.75, 0, -s * math.pi / 2):
            bookcases(-1.0, 1.0, 0, 1, full, seed=seed + s)


DOOR = 2.3


def old_front(lit=True):
    """The shop front of DOG-EARED BOOKS: ink-blue joinery with gilt letters."""
    kit.shopfront(-7, 7, door=DOOR, frame="books_paint", riser="books_paint", y=0.12, h=3.25, transom=2.55)
    for a, b, n in ((-6.92, DOOR - 0.58, 5), (DOOR + 0.58, 6.92, 2)):  # panels in the riser
        w = (b - a) / n
        for k in range(n):
            box((a + (k + 0.5) * w, 0.045, 0.26), (w - 0.24, 0.03, 0.28), "books_paint", bevel=0.01)
    kit.fascia("DOG-EARED BOOKS", -7, 7, 3.3, "books_paint", "brass", font="serif", h=0.78, size=0.66, trim="brass")
    for s in (-1, 1):  # a page with its corner turned down, at either end
        x, z, y = s * 5.7, 3.69, -0.165
        a, b, c = 0.19, 0.25, 0.14
        prism_xz([(x - a, z - b), (x + a, z - b), (x + a, z + b - c), (x + a - c, z + b), (x - a, z + b)], y, 0.02, "books_cream")
        prism_xz([(x + a - c, z + b), (x + a - c, z + b - c), (x + a, z + b - c)], y - 0.016, 0.012, "books_rust")
        for k in range(3):
            box((x - 0.02, y - 0.012, z + 0.03 - k * 0.09), (0.22, 0.006, 0.022), "books_paint", bevel=0)
    for x in (-4.6, -1.6, 1.6, 4.6) if lit else ():  # brass lamps over the name
        limb((x, -0.1, 4.02), (x, -0.55, 4.08), 0.014, "brass", seg=6, joint=False)
        cyl((x, -0.58, 4.03), 0.1, 0.1, "brass", r2=0.04, seg=10, bevel=0)
        cyl((x, -0.58, 3.975), 0.075, 0.01, "glow_lamp", seg=10, bevel=0)


def prism_xz(points, y, deep, m):
    """A flat shape that faces the street: (x, z) corners, counter-clockwise from the street."""
    n = len(points)
    v = [(x, y, z) for x, z in points] + [(x, y + deep, z) for x, z in points]
    mesh(v, [tuple(range(n)), *(((k + 1) % n, k, n + k, n + (k + 1) % n) for k in range(n))], m)


def window_bed(x0, x1, z=0.55):
    box(((x0 + x1) / 2, 0.5, z / 2 + 0.03), (x1 - x0, 0.58, z - 0.06), "wood", bevel=0)


def people():
    kit.shop_room(-7, 7, floor="planks", walls="books_cream", rows=1)
    old_front()
    bookcases(-6.6, 6.6, 3.02, 6)
    side_cases()
    # the window: what the staff recommend, and who runs the place
    window_bed(-6.9, 1.6)
    for k, (title, m) in enumerate((("THE LONG\nRUSSIAN\nONE", "tape_red"), ("THE ONE\nWITH THE\nWHALE", "books_paint"), ("THE\nBUTLER\nDID IT", "books_rust"),
                                    ("HE IS RUDE\nBUT\nRICH", "paint_green"))):
        x = (-6.5, -5.72, -4.82, -3.95)[k]
        z = book_pile(x, 0.42, 0.55, 3 + k % 2, 40 + k, 0.4)
        show_book(title, x, 0.42, z, m)
        book_pile(x + 0.42, 0.5, 0.55, 5 + 2 * (k % 3), 50 + k)
    box((-0.9, 0.45, 0.6), (0.78, 0.5, 0.09), "books_cream", bevel=0.035)
    cat(-0.9, 0.45, 0.64)
    kit.poster("THE MANAGER", -0.9, 1.1, 0.8, 0.2, "paper", "black", y=0.1, font="narrow", size=0.14)
    book_pile(-2.85, 0.45, 0.55, 9, 61)
    book_pile(-2.2, 0.5, 0.55, 14, 62)
    book_row(-0.3, 1.5, 0.35, 0.55, 0.34, 63)
    book_pile(1.2, 0.45, 0.88, 3, 64)
    # tables of books, a ladder on the shelves, the till
    for x, y in ((-4.9, 1.65), (-2.3, 1.75)):
        box((x, y, 0.76), (1.7, 0.8, 0.05), "wood", bevel=0.01)
        for sx in (-0.75, 0.75):
            for sy in (-0.32, 0.32):
                box((x + sx, y + sy, 0.37), (0.06, 0.06, 0.74), "wood", bevel=0)
        for k in range(6):
            book_pile(x - 0.68 + k * 0.27, y - 0.2 + 0.36 * (k % 2), 0.785, 3 + (k * 5) % 7, 70 + k + int(x), 0.24)
    for s in (-0.2, 0.2):
        limb((-3.6 + s, 2.35, 0.05), (-3.6 + s, 2.82, 2.9), 0.022, "brass", seg=6, joint=False)
    for k in range(8):
        limb((-3.8, 2.4 + 0.055 * k, 0.35 + 0.33 * k), (-3.4, 2.4 + 0.055 * k, 0.35 + 0.33 * k), 0.016, "wood", seg=5, joint=False)
    kit.counter(0.35, 1.75, 1.7, 0.6, front="books_paint", top="wood")
    box((0.0, 1.75, 1.2), (0.36, 0.3, 0.24), "brass", bevel=0.03)
    book_pile(0.75, 1.7, 1.07, 8, 80)
    # the reading corner
    armchair(4.5, 1.25, -0.45)
    book_pile(4.5, 1.15, 0.52, 2, 81)
    reading_lamp(5.35, 1.5)
    cyl((3.75, 0.95, 0.5), 0.22, 0.03, "wood", seg=14, bevel=0)
    cyl((3.75, 0.95, 0.25), 0.03, 0.5, "wood", seg=6, bevel=0)
    book_pile(3.75, 0.95, 0.515, 3, 82, 0.22)
    for k, x in enumerate((5.9, 6.3, 6.65)):
        book_pile(x, 0.65 + 0.2 * (k % 2), 0.045, 16 + 5 * k, 90 + k)
    for x in (-5.8, -3.6, -1.3, 1.0, 4.4):
        pendant(x, 1.1, 2.72, 3.25)
    # the pavement
    cart(-2.6, -0.62, "ANY BOOK $2\nSAD ENDINGS $1")
    cart(5.6, -0.62, "ALL SLIGHTLY\nFOXED", seed=8)
    kit.sandwich_board(0.7, -1.0, "THE\nBOOK\nWAS\nBETTER", ink="books_cream", font="plain")
    kit.blade_sign("BOOKS", -6.9, 2.75, "books_paint", "brass", w=0.9, h=0.5, font="serif")
    kit.person(0.45, 2.4)
    kit.person(-3.6, 1.5, math.pi)
    thrift()


def closing():
    kit.shop_room(-7, 7, floor="planks", walls="books_cream", rows=1)
    old_front(lit=False)
    bookcases(-6.6, 6.6, 3.02, 6, full=0.28)
    side_cases(0.2)
    window_bed(-6.9, 1.6)
    # the news
    kit.board("THE LAST CHAPTER\nEVERYTHING MUST GO", (-4.45, 0.02, 1.75), 3.5, 1.15, "tape_red", "white", font="tall")
    kit.poster("WE HAVE BEEN\nSUMMARISED", 5.95, 1.9, 1.5, 0.85, "sticky", "black", y=0.1)
    kit.poster("50% OFF\nALL ENDINGS", -0.9, 1.95, 1.2, 0.75, "paper", "tape_red", y=0.1)
    for k, x in enumerate((-6.4, -5.7, -4.2, -3.3, 1.2)):
        book_pile(x, 0.45, 0.55, 2 + k % 3, 140 + k)
    # the cat has found the box it wants to be moved in
    for a in (-1, 1):
        box((-0.9 + a * 0.36, 0.48, 0.65), (0.012, 0.5, 0.2), "cardboard", bevel=0)
        box((-0.9, 0.48 + a * 0.25, 0.65), (0.72, 0.012, 0.2 if a > 0 else 0.13), "cardboard", bevel=0)
    box((-0.9, 0.48, 0.61), (0.68, 0.46, 0.08), "tape_red", bevel=0.02)
    cat(-0.9, 0.5, 0.66)
    kit.poster("NOT FOR SALE", -0.9, 1.12, 0.8, 0.2, "paper", "black", y=0.1, font="narrow", size=0.14)
    kit.counter(0.35, 1.75, 1.7, 0.6, front="books_paint", top="wood")
    for k, (x, y, z) in enumerate(((-5.2, 1.6, 0.045), (-4.5, 1.8, 0.045), (-3.0, 1.5, 0.045), (4.4, 1.3, 0.045), (5.2, 1.5, 0.045), (4.8, 1.45, 0.44))):
        crate_of_books(x, y, z, 0.62, 150 + k, 0.2 * (k % 3) - 0.2)
    pendant(-1.3, 1.1, 2.72, 3.25)
    pendant(4.4, 1.1, 2.72, 3.25)
    # out on the pavement: the chair, and what nobody would buy
    armchair(5.75, -0.62, 0.25)
    with kit.placed(5.75, -0.62, 0, 0.25):
        kit.board("FREE TO A\nGOOD READER", (0, -0.2, 0.78), 0.66, 0.42, "cardboard", "black", "narrow", y_deep=0.012)
    kit.solid(5.3, 6.2, -1.1, -0.15, 1.1)
    for k, (x, y, z, w) in enumerate(((-6.1, -0.6, 0, "POETRY"), (-5.35, -0.65, 0, "MORE POETRY"), (-5.75, -0.6, 0.45, "DIETS"))):
        crate_of_books(x, y, z, 0.64, 160 + k, 0.12 * (k - 1), w)
    kit.solid(-6.5, -4.95, -0.95, -0.25, 0.95)
    kit.sandwich_board(0.7, -1.0, "SPOILER:\nWE\nCLOSE", ink="sticky", font="plain")
    kit.blade_sign("BOOKS", -6.9, 2.75, "books_paint", "brass", w=0.9, h=0.5, font="serif")
    kit.person(0.45, 2.4)
    kit.person(3.3, 1.5, 0.5)
    thrift()


def glazing(x0, x1, n, frame, y=0.12, h=3.25, transom=2.75):
    """A stretch of shop window by itself, like kit.shopfront's, with as many panes as wanted."""
    c, w, t = (x0 + x1) / 2, x1 - x0, 0.08
    box((c, y, 0.25), (w, 0.14, 0.5), frame, bevel=0.012)
    box((c, y - 0.03, 0.52), (w, 0.22, 0.05), frame, bevel=0)
    box((c, y + 0.01, (0.55 + h) / 2), (w, 0.014, h - 0.55), "glass", bevel=0)
    for k in range(n + 1):
        box((x0 + t / 2 + k * (w - t) / n, y, (0.5 + h) / 2), (t, 0.1, h - 0.5), frame, bevel=0)
    box((c, y, transom), (w, 0.09, 0.06), frame, bevel=0)
    box((c, y, h - t / 2), (w, 0.12, t), frame, bevel=0)


def plinth(x, y, title, line, i):
    """A white block with a screen on it: a kind of novel, and all of it."""
    box((x, y, 0.42), (0.95, 0.55, 0.8), "white", bevel=0.02)
    box((x, y, 0.06), (0.85, 0.45, 0.06), "glow_cool", bevel=0)
    box((x, y, 0.88), (0.12, 0.1, 0.16), "black", bevel=0)
    box((x, y, 1.55), (1.3, 0.07, 1.25), "black", bevel=0.015)
    box((x, y - 0.037, 1.55), (1.22, 0.006, 1.17), "screen_cyan", bevel=0)
    kit.letters(title, (x, y - 0.045, 2.0), 0.125, "glow_cyan", "tech", deep=0.002, wide=1.1)
    box((x, y - 0.043, 1.89), (1.06, 0.004, 0.012), "glow_cyan", bevel=0)
    kit.letters(line, (x, y - 0.045, 1.5), 0.215, "glow_white", "plain", deep=0.002, wide=1.12)


def ai():
    kit.shop_room(-7, 7, floor="white", walls="white", light="glow_cool", rows=3)
    kit.shopfront(-7, DOOR + 0.58, door=DOOR, frame="white", riser="white", y=0.12, h=3.25, panes=4, transom=2.75)
    glazing(DOOR + 0.58, 7, 2, "white")
    kit.fascia("TL;DR", -7, 7, 3.3, "black", "glow_neon", font="tech", h=0.78, size=0.68)
    kit.letters("ALL THE BOOKS, NONE OF THE READING", (4.6, -0.155, 3.69), 0.17, "white", "plain", wide=3.6)
    novels = (("THE WHALE ONE", "MAN\nVERSUS WHALE.\nWHALE WINS."), ("THE LONG RUSSIAN ONE", "EVERYONE\nSUFFERS. THEN\nTHERE'S SNOW."),
              ("THE MURDER ONE", "THE BUTLER\nDID IT.\nAGAIN."), ("THE ROMANCE", "HE WAS RUDE.\nTHEY\nMARRIED."), ("THE DYSTOPIA", "BASICALLY\nOUR TERMS\nOF SERVICE."))
    for i, (x, (title, line)) in enumerate(zip((-5.88, -3.71, -1.54, 3.93, 5.95), novels)):
        plinth(x, 0.85, title, line, i)
    with part("move_blink_books", (-1.06, 0.8, 1.2)):
        box((-1.06, 0.803, 1.2), (0.1, 0.006, 0.17), "glow_cyan", bevel=0)
    # the back wall says how it is going
    kit.letters("4,000,000 BOOKS READ. NONE ENJOYED.", (-2.6, 3.14, 2.72), 0.38, "black", "plain", deep=0.004, wide=7.0)
    # the last book, being digested
    box((0.1, 1.3, 0.5), (0.8, 0.6, 1.0), "white", bevel=0.02)
    box((0.1, 1.3, 1.3), (0.72, 0.52, 0.6), "glass", bevel=0)
    with kit.placed(0.1, 1.25, 1.0):
        for s in (-1, 1):
            box((s * 0.13, 0, 0.055), (0.26, 0.36, 0.05), "books_cream", bevel=0.006, rot=(0.35, s * -0.1, 0))
    with part("move_slide_books", (0.1, 1.3, 1.68)):
        box((0.1, 1.3, 1.68), (0.1, 0.66, 0.1), "black", bevel=0.01)
        box((0.1, 1.3, 1.62), (0.03, 0.5, 0.02), "glow_cyan", bevel=0)
    kit.board("THE LAST BOOK\nPLEASE DON'T OPEN", (0.1, 0.985, 0.62), 0.74, 0.34, "black", "white", y_deep=0.02)
    # the cat has not been told
    box((1.15, 0.45, 0.3), (0.8, 0.5, 0.52), "white", bevel=0.02)
    cat(1.15, 0.45, 0.56)
    # the pavement: what is left of the stock
    x, y = -5.6, -0.72
    for sy, tilt in ((-0.36, 0.12), (0.36, -0.12)):
        box((x, y + sy, 0.52), (1.7, 0.03, 0.8), "paint_green", bevel=0, rot=(tilt, 0, 0))
        box((x, y + sy * 1.14, 0.93), (1.78, 0.06, 0.05), "paint_green", bevel=0.01)
    for s in (-1, 1):
        box((x + s * 0.85, y, 0.52), (0.03, 0.74, 0.8), "paint_green", bevel=0)
        for sy in (-0.2, 0.2):
            cyl((x + s * 0.65, y + sy, 0.07), 0.07, 0.04, "black", axis="X", seg=10, bevel=0)
    box((x, y, 0.45), (1.66, 0.66, 0.66), "leather", bevel=0)
    rnd = random.Random(7)
    for k in range(34):
        box((x + rnd.uniform(-0.68, 0.68), y + rnd.uniform(-0.22, 0.22), 0.8 + 0.2 * rnd.random()), (0.26, 0.19, 0.05), rnd.choice(SPINES), bevel=0,
            rot=(rnd.uniform(-0.6, 0.6), rnd.uniform(-0.6, 0.6), rnd.uniform(0, 3)))
    kit.board("TRAINING DATA (USED)", (x, y - 0.4, 0.6), 1.45, 0.24, "white", "black", "plain", y_deep=0.02)
    kit.solid(x - 0.9, x + 0.9, y - 0.42, y + 0.42, 1.0)
    kit.sandwich_board(-2.6, -1.0, "LONG\nNOVEL?\nNO.", m="white", ink="black", font="plain")
    thrift()


MODELS = {
    "row_books": ("five-storey Victorian house of dark brick with stone oriels, stepped gables and a slate roof, over a shop, 16 m wide", house),
    "row_books_people": ("shop floor: a crammed second-hand bookshop with a reading chair, book carts and a sleeping cat", people),
    "row_books_closing": ("shop floor: the bookshop's last weeks, shelves half empty, boxes and a chair on the pavement", closing),
    "row_books_ai": ("shop floor: a white showroom where every novel is one line on a screen", ai),
}
