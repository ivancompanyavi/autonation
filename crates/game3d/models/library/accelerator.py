"""The Accelerator: the old market hall and railway station that closes the view at the end of Runway Row, and
the start-up accelerator that has moved into it.

`row_accelerator` is the building, 40 m wide and 16 m deep, lobby and glass front included. Over its door is a flat
place for a sign, 9 x 2.4 m, which `row_accelerator_0` to `_5` fill one at a time: the street's counter of employed
humans, one a funding round. `row_accelerator_humans` and `row_accelerator_robots` furnish the lobby, one at a
time. All of them share the building's origin.
"""
import math
import random

import bmesh
import bpy
from mathutils import Vector

from library import kit
from shapes import Ctx, _link, _obj, box, cyl, limb, loft, part, sphere, torus

FLAT = {
    "accelerator_copper": ((0.30, 0.50, 0.43), 0.15, 0.6),
    "accelerator_trim": ((0.80, 0.75, 0.65), 0.0, 0.8),
    "accelerator_hot": ((0.93, 0.27, 0.11), 0.0, 0.35),
    "accelerator_green": ((0.10, 0.22, 0.20), 0.1, 0.4),
}

MID = 0.5  # the face of the middle, between the towers
WING = 1.0  # the face of the wings
SPRING = 11.0  # where the great arch begins to bend
R_GLASS, R_OUT = 7.4, 10.6
SIGN = (9.0, 2.4, 6.85)  # the flat place for the counter: width, height, middle
LOBBY = (-6.7, 6.7, 1.1, 4.2, 4.2)  # x0, x1, y0, y1, height


# ---------------------------------------------------------------- shapes with curves

def prism(points, y0, y1, m, bevel=0.0):
    """A flat shape, points (x, z) in order round it, made as thick as from y0 to y1."""
    bm = bmesh.new()
    a, b = ([bm.verts.new((x, y, z)) for x, z in points] for y in (y0, y1))
    bm.faces.new(a)
    bm.faces.new(b)
    n = len(points)
    for k in range(n):
        bm.faces.new((a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return _link(_obj(bm, "prism"), m, bevel)


def ring(x, z, r0, r1, y0, y1, m, a0=0.0, a1=math.pi, seg=24, sides=(0, 1, 3)):
    """A bent bar from radius r0 to r1 round (x, z), from angle a0 to a1 (0 is to the right, a half turn to the left).
    `sides`: which are there: 0 front, 1 outside, 2 back, 3 inside; the back is always against something."""
    bm = bmesh.new()
    rows = []
    for k in range(seg + 1):
        a = a0 + (a1 - a0) * k / seg
        c, s = math.cos(a), math.sin(a)
        rows.append([bm.verts.new((x + r * c, y, z + r * s)) for r, y in ((r0, y0), (r1, y0), (r1, y1), (r0, y1))])
    for p, q in zip(rows, rows[1:]):
        for j in sides:
            bm.faces.new((p[j], q[j], q[(j + 1) % 4], p[(j + 1) % 4]))
    for v in [v for v in bm.verts if not v.link_faces]:
        bm.verts.remove(v)
    return _link(_obj(bm, "ring"), m, 0)


def arc(x, z, r, seg=12, a0=0.0, a1=math.pi):
    return [(x + r * math.cos(a0 + (a1 - a0) * k / seg), z + r * math.sin(a0 + (a1 - a0) * k / seg)) for k in range(seg + 1)]


def spandrels(x, z, r, y0, y1, m, seg=6):
    """Fills the corners over a round arch in a square hole: the arch begins at height z."""
    for s in (-1, 1):
        prism([(x + s * r * math.cos(k * math.pi / 2 / seg), z + r * math.sin(k * math.pi / 2 / seg)) for k in range(seg + 1)]
              + [(x + s * r, z + r)], y0, y1, m)


def round_window(x, z, w, h, y, wall, frame="paper", pane="window", deep=0.22, bars=1, rows=2, sill=True, louvres=False):
    """A window with a round head in a square hole w x h (kit.wall makes the hole)."""
    r, up = w / 2, z + h - w / 2
    spandrels(x, up, r, y, y + 0.34, wall)
    prism([(x - r, z), (x + r, z), *arc(x, up, r)], y + deep + 0.02, y + deep + 0.06, pane)
    if louvres:
        n = int(h / 0.26)
        for k in range(n):
            zz = z + (k + 0.5) * h / n
            half = r if zz < up else math.sqrt(max(0.01, r * r - (zz - up) ** 2))
            box((x, y + deep - 0.06, zz), (half * 2, 0.2, 0.03), frame, bevel=0, rot=(0.6, 0, 0))
    else:
        f = 0.08
        ring(x, up, r - f, r, y + deep - 0.05, y + deep + 0.03, frame, seg=10)
        for s in (-1, 1):
            box((x + s * (r - f / 2), y + deep - 0.01, (z + up) / 2), (f, 0.08, up - z), frame, bevel=0)
        for k in range(rows + 1):
            box((x, y + deep - 0.005, z + f / 2 + k * (up - z - f / 2) / rows), (w - f, 0.07, 0.06), frame, bevel=0)
        for k in range(1, bars + 1):
            box((x - r + k * w / (bars + 1), y + deep, (z + up + r * 0.9) / 2), (0.05, 0.06, up - z + r * 0.9), frame, bevel=0)
    ring(x, up, r + 0.02, r + 0.26, y - 0.09, y + 0.05, "accelerator_trim", seg=10)
    prism([(x - 0.13, up + r - 0.03), (x + 0.13, up + r - 0.03), (x + 0.2, up + r + 0.42), (x - 0.2, up + r + 0.42)], y - 0.17, y + 0.05, "accelerator_trim")
    for s in (-1, 1):
        box((x + s * (r + 0.14), y - 0.03, up - 0.08), (0.34, 0.2, 0.16), "accelerator_trim", bevel=0)
    if sill:
        box((x, y - 0.04, z - 0.07), (w + 0.5, 0.36, 0.14), "accelerator_trim", bevel=0.015)


def tube(points, r, m, seg=12, inside=None):
    """A smooth pipe along points; `inside`: a material for its inner face, when one can look into it."""
    pts = [Vector(p) for p in points]
    for rr, mat, flip in ((r, m, False), (r - 0.03, inside, True)):
        if not mat:
            continue
        bm = bmesh.new()
        rows = []
        for i, p in enumerate(pts):
            t = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
            side = t.cross(Vector((0, 0, 1))).normalized()
            up = side.cross(t)
            rows.append([bm.verts.new(p + rr * (math.cos(k * math.tau / seg) * side + math.sin(k * math.tau / seg) * up)) for k in range(seg)])
        for a, b in zip(rows, rows[1:]):
            for k in range(seg):
                f = (a[k], a[(k + 1) % seg], b[(k + 1) % seg], b[k])
                bm.faces.new(tuple(reversed(f)) if flip else f)
        _link(_obj(bm, "tube"), mat, 0, smooth=True)


def bent_words(words, x, z, r, y, size, m, font="plain", deep=0.05, space=0.16):
    """Letters that stand on an arch: r is the radius of their middle. Reads from left to right over the top."""
    made = [(None if ch == " " else kit.letters(ch, (0, 0, 0), size, m, font, deep=deep)) for ch in words]
    bpy.context.view_layer.update()
    wide = [size * 0.32 if o is None else o.dimensions.x for o in made]
    a = -(sum(wide) + space * (len(words) - 1)) / 2 / r
    for o, w in zip(made, wide):
        a += w / 2 / r
        if o:
            o.location = (x + r * math.sin(a), y, z + r * math.cos(a))
            o.rotation_euler = (math.pi / 2, a, 0)
        a += (w / 2 + space) / r


def courses(x0, x1, y0, y1, z0, z1, m="stone", n=6, gap=0.05, bevel=0.0):
    """A pier of big blocks with a groove between one course and the next."""
    c, w, h = (x0 + x1) / 2, x1 - x0, (z1 - z0) / n
    box((c, (y0 + y1) / 2 + gap, (z0 + z1) / 2), (w - gap * 2, y1 - y0, z1 - z0 - 0.02), m, bevel=0)
    for k in range(n):
        box((c, (y0 + y1) / 2, z0 + (k + 0.5) * h), (w, y1 - y0, h - gap), m, bevel=bevel)


def thrift(big=0.9, solid=True):
    """Letters are most of a model's triangles: fewer corners on all of them, and no sides on the small ones."""
    for o in Ctx.collection.objects:
        if o.type == "FONT":
            o.data.resolution_u = 2 if o.data.size >= big else 1
            if o.data.size < big or not solid:
                o.data.extrude = 0


def hedge(x, y, z, w, d, h, m="foliage", core="accelerator_green", leaves=100):
    """A clipped hedge: a dark box that isn't quite, with leaves sticking out of its front, ends and top."""
    chance = random.Random(round(x * 10))
    bm = bmesh.new()
    n = max(2, round(w / 0.45))
    ringed = [(-1, 0), (-1.04, 0.45), (-0.95, 0.9), (-0.45, 1.03), (0.45, 1.03), (0.95, 0.9), (1.04, 0.45), (1, 0)]
    rows = [[bm.verts.new((x - w / 2 + k * w / n + chance.uniform(-0.03, 0.03), y + q * d / 2 + chance.uniform(-0.035, 0.035),
                           z + u * h + (chance.uniform(-0.035, 0.035) if u else 0))) for q, u in ringed] for k in range(n + 1)]
    for a, b in zip(rows, rows[1:]):
        for j in range(len(ringed) - 1):
            bm.faces.new((a[j], b[j], b[j + 1], a[j + 1]))
    bm.faces.new(rows[0])
    bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    _link(_obj(bm, "hedge"), core, 0, smooth=True)
    bm = bmesh.new()
    for k in range(leaves):
        u, v = chance.uniform(-0.5, 0.5), chance.uniform(0.04, 1.0)
        if k % 5 < 2:
            c, n = Vector((x + u * w, y + (v - 0.5) * d, z + h * 1.04)), Vector((0, 0, 1))
        elif k % 10 == 2:
            s = 1 if k % 20 == 2 else -1
            c, n = Vector((x + s * w / 2, y + u * d, z + v * h)), Vector((s, 0, 0))
        else:
            c, n = Vector((x + u * w, y - d / 2 * 1.05, z + v * h)), Vector((0, -1, 0))
        n = (n + Vector([chance.uniform(-0.45, 0.45) for _ in range(3)])).normalized()
        a = n.orthogonal().normalized()
        a = (a * math.cos(k) + n.cross(a) * math.sin(k)) * chance.uniform(0.08, 0.13)
        b = n.cross(a) * 0.62
        c = c + n * 0.03
        bm.faces.new([bm.verts.new(q) for q in (c + a, c + b, c - a - b * 0.4)])
    _link(_obj(bm, "leaves"), m, 0)


def palm(x, y, h=1.7, pot="stucco_rose", leaves=13, seed=1):
    """A pot plant with long bent leaves, each a strip seen from both sides."""
    cyl((x, y, 0.24), 0.17, 0.4, pot, r2=0.23, seg=12, bevel=0.01)
    chance = random.Random(seed)
    for m, first in (("foliage", 0), ("foliage_dark", 1)):
        bm = bmesh.new()
        for k in range(first, leaves, 2):
            a, long = k * 2.4, h * chance.uniform(0.45, 0.62)
            lean = 0.25 + 0.75 * k / leaves
            out, side = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
            rows = []
            for j in range(5):
                t = j / 4
                c = Vector((x, y, 0.42)) + out * (long * lean * t) + Vector((0, 0, (h - 0.42) * (1.05 - 0.5 * lean) * (t * (1.75 - 0.75 * t * (1 + lean * 0.7)))))
                c.x, c.y = min(max(c.x, -6.5), 6.5), min(max(c.y, 1.3), 4.05)
                wide = (0.012, 0.06, 0.075, 0.05, 0.004)[j]
                rows.append((c - side * wide, c + side * wide))
            for f in (1, -1):
                v = [[bm.verts.new(q + Vector((0, 0, 0.003 * f))) for q in row] for row in rows]
                for p, q in zip(v, v[1:]):
                    quad = (p[0], p[1], q[1], q[0])
                    bm.faces.new(quad if f > 0 else tuple(reversed(quad)))
        _link(_obj(bm, "palm"), m, 0, smooth=True)


def bullseye(x, y, z, r):
    """A round window in a stone ring."""
    cyl((x, y - 0.02, z), r, 0.04, "window", axis="Y", seg=20, bevel=0)
    ring(x, z, r - 0.02, r + 0.2, y - 0.14, y + 0.02, "accelerator_trim", 0, math.tau, seg=20)
    for k in range(4):
        a = k * math.pi / 2
        box((x, y - 0.06, z), (r * 2, 0.05, 0.05), "paper", bevel=0, rot=(0, k * math.pi / 4, 0)) if k < 2 else None
        box((x + math.cos(a) * (r + 0.12), y - 0.1, z + math.sin(a) * (r + 0.12)), (0.36, 0.2, 0.22), "accelerator_trim", bevel=0, rot=(0, -a, 0))


def lantern(x, y, z):
    """A brass lamp on a wall bracket; y is the wall."""
    limb((x, y, z + 0.5), (x, y - 0.45, z + 0.5), 0.025, "accelerator_green", seg=6, joint=False)
    limb((x, y, z), (x, y - 0.4, z + 0.48), 0.018, "accelerator_green", seg=6, joint=False)
    cyl((x, y - 0.45, z + 0.12), 0.11, 0.5, "glow_lamp", r2=0.17, seg=6, bevel=0)
    cyl((x, y - 0.45, z + 0.45), 0.24, 0.18, "accelerator_green", r2=0.05, seg=6, bevel=0)
    cyl((x, y - 0.45, z - 0.15), 0.13, 0.05, "accelerator_green", seg=6, bevel=0)


def column(x, y, h, r=0.32):
    box((x, y, 0.16), (r * 2.7, r * 2.7, 0.32), "accelerator_trim", bevel=0.02)
    cyl((x, y, 0.4), r * 1.25, 0.16, "accelerator_trim", seg=14, bevel=0)
    cyl((x, y, (0.48 + h - 0.42) / 2), r, h - 0.9, "accelerator_trim", r2=r * 0.86, seg=14, bevel=0)
    cyl((x, y, h - 0.33), r * 0.9, 0.18, "accelerator_trim", r2=r * 1.3, seg=14, bevel=0)
    box((x, y, h - 0.12), (r * 2.8, r * 2.8, 0.24), "accelerator_trim", bevel=0.02)


# ---------------------------------------------------------------- the building

def great_arch():
    y = MID
    # the glass, dark by day, and its iron
    low = 9.1
    prism([(-R_GLASS, low), (R_GLASS, low), *arc(0, SPRING, R_GLASS, 32)], y + 0.62, y + 0.7, "window")
    for r in (R_GLASS - 0.12, 4.7):
        ring(0, SPRING, r - 0.09, r + 0.12, y + 0.42, y + 0.63, "paper", seg=32)
    for k in range(13):
        a = math.pi * k / 12
        c, s = math.cos(a), math.sin(a)
        r0, r1 = 1.7, R_GLASS - 0.1
        thick = 0.2 if k % 3 == 0 else 0.1
        box((c * (r0 + r1) / 2, y + 0.53, SPRING + s * (r0 + r1) / 2), (r1 - r0, 0.2, thick), "paper", bevel=0, rot=(0, -a, 0))
    for k in range(9):
        x = -R_GLASS + 0.1 + k * (R_GLASS - 0.1) / 4
        box((x, y + 0.53, (low + SPRING) / 2), (0.2 if k % 2 == 0 else 0.1, 0.19, SPRING - low), "paper", bevel=0)
    box((0, y + 0.52, low + 0.1), (R_GLASS * 2, 0.22, 0.2), "paper", bevel=0)
    # ideas stuck on the inside of the panes
    for k, (x, z) in enumerate(((-6.4, 10.1), (-5.7, 10.4), (-4.6, 9.9), (-2.7, 10.3), (3.0, 9.9), (4.5, 10.4), (5.3, 10.0), (6.4, 10.3), (6.7, 9.7))):
        box((x, y + 0.6, z), (0.42, 0.02, 0.42), ("accelerator_hot", "paper", "glow_neon")[k % 3] if k % 3 < 2 else "brass", bevel=0, rot=(0, 0.12 * (k % 3 - 1), 0))
    # stone, a dark band with the name in neon, stone
    ring(0, SPRING, R_GLASS, R_GLASS + 0.55, y - 0.22, y + 0.72, "accelerator_trim", seg=36)
    ring(0, SPRING, R_GLASS + 0.55, R_OUT - 0.7, y - 0.02, y + 0.8, "accelerator_green", seg=36)
    ring(0, SPRING, R_OUT - 0.7, R_OUT - 0.3, y - 0.28, y + 0.8, "accelerator_trim", seg=36)
    ring(0, SPRING, R_OUT - 0.32, R_OUT, y - 0.55, y + 0.8, "accelerator_trim", seg=36)
    for k in range(40):
        a = math.pi * (k + 0.5) / 40
        box((math.cos(a) * (R_OUT - 0.42), y - 0.36, SPRING + math.sin(a) * (R_OUT - 0.42)), (0.22, 0.2, 0.3), "accelerator_trim", bevel=0, rot=(0, -a, 0))
    for s in (-1, 1):
        for x0, x1, out, m in ((R_GLASS, R_GLASS + 0.55, 0.22, "accelerator_trim"), (R_GLASS + 0.55, R_OUT - 0.7, 0.02, "accelerator_green"), (R_OUT - 0.7, R_OUT - 0.1, 0.28, "accelerator_trim")):
            box((s * (x0 + x1) / 2, y - out + 0.45, (low + SPRING) / 2 - 0.1), (x1 - x0, 0.9, SPRING - low + 0.2), m, bevel=0)
    bent_words("THE ACCELERATOR", 0, SPRING, (R_GLASS + 0.55 + R_OUT - 0.7) / 2, y - 0.12, 1.75, "glow_neon", "plain", deep=0.05, space=0.5)
    # the clock
    cyl((0, y + 0.3, SPRING), 1.95, 0.5, "accelerator_green", axis="Y", seg=28, bevel=0)
    torus((0, y + 0.05, SPRING), 1.8, 0.12, "brass", axis="Y", seg=30, sides=5)
    cyl((0, y + 0.03, SPRING), 1.72, 0.03, "paper", axis="Y", seg=30, bevel=0)
    for k in range(12):
        a = math.tau * k / 12
        box((math.sin(a) * 1.42, y + 0.005, SPRING + math.cos(a) * 1.42), (0.15 if k % 3 == 0 else 0.08, 0.03, 0.4), "black", bevel=0, rot=(0, a, 0))
    for a, long, w in ((math.radians(-62), 0.85, 0.17), (math.radians(24), 1.35, 0.11)):
        box((math.sin(a) * long * 0.42, y - 0.03, SPRING + math.cos(a) * long * 0.42), (w, 0.03, long), "black", bevel=0, rot=(0, a, 0))
    cyl((0, y - 0.05, SPRING), 0.13, 0.05, "brass", axis="Y", seg=12, bevel=0)
    kit.board("TIME TO MARKET", (0, y + 0.3, 8.98 + 0.42), 3.6, 0.5, "accelerator_green", "paper", font="tall", size=0.34)
    # the keystone, the old date, and what stands where the goddess of commerce stood
    prism([(-0.85, 20.75), (0.85, 20.75), (1.05, 22.0), (-1.05, 22.0)], y - 0.75, y + 0.9, "accelerator_trim", bevel=0.04)
    kit.letters("1894", (0, y - 0.77, 21.36), 0.72, "accelerator_green", "tall", deep=0.02)
    box((0, y + 0.15, 22.1), (2.7, 2.1, 0.24), "accelerator_trim", bevel=0.03)
    box((0, y + 0.15, 22.45), (1.9, 1.5, 0.5), "accelerator_trim", bevel=0.03)
    line = [(-3.1, 23.2), (-1.45, 24.1), (-0.1, 23.35), (1.75, 25.0)]
    limb((0, y + 0.15, 22.6), (0, y + 0.15, 23.4), 0.16, "accelerator_green", seg=8, joint=False)
    for (px, pz), (qx, qz) in zip(line, line[1:]):
        a = math.atan2(qz - pz, qx - px)
        box(((px + qx) / 2, y + 0.15, (pz + qz) / 2), (math.hypot(qx - px, qz - pz), 0.4, 0.44), "brass", bevel=0.03, rot=(0, -a, 0))
        cyl((px, y + 0.15, pz), 0.22, 0.4, "brass", axis="Y", seg=12, bevel=0)
    d = Vector((1.85, 1.65)).normalized()
    n = Vector((-d.y, d.x))
    tip = Vector(line[-1])
    prism([tuple(tip + n * 0.75 - d * 0.1), tuple(tip - n * 0.75 - d * 0.1), tuple(tip + d * 1.25)], y - 0.08, y + 0.38, "brass", bevel=0.03)
    for s in (-1, 1):
        limb((s * 0.8, y + 0.15, 22.65), (s * 1.35, y + 0.15, 24.0 if s < 0 else 24.55), 0.05, "accelerator_green", seg=6, joint=False)


def vault():
    """The old train shed behind the arch."""
    ring(0, SPRING, R_OUT - 0.75, R_OUT - 0.5, 1.2, 16, "accelerator_copper", seg=24, sides=(1,))
    for k in range(1, 6):
        ring(0, SPRING, R_OUT - 0.55, R_OUT - 0.36, 1.2 + k * 2.5, 1.4 + k * 2.5, "accelerator_copper", seg=24, sides=(0, 1, 2))
    prism([(-R_OUT + 0.75, SPRING - 0.6), (R_OUT - 0.75, SPRING - 0.6), *arc(0, SPRING, R_OUT - 0.76, 28)], 15.6, 15.9, "brick_pale")
    box((0, 8.6, 21.3), (1.6, 13, 0.7), "accelerator_green", bevel=0.03)


def middle():
    y, x1 = MID, 10.5
    # the wall with the place for the counter, in a stone frame
    box((0, y + 0.2, 7.0), (x1 * 2, 0.4, 4.2), "brick_pale", bevel=0)
    w, h, z = SIGN
    for s in (-1, 1):
        box((s * (w / 2 + 0.2), y - 0.08, z), (0.3, 0.2, h + 0.7), "accelerator_trim", bevel=0.02)
        box((0, y - 0.08, z + s * (h / 2 + 0.2)), (w + 0.1, 0.2, 0.3), "accelerator_trim", bevel=0.02)
        # stone panels at both sides of it, with a wreath each
        courses(s * 8.95 - 1.5, s * 8.95 + 1.5, y - 0.14, y + 0.3, 5.3, 8.5, n=5)
        bullseye(s * 6.15, y, z, 0.6)
    # the sill of the great window
    box((0, y - 0.12, 8.66), (x1 * 2, 0.7, 0.3), "accelerator_trim", bevel=0.03)
    box((0, y - 0.25, 8.9), (x1 * 2, 1.0, 0.2), "accelerator_trim", bevel=0.03)
    for k in range(30):
        box((-x1 + (k + 0.5) * x1 * 2 / 30, y - 0.52, 8.68), (0.24, 0.14, 0.2), "accelerator_trim", bevel=0)
    # ground floor: piers of blocks, columns, the beam they carry
    for s in (-1, 1):
        courses(s * 8.9 - 1.6, s * 8.9 + 1.6, y - 0.1, y + 0.8, 0.0, 5.0, n=8, bevel=0.025)
        lantern(s * 8.9, y - 0.1, 2.75)
        for x in (2.5, 6.85):
            column(s * x, 0.35, 4.3)
    kit.board("MARKET HALL 1894\nCAR PARK 1978\nTHE FUTURE\nSINCE MARCH", (-8.9, y - 0.12, 1.75), 1.7, 1.25, "accelerator_green", "paper", font="tall", size=0.24)
    kit.board("PLEASE DO NOT\nFEED THE\nFOUNDERS", (8.9, y - 0.12, 1.75), 1.7, 1.25, "accelerator_hot", "paper", font="tall", size=0.36)
    box((0, 0.6, 4.65), (14.9, 1.1, 0.7), "accelerator_trim", bevel=0.03)
    box((0, y - 0.05, 5.1), (x1 * 2, 0.7, 0.2), "accelerator_trim", bevel=0.02)
    # an iron and glass canopy hung from the wall
    out, zc = 1.75, 4.72
    box((0, 0.1 - out, zc), (14.6, 0.08, 0.34), "accelerator_green", bevel=0.01)
    for k in range(9):
        x = -7.26 + k * 1.815
        box((x, 0.08 - out / 2, zc + 0.05), (0.07, out, 0.14), "accelerator_green", bevel=0)
        if k < 8:
            box((x + 0.9075, 0.08 - out / 2, zc + 0.13), (1.75, out - 0.05, 0.02), "window", bevel=0)
    for k in range(15):
        cyl((-6.9 + k * 13.8 / 14, 0.1 - out, zc - 0.23), 0.045, 0.12, "glow_lamp", r2=0.065, seg=6, bevel=0)
    for s in (-1, 1):
        for x in (5.35, 7.2):
            limb((s * x, 0.2 - out, zc + 0.15), (s * x, 0.45, 7.9), 0.025, "accelerator_green", seg=6, joint=False)
            cyl((s * x, 0.4, 7.9), 0.12, 0.08, "accelerator_green", axis="Y", seg=8, bevel=0)


def lobby():
    x0, x1, y0, y1, h = LOBBY
    box((0, (y0 + y1) / 2 - 0.05, 0.02), (x1 - x0, y1 - y0 + 0.1, 0.04), "checker", bevel=0)
    box((0, y1 + 0.05, h / 2), (x1 - x0, 0.1, h), "accelerator_trim", bevel=0)
    for s in (-1, 1):
        box((s * (x1 + 0.05), (y0 + y1) / 2, h / 2), (0.1, y1 - y0 + 0.2, h), "accelerator_trim", bevel=0)
    box((0, (y0 + y1) / 2, h + 0.03), (x1 - x0, y1 - y0 + 0.2, 0.1), "paper", bevel=0)
    for y in (1.9, 3.3):
        for s in (-1, 1):
            box((s * 3.7, y, h - 0.05), (4.6, 0.14, 0.05), "glow_lamp", bevel=0)
    box((0, y1 - 0.02, 0.1), (x1 - x0, 0.06, 0.16), "accelerator_green", bevel=0)
    # the glass, and a door that goes round and round
    y, f, r = 1.0, "accelerator_green", 1.35
    for s in (-1, 1):
        a, b = 1.45, 6.7
        c, w = s * (a + b) / 2, b - a
        box((c, y, 0.16), (w, 0.16, 0.32), f, bevel=0.01)
        box((c, y + 0.01, 2.2), (w, 0.014, 3.8), "glass", bevel=0)
        box((s * 7.02, y - 0.12, 2.15), (0.62, 0.3, 4.3), "accelerator_trim", bevel=0)
        for zz in (2.75, 4.17):
            box((c, y, zz), (w, 0.1, 0.09), f, bevel=0)
        for k in range(4):
            box((s * (a + 0.04 + k * (w - 0.08) / 3), y, 2.2), (0.08, 0.12, 3.9), f, bevel=0)
    for zz, t in ((2.55, 0.3), (0.05, 0.03)):
        cyl((0, y, zz), r + 0.06, t, f if t > 0.1 else "dark", seg=28, bevel=0)
    box((0, y + 0.02, 3.4), (2.8, 0.014, 1.4), "glass", bevel=0)
    kit.letters("PIVOT", (0, y - r - 0.07, 2.55), 0.24, "paper", "plain", deep=0.01)
    for a0 in (-0.62, math.pi - 0.62):  # the curved sides
        for k in range(5):
            a = a0 + (k + 0.5) * 1.24 / 5
            with kit.placed(r * math.cos(a), y + r * math.sin(a), 0, a + math.pi / 2):
                box((0, 0, 1.23), (r * 1.24 / 5 + 0.01, 0.014, 2.34), "glass", bevel=0)
        for a in (a0, a0 + 1.24):
            box((r * math.cos(a), y + r * math.sin(a), 1.23), (0.07, 0.07, 2.36), f, bevel=0)
    with part("move_turn_accelerator_door", (0, y, 0)):
        cyl((0, y, 1.23), 0.05, 2.3, "brass", seg=8, bevel=0)
        for k in range(2):
            for zz in (0.15, 1.05, 2.33):
                box((0, y, zz), (r * 1.9, 0.05, 0.08 if zz != 0.15 else 0.18), f, bevel=0, rot=(0, 0, k * math.pi / 2 + 0.5))
            box((0, y, 1.23), (r * 1.88, 0.014, 2.1), "glass", bevel=0, rot=(0, 0, k * math.pi / 2 + 0.5))
    # what is over the lobby and behind it is dark
    box((0, 8, 4.5), (20.6, 14.4, 0.2), "dark", bevel=0)


def tower(s):
    x, w = s * 12.5, 4.0
    holes = [(x - 0.75, x + 0.75, 6.2, 9.8), (x - 1.0, x + 1.0, 13.6, 16.5)]
    if s < 0:
        holes = holes[1:]
    a, b = x - w / 2, x + w / 2
    kit.wall(a, b, 4.9, 17.2, "brick_pale", holes, y=0.0)
    for side in (-1, 1):
        box((x + side * (w / 2 - 0.15), 2.18, 11.05), (0.3, 3.65, 12.3), "brick_pale", bevel=0)
    box((x, 3.85, 14.2), (w - 0.6, 0.3, 6.0), "brick_pale", bevel=0)
    if s > 0:
        round_window(x, 6.2, 1.5, 3.6, 0.0, "brick_pale", rows=3)
    round_window(x, 13.6, 2.0, 2.9, 0.0, "brick_pale", frame="accelerator_green", pane="black", louvres=True)
    for side in (s,):  # the same opening on the outer side, not cut through
        with kit.placed(x + side * w / 2, 2.0, 0, side * math.pi / 2):
            prism([(-0.8, 13.6), (0.8, 13.6), *arc(0, 15.5, 0.8, 10)], -0.03, 0.02, "black")
            ring(0, 15.5, 0.8, 1.05, -0.1, 0.02, "accelerator_trim", seg=10)
            for q in (-1, 1):
                box((q * 0.92, -0.04, 14.55), (0.24, 0.12, 1.9), "accelerator_trim", bevel=0)
            for k in range(7):
                box((0, -0.06, 13.75 + k * 0.28), (1.6, 0.12, 0.03), "accelerator_green", bevel=0, rot=(0.6, 0, 0))
    # ground floor of blocks, corners of blocks, bands
    courses(a - 0.12, b + 0.12, -0.15, 3.9, 0, 4.9, n=8)
    box((x, 0.05, 0.25), (w + 0.4, 0.6, 0.5), "accelerator_trim", bevel=0.03)
    for side in (-1, 1):
        for k in range(12):
            wide = 0.75 if k % 2 else 0.5
            box((x + side * (w / 2 - wide / 2 + 0.07), 0.13, 5.35 + k * 0.66), (wide, 0.42, 0.6), "accelerator_trim", bevel=0)
    for z in (5.0, 13.05):
        box((x, 1.95, z), (w + 0.5, 4.5, 0.26), "accelerator_trim", bevel=0.03)
        box((x, 1.95, z - 0.2), (w + 0.26, 4.26, 0.16), "accelerator_trim", bevel=0)
    # the top: a cornice all round, a drum and a copper dome
    for k, (o, z, t) in enumerate(((0.15, 17.1, 0.24), (0.38, 17.34, 0.24), (0.6, 17.6, 0.28))):
        box((x, 2.0, z), (w + o * 2, 4 + o * 2, t), "accelerator_trim", bevel=0.03)
    for k in range(9):
        box((x - 1.9 + k * 0.475, -0.3, 17.3), (0.2, 0.22, 0.2), "accelerator_trim", bevel=0)
    for px in (-1, 1):
        for py in (-1, 1):
            box((x + px * 2.05, 2 + py * 2.05, 18.05), (0.5, 0.5, 0.62), "accelerator_trim", bevel=0.02)
            sphere((x + px * 2.05, 2 + py * 2.05, 18.55), 0.24, "accelerator_trim", seg=6)
    cyl((x, 2, 18.15), 1.85, 0.85, "accelerator_trim", seg=16, bevel=0)
    cyl((x, 2, 18.62), 2.0, 0.14, "accelerator_copper", seg=16, bevel=0)
    loft((x, 2, 18.65), [(0, 0, 1.9, 1.9), (0, 0.55, 1.82, 1.82), (0, 1.1, 1.52, 1.52), (0, 1.55, 1.05, 1.05), (0, 1.85, 0.5, 0.5), (0, 2.0, 0.3, 0.3)], "accelerator_copper", seg=16)
    cyl((x, 2, 20.85), 0.3, 0.5, "accelerator_trim", seg=10, bevel=0)
    cyl((x, 2, 21.3), 0.42, 0.5, "accelerator_copper", r2=0.04, seg=10, bevel=0)
    sphere((x, 2, 21.62), 0.13, "brass", seg=8)
    limb((x, 2, 21.6), (x, 2, 22.5), 0.03, "brass", seg=6, joint=False)
    kit.solid(a - 0.2, b + 0.2, -0.25, 1.2, 4)


def wing(s):
    x0, x1 = sorted((s * 14.5, s * 20.0))
    y, door, top = WING, s * 17.25, 11.0
    wins = [(s * 16.0, 6.1, 1.5, 3.3), (s * 18.5, 6.1, 1.5, 3.3)]
    holes = [(x - w / 2, x + w / 2, z, z + h) for x, z, w, h in wins]
    kit.wall(x0, x1, 5.0, top, "brick_pale", holes, y=y)
    for x, z, w, h in wins:
        round_window(x, z, w, h, y, "brick_pale", rows=3)
    # ground floor: blocks round an arched door
    half, crown, spring = 1.35, 4.0, 2.65
    for a, b in ((x0, door - half), (door + half, x1)):
        courses(a, b, y - 0.12, y + 0.4, 0, 4.1, n=7)
    spandrels(door, spring, half, y - 0.02, y + 0.4, "accelerator_trim", seg=8)
    ring(door, spring, half, half + 0.34, y - 0.2, y + 0.1, "accelerator_trim", seg=14)
    prism([(door - 0.16, crown - 0.04), (door + 0.16, crown - 0.04), (door + 0.26, crown + 0.5), (door - 0.26, crown + 0.5)], y - 0.3, y, "accelerator_trim")
    box(((x0 + x1) / 2, y + 0.2, 4.55), (x1 - x0, 0.5, 0.9), "accelerator_trim", bevel=0)
    prism([(door - half, 2.6), (door + half, 2.6), *arc(door, spring, half)], y + 0.33, y + 0.37, "window")
    ring(door, spring, half - 0.09, half, y + 0.22, y + 0.34, "accelerator_green", seg=12)
    for k in range(1, 6):
        a = math.pi * k / 6
        box((door + math.cos(a) * half * 0.5, y + 0.3, spring + math.sin(a) * half * 0.5), (half, 0.06, 0.05), "accelerator_green", bevel=0, rot=(0, -a, 0))
    box((door, y + 0.25, 2.6), (half * 2, 0.2, 0.14), "accelerator_green", bevel=0)
    for q in (-1, 1):
        box((door + q * half / 2, y + 0.32, 1.27), (half - 0.03, 0.1, 2.54), "accelerator_green", bevel=0)
        for z, hh in ((0.6, 0.8), (1.75, 1.2)):
            box((door + q * half / 2, y + 0.26, z), (half - 0.4, 0.05, hh), "accelerator_green", bevel=0)
        limb((door + q * 0.13, y + 0.2, 1.0), (door + q * 0.13, y + 0.2, 1.35), 0.02, "brass", seg=6, joint=False)
    kit.letters("ARRIVALS" if s < 0 else "DEPARTURES", (door, y - 0.07, 4.76), 0.8, "accelerator_green", "tall", deep=0.02, wide=4.6)
    # bands, the cornice, a parapet with urns
    box(((x0 + x1) / 2, y + 0.05, 5.15), (x1 - x0, 0.5, 0.22), "accelerator_trim", bevel=0.02)
    for x in (s * 14.95, s * 17.25, s * 19.7):
        box((x, y + 0.05, 8.1), (0.55, 0.36, 5.7), "accelerator_trim", bevel=0.02)
        box((x, y + 0.0, 10.75), (0.7, 0.46, 0.3), "accelerator_trim", bevel=0.02)
        box((x, y + 0.15, 12.1), (0.6, 0.5, 1.1), "accelerator_trim", bevel=0.02)
    kit.cornice(x0, x1, top - 0.1, "accelerator_trim", y=y, out=0.55, h=0.6)
    kit.flat_roof(x0, x1, y + 0.02, 16, top + 0.45, m="dark", edge="accelerator_trim", high=0.75)
    for x in (s * 17.25, s * 19.7):
        cyl((x, y + 0.15, 12.85), 0.14, 0.4, "accelerator_trim", r2=0.34, seg=10, bevel=0)
        sphere((x, y + 0.15, 13.1), 0.34, "accelerator_trim", scale=(1, 1, 0.6), seg=8)
    # the side nobody comes to see: still a wall with windows
    box((s * 19.85, 8.6, 5.7), (0.3, 14.6, 11.4), "brick_pale", bevel=0)
    with kit.placed(s * 20, 0, 0, s * math.pi / 2):
        for k in range(4):
            u = s * (3.2 + k * 3.5)
            kit.window(u, 6.1, 1.5, 2.9, deep=-0.05, frame="accelerator_green", sill="accelerator_trim", lintel="accelerator_trim", bars=(1, 3))
        for k in range(5):
            u = s * (1.6 + k * 3.5)
            box((u, -0.05, 5.5), (0.55, 0.16, 11), "accelerator_trim", bevel=0)
        for z in (0.3, 5.15, 11.05):
            box((s * 8.6, -0.09, z), (14.8, 0.26, 0.6 if z != 5.15 else 0.25), "accelerator_trim", bevel=0)
    kit.solid(x0, x1, y - 0.2, 16, 4)


def slide():
    """The way down from the first floor for people under forty."""
    x, cx, cy, r, big = 16.0, 17.2, -1.9, 0.47, 1.2
    pts = [(x, 1.3, 7.15), (x, 0.2, 7.0), (x, -0.8, 6.75), (x, -1.4, 6.5)]
    n = 22
    for k in range(n + 1):
        a = math.pi + math.tau * k / n
        pts.append((cx + big * math.cos(a), cy + big * math.sin(a), 6.2 - 5.15 * k / n))
    pts += [(x, -2.3, 0.86), (x, -2.8, 0.68)]
    tube(pts, r, "accelerator_hot", seg=12)
    end = [(x, -2.8, 0.68), (x, -3.2, 0.6), (x, -3.75, 0.56)]
    tube(end, r, "accelerator_hot", seg=12, inside="paper")
    cyl((x, -2.82, 0.67), r - 0.02, 0.02, "black", axis="Y", seg=12, bevel=0)
    torus((x, -3.75, 0.56), r - 0.01, 0.045, "paper", axis="Y", seg=16, sides=6)
    box((x, -4.1, 0.03), (1.5, 1.1, 0.06), "dark", bevel=0.02)
    # joints with a collar, the mast and its arms
    for k in (3, 9, 15, 21):
        p, q = Vector(pts[k]), Vector(pts[k + 1])
        limb(p.lerp(q, 0.4), p.lerp(q, 0.62), r + 0.05, "paper", seg=12, joint=False)
    cyl((cx, cy, 3.6), 0.11, 7.2, "dark", seg=10, bevel=0)
    cyl((cx, cy, 0.04), 0.32, 0.08, "dark", seg=12, bevel=0)
    sphere((cx, cy, 7.22), 0.14, "dark", seg=8)
    for k in (7, 11, 15, 19, 23):
        limb((cx, cy, pts[k][2] - 0.35), (pts[k][0] * 0.75 + cx * 0.25, pts[k][1] * 0.75 + cy * 0.25, pts[k][2] - 0.1), 0.045, "dark", seg=6, joint=False)
    limb((x, -3.4, 0), (x, -3.4, 0.15), 0.06, "dark", seg=8, joint=False)
    # where it leads
    for px in (17.25, 19.15):
        limb((px, -3.55, 0), (px, -3.55, 2.2), 0.04, "dark", seg=8, joint=False)
    kit.board("EXIT\nSTRATEGY", (18.2, -3.62, 1.75), 2.2, 1.0, "accelerator_hot", "paper", font="plain", size=0.42)
    kit.solid(15.5, 16.5, -3.85, -1.9, 1.1)
    kit.solid(15.6, 17.15, -1.9, -0.9, 2.2)
    kit.solid(16.0, 17.7, -1.25, -0.32, 2.2)
    kit.solid(17.0, 17.4, -2.1, -1.8, 2.2)
    kit.solid(17.1, 19.3, -3.7, -3.5, 2.2)


def banner():
    x, y = -12.5, -0.42
    for z in (5.75, 12.45):
        limb((x - 1.6, y, z), (x + 1.6, y, z), 0.06, "accelerator_green", seg=8, joint=False)
        for s in (-1, 1):
            limb((x + s * 1.5, 0.05, z), (x + s * 1.5, y, z), 0.035, "accelerator_green", seg=6, joint=False)
            sphere((x + s * 1.65, y, z), 0.1, "brass", seg=6)
    box((x, y, 9.1), (2.9, 0.04, 6.7), "accelerator_hot", bevel=0)
    for k, w in enumerate(("FAIL", "FAST.", "INVOICE", "FASTER.")):
        kit.letters(w, (x, y - 0.026, 11.55 - k * 1.45 - (0.3 if k > 1 else 0)), 1.5, "paper", "tall", deep=0.006, wide=2.55)


def building():
    great_arch()
    vault()
    middle()
    lobby()
    for s in (-1, 1):
        tower(s)
        wing(s)
    slide()
    banner()
    # behind the towers, and the back
    box((0, 15.85, 5.6), (39.4, 0.3, 11.2), "brick_pale", bevel=0)
    # green things in pots by the door
    for s in (-1, 1):
        x = s * 4.7
        box((x, -0.75, 0.32), (2.4, 0.6, 0.64), "accelerator_green", bevel=0.03)
        hedge(x, -0.75, 0.6, 2.24, 0.5, 0.5, leaves=230)
        kit.solid(x - 1.2, x + 1.2, -1.05, -0.45, 1.1)
    kit.board("CLOSED FOR\nRESTRUCTURING\n(SEE: DEPARTURES)", (-17.25, WING + 0.2, 1.75), 1.7, 0.8, "paper", "black", font="tall", size=0.21)
    # the glass lies back behind the columns, and the door stands out of it
    kit.solid(-10.5, 10.5, 0.92, 16, 4)
    for s in (-1, 1):
        kit.solid(s * 7.2, s * 10.5, 0.3, 0.92, 4)
        for x in (2.5, 6.85):
            kit.solid(s * x - 0.42, s * x + 0.42, -0.07, 0.77, 4)
    for x, y in ((0.5, -0.25), (0.9, 0.0), (1.2, 0.15), (1.36, 0.5)):
        kit.solid(-x, x, y, 0.92, 2.7)
    thrift(solid=False)
    for o in Ctx.collection.objects:  # nobody sees a worn edge from ten metres below
        if o.location.z > 5.3:
            for mod in list(o.modifiers):
                o.modifiers.remove(mod)


# ---------------------------------------------------------------- the counter over the door

def gear(x, y, z, r, m="brass", teeth=12):
    cyl((x, y, z), r, 0.06, m, axis="Y", seg=20, bevel=0)
    for k in range(teeth):
        a = math.tau * k / teeth
        box((x + math.cos(a) * r, y, z + math.sin(a) * r), (0.09, 0.06, 0.07), m, bevel=0, rot=(0, -a, 0))
    cyl((x, y - 0.04, z), r * 0.3, 0.05, "steel", axis="Y", seg=10, bevel=0)


def counter(number, remark):
    def make():
        w, h, z = SIGN
        back = MID - 0.006
        w, h = w - 0.04, h - 0.04
        y = back - 0.26  # the face of the case
        box((0, (y + back) / 2, z), (w, back - y, h), "accelerator_green", bevel=0.03)
        for s in (-1, 1):  # a rim, bolted on
            box((0, y - 0.03, z + s * (h / 2 - 0.06)), (w, 0.1, 0.12), "brass", bevel=0.01)
            box((s * (w / 2 - 0.06), y - 0.03, z), (0.12, 0.1, h - 0.24), "brass", bevel=0.01)
        kit.letters("HUMANS EMPLOYED", (-4.1, y - 0.012, z + 0.68), 0.74, "paper", "narrow", deep=0.006, align="LEFT", wide=5.0)
        kit.letters("ON THIS STREET", (-4.1, y - 0.012, z + 0.02), 0.74, "paper", "narrow", deep=0.006, align="LEFT", wide=5.0)
        # the remark, on a strip that is easy to change
        box((-1.6, y - 0.02, z - 0.72), (5.1, 0.05, 0.52), "black", bevel=0.01)
        kit.letters(remark, (-1.6, y - 0.05, z - 0.72), 0.34, "glow_amber", "plain", deep=0.006, wide=4.8)
        # two wheels of numbers, each a pair of flaps on a spindle
        for k, figure in enumerate(f"{number:02d}"):
            x = 2.17 + k * 1.45
            box((x, y - 0.012, z), (1.38, 0.04, 2.0), "brass", bevel=0.01)
            for s in (-1, 1):
                box((x, y - 0.06, z + s * 0.475), (1.2, 0.07, 0.925), "black", bevel=0.02)
                cyl((x + s * 0.64, y - 0.07, z), 0.09, 0.07, "brass", axis="X", seg=10, bevel=0)
            kit.letters(figure, (x, y - 0.1, z), 2.05, "paper", "narrow", deep=0.004, wide=1.1)
            box((x, y - 0.106, z), (1.2, 0.012, 0.028), "black", bevel=0)
        # the works: it is wound by hand, for now
        with part("move_blink_accelerator_lamp", (1.18, y - 0.06, z + 0.82)):
            sphere((1.18, y - 0.03, z + 0.82), 0.1, "glow_red", seg=8)
        gear(1.2, y - 0.05, z + 0.28, 0.17)
        gear(1.2, y - 0.05, z - 0.12, 0.13, "steel", 9)
        thrift(1.5)
    return make


# ---------------------------------------------------------------- the lobby

BACK = LOBBY[3]
DESK = 3.9


def reception(front, top, trim):
    box((DESK, 2.75, 0.56), (3.0, 0.7, 1.02), front, bevel=0.02)
    box((DESK, 2.7, 1.1), (3.2, 0.86, 0.06), top, bevel=0.01)
    for k in range(9):
        box((DESK - 1.36 + k * 0.34, 2.39, 0.55), (0.05, 0.03, 0.9), trim, bevel=0)


def coat_stand(x, y):
    cyl((x, y, 0.07), 0.24, 0.05, "wood", seg=12, bevel=0)
    limb((x, y, 0.05), (x, y, 1.85), 0.028, "wood", seg=8)
    for k in range(5):
        a = k * math.tau / 5
        limb((x, y, 1.6), (x + 0.2 * math.cos(a), y + 0.2 * math.sin(a), 1.78), 0.014, "wood", seg=6)


def coat(x, y, m, turn=0.0, long=0.95):
    with kit.placed(x, y, 1.7, turn):
        loft((0, 0, 0), [(0, -long, 0.24, 0.1), (0, -long * 0.5, 0.18, 0.09), (0, -0.14, 0.19, 0.08), (0, 0, 0.05, 0.04)], m, seg=10)
        for s in (-1, 1):
            limb((s * 0.16, 0, -0.14), (s * 0.25, -0.02, -0.68), 0.05, m, seg=6, joint=False)


def armchair(x, y, m, turn=0.0):
    with kit.placed(x, y, 0.04, turn):
        box((0, 0, 0.28), (0.8, 0.75, 0.26), m, bevel=0.05)
        box((0, 0.32, 0.62), (0.8, 0.18, 0.6), m, bevel=0.05)
        for s in (-1, 1):
            box((s * 0.42, -0.02, 0.42), (0.16, 0.76, 0.42), m, bevel=0.05)
            for q in (-0.28, 0.28):
                cyl((s * 0.36, q, 0.08), 0.025, 0.16, "wood", seg=6, bevel=0)


def humans():
    reception("wood", "marble", "brass")
    box((DESK, BACK - 0.03, 2.2), (4.4, 0.05, 2.0), "accelerator_green", bevel=0.01)
    kit.letters("WELCOME", (DESK, BACK - 0.07, 2.72), 0.62, "brass", "serif", deep=0.02)
    kit.letters("ask Doris, she knows", (DESK, BACK - 0.065, 2.12), 0.3, "white", "script", deep=0.006)
    # on the desk: a bell, flowers, a telephone, letters
    cyl((DESK - 0.5, 2.55, 1.15), 0.07, 0.05, "brass", r2=0.03, seg=10, bevel=0)
    cyl((DESK - 1.2, 2.7, 1.25), 0.07, 0.24, "white", r2=0.1, seg=10, bevel=0)
    for k in range(7):
        a = k * 2.4
        sphere((DESK - 1.2 + 0.12 * math.cos(a), 2.7 + 0.12 * math.sin(a), 1.5 + 0.04 * (k % 3)), 0.085, ("accelerator_hot", "white", "foliage")[k % 3], seg=6)
    box((DESK + 0.7, 2.7, 1.17), (0.24, 0.2, 0.08), "black", bevel=0.02)
    limb((DESK + 0.58, 2.7, 1.25), (DESK + 0.82, 2.7, 1.25), 0.03, "black", seg=6)
    for k in range(3):
        box((DESK + 1.2, 2.7, 1.145 + k * 0.025), (0.3, 0.22, 0.02), "paper", bevel=0, rot=(0, 0, k * 0.2))
    # where one waits
    box((-3.9, 2.6, 0.05), (3.4, 1.9, 0.02), "fabric", bevel=0)
    armchair(-3.0, 3.1, "leather", -0.2)
    armchair(-4.6, 3.1, "leather", 0.2)
    with kit.placed(-3.8, 2.25, 0.04):
        cyl((0, 0, 0.42), 0.36, 0.04, "wood", seg=16, bevel=0)
        cyl((0, 0, 0.2), 0.04, 0.4, "wood", seg=8, bevel=0)
        box((0.05, 0, 0.45), (0.28, 0.2, 0.02), "paper", bevel=0, rot=(0, 0, 0.4))
    coat_stand(-2.0, 3.5)
    coat(-2.2, 3.42, "accelerator_hot", 0.2)
    coat(-1.8, 3.42, "leather", -0.3, 1.1)
    coat(-2.0, 3.66, "accelerator_green", 0.0)
    for x, y, h in ((-6.1, 3.5, 1.9), (6.2, 3.6, 1.8), (-6.1, 1.6, 1.1), (1.75, 3.6, 1.5)):
        palm(x, y, h, seed=round(h * 10))
    # people who worked here, in frames
    box((-3.9, BACK - 0.03, 2.35), (3.9, 0.05, 1.3), "wood", bevel=0.01)
    for k in range(10):
        x, z = -5.4 + (k % 5) * 0.75, 2.62 - (k // 5) * 0.56
        box((x, BACK - 0.065, z), (0.5, 0.02, 0.46), "white", bevel=0)
        sphere((x, BACK - 0.08, z + 0.06), 0.09, "leather" if k % 3 else "cardboard", scale=(1, 0.2, 1.1), seg=8)
        box((x, BACK - 0.08, z - 0.14), (0.28, 0.012, 0.16), ("accelerator_green", "accelerator_hot", "leather")[k % 3], bevel=0)
    kit.person(DESK, 3.4)
    thrift(5)


def desk_robot(x, y):
    """Stands behind the desk and nods at everything."""
    cyl((x, y, 0.12), 0.3, 0.18, "dark", seg=16, bevel=0.02)
    cyl((x, y, 0.55), 0.08, 0.75, "steel", seg=10, bevel=0)
    loft((x, y, 0.85), [(0, 0, 0.12, 0.1), (0, 0.12, 0.17, 0.13), (0, 0.45, 0.25, 0.16), (0, 0.56, 0.2, 0.13), (0, 0.6, 0.08, 0.07)], "white", seg=16)
    box((x, y - 0.165, 1.24), (0.2, 0.02, 0.1), "black", bevel=0.005)
    box((x, y - 0.178, 1.24), (0.14, 0.008, 0.03), "glow_cyan", bevel=0)
    limb((x, y, 1.42), (x, y, 1.56), 0.045, "dark", seg=8, joint=False)
    for s in (-1, 1):
        sh, el, ha = (x + s * 0.28, y, 1.34), (x + s * 0.38, y - 0.12, 1.12), (x + s * 0.22, y - 0.42, 1.2)
        sphere(sh, 0.075, "dark", seg=8)
        limb(sh, el, 0.045, "white", seg=8)
        limb(el, ha, 0.04, "dark", seg=8)
        sphere(ha, 0.055, "steel", seg=8)
    with part("move_nod_accelerator_head", (x, y, 1.58)):
        box((x, y, 1.72), (0.36, 0.26, 0.29), "white", bevel=0.06)
        box((x, y - 0.13, 1.73), (0.29, 0.02, 0.2), "black", bevel=0.005)
        for s in (-1, 1):
            box((x + s * 0.07, y - 0.143, 1.76), (0.05, 0.008, 0.07), "glow_cyan", bevel=0)
        box((x, y - 0.143, 1.67), (0.13, 0.008, 0.02), "glow_cyan", bevel=0)
        for s in (-1, 1):
            cyl((x + s * 0.2, y, 1.72), 0.07, 0.05, "accelerator_hot", axis="X", seg=10, bevel=0)


def robots():
    reception("white", "black", "glow_cyan")
    box((DESK, BACK - 0.03, 2.35), (4.6, 0.05, 1.9), "screen_cyan", bevel=0)
    kit.letters("WELCOME,\n{FIRST_NAME}", (DESK, BACK - 0.07, 2.62), 0.56, "glow_cyan", "tech", deep=0.006, wide=4.2)
    kit.letters("Doris has been sunset.", (DESK, BACK - 0.065, 1.68), 0.26, "white", "plain", deep=0.006)
    desk_robot(DESK, 3.4)
    box((DESK - 1.1, 2.62, 1.34), (0.4, 0.03, 0.36), "black", bevel=0.01, rot=(-0.2, 0, 0))
    kit.letters("RATE\nYOUR\nWAIT", (DESK - 1.1, 2.595, 1.34), 0.1, "glow_cyan", "plain", deep=0.004)
    # the waiting room is for charging now
    for k, x in enumerate((-5.4, -4.4, -3.4)):
        box((x, 3.6, 0.09), (0.8, 0.9, 0.1), "dark", bevel=0.02)
        box((x, 3.95, 0.85), (0.6, 0.2, 1.6), "white", bevel=0.04)
        box((x, 3.84, 1.35), (0.36, 0.02, 0.22), "black", bevel=0)
        box((x - 0.06 * (2 - k), 3.825, 1.35), (0.3 - 0.12 * (2 - k) + 0.0, 0.01, 0.1), "glow_green", bevel=0)
        # a cleaner on each but the last
        if k < 2:
            cyl((x, 3.5, 0.24), 0.27, 0.16, "white", seg=16, bevel=0.02)
            cyl((x, 3.5, 0.33), 0.1, 0.03, "black", seg=10, bevel=0)
            box((x, 3.225, 0.25), (0.16, 0.01, 0.03), "glow_cyan", bevel=0)
    kit.board("WAITING AREA\n(HUMANS: PLEASE WAIT ELSEWHERE)", (-4.4, BACK - 0.03, 2.55), 3.9, 0.9, "black", "white", font="plain", size=0.27)
    # one cardigan nobody came back for
    coat_stand(-2.0, 3.5)
    coat(-2.1, 3.36, "accelerator_hot", 0.1)
    # plants that need no water: there is nobody to give it
    for x, y in ((-6.1, 3.3), (6.2, 3.6), (1.75, 3.6)):
        cyl((x, y, 0.24), 0.2, 0.4, "white", seg=12, bevel=0.01)
        limb((x, y, 0.4), (x, y, 1.0), 0.02, "dark", seg=6, joint=False)
        box((x, y, 1.35), (0.6, 0.04, 0.8), "black", bevel=0.01)
        box((x, y - 0.024, 1.35), (0.54, 0.006, 0.74), "screen_green", bevel=0)
        prism([(x - 0.02, 1.05), (x + 0.02, 1.05), (x + 0.2, 1.4), (x + 0.05, 1.32), (x, 1.66), (x - 0.05, 1.42), (x - 0.2, 1.5)], y - 0.036, y - 0.03, "glow_green")
    thrift(5)


ROUNDS = ((64, "Our people are our greatest asset."), (51, "Right-sizing nicely!"), (33, "Halfway to efficiency!"),
          (17, "Leaner! Calmer! Quieter!"), (6, "Parking has never been easier!!"), (1, "100% employee satisfaction!!!"))

MODELS = {
    "row_accelerator": ("landmark: an old market hall and station with a great arched window, two domed towers, a slide and a lobby, 40 m wide", building),
    **{f"row_accelerator_{k}": (f"counter board over the Accelerator's door, 9 x 2.4 m: {n} humans employed", counter(n, words)) for k, (n, words) in enumerate(ROUNDS)},
    "row_accelerator_humans": ("furniture of the Accelerator's lobby: a wooden reception, armchairs, plants and a coat stand", humans),
    "row_accelerator_robots": ("furniture of the Accelerator's lobby: a robot at the reception, chargers and screens of plants", robots),
}
