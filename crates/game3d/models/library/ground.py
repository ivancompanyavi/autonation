"""What one walks on and through in Runway Row: paving, a square, the way over the avenue, a gate, an arch, a garden wall.

Everything paved is laid as thin sheets that bring their own texture coordinates (`Ground`), so the stones run
on from one piece to the next, follow a circle, or come out as single setts, whatever size the picture has.
All of it lies between z = 0 and 0.03, painted marks included.
"""
import math
import random

import bpy

from library import kit
from plants import Leaves
from shapes import Ctx, box, cyl, limb, sphere, torus

FLAT = {
    "ground_iron": ((0.075, 0.10, 0.095), 0.4, 0.42),
    "ground_joint": ((0.12, 0.115, 0.11), 0.0, 0.95),
    "ground_pale": ((0.80, 0.78, 0.72), 0.0, 0.75),
}
COBBLE, SLAB, EDGE, PAINT = 0.014, 0.018, 0.020, 0.025
TAU = math.tau


# ---------------------------------------------------------------- laying stones

class Ground:
    """Flat stones, collected into one mesh a material. A corner is (x, y, z, u, v, light)."""

    def __init__(self, seed=1):
        self.rnd = random.Random(seed)
        self.sheets = {}

    def face(self, m, corners):
        """A flat convex face, its corners counter-clockwise from above."""
        v, f, uv, c = self.sheets.setdefault(m, ([], [], [], []))
        k = len(v)
        for (x, y, z, a, b, light) in corners:
            v.append((x, y, z))
            uv.append((a, b))
            c.append(light)
        f.extend((k, k + i, k + i + 1) for i in range(1, len(corners) - 1))

    def rect(self, m, x0, x1, y0, y1, z, size=(1.0, 1.0), at=(0.0, 0.0), light=None, step=2.0):
        """A sheet whose picture is `size` metres big, with a corner of it at `at`. light(x, y): how clean it is."""
        nx = max(1, math.ceil((x1 - x0) / step)) if light else 1
        ny = max(1, math.ceil((y1 - y0) / step)) if light else 1
        for i in range(nx):
            for j in range(ny):
                a, b = x0 + (x1 - x0) * i / nx, x0 + (x1 - x0) * (i + 1) / nx
                p, q = y0 + (y1 - y0) * j / ny, y0 + (y1 - y0) * (j + 1) / ny
                self.face(m, [(x, y, z, (x - at[0]) / size[0], (y - at[1]) / size[1], light(x, y) if light else 1.0)
                              for (x, y) in ((a, p), (b, p), (b, q), (a, q))])

    def stone(self, corners, z=EDGE):
        """One sett: a piece cut out of the middle of a scanned slab."""
        x, y = corners[0]
        u, v = self.rnd.choice(((0.06, 0.05), (0.39, 0.05), (0.68, 0.05), (0.12, 0.38), (0.43, 0.38), (0.10, 0.71)))
        light = self.rnd.uniform(0.62, 1.0)
        self.face("slabs", [(a, b, z, u + ((a - x) * 0.3) % 0.2, v + ((b - y) * 0.3) % 0.2, light) for (a, b) in corners])

    def setts(self, x0, x1, y0, y1, long=0.5, wide=0.3, m=None, z=EDGE, gap=0.012, bed=True):
        """Rows of setts in a rectangle, on a dark bed. They are `long` along x and `wide` along y."""
        if bed:
            self.rect("ground_joint", x0, x1, y0, y1, z - 0.007)
        nx, ny, g = max(1, round((x1 - x0) / long)), max(1, round((y1 - y0) / wide)), gap / 2
        for i in range(nx):
            for j in range(ny):
                a, b = x0 + (x1 - x0) * i / nx + g, x0 + (x1 - x0) * (i + 1) / nx - g
                p, q = y0 + (y1 - y0) * j / ny + g, y0 + (y1 - y0) * (j + 1) / ny - g
                if m:
                    self.rect(m, a, b, p, q, z)
                else:
                    self.stone(((a, p), (b, p), (b, q), (a, q)), z)

    def ring(self, m, r0, r1, z, around, size, n=64, light=1.0):
        """A ring whose stones follow it: the picture fits `around` times into it, and is `size` metres deep."""
        for k in range(n):
            a, b = TAU * k / n, TAU * (k + 1) / n
            ua, ub = -around * k / n, -around * (k + 1) / n
            self.face(m, [(r * math.cos(t), r * math.sin(t), z, u, r / size, light) for (r, t, u) in ((r0, a, ua), (r1, a, ua), (r1, b, ub), (r0, b, ub))])

    def ring_setts(self, r0, r1, n, z=EDGE, m=None):
        self.ring("ground_joint", r0, r1, z - 0.007, 1, 1)
        g = 0.006 / r0
        for k in range(n):
            a, b = TAU * k / n + g, TAU * (k + 1) / n - g
            p = [(r * math.cos(t), r * math.sin(t)) for (r, t) in ((r0 + 0.006, a), (r1 - 0.006, a), (r1 - 0.006, b), (r0 + 0.006, b))]
            if m:
                self.face(m, [(x, y, z, x, y, 1.0) for (x, y) in p])
            else:
                self.stone(p, z)

    def drain(self, x0, x1, y, wide=0.24):
        """A slotted iron channel along x."""
        self.rect("steel", x0, x1, y - wide / 2, y + wide / 2, 0.012)
        n = round((x1 - x0) / 0.125)
        for k in range(n):
            x = x0 + (k + 0.5) * (x1 - x0) / n
            self.rect("black", x - 0.03, x + 0.03, y - wide * 0.36, y + wide * 0.36, 0.0165)

    def done(self):
        for m, (v, f, uv, c) in self.sheets.items():
            me = bpy.data.meshes.new(m)
            me.from_pydata(v, [], f)
            at = [i for tri in f for i in tri]
            layer = me.uv_layers.new(name="UVMap")
            paint = me.color_attributes.new("Color", "BYTE_COLOR", "CORNER")
            for k, i in enumerate(at):
                layer.data[k].uv = uv[i]
                paint.data[k].color = (c[i], c[i], c[i] * 0.99, 1.0)
            me.color_attributes.active_color = paint
            me.materials.append(Ctx.material(m))
            o = bpy.data.objects.new(m, me)
            o["finished"] = True  # build.py leaves its texture coordinates alone
            Ctx.collection.objects.link(o)


def worn(x, y):
    """How clean the ground is; the same again every 16 m along x."""
    a = TAU * x / 16
    return 0.89 + 0.06 * math.sin(a + y * 0.7) + 0.05 * math.sin(3 * a - y * 1.3)


def on_ground(words, x, y, size, m="road_white", turn=0.0, font="narrow", wide=None, stretch=1.0, z=PAINT):
    """Printed on the ground, read by someone who looks towards +Y (before turning)."""
    o = kit.letters(words, (0, 0, 0), size, m, font, deep=0.0, wide=wide)
    o.data.resolution_u = min(o.data.resolution_u, 2)  # it is seen at a slant: few corners will do
    o.location = (x, y, z)
    o.rotation_euler = (0, 0, turn)
    o.scale = (1, stretch, 1)
    return o


def ring_words(words, r, size, m, middle, font="narrow", z=PAINT, spread=0.62):
    """Letters round a circle, their feet towards its middle; `middle`: the angle where the words have theirs."""
    # narrow letters need less room than wide ones
    room = [spread * size * {"I": 0.55, " ": 0.62, "W": 1.35, "M": 1.3}.get(c, 1.0) for c in words]
    s = -sum(room) / 2
    for c, w in zip(words, room):
        a = middle - (s + w / 2) / r
        if c != " ":
            on_ground(c, r * math.cos(a), r * math.sin(a), size, m, a - math.pi / 2, font, z=z)
        s += w


def manhole(x, y, words="SUNK COSTS"):
    cyl((x, y, -0.02), 0.42, 0.078, "ground_joint", seg=24, bevel=0)
    cyl((x, y, -0.02), 0.38, 0.084, "ground_iron", seg=24, bevel=0)
    with kit.placed(x, y):
        for s in (-1, 1):
            for k in range(5):
                box((-0.2 + k * 0.1, 0.17 * s, 0.022), (0.05, 0.16 if k in (1, 2, 3) else 0.08, 0.006), "steel", bevel=0)
        on_ground(words, 0, 0, 0.12, "steel", wide=0.64)


# ---------------------------------------------------------------- the street and the square

def paving():
    g = Ground(4)
    bands = (-4.0, 4.0)  # a band of setts across the street, every eight metres
    parts = ((-8.0, -4.3), (-3.7, 3.7), (4.3, 8.0))
    for a, b in parts:
        for s in (-1, 1):
            y = sorted((5.15 * s, 8.0 * s))
            # rows of slabs along the walls: a joint of the picture lies along the wall
            g.rect("slabs", a, b, *y, SLAB, (3.2, 3.0), (0, y[1] + 0.03 if s > 0 else y[0] - 0.03), lambda x, y: worn(x, y) - (0.16 if abs(y) > 7.9 else 0))
            y = sorted((1.8 * s, 4.55 * s))
            g.rect("cobble", a, b, *y, COBBLE, (16 / 6, 16 / 6), (0, 0.9 * s), worn)
    for x in bands:
        for s in (-1, 1):
            for y in ((5.15, 8.0), (1.8, 4.55)):
                g.setts(x - 0.3, x + 0.3, *sorted((y[0] * s, y[1] * s)), long=0.3, wide=0.46)
    for s in (-1, 1):
        for y in (4.64, 5.06):
            g.setts(-8, 8, y * s - 0.09, y * s + 0.09, 0.5, 0.18)
        g.drain(-8, 8, 4.85 * s)
        g.setts(-8, 8, 1.65 * s - 0.15, 1.65 * s + 0.15, 0.5, 0.3)
        # the lane's edge, and studs in it
        g.rect("road_white", -8, 8, 1.32 * s - 0.05, 1.32 * s + 0.05, PAINT)
    g.rect("concrete", -8, 8, -1.5, 1.5, SLAB, (4, 4), (0, 0), worn)
    for x in (-8, -4, 0, 4):  # joints in it
        g.rect("ground_joint", x, x + 0.015, -1.5, 1.5, SLAB + 0.004)
    # the marks, for whoever goes towards +X
    away = -math.pi / 2
    on_ground("LANE", -0.7, 0, 0.9, turn=away, wide=1.9, stretch=1.5)
    on_ground("AUTONOMOUS", -2.4, 0, 0.9, turn=away, wide=2.3, stretch=2.3)
    g.rect("road_white", 1.0, 2.9, -0.11, 0.11, PAINT)
    g.face("road_white", [(x, y, PAINT, 0, 0, 1) for (x, y) in ((2.9, -0.5), (4.3, 0), (2.9, 0.5))])
    # who the lane is for: a robot, as a bicycle would be on another road
    x = -5.6
    for (a, b, w, d) in ((0.62, 0, 0.42, 0.62), (0.0, 0, 0.66, 0.86), (0.93, 0, 0.14, 0.06), (0.05, 0.56, 0.5, 0.12), (0.05, -0.56, 0.5, 0.12),
                         (-0.52, 0.22, 0.3, 0.2), (-0.52, -0.22, 0.3, 0.2)):
        g.rect("road_white", x + a - w / 2, x + a + w / 2, b - d / 2, b + d / 2, PAINT)
    for s in (-1, 1):
        g.rect("ground_joint", x + 0.58, x + 0.7, s * 0.15 - 0.07, s * 0.15 + 0.07, PAINT + 0.004)
    g.done()
    manhole(1.6, 3.2)


def square():
    g = Ground(8)
    X, Y, R = 8.0, 20.0, 7.0
    light = worn
    # slabs along the four sides, then the drain, as in the street
    for s in (-1, 1):
        y = sorted((17.15 * s, Y * s))
        g.rect("slabs", -X, X, *y, SLAB, (3.2, 3.0), (0, y[1] + 0.03 if s > 0 else y[0] - 0.03), light)
        for y in (16.64, 17.06):
            g.setts(-X, X, y * s - 0.09, y * s + 0.09, 0.5, 0.18)
        g.drain(-X, X, 16.85 * s)
        for x in (-7.75, 7.75):
            g.setts(x - 0.25, x + 0.25, *sorted((8.0 * s, 16.55 * s)), long=0.5, wide=0.5)
            g.setts(x - 0.25, x + 0.25, *sorted((0, 7.5 * s)), long=0.5, wide=0.5)
        # carpets of cobbles between bands of setts
        g.setts(-X, X, *sorted((7.5 * s, 8.0 * s)), long=0.5, wide=0.25)
        g.setts(-7.5, 7.5, *sorted((12.0 * s, 12.5 * s)), long=0.5, wide=0.25)
        for (a, b) in ((8.0, 12.0), (12.5, 16.55)):
            for x in (-2.5, 2.5):
                g.setts(x - 0.25, x + 0.25, *sorted((a * s, b * s)), long=0.25, wide=0.5)
            for (p, q) in ((-7.5, -2.75), (2.75, 7.5)):
                g.rect("cobble", p, q, *sorted((a * s, b * s)), COBBLE, (16 / 6, 16 / 6), light=light)
            g.rect("slabs", -2.25, 2.25, *sorted((a * s, b * s)), SLAB, (3.0, 3.0), (0, 0.4), light)
    # the round, in its square of cobbles
    n = 96
    for k in range(n):
        t = [TAU * (k + d) / n for d in (0, 1)]
        out = [7.5 / max(abs(math.cos(a)), abs(math.sin(a))) for a in t]
        p = [(R * math.cos(t[0]), R * math.sin(t[0])), (out[0] * math.cos(t[0]), out[0] * math.sin(t[0])),
             (out[1] * math.cos(t[1]), out[1] * math.sin(t[1])), (R * math.cos(t[1]), R * math.sin(t[1]))]
        g.face("cobble", [(x, y, COBBLE, x * 6 / 16, y * 6 / 16, light(x, y)) for (x, y) in p])
    g.ring_setts(6.7, R, 88)
    g.ring("cobble", 5.0, 6.7, COBBLE, 14, 16 / 6, n, 0.92)
    g.ring_setts(4.7, 5.0, 60)
    g.ring("concrete", 3.7, 4.7, SLAB, 7, 4.0, n)
    g.ring_setts(3.4, 3.7, 44)
    g.ring("cobble", 0.85, 3.4, COBBLE, 5, 16 / 6, n, 0.62)
    # a compass on which every way is up
    for k in range(8):
        a, long = TAU * k / 8, 3.2 if k % 2 == 0 else 2.0
        z = EDGE if k % 2 == 0 else EDGE - 0.004
        for s, m, shade in ((1, "ground_pale", 1.0), (-1, "concrete", 0.7)):
            p = [(0.8 * math.cos(a), 0.8 * math.sin(a)), (long * math.cos(a), long * math.sin(a)), (0.95 * math.cos(a + s * TAU / 16), 0.95 * math.sin(a + s * TAU / 16))]
            g.face(m, [(x, y, z, x / 4, y / 4, shade) for (x, y) in (p if s > 0 else p[::-1])])
    g.ring("ground_iron", 0.0, 0.62, 0.021, 1, 1, 32)
    g.ring("brass", 0.62, 0.95, 0.024, 1, 1, 32)
    g.done()
    on_ground("UP", 0, 0, 0.62, "brass", font="serif", z=0.027)
    for k in range(4):
        a = k * math.pi / 2
        ring_words("UP", 4.2, 0.62, "ground_pale", a, "serif", spread=0.8)
        ring_words(("TO SERIES B", "ALL ROADS LEAD", "MIND THE EXIT", "PIVOT IN PEACE")[k], 4.2, 0.42, "ground_pale", a + math.pi / 4, "plain", spread=0.72)


# ---------------------------------------------------------------- over the avenue

def hedges(blocks, y=0.0, deep=0.62, base=0.55, seed=5):
    """Clipped box hedges, (x0, x1, top) each, that grow out of a trough whose rim is at `base`."""
    rnd = random.Random(seed)
    leaves = Leaves((0, 0, 0), (1, 1, 1), 0, tint=(0.80, 0.88, 0.78))
    for (x0, x1, top) in blocks:
        cx, w, h = (x0 + x1) / 2, x1 - x0, top - base
        box((cx, y, base + h / 2 - 0.07), (w - 0.24, deep - 0.24, h - 0.12), "foliage_dark", bevel=0)
        leaves.middle, leaves.reach = leaves.middle.__class__((cx, y, base + h * 0.35)), leaves.middle.__class__((w * 0.62, deep * 0.62, h * 0.75))
        faces = ((0, 1, w * deep), (1, -1, w * h), (1, 1, w * h), (2, -1, deep * h), (2, 1, deep * h))
        for (axis, s, area) in faces:
            for _ in range(max(3, round(area * 26))):
                a, b = rnd.uniform(-0.44, 0.44), rnd.uniform(0.04, 0.92)
                if axis == 0:
                    foot, way = (cx + a * w, y + (b - 0.5) * deep * 0.85, top - 0.17), (rnd.gauss(0, 0.8), rnd.gauss(0, 0.8), 0.45)
                elif axis == 1:
                    foot, way = (cx + a * w, y + s * (deep / 2 - 0.13), base + b * (h - 0.1)), (rnd.gauss(0, 0.8), 0.3 * s, rnd.uniform(-0.2, 0.9))
                else:
                    foot, way = (cx + s * (w / 2 - 0.13), y + a * deep, base + b * (h - 0.1)), (0.3 * s, rnd.gauss(0, 0.8), rnd.uniform(-0.2, 0.9))
                leaves.card(foot, way, rnd.uniform(0.28, 0.40), rnd)
    leaves.done()


def trough(x0, x1, words, deep=0.76, h=0.62):
    """A long planter of oiled boards in an iron frame."""
    c, w = (x0 + x1) / 2, x1 - x0
    box((c, 0, h / 2 + 0.03), (w - 0.06, deep - 0.06, h - 0.06), "planks", bevel=0)
    for z in (0.06, h - 0.03):
        for s in (-1, 1):
            box((c, s * (deep / 2 - 0.02), z), (w, 0.05, 0.07), "ground_iron", bevel=0.006)
            box((c + s * (w / 2 - 0.025), 0, z), (0.05, deep - 0.09, 0.07), "ground_iron", bevel=0)
    n = 3
    for k in range(n + 1):
        for s in (-1, 1):
            box((x0 + 0.035 + k * (w - 0.07) / n, s * (deep / 2 - 0.018), h / 2), (0.06, 0.044, h - 0.1), "ground_iron", bevel=0)
    for s in (0, math.pi):
        with kit.placed(c, 0, 0, s):
            kit.board(words, (0, -deep / 2 - 0.02, 0.33), 2.6, 0.3, "ground_iron", "brass", size=0.199, y_deep=0.03)


def closure():
    """Sixteen metres of closed road along X, the same from both sides."""
    trough(-7.98, -2.75, "REVENUE (PROJECTED)")
    trough(2.75, 7.98, "REVENUE (ACTUAL)")
    up, flat = (1.2, 1.32, 1.5, 1.85, 2.5), (1.32, 1.36, 1.24, 1.28, 1.18)
    hedges([(x + k * 1.03, x + k * 1.03 + 0.9, top) for x, tops in ((-7.88, up), (2.87, flat)) for k, top in enumerate(tops)])
    # the trend, in brass
    for x, tops in ((-7.88, up), (2.87, flat)):
        p = [(x + 0.45 + k * 1.03, 0, top + 0.28) for k, top in enumerate(tops)]
        for a, b in zip(p, p[1:]):
            limb(a, b, 0.022, "brass", seg=6, joint=False)
        for k, q in enumerate(p):
            sphere(q, 0.05, "brass", seg=6)
            limb((q[0], 0, tops[k] - 0.2), q, 0.01, "ground_iron", seg=5, joint=False)
    a = math.atan2(0.65, 1.03)
    cone = cyl((-7.88 + 0.45 + 4.12 + 0.1, 0, up[4] + 0.28 + 0.065), 0.1, 0.26, "brass", seg=10, r2=0.0, bevel=0)
    cone.rotation_euler = (0, math.pi / 2 - a, 0)
    # the barrier in the middle
    for x in (-2.5, 0, 2.5):
        box((x, 0, 0.05), (0.36, 0.7, 0.1), "concrete", bevel=0.02)
        box((x, 0, 1.3 if x else 0.5), (0.09, 0.09, 2.4 if x else 0.8), "ground_iron", bevel=0.01)
    for z in (0.36, 0.84):
        box((0, 0, z), (5.36, 0.05, 0.3), "road_white", bevel=0.005)
        for k in range(9):
            for s in (-1, 1):
                x = -2.4 + k * 0.6
                kink = bpy.data.meshes.new("stripe")  # slanted stripes, cut level with the board
                yy = s * 0.0305
                q = [(x - 0.22, yy, z - 0.14), (x + 0.06, yy, z - 0.14), (x + 0.22, yy, z + 0.14), (x - 0.06, yy, z + 0.14)]
                kink.from_pydata(q, [], [(0, 1, 2, 3) if s < 0 else (3, 2, 1, 0)])
                kink.materials.append(Ctx.material("tape_red"))
                Ctx.collection.objects.link(bpy.data.objects.new("stripe", kink))
    box((0, 0, 1.76), (4.9, 0.07, 1.2), "tape_red", bevel=0.01)
    for s in (0, math.pi):
        with kit.placed(0, 0, 0, s):
            box((0, -0.04, 1.76), (4.74, 0.012, 1.04), "road_white", bevel=0)
            box((0, -0.05, 1.76), (4.66, 0.012, 0.96), "tape_red", bevel=0)
            for words, z, size in (("ROAD CLOSED", 1.99, 0.7), ("FOR INNOVATION", 1.5, 0.52)):
                kit.letters(words, (0, -0.062, z), size, "road_white", "plain", deep=0.004, wide=4.3).data.resolution_u = 2
    for x in (-2.5, 2.5):
        cyl((x, 0, 2.53), 0.09, 0.06, "black", seg=12, bevel=0)
        cyl((x, 0, 2.63), 0.075, 0.15, "glow_amber", seg=12, r2=0.055, bevel=0)


def crossing():
    g = Ground(6)
    M, E = 6.6, 9.5  # how far the cobbles go, and where the avenue is itself again
    for s in (-1, 1):
        g.setts(*sorted((M * s, 7.0 * s)), -8, 8, long=0.2, wide=0.5)
        x = sorted((7.0 * s, E * s))
        g.rect("asphalt", *x, -4.98, 4.98, 0.004, (4, 4))
        for t in (-1, 1):
            g.rect("slabs", *x, *sorted((5.23 * t, 8 * t)), SLAB, (3.2, 3.0), light=worn)
            g.setts(*x, *sorted((4.98 * t, 5.23 * t)), long=0.5, wide=0.25)
        y = sorted((5.4 * s, 8.0 * s))
        g.rect("cobble", -M, M, *y, COBBLE, (16 / 6, 16 / 6), light=worn)
        # knobbly slabs where the pavement ends, for who can't see it
        g.setts(-M, M, *sorted((4.9 * s, 5.4 * s)), long=0.4, wide=0.5, z=SLAB)
        for k in range(66):
            for j in range(2):
                x, y = -M + 0.1 + k * 0.2, (5.03 + j * 0.24) * s
                g.face("line_yellow", [(x + 0.045 * math.cos(a), y + 0.045 * math.sin(a), 0.023, 0, 0, 1) for a in (0.0, 1.257, 2.513, 3.770, 5.027)])
    g.rect("cobble", -M, M, -4.9, 4.9, COBBLE, (16 / 6, 16 / 6), light=lambda x, y: 0.72 * worn(x, y))
    # the zebra is laid in pale stone, not painted
    for k in range(8):
        y = -4.2 + k * 1.2
        g.setts(-3.6, 3.6, y - 0.3, y + 0.3, long=0.4, wide=0.3, m="road_white", bed=False, z=EDGE)
    on_ground("LOOK BOTH WAYS", 0, -6.75, 0.62, wide=6)
    on_ground("THEN PIVOT", 0, -7.4, 0.5, wide=5)
    on_ground("LOOK BUSY", 0, 6.75, 0.62, turn=math.pi, wide=6)
    on_ground("INVESTORS CROSSING", 0, 7.4, 0.5, turn=math.pi, wide=6)
    g.done()
    # the avenue goes on beyond the closures: the same as city.street()
    for s in (-1, 1):
        c, w = (E + 16) / 2 * s, 16 - E
        box((c, 0, -0.06), (w, 10.0, 0.1), "asphalt", bevel=0)
        box((12 * s, 0, -0.007), (3.2, 0.14, 0.006), "road_white", bevel=0)
        for t in (-1, 1):
            box((c, 5.1 * t, 0.02), (w, 0.25, 0.26), "concrete", bevel=0)
            box((c, 6.6 * t, 0.01), (w, 2.8, 0.26), "paving", bevel=0)
            box(((E + 0.1) * s, 6.6 * t, 0.018), (0.2, 2.8, 0.26), "concrete", bevel=0)
            box((12.8 * s, 3.9 * t, -0.007), (0.1, 2.1, 0.006), "road_white", bevel=0)
            box((11.4 * s, 4.75 * t, -0.007), (0.7, 0.4, 0.008), "black", bevel=0)
        with kit.placed(9.0 * s, 0, 0.018, -s * math.pi / 2):
            closure()
        kit.solid(8.88 * s, 9.12 * s, -2.75, 2.75, 2.4)
        for t in (-1, 1):  # the hedges
            kit.solid(8.5 * s, 9.5 * s, 2.75 * t, 7.85 * t, 2.4)


# ---------------------------------------------------------------- a gate, an arch, a wall

def spear(x, y, z0, z1, m="dark"):
    box((x, y, (z0 + z1) / 2), (0.028, 0.028, z1 - z0), m, bevel=0)
    cyl((x, y, z1 + 0.05), 0.03, 0.1, m, seg=4, r2=0.0, bevel=0)


def leaf(x0, x1, y, high):
    """One leaf of an iron gate, its hinges at x0; its top rises towards x0."""
    w = x1 - x0
    side = 1 if w > 0 else -1

    def top(x):
        t = abs(x - x0) / abs(w)
        return high - 0.45 * math.sin(t * math.pi / 2)
    for x in (x0 + 0.03 * side, x1 - 0.03 * side):
        box((x, y, (0.1 + top(x)) / 2), (0.06, 0.06, top(x) - 0.1), "ground_iron", bevel=0)
    for z in (0.16, 0.95, 1.12):
        box(((x0 + x1) / 2, y, z), (abs(w), 0.045, 0.05), "ground_iron", bevel=0)
    n = 10
    for k in range(n):
        a, b = x0 + w * k / n, x0 + w * (k + 1) / n
        limb((a, y, top(a)), (b, y, top(b)), 0.024, "ground_iron", seg=6, joint=False)
    for k in range(1, 20):
        x = x0 + w * k / 20
        spear(x, y, 0.16, top(x) + 0.12, "ground_iron")
    for k in range(10):
        torus((x0 + w * (k + 0.5) / 10, y, 1.035), 0.052, 0.009, "brass", axis="Y", seg=10, sides=4)
    for z in (0.35, 1.75):
        cyl((x0, y - 0.03, z), 0.035, 0.16, "ground_iron", seg=8, bevel=0)


def gate():
    h = 2.4
    for s in (-1, 1):
        inner, outer = 3.7, 16.0
        c, w = s * (inner + outer) / 2, outer - inner
        for x in (8, 12, 16):
            box((x * s, 0, h / 2), (0.1, 0.1, h), "dark", bevel=0)
            box((x * s, 0, 0.1), (0.4, 0.4, 0.2), "concrete", bevel=0)
        for z in (0.35, 1.3, 2.3):
            box((c, 0, z), (w, 0.05, 0.06), "dark", bevel=0)
        for k in range(15, 64):
            box((s * k * 0.25, 0, 1.3), (0.025, 0.025, 2.1), "dark", bevel=0)
        # a pillar: brick between a stone foot and a stone cap, with a lamp on it
        x = 3.36 * s
        box((x, 0, 0.16), (0.72, 0.72, 0.32), "stone", bevel=0.02)
        box((x, 0, 1.36), (0.62, 0.62, 2.1), "brick", bevel=0.006)
        box((x, 0, 2.02), (0.68, 0.68, 0.09), "stone", bevel=0.012)
        box((x, 0, 2.47), (0.7, 0.7, 0.12), "stone", bevel=0.015)
        box((x, 0, 2.58), (0.84, 0.84, 0.12), "stone", bevel=0.02)
        cyl((x, 0, 2.71), 0.36, 0.16, "stone", seg=4, r2=0.12, bevel=0).rotation_euler = (0, 0, math.pi / 4)
        cyl((x, 0, 2.86), 0.05, 0.2, "ground_iron", seg=8, bevel=0)
        cyl((x, 0, 2.96), 0.12, 0.04, "ground_iron", seg=12, bevel=0)
        sphere((x, 0, 3.12), 0.17, "glow_lamp", seg=12)
        cyl((x, 0, 3.3), 0.05, 0.05, "ground_iron", seg=8, bevel=0)
        # its half of the gate, folded back against the fence on the campus side
        for z in (0.35, 1.75):
            box((3.6 * s, 0.35, z), (0.16, 0.12, 0.06), "ground_iron", bevel=0)
        leaf(3.72 * s, 6.72 * s, 0.4, 2.35)
        limb((6.6 * s, 0.4, 1.035), (6.6 * s, 0.03, 1.3), 0.012, "ground_iron", seg=6, joint=False)
        kit.solid(3.0 * s, 3.72 * s, -0.36, 0.45, 3.2)
        kit.solid(3.72 * s, 6.75 * s, -0.06, 0.46, 2.4)
        kit.solid(6.75 * s, 16 * s, -0.06, 0.06, 2.4)
    words = "RUNWAY ROW\nMIND THE GAP IN THE\nBUSINESS MODEL"
    kit.board(words, (5.1, -0.07, 1.6), 1.7, 0.78, "ground_iron", "road_white", size=0.19, frame="ground_iron", y_deep=0.03)
    with kit.placed(-5.2, 0.45, 1.62, math.pi):
        kit.board(words, (0, 0, 0), 1.7, 0.78, "ground_iron", "road_white", size=0.19, frame="ground_iron", y_deep=0.03)
    # the gap: an iron sill with a slot in it
    box((0, 0, -0.02), (5.98, 0.7, 0.07), "ground_iron", bevel=0)
    box((0, 0, -0.016), (5.98, 0.1, 0.07), "black", bevel=0)
    for s in (-1, 1):
        box((0, 0.3 * s, -0.0155), (5.98, 0.05, 0.07), "line_yellow", bevel=0)
    on_ground("MIND THE GAP", 0, -0.165, 0.2, "line_yellow", z=0.021, stretch=0.8)
    on_ground("MIND THE GAP", 0, 0.165, 0.2, "line_yellow", math.pi, z=0.021, stretch=0.8)


def arch():
    foot, spring, rise, tall = 7.25, 4.75, 1.15, 1.05

    def low(y):
        return spring + rise * (1 - (y / foot) ** 2)
    m = "ground_iron"
    # the name board: a curved band of plate between two rims
    n = 14
    ys = [-foot + 2 * foot * k / n for k in range(n + 1)]
    v = [(x, y, low(y) + dz) for y in ys for (x, dz) in ((-0.03, 0), (0.03, 0), (0.03, tall), (-0.03, tall))]
    f = []
    for k in range(n):
        a, b = 4 * k, 4 * k + 4
        f += [(a, a + 3, b + 3, b), (a + 1, b + 1, b + 2, a + 2)]
    plate = bpy.data.meshes.new("plate")
    plate.from_pydata(v, [], f)
    plate.materials.append(Ctx.material(m))
    Ctx.collection.objects.link(bpy.data.objects.new("plate", plate))
    for dz, r in ((0, 0.065), (tall, 0.065)):
        for a, b in zip(ys, ys[1:]):
            limb((0, a, low(a) + dz), (0, b, low(b) + dz), r, m, seg=8)
    for s in (-1, 1):
        for dz in (0.11, tall - 0.11):
            for a, b in zip(ys, ys[1:]):
                limb((0.034 * s, a, low(a) + dz), (0.034 * s, b, low(b) + dz), 0.012, "brass", seg=4, joint=False)
        # letters along the curve, on both sides
        words = "RUNWAY ROW"
        for i, c in enumerate(words):
            if c == " ":
                continue
            along = (i - 4.5) * 1.14
            y = s * along
            slope = math.atan(-2 * rise * y / foot ** 2)
            o = kit.letters(c, (0, 0, 0), 1.0, "brass", "serif", deep=0.02)
            o.data.resolution_u = 2
            o.location = (0.052 * s, y, low(y) + tall / 2)
            # facing -X or +X, and leaning with the curve
            o.rotation_euler = (math.pi / 2, -slope * s, s * math.pi / 2)
    # bulbs along the top
    for k in range(25):
        y = -6.6 + k * 0.55
        if abs(y) > 0.8:
            sphere((0, y, low(y) + tall + 0.11), 0.05, "glow_lamp", seg=6)
    # posts: four thin irons with rings between them, on a stone
    for s in (-1, 1):
        y = foot * s
        box((0, y, 0.25), (0.5, 0.5, 0.5), "stone", bevel=0.02)
        box((0, y, 0.55), (0.42, 0.42, 0.1), m, bevel=0.012)
        top = spring + tall + 0.35
        for (a, b) in ((-0.13, -0.13), (0.13, -0.13), (0.13, 0.13), (-0.13, 0.13)):
            limb((a, y + b, 0.55), (a, y + b, top), 0.026, m, seg=6, joint=False)
        for k in range(7):
            z = 0.95 + k * 0.6
            box((0, y, z), (0.32, 0.32, 0.035), m, bevel=0)
            if k < 6:
                torus((0, y, z + 0.3), 0.125, 0.015, m, axis="X", seg=10, sides=3)
                torus((0, y, z + 0.3), 0.125, 0.015, m, axis="Y", seg=10, sides=3)
        box((0, y, top), (0.42, 0.42, 0.08), m, bevel=0.012)
        cyl((0, y, top + 0.12), 0.08, 0.18, m, seg=10, r2=0.14, bevel=0)
        sphere((0, y, top + 0.37), 0.19, "glow_lamp", seg=12)
        cyl((0, y, top + 0.6), 0.12, 0.1, m, seg=10, r2=0.01, bevel=0)
        # a scroll in the corner
        for (r, dy, dz) in ((0.34, 0.52, -0.42), (0.17, 0.36, -0.95), (0.12, 1.0, -0.12)):
            torus((0, y - s * dy, low(y - s * dy) + dz), r, 0.02, m, axis="X", seg=20, sides=5)
        limb((0, y - s * 0.13, spring - 1.35), (0, y - s * 1.45, low(y - s * 1.45) - 0.03), 0.028, m, seg=6, joint=False)
        kit.solid(-0.25, 0.25, y - 0.25, y + 0.25, 2.5)
    # on top, how much runway is left
    z = low(0) + tall + 0.72
    cyl((0, 0, z), 0.72, 0.2, m, axis="X", seg=32, bevel=0.02)
    for s in (-1, 1):
        torus((0.1 * s, 0, z), 0.68, 0.04, "brass", axis="X", seg=32, sides=6)
        cyl((0.104 * s, 0, z), 0.65, 0.01, "paper", axis="X", seg=32, bevel=0)
        with kit.placed(0.111 * s, 0, z, s * math.pi / 2):  # facing out of the dial
            for k in range(7):
                a = math.radians(210 - 40 * k)
                c = (math.cos(a), math.sin(a))
                box((c[0] * 0.55, 0, c[1] * 0.55), (0.12, 0.006, 0.035), "tape_red" if k < 2 else "black", bevel=0, rot=(0, -a, 0))
                kit.letters(str(k * 3), (c[0] * 0.4, -0.004, c[1] * 0.4), 0.19, "tape_red" if k < 2 else "black", "narrow", deep=0.002)
            kit.letters("MONTHS\nLEFT", (0, -0.004, -0.36), 0.18, "black", "narrow", deep=0.002)
            a = math.radians(192)
            box((0.2 * math.cos(a), -0.014, 0.2 * math.sin(a)), (0.5, 0.01, 0.035), "tape_red", bevel=0, rot=(0, -a, 0))
            cyl((0, -0.02, 0), 0.05, 0.03, "brass", axis="Y", seg=12, bevel=0)
    for s in (-1, 1):
        limb((0, 1.25 * s, low(1.25) + tall), (0, 0.6 * s, z - 0.35), 0.03, m, seg=6, joint=False)
        torus((0, 1.0 * s, low(1.0) + tall + 0.42), 0.16, 0.018, m, axis="X", seg=16, sides=5)


def ivy(x0, x1, y, high, n, seed=2):
    """Ivy on a wall that faces -Y: it starts at the foot and spreads as it climbs. high(x): how far up it got."""
    rnd = random.Random(seed)
    leaves = Leaves((0, 0, 0), (1, 1, 1), 0, tint=(0.62, 0.78, 0.62))
    made = 0
    while made < n:
        x, z = rnd.uniform(x0, x1), rnd.uniform(0.0, 3.3)
        if z > high(x):
            continue
        made += 1
        edge = min(1.0, (high(x) - z) / 0.7)
        # lit as a cushion on the wall
        leaves.middle, leaves.reach = leaves.middle.__class__((x + rnd.gauss(0, 0.1), y + 0.35, z - 0.15)), leaves.middle.__class__((0.6, 0.62, 0.7))
        way = (rnd.gauss(0, 0.8), -0.42, rnd.gauss(0.15, 0.7))
        leaves.card((x, y - 0.03 - 0.07 * edge * rnd.random(), z), way, rnd.uniform(0.3, 0.46), rnd, rnd.uniform(0.75, 1.0))
    leaves.done()


def garden_wall():
    top = 3.0
    box((0, 0.03, top / 2), (8.0, 0.24, top), "brick", bevel=0)
    # a foot, two courses that stand out, and piers
    box((0, 0, 0.2), (8.0, 0.4, 0.4), "brick_dark", bevel=0)
    box((0, 0, 0.43), (8.0, 0.36, 0.06), "stone", bevel=0.012)
    box((0, 0.0, top - 0.11), (8.0, 0.38, 0.22), "brick_dark", bevel=0)
    for (x, w) in ((-3.84, 0.32), (0, 0.56), (3.84, 0.32)):
        box((x, -0.005, top / 2), (w, 0.45, top - 0.006), "brick", bevel=0)
    box((0, 0, top + 0.06), (8.0, 0.56, 0.12), "stone", bevel=0.02)
    box((0, 0, top + 0.15), (8.0, 0.36, 0.09), "stone", bevel=0.025)
    face = -0.09
    kit.poster("LOST", 1.25, 2.02, 1.25, 0.36, "paper", "tape_red", y=face, size=0.34)
    kit.poster("PRODUCT-MARKET FIT\nLAST SEEN IN Q2\nREWARD: 0.01%\n(FOUR-YEAR VEST)", 1.25, 1.42, 1.25, 0.84, "paper", "black", y=face, font="narrow", size=0.16)
    kit.poster("NOW\nHIRING\nHUMANS", 2.65, 1.78, 0.9, 1.15, "sticky", "black", y=face, size=0.3)
    kit.poster("(SHORT TERM)", 2.65, 1.28, 0.8, 0.13, "black", "sticky", y=face - 0.012, font="plain", size=0.12)
    kit.poster("DISRUPT\nTHIS WALL", -1.0, 1.55, 0.9, 0.7, "tape_red", "paper", y=face, size=0.24)

    def high(x):
        a = 3.45 - 1.25 * abs(x + 3.0) ** 1.15 + 0.35 * math.sin(x * 5.0)
        b = 0.75 - 0.9 * abs(x - 3.7) + 0.15 * math.sin(x * 9)
        return max(a, b)
    ivy(-4.0, 4.0, -0.2, high, 230)
    for (a, b, c) in ((-3.3, -3.1, -3.5), (-2.9, -2.5, -2.2)):
        limb((a, -0.17, 0.0), (b, -0.13, 1.1), 0.022, "bark", seg=5, joint=False)
        limb((b, -0.13, 1.1), (c, -0.12, 2.3), 0.014, "bark", seg=5, joint=False)
    kit.solid(-4, 4, -0.23, 0.22, 3.2)
    kit.solid(-4, -0.65, -0.56, -0.23, 3)  # where the ivy is thick
    kit.solid(3.2, 4, -0.5, -0.23, 1)


MODELS = {
    "row_paving": ("16 x 16 m of pedestrian street with a marked lane for robots; joins itself along X", paving),
    "row_square": ("the paving of a square, 16 x 40 m, with a compass in a round pattern", square),
    "row_crossing": ("32 m of avenue along X with a level cobbled crossing in the middle, closed to traffic at both sides of it", crossing),
    "yard_fence_gate": ("32 m of the campus fence with an open double gate, 6 m wide, between two brick pillars", gate),
    "row_arch": ("iron arch with the name Runway Row, over a street 15 m wide", arch),
    "row_garden_wall": ("8 m of brick wall, 3.2 m high, with ivy and posters", garden_wall),
}
