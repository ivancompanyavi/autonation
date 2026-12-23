"""A small, pompous savings bank in Runway Row, and the venture fund that moves into it.

The house (`row_bank`) is a temple front on top of a shop: four fluted columns, a pediment with a clock, and
a gilt piggy bank on its peak. The tenants: `_people` is First Savings & Patience as it was, `_closing` its last weeks,
`_ai` is Runway Capital, a fund with nobody in it. See bakery.py for how a house and its tenants fit together.
"""
import math

import bmesh
import bpy

from library import kit
from shapes import Ctx, _link, _obj, box, cyl, limb, part, sphere, torus

FLAT = {
    "bank_green": ((0.07, 0.17, 0.13), 0.0, 0.3),
    "bank_bronze": ((0.20, 0.15, 0.10), 0.5, 0.4),
    "bank_velvet": ((0.42, 0.04, 0.09), 0.0, 0.85),
    "bank_gilt": ((0.86, 0.66, 0.27), 0.45, 0.35),
    "bank_pig": ((0.90, 0.55, 0.55), 0.0, 0.3),
}
W, D = 8.0, 18.0
SLAB, CAP, ROOF = 4.65, 10.9, 12.4  # the top of the band over the shop, of the columns, of the cornice
COLUMNS = (-4.8, -1.6, 1.6, 4.8)
RISE = 2.1  # of the pediment


# ---------------------------------------------------------------- classical pieces

def thrifty(front=-9.0, back=9.0):
    """Call it last. Letters are where the triangles go: they lose their backs and the points nobody can see. So do
    the backs of all that stands between y = front and back: what is behind the glass, or against a wall."""
    bpy.context.view_layer.update()
    for o in list(Ctx.collection.objects):
        for mod in o.modifiers:
            mod.segments = 1
        if o.type == "FONT":
            o.data.fill_mode = "FRONT"
            o["flat"] = o.data.extrude == 0
            o.data.extrude = o.data.extrude or 0.002  # with sides, for now, so that its outline can be made simpler
            o.data.resolution_u = 2 if o.data.size >= 0.5 else 1
    deps = bpy.context.evaluated_depsgraph_get()
    for o in list(Ctx.collection.objects):
        text = o.type == "FONT"
        y = o.matrix_world.translation.y
        if not text and ("part" in o or not front < y < back):
            continue
        me = bpy.data.meshes.new_from_object(o.evaluated_get(deps))
        bm = bmesh.new()
        bm.from_mesh(me)
        if text:
            bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0005)
            bmesh.ops.dissolve_limit(bm, angle_limit=0.24, use_dissolve_boundaries=False, verts=bm.verts, edges=bm.edges, delimit=set())
            if o["flat"]:
                bmesh.ops.delete(bm, geom=[f for f in bm.faces if abs(f.normal.z) < 0.5], context="FACES")
        else:
            turn = o.matrix_world.to_3x3().inverted().transposed()
            hidden = [f for f in bm.faces if (turn @ f.normal).normalized().y > 0.5]
            bmesh.ops.delete(bm, geom=hidden, context="FACES")
        bm.to_mesh(me)
        bm.free()
        new = bpy.data.objects.new(o.data.body[:12] if text else o.name.split(".")[0], me)
        Ctx.collection.objects.link(new)
        new.matrix_world = o.matrix_world
        if "part" in o:
            new["part"] = o["part"]
        bpy.data.objects.remove(o)


def lathe(c, profile, m, seg=12, a0=0.0, a1=math.tau, smooth=True):
    """A turned piece: (radius, height) pairs from the bottom up. a0..a1: only a part of the round, for reliefs."""
    bm = bmesh.new()
    whole = abs(a1 - a0 - math.tau) < 1e-6
    n = seg if whole else seg + 1
    rows = [[bm.verts.new((r * math.cos(a0 + k * (a1 - a0) / seg), r * math.sin(a0 + k * (a1 - a0) / seg), z)) for k in range(n)]
            for r, z in profile]
    for a, b in zip(rows, rows[1:]):
        for k in range(seg):
            j = (k + 1) % n
            bm.faces.new((a[k], a[j], b[j], b[k]))
    bm.faces.new(rows[0][::-1])
    bm.faces.new(rows[-1])
    o = _obj(bm, "lathe")
    o.location = c
    _link(o, m, 0)
    for p in o.data.polygons:
        p.use_smooth = smooth and abs(p.normal.z) < 0.98
    return o


def prism(points, y0, y1, m):
    """A flat shape (x, z), counter-clockwise as seen from the street, with a depth from y0 (front) to y1."""
    n = len(points)
    v = [(x, y, z) for y in (y0, y1) for x, z in points]
    faces = [tuple(range(n)), tuple(range(2 * n - 1, n - 1, -1))]
    faces += [(k, k + n, (k + 1) % n + n, (k + 1) % n) for k in range(n)]
    me = bpy.data.meshes.new("prism")
    me.from_pydata(v, [], faces)
    return _link(bpy.data.objects.new("prism", me), m, 0)


def arc(x, z, r0, r1, y0, y1, m, a0=0.0, a1=math.pi, n=12):
    """A curved bar standing in a wall: the part from a0 to a1 of a ring between the radii r0 and r1."""
    v, faces = [], []
    for k in range(n + 1):
        c, s = math.cos(a0 + k * (a1 - a0) / n), math.sin(a0 + k * (a1 - a0) / n)
        v += [(x + r * c, y, z + r * s) for r, y in ((r0, y0), (r1, y0), (r1, y1), (r0, y1))]
    for k in range(n):
        i, j = 4 * k, 4 * k + 4
        faces += [(i, i + 1, j + 1, j), (i + 1, i + 2, j + 2, j + 1), (i + 3, i, j, j + 3)]
    faces += [(3, 2, 1, 0), (4 * n, 4 * n + 1, 4 * n + 2, 4 * n + 3)]
    me = bpy.data.meshes.new("arc")
    me.from_pydata(v, [], faces)
    return _link(bpy.data.objects.new("arc", me), m, 0)


def arch_window(x, z, w, h, y, wall="stone", frame="white", trim="stone", thick=0.35, n=12):
    """A round-headed window in a square hole w x h (cut it with kit.wall): fills the corners over the arch."""
    r, deep = w / 2, 0.2
    spring = z + h - r
    # what is left of the wall over the arch, in two halves
    for s in (-1, 1):
        curve = [(x + s * r * math.sin(k * math.pi / n), spring + r * math.cos(k * math.pi / n)) for k in range(n // 2 + 1)]
        pts = curve + [(x + s * r, z + h + 0.002), (x, z + h + 0.002)]
        prism(pts[::-1] if s > 0 else pts, y, y + thick, wall)
    yy = y + deep
    pane = [(x + r * math.cos(k * math.pi / n), spring + r * math.sin(k * math.pi / n)) for k in range(n + 1)]
    prism([(x - r, z), (x + r, z), *pane], yy + 0.03, yy + 0.05, "window")
    arc(x, spring, r - 0.08, r, yy - 0.04, yy + 0.03, frame, n=n)
    arc(x, spring, r * 0.42, r * 0.42 + 0.05, yy - 0.03, yy + 0.03, frame, n=8)
    for a in (math.pi / 4, math.pi / 2, 3 * math.pi / 4):
        mid = r * 0.72
        box((x + mid * math.cos(a), yy, spring + mid * math.sin(a)), (r * 0.6, 0.06, 0.045), frame, bevel=0, rot=(0, -a, 0))
    for sx in (-1, 1):
        box((x + sx * (r - 0.04), yy, (z + spring) / 2), (0.08, 0.09, spring - z), frame, bevel=0)
        box((x + sx * r * 0.33, yy + 0.005, (z + spring) / 2), (0.045, 0.06, spring - z), frame, bevel=0)
    for zz, t in ((z + 0.05, 0.1), (z + (spring - z) * 0.5, 0.045), (spring, 0.09)):
        box((x, yy - 0.002, zz), (w, 0.085, t), frame, bevel=0)
    # the moulding round the arch, its keystone and what it rests on
    arc(x, spring, r + 0.02, r + 0.24, y - 0.07, y + 0.02, trim, n=10)
    arc(x, spring, r + 0.18, r + 0.27, y - 0.11, y - 0.05, trim, n=10)
    prism([(x - 0.11, spring + r - 0.05), (x + 0.11, spring + r - 0.05), (x + 0.18, spring + r + 0.4), (x - 0.18, spring + r + 0.4)], y - 0.17, y + 0.02, trim)
    for sx in (-1, 1):
        box((x + sx * (r + 0.13), y - 0.04, spring - 0.06), (0.32, 0.16, 0.14), trim, bevel=0)
        box((x + sx * (r + 0.13), y - 0.015, (z + spring - 0.13) / 2), (0.22, 0.07, spring - 0.13 - z), trim, bevel=0)
    box((x, y - 0.05, z - 0.06), (w + 0.6, 0.3, 0.12), trim, bevel=0)


def column(x, y, z0, z1, m="stone", r=0.42, flutes=16):
    """A fluted Ionic column, base and capital included."""
    box((x, y, z0 + 0.06), (r * 2.3, r * 2.3, 0.12), m, bevel=0.01)
    lathe((x, y, z0 + 0.12), [(r * 1.12, 0), (r * 1.17, 0.05), (r * 1.0, 0.12), (r * 1.0, 0.16), (r * 1.07, 0.21), (r * 0.97, 0.27)], m, 12)
    lo, hi = z0 + 0.38, z1 - 0.44
    bm, rows = bmesh.new(), []  # only the side the street sees; the rest is in the wall
    for t, share in ((0, 1.0), (1, 0.85)):
        ring = []
        for k in range(flutes * 4 * 5 // 8 + 1):
            a = math.pi * 0.875 + k * math.tau / (flutes * 4)
            ring.append((r * share * (1, 1, 0.925, 0.925)[k % 4], a + (0, 0, 0.012, -0.012)[k % 4]))
        rows.append([bm.verts.new((q * math.cos(a), q * math.sin(a), lo + (hi - lo) * t)) for q, a in ring])
    for a, b in zip(rows, rows[1:]):
        for k in range(len(a) - 1):
            bm.faces.new((a[k], a[k + 1], b[k + 1], b[k]))
    o = _obj(bm, "shaft")
    o.location = (x, y, 0)
    _link(o, m, 0)
    q = r * 0.87
    lathe((x, y, hi - 0.02), [(q * 1.07, 0), (q * 1.07, 0.05), (q, 0.05), (q * 1.25, 0.2)], m, 12)
    v = r * 0.46  # the scrolls
    box((x, y, z1 - 0.22), (r * 1.7, r * 1.94, 0.12), m, bevel=0)
    for s in (-1, 1):
        c = (x + s * r * 0.93, z1 - 0.16 - v)
        cyl((c[0], y, c[1]), v, r * 1.9, m, axis="Y", seg=12, bevel=0)
        arc(c[0], c[1], v * 0.66, v * 0.95, y - r * 0.95 - 0.035, y - r * 0.95, m, 0, math.tau, 12)
        cyl((c[0], y - r * 0.95, c[1]), 0.045, 0.07, m, axis="Y", seg=6, bevel=0)
    box((x, y, z1 - 0.08), (r * 2.35, r * 2.25, 0.16), m, bevel=0)


def balustrade(x0, x1, y, z, h=0.62, m="stone", gap=0.43):
    """Turned balusters between two rails."""
    w, c = x1 - x0, (x0 + x1) / 2
    box((c, y, z + 0.05), (w, 0.24, 0.1), m, bevel=0)
    box((c, y, z + h - 0.06), (w, 0.3, 0.12), m, bevel=0)
    n = max(1, round(w / gap))
    t = h - 0.22
    for k in range(n):
        lathe((x0 + (k + 0.5) * w / n, y, z + 0.1), [(0.06, 0), (0.09, t * 0.34), (0.035, t * 0.78), (0.07, t)], m, 6)


def urn(x, y, z, s=1.0, m="stone"):
    lathe((x, y, z), [(0.2 * s, 0), (0.2 * s, 0.06 * s), (0.07 * s, 0.14 * s), (0.09 * s, 0.2 * s), (0.27 * s, 0.42 * s), (0.29 * s, 0.58 * s), (0.2 * s, 0.66 * s),
                      (0.27 * s, 0.72 * s), (0.12 * s, 0.82 * s), (0.04 * s, 0.98 * s)], m, 8)


def pig(x, y, z, s=0.4, m="bank_pig", turn=0.0, seg=12):
    """A piggy bank, s long, looking to -X before it is turned."""
    with kit.placed(x, y, z, turn):
        sphere((0, 0, s * 0.42), s * 0.4, m, scale=(1.12, 0.86, 0.84), seg=seg)
        sphere((-s * 0.36, 0, s * 0.47), s * 0.22, m, seg=max(8, seg - 4))
        cyl((-s * 0.57, 0, s * 0.44), s * 0.1, s * 0.12, m, axis="X", seg=10, bevel=0)
        for sy in (-1, 1):
            cyl((-s * 0.632, sy * s * 0.04, s * 0.44), s * 0.022, s * 0.01, "black", axis="X", seg=6, bevel=0)
            cyl((-s * 0.525, sy * s * 0.12, s * 0.55), s * 0.025, s * 0.04, "black", axis="X", seg=6, bevel=0)
            cyl((-s * 0.33, sy * s * 0.14, s * 0.7), s * 0.08, s * 0.16, m, r2=0.004, seg=5, bevel=0)
            for sx in (-0.22, 0.22):
                cyl((sx * s, sy * s * 0.17, s * 0.09), s * 0.07, s * 0.2, m, seg=8, bevel=0)
        torus((s * 0.47, 0, s * 0.5), s * 0.06, s * 0.02, m, axis="Y", seg=6, sides=4)
        box((0, 0, s * 0.757), (s * 0.24, s * 0.04, s * 0.015), "black", bevel=0)


# ---------------------------------------------------------------- the house

def pediment():
    half, z = 5.45, ROOF
    prism([(-half, z), (half, z), (0, z + RISE)], -0.4, 0.0, "stone")
    prism([(-half, z), (half, z), (0, z + RISE)], 0.0, 7.0, "dark")
    slope = RISE / half
    for s in (-1, 1):
        for lo, hi, reach, y in ((-0.14, 0.06, 5.62, -0.66), (0.06, 0.28, 6.0, -0.98)):  # the raking cornice, in two steps
            e = z + (half - reach) * slope
            pts = [(0, z + RISE + lo), (s * reach, max(e + lo, z)), (s * reach, max(e + hi, z + 0.06)), (0, z + RISE + hi)]
            prism(pts[::-1] if s > 0 else pts, y, 0.12, "stone")
        for k in range(9):
            x = 0.5 + k * 0.5
            box((s * x, -0.7, z + RISE - x * slope - 0.06), (0.18, 0.13, 0.14), "stone", bevel=0, rot=(0, s * math.atan(slope), 0))
        # savings, growing towards the clock
        for k, coins in enumerate((6, 5, 3, 2)):
            x = s * (1.32 + 0.66 * k)
            profile = [p for c in range(coins) for p in ((0.22, c * 0.17), (0.27, c * 0.17 + 0.04))] + [(0.27, coins * 0.17)]
            lathe((x, -0.38, z), profile, "stone", 6, math.pi, math.tau, smooth=False)
    # the clock: five to twelve, as always
    cz = z + 0.83
    cyl((0, -0.42, cz), 0.7, 0.16, "stone", axis="Y", seg=20, bevel=0)
    arc(0, cz, 0.58, 0.69, -0.56, -0.48, "bank_gilt", 0, math.tau, 28)
    cyl((0, -0.505, cz), 0.6, 0.02, "paper", axis="Y", seg=28, bevel=0)
    for k in range(12):
        a = k * math.pi / 6
        box((0.49 * math.sin(a), -0.52, cz + 0.49 * math.cos(a)), (0.035 if k % 3 else 0.06, 0.012, 0.1), "black", bevel=0, rot=(0, a, 0))
    for a, long, w in ((-math.pi / 6, 0.44, 0.04), (-math.pi / 72, 0.3, 0.06)):
        box((0.4 * long * math.sin(a), -0.532 - w / 5, cz + 0.4 * long * math.cos(a)), (w, 0.008, long), "black", bevel=0, rot=(0, a, 0))
    cyl((0, -0.545, cz), 0.05, 0.02, "bank_gilt", axis="Y", seg=10, bevel=0)
    # its patron saint
    box((0, -0.35, z + RISE + 0.36), (0.9, 0.8, 0.5), "stone", bevel=0)
    box((0, -0.35, z + RISE + 0.64), (1.1, 0.95, 0.1), "stone", bevel=0.02)
    pig(0.05, -0.4, z + RISE + 0.69, 1.35, "bank_gilt", seg=12)


def house():
    # ---- the ground floor's frame: two piers of cut blocks and a band that carries the columns
    for s in (-1, 1):
        x = s * 7.5
        box((x, 0.2, 2.08), (0.96, 0.4, 4.15), "stone", bevel=0)
        for k in range(6):
            box((x, 0.17, 0.945 + k * 0.57), (1.0, 0.46, 0.52), "stone", bevel=0.025)
        box((x, 0.14, 0.33), (1.0, 0.56, 0.66), "stone", bevel=0.025)
        kit.solid(s * 7, s * 8, -0.15, 0.4, 4)
        # a lantern on each
        box((x, -0.09, 2.95), (0.16, 0.05, 0.34), "bank_bronze", bevel=0.01)
        limb((x, -0.08, 3.05), (x, -0.32, 3.05), 0.02, "bank_bronze", seg=6, joint=False)
        cyl((x, -0.32, 2.77), 0.09, 0.44, "glow_lamp", r2=0.13, seg=6, bevel=0)
        cyl((x, -0.32, 3.05), 0.17, 0.14, "bank_bronze", r2=0.03, seg=6, bevel=0)
        cyl((x, -0.32, 2.53), 0.1, 0.05, "bank_bronze", seg=6, bevel=0)
        for k in range(6):
            a = k * math.pi / 3
            limb((x + 0.095 * math.cos(a), -0.32 + 0.095 * math.sin(a), 2.54), (x + 0.137 * math.cos(a), -0.32 + 0.137 * math.sin(a), 3.0), 0.01, "bank_bronze", seg=3, joint=False)
    # brass plate on the left, night safe on the right
    box((-7.5, -0.075, 1.6), (0.74, 0.03, 0.66), "bank_gilt", bevel=0.008)
    kit.letters("EST. 1891\nSTILL\nCOUNTING", (-7.5, -0.094, 1.6), 0.15, "black", "plain", deep=0.002, wide=0.64)
    box((7.5, -0.08, 1.45), (0.62, 0.06, 0.8), "steel", bevel=0.01)
    box((7.5, -0.115, 1.35), (0.44, 0.02, 0.3), "bank_bronze", bevel=0.005)
    limb((7.38, -0.15, 1.3), (7.62, -0.15, 1.3), 0.014, "bank_gilt", seg=6, joint=False)
    kit.letters("NIGHT\nSAFE", (7.5, -0.114, 1.67), 0.13, "black", "plain", deep=0.002, wide=0.5)
    box((0, -0.05, 4.29), (16, 0.9, 0.28), "stone", bevel=0.015)
    box((0, -0.18, 4.54), (16, 1.16, 0.22), "stone", bevel=0.03)

    # ---- two floors behind columns
    z = SLAB
    arched = [(x, z + 0.7, 1.5, 2.95) for x in (-3.2, 0, 3.2)]
    square = [(x, 9.0, 1.3, 1.45) for x in (-3.2, 0, 3.2)]
    kit.wall(-5.4, 5.4, z - 0.02, CAP, "stone", [(x - w / 2, x + w / 2, a, a + h) for x, a, w, h in arched + square], y=0.4)
    for x, a, w, h in arched:
        arch_window(x, a, w, h, 0.4, frame="bank_bronze")
    for i, (x, a, w, h) in enumerate(square):
        kit.window(x, a, w, h, y=0.4, frame="bank_bronze", sill="stone", blind="paper" if i == 2 else None)
        surround(x, a, w, h, 0.4)
    box((0, 0.36, 8.72), (10.8, 0.16, 0.16), "stone", bevel=0)
    for s in (-1, 1):
        x = s * 6.68
        wing = [(x, 5.75, 1.0, 2.1), (x, 9.0, 1.0, 1.45)]
        kit.wall(min(s * 5.4, s * 7.985), max(s * 5.4, s * 7.985), z - 0.02, CAP, "stone", [(x - w / 2, x + w / 2, a, a + h) for x, a, w, h in wing], y=0.05)
        for k, (x, a, w, h) in enumerate(wing):
            kit.window(x, a, w, h, y=0.05, frame="bank_bronze", sill=None, bars=(2, 3 - k))
            box((x, 0.0, a - 0.06), (w + 0.3, 0.26, 0.12), "stone", bevel=0)
            surround(x, a, w, h, 0.05, hood=k == 0)
        box((x, 0.03, 5.15), (1.15, 0.1, 0.62), "stone", bevel=0)
        box((x, 0.02, 8.52), (1.3, 0.12, 0.14), "stone", bevel=0)
        for px, pw in ((s * 5.72, 0.54), (s * 7.69, 0.56)):
            box((px, 0.0, (z + CAP) / 2), (pw, 0.2, CAP - z), "stone", bevel=0)
            box((px, -0.03, z + 0.35), (pw + 0.05, 0.26, 0.7), "stone", bevel=0)
            for zz, more in ((CAP - 0.42, 0.02), (CAP - 0.2, 0.03), (CAP - 0.06, 0.05)):
                box((px, -0.02, zz), (pw + more, 0.22 + more * 2, 0.1), "stone", bevel=0)
    for x in COLUMNS:
        box((x, -0.05, z + 0.34), (1.0, 0.98, 0.68), "stone", bevel=0)
        box((x, -0.05, z + 0.66), (1.08, 1.06, 0.08), "stone", bevel=0.015)
        column(x, -0.05, z + 0.7, CAP)
    for a, b in zip(COLUMNS, COLUMNS[1:]):
        balustrade(a + 0.5, b - 0.5, -0.32, z, 0.66)

    # ---- what the columns carry
    entablature(-5.5, 5.5, -0.45, 0)
    kit.letters("SLOWLY BUT SOLVENTLY", (0, -0.465, 11.68), 0.46, "bank_bronze", "serif", deep=0.0, wide=9.4)
    for s in (-1, 1):
        entablature(min(s * 5.5, s * 7.98), max(s * 5.5, s * 7.98), -0.12, 0.012)
        balustrade(min(s * 5.95, s * 7.3), max(s * 5.95, s * 7.3), 0.1, ROOF, 0.85)
        box((s * 7.64, 0.12, ROOF + 0.44), (0.68, 0.6, 0.92), "stone", bevel=0)
        box((s * 7.62, 0.12, ROOF + 0.94), (0.74, 0.7, 0.1), "stone", bevel=0)
        urn(s * 7.62, 0.12, ROOF + 0.99, 1.0)
        box((s * 7.85, D / 2 + 0.2, ROOF + 0.33), (0.3, D - 0.4, 0.75), "stone", bevel=0)
        box((s * 7.84, D / 2 + 0.2, ROOF + 0.74), (0.32, D - 0.4, 0.08), "stone", bevel=0)
    pediment()
    kit.plain_sides(-W + 0.01, W - 0.01, 0.4, D, ROOF - 0.03, "stone")
    box((0, D / 2 + 0.1, ROOF - 0.12), (15.5, D - 0.4, 0.2), "gravel", bevel=0)
    box((0, D - 0.15, ROOF + 0.33), (15.4, 0.3, 0.75), "stone", bevel=0)
    # on the roof: a skylight over the vault, a chimney, and something humming
    box((0, 11, ROOF + 0.25), (4.4, 3.4, 0.6), "dark", bevel=0)
    prism([(-2.1, ROOF + 0.55), (2.1, ROOF + 0.55), (0, ROOF + 1.5)], 9.4, 12.6, "window")
    for y in (9.38, 10.2, 11, 11.8, 12.62):
        for s in (-1, 1):
            box((s * 1.05, y, ROOF + 1.04), (2.34, 0.06, 0.06), "dark", bevel=0, rot=(0, s * math.atan(0.95 / 2.1), 0))
    box((5.8, 9, ROOF + 0.9), (0.9, 1.5, 1.8), "stone", bevel=0)
    for y in (8.65, 9.35):
        cyl((5.8, y, ROOF + 2.05), 0.16, 0.6, "stucco_rose", seg=10, bevel=0)
    box((-5.4, 13, ROOF + 0.6), (1.6, 1.2, 1.2), "steel", bevel=0)
    cyl((-5.4, 13, ROOF + 1.22), 0.45, 0.08, "dark", seg=16, bevel=0)
    # a floor over the shop and a wall behind it, so that nobody looks up into an empty house
    box((0, D / 2, 4.3), (15.4, D - 0.9, 0.2), "dark", bevel=0)
    box((0, 3.6, 2.1), (15.4, 0.1, 4.2), "dark", bevel=0)
    kit.solid(-8, 8, 0.0, D, 4)
    thrifty(back=2.0)


def surround(x, z, w, h, y, hood=False):
    """A stone frame round a square window, with a hood on scrolls for the best floor."""
    for s in (-1, 1):
        box((x + s * (w / 2 + 0.08), y - 0.02, z + h / 2), (0.15, 0.09, h), "stone", bevel=0)
    box((x, y - 0.025, z + h + 0.09), (w + 0.31, 0.1, 0.18), "stone", bevel=0)
    if hood:
        box((x, y - 0.1, z + h + 0.24), (w + 0.34, 0.24, 0.1), "stone", bevel=0)
        half, base = (w + 0.34) / 2, z + h + 0.29
        prism([(x - half, base), (x + half, base), (x, base + 0.27)], y - 0.2, y + 0.02, "stone")


def entablature(x0, x1, y, drop):
    c, w = (x0 + x1) / 2, x1 - x0
    for lo, hi, out in ((CAP, 11.12, 0.0), (11.12, 11.34, 0.035), (11.34, 11.42, 0.1), (11.42, 12.0, 0.0), (12.0, ROOF - 0.03, -0.05)):
        box((c, (y - out + 0.45) / 2, (lo + hi) / 2 - drop), (w, 0.45 - y + out, hi - lo), "stone", bevel=0)
    a, b = (x0, x1) if w > 8 else (x0 + 0.24, x1 - 0.22)
    kit.cornice(a, b, 11.94 - drop, "stone", y=y, out=0.5, h=0.46)


# ---------------------------------------------------------------- the tenants' pieces

def bank_front(words, sign, ink, font, frame, riser, metal, low=0.5, size=0.6, wide=None):
    """Panes either side of a double door in the middle, and the name over all of it."""
    y, h, t = 0.12, 3.25, 0.09
    for s in (-1, 1):
        a, b = 1.38, 6.98
        c, w = s * (a + b) / 2, b - a
        box((c, y, low / 2), (w, 0.16, low), riser, bevel=0.012)
        if low > 0.4:
            for k in range(3):
                box((s * (a + (k + 0.5) * w / 3), y - 0.085, low / 2), (w / 3 - 0.3, 0.03, low - 0.2), frame, bevel=0.01)
        box((c, y - 0.03, low + 0.02), (w, 0.24, 0.05), metal, bevel=0.006)
        box((c, y + 0.01, (low + h) / 2), (w, 0.014, h - low - 0.04), "glass", bevel=0)
        for k in range(4):
            box((s * (a + t / 2 + k * (w - t) / 3), y, (low + h) / 2), (t, 0.12, h - low), frame, bevel=0.008)
        box((c, y, 2.62), (w, 0.1, 0.06), frame, bevel=0)
        # the posts of the door: half columns that think highly of themselves
        x = s * 1.2
        box((x, y - 0.03, h / 2), (0.36, 0.26, h), frame, bevel=0.012)
        for zz, dz, e in ((0.12, 0.24, 0.06), (h - 0.2, 0.06, 0.04), (h - 0.06, 0.12, 0.07)):
            box((x, y - 0.03, zz), (0.36 + e, 0.26 + e, dz), metal, bevel=0.01)
        kit.glass_door(s * 0.505, 0.99, 2.4, y + 0.02, frame, metal)
    box((0, y + 0.03, 2.84), (2.02, 0.014, 0.74), "glass", bevel=0)
    box((0, y, 2.46), (2.04, 0.12, 0.1), frame, bevel=0.01)
    box((0, y + 0.02, h - 0.03), (14, 0.13, 0.08), frame, bevel=0)
    kit.fascia(words, -7, 7, 3.29, sign, ink, font=font, h=0.86, size=size, trim=metal)
    box((0, 0.2, 3.74), (13.9, 0.36, 0.8), "black", bevel=0)


def rope(a, b, m="bank_velvet", z=0.92, sag=0.22, r=0.022, n=6):
    pts = [(a[0] + (b[0] - a[0]) * k / n, a[1] + (b[1] - a[1]) * k / n, z - sag * 4 * (k / n) * (1 - k / n)) for k in range(n + 1)]
    for p, q in zip(pts, pts[1:]):
        limb(p, q, r, m, seg=6, joint=False)


def rope_post(x, y, m="bank_gilt", h=1.0, block=False):
    lathe((x, y, 0), [(0.17, 0), (0.17, 0.025), (0.06, 0.06), (0.026, 0.1), (0.026, h - 0.12), (0.045, h - 0.1), (0.045, h - 0.05), (0.03, h - 0.03), (0.05, h + 0.02), (0.02, h + 0.06)], m, 7)
    if block:
        kit.solid(x - 0.13, x + 0.13, y - 0.13, y + 0.13, 1.0)


def queue(points, metal="bank_gilt", cloth="bank_velvet", block=False):
    """Posts with a rope from each to the next."""
    for p in points:
        rope_post(*p, metal, block=block)
    for a, b in zip(points, points[1:]):
        rope(a, b, cloth)
        if block:
            kit.solid(a[0], b[0], a[1] - 0.05, b[1] + 0.05, 0.95, 0.5)


def vault(x, y, z=1.42, r=1.12, ajar=False):
    """A round vault door in a steel wall; y is the wall behind it. Ajar: it stands open and there is nothing inside."""
    box((x, y - 0.06, z), (2 * r + 0.7, 0.12, 2 * r + 0.55), "steel", bevel=0.01)
    arc(x, z, r, r + 0.17, y - 0.22, y - 0.1, "bank_gilt", 0, math.tau, 32)
    for k in range(12):
        a = (k + 0.5) * math.tau / 12
        cyl((x + (r + 0.085) * math.cos(a), y - 0.225, z + (r + 0.085) * math.sin(a)), 0.03, 0.03, "bank_bronze", axis="Y", seg=5, bevel=0)

    def door():  # facing -Y, its middle at 0
        cyl((0, 0.06, 0), r - 0.02, 0.2, "steel", axis="Y", seg=32, bevel=0)
        cyl((0, -0.08, 0), r * 0.82, 0.1, "steel", axis="Y", seg=32, bevel=0)
        arc(0, 0, r * 0.62, r * 0.68, -0.15, -0.12, "bank_gilt", 0, math.tau, 28)
        for k in range(8):
            a = k * math.tau / 8
            box((r * 0.75 * math.cos(a), -0.15, r * 0.75 * math.sin(a)), (0.2, 0.07, 0.09), "bank_gilt", bevel=0, rot=(0, -a, 0))
        arc(0, 0, 0.3, 0.35, -0.33, -0.28, "bank_gilt", 0, math.tau, 20)
        cyl((0, -0.22, 0), 0.08, 0.22, "bank_gilt", axis="Y", seg=12, bevel=0)
        for k in range(5):
            a = k * math.tau / 5 + 0.3
            limb((0, -0.3, 0), (0.43 * math.cos(a), -0.3, 0.43 * math.sin(a)), 0.02, "bank_gilt", seg=6)
    if ajar:
        cyl((x, y - 0.13, z), r, 0.02, "black", axis="Y", seg=32, bevel=0)
        with kit.placed(x - r - 0.05, y - 0.2, z, -1.15):
            with kit.placed(r, 0, 0):
                door()
    else:
        with kit.placed(x, y - 0.16, z):
            door()
    for s in (-0.5, 0.5):
        box((x - r - 0.12, y - 0.24, z + s), (0.16, 0.2, 0.3), "bank_bronze", bevel=0.01)


def tellers(x0, x1, y, signs, shut=()):
    """A panelled counter with a brass grille over it, one window for each sign."""
    n = len(signs)
    w, c, step = x1 - x0, (x0 + x1) / 2, (x1 - x0) / n
    kit.counter(c, y, w, 0.55, 1.08, "wood", "bank_green")
    box((c, y - 0.29, 0.1), (w + 0.02, 0.05, 0.2), "bank_green", bevel=0)
    box((c, y + 0.05, 2.36), (w + 0.1, 0.3, 0.34), "wood", bevel=0.012)
    box((c, y + 0.03, 2.55), (w + 0.24, 0.42, 0.07), "wood", bevel=0.015)
    for k in range(n + 1):
        x = x0 + k * step
        box((x, y + 0.05, 1.65), (0.13, 0.2, 1.1), "wood", bevel=0.01)
        box((x, y - 0.06, 1.18), (0.17, 0.06, 0.12), "bank_gilt", bevel=0)
    for k, words in enumerate(signs):
        x = x0 + (k + 0.5) * step
        for s in (-0.25, 0.25):
            box((x + s * step, y - 0.285, 0.62), (step * 0.42, 0.03, 0.62), "wood", bevel=0.012)
        box((x, y - 0.11, 2.36), (step - 0.3, 0.03, 0.27), "bank_green", bevel=0.005)
        kit.letters(words, (x, y - 0.13, 2.36), 0.17, "bank_gilt", "serif", deep=0.002, wide=step - 0.45)
        half = step / 2 - 0.065
        gap = 0.0 if k in shut else 0.3  # where the money goes through
        for j in range(1, 9):
            xx = x - half + j * 2 * half / 9
            low = 1.12 + (gap if 2 < j < 7 else 0)
            limb((xx, y + 0.05, low), (xx, y + 0.05, 2.2), 0.011, "bank_gilt", seg=4, joint=False)
        for zz in (1.46, 1.95):
            box((x, y + 0.05, zz), (2 * half, 0.025, 0.03), "bank_gilt", bevel=0)
        if k in shut:
            box((x, y + 0.09, 1.65), (2 * half, 0.02, 1.08), "bank_green", bevel=0)
        else:
            cyl((x - 0.45, y - 0.12, 1.15), 0.045, 0.03, "bank_gilt", seg=8, bevel=0)  # the bell


def ceiling_fan(name, x, y, z=3.0, metal="bank_gilt", wood="wood"):
    cyl((x, y, z + 0.17), 0.015, 0.26, metal, seg=6, bevel=0)
    with part(f"move_turn_{name}", (x, y, z)):
        cyl((x, y, z), 0.1, 0.12, metal, seg=12, bevel=0)
        for k in range(4):
            a = k * math.pi / 2 + 0.4
            box((x + 0.45 * math.cos(a), y + 0.45 * math.sin(a), z), (0.72, 0.15, 0.015), wood, bevel=0, rot=(0.15, 0, a))


def coin_sign(x, z, y=-0.14, r=0.42):
    """A cent the size of a cartwheel, hung out over the pavement."""
    limb((x, y, z + r + 0.1), (x, y - 1.2, z + r + 0.1), 0.022, "bank_bronze", seg=6, joint=False)
    mid = y - 0.68
    for s in (-0.2, 0.2):
        limb((x, mid + s, z + r + 0.1), (x, mid + s, z + r - 0.08), 0.01, "bank_bronze", seg=5, joint=False)
    cyl((x, mid, z), r, 0.07, "bank_gilt", axis="X", seg=28, bevel=0)
    for s in (-1, 1):
        with kit.placed(x + 0.036 * s, mid, z, s * math.pi / 2):
            arc(0, 0, r - 0.05, r, -0.02, 0, "bank_gilt", 0, math.tau, 28)
            kit.letters("1¢", (0, -0.004, 0), 0.5, "bank_bronze", "plain", deep=0.012)


def topiary(x, y, pot="stone"):
    """A clipped bay tree in an urn."""
    lathe((x, y, 0), [(0.24, 0), (0.24, 0.07), (0.13, 0.12), (0.15, 0.2), (0.3, 0.42), (0.33, 0.56), (0.28, 0.57)], pot, 10)
    limb((x, y, 0.5), (x, y, 1.1), 0.025, "wood", seg=6, joint=False)
    sphere((x, y, 0.62), 0.24, "foliage_dark", scale=(1, 1, 0.45), seg=7)
    for k in range(7):  # clipped, but it is still a plant
        a, t = k * 2.4, 1 - 2 * (k + 0.5) / 7
        q = math.sqrt(1 - t * t) * 0.12
        sphere((x + q * math.cos(a), y + q * math.sin(a), 1.35 + 0.13 * t), 0.26, "foliage_dark", seg=8)
    kit.solid(x - 0.3, x + 0.3, y - 0.3, y + 0.3, 1.6)


def post_sign(words, x, y, m, ink, metal="bank_gilt", font="serif", w=0.62, h=0.8):
    """A framed notice on a stand, for the pavement."""
    lathe((x, y, 0), [(0.2, 0), (0.2, 0.025), (0.03, 0.07), (0.02, 0.9)], metal, 12)
    box((x, y, 1.3), (w + 0.07, 0.035, h + 0.07), metal, bevel=0.008)
    box((x, y - 0.016, 1.3), (w, 0.02, h), m, bevel=0)
    kit.letters(words, (x, y - 0.029, 1.3), h * 0.55 / (words.count("\n") + 1), ink, font, deep=0.002, wide=w * 0.86)
    kit.solid(x - w / 2, x + w / 2, y - 0.12, y + 0.12, 1.7)


# ---------------------------------------------------------------- the tenants

NAME = "FIRST SAVINGS & PATIENCE"


def people():
    kit.shop_room(-7, 7, floor="checker", walls="plaster", ceiling="plaster", h=3.32)
    bank_front(NAME, "bank_green", "bank_gilt", "serif", "bank_bronze", "bank_green", "bank_gilt")
    for x in (-4.6, 2.9):
        ceiling_fan("a" if x < 0 else "b", x, 1.35)
    box((0, 3.13, 0.5), (13.9, 0.05, 1.0), "wood", bevel=0)
    vault(-4.7, 3.1)
    tellers(-1.6, 6.7, 2.15, ("OPEN", "BACK IN 5 YEARS", "LUNCH"), shut=(1,))
    # the ledgers behind the counter
    for x in (-0.2, 5.4):
        for j, z in enumerate(kit.shelves(x, 2.98, 2.3, 2.9, 5)[2:]):
            for k in range(7):
                box((x - 0.95 + k * 0.3, 2.96, z + 0.15), (0.22, 0.2, 0.3 - 0.03 * ((k + j) % 3)), ("bank_velvet", "bank_green", "bank_bronze")[(k + j) % 3], bevel=0)
    queue([(-3.0, 0.75), (-1.6, 0.75), (-1.6, 1.45), (-3.0, 1.45)])
    # in the window: the reward for a lifetime of saving
    for x, y, z, s in ((5.0, 0.62, 0, 0.44), (5.6, 0.62, 0, 0.44), (6.2, 0.62, 0, 0.44), (5.3, 0.66, 0.36, 0.44), (5.9, 0.66, 0.36, 0.44), (5.6, 0.7, 0.72, 0.44)):
        box((x, y, 0.55 + z / 2), (0.56, 0.42, 0.24 + z), "bank_green", bevel=0)
        pig(x, y, 0.67 + z, s, "bank_gilt" if z > 0.7 else "bank_pig", 0.35, seg=9)
    box((5.6, 0.6, 0.22), (1.9, 0.6, 0.44), "wood", bevel=0.01)
    kit.poster("3% INTEREST\n0% DRAMA", 4.05, 1.08, 1.3, 0.72, "paper", "bank_green", y=0.1, font="plain", size=0.19)
    kit.poster("ASK\nABOUT\nOUR\nPEN", -2.8, 1.13, 0.8, 0.95, "paper", "bank_velvet", y=0.1, font="plain", size=0.17)
    # the pavement
    for s in (-1, 1):
        topiary(s * 1.95, -0.5)
    queue([(-5.6, -1.1), (-4.3, -1.1), (-3.0, -1.1)], block=True)
    post_sign("QUEUE\nHERE.\nIT BUILDS\nCHARACTER", -6.2, -1.1, "bank_green", "bank_gilt", font="plain")
    box((0, -0.62, 0.012), (1.8, 1.0, 0.024), "bank_velvet", bevel=0)
    coin_sign(-6.6, 3.62)
    kit.person(-0.2, 2.68)
    kit.person(-0.2, 1.35, math.pi)
    thrifty(front=0.0)


def closing():
    kit.shop_room(-7, 7, floor="checker", walls="plaster", ceiling="plaster", h=3.32, rows=1)
    bank_front(NAME, "bank_green", "bank_gilt", "serif", "bank_bronze", "bank_green", "bank_gilt")
    box((0, 3.13, 0.5), (13.9, 0.05, 1.0), "wood", bevel=0)
    vault(-4.7, 3.1, ajar=True)
    kit.board("I.O.U.", (-4.45, 2.93, 1.3), 0.7, 0.4, "paper", "black", font="type", y_deep=0.02)
    tellers(-1.6, 6.7, 2.15, ("CLOSED", "CLOSED", "STILL LUNCH"), shut=(0, 1))
    for x in (-0.2, 5.4):
        kit.shelves(x, 2.98, 2.3, 2.9, 5)
    # the news, on the glass
    # a banner over the first half of the name: what is left to read is "out of patience"
    box((-1.45, -0.185, 3.72), (4.84, 0.03, 0.66), "tape_red", bevel=0, rot=(0, 0.02, 0))
    o = kit.letters("OUT OF", (-0.75, -0.205, 3.72), 0.62, "paper", "tall", deep=0.004)
    o.rotation_euler[1] = 0.02
    kit.board("LAST DAYS\nWITHDRAW YOUR MONEY\nAND YOUR EXPECTATIONS", (4.15, 0.02, 1.95), 3.2, 1.1, "paper", "bank_velvet", font="tall")
    kit.poster("PENS\n10¢\nCHAIN\nEXTRA", -2.25, 1.75, 0.8, 1.05, "paper", "black", y=0.1, size=0.2)
    kit.poster("YOUR BRANCH\nIS NOW\nAN APP.\nTHE APP IS\nDOWN.", -6.05, 1.75, 0.95, 1.15, "paper", "black", y=0.1, font="type", size=0.13)
    # out on the pavement: the safe on its trolley, and pigs looking for a home
    x, y = 5.7, -0.85
    box((x, y, 0.2), (1.1, 0.85, 0.06), "wood", bevel=0.01)
    for sx in (-0.4, 0.4):
        for sy in (-0.3, 0.3):
            cyl((x + sx, y + sy, 0.085), 0.085, 0.05, "black", axis="X", seg=12, bevel=0)
            box((x + sx, y + sy, 0.14), (0.09, 0.06, 0.08), "steel", bevel=0)
    for sx in (-0.4, 0.4):
        limb((x + sx, y + 0.38, 0.2), (x + sx, y + 0.44, 1.05), 0.018, "steel", seg=6)
    limb((x - 0.4, y + 0.44, 1.05), (x + 0.4, y + 0.44, 1.05), 0.018, "steel", seg=6)
    box((x, y, 0.71), (0.86, 0.68, 0.96), "bank_green", bevel=0.03)
    box((x, y - 0.35, 0.72), (0.7, 0.05, 0.8), "bank_green", bevel=0.015)
    cyl((x - 0.12, y - 0.39, 0.72), 0.08, 0.05, "bank_gilt", axis="Y", seg=14, bevel=0)
    limb((x + 0.15, y - 0.42, 0.72), (x + 0.15, y - 0.42, 0.55), 0.016, "bank_gilt", seg=6)
    for zz in (0.45, 1.0):
        box((x + 0.37, y - 0.35, zz), (0.05, 0.08, 0.13), "bank_gilt", bevel=0)
    kit.poster("EMPTY.\nWE CHECKED.", x - 0.02, 0.96, 0.62, 0.24, "paper", "black", y=y - 0.376, font="type", size=0.13)
    kit.solid(x - 0.55, x + 0.55, y - 0.45, y + 0.48, 1.2)
    x, y = -3.4, -0.8
    for sx, sy, w, d in ((0, -0.39, 1.3, 0.02), (0, 0.39, 1.3, 0.02), (-0.64, 0, 0.02, 0.76), (0.64, 0, 0.02, 0.76)):
        box((x + sx, y + sy, 0.24), (w, d, 0.48), "cardboard", bevel=0)
    for sy, tilt in ((-0.5, 0.7), (0.5, -0.7)):
        box((x, y + sy, 0.41), (1.28, 0.3, 0.015), "cardboard", bevel=0, rot=(tilt, 0, 0))
    box((x, y, 0.2), (1.26, 0.74, 0.02), "cardboard", bevel=0)
    for k, (sx, sy, sz, t) in enumerate(((-0.38, -0.16, 0.22, 0.3), (0.05, -0.18, 0.24, 1.0), (0.42, -0.1, 0.22, 2.8), (-0.3, 0.2, 0.24, 2.2), (0.2, 0.2, 0.25, 0.1), (-0.05, 0.02, 0.47, 0.5))):
        pig(x + sx, y + sy, sz, 0.4, "bank_pig", t, seg=10)
    kit.solid(x - 0.68, x + 0.68, y - 0.58, y + 0.5, 0.9)
    kit.board("FREE TO A GOOD HOME", (x, y - 0.53, 0.2), 1.2, 0.24, "paper", "black", font="type", y_deep=0.02)
    for k, (bx, by, s, t) in enumerate(((-5.6, -0.6, 0.56, 0.2), (-6.3, -0.65, 0.5, -0.15), (-5.65, -0.62, 0.42, 0.6))):
        z = 0.56 if k == 2 else 0
        box((bx, by, z + s / 2), (s, s, s), "cardboard", bevel=0.01, rot=(0, 0, t))
        box((bx, by, z + s + 0.002), (s, 0.07, 0.004), "paper", bevel=0, rot=(0, 0, t))
    kit.solid(-6.6, -5.25, -0.95, -0.25, 1)
    rope_post(-1.75, -0.6, block=True)
    rope_post(1.75, -0.6, block=True)
    rope((-1.75, -0.6), (1.75, -0.6), sag=0.3, n=9)
    kit.board("NO.", (0, -0.63, 0.6), 0.5, 0.26, "paper", "black", font="type", y_deep=0.015)
    kit.solid(-1.75, 1.75, -0.66, -0.54, 0.95)
    kit.person(4.7, 2.68)
    kit.person(-2.4, -1.15, 1.9)
    thrifty(front=0.0)


def ai():
    kit.shop_room(-7, 7, floor="marble", walls="white", light="glow_cool", rows=3, h=3.32)
    bank_front("RUNWAY CAPITAL", "black", "glow_white", "tech", "black", "black", "white", low=0.12, size=0.62)
    # the partner: a face as large as a wall
    x, y = -4.0, 3.1
    box((x, y, 1.82), (5.5, 0.08, 2.62), "black", bevel=0.01)
    box((x, y - 0.045, 1.82), (5.36, 0.01, 2.48), "screen_purple", bevel=0)
    f = y - 0.06
    for s in (-1, 1):
        with part(f"move_blink_{'l' if s < 0 else 'r'}", (x + s * 0.62, f, 2.52)):
            arc(x + s * 0.62, 2.4, 0.2, 0.3, f - 0.01, f, "glow_cyan", 0, math.pi, 12)
    arc(x, 2.18, 0.5, 0.6, f - 0.01, f, "glow_cyan", math.pi * 1.12, math.pi * 1.88, 14)
    kit.letters("WE LOVE IT.", (x, f, 1.3), 0.34, "glow_white", "plain", deep=0.004)
    kit.letters("WE'LL CIRCLE BACK.", (x, f, 0.9), 0.34, "glow_white", "plain", deep=0.004, wide=4.9)
    # where founders stand
    for r, z in ((1.0, 0.12), (0.82, 0.24)):
        cyl((x, 1.45, z), r, 0.14, "bank_velvet", seg=32, bevel=0)
        torus((x, 1.45, z + 0.06), r, 0.018, "bank_gilt", seg=32, sides=5)
    for s in (-0.13, 0.13):  # two feet, worn into the velvet
        for dy, sy in ((0.07, 1.6), (-0.13, 1.0)):
            cyl((x + s, 1.45 + dy, 0.314), 0.06, 0.004, "bank_gilt", seg=12, bevel=0)
    cyl((x, 1.45, 3.12), 0.13, 0.26, "black", r2=0.09, seg=16, bevel=0)
    cyl((x, 1.45, 2.985), 0.11, 0.01, "glow_white", seg=16, bevel=0)
    # term sheets, and what becomes of them
    machine(4.3, 1.35)
    kit.letters("WE BACK", (0.35, 3.14, 2.2), 0.42, "black", "plain", deep=0.015)
    kit.letters("FOUNDERS", (0.35, 3.14, 1.75), 0.42, "black", "plain", deep=0.015)
    kit.letters("away, slowly", (0.35, 3.14, 1.35), 0.24, "bank_velvet", "type", deep=0.008)
    for k, (px, words) in enumerate(((2.5, "EXIT"), (5.75, "PIVOT"), (6.45, "ALSO PIVOT"))):  # the portfolio, under spotlights
        box((px, 2.3 if k else 2.5, 0.55), (0.5, 0.5, 1.06), "white", bevel=0.01)
        kit.letters(words, (px, (2.3 if k else 2.5) - 0.254, 0.86), 0.13, "black", "plain", deep=0.002, wide=0.44)
    pig(2.5, 2.5, 1.08, 0.46, "bank_gilt", 0.5)
    for k in range(5):  # what is left of a pig
        a = k * 1.3
        box((5.75 + 0.12 * math.cos(a), 2.3 + 0.12 * math.sin(a), 1.12), (0.13, 0.1, 0.02), "bank_pig", bevel=0, rot=(0.5 * math.sin(a), 0.6, a))
    pig(6.45, 2.3, 1.08, 0.4, "bank_pig", 2.4, seg=10)
    # the tickers over the panes
    for tx, words in ((-4.18, "DRY POWDER: $4.1B"), (4.18, "CHEQUES WRITTEN: 0")):
        box((tx, 0.3, 2.93), (5.3, 0.08, 0.44), "black", bevel=0)
        kit.letters(words, (tx, 0.255, 2.93), 0.32, "glow_amber", "tech", deep=0.003, wide=5.0)
    # the pavement
    queue([(-5.9, -1.1), (-4.5, -1.1), (-3.1, -1.1), (-1.7, -1.1)], "steel", "bank_velvet", block=True)
    x, y = 2.0, -0.75
    box((x, y, 0.62), (0.44, 0.34, 1.24), "black", bevel=0.03)
    box((x, y - 0.03, 1.42), (0.5, 0.12, 0.56), "black", bevel=0.02)
    box((x, y - 0.095, 1.42), (0.44, 0.01, 0.5), "screen_purple", bevel=0)
    kit.letters("NOW\nIGNORING\nNo. 48,211", (x, y - 0.104, 1.42), 0.13, "glow_cyan", "plain", deep=0.002, wide=0.4)
    box((x, y - 0.175, 0.95), (0.2, 0.02, 0.03), "steel", bevel=0)
    box((x, y - 0.2, 0.87), (0.13, 0.004, 0.17), "paper", bevel=0, rot=(-0.25, 0, 0))
    kit.solid(x - 0.26, x + 0.26, y - 0.2, y + 0.18, 1.7)
    post_sign("PITCH IN\n9 SECONDS\n(8 IF YOU\nSMILE)", 5.9, -0.9, "black", "white", "steel", "plain")
    box((0, -0.62, 0.012), (1.8, 1.0, 0.024), "black", bevel=0)
    thrifty(front=0.0)


def machine(x, y):
    """Prints term sheets; the shredder right under it takes them. The paper bobs, the rollers turn."""
    w = 1.7
    for s in (-1, 1):
        box((x + s * (w / 2 - 0.05), y, 1.2), (0.1, 0.5, 2.4), "steel", bevel=0.01)
    box((x, y, 2.18), (w + 0.1, 0.72, 0.5), "white", bevel=0.04)
    box((x, y - 0.36, 2.22), (w - 0.25, 0.02, 0.3), "black", bevel=0.005)
    kit.letters("TERM SHEETS", (x, y - 0.374, 2.22), 0.21, "glow_cyan", "tech", deep=0.002, wide=w - 0.4)
    box((x, y - 0.12, 1.925), (w - 0.4, 0.2, 0.03), "black", bevel=0)
    with part("move_bob_sheet", (x, y - 0.12, 1.6)):
        box((x, y - 0.12, 1.55), (0.86, 0.008, 0.94), "paper", bevel=0)
        kit.letters("$5M", (x, y - 0.126, 1.72), 0.3, "black", "serif", deep=0.002)
        kit.letters("non-binding", (x, y - 0.126, 1.46), 0.14, "black", "type", deep=0.002, wide=0.76)
        for k in range(2):
            box((x, y - 0.1265, 1.33 - k * 0.07), (0.66, 0.003, 0.018), "steel", bevel=0)
    # the shredder: a mouth with two rollers, and a bin that is nearly full
    box((x, y + 0.2, 0.98), (w - 0.2, 0.22, 0.36), "tape_red", bevel=0.01)
    box((x, y - 0.4, 0.93), (w - 0.2, 0.08, 0.28), "tape_red", bevel=0.01)
    for s in (-1, 1):
        box((x + s * (w / 2 - 0.16), y - 0.12, 0.98), (0.12, 0.6, 0.36), "tape_red", bevel=0.01)
    kit.letters("DUE DILIGENCE", (x, y - 0.445, 0.93), 0.2, "white", "plain", deep=0.004, wide=w - 0.4)
    with part("move_wheel_teeth", (x, y - 0.12, 1.06)):
        cyl((x, y - 0.12, 1.06), 0.09, w - 0.46, "steel", axis="X", seg=8, bevel=0)
        for k in range(9):
            cyl((x - 0.56 + k * 0.14, y - 0.12, 1.06), 0.125, 0.04, "steel", axis="X", seg=6, bevel=0)
    box((x, y - 0.1, 0.08), (w - 0.2, 0.62, 0.1), "black", bevel=0.01)
    for s in (-1, 1):
        box((x, y - 0.1 + s * 0.3, 0.46), (w - 0.24, 0.012, 0.66), "glass", bevel=0)
    for k in range(70):  # strips of good news
        a = k * 2.399
        r = 0.28 * math.sqrt((k % 23) / 23)
        z = 0.17 + 0.42 * (k / 70)
        box((x + 2.2 * r * math.cos(a), y - 0.1 + 0.85 * r * math.sin(a), z), (0.32, 0.014, 0.03), "paper", bevel=0, rot=(0.7 * math.sin(k), 0.8 * math.sin(k * 1.7), a * 1.3))
    box((x, y - 0.1, 0.32), (w - 0.5, 0.36, 0.36), "paper", bevel=0.05)


MODELS = {
    "row_bank": ("neoclassical savings bank in stone over a shop: four Ionic columns, a pediment with a clock, a gilt piggy bank on top, 16 m wide", house),
    "row_bank_people": ("shop floor: a savings bank with brass teller grilles, a vault door and queue ropes", people),
    "row_bank_closing": ("shop floor: the savings bank's last weeks, its vault open and empty", closing),
    "row_bank_ai": ("shop floor: a venture fund run by a face on a screen, with a term sheet printer over a shredder", ai),
}
