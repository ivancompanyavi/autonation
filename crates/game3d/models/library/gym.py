"""A gym on Runway Row, in a warehouse that was turned into offices, and what it became.

`row_gym` is the house: pale brick in a bolted steel frame, loading doors under a hoist, a glass floor set back on the
roof. Its tenants: `_people` is SWEAT EQUITY, a gym; `_closing` its last weeks; `_ai` RECHARGE, where robots
lie on the same benches, plugged into the wall. The benches, treadmills, weights and robots are functions, to be used elsewhere.
"""
import math
from contextlib import contextmanager

import bpy
from mathutils import Matrix

from library import kit
from shapes import Ctx, box, cable, cyl, limb, part, sphere, torus, turned

FLAT = {
    "gym_lime": ((0.78, 0.90, 0.10), 0.0, 0.45),
    "gym_ghost": ((0.36, 0.33, 0.30), 0.0, 0.9),  # what is left of painted letters on brick
    "gym_towel": ((0.45, 0.70, 0.78), 0.0, 0.9),
}
W, D = 8.0, 18.0
ROOF = 12.05  # the top of the brick, under the parapet


# ---------------------------------------------------------------- steel

def bolts(x, y, z, w, h, nx=2, nz=2, r=0.028):
    """Bolt heads on a plate that faces -Y, spread over w x h around (x, z)."""
    for i in range(nx):
        for j in range(nz):
            cyl((x + w * (i / max(1, nx - 1) - 0.5) * (nx > 1), y - 0.012, z + h * (j / max(1, nz - 1) - 0.5) * (nz > 1)), r, 0.03, "steel", axis="Y", seg=6, bevel=0)


def beam(x0, x1, z0, z1, y=0.0, deep=0.24, m="dark", ribs=0):
    """A steel I-beam along a wall whose face is at y: flanges that stick out `deep`, a web behind them, `ribs` stiffeners."""
    c, w, t = (x0 + x1) / 2, x1 - x0, 0.05
    for z in (z0 + t / 2, z1 - t / 2):
        box((c, y - deep / 2 + 0.06, z), (w, deep + 0.12, t), m, bevel=0.008 if ribs > 8 else 0)
    box((c, y - 0.01, (z0 + z1) / 2), (w, 0.1, z1 - z0 - t), m, bevel=0)
    for k in range(ribs):
        box((x0 + (k + 0.5) * w / ribs, y - deep / 2 + 0.02, (z0 + z1) / 2), (0.035, deep, z1 - z0 - 2 * t), m, bevel=0)


def column(x, z0, z1, y=0.0, w=0.32, deep=0.2, m="dark"):
    """A steel column against a wall, its flange to the street."""
    box((x, y - deep, (z0 + z1) / 2), (w, 0.04, z1 - z0), m, bevel=0.008)
    box((x, y - deep / 2 + 0.03, (z0 + z1) / 2), (0.05, deep + 0.05, z1 - z0), m, bevel=0)


def splice(x, z, y=0.0, w=0.44, h=0.62, rows=2):
    """The plate where a beam and a column are bolted together."""
    box((x, y, z), (w, 0.03, h), "dark", bevel=0.006)
    bolts(x, y - 0.015, z, w * 0.66, h * 0.74, 2, rows)


# ---------------------------------------------------------------- the house

def loading_door(x, z, w, h):
    """Double doors of planks where crates used to come in, high over the street, with a rail for those who forget."""
    y = 0.16
    for s in (-1, 1):
        cx, lw = x + s * w / 4, w / 2 - 0.03
        box((cx, y, z + h / 2), (lw, 0.07, h), "planks", bevel=0)
        for zz in (z + 0.1, z + h * 0.5, z + h - 0.08):
            box((cx, y - 0.045, zz), (lw, 0.035, 0.14), "dark", bevel=0)
        for sx in (-1, 1):
            box((cx + sx * (lw / 2 - 0.06), y - 0.042, z + h / 2), (0.12, 0.03, h), "dark", bevel=0)
        a = math.atan2(h * 0.5 - 0.2, lw - 0.2)
        box((cx, y - 0.043, z + h * 0.275), (math.hypot(h * 0.5 - 0.2, lw - 0.2), 0.028, 0.1), "dark", bevel=0, rot=(0, -a * s, 0))
        box((cx, y - 0.038, z + h * 0.745), (lw - 0.2, 0.02, h * 0.4), "window", bevel=0)
        for sx in (-1, 0, 1):
            box((cx + sx * (lw / 6), y - 0.05, z + h * 0.745), (0.03, 0.02, h * 0.4), "dark", bevel=0) if sx else None
        box((cx, y - 0.05, z + h * 0.745), (lw - 0.2, 0.02, 0.03), "dark", bevel=0)
        limb((x + s * 0.09, y - 0.1, z + 0.95), (x + s * 0.09, y - 0.1, z + 1.25), 0.016, "steel", seg=6, joint=False)
    # the ledge and its rail
    box((x, -0.2, z - 0.05), (w + 0.3, 0.7, 0.08), "dark", bevel=0.01)
    for s in (-1, 1):
        limb((x + s * (w / 2 + 0.08), -0.5, z), (x + s * (w / 2 + 0.08), -0.5, z + 1.02), 0.024, "dark", seg=6, joint=False)
        limb((x + s * (w / 2 + 0.08), -0.5, z + 1.0), (x + s * (w / 2 + 0.08), 0.05, z + 1.0), 0.022, "dark", seg=6, joint=False)
        box((x + s * (w / 2 - 0.1), -0.2, z - 0.2), (0.05, 0.4, 0.05), "dark", bevel=0, rot=(-0.7, 0, 0))
    for zz in (0.14, 1.0):
        limb((x - w / 2 - 0.08, -0.5, z + zz), (x + w / 2 + 0.08, -0.5, z + zz), 0.022, "dark", seg=6, joint=False)
    n = round(w / 0.16)
    for k in range(1, n):
        box((x - w / 2 + k * w / n, -0.5, z + 0.57), (0.014, 0.014, 0.86), "dark", bevel=0)


def loft_window(x, z, w, h, blind=0.0, ajar=()):
    """A wide steel window of small panes; `ajar`: the (column, row) of those that are tipped open."""
    nx, nz = 6, 4
    kit.window(x, z, w, h, frame="dark", bars=(nx, nz), sill="stone", deep=0.2)
    box((x, 0.19, z + h / 2), (0.1, 0.09, h), "dark", bevel=0)  # the heavy bar in the middle
    if blind:
        box((x + w / 4, 0.2, z + h - 0.07 - h * blind / 2), (w / 2 - 0.16, 0.05, h * blind), "paper", bevel=0)
    for (i, j) in ajar:
        cx, cz = x - w / 2 + (i + 0.5) * w / nx, z + (j + 0.5) * h / nz
        with leaning(cx, 0.17, cz + h / nz / 2, -0.42):
            pw, ph = w / nx - 0.02, h / nz - 0.03
            box((0, 0, -ph / 2), (pw - 0.1, 0.014, ph - 0.1), "window", bevel=0)
            for s in (-1, 1):
                box((s * (pw / 2 - 0.025), 0, -ph / 2), (0.05, 0.04, ph), "dark", bevel=0)
                box((0, 0, -ph / 2 + s * (ph / 2 - 0.025)), (pw, 0.04, 0.05), "dark", bevel=0)


@contextmanager
def leaning(x, y, z, tip=0.0, turn=0.0, m=None):
    """Like kit.placed, but what is made inside is also tipped about X first (or put through the matrix m)."""
    before = set(Ctx.collection.objects)
    yield
    bpy.context.view_layer.update()
    m = Matrix.Translation((x, y, z)) @ (m or Matrix.Rotation(turn, 4, "Z") @ Matrix.Rotation(tip, 4, "X"))
    for o in Ctx.collection.objects:
        if o not in before:
            o.matrix_world = m @ o.matrix_world


def bush(x, y, z, r, n=4, seed=0):
    """A loose clump of leaves."""
    for k in range(n):
        a, s = seed * 1.7 + k * 2.4, 0.75 + 0.25 * math.sin(seed * 3.1 + k * 1.9)
        sphere((x + r * 0.65 * math.cos(a) * (k > 0), y + r * 0.4 * math.sin(a) * (k > 0), z + r * (0.35 + 0.3 * (k % 3))), r * s,
               "foliage" if (k + seed) % 2 else "foliage_dark", scale=(0.9, 0.9, 1.05), seg=6)


def hoist(z):
    """The beam that once lifted crates, with its trolley, chain and hook."""
    for zz in (z - 0.13, z + 0.13):
        box((0, 0.0, zz), (0.2, 2.2, 0.035), "yellow", bevel=0)
    box((0, 0.0, z), (0.035, 2.2, 0.25), "yellow", bevel=0)
    box((0, -1.1, z), (0.24, 0.03, 0.32), "yellow", bevel=0.006)
    box((0, 0.02, z), (0.42, 0.06, 0.5), "dark", bevel=0.008)
    bolts(0, -0.01, z, 0.32, 0.38)
    for s in (-1, 1):
        box((s * 0.12, -0.8, z - 0.1), (0.03, 0.34, 0.34), "dark", bevel=0.005)
        limb((s * 0.07, -0.02, z - 0.75), (s * 0.07, -0.65, z - 0.15), 0.028, "dark", seg=6, joint=False)
    cyl((0, -0.8, z - 0.33), 0.13, 0.26, "yellow", axis="X", seg=12, bevel=0.01)
    limb((0.05, -0.8, z - 0.4), (0.05, -0.8, z - 1.35), 0.014, "steel", seg=5, joint=False)
    limb((-0.05, -0.8, z - 0.4), (-0.05, -0.8, z - 1.35), 0.014, "steel", seg=5, joint=False)
    box((0, -0.8, z - 1.45), (0.17, 0.1, 0.24), "yellow", bevel=0.02)
    pts = [(0.0, -1.57), (0.0, -1.66), (0.075, -1.74), (0.06, -1.84), (-0.03, -1.88), (-0.1, -1.81)]
    for (a, b), (c, d) in zip(pts, pts[1:]):
        limb((a, -0.8, z + b), (c, -0.8, z + d), 0.02, "steel", seg=6)


def house():
    bays = [(s * 4.75, z, 4.4, h) for (z, h) in ((5.35, 2.6), (8.95, 2.2)) for s in (-1, 1)]
    doors = [(0, z, 2.5, h) for (z, h) in ((5.05, 2.9), (8.65, 2.5))]
    kit.wall(-W, W, 4.6, ROOF, "brick_pale", [(x - w / 2, x + w / 2, z, z + h) for (x, z, w, h) in bays + doors])
    for i, (x, z, w, h) in enumerate(bays):
        loft_window(x, z, w, h, blind=(0, 0.35, 0.6, 0)[i], ajar=(((1, 2),), ((0, 2),), ((4, 1), (5, 1)), ((2, 2), (4, 2)))[i])
        # a steel lintel over the window, and its bolts
        beam(x - w / 2 - 0.2, x + w / 2 + 0.2, z + h, z + h + 0.2, deep=0.07)
        for s in (-1, 1):
            bolts(x + s * (w / 2 + 0.08), -0.06, z + h + 0.1, 0.12, 0, 2, 1, 0.022)
    for (x, z, w, h) in doors:
        loading_door(x, z, w, h)
    # the steel frame: columns, a beam a floor, and the plates that hold them together
    for s in (-1, 1):
        box((s * 7.4975, 0.17, 2.3), (0.985, 0.34, 4.6), "brick_pale", bevel=0)
        box((s * 7.5, 0.13, 0.35), (1.0, 0.43, 0.7), "stone", bevel=0.02)
        column(s * 7.5, 0.05, ROOF - 0.35)
        box((s * 7.5, -0.12, 0.03), (0.5, 0.34, 0.06), "dark", bevel=0.01)
        box((s * 7.5, -0.225, 0.3), (0.4, 0.03, 0.46), "dark", bevel=0.006)
        bolts(s * 7.5, -0.24, 0.3, 0.27, 0.3)
        kit.solid(s * 7, s * 8, -0.25, 0.4, 4)
        column(s * 1.95, 4.6, ROOF - 0.35)
        for z in (4.42, 8.36, 11.52):
            splice(s * 7.5, z, -0.245)
            splice(s * 1.95, z, -0.245)
    box((0, 0.2, 4.4), (15.96, 0.35, 0.44), "dark", bevel=0)
    beam(-W, W, 4.16, 4.68, 0.02, 0.2, ribs=14)
    for x in (-4.75, 4.75):
        beam(x - 2.56, x + 2.56, 8.2, 8.52, 0, 0.17, ribs=4)
        beam(x - 2.56, x + 2.56, 11.38, 11.66, 0, 0.17, ribs=4)
    beam(-1.74, 1.74, 11.38, 11.66, 0, 0.17, ribs=2)
    # what it was
    kit.letters("STORAGE OF", (-4.6, 0.004, 12.28), 0.6, "gym_ghost", "tall", deep=0.004)
    kit.letters("ACTUAL THINGS", (4.5, 0.004, 12.28), 0.6, "gym_ghost", "tall", deep=0.004)
    hoist(12.05)
    # lamps that look down on the shop's sign
    for x in (-5, -1.7, 1.7, 5):
        pts = [(-0.02, 4.82), (-0.45, 5.02), (-0.72, 4.96), (-0.8, 4.8)]
        cyl((x, -0.02, 4.82), 0.07, 0.05, "black", axis="Y", seg=8, bevel=0)
        for (a, b), (c, d) in zip(pts, pts[1:]):
            limb((x, a, b), (x, c, d), 0.018, "black", seg=6, joint=False)
        cyl((x, -0.8, 4.7), 0.19, 0.18, "black", r2=0.05, seg=12, bevel=0)
        cyl((x, -0.8, 4.605), 0.14, 0.015, "glow_lamp", seg=10, bevel=0)
    # rain pipe with its brackets
    limb((6.98 + 0.12, -0.09, 4.7), (6.98 + 0.12, -0.09, 12.3), 0.05, "black", seg=8, joint=False)
    box((7.1, -0.11, 12.35), (0.26, 0.2, 0.24), "black", bevel=0.01)
    for z in (5.1, 7.0, 9.4, 11.0):
        box((7.1, -0.07, z), (0.18, 0.12, 0.04), "black", bevel=0)
    kit.plain_sides(-W, W, 0.35, D, ROOF, "brick_pale")
    box((0, D / 2, 4.3), (15.4, D - 0.9, 0.2), "dark", bevel=0)
    box((0, 3.6, 2.1), (15.4, 0.1, 4.2), "dark", bevel=0)
    kit.flat_roof(-W + 0.01, W - 0.01, 0.01, D - 0.01, ROOF, edge="brick_pale", high=0.6)
    box((0, 0.13, ROOF + 0.67), (16.04, 0.5, 0.1), "stone", bevel=0.015)
    rooftop()
    kit.solid(-8, 8, 0.0, D, 4)


def rooftop():
    z, top, y0, y1, half = ROOF + 0.05, 15.0, 3.0, 12.0, 6.4
    box((0, 1.65, z + 0.04), (15.2, 2.7, 0.08), "planks", bevel=0)
    # the lit room behind the glass
    f = z + 0.1
    box((0, (y0 + y1) / 2, z + 0.05), (2 * half, y1 - y0, 0.12), "planks", bevel=0)
    box((0, y0 + 2.4, (f + top) / 2), (2 * half - 0.1, 0.1, top - f), "white", bevel=0)
    for x in (-4.2, 0, 4.2):
        box((x, y0 + 1.2, top - 0.3), (2.6, 0.14, 0.05), "glow_lamp", bevel=0)
    box((0, y0, (f + top) / 2), (2 * half, 0.014, top - f), "glass", bevel=0)
    for k in range(9):
        box((-half + k * 2 * half / 8, y0, (f + top) / 2), (0.1, 0.16, top - f), "dark", bevel=0)
    box((0, y0, f + 0.06), (2 * half, 0.12, 0.12), "dark", bevel=0)
    box((0, y0, f + 2.2), (2 * half, 0.1, 0.08), "dark", bevel=0)
    for s in (-1, 1):
        box((s * half, (y0 + y1) / 2, (f + top) / 2), (0.1, y1 - y0, top - f), "window", bevel=0)
        for k in range(6):
            box((s * half, y0 + 0.05 + k * (y1 - y0 - 0.1) / 5, (f + top) / 2), (0.16, 0.1, top - f), "dark", bevel=0)
    box((0, y1, (f + top) / 2), (2 * half, 0.1, top - f), "dark", bevel=0)
    # a thin roof that reaches over the terrace, wood underneath
    box((0, 6.95, top + 0.08), (2 * half + 1.0, 10.5, 0.2), "dark", bevel=0.01)
    box((0, 2.35, top - 0.03), (2 * half + 0.9, 1.25, 0.03), "planks", bevel=0)
    for x in (-half - 0.2, -half / 3, half / 3, half + 0.2):
        box((x, 1.95, (z + top) / 2), (0.1, 0.1, top - z - 0.02), "dark", bevel=0)
    # machines nobody is supposed to see
    for (x, y) in ((-3.5, 7.5), (0.5, 9.0)):
        box((x, y, top + 0.6), (2.0, 1.3, 0.85), "steel", bevel=0.02)
        for dx in (-0.5, 0.5):
            cyl((x + dx, y, top + 1.05), 0.36, 0.08, "black", seg=12, bevel=0)
    for (x, y, h) in ((3.5, 6.5, 0.8), (4.1, 6.5, 0.6)):
        cyl((x, y, top + 0.15 + h / 2), 0.13, h, "steel", seg=10, bevel=0)
    # the terrace: planters along the parapet, a rail, two trees
    for i, x in enumerate((-6.3, -3.9, 3.0, 5.6)):
        box((x, 0.62, z + 0.38), (1.9, 0.5, 0.62), "dark", bevel=0.01)
        for k in range(4):
            bush(x - 0.7 + k * 0.47, 0.6, z + 0.72, 0.3 + 0.05 * ((i + k) % 3), 2 - k % 2, i * 4 + k)
    limb((-7.6, 0.36, z + 1.15), (7.6, 0.36, z + 1.15), 0.025, "dark", seg=6, joint=False)
    for k in range(9):
        limb((-7.6 + k * 1.9, 0.36, z + 0.5), (-7.6 + k * 1.9, 0.36, z + 1.15), 0.018, "dark", seg=6, joint=False)
    for i, x in enumerate((-7.1, 7.0)):
        cyl((x, 1.4, z + 0.35), 0.3, 0.6, "stone", r2=0.4, seg=12, bevel=0)
        limb((x, 1.4, z + 0.6), (x + 0.08, 1.4, z + 1.5), 0.045, "planks", seg=6, joint=False)
        for k in range(7):
            a = k * 2.4 + i
            r = 0.42 * (k > 0)
            sphere((x + 0.08 + r * math.cos(a), 1.4 + r * math.sin(a), z + 1.55 + 0.09 * k), 0.36 - 0.02 * k, "foliage" if k % 3 else "foliage_dark", seg=7, scale=(1, 1, 0.8))
    for x in (-1.4, 0.9):  # two long chairs
        box((x, 1.7, z + 0.3), (0.6, 1.1, 0.07), "paper", bevel=0)
        box((x, 2.4, z + 0.52), (0.6, 0.62, 0.07), "paper", bevel=0, rot=(0.8, 0, 0))
        for dy in (1.3, 2.1):
            box((x, dy, z + 0.17), (0.5, 0.05, 0.2), "dark", bevel=0)


# ---------------------------------------------------------------- what is in a gym

def bench(x, y, turn=0.0, long=1.25, h=0.47, pad="black", legs="gym_lime"):
    """A weight bench along X before it is turned; h is the top of its pad."""
    with kit.placed(x, y, 0, turn):
        box((0, 0, h - 0.045), (long, 0.32, 0.09), pad, bevel=0.025)
        box((0, 0, h - 0.12), (long - 0.15, 0.08, 0.06), legs, bevel=0)
        for s in (-1, 1):
            box((s * (long / 2 - 0.2), 0, (h - 0.12) / 2), (0.07, 0.07, h - 0.12), legs, bevel=0)
            box((s * (long / 2 - 0.2), 0, 0.045), (0.08, 0.56, 0.05), legs, bevel=0)


def barbell(x, y, z, plates=("tape_red", "gym_lime", "black"), w=2.0):
    """A bar along X with plates at both ends, the biggest inside."""
    limb((x - w / 2, y, z), (x + w / 2, y, z), 0.016, "steel", seg=6, joint=False)
    for s in (-1, 1):
        for k, m in enumerate(plates):
            cyl((x + s * (w / 2 - 0.36 + k * 0.075), y, z), 0.225 - 0.04 * k, 0.06, m, axis="X", seg=16, bevel=0.012)
        cyl((x + s * (w / 2 - 0.36 + len(plates) * 0.075), y, z), 0.035, 0.05, "steel", axis="X", seg=6, bevel=0)


def bench_press(x, y, plates=("tape_red", "gym_lime", "black")):
    """The bench stands along Y with its head at the back; the bar lies over it."""
    bench(x, y, math.pi / 2)
    for s in (-1, 1):
        box((x + s * 0.5, y + 0.5, 0.55), (0.07, 0.07, 1.1), "gym_lime", bevel=0)
        box((x + s * 0.5, y + 0.45, 0.04), (0.08, 0.6, 0.06), "gym_lime", bevel=0)
        box((x + s * 0.5, y + 0.42, 1.04), (0.05, 0.14, 0.04), "steel", bevel=0)
    box((x, y + 0.53, 0.3), (1.0, 0.05, 0.07), "gym_lime", bevel=0)
    if plates is not None:
        barbell(x, y + 0.42, 1.08, plates)


def dumbbell(x, y, z, r=0.07, m="black", long=0.3, end="gym_lime"):
    """Two six-sided heads and a handle, along Y; z is what it lies on. `end`: the colour that tells its weight."""
    for k in (-1, 1):
        cyl((x, y + k * long * 0.33, z + r), r, long * 0.32, m, axis="Y", seg=6, bevel=0)
    box((x, y, z + r), (0.03, long * 0.4, 0.03), "steel", bevel=0)
    box((x, y - long * 0.49 - 0.004, z + r), (r * 0.9, 0.008, r * 0.5), end, bevel=0)


def kettlebell(x, y, z=0.0, r=0.12, m="black"):
    sphere((x, y, z + r * 0.92), r, m, seg=10, scale=(1, 1, 0.92))
    pts = [(-0.62, 1.5), (-0.55, 2.2), (0.55, 2.2), (0.62, 1.5)]
    for (a, b), (c, d) in zip(pts, pts[1:]):
        limb((x + a * r, y, z + b * r), (x + c * r, y, z + d * r), r * 0.15, m, seg=6)


def dumbbell_rack(x, y, w=3.2, full=1.0):
    """Three sloping shelves of dumbbells, heavier towards the floor; `full`: the share that is still there."""
    for s in (-1, 1):
        box((x + s * (w / 2 - 0.04), y + 0.1, 0.72), (0.07, 0.08, 1.44), "gym_lime", bevel=0)
        box((x + s * (w / 2 - 0.04), y - 0.02, 0.04), (0.08, 0.6, 0.07), "gym_lime", bevel=0)
    for j, z in enumerate((0.36, 0.82, 1.28)):
        for dy in (-0.11, 0.11):
            box((x, y + dy - 0.02, z + dy * 0.35), (w - 0.1, 0.05, 0.05), "dark", bevel=0)
        r = 0.095 - 0.018 * j
        n = int((w - 0.3) / (2 * r + 0.075))
        for k in range(n):
            if (k * 7 + j * 5) % n < full * n - 1e-6:
                with leaning(x - w / 2 + 0.2 + (k + 0.5) * (w - 0.4) / n, y - 0.02, z + 0.028, 0.34):
                    dumbbell(0, 0, 0, r, "black", 0.34, ("gym_lime", "tape_red", "white")[j])


def treadmill(x, y, trim="gym_lime", screen="glow_cyan", console=True):
    """A treadmill whose runner looks to -Y: 0.85 x 1.9 m, the belt is at 0.22."""
    box((x, y + 0.05, 0.11), (0.84, 1.8, 0.14), "dark", bevel=0.02)
    box((x, y + 0.1, 0.196), (0.54, 1.68, 0.04), "black", bevel=0)
    for s in (-1, 1):
        box((x + s * 0.345, y + 0.05, 0.2), (0.14, 1.8, 0.05), "steel", bevel=0.01)
        limb((x + s * 0.37, y - 0.7, 0.16), (x + s * 0.37, y - 0.82, 1.22), 0.035, "steel", seg=8, joint=False)
        limb((x + s * 0.37, y - 0.79, 1.0), (x + s * 0.37, y - 0.2, 0.98), 0.024, "black", seg=8)
    box((x, y - 0.72, 0.24), (0.8, 0.36, 0.2), "dark", bevel=0.04)
    box((x, y - 0.905, 0.25), (0.6, 0.02, 0.05), trim, bevel=0)
    if not console:
        return
    box((x, y - 0.8, 1.3), (0.86, 0.09, 0.4), "black", bevel=0.03, rot=(-0.3, 0, 0))
    box((x, y - 0.852, 1.31), (0.62, 0.02, 0.07), trim, bevel=0, rot=(-0.3, 0, 0))
    if screen:
        box((x, y - 0.748, 1.315), (0.5, 0.012, 0.24), screen, bevel=0, rot=(-0.3, 0, 0))


def punch_bag(x, y, z=3.24, name=None):
    """A red bag that hangs from (x, y, z); with a `name` it swings."""
    @contextmanager
    def still():
        yield
    box((x, y, z), (0.3, 0.3, 0.05), "dark", bevel=0)
    with part(f"move_nod_{name}", (x, y, z)) if name else still():
        limb((x, y, z), (x, y, 2.35), 0.014, "steel", seg=5, joint=False)
        for k in range(4):
            a = k * math.tau / 4 + 0.78
            limb((x, y, 2.35), (x + 0.16 * math.cos(a), y + 0.16 * math.sin(a), 2.06), 0.01, "steel", seg=5, joint=False)
        cyl((x, y, 1.45), 0.19, 1.24, "tape_red", seg=18, bevel=0.03)
        for zz in (0.95, 1.95):
            cyl((x, y, zz), 0.196, 0.12, "black", seg=18, bevel=0)
        kit.letters("MY BOARD", (x, y - 0.2, 1.52), 0.12, "white", "tall", deep=0.004, wide=0.24)


def towels(x, y, w=2.2, colours=("white", "gym_towel", "gym_lime"), full=1.0):
    """A shelf of rolled towels against a wall (its middle at y)."""
    for j, z in enumerate(kit.shelves(x, y, w, 1.9, 4, "wood", 0.36, back="dark")[:-1]):
        n = int(w / 0.22)
        for k in range(n):
            if (k * 5 + j * 3) % n < full * n - 1e-6:
                cx = x - w / 2 + 0.06 + (k + 0.5) * (w - 0.12) / n
                cyl((cx, y - 0.03, z + 0.09), 0.09, 0.32, colours[(j + k // 3) % len(colours)], axis="Y", seg=8, bevel=0)
                if k % 2 == 0 and j < 3:
                    cyl((cx + 0.1, y - 0.03, z + 0.245), 0.085, 0.32, colours[(j + k // 3) % len(colours)], axis="Y", seg=8, bevel=0)


def emblem(x, z, y, m="gym_lime", s=1.0):
    """A dumbbell for a sign, side on."""
    box((x, y, z), (0.8 * s, 0.03, 0.07 * s), m, bevel=0)
    for k in (-1, 1):
        box((x + k * 0.26 * s, y, z), (0.1 * s, 0.04, 0.46 * s), m, bevel=0.01)
        box((x + k * 0.38 * s, y, z), (0.08 * s, 0.04, 0.3 * s), m, bevel=0.01)


def width(words, size, font):
    o = kit.letters(words, (0, 0, 0), size, "black", font)
    bpy.context.view_layer.update()
    w = o.dimensions.x
    bpy.data.objects.remove(o)
    return w


def old_letters(words, c, size, m, scar, font, gone=(), slipped=()):
    """A sign that has lost letters: the ones in `gone` (places in the word) leave a mark, the `slipped` hang by a screw."""
    left = c[0] - width(words, size, font) / 2
    for i, ch in enumerate(words):
        if ch == " ":
            continue
        w = width(ch, size, font)
        x = left + width(words[: i + 1], size, font) - w / 2
        if i in gone or i in slipped:
            kit.letters(ch, (x, c[1] + 0.006, c[2]), size, scar, font, deep=0.004)
        if i in gone:
            continue
        o = kit.letters(ch, (x, c[1] - (0.02 if i in slipped else 0), c[2] - (0.13 if i in slipped else 0)), size, m, font)
        if i in slipped:
            o.rotation_euler[1] = 0.32


# ---------------------------------------------------------------- robots

LYING = Matrix(((0, 0, -1, 0), (1, 0, 0, 0), (0, -1, 0, 0), (0, 0, 0, 1)))  # on its back, the head towards -X


def rod(a, b, ra, rb, m):
    """A robot's limb with its joint at b."""
    limb(a, b, ra, m, seg=8, joint=False)
    sphere(b, rb * 1.12, "dark", seg=6)


def gym_robot(arms, legs, eyes="glow_cyan", chest="glow_green", head=True):
    """A robot 1.7 m tall that stands at the origin and looks to -Y. arms, legs: for left (-X) and right the
    places of (elbow, hand) and (knee, ankle), as (dx, y, z), dx outwards from the shoulder or hip; None leaves it out."""
    box((0, 0, 0.86), (0.31, 0.2, 0.15), "dark", bevel=0.04)
    cyl((0, 0, 0.96), 0.09, 0.12, "dark", seg=10, bevel=0)
    box((0, 0, 1.19), (0.4, 0.24, 0.42), "white", bevel=0.05)
    box((0, -0.121, 1.23), (0.24, 0.016, 0.18), "black", bevel=0.005)
    box((0, -0.132, 1.23), (0.14, 0.01, 0.035), chest, bevel=0)
    if head:
        cyl((0, 0, 1.44), 0.045, 0.1, "dark", seg=8, bevel=0)
        box((0, 0, 1.58), (0.25, 0.22, 0.21), "white", bevel=0.05)
        box((0, -0.107, 1.59), (0.205, 0.014, 0.1), "black", bevel=0.004)
        for s in (-1, 1):
            box((s * 0.05, -0.117, 1.59), (0.05, 0.01, 0.05 if eyes == "glow_cyan" else 0.014), eyes, bevel=0)
            cyl((s * 0.13, 0, 1.58), 0.05, 0.03, "dark", axis="X", seg=8, bevel=0)
    for s, arm, leg in ((-1, arms[0], legs[0]), (1, arms[1], legs[1])):
        if arm:
            sh = (s * 0.245, 0, 1.33)
            el, ha = ((s * (0.245 + p[0]), p[1], p[2]) for p in arm)
            sphere(sh, 0.065, "dark", seg=6)
            rod(sh, el, 0.045, 0.04, "white")
            rod(el, ha, 0.036, 0.03, "dark")
        if leg:
            robot_leg(s * 0.1, 0, 0.84, *((s * (0.1 + p[0]), p[1], p[2]) for p in leg))


def robot_leg(x, y, z, knee, ankle, tip=0.0):
    rod((x, y, z), knee, 0.07, 0.055, "white")
    rod(knee, ankle, 0.05, 0.04, "dark")
    d = math.atan2(ankle[1] - knee[1], knee[2] - ankle[2])  # the foot stands square on the shin
    fy, fz = -math.cos(d) * 0.05 + math.sin(d) * 0.05, -math.sin(d) * 0.05 - math.cos(d) * 0.05
    box((ankle[0], ankle[1] + fy, ankle[2] + fz), (0.1, 0.25, 0.07), "dark", bevel=0.02, rot=(d + tip, 0, 0))


def runner(x, y, z, name):
    """A robot in mid-stride that looks to -Y; its body bobs, its legs swing against each other."""
    with part(f"move_bob_{name}", (x, y, z + 0.85)):
        with leaning(x, y, z, 0.1):
            gym_robot([((0.05, 0.2, 1.12), (0.0, -0.02, 0.98)), ((0.05, -0.12, 1.08), (-0.03, -0.32, 1.2))], (None, None), eyes="glow_cyan")
        h = z + 0.86
        with part(f"move_nod_{name}_l", (x - 0.1, y, h)):
            robot_leg(x - 0.1, y, h, (x - 0.1, y - 0.3, h - 0.27), (x - 0.1, y - 0.2, h - 0.66))
        # the other one is turned around, and so swings the other way: it is modelled back to front
        with turned(x + 0.1, y), part(f"move_nod_{name}_r", (x + 0.1, y, h)):
            rod((x + 0.1, y, h), (x + 0.1, y + 0.0, h - 0.4), 0.07, 0.055, "white")
            rod((x + 0.1, y, h - 0.4), (x + 0.1, y - 0.36, h - 0.55), 0.05, 0.04, "dark")
            box((x + 0.1, y - 0.43, h - 0.5), (0.1, 0.07, 0.25), "dark", bevel=0.02, rot=(-0.4, 0, 0))


def patient(x, y, charge, cable_to, eyes="gym_lime", crossed=False, up=0.0):
    """A robot on its back on a bench along X, its head towards -X, plugged into what stands at cable_to.
    `up`: the height of the floor under the bench."""
    with kit.placed(z=up):
        bench(x, y, long=1.35)
    arms = [((0.03, -0.12, 1.06), (-0.14, -0.17, 0.98))] * 2 if crossed else [((0.1, 0.02, 1.07), (0.12, 0.14, 0.86)), ((0.03, -0.12, 1.06), (-0.14, -0.17, 1.0))]
    legs = [((0.05, -0.02, 0.44), (0.05, 0.36, 0.4)), ((0.05, -0.02, 0.44), (0.05, 0.36, 0.38))]
    with leaning(x + 1.18, y, up + 0.6, m=LYING):
        gym_robot(arms, legs, eyes=eyes, chest=charge)
    a = (x - 0.05, y + 0.02, up + 0.735)
    cyl((a[0], a[1], a[2]), 0.035, 0.07, "gym_lime", seg=8, bevel=0)
    cable((a[0], a[1], a[2] + 0.03), cable_to, 0.12, 6, 0.016, "gym_lime")


def charging_stand(x, y, percent, share, m="glow_green"):
    """A post 1.75 m high with a screen towards -Y that says how full somebody is."""
    box((x, y, 0.03), (0.46, 0.4, 0.06), "dark", bevel=0.01)
    box((x, y, 0.88), (0.36, 0.22, 1.68), "white", bevel=0.04)
    box((x, y - 0.112, 1.32), (0.28, 0.014, 0.62), "black", bevel=0.005)
    n = 6
    for k in range(n):
        if k < round(share * n):
            box((x, y - 0.122, 1.08 + k * 0.05), (0.2, 0.01, 0.036), m, bevel=0)
    kit.letters(percent, (x, y - 0.124, 1.5), 0.13, "white", "plain", deep=0.002, wide=0.24)
    box((x, y, 1.75), (0.38, 0.24, 0.035), m, bevel=0)
    cyl((x + 0.19, y, 0.98), 0.05, 0.05, "black", axis="X", seg=8, bevel=0)


# ---------------------------------------------------------------- the tenants

def gym_front(sign=True):
    kit.shopfront(-7, 7, door=-3.4, y=0.12, h=3.25, frame="dark", riser="dark", door_w=1.1)
    box((0, -0.07, 3.72), (14, 0.14, 0.84), "black", bevel=0.01)
    for z in (3.325, 4.115):
        box((0, -0.15, z), (14, 0.03, 0.045), "gym_lime", bevel=0)
    if sign:
        kit.letters("SWEAT EQUITY", (0, -0.152, 3.7), 0.78, "gym_lime", "tall", deep=0.03)
    for s in (-1, 1):
        emblem(s * 4.4, 3.72, -0.15, "white", 1.1)


def mural(words, x, z, size, m, y=3.155, font="tall", wide=None):
    kit.letters(words, (x, y, z), size, m, font, deep=0.004, wide=wide)


def people():
    kit.shop_room(-7, 7, floor="rubber", walls="plaster")
    gym_front()
    box((0, 3.15, 1.0), (13.9, 0.02, 0.1), "gym_lime", bevel=0)
    mural("NO PAIN. NO EXIT.", 2.2, 2.2, 1.0, "black", wide=8.6)
    towels(-5.4, 2.9)
    punch_bag(-5.1, 1.15, name="bag")
    for i, x in enumerate((-1.75, 0.0, 1.75)):
        treadmill(x, 1.35)
    bench_press(4.7, 1.1)
    dumbbell_rack(4.7, 2.85, 4.0)
    for k, r in enumerate((0.14, 0.125, 0.11)):
        kettlebell(6.45, 0.75 + k * 0.4, 0.045, r, ("gym_lime", "tape_red", "black")[k])
    kit.poster("FIRST\nMONTH\nFREE*", 6.3, 1.9, 1.0, 1.15, "black", "gym_lime", y=0.105, size=0.34)
    kit.letters("*VESTS OVER 4 YEARS", (6.3, 0.092, 1.42), 0.13, "white", "tall", deep=0.002, wide=0.9)
    kit.poster("LEAVE YOUR\nLAPTOP\nAT THE DOOR", -6.35, 1.75, 1.0, 1.1, "gym_lime", "black", y=0.105, size=0.27)
    kit.sandwich_board(-2.4, -1.05, "TODAY:\nLEGS\n(SORRY)", ink="gym_lime", font="tall")
    # a tyre, for those who pay to turn it over
    torus((5.5, -0.85, 0.15), 0.42, 0.15, "rubber", seg=20, sides=8)
    for k in range(20):
        a = k * math.tau / 20
        box((5.5 + 0.555 * math.cos(a), -0.85 + 0.555 * math.sin(a), 0.15), (0.05, 0.07, 0.2), "rubber", bevel=0, rot=(0, 0, a))
    kit.solid(4.92, 6.08, -1.43, -0.27, 0.3)
    kettlebell(4.45, -0.7, 0, 0.15, "gym_lime")
    kettlebell(4.1, -0.62, 0, 0.12, "black")
    kit.solid(3.97, 4.6, -0.85, -0.5, 0.35)
    kit.blade_sign("GYM", -6.8, 3.55, "gym_lime", "black", y=-0.14, w=0.75, h=0.6, font="tall")
    kit.person(0.0, 1.45, 0.0, z=0.22)
    kit.person(4.7, 2.25)


def closing():
    kit.shop_room(-7, 7, floor="rubber", walls="plaster", rows=1)
    gym_front(sign=False)
    old_letters("SWEAT EQUITY", (0, -0.152, 3.7), 0.78, "gym_lime", "rubber", "tall", gone=(8, 9), slipped=(4,))
    box((0, 3.15, 1.0), (13.9, 0.02, 0.1), "gym_lime", bevel=0)
    mural("NO PAIN. NO EXIT.", 2.2, 2.2, 1.0, "black", wide=8.6)
    towels(-5.4, 2.9, full=0.12)
    treadmill(0.0, 1.35, screen=None)
    kit.board("OUT OF ORDER\nSO ARE WE", (0, 0.42, 1.34), 0.8, 0.52, "paper", "black", "tall", size=0.19, y_deep=0.012)
    dumbbell_rack(4.7, 2.85, 4.0, full=0.14)
    bench_press(4.7, 1.1, plates=("black",))
    # where the other treadmills stood
    for x in (-1.75, 1.75):
        for s in (-1, 1):
            box((x + s * 0.4, 1.4, 0.048), (0.06, 1.8, 0.004), "white", bevel=0)
    # the bag has been taken down
    with leaning(-6.0, 1.3, 0.23, math.pi / 2, 1.2):
        cyl((0, 0, 0), 0.19, 1.24, "tape_red", seg=16, bevel=0.03)
        for zz in (-0.5, 0.5):
            cyl((0, 0, zz), 0.196, 0.12, "black", seg=16, bevel=0)
    box((4.5, 0.02, 1.95), (3.2, 0.05, 1.4), "tape_red", bevel=0)
    kit.letters("CLOSING DOWN", (4.5, -0.01, 2.3), 0.58, "white", "tall", deep=0.004, wide=2.95)
    kit.letters("ALL WEIGHTS MUST GO", (4.5, -0.01, 1.82), 0.34, "white", "tall", deep=0.004, wide=2.9)
    kit.letters("(BRING A FRIEND)", (4.5, -0.01, 1.47), 0.24, "white", "tall", deep=0.004)
    kit.poster("LIFETIME MEMBERS:\nWE MEANT\nOUR LIFETIME", -5.45, 1.75, 1.75, 1.2, "paper", "black", y=0.105, font="tall", size=0.27)
    kit.poster("ACQUIRED!", -1.75, 1.95, 1.4, 0.5, "sticky", "black", y=0.105, size=0.34)
    # what is free if you can lift it
    kit.sandwich_board(-2.4, -1.05, "FREE\nIF YOU CAN\nLIFT IT", ink="sticky", font="tall")
    for k, m in enumerate(("tape_red", "black", "black", "gym_lime")):
        cyl((-0.62, -0.75, 0.03 + k * 0.062), 0.225 - 0.02 * k, 0.058, m, seg=18, bevel=0.012)
        cyl((-0.62, -0.75, 0.255), 0.03, 0.01, "steel", seg=8, bevel=0)
    kettlebell(-0.1, -0.7, 0, 0.15, "black")
    kit.solid(-0.85, 0.06, -0.98, -0.52, 0.35)
    for (x, y, z, s, a) in ((5.1, -0.75, 0, 0.62, 0.15), (5.95, -0.7, 0, 0.55, -0.2), (5.2, -0.72, 0.62, 0.45, 0.4)):
        box((x, y, z + s / 2), (s, s, s), "cardboard", bevel=0.01, rot=(0, 0, a))
        box((x, y, z + s + 0.002), (s, 0.07, 0.004), "tape_red", bevel=0, rot=(0, 0, a))
    kit.solid(4.72, 6.3, -1.12, -0.37, 1.07)
    kit.person(1.9, 1.9)
    kit.person(-2.6, -0.95, 2.6)


def ai():
    kit.shop_room(-7, 7, floor="rubber", walls="white", light="glow_cool", rows=3)
    kit.shopfront(-7, 7, door=-3.4, y=0.12, h=3.25, frame="white", riser="white", door_w=1.1)
    kit.fascia("", -7, 7, 3.3, "black", "white", h=0.84)
    kit.letters("RECHARGE", (0.35, -0.152, 3.72), 0.8, "glow_green", "tech", deep=0.03, wide=7.0)
    battery(-4.35, 3.72, -0.15)
    kit.letters("a gym for those\nwho never sweat", (5.5, -0.152, 3.72), 0.25, "white", "plain", deep=0.004, wide=2.5)
    mural("LEG DAY IS NOW A FIRMWARE UPDATE", 3.6, 2.5, 0.49, "black", wide=6.6)
    box((0, 3.14, 1.06), (13.9, 0.03, 2.05), "dark", bevel=0)
    box((0, 3.13, 2.11), (13.9, 0.05, 0.05), "glow_green", bevel=0)
    # the same benches, three patients
    for i, (x, pct, share, m) in enumerate(((1.75, "87%", 0.87, "glow_green"), (4.1, "34%", 0.34, "glow_amber"), (6.3, "100%", 1.0, "glow_green"))):
        sx, sy = x - 1.02, 1.95
        box((x - 0.02, 1.1, 0.19), (2.05, 0.95, 0.3), "dark", bevel=0.01)
        box((x - 0.02, 0.62, 0.29), (2.0, 0.02, 0.035), m, bevel=0)
        charging_stand(sx, sy, pct, share, m)
        patient(x - 0.1, 1.1, m, (sx + 0.2, sy - 0.02, 0.98), eyes=m, crossed=i == 1, up=0.34)
        box((sx, 3.11, 0.55), (0.24, 0.04, 0.24), "white", bevel=0.01)
        cable((sx, 3.09, 0.55), (sx, sy + 0.12, 0.2), 0.12, 5, 0.022, "black")
    with part("move_blink_lights", (0, 2, 1.85)):
        for x in (1.75, 4.1, 6.3):
            sphere((x - 1.02, 1.95, 1.82), 0.055, "glow_amber", seg=8)
    # one of them runs, and has not been asked why
    treadmill(-1.95, 1.4, console=False)
    runner(-1.95, 1.5, 0.27, "run")
    box((-1.95, 3.1, 2.48), (2.6, 0.05, 0.74), "black", bevel=0.01)
    kit.letters("DISTANCE: 41,206 KM", (-1.95, 3.065, 2.63), 0.2, "glow_green", "tech", deep=0.002, wide=2.35)
    kit.letters("REASON: NONE FOUND", (-1.95, 3.065, 2.33), 0.2, "glow_amber", "tech", deep=0.002, wide=2.35)
    price_list(-5.45, 1.85)
    # fresh batteries where the towels were
    for j, z in enumerate(kit.shelves(-5.4, 2.9, 2.2, 1.9, 4, "steel", 0.36, back="dark")[:-1]):
        for k in range(6):
            x = -6.3 + k * 0.36
            box((x, 2.88, z + 0.15), (0.24, 0.24, 0.3), "white", bevel=0)
            box((x, 2.755, z + 0.15), (0.05, 0.01, 0.2), "glow_green" if (j * 2 + k) % 5 else "glow_amber", bevel=0)
    kit.sandwich_board(0.45, -1.05, "SILENCE\nCO-WORKERS\nCHARGING", m="white", ink="black", font="tall")
    street_charger(6.1, -0.75)
    kit.person(-4.9, -1.1, 2.9)


def battery(x, z, y, w=1.3, h=0.56, m="glow_green"):
    """The sign of a battery, nearly full."""
    for s in (-1, 1):
        box((x, y, z + s * (h / 2 - 0.03)), (w, 0.04, 0.06), "white", bevel=0)
        box((x + s * (w / 2 - 0.03), y, z), (0.06, 0.04, h - 0.12), "white", bevel=0)
    box((x + w / 2 + 0.05, y, z), (0.09, 0.04, h * 0.45), "white", bevel=0)
    for k in range(4):
        if k < 3:
            box((x - w / 2 + 0.215 + k * 0.29, y, z), (0.22, 0.03, h - 0.24), m, bevel=0)


def price_list(x, z):
    """In the window, by the kilowatt hour."""
    y = 0.09
    box((x, y, z), (2.3, 0.05, 1.5), "black", bevel=0.01)
    kit.letters("PRICE LIST", (x, y - 0.03, z + 0.56), 0.24, "glow_green", "tech", deep=0.002, wide=2.0)
    for k, (what, kwh) in enumerate((("POWER NAP", "0.5 kWh"), ("FULL BODY", "2.4 kWh"), ("DEEP CYCLE", "9.0 kWh"), ("SPOTTER", "0.1 kWh"), ("TOWEL", "WHY"))):
        zz = z + 0.27 - k * 0.21
        kit.letters(what, (x - 1.02, y - 0.03, zz), 0.199, "white", "narrow", 0.004, "LEFT")
        kit.letters(kwh, (x + 0.28, y - 0.03, zz), 0.199, "glow_amber" if kwh == "WHY" else "glow_green", "narrow", 0.004, "LEFT")


def street_charger(x, y):
    """A charging post on the pavement, with its plug hung up."""
    box((x, y, 0.04), (0.6, 0.45, 0.08), "dark", bevel=0.015)
    box((x, y, 0.85), (0.46, 0.3, 1.56), "white", bevel=0.05)
    box((x, y - 0.153, 1.25), (0.36, 0.014, 0.5), "black", bevel=0.005)
    kit.letters("TIP YOUR\nCABLE", (x, y - 0.164, 1.33), 0.12, "glow_green", "plain", deep=0.002, wide=0.31)
    for k in range(3):
        box((x - 0.1 + k * 0.1, y - 0.162, 1.09), (0.07, 0.01, 0.07), "glow_amber", bevel=0)
    box((x + 0.25, y - 0.02, 1.05), (0.06, 0.1, 0.2), "black", bevel=0.01)
    cable((x + 0.28, y - 0.02, 0.98), (x + 0.24, y - 0.05, 0.4), -0.0, 1, 0.018, "gym_lime")
    kit.solid(x - 0.3, x + 0.31, y - 0.23, y + 0.23, 1.65)


MODELS = {
    "row_gym": ("former warehouse of pale brick and bolted steel with loft windows, a hoist and a glass roof floor, 16 m wide", house),
    "row_gym_people": ("shop floor: a gym with treadmills in the window, weights and a punch bag", people),
    "row_gym_closing": ("shop floor: the gym's last weeks, most of its weights sold", closing),
    "row_gym_ai": ("shop floor: robots charging on gym benches, one running on a treadmill", ai),
}
