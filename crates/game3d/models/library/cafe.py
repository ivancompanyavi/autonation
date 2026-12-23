"""The corner of Runway Row: an old brick loft building with a coffee shop under it.

The house (`row_cafe`) was the works of a coffee roaster. Its side at x = +8 faces the avenue, so that one is a
second front: windows, a street door, a loading bay and the roaster's old painted advert. The tenants of the ground
floor: `_people` The Daily Grind, `_closing` its last weeks, `_ai` Lattency (coffee in 40 ms).
"""
import math
import random

import bpy

import shapes
from library import kit
from shapes import box, cyl, limb, part, sphere, torus

FLAT = {
    "cafe_cream": ((0.90, 0.83, 0.68), 0.0, 0.7),
    "cafe_rust": ((0.56, 0.20, 0.10), 0.0, 0.8),
    "cafe_teal": ((0.07, 0.20, 0.23), 0.0, 0.35),
    "cafe_milk": ((0.70, 0.53, 0.36), 0.0, 0.75),
    "cafe_lilac": ((0.50, 0.38, 0.85), 0.0, 0.35),
}
W, D = 8.0, 18.0
FLOORS = (4.7, 8.15, 11.6)  # where the floors over the shop begin
TOP = 15.0  # of the walls; the parapet stands on it
PARAPET = 0.9
SIDE = math.pi / 2  # kit.placed(W, 0, 0, SIDE): x runs along the avenue (it is the world's y), -y comes out of the wall


# ---------------------------------------------------------------- flat shapes

def sheet(faces, m, y=0.0):
    """Flat faces that look to -Y: each a list of (x, z), counter-clockwise as seen from the street."""
    me = bpy.data.meshes.new("sheet")
    verts, polys = [], []
    for f in faces:
        polys.append(tuple(range(len(verts), len(verts) + len(f))))
        verts += [(x, y, z) for (x, z) in f]
    me.from_pydata(verts, [], polys)
    return shapes._link(bpy.data.objects.new("sheet", me), m, 0)


def disc(x, z, rx, rz, seg=20, a0=0.0, a1=math.tau):
    n = seg if a1 - a0 >= math.tau - 0.01 else seg + 1
    return [(x + rx * math.cos(a0 + (a1 - a0) * k / seg), z + rz * math.sin(a0 + (a1 - a0) * k / seg)) for k in range(n)]


def ring(x, z, rx, rz, t, seg=16, a0=0.0, a1=math.tau):
    """The quads of a flat ring (or a piece of one), t wide."""
    out = []
    for k in range(seg):
        a, b = (a0 + (a1 - a0) * j / seg for j in (k, k + 1))
        out.append([(x + (rx - q) * math.cos(v), z + (rz - q) * math.sin(v)) for v, q in ((a, t), (a, 0), (b, 0), (b, t))])
    return out


FACES = {"f": (0, 1, 5, 4), "k": (3, 2, 6, 7)[::-1], "l": (3, 0, 4, 7), "r": (1, 2, 6, 5), "t": (4, 5, 6, 7), "b": (3, 2, 1, 0)}


def slab(c, s, m, faces="flrtb"):
    """A box with only the faces that are seen: f(ront, -Y), (bac)k, l(eft, -X), r(ight), t(op), b(ottom)."""
    x, y, z = (v / 2 for v in s)
    me = bpy.data.meshes.new("slab")
    me.from_pydata([(-x, -y, -z), (x, -y, -z), (x, y, -z), (-x, y, -z), (-x, -y, z), (x, -y, z), (x, y, z), (-x, y, z)], [], [FACES[k] for k in faces])
    o = bpy.data.objects.new("slab", me)
    o.location = c
    return shapes._link(o, m, 0)


def stick(a, b, t, m, sides=3):
    """A thin rod from a to b without ends: iron that is seen from all round, but never close by."""
    o = cyl((0, 0, 0), t * 0.62, math.dist(a, b), m, seg=sides, bevel=0, caps=False)
    d = shapes.Vector(b) - shapes.Vector(a)
    o.location = [(p + q) / 2 for p, q in zip(a, b)]
    o.location.z += shapes.Ctx.lift
    o.rotation_euler = d.to_track_quat("Z", "Y").to_euler()
    for f in o.data.polygons:
        f.use_smooth = False
    return o


def stud(x, y, z, r, m):
    """The head of a rivet on a wall that faces -Y."""
    p = [(x + r * math.cos(a), y, z + r * math.sin(a)) for a in (k * math.tau / 5 for k in range(5))]
    me = bpy.data.meshes.new("stud")
    me.from_pydata([*p, (x, y - r * 0.8, z)], [], [(k, (k + 1) % 5, 5) for k in range(5)])
    return shapes._link(bpy.data.objects.new("stud", me), m, 0, smooth=True)


def thrift(model):
    """Letters are most of a shop's triangles: rounds them no more than their size asks for."""
    def made():
        model()
        for o in shapes.Ctx.collection.objects:
            if o.type == "FONT":
                o.data.resolution_u = 3 if o.data.size > 1.5 else 2 if o.data.size > 0.5 else 1
    return made


# ---------------------------------------------------------------- the house

def arch(x, z, w, m, rise=0.34, deep=0.24, high=0.27, out=0.05, seg=5):
    """Turns the top of an opening w wide (its top at z) into a flat arch: fills the corners, and lays a ring of
    bricks that stands out over it, with a keystone."""
    r = (w * w / 4 + rise * rise) / (2 * rise)
    half = math.asin(w / 2 / r)
    at = [(x + r * math.sin(a), z - r + r * math.cos(a)) for a in (-half + 2 * half * k / seg for k in range(seg + 1))]
    over = [(x + (r + high) * math.sin(a), z - r + (r + high) * math.cos(a)) for a in (-half + 2 * half * k / seg for k in range(seg + 1))]
    v, f = [], []

    def quad(*p):
        f.append(tuple(range(len(v), len(v) + 4)))
        v.extend(p)

    for (ax, az), (bx, bz), (cx, cz), (dx, dz) in zip(at, at[1:], over, over[1:]):
        quad((ax, 0, az), (bx, 0, bz), (bx, 0, z), (ax, 0, z))  # the corner
        quad((ax, -out, az), (ax, deep, az), (bx, deep, bz), (bx, -out, bz))  # the underside
        quad((ax, -out, az), (bx, -out, bz), (dx, -out, dz), (cx, -out, cz))  # the ring
        quad((cx, -out, cz), (dx, -out, dz), (dx, 0, dz), (cx, 0, cz))
    me = bpy.data.meshes.new("arch")
    me.from_pydata(v, [], f)
    shapes._link(bpy.data.objects.new("arch", me), m, 0)
    slab((x, -0.04, z + high / 2 + 0.01), (0.26, 0.14, high + 0.12), "stone")


def loft_window(x, z, w, h, blind=0.0, tilted=False, cols=5, rows=4, arched=True, m="brick"):
    """A factory window: many small panes in a steel frame. blind: the share of it that is covered; tilted: its
    middle part stands open."""
    deep = 0.2
    slab((x, deep + 0.05, z + h / 2), (w, 0.03, h), "window", "f")
    for s in (-1, 1):
        slab((x + s * (w / 2 - 0.04), deep, z + h / 2), (0.08, 0.1, h), "black", "fr" if s < 0 else "fl")
        slab((x, deep, z + h / 2 + s * (h / 2 - 0.04)), (w, 0.1, 0.08), "black", "ft" if s < 0 else "fb")
    for k in range(1, cols):
        t = 0.07 if k in (1, cols - 1) else 0.035
        slab((x - w / 2 + k * w / cols, deep + 0.01, z + h / 2), (t, 0.06, h), "black", "flr")
    for k in range(1, rows):
        slab((x, deep + 0.015, z + k * h / rows), (w, 0.05, 0.035), "black", "fb")
    if blind:
        slab((x, deep + 0.03, z + h * (1 - blind / 2)), (w - 0.1, 0.012, h * blind), "cafe_cream", "fb")
    if tilted:
        a, pw, ph = 0.45, w * (cols - 2) / cols, h / rows
        zc = z + h * 1.5 / rows
        slab((x, deep - 0.09, zc), (pw - 0.06, 0.02, ph), "window", "fk").rotation_euler = (a, 0, 0)
        for s in (-1, 1):
            slab((x + s * pw / 2, deep - 0.09, zc), (0.05, 0.05, ph + 0.05), "black", "flr").rotation_euler = (a, 0, 0)
            slab((x, deep - 0.09 - s * ph / 2 * math.sin(a), zc + s * ph / 2 * math.cos(a)), (pw, 0.05, 0.05), "black", "ftb").rotation_euler = (a, 0, 0)
    slab((x, -0.03, z - 0.07), (w + 0.24, 0.36, 0.14), "stone")
    if arched:
        arch(x, z + h, w, m)


def fire_escape(x0, x1, floors, out=1.1):
    """Iron landings with railings before the windows, and stairs from one to the next."""
    gap = 0.12  # it hangs free of the wall, on brackets
    mid, w = (x0 + x1) / 2, x1 - x0
    for n, z in enumerate(floors):
        hole = (mid + 0.55, x1 - 0.7) if n % 2 else (x0 + 0.7, mid - 0.55)
        if n == 0:
            hole = (0, 0)
        for k in range(8):  # the grating
            y = -gap - 0.03 - k * (out - gap - 0.06) / 7
            if k >= 4 and n:
                for a, b in ((x0, hole[0]), (hole[1], x1)):
                    slab(((a + b) / 2, y, z), (b - a, 0.05, 0.035), "black", "fkb")
            else:
                slab((mid, y, z), (w, 0.05, 0.035), "black", "fkb")
        cross = 6
        for k in range(cross + 1):
            x = x0 + 0.03 + k * (w - 0.06) / cross
            slab((x, -out / 2, z - 0.045), (0.05, out, 0.06), "black", "flrb")
            if k % 2 == 0:  # the brackets
                limb((x, 0.0, z - 0.75), (x, -out * 0.85, z - 0.06), 0.022, "black", seg=3, joint=False)
        for zz, t in ((1.0, 0.045), (0.12, 0.03)):
            box((mid, -out, z + zz), (w, t, t), "black", bevel=0)
            for x in (x0, x1):
                box((x, -out / 2, z + zz), (t, out, t), "black", bevel=0)
        bars = 20
        for k in range(bars + 1):
            t = 0.045 if k % 10 == 0 else 0.016
            stick((x0 + k * w / bars, -out, z), (x0 + k * w / bars, -out, z + 1.0), t * 1.3, "black")
        for x in (x0, x1):
            for k in range(1, 4):
                stick((x, -out * k / 4, z), (x, -out * k / 4, z + 1.0), 0.02, "black")
    for n, (z, z1) in enumerate(zip(floors, floors[1:])):
        s = 1 if n % 2 == 0 else -1
        a, b = (mid - 0.9 * s, z + 0.02), (mid + (w / 2 - 0.75) * s, z1)
        ang, long = math.atan2(b[1] - a[1], b[0] - a[0]), math.hypot(b[0] - a[0], b[1] - a[1])
        for y in (-out + 0.07, -out + 0.55):
            box(((a[0] + b[0]) / 2, y, (a[1] + b[1]) / 2), (long, 0.025, 0.14), "black", bevel=0, rot=(0, -ang, 0))
            box(((a[0] + b[0]) / 2, y, (a[1] + b[1]) / 2 + 0.85), (long, 0.025, 0.03), "black", bevel=0, rot=(0, -ang, 0))
        for k in range(1, 12):
            t = k / 12
            slab((a[0] + (b[0] - a[0]) * t, -out + 0.31, a[1] + (b[1] - a[1]) * t), (0.2, 0.46, 0.025), "black", "fkb")
    # the ladder to the street, pulled up
    for dx in (0, 0.42):
        box((x0 + 0.5 + dx, -out - 0.05, floors[0] + 1.35), (0.04, 0.03, 2.9), "black", bevel=0)
    for k in range(9):
        slab((x0 + 0.71, -out - 0.05, floors[0] + 0.1 + k * 0.31), (0.42, 0.02, 0.025), "black", "fkb")


def water_tank(x, y, z, r=1.65, h=2.9, legs=2.3):
    """A wooden water tank on steel legs, as they stand on the roofs of old lofts."""
    q = r * 0.68
    corners = [(x - q, y - q), (x + q, y - q), (x + q, y + q), (x - q, y + q)]
    for i, (a, b) in enumerate(corners):
        c, d = corners[(i + 1) % 4]
        box((a, b, z + legs / 2), (0.14, 0.14, legs), "dark", bevel=0)
        limb((a, b, z + 0.2), (c, d, z + legs - 0.1), 0.025, "dark", seg=3, joint=False)
        limb((c, d, z + 0.2), (a, b, z + legs - 0.1), 0.025, "dark", seg=3, joint=False)
    for k in (-1, 0, 1):
        box((x + k * q, y, z + legs + 0.06), (0.14, r * 2, 0.16), "dark", bevel=0)
    cyl((x, y, z + legs + 0.19), r + 0.08, 0.1, "wood", seg=20, bevel=0)
    cyl((x, y, z + legs + 0.2 + h / 2), r, h, "wood", seg=20, r2=r * 0.95, bevel=0)
    for k in range(6):  # the hoops sit closer where the water presses more
        zz = legs + 0.4 + (h - 0.35) * (k / 5) ** 1.25
        rr = r - r * 0.05 * (zz - legs - 0.2) / h
        cyl((x, y, z + zz), rr + 0.025, 0.05, "dark", seg=20, bevel=0, caps=False)
    cyl((x, y, z + legs + 0.2 + h + 0.45), r + 0.16, 0.9, "dark", seg=20, r2=0.12, bevel=0)
    cyl((x, y, z + legs + 0.2 + h + 0.98), 0.12, 0.22, "dark", seg=8, bevel=0)
    limb((x + 0.3, y, z), (x + 0.3, y, z + legs + 0.1), 0.08, "dark", seg=8, joint=False)
    for s in (-0.2, 0.2):  # a ladder
        limb((x + s, y - r - 0.12, z), (x + s, y - r - 0.06, z + legs + h + 0.2), 0.018, "dark", seg=3, joint=False)
    for k in range(13):
        slab((x, y - r - 0.1, z + 0.35 + k * 0.38), (0.4, 0.02, 0.025), "dark", "ft")


def advert(x0, x1, z0, z1, wall="brick", seed=7):
    """The old painted advert, on a wall that faces -Y: paint on bricks, worn through in places."""
    rnd = random.Random(seed)
    c, w = (x0 + x1) / 2, x1 - x0
    sheet([[(x0, z0), (x1, z0), (x1, z1), (x0, z1)]], "brick_pale", -0.012)
    # a dark band below, a frame
    sheet([[(x0, z0), (x1, z0), (x1, z0 + 2.4), (x0, z0 + 2.4)]], "stucco_dark", -0.026)
    a, b, lo, hi, t = x0 + 0.18, x1 - 0.18, z0 + 2.58, z1 - 0.18, 0.09
    sheet([[(a, lo), (b, lo), (b, lo + t), (a, lo + t)], [(a, hi - t), (b, hi - t), (b, hi), (a, hi)],
           [(a, lo + t), (a + t, lo + t), (a + t, hi - t), (a, hi - t)], [(b - t, lo + t), (b, lo + t), (b, hi - t), (b - t, hi - t)]], "cafe_rust", -0.026)
    # the sun rises behind a cup
    cz = z0 + 5.4
    rays = 18
    faces = []
    for k in range(rays):
        p, q = math.pi * (k + 0.2) / rays, math.pi * (k + 0.8) / rays
        r0, r1 = 1.0, 3.75 if k % 2 else 3.1
        zmax = z1 - 1.62 - cz
        pts = []
        for ang, r in ((p, r0), (p, r1), (q, r1), (q, r0)):
            r = min(r, zmax / max(math.sin(ang), 0.01)) if r > r0 else r
            pts.append((c + r * math.cos(ang), cz + r * math.sin(ang)))
        faces.append(pts)
    sheet(faces, "cafe_rust", -0.026)
    sheet([disc(c, cz + 0.42, 1.5, 1.5, 26)], "brick_pale", -0.03)
    ink, y = "stucco_dark", -0.04
    sheet([disc(c, cz + 0.02, 1.5, 0.2, 24)], ink, y)  # the saucer
    sheet(ring(c + 0.92, cz + 0.78, 0.42, 0.4, 0.14, 14, -math.pi * 0.62, math.pi * 0.62), ink, y)
    bowl = [(c - 1.0, cz + 1.3)] + [(c + 1.0 * math.cos(v) * (1 if abs(math.cos(v)) > 0.5 else 1), cz + 1.3 + 1.22 * math.sin(v))
                                   for v in (math.pi + math.pi * k / 16 for k in range(1, 16))] + [(c + 1.0, cz + 1.3)]
    sheet([bowl], ink, y - 0.004)
    sheet([disc(c, cz + 1.3, 1.0, 0.17, 16)], "brick_pale", y - 0.012)
    sheet([disc(c, cz + 1.28, 0.88, 0.115, 16)], "cafe_rust", y - 0.018)
    sheet([[(c - 0.72 + j, cz + 1.0 - i), (c - 0.6 + j, cz + 1.0 - i), (c - 0.5 + j, cz + 0.55 - i), (c - 0.58 + j, cz + 0.55 - i)] for i, j in ((0, 0),)], "brick_pale", y - 0.012)
    # words
    kit.letters("MORROW & SONS", (c, -0.045, z1 - 0.92), 1.0, ink, "tall", deep=0, wide=w - 1.1)
    kit.letters("COFFEE", (c, -0.045, z0 + 3.95), 2.35, "cafe_rust", "tall", deep=0, wide=w - 0.9)
    kit.letters("KEEPS PEOPLE", (c, -0.045, z0 + 1.7), 1.1, "brick_pale", "tall", deep=0, wide=w - 0.9)
    kit.letters("WORKING", (c, -0.045, z0 + 0.68), 1.1, "brick_pale", "tall", deep=0, wide=w - 0.9)
    # where the paint has gone: rows of bare bricks, along the edges and here and there
    course, rows = 0.0769, {}
    first, last = math.ceil(z0 / course), math.floor(z1 / course)
    for side in (0, 1):
        worn = 0.0
        for k in range(first, last):
            worn = max(0.0, min(0.62, worn + rnd.uniform(-0.2, 0.19)))
            if worn > 0.03:
                q = worn + 0.11 * (k % 2)
                rows.setdefault(k, []).append((x0, x0 + q) if side == 0 else (x1 - q, x1))
    for _ in range(46):
        x, k = rnd.uniform(x0 + 0.9, x1 - 0.9), rnd.randrange(first, last - 3)
        for j in range(rnd.randint(1, 3)):
            rows.setdefault(k + j, []).append((x + 0.11 * (j % 2), x + 0.11 * (j % 2) + 0.22 * rnd.randint(1, 2)))
    bare = []
    for k, spans in rows.items():
        end = x0
        for a, b in sorted(spans):
            a = max(a, end)
            if b - a > 0.02:
                bare.append([(a, k * course), (b, k * course), (b, (k + 1) * course), (a, (k + 1) * course)])
                end = b
    sheet(bare, wall, -0.064)


def eaves(x0, x1, z, holes=0.75):
    """The head of an old works wall: a row of brick corbels, a course over them, a stone cap."""
    n = round((x1 - x0) / holes)
    for k in range(n):
        x = x0 + (k + 0.5) * (x1 - x0) / n
        slab((x, -0.1, z - 0.2), (0.3, 0.2, 0.4), "brick", "flrb")
        slab((x, -0.05, z - 0.5), (0.3, 0.1, 0.2), "brick", "flrb")
    box(((x0 + x1) / 2, -0.12, z + 0.1), (x1 - x0, 0.24, 0.2), "brick", bevel=0)
    box(((x0 + x1) / 2, -0.14, z + 0.27), (x1 - x0, 0.44, 0.14), "stone", bevel=0.012)


def avenue_side():
    """Everything on the wall that faces the avenue. Made facing -Y, from x = 0 (the corner) to D, then turned."""
    z0 = [z + 0.8 for z in FLOORS]
    up = [(u, z) for z in z0 for u in (2.4, 15.6)]
    low = [(1.1, 3.7, 0.9, 3.35), (5.1, 6.7, 0.0, 3.05), (8.3, 11.7, 0.0, 3.4), (14.2, 17.0, 1.05, 3.35)]
    kit.wall(0.35, D, 0, TOP, "brick", [(u - 1.3, u + 1.3, z, z + 2.25) for (u, z) in up] + low)
    for i, (u, z) in enumerate(up):
        loft_window(u, z, 2.6, 2.25, blind=(0, 0.5, 0.25, 0, 0, 0.75)[i], tilted=i in (0, 3))
    for u in (0.4, 4.42, 13.58, 17.6):
        w = 0.8 if u in (0.4, 17.6) else 0.7
        if u == 0.4:  # round the corner
            u, w = 0.34, 0.92
        box((u, -0.06, (0.7 + TOP - 0.6) / 2), (w, 0.12, TOP - 1.3), "brick", bevel=0)
        slab((u, -0.09, 0.35), (w + 0.08, 0.18, 0.7), "stone", "flrt")
    for a, b in ((0.8, 4.07), (4.77, 5.1), (6.7, 8.3), (11.7, 13.23), (13.93, 17.2)):
        slab(((a + b) / 2, -0.04, 0.3), (b - a, 0.08, 0.6), "stone", "flrt")
    box((D / 2, 0.0, 4.4), (D, 0.36, 0.5), "stone", bevel=0)
    box((D / 2, -0.02, 4.7), (D, 0.44, 0.1), "stone", bevel=0)
    for a, b in ((0.8, 4.07), (13.93, 17.2)):
        for z in FLOORS[1:]:
            box(((a + b) / 2, -0.03, z + 0.1), (b - a, 0.06, 0.15), "stone", bevel=0)
    eaves(0.12, D, TOP)
    advert(4.85, 13.15, 5.0, 14.1)
    kit.letters("MORROW COFFEE WORKS", (9.0, -0.185, 4.4), 0.44, "dark", "tall", deep=0)
    # a show case in the wall
    u, z, w, h = 2.4, 0.9, 2.6, 2.45
    box((u, 0.62, z + h / 2), (w + 0.1, 0.04, h + 0.1), "cafe_cream", bevel=0)
    for s in (-1, 1):
        box((u + s * (w / 2 + 0.03), 0.48, z + h / 2), (0.05, 0.28, h), "cafe_cream", bevel=0)
        box((u, 0.48, z + h / 2 + s * (h / 2 + 0.03)), (w, 0.28, 0.05), "cafe_cream", bevel=0)
        box((u + s * (w / 2 - 0.05), 0.12, z + h / 2), (0.1, 0.1, h), "cafe_teal", bevel=0)
        box((u, 0.12, z + h / 2 + s * (h / 2 - 0.05)), (w, 0.1, 0.1), "cafe_teal", bevel=0)
    box((u, 0.13, z + h / 2), (w - 0.1, 0.012, h - 0.1), "glass", bevel=0)
    box((u, 0.3, z + h - 0.05), (w - 0.3, 0.08, 0.05), "glow_lamp", bevel=0)
    box((u, -0.03, z - 0.06), (w + 0.24, 0.36, 0.12), "stone", bevel=0)
    box((u, -0.02, z + h + 0.14), (w + 0.4, 0.16, 0.28), "stone", bevel=0)
    kit.letters("LOFTS TO LET", (u, 0.585, z + 1.75), 0.5, "cafe_rust", "tall", deep=0.005, wide=2.2)
    kit.letters("NATURAL LIGHT\nUNNATURAL RENT", (u, 0.585, z + 1.02), 0.27, "dark", "tall", deep=0.005, wide=2.2)
    # below it, a model of a loft and the dust of years
    box((u - 0.5, 0.45, z + 0.24), (0.5, 0.2, 0.44), "cafe_rust", bevel=0)
    for k in range(6):
        box((u - 0.66 + (k % 3) * 0.16, 0.345, z + 0.14 + (k // 3) * 0.19), (0.1, 0.01, 0.13), "window", bevel=0)
    # the street door of the lofts
    u, w = 5.9, 1.6
    for s in (-1, 1):
        box((u + s * (w / 2 + 0.1), 0.0, 1.6), (0.2, 0.2, 3.2), "stone", bevel=0)
        box((u + s * 0.37, 0.27, 1.2), (0.7, 0.06, 2.3), "cafe_teal", bevel=0.008)
        box((u + s * 0.37, 0.235, 1.65), (0.46, 0.02, 1.1), "window", bevel=0)
        box((u + s * 0.37, 0.235, 0.58), (0.46, 0.02, 0.6), "cafe_teal", bevel=0.008)
        limb((u + s * 0.09, 0.19, 1.0), (u + s * 0.09, 0.19, 1.35), 0.018, "brass", seg=6, joint=False)
    box((u, 0.27, 2.4), (w, 0.1, 0.12), "cafe_teal", bevel=0)
    box((u, 0.29, 2.76), (w, 0.03, 0.62), "window", bevel=0)
    kit.letters("40", (u, 0.262, 2.76), 0.42, "brass", "serif", deep=0.008)
    box((u, 0.0, 3.2), (w + 0.6, 0.26, 0.3), "stone", bevel=0)
    box((u, 0.1, 0.06), (w, 0.44, 0.12), "stone", bevel=0)
    kit.board("3  PIVOTING\n2  PIVOTED\n1  PRE-PIVOT\nG  COFFEE", (7.52, -0.02, 1.75), 0.98, 0.94, "dark", "cafe_cream", "tall", size=0.17)
    # the loading bay
    u, w, h = 10.0, 3.4, 3.4
    for k in range(17):
        slab((u, 0.26, 0.1 + k * 0.2), (w, 0.05, 0.185), "cafe_teal", "ftb")
    box((u, 0.3, h / 2), (w, 0.03, h), "black", bevel=0)
    for s in (-1, 1):
        box((u + s * (w / 2 - 0.05), 0.16, h / 2), (0.1, 0.2, h), "dark", bevel=0)
        box((u + s * (w / 2 + 0.02), -0.05, 0.45), (0.2, 0.2, 0.9), "dark", bevel=0)
    box((u, 0.0, h + 0.17), (w + 0.7, 0.2, 0.34), "dark", bevel=0)
    for k in range(9):
        stud(u - 1.8 + k * 0.45, -0.1, h + 0.17, 0.045, "dark")
    kit.letters("NO PARKING", (u, 0.222, 2.3), 0.62, "cafe_cream", "tall", deep=0)
    kit.letters("NO PITCHING", (u, 0.222, 1.5), 0.62, "cafe_cream", "tall", deep=0)
    loft_window(15.6, 1.05, 2.8, 2.3, arched=False)
    box((15.6, -0.02, 3.5), (3.2, 0.16, 0.3), "stone", bevel=0)
    for k in range(8):  # bars before it
        box((14.35 + k * 2.5 / 7, 0.05, 2.2), (0.025, 0.025, 2.28), "black", bevel=0)
    # a rain pipe, and lamps over the pavement
    limb((13.62, -0.2, 0.1), (13.62, -0.2, TOP - 0.5), 0.055, "dark", seg=8, joint=False)
    for k in range(5):
        box((13.62, -0.16, 1.2 + k * 3.1), (0.18, 0.12, 0.06), "dark", bevel=0)
    for u in (4.42, 7.5, 12.5):
        limb((u, -0.2, 4.95), (u, -0.55, 5.1), 0.02, "black", seg=6, joint=False)
        cyl((u, -0.6, 4.98), 0.2, 0.2, "cafe_teal", seg=8, r2=0.05, bevel=0)
        cyl((u, -0.6, 4.875), 0.12, 0.012, "glow_lamp", seg=8, bevel=0)


def house():
    ups = [(x, z + 0.8) for z in FLOORS for x in (-5.7, -1.9, 1.9, 5.7)]
    kit.wall(-W, W, 4.6, TOP, "brick", [(x - 1.3, x + 1.3, z, z + 2.25) for (x, z) in ups])
    for i, (x, z) in enumerate(ups):
        loft_window(x, z, 2.6, 2.25, blind=(0, 0.25, 0, 0.5, 0.75, 0, 0, 0.25, 0, 0.5, 0, 0)[i], tilted=i in (3, 4, 10))
    for x in (-7.6, -3.8, 0, 3.8, 7.6):
        a, b = x - 0.35, x + 0.35
        a, b = (-W, -7.2) if x < -7 else (7.2, W) if x > 7 else (a, b)
        box(((a + b) / 2, -0.06, (4.65 + TOP - 0.6) / 2), (b - a, 0.12, TOP - 0.6 - 4.65), "brick", bevel=0)
    for z in FLOORS[1:]:
        for x in (-5.7, -1.9, 1.9, 5.7):
            box((x, -0.03, z + 0.1), (3.0 if abs(x) > 3 else 3.08, 0.06, 0.15), "stone", bevel=0)
    eaves(-W, W + 0.24, TOP)
    # the piers either side of the shop, and a riveted beam over it
    for s in (-1, 1):
        box((s * 7.5, 0.13, 2.35), (1.0, 0.5, 3.6), "brick", bevel=0)
        box((s * 7.5, 0.1, 0.35), (1.06, 0.6, 0.7), "stone", bevel=0.015)
        box((s * 7.5, 0.1, 3.98), (1.06, 0.6, 0.34), "stone", bevel=0.015)
        kit.solid(s * 7, 8.12 if s > 0 else -8, -0.2, 0.4, 4)
    box((0, 0.1, 4.4), (15.7, 0.3, 0.44), "dark", bevel=0)
    for z in (4.17, 4.63):
        box((0, 0.03, z), (15.9, 0.5, 0.05), "dark", bevel=0)
    for k in range(21):
        x = -7.5 + k * 0.75
        if k % 5 == 0:
            box((x, -0.065, 4.4), (0.2, 0.03, 0.34), "dark", bevel=0)
        else:
            stud(x, -0.05, 4.4, 0.045, "dark")
    box((8.02, 0.1, 4.4), (0.3, 0.62, 0.52), "stone", bevel=0.015)
    # the side of the neighbour and the back
    box((-W + 0.15, D / 2 + 0.17, TOP / 2), (0.3, D - 0.35, TOP), "brick", bevel=0)
    box((0, D - 0.15, TOP / 2), (2 * W - 0.7, 0.3, TOP), "brick", bevel=0)
    # a floor over the shop, and a wall behind it, so that nobody looks up into an empty house
    box((0, D / 2, 4.3), (15.2, D - 0.9, 0.2), "dark", bevel=0)
    box((0, 3.6, 2.1), (15.2, 0.1, 4.2), "dark", bevel=0)
    with kit.placed(W, 0, 0, SIDE):
        avenue_side()
    # the roof
    t, p = TOP + 0.3, PARAPET
    box((0, D / 2, TOP - 0.05), (2 * W - 0.4, D - 0.4, 0.3), "gravel", bevel=0)
    for (cx, cy, sx, sy) in ((0, 0.15, 2 * W, 0.3), (0, D - 0.15, 2 * W, 0.3), (-W + 0.15, D / 2, 0.3, D - 0.6), (W - 0.15, D / 2, 0.3, D - 0.6)):
        box((cx, cy, TOP + p / 2 + 0.1), (sx, sy, p + 0.2), "brick", bevel=0)
        box((cx, cy, TOP + p + 0.24), (sx + (0.14 if sx > 1 else 0.14), sy + 0.14, 0.09), "stone", bevel=0)
    box((0, 0.1, t + 1.0), (4.6, 0.36, 1.1), "brick", bevel=0)
    box((0, 0.08, t + 1.6), (4.9, 0.5, 0.12), "stone", bevel=0.012)
    box((0, -0.1, t + 0.98), (3.9, 0.06, 0.72), "stone", bevel=0.012)
    kit.letters("MORROW 1908", (0, -0.14, t + 0.98), 0.6, "dark", "tall", deep=0, wide=3.6)
    water_tank(4.7, 5.2, TOP + 0.1)
    box((-3.5, 9.5, TOP + 1.35), (3.4, 4.2, 2.5), "brick", bevel=0)  # the head of the stairs
    box((-3.5, 9.5, TOP + 2.65), (3.7, 4.5, 0.12), "dark", bevel=0)
    box((-3.5, 7.37, TOP + 1.2), (1.0, 0.06, 2.1), "cafe_teal", bevel=0)
    for (x, y) in ((1.5, 10.5), (3.6, 13)):
        box((x, y, TOP + 0.75), (1.5, 1.0, 1.1), "dark", bevel=0)
        cyl((x, y, TOP + 1.33), 0.36, 0.06, "black", seg=12, bevel=0)
    for (x, y, h) in ((-6.6, 3.2, 1.7), (-6.1, 3.2, 1.3), (6.9, 12.5, 1.8)):
        cyl((x, y, TOP + h / 2), 0.12, h, "dark", seg=8, bevel=0)
        cyl((x, y, TOP + h + 0.1), 0.2, 0.14, "dark", seg=8, r2=0.05, bevel=0)
    fire_escape(-3.45, 3.45, [z + 0.12 for z in FLOORS])
    for (x, z, h) in ((-0.5, FLOORS[0], 0.7), (2.9, FLOORS[1], 0.75)):  # somebody's garden
        cyl((x, -0.4, z + 0.3), 0.13, 0.28, "cafe_rust", seg=8, r2=0.17, bevel=0)
        for k in range(3):
            sphere((x + 0.12 * math.cos(k * 2.1), -0.4 + 0.12 * math.sin(k * 2.1), z + 0.5 + h * k / 5), 0.22 - k * 0.02, "foliage", seg=5)
    kit.solid(-W, W + 0.12, 0.0, D, 4)  # with the piers on the avenue


# ---------------------------------------------------------------- the coffee shop's things

def cup(x, y, z, m="white", r=0.045, h=0.075, saucer=False):
    cyl((x, y, z + h / 2 + 0.005), r * 0.75, h, m, seg=8, r2=r, bevel=0)
    if saucer:
        cyl((x, y, z + 0.006), r * 1.7, 0.012, m, seg=10, bevel=0)


def paper_cup(x, y, z, name="", h=0.26, sleeve="cafe_milk", m="white", lid="black", ink="black"):
    """A cup to take away with a name on a label. h from 0.12 (a real one) to a shop window's 1 m."""
    r = h * 0.34
    cyl((x, y, z + h * 0.46), r * 0.74, h * 0.92, m, seg=16, r2=r, bevel=0)
    cyl((x, y, z + h * 0.47), r * 0.83, h * 0.42, sleeve, seg=16, r2=r * 0.94, bevel=0)
    cyl((x, y, z + h * 0.94), r * 1.07, h * 0.06, lid, seg=16, bevel=0)
    cyl((x, y, z + h * 0.985), r * 0.92, h * 0.05, lid, seg=16, r2=r * 0.86, bevel=0)
    if name:
        lines = name.count("\n") + 1
        box((x, y - r * 0.93, z + h * 0.47), (h * 0.56, h * 0.03, h * 0.3), "paper", bevel=0)
        kit.letters(name, (x, y - r * 0.93 - h * 0.015 - 0.005, z + h * 0.47), h * 0.23 / lines ** 0.6, ink, "tall", deep=0, wide=h * 0.51)


def espresso_machine(x, y, z, w=0.95):
    """Two groups, its back to the street, cups warming on top."""
    box((x, y, z + 0.07), (w, 0.5, 0.1), "black", bevel=0.01)
    box((x, y - 0.06, z + 0.33), (w, 0.34, 0.36), "tape_red", bevel=0.04)
    box((x, y - 0.235, z + 0.33), (w * 0.72, 0.012, 0.2), "steel", bevel=0)
    box((x, y, z + 0.53), (w + 0.04, 0.5, 0.05), "steel", bevel=0.012)
    for s in (-1, 1):
        cyl((x + s * w * 0.22, y + 0.18, z + 0.4), 0.045, 0.1, "steel", seg=10, bevel=0)
        limb((x + s * w * 0.22, y + 0.2, z + 0.35), (x + s * w * 0.22, y + 0.4, z + 0.33), 0.016, "black", seg=6, joint=False)
        limb((x + s * w * 0.46, y + 0.16, z + 0.46), (x + s * w * 0.5, y + 0.24, z + 0.16), 0.01, "steel", seg=5, joint=False)
    for k in range(10):
        cup(x - w * 0.42 + (k % 5) * w * 0.21, y - 0.12 + 0.2 * (k // 5), z + 0.555, ("white", "cafe_cream", "cafe_rust")[k % 3])
    sphere((x, y - 0.06, z + 0.6), 0.06, "brass", scale=(1, 1, 0.7), seg=8)


def grinder(x, y, z):
    box((x, y, z + 0.17), (0.17, 0.24, 0.3), "black", bevel=0.02)
    cyl((x, y, z + 0.42), 0.05, 0.2, "leather", seg=10, r2=0.1, bevel=0)
    cyl((x, y, z + 0.54), 0.105, 0.03, "black", seg=10, bevel=0)


def cake_case(x, y, z, w=1.3, full=True):
    box((x, y, z + 0.03), (w, 0.46, 0.04), "wood", bevel=0)
    box((x, y, z + 0.44), (w, 0.46, 0.03), "wood", bevel=0)
    box((x, y - 0.21, z + 0.24), (w - 0.02, 0.01, 0.38), "glass", bevel=0)
    for s in (-1, 1):
        box((x + s * (w / 2 - 0.02), y, z + 0.24), (0.025, 0.44, 0.38), "brass", bevel=0)
    n = int(w / 0.22)
    for k in range(n if full else 1):
        xx = x - w / 2 + 0.16 + k * (w - 0.3) / max(1, n - 1)
        if k % 3 == 2:
            torus((xx, y - 0.02, z + 0.09), 0.055, 0.028, "cafe_milk", seg=10, sides=5)
        else:
            cyl((xx, y - 0.02, z + 0.095), 0.07, 0.09, ("cafe_milk", "leather")[k % 2], seg=8, r2=0.085, bevel=0)
            sphere((xx, y - 0.02, z + 0.15), 0.07, ("cafe_cream", "tape_red")[k % 2], scale=(1, 1, 0.6), seg=6)


def pendant(x, y, z=2.55, top=3.25, m="cafe_rust"):
    limb((x, y, z), (x, y, top), 0.008, "black", seg=5, joint=False)
    cyl((x, y, z), 0.2, 0.2, m, seg=14, r2=0.05, bevel=0)
    sphere((x, y, z - 0.09), 0.065, "glow_lamp", seg=8)


def armchair(x, y, turn=0.0, m="leather"):
    """Low, deep and worn. Its back is towards +Y before it is turned."""
    with kit.placed(x, y, 0, turn):
        box((0, 0, 0.26), (0.62, 0.62, 0.26), m, bevel=0.04)
        box((0, -0.04, 0.42), (0.54, 0.56, 0.13), m, bevel=0.05)
        box((0, 0.33, 0.58), (0.8, 0.2, 0.72), m, bevel=0.08, rot=(-0.15, 0, 0))
        for s in (-1, 1):
            box((s * 0.37, 0, 0.36), (0.17, 0.72, 0.48), m, bevel=0.06)
            for yy in (-0.26, 0.28):
                cyl((s * 0.33, yy, 0.06), 0.025, 0.12, "wood", seg=6, bevel=0)


def ladder_chair(x, y, turn=0.0, m="wood"):
    """A kitchen chair with three rungs in its back, which is towards +Y before it is turned."""
    with kit.placed(x, y, 0, turn):
        box((0, 0, 0.45), (0.42, 0.4, 0.035), m, bevel=0.008)
        for s in (-1, 1):
            box((s * 0.18, -0.17, 0.22), (0.035, 0.035, 0.44), m, bevel=0)
            box((s * 0.18, 0.18, 0.47), (0.035, 0.035, 0.94), m, bevel=0)
            box((s * 0.18, 0, 0.2), (0.02, 0.34, 0.025), m, bevel=0)
        for z in (0.6, 0.74, 0.88):
            box((0, 0.18, z), (0.34, 0.018, 0.07), m, bevel=0)


def stool(x, y, m="wood", h=0.74, legs="black"):
    cyl((x, y, h), 0.17, 0.04, m, seg=14, bevel=0.008)
    for k in range(4):
        a = math.pi / 4 + k * math.pi / 2
        limb((x + 0.2 * math.cos(a), y + 0.2 * math.sin(a), 0), (x + 0.1 * math.cos(a), y + 0.1 * math.sin(a), h), 0.013, legs, seg=5, joint=False)
    torus((x, y, 0.26), 0.165, 0.01, legs, seg=12, sides=4)


def bay_tree(x, y, h=1.35, pot="cafe_rust"):
    """A clipped little tree in a pot, as they stand beside doors."""
    cyl((x, y, 0.2), 0.16, 0.4, pot, r2=0.22, seg=12, bevel=0)
    cyl((x, y, 0.42), 0.235, 0.06, pot, seg=12, bevel=0)
    cyl((x, y, 0.65), 0.02, 0.5, "wood", seg=5, bevel=0)
    for k in range(9):
        a, up = k * 2.4, (k + 0.5) / 9
        r = 0.15 * math.sqrt(max(0.0, 1 - (2 * up - 1) ** 2))
        sphere((x + r * math.cos(a), y + r * math.sin(a), h - 0.52 + 0.5 * up), 0.165, "foliage", scale=(1, 1, 0.9), seg=6)


def bench(x, y, w=1.7, m="wood"):
    for k in range(3):
        box((x, y - 0.14 + k * 0.14, 0.45), (w, 0.12, 0.035), m, bevel=0.005)
    for s in (-1, 1):
        box((x + s * (w / 2 - 0.2), y, 0.215), (0.05, 0.36, 0.43), "black", bevel=0)
    kit.solid(x - w / 2, x + w / 2, y - 0.21, y + 0.21, 0.5)


def noticeboard(x, y, z, notes, w=2.7, h=1.35):
    """A cork board full of paper. notes: (dx, dz, w, h, material, words)."""
    box((x, y, z), (w, 0.03, h), "cafe_milk", bevel=0)
    for s in (-1, 1):
        box((x, y - 0.01, z + s * h / 2), (w + 0.1, 0.05, 0.06), "wood", bevel=0)
        box((x + s * w / 2, y - 0.01, z), (0.06, 0.05, h), "wood", bevel=0)
    for k, (dx, dz, nw, nh, m, words) in enumerate(notes):
        with kit.placed(x + dx, y - 0.02 - 0.003 * (k % 3), z + dz):
            tilt = (0.04, -0.06, 0.02, -0.03, 0.07)[k % 5]
            box((0, 0, 0), (nw, 0.004, nh), m, bevel=0, rot=(0, tilt, 0))
            sphere((0, -0.008, nh / 2 - 0.03), 0.018, "tape_red", seg=6)
            if words:
                o = kit.letters(words, (0, -0.005, -0.01), nh * 0.62 / (words.count("\n") + 1), "black", "tall", deep=0, wide=nw * 0.88)
                o.rotation_euler[1] = tilt


def swan_lamp(x, y=-0.14, z=3.98):
    """A lamp on a bent arm over a shop's sign."""
    limb((x, y, z), (x, y - 0.42, z + 0.06), 0.014, "brass", seg=6, joint=False)
    cyl((x, y - 0.46, z), 0.12, 0.13, "cafe_rust", seg=10, r2=0.04, bevel=0)
    cyl((x, y - 0.46, z - 0.068), 0.08, 0.01, "glow_lamp", seg=8, bevel=0)


DOOR = 0.2


def old_front(words="THE DAILY GRIND"):
    """The wooden front of the coffee shop, which outlives it by some weeks."""
    kit.shopfront(-7, 7, door=DOOR, frame="cafe_teal", riser="cafe_teal", y=0.12, h=3.25, panes=4)
    d0, d1 = DOOR - 0.58, DOOR + 0.58
    for a, b in ((-7, d0), (d1, 7)):
        for k in range(4):  # panels in the riser
            w = (b - a) / 4
            box((a + (k + 0.5) * w, 0.045, 0.27), (w - 0.24, 0.02, 0.28), "cafe_teal", bevel=0.008)
        for k in range(1, 16):  # small panes over the big ones
            if k % 4:
                box((a + k * (b - a) / 16, 0.12, 2.85), (0.03, 0.06, 0.76), "cafe_teal", bevel=0)
    kit.fascia("", -7, 7, 3.3, "cafe_teal", "cafe_cream", h=0.78, trim="brass")
    kit.letters(words, (0, -0.146, 3.69), 0.7, "cafe_cream", "serif", deep=0)
    for x, side in ((-5.0, "COFFEE AND CAKE"), (5.0, "SINCE 1993, SLOWLY")):
        kit.letters(side, (x, -0.146, 3.67), 0.24, "brass", "tall", deep=0)
    box((0, 0.16, 3.29), (14, 0.2, 0.09), "cafe_teal", bevel=0)


def daily_grind():
    kit.shop_room(-7, 7, floor="wood", walls="brick", ceiling="cafe_cream")
    old_front()
    for x in (-5.2, -1.8, 1.8, 5.2):
        swan_lamp(x)
    # the bar
    kit.counter(4.3, 1.75, 4.8, front="wood", top="wood")
    for k in range(6):
        box((2.3 + k * 0.8, 1.39, 0.55), (0.62, 0.02, 0.7), "cafe_teal", bevel=0)
    espresso_machine(3.75, 1.8, 1.095)
    grinder(3.02, 1.8, 1.095)
    cake_case(5.4, 1.75, 1.095)
    box((2.35, 1.8, 1.24), (0.3, 0.3, 0.26), "cafe_cream", bevel=0.03)  # the till
    box((2.35, 1.72, 1.42), (0.28, 0.04, 0.14), "black", bevel=0, rot=(-0.3, 0, 0))
    cyl((2.72, 1.5, 1.19), 0.06, 0.17, "glass", seg=10, bevel=0)
    cyl((2.72, 1.5, 1.12), 0.05, 0.05, "brass", seg=8, bevel=0)
    for x in (2.7, 4.9):
        for j, z in enumerate(kit.shelves(x, 2.97, 1.9, h=1.6, n=4)[1:]):
            for k in range(6):
                xx = x - 0.75 + k * 0.3
                if (j + k) % 3 == 0:
                    box((xx, 2.95, z + 0.13), (0.17, 0.12, 0.26), ("cafe_milk", "cafe_rust")[k % 2], bevel=0)  # bags of beans
                else:
                    cup(xx, 2.93, z, ("white", "tape_red", "cafe_cream", "brass")[(k + j) % 4], 0.055, 0.1)
    kit.board("COFFEE  3.00\nGOOD COFFEE  3.50\nLISTENING  FREE", (3.8, 3.1, 2.16), 3.9, 0.86, "black", "white", "tall", size=0.27, frame="wood")
    # the room: nothing matches
    notes = [(-1.0, 0.32, 0.6, 0.55, "paper", "BAND\nNEEDS\nDRUMMER"), (-0.25, 0.3, 0.62, 0.5, "cafe_cream", "DRUMMER\nNEEDS\nBAND"),
             (0.95, 0.26, 0.58, 0.62, "paper", "LOST CAT\nHE KNOWS\nWHAT HE\nDID"), (0.4, 0.38, 0.4, 0.42, "cafe_cream", "ROOM\nTO LET"),
             (-0.95, -0.33, 0.7, 0.42, "cafe_cream", "LEARN\nTO TYPE"), (-0.15, -0.3, 0.56, 0.52, "paper", "HUMAN\nSEEKS\nSAME"),
             (0.52, -0.34, 0.42, 0.36, "cafe_cream", "CHESS\nTUES"), (1.02, -0.36, 0.4, 0.4, "paper", "YOGA\n(LOUD)")]
    noticeboard(-4.5, 3.12, 2.05, notes)
    armchair(-6.2, 2.3, 0.7)
    cyl((-5.35, 1.9, 0.42), 0.27, 0.04, "wood", seg=14, bevel=0)
    cyl((-5.35, 1.9, 0.21), 0.05, 0.42, "black", seg=8, bevel=0)
    cup(-5.4, 1.85, 0.44, "tape_red", saucer=True)
    armchair(-4.4, 2.35, -0.6, "cafe_rust")
    cyl((-6.7, 2.95, 0.8), 0.015, 1.6, "brass", seg=6, bevel=0)  # a standing lamp
    cyl((-6.7, 2.95, 1.65), 0.2, 0.26, "cafe_cream", seg=12, r2=0.12, bevel=0)
    kit.cafe_table(-2.3, 1.7, m="wood")
    ladder_chair(-2.95, 1.7, 1.4, "cafe_milk")
    kit.bistro_chair(-1.65, 1.75, -1.7, m="tape_red")
    cup(-2.4, 1.62, 0.75, saucer=True)
    cup(-2.15, 1.8, 0.75, "cafe_rust", saucer=True)
    # books that were left here, and stayed
    z3 = kit.shelves(-1.75, 3.0, 1.3, h=2.1, n=5, d=0.26)
    for j, z in enumerate(z3[:4]):
        x = -2.34
        for k in range(8):
            w, h = 0.06 + 0.035 * ((k * 5 + j) % 4), 0.26 + 0.04 * ((k * 3 + j) % 4)
            if (k + 2 * j) % 7:
                slab((x + w / 2, 2.98, z + h / 2), (w - 0.008, 0.18, h), ("tape_red", "cafe_cream", "cafe_teal", "cafe_rust", "leather")[(k * 2 + j) % 5], "flrt")
            x += w + 0.01
    # a bar along the window, with odd stools
    box((-5.0, 0.52, 1.02), (3.6, 0.42, 0.05), "wood", bevel=0.008)
    for x in (-6.7, -5.0, -3.3):
        box((x, 0.5, 0.5), (0.05, 0.34, 1.0), "black", bevel=0)
    for x, m in ((-6.1, "wood"), (-5.3, "tape_red"), (-4.0, "cafe_milk")):
        stool(x, 0.98, m)
    cup(-6.0, 0.5, 1.045, "tape_red", saucer=True)
    cup(-4.2, 0.55, 1.045, saucer=True)
    box((-5.2, 0.52, 1.06), (0.34, 0.24, 0.02), "steel", bevel=0)  # somebody's laptop: a novel, no doubt
    box((-5.2, 0.4, 1.17), (0.34, 0.015, 0.22), "steel", bevel=0, rot=(0.25, 0, 0))
    box((-3.55, 0.55, 1.09), (0.24, 0.17, 0.08), "tape_red", bevel=0)
    for x in (-6.0, -4.2, -2.3, 2.4, 4.0, 5.6):
        pendant(x, 1.35 if x > 0 else 1.5, m="cafe_rust" if x > 0 else "brass")
    kit.poster("WIFI PASSWORD:\nBUYACOFFEE", 1.68, 1.82, 1.2, 0.62, "cafe_cream", "cafe_teal", y=0.1, font="tall", size=0.24)
    # the pavement
    for x, sort in ((-5.6, 0), (-3.1, 1)):
        kit.cafe_table(x, -1.05, m=("cafe_cream", "wood")[sort])
        cup(x - 0.1, -1.0, 0.75, saucer=True)
        cup(x + 0.12, -1.12, 0.75, "tape_red", saucer=True)
        kit.solid(x - 0.85, x + 0.85, -1.4, -0.75, 0.8)
    kit.bistro_chair(-6.22, -1.05, math.pi / 2, m="cafe_rust")
    ladder_chair(-4.95, -1.05, -math.pi / 2 - 0.2, "wood")
    ladder_chair(-3.75, -1.05, math.pi / 2 + 0.2, "tape_red")
    kit.bistro_chair(-2.48, -1.05, -math.pi / 2, m="cafe_cream")
    bench(4.6, -0.42)
    for x in (3.2, 6.1):
        bay_tree(x, -0.45)
        kit.solid(x - 0.25, x + 0.25, -0.7, -0.2, 1)
    kit.sandwich_board(1.7, -1.05, "TODAY'S\nSPECIAL:\nEYE\nCONTACT", turn=0.12, font="tall")
    kit.person(4.45, 2.45)
    kit.person(1.35, 1.75, math.pi / 2)


def closing():
    kit.shop_room(-7, 7, floor="wood", walls="brick", ceiling="cafe_cream", rows=1)
    old_front("THE DAILY GRI  D")
    # the letter that came down
    box((5.9, -0.1, 0.03), (0.9, 0.16, 0.05), "cafe_milk", bevel=0)
    o = kit.letters("N", (5.9, -0.1, 0.36), 0.8, "cafe_cream", "serif", deep=0.03)
    o.rotation_euler[0] -= 0.12
    o.rotation_euler[1] = 0.12
    kit.solid(5.45, 6.35, -0.2, 0.05, 0.7)
    for x in (-5.2, 1.8):
        swan_lamp(x)
    kit.counter(4.3, 1.75, 4.8, front="wood", top="wood")
    for k in range(6):
        box((2.3 + k * 0.8, 1.39, 0.55), (0.62, 0.02, 0.7), "cafe_teal", bevel=0)
    espresso_machine(3.75, 1.8, 1.095)
    kit.board("SOLD", (3.75, 1.5, 1.42), 0.5, 0.24, "tape_red", "white", "tall", y_deep=0.02)
    cake_case(5.4, 1.75, 1.095, full=False)
    for x in (2.7, 4.9):
        zs = kit.shelves(x, 2.97, 1.9, h=1.6, n=4)
        cup(x - 0.5, 2.93, zs[2], "tape_red", 0.055, 0.1)
        cup(x + 0.3, 2.93, zs[3], "white", 0.055, 0.1)
    kit.board("COFFEE  3.00\nGOODBYES  FREE", (3.8, 3.1, 2.16), 3.9, 0.86, "black", "white", "tall", size=0.33, frame="wood")
    noticeboard(-4.5, 3.12, 2.05, [(-0.9, 0.3, 0.62, 0.5, "cafe_cream", "DRUMMER\nSTILL\nNEEDS\nBAND"), (0.1, 0.1, 1.0, 0.7, "paper", "CAFE\nNEEDS\nCUSTOMERS"),
                                   (1.0, -0.3, 0.5, 0.45, "paper", "CAT IS\nBACK")])
    # chairs up on the tables
    for x, y, a, b in ((-4.9, 1.6, "cafe_milk", "tape_red"), (-2.3, 1.7, "wood", "cafe_cream")):
        kit.cafe_table(x, y, m="wood")
        for s, m in ((-1, a), (1, b)):
            with kit.placed(x + s * 0.12, y, 1.21, s * math.pi / 2):  # upside down, seat on the table
                box((0, 0, -0.44), (0.4, 0.36, 0.035), m, bevel=0)
                for sx in (-0.17, 0.17):
                    for sy in (-0.15, 0.15):
                        box((sx, sy, -0.21), (0.033, 0.033, 0.44), m, bevel=0)
                    box((sx, -0.17, -0.66), (0.033, 0.033, 0.44), m, bevel=0)
                for z in (-0.6, -0.74, -0.86):
                    box((0, -0.17, z), (0.32, 0.018, 0.06), m, bevel=0)
    for x in (-3.6, 3.2):
        pendant(x, 1.4)
    # what the window says
    kit.board("CLOSING\nOUR COFFEE TOOK 4 MINUTES\nSORRY", (-3.65, 0.03, 1.6), 3.1, 1.25, "cafe_cream", "cafe_rust", "tall", y_deep=0.03)
    kit.poster("COMING SOON\nLATTENCY\nCOFFEE IN 40 MS", 1.72, 1.75, 1.3, 1.05, "black", "glow_purple", y=0.1, font="tech", size=0.22)
    kit.poster("EVERYTHING\nMUST GO\n(WE ASKED\nTO STAY)", 6.22, 1.7, 1.2, 1.3, "cafe_cream", "black", y=0.1, font="tall", size=0.27)
    # brown paper over a pane
    box((3.11, 0.1, 1.49), (1.46, 0.01, 1.86), "cafe_milk", bevel=0)
    for x in (-6.2, -5.5):
        box((x, 0.7, 0.28), (0.55, 0.5, 0.5), "cafe_milk", bevel=0.01)
    box((-5.9, 0.7, 0.77), (0.5, 0.45, 0.42), "cafe_milk", bevel=0.01, rot=(0, 0, 0.2))
    # and on the pavement, what nobody bid for
    armchair(-5.7, -0.8, 0.35)
    kit.board("FREE", (-5.62, -0.93, 0.72), 0.5, 0.26, "cafe_milk", "black", "type", y_deep=0.015)
    kit.solid(-6.2, -5.2, -1.25, -0.3, 1)
    stool(-4.6, -0.7, "tape_red")
    kit.solid(-4.8, -4.4, -0.9, -0.5, 0.8)
    for (x, y, z, s, words) in ((3.5, -0.62, 0, 0.6, "MUGS"), (4.2, -0.6, 0, 0.54, "SPOONS"), (3.75, -0.6, 0.6, 0.5, "REGULARS")):
        box((x, y, z + s / 2), (s * 1.1, s, s), "cafe_milk", bevel=0.01)
        box((x, y, z + s + 0.002), (s * 1.1, 0.07, 0.004), "cafe_milk", bevel=0)
        kit.letters(words, (x, y - s / 2 - 0.004, z + s * 0.5), 0.14, "black", "type", deep=0, wide=s * 0.95)
    kit.solid(3.15, 4.5, -0.95, -0.3, 1.1)
    kit.sandwich_board(1.7, -1.05, "LAST CUP\nFREE REFILL\nWHILE HOPE\nLASTS", turn=0.12, font="tall")
    kit.person(4.45, 2.45)


# ---------------------------------------------------------------- what moved in

def robot_arm(x, y, z, who="arm", k=1.35, skin="cafe_lilac", joints="black"):
    """A barista of steel: it slides along its rail and nods while it pours. (x, y, z): the middle of the rail;
    k: its size, 1 reaches 1.4 m up."""
    box((x, y, z + 0.04), (2.6, 0.34, 0.08), "dark", bevel=0.01)
    for s in (-1, 1):
        box((x, y + s * 0.12, z + 0.1), (2.6, 0.05, 0.05), "steel", bevel=0)
        box((x + s * 1.3, y, z + 0.1), (0.06, 0.36, 0.2), "black", bevel=0.01)
    with part(f"move_slide_{who}", (x, y, z + 0.12)):
        box((x, y, z + 0.17), (0.6, 0.44, 0.1), "black", bevel=0.02)
        cyl((x, y, z + 0.22 + 0.12 * k), 0.2 * k, 0.24 * k, skin, seg=14, r2=0.15 * k, bevel=0.015)
        cyl((x, y, z + 0.22 + 0.25 * k), 0.155 * k, 0.03, "glow_purple", seg=14, bevel=0)
        sh, el = (x, y, z + 0.15 + 0.48 * k), (x + 0.5 * k, y + 0.06, z + 0.1 + 1.0 * k)
        cyl(sh, 0.15 * k, 0.36 * k, joints, axis="Y", seg=14, bevel=0.015)
        shapes.taper(sh, el, 0.115 * k, 0.09 * k, skin, seg=10)
        with part(f"move_nod_{who}", el):
            cyl(el, 0.125 * k, 0.3 * k, joints, axis="Y", seg=14, bevel=0.015)
            wx, wy, wz = x - 0.28 * k, y - 0.16 * k, z + 0.1 + 1.12 * k
            shapes.taper(el, (wx, wy, wz), 0.085 * k, 0.06 * k, skin, seg=10)
            cyl((wx, wy, wz), 0.08 * k, 0.2 * k, joints, axis="Y", seg=12, bevel=0.01)
            limb((wx, wy, wz), (wx, wy, wz - 0.24 * k), 0.05 * k, "steel", seg=10, joint=False)
            box((wx, wy, wz - 0.26 * k), (0.3, 0.14, 0.06), "black", bevel=0.01)
            for s in (-1, 1):
                box((wx + s * 0.135, wy, wz - 0.26 * k - 0.15), (0.03, 0.09, 0.26), "steel", bevel=0)
            paper_cup(wx, wy, wz - 0.26 * k - 0.4, h=0.34, sleeve="cafe_lilac")


def lattency():
    kit.shop_room(-7, 7, floor="slabs", walls="white", light="glow_cool", rows=3)
    kit.shopfront(-7, 7, door=DOOR, frame="black", riser="white", y=0.12, h=3.25, panes=3)
    kit.fascia("LATTENCY", -7, 7, 3.3, "black", "glow_purple", font="tech", h=0.8, size=0.74)
    box((0, 0.16, 3.29), (14, 0.2, 0.09), "black", bevel=0)
    box((0, -0.15, 3.32), (14, 0.03, 0.035), "glow_purple", bevel=0)
    kit.letters("COFFEE IN 40 MS", (-4.85, -0.155, 3.7), 0.27, "white", "tech", deep=0.01)
    kit.letters("FLAVOUR IN Q3", (5.05, -0.155, 3.7), 0.27, "white", "tech", deep=0.01)
    # the bar and its only employee
    box((3.6, 1.3, 0.53), (5.6, 0.6, 1.02), "white", bevel=0.03)
    box((3.6, 1.3, 1.06), (5.8, 0.7, 0.05), "black", bevel=0.01)
    box((3.6, 0.995, 0.14), (5.5, 0.02, 0.04), "glow_purple", bevel=0)
    kit.letters("NO TIPS. NO HANDS.", (3.6, 0.99, 0.64), 0.34, "cafe_lilac", "tech", deep=0.008, wide=5.0)
    box((2.4, 2.35, 0.55), (2.9, 0.5, 1.08), "white", bevel=0.02)
    robot_arm(2.4, 2.35, 1.09)
    for x, name in ((1.3, "BRAIN"), (1.95, "GERG"), (4.8, "ANNA (M)"), (5.45, "STEVEN'T"), (6.05, "HUMAN 4")):
        paper_cup(x, 1.22, 1.085, name, h=0.4, sleeve="cafe_lilac")
    # taps: the beans are in the cloud
    for x in (4.5, 5.6):
        box((x, 2.75, 0.78), (0.7, 0.55, 1.56), "steel", bevel=0.03)
        box((x, 2.465, 1.26), (0.5, 0.02, 0.5), "screen_purple", bevel=0)
        for k in range(3):
            box((x - 0.06 * k, 2.45, 1.4 - k * 0.13), (0.36 - 0.12 * k, 0.01, 0.05), "glow_purple", bevel=0)
    box((5.2, 3.1, 2.3), (3.3, 0.06, 1.3), "screen_purple", bevel=0)
    kit.letters("BRAIN, YOUR\nCOFFEE IS READY", (5.2, 3.06, 2.36), 0.3, "glow_cool", "tech", deep=0.005, wide=3.0)
    kit.letters("NOT BRAIN? YOU ARE NOW", (5.2, 3.06, 1.86), 0.24, "glow_purple", "tech", deep=0.005, wide=3.0)
    # cups as tall as children, with names it is sure of
    for x, name, z in ((-5.9, "BRAIN", 0.3), (-3.7, "JENNIFERN", 0.5), (-1.65, "KEVIN\n98% SURE", 0.3)):
        box((x, 1.0, z / 2 + 0.03), (1.0, 0.8, z), "white", bevel=0.03)
        box((x, 0.592, z - 0.05), (0.9, 0.012, 0.03), "glow_purple", bevel=0)
        paper_cup(x, 1.0, z + 0.03, name, h=1.25, sleeve="cafe_lilac")
    box((-3.8, 3.1, 2.36), (4.8, 0.06, 0.96), "screen_purple", bevel=0)
    kit.letters("AVERAGE WAIT  40 MS", (-3.8, 3.06, 2.5), 0.32, "glow_cool", "tech", deep=0.005, wide=4.4)
    kit.letters("AVERAGE CHAT  0 MS", (-3.8, 3.06, 2.12), 0.32, "glow_purple", "tech", deep=0.005, wide=4.4)
    with part("move_blink_open", (DOOR, 0.09, 1.7)):
        kit.letters("OPEN-ISH", (DOOR, 0.085, 1.7), 0.19, "glow_purple", "tech", deep=0, wide=0.76)
    # the pavement
    box((1.45, -0.75, 0.62), (0.42, 0.26, 1.24), "white", bevel=0.04)
    box((1.45, -0.75, 1.5), (0.56, 0.08, 0.42), "black", bevel=0.015, rot=(-0.25, 0, 0))
    o = kit.letters("TAP TO BE\nMISNAMED", (1.45, -0.806, 1.5), 0.13, "white", "tall", deep=0, wide=0.5)
    o.rotation_euler[0] -= 0.25
    box((1.45, -0.886, 0.8), (0.16, 0.01, 0.16), "glow_purple", bevel=0)
    box((1.45, -0.74, 1.27), (0.12, 0.05, 0.14), "black", bevel=0)
    kit.solid(1.15, 1.75, -0.92, -0.6, 1.5)
    kit.sandwich_board(5.6, -1.05, "NO SEATS\nSITTING\nADDS\nLATENCY", m="white", ink="black", font="plain", turn=0.1)
    # the bench has been optimised
    for x in (-5.6, -4.4, -3.2):
        cyl((x, -0.9, 0.45), 0.07, 0.9, "steel", seg=10, bevel=0.01)
        cyl((x, -0.9, 0.93), 0.17, 0.05, "cafe_lilac", seg=14, bevel=0.01)
        kit.solid(x - 0.15, x + 0.15, -1.05, -0.75, 0.95)
    kit.person(-2.2, -1.1, math.pi + 0.5)


MODELS = {
    "row_cafe": ("corner house: red-brick loft building with factory windows, a fire escape, a water tank and a painted advert on its side, 16 m wide", thrift(house)),
    "row_cafe_people": ("shop floor: a coffee shop with odd chairs, a noticeboard and two tables outside", thrift(daily_grind)),
    "row_cafe_closing": ("shop floor: the coffee shop's last weeks", thrift(closing)),
    "row_cafe_ai": ("shop floor: a start-up where a robot arm makes coffee in 40 ms", thrift(lattency)),
}
