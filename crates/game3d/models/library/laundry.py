"""A launderette in Runway Row, under a block of flats of the 1960s.

The house (`row_laundry`) has a staircase behind a concrete screen in the middle and two flats a floor, each with
a balcony that somebody lives on. `_people` is the launderette, `_closing` its last weeks, `_ai` a data centre
that dries shirts with what its racks blow out.

Pieces to use again: `garment`, `cloth`, `bicycle`, `dish`, `washer`, `dryer`, `plastic_chair`, `basket`, `trolley`,
`gpu_rack`, `drum_sign`.
"""
import math

import bmesh
import bpy
from mathutils import Vector

from library import kit
from shapes import Ctx, _link, _obj, box, cyl, limb, part, sphere, torus

FLAT = {
    "laundry_blue": ((0.10, 0.33, 0.52), 0.0, 0.4),
    "laundry_cream": ((0.88, 0.85, 0.74), 0.0, 0.35),
    "laundry_orange": ((0.88, 0.40, 0.11), 0.0, 0.4),
    "laundry_mint": ((0.50, 0.74, 0.66), 0.0, 0.6),
    "laundry_pink": ((0.86, 0.52, 0.52), 0.0, 0.75),
}
W, D = 8.0, 18.0
FLOORS = (4.8, 7.6, 10.4, 13.2)  # where the floors over the shop begin
TOP = 16.0


# ---------------------------------------------------------------- shapes of its own

def mesh(verts, faces, m, at=(0, 0, 0), rot=None, smooth=False):
    me = bpy.data.meshes.new("mesh")
    me.from_pydata(verts, [], faces)
    o = bpy.data.objects.new("mesh", me)
    o.location = at
    if rot:
        o.rotation_euler = rot
    return _link(o, m, 0, smooth=smooth)


def quads(rects, y, m):
    """Flat rectangles (x0, x1, z0, z1) that face -Y, all in one: joints between tiles, stripes, lights."""
    v, f = [], []
    for (x0, x1, z0, z1) in rects:
        n = len(v)
        v += [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]
        f.append((n, n + 1, n + 2, n + 3))
    return mesh(v, f, m)


def bars(sticks, m):
    """Thin square rods (x, y, z0, z1, width), all in one, open at both ends: railings, screens."""
    v, f = [], []
    for (x, y, z0, z1, w) in sticks:
        n, h = len(v), w / 2
        v += [(x + a * h, y + b * h, z) for z in (z0, z1) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        f += [(n + k, n + (k + 1) % 4, n + (k + 1) % 4 + 4, n + k + 4) for k in range(4)]
    return mesh(v, f, m)


def disc(x, y, z, r, m, seg=14):
    """A round plate that faces -Y."""
    return mesh([(r * math.cos(k * math.tau / seg), 0, r * math.sin(k * math.tau / seg)) for k in range(seg)], [tuple(range(seg))], m, (x, y, z))


def ring(x, y, z, r, wide, high, m, seg=16):
    """A round frame on a wall that faces -Y: r is the middle of its rim, `high` how far it stands out."""
    v, f = [], []
    for q, d in ((r + wide, 0), (r + wide * 0.35, -high), (r - wide * 0.35, -high), (r - wide, 0)):
        v += [(q * math.cos(k * math.tau / seg), d, q * math.sin(k * math.tau / seg)) for k in range(seg)]
    for b in range(3):
        f += [(b * seg + k, b * seg + (k + 1) % seg, (b + 1) * seg + (k + 1) % seg, (b + 1) * seg + k) for k in range(seg)]
    return mesh(v, f, m, (x, y, z), smooth=True)


def leafy(x, y, z, r, scale=(1, 1, 1), m="foliage"):
    """A tuft of leaves for a balcony: seen from the street it needs no more corners than this."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=r)
    o = _obj(bm, "tuft")
    o.location, o.scale = (x, y, z), scale
    return _link(o, m, 0, smooth=True)


def words(text, c, size, m, font="plain", wide=None, curve=1):
    """Flat printed letters with few corners."""
    o = kit.letters(text, c, size, m, font, deep=0.002, wide=wide)
    o.data.resolution_u = curve
    return o


def notice(text, x, z, w, h, m, ink, y, size, font="narrow"):
    """A sheet of paper with words that cost little."""
    box((x, y - 0.006, z), (w, 0.008, h), m, bevel=0)
    words(text, (x, y - 0.014, z), size, ink, font, wide=w * 0.88)


def swap(**colours):
    """Pieces of the kit in our own colours: every material more is one more thing to draw."""
    for o in Ctx.collection.objects:
        key = o.data.materials[0].name
        if key in colours:
            o.data.materials[0] = Ctx.material(colours[key])


def casement(x, z, w, h, deep=0.2, m="white", pane="window"):
    """A window with two sashes for a hole in a wall (bottom middle at x, z), at a third of the price of kit.window."""
    f, y = 0.075, deep - 0.05
    quads([(x - w / 2, x + w / 2, z, z + h)], deep, pane)
    v = [(x + a * (w / 2 - d), yy, z + h / 2 + b * (h / 2 - d)) for d, yy in ((0, y), (f, y), (f, deep)) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    mesh(v, [(q * 4 + k, q * 4 + (k + 1) % 4, q * 4 + (k + 1) % 4 + 4, q * 4 + k + 4) for q in range(2) for k in range(4)], m)
    bars([(x, y + 0.02, z, z + h, 0.08)], m)


def tiled(x0, x1, z0, z1, y, m="laundry_cream", joint="gravel", size=0.3, thick=0.1):
    """A panel of square tiles whose face is at y."""
    box(((x0 + x1) / 2, y + thick / 2, (z0 + z1) / 2), (x1 - x0, thick, z1 - z0), m, bevel=0)
    nx, nz = max(1, round((x1 - x0) / size)), max(1, round((z1 - z0) / size))
    t = 0.007
    rects = [(x0 + k * (x1 - x0) / nx - t, x0 + k * (x1 - x0) / nx + t, z0, z1) for k in range(1, nx)]
    rects += [(x0, x1, z0 + k * (z1 - z0) / nz - t, z0 + k * (z1 - z0) / nz + t) for k in range(1, nz)]
    if rects:
        quads(rects, y - 0.008, joint)


OUTLINES = {  # half of each, from the middle of the neck or waist round to the middle of the hem
    "shirt": [(0, -0.06), (0.09, 0), (0.2, -0.03), (0.41, -0.24), (0.31, -0.34), (0.23, -0.24), (0.24, -0.7), (0, -0.72)],
    "vest": [(0, -0.14), (0.08, -0.1), (0.1, 0), (0.15, 0), (0.17, -0.2), (0.22, -0.26), (0.22, -0.68), (0, -0.7)],
    "trousers": [(0, 0), (0.2, 0), (0.23, -0.4), (0.2, -0.98), (0.07, -0.98), (0.03, -0.42), (0, -0.38)],
}


def garment(kind, x, y, z, m, turn=0.0, blow=0.0, size=1.0):
    """Something on a line at height z, flat to the street before it is turned; blow: how far (radians) the wind
    lifts it towards -Y. Kinds: shirt, vest, trousers, sock."""
    if kind == "sock":
        pts = [(0.05, 0), (0.05, -0.22), (0.2, -0.27), (0.21, -0.35), (0.02, -0.36), (-0.06, -0.3), (-0.05, 0)]
    else:
        half = OUTLINES[kind]
        pts = half + [(-px, pz) for px, pz in reversed(half) if px > 0]
    n, t = len(pts), 0.012
    v = [(px * size, s * t, pz * size) for s in (-1, 1) for px, pz in pts]
    f = [tuple(reversed(range(n))), tuple(range(n, 2 * n))] + [(k, (k + 1) % n, (k + 1) % n + n, k + n) for k in range(n)]
    o = mesh(v, f, m, (x, y, z), (-blow, 0, turn))
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(o.data)
    bm.free()
    return o


def cloth(x, y, z, w, h, m, waves=3, deep=0.03, n=12):
    """A sheet or towel hanging from z down, in soft folds that open towards the hem; seen from both sides."""
    v, f = [], []
    for side in (-1, 1):
        for row, share in ((0, 0.25), (1, 1.0)):
            for k in range(n + 1):
                v.append(((k / n - 0.5) * w, side * 0.006 + deep * share * math.sin(k / n * waves * math.tau), -h * row))
    c = n + 1
    for k in range(n):
        f.append((k + c, k + 1 + c, k + 1, k))
        f.append((k + 2 * c, k + 1 + 2 * c, k + 1 + 3 * c, k + 3 * c))
    return mesh(v, f, m, (x, y, z), smooth=True)


def strip(profile, w, thick, m):
    """A bent plate, w wide: profile is a list of (y, z)."""
    v, f = [], []
    pts = [Vector((0, *p)) for p in profile]
    for k, p in enumerate(pts):
        d = (pts[min(k + 1, len(pts) - 1)] - pts[max(k - 1, 0)]).normalized()
        off = Vector((0, -d.z, d.y)) * thick / 2
        for s in (-1, 1):
            for q in (p + off, p - off):
                v.append((s * w / 2, q.y, q.z))
    for k in range(len(pts) - 1):
        a, b = k * 4, k * 4 + 4
        f += [(a, a + 2, b + 2, b), (a + 1, b + 1, b + 3, a + 3), (a, b, b + 1, a + 1), (a + 2, a + 3, b + 3, b + 2)]
    e = len(v) - 4
    f += [(0, 1, 3, 2), (e, e + 2, e + 3, e + 1)]
    return mesh(v, f, m)


def plastic_chair(x, y, turn=0.0, m="laundry_orange", z=0.0):
    """A moulded chair on chrome legs; it faces -Y before it is turned."""
    with kit.placed(x, y, z, turn):
        strip([(-0.24, 0.42), (-0.2, 0.45), (0.1, 0.43), (0.18, 0.47), (0.22, 0.6), (0.27, 0.85)], 0.44, 0.02, m)
        for sx in (-0.17, 0.17):
            limb((sx, -0.12, 0.44), (sx * 1.2, -0.2, 0), 0.012, "steel", seg=5, joint=False)
            limb((sx, 0.1, 0.43), (sx * 1.2, 0.22, 0), 0.012, "steel", seg=5, joint=False)


def bicycle(x, y, z=0.0, turn=0.0, m="tape_red"):
    """A town bicycle, 1.7 m long, along X before it is turned; its wheels stand at z."""
    with kit.placed(x, y, z, turn):
        r = 0.33
        for wx in (-0.52, 0.52):
            torus((wx, 0, r), r - 0.02, 0.018, "black", axis="Y", seg=16, sides=4)
            for k in range(4):
                a = k * math.pi / 4
                c, s = math.cos(a) * (r - 0.03), math.sin(a) * (r - 0.03)
                limb((wx - c, 0, r - s), (wx + c, 0, r + s), 0.004, "steel", seg=3, joint=False)
        crank, seat, head = (-0.08, 0, 0.3), (-0.2, 0, 0.78), (0.36, 0, 0.8)
        for a, b in ((crank, seat), (crank, head), (seat, head), (crank, (-0.52, 0, r)), ((-0.18, 0, 0.7), (-0.52, 0, r)), ((0.34, 0, 0.92), (0.52, 0, r))):
            limb(a, b, 0.016, m, seg=6, joint=False)
        limb(seat, (-0.22, 0, 0.9), 0.012, "steel", seg=5, joint=False)
        box((-0.24, 0, 0.92), (0.26, 0.14, 0.05), "black", bevel=0.015)
        limb((0.3, -0.27, 0.98), (0.3, 0.27, 0.98), 0.012, "black", seg=5, joint=False)
        limb((0.3, 0, 0.98), (0.35, 0, 0.9), 0.012, "steel", seg=5, joint=False)
        cyl((-0.08, 0, 0.3), 0.085, 0.02, "steel", axis="Y", seg=10, bevel=0)


def dish(x, y, z, r=0.4, turn=0.0, up=0.45, m="plaster"):
    """A satellite dish on an arm; it looks towards -Y and up, and its bracket is behind it."""
    with kit.placed(x, y, z, turn):
        seg, rings = 14, ((0.0, 0.0), (0.55, 0.035), (1.0, 0.11))
        for side, name in ((0.0, m), (0.014, m)):
            v = [(0, side, 0)] + [(q * r * math.cos(k * math.tau / seg), side - d * r * 2.4, q * r * 1.08 * math.sin(k * math.tau / seg)) for q, d in rings[1:] for k in range(seg)]
            f = [(0, 1 + k, 1 + (k + 1) % seg) for k in range(seg)]
            f += [(1 + k, 1 + k + seg, 1 + (k + 1) % seg + seg, 1 + (k + 1) % seg) for k in range(seg)]
            if side:
                f = [tuple(reversed(q)) for q in f]
            mesh(v, f, name, rot=(-up, 0, 0), smooth=True)
        tip = (0, -0.42 * math.cos(up) * r / 0.4, 0.02)
        limb((0, -0.02, -r * 0.95), tip, 0.012, "dark", seg=5, joint=False)
        box(tip, (0.06, 0.12, 0.06), "dark", bevel=0)
        limb((0, 0.02, 0), (0, 0.16, -0.1), 0.02, "dark", seg=6, joint=False)
        limb((0, 0.16, -0.5), (0, 0.16, 0.0), 0.02, "dark", seg=6, joint=False)


# ---------------------------------------------------------------- the house

def aircon(x, y, z):
    """The outdoor half of an air conditioner, its back at y."""
    box((x, y - 0.17, z), (0.78, 0.28, 0.54), "white", bevel=0.015)
    cyl((x - 0.12, y - 0.315, z), 0.21, 0.02, "dark", axis="Y", seg=14, bevel=0)
    for k in range(-2, 3):
        box((x - 0.12, y - 0.33, z + k * 0.075), (0.4, 0.008, 0.012), "white", bevel=0)
    for s in (-1, 1):
        box((x + s * 0.28, y - 0.15, z - 0.29), (0.04, 0.32, 0.04), "dark", bevel=0)
    limb((x + 0.34, y - 0.03, z - 0.2), (x + 0.34, y - 0.03, z - 1.3), 0.018, "white", seg=5, joint=False)


def shutter(x, z, w, h, share, m="laundry_cream", y=0.12):
    """A roller blind of slats, let down over `share` of an opening."""
    low = h * share
    box((x, y, z + h - low / 2), (w - 0.12, 0.03, low), m, bevel=0)
    n = int(low / 0.09)
    quads([(x - w / 2 + 0.07, x + w / 2 - 0.07, z + h - k * 0.09 - 0.012, z + h - k * 0.09) for k in range(1, n)], y - 0.024, "gravel")


def balcony(s, z, life):
    """One flat's balcony: s = -1 or 1 is its side of the house, z its floor. `life` is what is on it."""
    x0, x1 = sorted((s * 1.75, s * 7.05))
    c, out = (x0 + x1) / 2, 1.12
    box((c, -out / 2 + 0.05, z - 0.09), (x1 - x0, out + 0.1, 0.18), "plaster", bevel=0)
    box((c, -out + 0.02, z - 0.2), (x1 - x0 - 0.02, 0.05, 0.05), "plaster", bevel=0)
    # a solid parapet towards the staircase, railings for the rest
    p0, p1 = sorted((s * 1.79, s * 3.9))
    box(((p0 + p1) / 2, -out + 0.06, z + 0.5), (p1 - p0, 0.07, 0.86), life.get("panel", "laundry_mint"), bevel=0)
    for px in (p0 + 0.02, p1, x1 - 0.04 if s > 0 else x0 + 0.04):
        box((px, -out + 0.06, z + 0.51), (0.045, 0.05, 1.02), "dark", bevel=0)
    r0, r1 = sorted((s * 3.9, s * 7.01))
    n = round((r1 - r0) / 0.15)
    sticks = [(r0 + k * (r1 - r0) / n, -out + 0.06) for k in range(1, n)] + [(px, -out + 0.06 + k * 0.177) for px in (x0 + 0.03, x1 - 0.03) for k in range(1, 6)]
    bars([(px, py, z + 0.09, z + 1.02, 0.02) for px, py in sticks], "dark")
    box(((r0 + r1) / 2, -out + 0.06, z + 0.09), (r1 - r0, 0.035, 0.035), "dark", bevel=0)
    box((c, -out + 0.06, z + 1.03), (x1 - x0 - 0.02, 0.07, 0.045), "dark", bevel=0)
    for px in (x0 + 0.03, x1 - 0.03):  # the ends
        for zz in (0.09, 1.03):
            box((px, -out / 2 + 0.03, z + zz), (0.04, out - 0.1, 0.04), "dark", bevel=0)
    # the glass door, the window with tiles round it
    dx, wx = s * 3.05, s * 5.6
    casement(dx, z + 0.02, 1.9, 2.2)
    casement(wx, z + 0.95, 1.7, 1.27)
    box((wx, 0.02, z + 0.9), (1.9, 0.3, 0.09), "plaster", bevel=0)
    for x, zz, w, h, share in ((dx, z + 0.02, 1.9, 2.2, life.get("door", 0)), (wx, z + 0.95, 1.7, 1.27, life.get("shut", 0))):
        if share:
            shutter(x, zz, w, h, share)
    tiled(wx - 1.05, wx + 1.05, z + 0.02, z + 0.84, -0.03)
    for sx in (-1, 1):
        box((wx + sx * 0.95, -0.01, z + 1.59), (0.2, 0.05, 1.5), "laundry_cream", bevel=0)
    life.get("things", lambda *a: None)(s, z, x0, x1)


def line_of(things, x0, x1, y, z):
    """A washing line from x0 to x1 with (kind, colour, share of the way) on it."""
    limb((x0, y, z), (x1, y, z), 0.006, "white", seg=4, joint=False)
    for kind, m, t in things:
        x = x0 + (x1 - x0) * t
        if kind == "towel":
            cloth(x, y, z + 0.005, 0.55, 0.95, m, waves=1.5, n=6)
        elif kind == "sheet":
            cloth(x, y, z + 0.005, 1.5, 1.15, m, waves=2.5)
        else:
            garment(kind, x, y, z, m)
        for d in (-0.13, 0.13) if kind != "sock" else (0,):
            bars([(x + d, y, z - 0.03, z + 0.05, 0.03)], "laundry_orange")


def pots(x, z, n, step=0.34, y=-0.85, tall=0.5):
    for k in range(n):
        h = tall * (0.8 + 0.35 * ((k * 7) % 3) / 2)
        cyl((x + k * step, y, z + 0.11), 0.09, 0.22, "laundry_orange", r2=0.13, seg=8, bevel=0)
        for j in range(3):
            a = j * 2.1 + k
            leafy(x + k * step + 0.07 * math.cos(a), y + 0.07 * math.sin(a), z + 0.3 + (h - 0.2) * j / 2, 0.17 - 0.02 * j, (1, 1, 1.2))


def hanging_green(x0, x1, z, y=-1.1):
    """A window box on a railing, with plants that trail down in front of it."""
    box(((x0 + x1) / 2, y + 0.15, z + 1.02 - 0.12), (x1 - x0, 0.16, 0.18), "laundry_orange", bevel=0)
    n = int((x1 - x0) / 0.26)
    for k in range(n):
        x = x0 + (k + 0.5) * (x1 - x0) / n
        leafy(x, y + 0.13, z + 1.06, 0.17)
        leafy(x, y + 0.015, z + 0.9 - 0.12 * (k * 5 % 3), 0.12, (0.9, 0.5, 1.9))


def lives():
    """What the eight flats have on their balconies, from the first floor up, left then right."""
    def laundry(s, z, x0, x1):
        line_of([("shirt", "white", 0.1), ("shirt", "laundry_pink", 0.27), ("trousers", "laundry_blue", 0.42), ("sock", "tape_red", 0.53),
                 ("towel", "laundry_mint", 0.65), ("shirt", "laundry_blue", 0.86)], x0 + 0.1, x1 - 0.1, -0.72, z + 2.12)
        pots(x0 + 0.3, z, 1)

    def cyclist(s, z, x0, x1):
        bicycle(x1 - 1.45, -0.72, z, 0.06)
        dish(x1 - 0.12, -0.88, z + 1.62, turn=0.35)
        limb((x1 - 0.06, -0.73, z + 0.2), (x1 - 0.06, -0.73, z + 1.5), 0.02, "dark", seg=6, joint=False)
        pots(x0 + 0.3, z, 2, tall=0.95)

    def gardener(s, z, x0, x1):
        hanging_green(x0 + 0.15, x1 - 0.15, z)
        pots(x0 + 0.35, z, 2, tall=1.25, y=-0.45)
        pots(x1 - 0.8, z, 2, tall=1.5, y=-0.45)

    def sunshade(s, z, x0, x1):
        kit.awning(x0 + 0.08, x1 - 0.08, z + 2.5, ("laundry_orange", "laundry_cream"), out=1.13, drop=0.62, stripes=14)
        plastic_chair(s * 5.2, -0.5, 0.3, "white", z)

    def bedding(s, z, x0, x1):
        cloth(s * 5.4, -1.115, z + 1.07, 1.9, 0.95, "laundry_pink", waves=2, deep=0.015)
        box((s * 5.4, -1.06, z + 1.08), (1.9, 0.12, 0.03), "laundry_pink", bevel=0)
        cloth(s * 6.6, -1.115, z + 1.07, 0.34, 0.6, "white", waves=1, deep=0.012, n=4)
        aircon(s * 4.3, 0, z + 0.36)

    def complaint(s, z, x0, x1):
        a, b = s * 5.45 - 1.45, s * 5.45 + 1.45
        cloth(s * 5.45, -1.135, z + 1.04, b - a, 0.95, "white", waves=2, deep=0.006)
        words("STILL WAITING\nFOR THE LIFT", (s * 5.45, -1.155, z + 0.57), 0.36, "tape_red", "tall", 2.6)
        plastic_chair(s * 2.7, -0.5, -0.4, "white", z)

    def sheets(s, z, x0, x1):
        line_of([("sheet", "white", 0.2), ("sheet", "laundry_cream", 0.53), ("vest", "white", 0.76), ("sock", "laundry_blue", 0.86), ("sock", "laundry_pink", 0.93)],
                x0 + 0.1, x1 - 0.1, -0.7, z + 2.12)

    def closed(s, z, x0, x1):
        aircon(s * 4.3, 0, z + 0.36)
        dish(x0 + 0.5, -0.7, z + 1.5, r=0.34, turn=0.35)
        limb((x0 + 0.44, -0.55, z), (x0 + 0.44, -0.55, z + 1.4), 0.02, "dark", seg=6, joint=False)
        pots(s * 5.5, z, 1, tall=0.9)

    return (({"things": laundry, "panel": "laundry_mint"}, {"things": cyclist, "shut": 0.35}),
            ({"things": gardener, "door": 0.3}, {"things": sunshade, "shut": 0.2}),
            ({"things": bedding, "shut": 0.5}, {"things": sheets, "door": 0.45}),
            ({"things": complaint, "shut": 0.15}, {"things": closed, "door": 1, "shut": 0.8}))


def roof():
    # kit.flat_roof without its overlaps: this parapet is pale, and its corners are seen from the street
    box((0, D / 2, TOP - 0.05), (15.6, D - 0.4, 0.2), "gravel", bevel=0)
    for cx, cy, sx, sy in ((0, 0.15, 16, 0.3), (0, D - 0.15, 16, 0.3), (-W + 0.15, D / 2, 0.3, D - 0.6), (W - 0.15, D / 2, 0.3, D - 0.6)):
        box((cx, cy, TOP + 0.25), (sx, sy, 0.5), "plaster", bevel=0)
        side = sx < 1
        box((cx, cy, TOP + 0.54), (sx + 0.1, sy - 0.1 if side else sy + 0.1, 0.09), "plaster", bevel=0)
    # the shed of the lift, its door, louvre and ladder
    box((-0.6, 7.2, TOP + 1.5), (4.2, 4.4, 3.0), "stucco_green", bevel=0)
    box((-0.6, 7.2, TOP + 3.06), (4.6, 4.8, 0.14), "plaster", bevel=0.01)
    box((-1.6, 4.97, TOP + 1.1), (0.95, 0.06, 2.0), "dark", bevel=0.01)
    box((0.4, 4.97, TOP + 1.9), (1.2, 0.06, 0.8), "dark", bevel=0)
    quads([(-0.16, 0.96, TOP + 1.56 + k * 0.12, TOP + 1.61 + k * 0.12) for k in range(6)], 4.92, "plaster")
    # aerials, each pointing at a transmitter of its own
    for x, y, base, h, turn in ((-1.9, 6.0, 3.1, 2.4, 0.3), (0.8, 5.6, 3.1, 1.7, -0.5), (5.2, 2.2, 0.05, 3.6, 0.2), (-5.6, 2.8, 0.05, 3.1, -0.3)):
        with kit.placed(x, y, TOP + base, turn):
            limb((0, 0, 0), (0, 0, h), 0.022, "dark", seg=5, joint=False)
            box((0, 0, h - 0.12), (1.3, 0.025, 0.025), "steel", bevel=0)
            for k in range(6):
                box((-0.58 + k * 0.22, 0, h - 0.1), (0.014, 0.62 - 0.05 * k, 0.014), "steel", bevel=0)
    # a water tank, vents, and somebody's sheets
    for sx in (-0.5, 0.5):
        box((4.6 + sx, 7.0, TOP + 0.35), (0.12, 1.3, 0.7), "dark", bevel=0)
    cyl((4.6, 7.0, TOP + 1.35), 0.75, 1.3, "white", seg=14, bevel=0)
    for x, y in ((-5.0, 9.0), (-4.2, 12.0), (3.0, 12.5)):
        cyl((x, y, TOP + 0.5), 0.14, 0.9, "steel", seg=8, bevel=0)
        cyl((x, y, TOP + 1.0), 0.24, 0.16, "steel", r2=0.06, seg=8, bevel=0)
    for x in (-6.6, -3.2):
        limb((x, 4.6, TOP), (x, 4.6, TOP + 1.9), 0.03, "dark", seg=6, joint=False)
    line_of([("sheet", "white", 0.26), ("sheet", "laundry_pink", 0.73)], -6.6, -3.2, 4.6, TOP + 1.85)


def house():
    holes = []
    for z in FLOORS:
        for s in (-1, 1):
            holes += [(s * 3.05 - 0.95, s * 3.05 + 0.95, z + 0.02, z + 2.22), (s * 5.6 - 0.85, s * 5.6 + 0.85, z + 0.95, z + 2.22)]
    for a, b in ((-W, -1.4), (1.4, W)):
        kit.wall(a, b, 4.6, TOP, "stucco_green", [h for h in holes if a < h[0] < b])
    for (l, r), z in zip(lives(), FLOORS):
        balcony(-1, z, l)
        balcony(1, z, r)
        for a, b in ((-W - 0.008, -7.05), (7.05, W + 0.008)):
            box(((a + b) / 2, -0.01, z - 0.09), (b - a, 0.1, 0.18), "plaster", bevel=0)
    # the staircase: tiles, and a screen of concrete fins with dark glass behind it
    a, b, low, high = -0.85, 0.85, 5.5, TOP - 1.0
    for x0, x1, z0, z1 in ((-1.55, a, 4.62, TOP), (b, 1.55, 4.62, TOP), (a, b, 4.62, low), (a, b, high, TOP)):
        tiled(x0, x1, z0, z1, -0.2, thick=0.6)
    box((0, 0.22, (low + high) / 2), (b - a, 0.05, high - low), "window", bevel=0)
    n = round((high - low) / 0.36)
    for k in range(n + 1):
        box((0, -0.04, low + k * (high - low) / n), (b - a, 0.36, 0.055), "plaster", bevel=0)
    for k in range(5):
        box((a + 0.03 + k * (b - a - 0.06) / 4, -0.02, (low + high) / 2), (0.055, 0.32, high - low), "plaster", bevel=0)
    words("SUNNYSIDE COURT", (0, -0.215, high + 0.6), 0.4, "dark", "plain", 2.75)
    words("1964", (0, -0.215, high + 0.25), 0.28, "dark", "plain")
    # the piers either side of the shop; in the right one is the way in for those who live here
    kit.wall(-W, -7, 0, 4.6, "laundry_cream", y=-0.06, thick=0.41)
    kit.wall(7, W, 0, 4.6, "laundry_cream", [(7.08, 7.92, 0.0, 2.2)], y=-0.06, thick=0.41)
    for x0, x1, z0, z1 in ((-W, -7, 0.32, 4.1), (7, W, 2.35, 4.1)):
        tiled(x0 + 0.012, x1 - 0.012, z0, z1, -0.085, thick=0.03)
    box((-7.5, -0.09, 0.15), (0.99, 0.08, 0.3), "dark", bevel=0.01)
    box((7.5, 0.16, 1.08), (0.84, 0.06, 2.16), "laundry_blue", bevel=0)
    box((7.5, 0.12, 1.4), (0.5, 0.03, 1.1), "window", bevel=0)
    limb((7.2, 0.07, 0.9), (7.2, 0.07, 1.25), 0.014, "steel", seg=6, joint=False)
    box((7.5, -0.1, 0.03), (0.98, 0.35, 0.06), "plaster", bevel=0.01)
    words("7", (7.5, -0.1, 2.75), 0.36, "dark", "plain", curve=2)
    box((-7.5, -0.1, 1.45), (0.34, 0.04, 0.5), "steel", bevel=0.01)  # who lives here, and their bells
    quads([(-7.62 + 0.15 * i, -7.52 + 0.15 * i, 1.27 + 0.09 * k, 1.32 + 0.09 * k) for i in range(2) for k in range(5)], -0.128, "white")
    box((0, 0.1, 4.4), (16.02, 0.56, 0.44), "plaster", bevel=0.015)
    box((0, -0.12, 4.17 + 0.06), (15.98, 0.2, 0.06), "dark", bevel=0)
    # rain pipes
    for s in (-1, 1):
        limb((s * 7.8, -0.09, 4.62), (s * 7.8, -0.09, TOP), 0.05, "plaster", seg=8, joint=False)
        for z in FLOORS:
            cyl((s * 7.8, -0.09, z + 1.3), 0.068, 0.06, "dark", seg=8, bevel=0)
    kit.plain_sides(-W, W, 0.35, D, TOP, "stucco_green")
    # a floor over the shop, and a wall behind it, so that nobody looks up into an empty house
    box((0, D / 2, 4.3), (15.4, D - 0.9, 0.2), "dark", bevel=0)
    box((0, 3.6, 2.1), (15.4, 0.1, 4.2), "dark", bevel=0)
    roof()
    kit.solid(-7, 7, 0.0, D, 4)
    kit.solid(-8, -7, -0.14, D, 4)
    kit.solid(7, 8, -0.14, D, 4)


# ---------------------------------------------------------------- what stands in a launderette

def porthole(x, y, z, r, load=None, soap=False, metal="steel", seg=16):
    """The round door of a washing machine, its face at y. load: colours of what goes round in it."""
    ring(x, y + 0.008, z, r, r * 0.2, 0.05, metal, seg)
    disc(x, y - 0.008, z, r * 0.9, "window", seg)
    for k, m in enumerate(load or ()):
        a = 3.6 + k * 0.95
        sphere((x + r * 0.45 * math.cos(a), y - 0.01, z + r * 0.45 * math.sin(a)), r * 0.38, m, scale=(1.2, 0.16, 0.85), seg=7)
    if soap:
        disc(x, y - 0.02, z - r * 0.32, r * 0.5, "white", 9)
    box((x + r * 1.12, y - 0.015, z), (0.035, 0.05, 0.11), metal, bevel=0)


def washer(x, y=2.8, z=0.12, load=None, number=None, body="white", soap=False):
    """A coin-operated front loader, 0.76 wide, 0.74 deep and 1.06 high; y is its middle, it faces -Y."""
    f = y - 0.37
    box((x, y, z + 0.53), (0.75, 0.74, 1.06), body, bevel=0)
    porthole(x, f - 0.01, z + 0.47, 0.235, load, soap)
    box((x, f - 0.008, z + 0.93), (0.69, 0.025, 0.17), "laundry_blue", bevel=0)
    box((x - 0.23, f - 0.035, z + 0.93), (0.1, 0.05, 0.12), "steel", bevel=0)
    cyl((x + 0.24, f - 0.03, z + 0.93), 0.045, 0.03, "steel", axis="Y", seg=8, bevel=0)
    quads([(x - 0.1, x + 0.12, z + 0.9, z + 0.96)], f - 0.026, "glow_amber" if load else "black")
    if number:
        words(str(number), (x - 0.27, f - 0.006, z + 0.74), 0.13, "laundry_blue")


def dryer(x, y=2.8, z=1.2, load=None, body="laundry_cream"):
    """A big drum in the wall over the washing machines."""
    f = y - 0.37
    box((x, y, z + 0.51), (0.75, 0.74, 1.0), body, bevel=0)
    porthole(x, f - 0.01, z + 0.45, 0.28, load)
    box((x, f - 0.006, z + 0.9), (0.69, 0.02, 0.1), "steel", bevel=0)
    quads([(x + 0.2, x + 0.28, z + 0.87, z + 0.93)], f - 0.022, "glow_amber" if load else "black")


def basket(x, y, z=0.0, m="laundry_blue", load=("white", "laundry_pink", "laundry_mint")):
    cyl((x, y, z + 0.14), 0.2, 0.28, m, r2=0.28, seg=10, bevel=0)
    torus((x, y, z + 0.28), 0.28, 0.018, m, seg=10, sides=4)
    for k, c in enumerate(load):
        a = k * math.tau / max(1, len(load))
        sphere((x + 0.1 * math.cos(a), y + 0.1 * math.sin(a), z + 0.3), 0.15, c, scale=(1.1, 1, 0.6), seg=7)


def folded(x, y, z, colours, w=0.34):
    for k, m in enumerate(colours):
        box((x + 0.01 * (k % 2), y, z + 0.03 + k * 0.062), (w - 0.02 * (k % 3), 0.27, 0.055), m, bevel=0)


def trolley(x, y, turn=0.0, load=("white", "laundry_pink", "laundry_mint", "laundry_blue")):
    """The wire basket on wheels that every launderette has, with a bar to hang things on; 0.9 x 0.55 m, 1.7 high."""
    with kit.placed(x, y, 0, turn):
        for sx in (-0.42, 0.42):
            for sy in (-0.24, 0.24):
                limb((sx, sy, 0.1), (sx, sy, 0.85), 0.012, "steel", seg=5, joint=False)
                cyl((sx, sy, 0.05), 0.05, 0.03, "black", axis="X", seg=8, bevel=0)
            limb((sx, 0, 0.42), (sx, 0, 1.7), 0.014, "steel", seg=5, joint=False)
        limb((-0.42, 0, 1.7), (0.42, 0, 1.7), 0.014, "steel", seg=5, joint=False)
        for z in (0.42, 0.63, 0.85):
            for sy in (-0.24, 0.24):
                box((0, sy, z), (0.86, 0.014, 0.014), "steel", bevel=0)
            for sx in (-0.42, 0.42):
                box((sx, 0, z), (0.014, 0.5, 0.014), "steel", bevel=0)
        for k in range(1, 8):
            for sy in (-0.24, 0.24):
                box((-0.42 + k * 0.105, sy, 0.635), (0.007, 0.007, 0.43), "steel", bevel=0)
        box((0, 0, 0.42), (0.84, 0.48, 0.012), "steel", bevel=0)
        for k, m in enumerate(load):
            sphere((-0.26 + 0.17 * k, 0.06 * (-1) ** k, 0.62), 0.2, m, scale=(1, 0.95, 0.75), seg=8)
        if load:
            garment("shirt", -0.12, 0, 1.68, load[-1], turn=1.2)
            garment("shirt", 0.12, 0, 1.68, load[0], turn=1.35)


def drum_sign(x=-6.55, z=3.05, y=-0.95, r=0.42, case="laundry_blue", inside=None):
    """A washing machine's drum as a sign over the pavement: it faces both ways along the street. inside(x, y, z)
    makes what turns in it."""
    top = z + r + 0.13
    limb((x, 0.05, top + 0.05), (x, y - r - 0.05, top + 0.05), 0.022, "black", seg=8, joint=False)
    for sy in (-0.25, 0.25):
        limb((x, y + sy, top + 0.05), (x, y + sy, z + r * 0.8), 0.012, "black", seg=5, joint=False)
    cyl((x, y, z), r, 0.16, case, axis="X", seg=18, bevel=0)
    for s in (-1, 1):
        torus((x + s * 0.09, y, z), r * 0.92, 0.055, "steel", axis="X", seg=18, sides=6)
        cyl((x + s * 0.084, y, z), r * 0.86, 0.012, "window", axis="X", seg=18, bevel=0)
    if inside:
        inside(x, y, z)


def clothes_in_sign(x, y, z):
    for s in (-1, 1):
        for k, m in enumerate(("laundry_orange", "white", "laundry_pink", "laundry_mint", "white")):
            a = k * math.tau / 5
            sphere((x + s * 0.1, y + 0.22 * math.cos(a), z + 0.22 * math.sin(a)), 0.13, m, scale=(0.28, 1.25, 0.8), seg=7)


# ---------------------------------------------------------------- the tenants

DOOR = 3.7


def front(frame, riser, board, ink, name, font, size, trim):
    kit.shopfront(-7, 7, door=DOOR, frame=frame, riser=riser, y=0.12, h=3.25)
    kit.fascia("", -7, 7, 3.27, board, ink, h=0.83, trim=trim)
    if name:
        kit.letters(name, (0, -0.152, 3.685), size, ink, font).data.resolution_u = 2
    swap(brass="steel")


def bubbles(c, m="white"):
    """Suds on a sign: rings and discs."""
    for (x, z, r) in c:
        ring(x, -0.142, z, r * 0.85, r * 0.15, 0.025, m)
        disc(x, -0.15, z, r * 0.75, "laundry_mint", 16)


SUDS = [(s * x, z, r) for s in (-1, 1) for (x, z, r) in ((3.5, 3.6, 0.14), (3.95, 3.8, 0.2), (4.4, 3.55, 0.12), (4.9, 3.72, 0.25), (5.45, 3.56, 0.13), (5.85, 3.82, 0.12))]
SPOTS = [-6.3 + 0.78 * k for k in range(11)]  # where the machines stand, from the left


def room(rows):
    kit.shop_room(-7, 7, floor="checker", walls="laundry_mint", rows=rows)
    box((-2.4, 2.8, 0.06), (8.7, 0.86, 0.12), "dark", bevel=0)


def sock_board(x, z, socks, y=3.15):
    """LOST SOCKS, 2.7 x 1.5 m, on the back wall."""
    box((x, y, z), (2.8, 0.05, 1.6), "white", bevel=0)
    box((x, y - 0.025, z), (2.66, 0.03, 1.46), "wood", bevel=0)
    quads([(x - 1.33, x + 1.33, z + 0.36, z + 0.73)], y - 0.048, "white")
    words("LOST SOCKS", (x, y - 0.055, z + 0.54), 0.36, "tape_red", "tall", 2.4)
    colours = ("tape_red", "white", "laundry_blue", "laundry_pink", "laundry_orange", "laundry_mint", "black")
    for k in range(socks):
        col, row = k % 7, k // 7
        garment("sock", x - 1.14 + col * 0.37, y - 0.06, z + 0.3 - row * 0.5, colours[(k * 3 + row) % 7], size=1.15)


def people():
    room(3)
    front("laundry_blue", "laundry_blue", "laundry_blue", "white", "SUDS & DUDS", "plain", 0.92, "laundry_cream")
    bubbles(SUDS)
    loads = {1: ("laundry_pink", "white"), 3: ("laundry_blue", "white", "tape_red"), 4: ("laundry_orange", "laundry_pink"), 8: ("white", "laundry_mint")}
    for k, x in enumerate(SPOTS):
        washer(x, load=loads.get(k), number=k + 1, soap=k in (3, 8))
        dryer(x, load={0: ("laundry_mint", "white"), 5: ("laundry_pink", "tape_red", "white"), 9: ("laundry_blue", "white")}.get(k))
    notice("OUT OF ORDER\nSINCE 1998", SPOTS[6], 0.6, 0.62, 0.36, "laundry_cream", "tape_red", 2.34, 0.17, "tall")
    notice("WE HAVE SEEN YOUR UNDERWEAR. WE DON'T JUDGE.", -2.4, 2.97, 8.4, 0.46, "white", "laundry_blue", 3.14, 0.42, "tall")
    sock_board(5.2, 1.7, 13)
    # soap from a machine, and change
    box((2.45, 2.85, 0.7), (0.7, 0.6, 1.4), "laundry_orange", bevel=0.02)
    words("SOAP", (2.45, 2.542, 1.22), 0.24, "white", "tall")
    quads([(2.19 + 0.27 * i, 2.41 + 0.27 * i, 0.4 + 0.24 * j, 0.6 + 0.24 * j) for i in range(2) for j in range(3)], 2.542, "white")
    box((3.2, 2.95, 0.65), (0.55, 0.4, 1.3), "steel", bevel=0.02)
    words("CHANGE", (3.2, 2.742, 1.1), 0.16, "tape_red")
    box((3.2, 2.74, 0.6), (0.25, 0.03, 0.12), "black", bevel=0)
    # the folding table, with what is folded
    box((-0.6, 1.15, 0.86), (3.4, 0.8, 0.05), "white", bevel=0.01)
    for x in (-2.15, 0.95):
        for y in (0.85, 1.45):
            box((x, y, 0.42), (0.05, 0.05, 0.84), "steel", bevel=0)
    folded(-1.95, 1.1, 0.885, ("laundry_blue", "white", "laundry_pink", "white", "laundry_mint"))
    folded(-1.45, 1.1, 0.885, ("white", "laundry_orange", "white"))
    folded(-0.98, 1.1, 0.885, ("laundry_pink", "laundry_cream", "laundry_blue", "white", "white", "tape_red"))
    basket(0.65, 1.1, 0.885)
    basket(-0.2, 1.0, 0.0, "laundry_orange")
    # where one waits, inside and in the sun
    for k in range(3):
        plastic_chair(-6.6, 0.55 + k * 0.5, math.pi / 2)
    for k in range(2):
        plastic_chair(5.0 + k * 0.52, 1.0, 0, "laundry_orange")
    for x, t in ((-3.2, 0.15), (-2.55, -0.1)):
        plastic_chair(x, -0.5, t)
    kit.solid(-3.5, -2.25, -0.8, -0.2, 0.85)
    trolley(-4.75, -0.65, 0.12)
    kit.solid(-5.25, -4.25, -1.0, -0.3, 1.2)
    kit.sandwich_board(1.9, -1.05, "WASH $3\nDRY $2\nGOSSIP FREE", font="tall")
    kit.potted_plant(6.35, -0.5, pot="laundry_orange")
    kit.solid(6.05, 6.65, -0.8, -0.2, 1)
    # socks without a partner, in the window
    limb((-1.9, 0.28, 2.38), (2.9, 0.28, 2.38), 0.007, "white", seg=4, joint=False)
    for k, m in enumerate(("tape_red", "white", "laundry_blue", "laundry_orange", "laundry_pink", "white", "laundry_mint", "tape_red", "laundry_blue", "laundry_orange")):
        garment("sock", -1.6 + k * 0.46, 0.28, 2.38, m, turn=0.2 * (-1) ** k)
    notice("OPEN\n7 TO 10", 5.95, 1.75, 0.95, 0.62, "laundry_cream", "laundry_blue", 0.1, 0.27, "plain")
    drum_sign()
    with part("move_wheel_drum", (-6.55, -0.95, 3.05)):
        clothes_in_sign(-6.55, -0.95, 3.05)
    swap(foliage_dark="foliage", dark="black")
    kit.person(-0.4, 1.95)
    kit.person(-3.9, 1.7, math.pi)


def closing():
    room(1)
    front("laundry_blue", "laundry_blue", "laundry_blue", "white", "", "plain", 0.92, "laundry_cream")
    bubbles([b for k, b in enumerate(SUDS) if k not in (2, 7, 9)])
    # a letter has come loose, and nobody will mend it
    x = -2.65
    for place, ch in enumerate("SUDS & DUDS"):
        if ch == " ":
            x += 0.2
            continue
        o = kit.letters(ch, (x, -0.152, 3.685), 0.92, "white", "plain", align="LEFT")
        o.data.resolution_u = 2
        bpy.context.view_layer.update()
        wide = o.dimensions.x
        x += wide + 0.09
        if place == 9:
            o.location.x += 0.02
            o.location.z -= 0.17
            o.rotation_euler = (math.pi / 2, 0.42, 0)
    # four machines are left; where the others stood are pipes and paler wall
    for k in (0, 1, 7):
        washer(SPOTS[k], number=k + 1)
    for k in (0, 1, 2, 7):
        dryer(SPOTS[k])
        if k == 2:
            for sx in (-0.33, 0.33):
                box((SPOTS[k] + sx, 2.8, 0.66), (0.06, 0.6, 1.08), "steel", bevel=0)
    for k in (3, 4, 5, 6, 8, 9, 10):
        quads([(SPOTS[k] - 0.36, SPOTS[k] + 0.36, 0.14, 2.2)], 3.14, "laundry_cream")
        for dx, m in ((-0.12, "tape_red"), (0.12, "laundry_blue")):
            limb((SPOTS[k] + dx, 3.1, 0.9), (SPOTS[k] + dx, 2.95, 0.9), 0.025, "steel", seg=6, joint=False)
            sphere((SPOTS[k] + dx, 2.93, 0.93), 0.04, m, seg=6)
        limb((SPOTS[k], 3.08, 0.12), (SPOTS[k], 3.08, 0.6), 0.04, "steel", seg=6, joint=False)
    sock_board(5.2, 1.7, 3)
    # socks that nobody came for
    for x, y, text in ((-1.3, 1.0, "LEFT\nSOCKS"), (-0.4, 1.1, "RIGHT\nSOCKS"), (0.5, 0.95, "MAYBE\nSOCKS")):
        box((x, y, 0.36), (0.74, 0.55, 0.7), "cardboard", bevel=0.01)
        words(text, (x, y - 0.283, 0.42), 0.22, "black", "narrow", 0.62)
        for k, m in enumerate(("white", "tape_red", "laundry_blue")):
            sphere((x - 0.2 + k * 0.2, y, 0.72), 0.13, m, scale=(1, 1.3, 0.6), seg=6)
    box((-0.4, 1.05, 0.95), (0.6, 0.45, 0.42), "cardboard", bevel=0.01, rot=(0, 0, 0.2))
    for k in range(2):
        plastic_chair(-6.6, 0.7 + k * 0.6, math.pi / 2 + 0.3 * k)
    # paper over the panes, and the news
    for x, h in ((-6.0, 2.0), (1.5, 1.8), (5.05, 1.9)):
        box((x, 0.145, 0.6 + h / 2), (1.35 if x > 0 else 1.55, 0.01, h), "laundry_cream", bevel=0)
    kit.board("CLOSING DOWN\nALL SOCKS MUST GO", (-2.6, 0.035, 2.0), 3.1, 1.15, "tape_red", "white", font="tall")
    notice("UNCLAIMED LAUNDRY\nWILL BE USED\nAS TRAINING DATA", -6.0, 1.92, 1.4, 0.85, "sticky", "black", 0.06, 0.24)
    notice("THANK YOU FOR\n53 YEARS OF\nDIRTY LAUNDRY", 5.95, 1.65, 1.3, 0.9, "white", "laundry_blue", 0.06, 0.26)
    notice("CLOUD\nCOMING SOON", 1.5, 1.75, 1.15, 0.7, "black", "white", 0.06, 0.24, "tech")
    # two machines on the pavement, waiting for a van
    box((-5.3, -0.78, 0.06), (1.75, 0.95, 0.12), "wood", bevel=0.01)
    washer(-5.72, -0.8, 0.12, number=5)
    washer(-4.9, -0.76, 0.12, number=4)
    notice("FREE TO A\nGOOD HOME", -4.9, 0.6, 0.6, 0.36, "sticky", "black", -1.21, 0.15)
    basket(-3.77, -0.58, 0.46, load=("white", "laundry_pink"))
    kit.solid(-6.2, -4.4, -1.27, -0.3, 1.2)
    plastic_chair(-3.75, -0.55, 0.5)
    kit.solid(-4.02, -3.48, -0.85, -0.25, 0.85)
    kit.sandwich_board(2.0, -1.05, "LAST SPIN\nFRIDAY\nBRING TISSUES", ink="sticky", font="tall")
    drum_sign()
    sphere((-6.45, -0.95, 2.82), 0.13, "white", scale=(0.28, 1.25, 0.7), seg=7)
    sphere((-6.65, -0.95, 2.82), 0.13, "white", scale=(0.28, 1.25, 0.7), seg=7)
    swap(dark="black")
    kit.person(-1.6, 1.9)
    kit.person(0.2, -0.9, math.pi)


def gpu_rack(x, y=2.75, w=0.78, h=2.2, lights="glow_cyan", fans=2):
    """A black rack full of cards, 0.78 wide and 0.8 deep; big round fans like the doors of washing machines."""
    f = y - 0.4
    box((x, y, h / 2), (w - 0.02, 0.8, h), "black", bevel=0.015)
    for s in (-1, 1):
        box((x + s * (w / 2 - 0.04), f - 0.012, h / 2), (0.05, 0.03, h - 0.06), "steel", bevel=0)
    for k in range(fans):
        z = 0.48 + k * 0.62
        ring(x, f - 0.002, z, 0.25, 0.04, 0.05, "steel")
        for j in range(7):
            a = j * math.tau / 7
            box((x + 0.12 * math.cos(a), f - 0.012, z + 0.12 * math.sin(a)), (0.2, 0.014, 0.075), "dark", bevel=0, rot=(0.5, -a, 0))
        cyl((x, f - 0.02, z), 0.06, 0.03, "steel", axis="Y", seg=8, bevel=0)
    base = 0.48 + fans * 0.62 - 0.22
    n = int((h - 0.08 - base) / 0.13)
    for k in range(n):
        box((x, f - 0.008, base + 0.065 + k * 0.13), (w - 0.14, 0.03, 0.105), "dark", bevel=0)
    quads([(x - 0.27 + 0.055 * i, x - 0.24 + 0.055 * i, base + 0.05 + k * 0.13, base + 0.08 + k * 0.13) for k in range(n) for i in range(3 + (k * 3 + int(x * 10)) % 5)],
          f - 0.026, lights)


def fan_in_sign(x, y, z):
    for s in (-1, 1):
        for k in range(7):
            a = k * math.tau / 7
            box((x + s * 0.1, y + 0.2 * math.cos(a), z + 0.2 * math.sin(a)), (0.012, 0.3, 0.11), "white", bevel=0, rot=(a, 0, 0))
        cyl((x + s * 0.105, y, z), 0.09, 0.03, "glow_cyan", axis="X", seg=10, bevel=0)


def ai():
    kit.shop_room(-7, 7, floor="white", walls="white", light="glow_cool", rows=3)
    front("black", "white", "black", "glow_neon", "SPIN CYCLE CLOUD", "tech", 0.74, None)
    for k in range(11):
        gpu_rack(-6.35 + 0.8 * k, lights="glow_cyan" if k % 4 else "glow_amber")
    # the hot air is led along the ceiling and down on to the shirts
    limb((-6.6, 1.95, 2.95), (2.0, 1.95, 2.95), 0.17, "steel", seg=12, joint=True)
    for x in (-5.6, -2.8, 0.0):
        limb((x, 2.75, 2.2), (x, 2.75, 2.9), 0.13, "steel", seg=10, joint=False)
        limb((x, 2.75, 2.9), (x, 1.95, 2.95), 0.13, "steel", seg=10, joint=False)
    for k in range(4):
        cyl((-5.4 + k * 1.9, 1.95, 2.95), 0.19, 0.05, "dark", axis="X", seg=12, bevel=0)
        cyl((-4.6 + k * 1.75, 1.85, 2.7), 0.2, 0.22, "steel", r2=0.12, seg=10, bevel=0)
    # what it is all for: shirts in a warm wind
    y, z = 1.15, 2.32
    limb((-6.4, y, z), (2.3, y, z), 0.02, "steel", seg=8, joint=False)
    for x in (-6.0, -2.05, 1.9):
        limb((x, y, z), (x, y, 3.25), 0.012, "steel", seg=5, joint=False)
    shirts = ("white", "laundry_blue", "white", "laundry_pink", "laundry_mint", "white", "laundry_orange", "white", "laundry_blue")
    for turn in (0, 1):
        with part(f"move_nod_shirts_{turn}", (-2.0, y, z)):
            for k, m in enumerate(shirts):
                if k % 2 == turn:
                    garment("trousers" if k == 4 else "shirt", -5.75 + k * 0.94, y, z - 0.03, m, blow=0.3 + 0.12 * (k % 3), turn=0.12 * ((k % 3) - 1))
                    limb((-5.75 + k * 0.94, y, z + 0.02), (-5.75 + k * 0.94, y, z - 0.05), 0.008, "black", seg=4, joint=False)
    # the claim, in the panes over the transom, and what the screen adds to it
    box((-1.98, 0.03, 2.84), (9.85, 0.06, 0.66), "white", bevel=0)
    words("LAUNDRY DRIED BY INFERENCE", (-1.98, -0.006, 2.84), 0.52, "black", "tech", 9.2, 2)
    box((5.3, 3.13, 2.05), (2.9, 0.06, 1.7), "screen_cyan", bevel=0)
    words("1 SHIRT =\n40M TOKENS", (5.3, 3.09, 2.4), 0.42, "glow_cyan", "tech", 2.6, 2)
    words("SOCKS HALLUCINATED\nTODAY: 312", (5.3, 3.09, 1.6), 0.28, "white", "tall", 2.6)
    # folding, solved
    box((5.6, 1.5, 0.45), (1.7, 0.7, 0.9), "white", bevel=0.03)
    box((5.6, 1.145, 0.5), (1.5, 0.01, 0.5), "black", bevel=0)
    words("AI FOLDING\n94% FOLDED", (5.6, 1.135, 0.62), 0.2, "glow_cyan", "tech", 1.35)
    for k in range(3):  # its best work so far
        sphere((5.2 + k * 0.12, 1.45, 0.96 + 0.05 * k), 0.17, ("white", "laundry_pink", "white")[k], scale=(1.2, 1, 0.5), seg=8)
    with part("move_slide_folder", (6.1, 1.6, 0.9)):
        cyl((6.0, 1.6, 0.95), 0.1, 0.1, "dark", seg=12, bevel=0)
        limb((6.0, 1.6, 1.0), (6.1, 1.6, 1.45), 0.05, "white", seg=8)
        limb((6.1, 1.6, 1.45), (5.7, 1.5, 1.6), 0.04, "white", seg=8)
        limb((5.7, 1.5, 1.6), (5.55, 1.45, 1.3), 0.03, "dark", seg=8)
        for s in (-1, 1):
            box((5.55 + s * 0.05, 1.45, 1.22), (0.02, 0.05, 0.14), "steel", bevel=0)
    kit.board("YOUR SHIRTS ARE\nIN A BETTER PLACE", (-6.0, 0.05, 1.05), 1.5, 0.55, "black", "glow_cyan", font="plain")
    # outside: dry for free, while the air lasts
    box((-3.0, -0.75, 0.14), (2.4, 0.8, 0.28), "black", bevel=0.02)
    for k in range(9):
        box((-3.0, -1.07 + k * 0.08, 0.285), (2.2, 0.025, 0.02), "steel", bevel=0)
    for s in (-1, 1):
        limb((-3.0 + s * 1.1, -0.75, 0.28), (-3.0 + s * 1.1, -0.75, 1.85), 0.022, "steel", seg=8, joint=False)
    limb((-4.1, -0.75, 1.85), (-1.9, -0.75, 1.85), 0.022, "steel", seg=8, joint=False)
    for k, m in enumerate(("white", "laundry_blue", "laundry_orange", "white")):
        garment("shirt", -3.72 + k * 0.49, -0.75, 1.83, m, turn=1.05 + 0.1 * (k % 2), blow=0.15)
    kit.board("OUTDOOR DRYING (BETA)", (-3.0, -1.165, 0.14), 2.0, 0.2, "white", "black", size=0.15, y_deep=0.02)
    kit.solid(-4.2, -1.8, -1.18, -0.35, 1.9)
    box((2.75, -0.45, 0.65), (0.42, 0.22, 1.3), "white", bevel=0.04)
    box((2.75, -0.565, 0.98), (0.32, 0.012, 0.4), "black", bevel=0)
    words("SCAN\nSOCK", (2.75, -0.576, 0.98), 0.14, "glow_cyan", "tech", 0.28)
    kit.solid(2.54, 2.96, -0.57, -0.34, 1.3)
    kit.sandwich_board(6.0, -1.0, "NO COINS\nNO WATER\nNO SOAP\nSERIES B", m="white", ink="black", font="tall")
    drum_sign(case="white")
    with part("move_wheel_fan", (-6.55, -0.95, 3.05)):
        fan_in_sign(-6.55, -0.95, 3.05)
    kit.person(0.6, -1.1, math.pi)


MODELS = {
    "row_laundry": ("five-storey block of flats of the 1960s, green, with lived-in balconies, over a shop, 16 m wide", house),
    "row_laundry_people": ("shop floor: a launderette with round doors, a folding table and a board of lost socks", people),
    "row_laundry_closing": ("shop floor: the launderette's last weeks, half its machines gone", closing),
    "row_laundry_ai": ("shop floor: a data centre that dries shirts with its warm air", ai),
}
