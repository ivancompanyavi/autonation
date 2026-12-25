"""The Garage: wall bays, columns, roof, lamps and the props along the walls (built by build.py).

Where each piece stands is `crates/client/src/room.rs`. A wall piece's origin is on the floor, in the
middle of its 8 m bay, on the wall's inner face; its front (-Y) looks into the room. A prop's origin is
the centre of its footprint and its back is towards +Y.
"""
import math
import random

from shapes import (bollard, box, cable, cyl, drum, flange, gauge, limb, pipe, sphere, text, torus, valve)

BAY = 8.0
ROOF = 14.3
W0, W1 = 5.0, 10.4   # the window's sill and head
HALF = 3.2           # half its width


# ---------------------------------------------------------------- walls

def _base(x0, x1):
    """Concrete plinth, brick to 4 m and a steel band on top, between x0 and x1."""
    c, w = (x0 + x1) / 2, x1 - x0
    box((c, 0.24, 0.25), (w, 0.60, 0.5), "concrete", bevel=0.02)
    box((c, 0.30, 2.25), (w, 0.52, 3.5), "brick", bevel=0)
    box((c, 0.24, 4.1), (w, 0.62, 0.22), "teal", bevel=0.02)


def _girts(zs, x0=-4.0, x1=4.0):
    for z in zs:
        box(((x0 + x1) / 2, -0.01, z), (x1 - x0, 0.12, 0.16), "steel", bevel=0.01)


def _services():
    """What runs along every wall: a cable tray, conduits and a sprinkler pipe."""
    box((0, -0.16, 4.62), (BAY, 0.3, 0.02), "steel", bevel=0)
    for y in (-0.31, -0.01):
        box((0, y, 4.66), (BAY, 0.015, 0.1), "steel", bevel=0)
    for k, m in enumerate(("black", "jacket_blue", "black", "jacket_yellow", "black")):
        cyl((0, -0.27 + k * 0.05, 4.655), 0.02, BAY, m, axis="X", seg=8, bevel=0)
    for x in (-2.0, 2.0):
        box((x, -0.16, 4.52), (0.05, 0.34, 0.16), "dark", bevel=0)
    cyl((0, -0.12, 3.72), 0.045, BAY, "steel", axis="X", seg=10, bevel=0)
    cyl((0, -0.12, 3.58), 0.03, BAY, "steel", axis="X", seg=10, bevel=0)
    for x in (-3.0, -1.0, 1.0, 3.0):
        box((x, -0.06, 3.65), (0.05, 0.16, 0.26), "dark", bevel=0)
    cyl((0, -0.32, 11.3), 0.08, BAY, "pipe_red", axis="X", seg=14, bevel=0)
    flange((0.8, -0.32, 11.3), 0.08, "X", bolts=6)
    box((-2.4, -0.16, 11.42), (0.05, 0.4, 0.05), "dark", bevel=0)
    _eaves()


def _eaves():
    """Closes the joint between the wall and the roof."""
    box((0, 0.2, ROOF + 0.02), (BAY, 0.8, 0.34), "white", bevel=0.02)


def _upper(x0, x1, z0, z1):
    box(((x0 + x1) / 2, 0.26, (z0 + z1) / 2), (x1 - x0, 0.3, z1 - z0), "cladding", bevel=0)


def wall():
    """A bay with a tall steel window."""
    _base(-4, 4)
    _upper(-4, -HALF, 4.2, ROOF)
    _upper(HALF, 4, 4.2, ROOF)
    _upper(-HALF, HALF, 4.2, W0)
    _upper(-HALF, HALF, W1, ROOF)
    # frame, sill, mullions, glass
    for x in (-HALF, HALF):
        box((x, 0.2, (W0 + W1) / 2), (0.16, 0.5, W1 - W0 + 0.16), "dark", bevel=0.02)
    for z in (W0, W1):
        box((0, 0.2, z), (HALF * 2 + 0.16, 0.5, 0.16), "dark", bevel=0.02)
    box((0, 0.02, W0 - 0.1), (HALF * 2 + 0.4, 0.5, 0.06), "concrete", bevel=0.01)
    for k in range(1, 6):
        x = -HALF + k * 2 * HALF / 6
        box((x, 0.28, (W0 + W1) / 2), (0.14 if k == 3 else 0.08, 0.12, W1 - W0), "dark", bevel=0)
    for k in range(1, 5):
        z = W0 + k * (W1 - W0) / 5
        box((0, 0.28, z), (HALF * 2, 0.1, 0.13 if k == 3 else 0.08), "dark", bevel=0)
    box((0, 0.3, (W0 + W1) / 2), (HALF * 2, 0.012, W1 - W0), "glass", bevel=0)
    # one sash tilted open
    box((-HALF / 3 * 2 + 0.55, 0.12, W0 + 3.7), (1.0, 0.03, 0.05), "dark", bevel=0)
    _girts((12.6,))
    _services()


def wall_plain():
    """A bay without a window, for signs and tall things."""
    _base(-4, 4)
    _upper(-4, 4, 4.2, ROOF)
    _girts((6.2, 8.4, 10.4, 12.6))
    _services()


def wall_door():
    """A bay with a personnel door under an exit sign, a fire hose and a clock."""
    wall()
    box((0, -0.05, 1.3), (1.5, 0.12, 2.6), "dark", bevel=0.02)
    box((0, -0.1, 1.22), (1.2, 0.08, 2.36), "teal", bevel=0.02)
    box((0, -0.15, 1.75), (0.6, 0.02, 0.8), "window", bevel=0.01)
    limb((-0.45, -0.2, 1.05), (0.45, -0.2, 1.05), 0.025, "steel")
    box((0, -0.12, 2.95), (0.9, 0.12, 0.34), "dark", bevel=0.02)
    box((0, -0.185, 2.95), (0.82, 0.01, 0.27), "glow_green", bevel=0)
    text("EXIT", (0, -0.19, 2.95), 0.24, "white")
    box((1.7, -0.14, 1.35), (0.8, 0.24, 0.9), "red", bevel=0.03)
    torus((1.7, -0.3, 1.35), 0.26, 0.05, "black", axis="Y", seg=24)
    cyl((1.7, -0.3, 1.35), 0.1, 0.08, "steel", axis="Y")
    text("FIRE HOSE", (1.7, -0.27, 1.95), 0.13, "white")
    for x in (2.6, 2.9):
        cyl((x, -0.16, 0.75), 0.09, 0.55, "red", seg=16, bevel=0.03)
        cyl((x, -0.16, 1.08), 0.03, 0.12, "black", seg=10, bevel=0)
    cyl((-1.7, -0.1, 2.9), 0.36, 0.08, "dark", axis="Y", seg=32, bevel=0.01)
    cyl((-1.7, -0.145, 2.9), 0.32, 0.01, "paper", axis="Y", seg=32, bevel=0)
    limb((-1.7, -0.16, 2.9), (-1.7, -0.16, 3.13), 0.012, "black", seg=6, joint=False)
    limb((-1.7, -0.16, 2.9), (-1.54, -0.16, 2.84), 0.015, "black", seg=6, joint=False)
    for x in (-0.95, 0.95):
        bollard((x, -0.6))


def gate():
    """A bay with a 7 m wide, 6.2 m high roller gate, rolled up."""
    H = 6.2
    for (x0, x1) in ((-4, -3.5), (3.5, 4)):
        box(((x0 + x1) / 2, 0.24, H / 2), (x1 - x0, 0.64, H), "concrete", bevel=0.02)
        inner = x1 if x0 < 0 else x0
        s = 1 if x0 < 0 else -1
        box((inner - s * 0.1, -0.1, H / 2), (0.18, 0.12, H), "steel", bevel=0.01)
        box((inner - s * 0.24, -0.12, 1.0), (0.24, 0.1, 2.0), "hazard", bevel=0.01)
        cyl((x0 * 0.5 + x1 * 0.5 + s * 0.02, -0.55, 0.5), 0.11, 1.0, "yellow", seg=16, bevel=0.02)
        cyl((x0 * 0.5 + x1 * 0.5 + s * 0.02, -0.55, 0.75), 0.115, 0.14, "black", seg=16, bevel=0)
    _upper(-4, 4, H, ROOF)
    box((0, 0.24, H + 0.15), (BAY, 0.66, 0.3), "hazard", bevel=0.02)
    # the rolled-up door, its box, motor and chain
    cyl((0, -0.42, H + 0.95), 0.48, 7.1, "steel", axis="X", seg=28, bevel=0)
    for k in range(9):
        a = k * math.tau / 9
        cyl((0, -0.42 + 0.48 * math.cos(a), H + 0.95 + 0.48 * math.sin(a)), 0.03, 7.1, "steel", axis="X", seg=6, bevel=0)
    for k in range(3):
        box((0, 0.02, H + 0.1 - k * 0.14), (6.9, 0.05, 0.12), "steel", bevel=0.02)
    box((0, 0.02, H - 0.34), (6.9, 0.08, 0.1), "yellow", bevel=0.02)
    for x in (-3.65, 3.65):
        box((x, -0.35, H + 0.95), (0.14, 0.9, 1.2), "dark", bevel=0.02)
    box((3.35, -0.75, H + 0.5), (0.5, 0.4, 0.4), "teal", bevel=0.03)
    limb((3.55, -0.7, H + 0.3), (3.55, -0.7, 1.4), 0.012, "steel", seg=6, joint=False)
    box((3.72, -0.12, 1.45), (0.2, 0.1, 0.34), "yellow", bevel=0.01)
    for k, m in enumerate(("glow_green", "glow_red")):
        cyl((3.72, -0.18, 1.52 - k * 0.14), 0.035, 0.03, m, axis="Y", seg=12, bevel=0)
    # sign and warning light
    box((0, -0.02, 9.1), (5.2, 0.12, 1.1), "teal", bevel=0.03)
    text("SHIP IT", (0, -0.09, 9.1), 0.8, "white")
    _girts((10.4, 12.6))
    sphere((-3.2, -0.3, 7.9), 0.13, "glow_amber", seg=12)
    cyl((-3.2, -0.3, 7.75), 0.16, 0.1, "dark", seg=12)
    cyl((0, -0.32, 11.3), 0.08, BAY, "pipe_red", axis="X", seg=14, bevel=0)
    _eaves()


def post():
    """A steel column between two bays."""
    D, F = 0.42, 0.40
    box((0, -0.03, ROOF / 2), (F, 0.05, ROOF), "teal", bevel=0.01)
    box((0, -D + 0.02, ROOF / 2), (F, 0.05, ROOF), "teal", bevel=0.01)
    box((0, -D / 2, ROOF / 2), (0.04, D, ROOF), "teal", bevel=0)
    for z in (1.6, 4.1, 7.2, 10.3):
        for x in (-0.1, 0.1):
            box((x, -D / 2, z), (0.17, D - 0.06, 0.03), "teal", bevel=0)
    box((0, -D / 2 - 0.02, 0.03), (0.62, 0.62, 0.06), "steel", bevel=0.01)
    for x in (-0.24, 0.24):
        for y in (-0.44, -0.04):
            cyl((x, y, 0.09), 0.03, 0.07, "dark", seg=6, bevel=0)
    # wrapped in hazard tape up to the hip
    box((0, -D + 0.005, 0.85), (F + 0.02, 0.05, 1.0), "hazard", bevel=0.005)
    box((0, -D - 0.02, 2.3), (0.26, 0.03, 0.34), "white", bevel=0.005)


def corner():
    """A square column where two walls meet."""
    box((0, 0, ROOF / 2), (1.2, 1.2, ROOF), "white", bevel=0.03)
    box((0, 0, 0.25), (1.3, 1.3, 0.5), "concrete", bevel=0.03)
    box((0, 0, 1.0), (1.22, 1.22, 1.0), "hazard", bevel=0.02)


# ---------------------------------------------------------------- roof

def truss():
    """A 48 m roof truss, wall to wall, on two columns."""
    L = 48.0
    lo, hi = 12.0, 14.05
    for z in (lo, hi):
        for x in (-0.11, 0.11):
            box((x, 0, z), (0.12, L, 0.16), "white", bevel=0.01)
    n = 16
    for k in range(n + 1):
        y = -L / 2 + k * L / n
        box((0, y, (lo + hi) / 2), (0.1, 0.1, hi - lo), "white", bevel=0)
        if k < n:
            y2 = y + L / n
            a, b = ((0, y, lo), (0, y2, hi)) if k < n / 2 else ((0, y, hi), (0, y2, lo))
            limb(a, b, 0.05, "white", seg=8, joint=False)
        box((0, y, lo), (0.36, 0.34, 0.02), "steel", bevel=0)
    # knees down to the columns
    for s in (-1, 1):
        limb((0, s * (L / 2 - 0.4), 10.2), (0, s * (L / 2 - 3.0), lo), 0.08, "white", seg=8, joint=False)
    # a cable tray and conduit ride along the bottom chord
    box((0.32, 0, lo + 0.1), (0.26, L, 0.02), "steel", bevel=0)
    for k, m in enumerate(("black", "jacket_yellow", "black")):
        cyl((0.25 + k * 0.06, 0, lo + 0.135), 0.022, L, m, axis="Y", seg=6, bevel=0)


def _purlins(skip=False):
    for y in (-3.0, -1.0, 1.0, 3.0):
        if skip and abs(y) < 2:
            continue
        box((0, y, ROOF - 0.1), (BAY, 0.08, 0.2), "steel", bevel=0)


def roof():
    """8 x 8 m of roof deck on purlins."""
    box((0, 0, ROOF + 0.1), (BAY, BAY, 0.18), "cladding", bevel=0)
    _purlins()


def roof_skylight():
    """The same with a 4 m skylight across it."""
    g = 2.0
    for s in (-1, 1):
        box((0, s * (4 + g) / 2, ROOF + 0.1), (BAY, 4 - g, 0.18), "cladding", bevel=0)
        box((0, s * g, ROOF + 0.25), (BAY, 0.12, 0.6), "white", bevel=0)
    _purlins(skip=True)
    for k in range(9):
        x = -4 + k
        box((x, 0, ROOF + 0.42), (0.14 if k in (0, 4, 8) else 0.08, g * 2, 0.12), "white", bevel=0)
    for y in (-1.0, 0, 1.0):
        box((0, y, ROOF + 0.42), (BAY, 0.08, 0.1), "white", bevel=0)
    box((0, 0, ROOF + 0.5), (BAY, g * 2, 0.012), "glass", bevel=0)


def duct():
    """8 m of ventilation duct hanging under the trusses."""
    z, r = 11.05, 0.5
    cyl((0, 0, z), r, BAY, "steel", axis="X", seg=36, bevel=0)
    for k in range(9):
        cyl((-4 + k, 0, z), r + (0.05 if k % 4 == 0 else 0.015), 0.08 if k % 4 == 0 else 0.03, "steel", axis="X", seg=36, bevel=0)
    for x in (-2.0, 2.0):
        torus((x, 0, z), r + 0.02, 0.02, "dark", axis="X", seg=32, sides=6)
        limb((x, 0, z + r), (x, 0, ROOF - 0.1), 0.015, "dark", seg=6, joint=False)
    # a diffuser
    box((0, 0.42, z - 0.3), (1.5, 0.35, 0.35), "steel", bevel=0.02, rot=(0.7, 0, 0))
    for k in range(5):
        box((0, 0.5 + k * 0.035, z - 0.5 + k * 0.05), (1.3, 0.01, 0.05), "black", bevel=0)


def lamp():
    """A high-bay lamp on a rod from the truss; its light starts at 10.45 m."""
    limb((0, 0, 12.0), (0, 0, 11.1), 0.02, "dark", seg=8, joint=False)
    cable((0.0, 0.02, 12.0), (0.05, 0.02, 11.1), sag=-0.05, n=4, r=0.01)
    cyl((0, 0, 11.05), 0.13, 0.28, "dark", seg=20)
    for k in range(12):
        a = k * math.tau / 12
        box((0.15 * math.cos(a), 0.15 * math.sin(a), 11.02), (0.1, 0.012, 0.22), "dark", bevel=0, rot=(0, 0, a))
    cyl((0, 0, 10.75), 0.50, 0.36, "teal", seg=40, r2=0.14, bevel=0)
    cyl((0, 0, 10.56), 0.52, 0.04, "steel", seg=40, bevel=0)
    cyl((0, 0, 10.535), 0.45, 0.02, "glow_lamp", seg=40, bevel=0)


def sign():
    """The company name in neon on a rack, 21 m wide, over the lounge."""
    for z in (6.6, 9.4):
        box((0, -0.42, z), (20.6, 0.08, 0.08), "dark", bevel=0.01)
    for k in range(9):
        x = -10 + k * 2.5
        box((x, -0.24, 8.0), (0.08, 0.1, 3.1), "dark", bevel=0.01)
        box((x, -0.34, 6.6), (0.08, 0.22, 0.08), "dark", bevel=0)
        box((x, -0.34, 9.4), (0.08, 0.22, 0.08), "dark", bevel=0)
    text("AUTONATION", (0, -0.50, 8.05), 3.2, "white")
    text("AUTONATION", (0, -0.55, 8.05), 3.2, "glow_neon")
    # the board hangs from the rack, clear of the columns
    box((0, -0.46, 5.55), (9.6, 0.06, 0.85), "dark", bevel=0.02)
    for x in (-4.2, 0, 4.2):
        box((x, -0.42, 6.28), (0.05, 0.03, 0.64), "dark", bevel=0)
    text("DAYS SINCE LAST HALLUCINATION:", (-0.75, -0.50, 5.55), 0.42, "white")
    box((4.1, -0.51, 5.55), (0.62, 0.03, 0.66), "black", bevel=0.01)
    text("0", (4.1, -0.53, 5.55), 0.6, "glow_red")


# ---------------------------------------------------------------- props

def _crate(c, s, m="cardboard", turn=0.0):
    x, y, z = c
    w, d, h = s
    box((x, y, z + h / 2), s, m, bevel=0.012, rot=(0, 0, turn))
    box((x, y, z + h / 2), (0.06, d + 0.006, h + 0.006), "paper", bevel=0, rot=(0, 0, turn))


def _pallet(x, y, z=0.0):
    for k in range(6):
        box((x, y - 0.5 + k * 0.2, z + 0.13), (1.2, 0.14, 0.025), "wood", bevel=0)
    for dx in (-0.52, 0, 0.52):
        box((x + dx, y, z + 0.06), (0.1, 1.14, 0.1), "wood", bevel=0)
    return z + 0.145


def workbench():
    """Two workbenches with drawers, a vice, a pegboard of tools and a lamp."""
    for x in (-1.3, 1.3):
        box((x, 0.2, 0.9), (2.5, 1.0, 0.07), "wood", bevel=0.015)
        for sx in (-1.15, 1.15):
            for sy in (-0.22, 0.62):
                box((x + sx, sy, 0.44), (0.08, 0.08, 0.87), "teal", bevel=0.01)
        box((x, 0.2, 0.25), (2.3, 0.8, 0.04), "steel", bevel=0)
        box((x + 0.7, 0.15, 0.62), (0.75, 0.8, 0.5), "red" if x < 0 else "teal", bevel=0.02)
        for k in range(3):
            box((x + 0.7, -0.265, 0.45 + k * 0.17), (0.68, 0.02, 0.14), "steel", bevel=0.005)
            box((x + 0.7, -0.29, 0.49 + k * 0.17), (0.3, 0.03, 0.02), "dark", bevel=0)
    # pegboard and tools
    box((0, 1.1, 1.75), (5.0, 0.05, 1.5), "dark", bevel=0.01)
    for x in (-2.4, 0, 2.4):
        box((x, 1.15, 1.3), (0.06, 0.06, 2.6), "steel", bevel=0)
    rnd = random.Random(5)
    for k in range(16):
        x = -2.3 + k * 0.3
        h = 0.2 + rnd.random() * 0.28
        m = rnd.choice(("steel", "steel", "yellow", "red"))
        box((x, 1.05, 2.1), (0.035, 0.03, h), "steel", bevel=0.005)
        box((x, 1.04, 2.1 - h / 2 - 0.05), (0.05, 0.04, 0.14), m, bevel=0.01)
        if k % 3 == 0:
            box((x, 1.04, 2.1 + h / 2), (0.16, 0.05, 0.06), "steel", bevel=0.01)
    for k in range(9):
        box((-2.0 + k * 0.5, 1.0, 1.32), (0.36, 0.2, 0.16), ("jacket_blue", "yellow", "red")[k % 3], bevel=0.02)
    # on the bench: vice, monitor, soldering station, coils, mug
    box((-2.2, -0.15, 1.02), (0.2, 0.3, 0.16), "jacket_blue", bevel=0.02)
    cyl((-2.2, -0.36, 1.02), 0.02, 0.24, "steel", axis="Y", seg=8, bevel=0)
    box((0.6, 0.5, 1.28), (0.66, 0.04, 0.42), "black", bevel=0.01)
    box((0.6, 0.476, 1.28), (0.6, 0.005, 0.36), "glow_cyan", bevel=0)
    box((0.6, 0.52, 1.02), (0.06, 0.05, 0.2), "dark", bevel=0)
    box((0.6, 0.15, 0.945), (0.44, 0.15, 0.02), "dark", bevel=0.004)
    box((1.55, 0.35, 1.0), (0.3, 0.26, 0.14), "yellow", bevel=0.02)
    for x in (-1.3, -1.05):
        torus((x, 0.35, 0.97), 0.1, 0.03, "jacket_yellow" if x < -1.2 else "black", seg=16, sides=6)
    cyl((0.05, 0.05, 0.985), 0.04, 0.1, "white", seg=12, bevel=0)
    for k in range(3):
        box((-0.6, 0.15, 0.95 + k * 0.025), (0.34 - k * 0.04, 0.26, 0.02), "case_green", bevel=0, rot=(0, 0, k * 0.3))
    # strip light over it
    box((0, 0.75, 2.66), (3.6, 0.16, 0.08), "dark", bevel=0.01)
    box((0, 0.75, 2.615), (3.4, 0.1, 0.01), "glow_white", bevel=0)
    for x in (-1.7, 1.7):
        box((x, 0.95, 2.66), (0.05, 0.4, 0.05), "dark", bevel=0)
    cyl((-0.2, -0.75, 0.68), 0.2, 0.07, "red", seg=20)
    cyl((-0.2, -0.75, 0.35), 0.03, 0.62, "steel", seg=8, bevel=0)
    cyl((-0.2, -0.75, 0.03), 0.22, 0.04, "steel", seg=20, bevel=0)


def rack():
    """A pallet rack 6 m wide and 4.4 m high, full of boxes and old computers."""
    rnd = random.Random(11)
    for x in (-2.9, 0.0, 2.9):
        for y in (-0.5, 0.5):
            box((x, y, 2.2), (0.09, 0.09, 4.4), "teal", bevel=0.005)
            box((x, y, 0.02), (0.18, 0.18, 0.04), "steel", bevel=0)
        for k in range(4):
            a, b = (-0.5, 0.5) if k % 2 else (0.5, -0.5)
            limb((x, a, 0.3 + k), (x, b, 1.3 + k), 0.02, "teal", seg=6, joint=False)
    for z in (0.25, 1.75, 3.25):
        for x in (-1.45, 1.45):
            for y in (-0.5, 0.5):
                box((x, y, z), (2.8, 0.05, 0.13), "yellow", bevel=0.005)
            box((x, 0, z + 0.07), (2.8, 1.0, 0.025), "steel", bevel=0)
            top = z + 0.085
            u = x - 1.25
            while u < x + 1.0:
                w = 0.42 + rnd.random() * 0.4
                if u + w > x + 1.35:
                    break
                h = 0.35 + rnd.random() * 0.55
                kind = rnd.random()
                c = u + w / 2
                if kind < 0.62:
                    _crate((c, -0.05 + rnd.random() * 0.1, top), (w, 0.75, h), "cardboard", (rnd.random() - 0.5) * 0.08)
                    if h < 0.6:
                        _crate((c, 0, top + h), (w * 0.8, 0.6, 0.3), "cardboard", (rnd.random() - 0.5) * 0.3)
                elif kind < 0.82:
                    box((c, 0, top + 0.25), (0.24, 0.55, 0.5), "black", bevel=0.01)
                    box((c, -0.28, top + 0.4), (0.18, 0.01, 0.03), "steel", bevel=0)
                    w = 0.3
                else:
                    box((c, 0, top + 0.17), (w, 0.7, 0.34), rnd.choice(("jacket_blue", "yellow", "red")), bevel=0.03)
                u += w + 0.06
    box((0, -0.55, 3.05), (0.9, 0.02, 0.22), "white", bevel=0)
    text("LEGACY", (0, -0.565, 3.05), 0.17, "black")


def lounge():
    """The lounge: two sofas on a rug, a low table with pizza, a floor lamp and a whiteboard of ideas."""
    box((0, -0.2, 0.012), (6.0, 3.3, 0.024), "carpet", bevel=0.005)
    # sofa along the wall
    def sofa(x, y, w, turn):
        c, s = math.cos(turn), math.sin(turn)

        def at(dx, dy, z):
            return (x + dx * c - dy * s, y + dx * s + dy * c, z)
        box(at(0, 0, 0.26), (w, 0.95, 0.24), "leather", bevel=0.05, rot=(0, 0, turn))
        box(at(0, 0.4, 0.62), (w, 0.22, 0.6), "leather", bevel=0.08, rot=(0, 0, turn))
        for sx in (-1, 1):
            box(at(sx * (w / 2 - 0.1), 0, 0.45), (0.22, 0.95, 0.5), "leather", bevel=0.08, rot=(0, 0, turn))
        n = 3 if w > 2 else 1
        for k in range(n):
            cw = (w - 0.44) / n
            box(at(-w / 2 + 0.22 + cw * (k + 0.5), -0.08, 0.46), (cw - 0.02, 0.72, 0.18), "leather", bevel=0.06, rot=(0, 0, turn))
        for sx in (-1, 1):
            for sy in (-0.38, 0.38):
                p = at(sx * (w / 2 - 0.12), sy, 0.07)
                cyl(p, 0.025, 0.14, "black", seg=8, bevel=0)
    sofa(0.0, 1.35, 2.7, 0.0)
    sofa(-2.35, -0.2, 1.2, math.pi / 2 - 0.15)
    sofa(2.35, -0.2, 1.2, -math.pi / 2 + 0.2)
    box((0.7, 1.2, 0.68), (0.42, 0.16, 0.4), "yellow", bevel=0.07, rot=(-0.3, 0.1, 0.2))
    box((0, -0.15, 0.4), (1.5, 0.75, 0.05), "wood", bevel=0.01)
    for x in (-0.65, 0.65):
        for y in (-0.45, 0.15):
            limb((x, y, 0.03), (x, y, 0.38), 0.02, "black", seg=8, joint=False)
    box((-0.3, -0.15, 0.445), (0.42, 0.42, 0.04), "cardboard", bevel=0.004, rot=(0, 0, 0.2))
    cyl((-0.3, -0.15, 0.47), 0.17, 0.012, "pizza", seg=20, bevel=0)
    box((0.35, -0.2, 0.435), (0.33, 0.24, 0.02), "steel", bevel=0.005, rot=(0, 0, -0.2))
    box((0.33, -0.08, 0.55), (0.33, 0.015, 0.22), "steel", bevel=0.005, rot=(-0.25, 0, -0.2))
    for (x, y, m) in ((0.05, 0.05, "white"), (0.62, 0.02, "red"), (0.0, -0.4, "teal")):
        cyl((x, y, 0.475), 0.035, 0.1, m, seg=12, bevel=0)
    cyl((1.9, 1.35, 0.02), 0.17, 0.04, "black", seg=20, bevel=0)
    limb((1.9, 1.35, 0.03), (1.9, 1.35, 1.6), 0.015, "black", seg=8, joint=False)
    cyl((1.9, 1.35, 1.7), 0.22, 0.3, "glow_white", r2=0.14, seg=24, bevel=0)
    # three framed posters on the wall behind
    for k, (m, a, b) in enumerate((("teal", "MOVE FAST", "BREAK PROD"), ("yellow", "HUMANS", "IN THE LOOP"), ("red", "SHIP IT", "FIX IT LATER"))):
        x = -1.9 + k * 1.9
        box((x, 2.24, 2.45), (1.3, 0.05, 1.5), "black", bevel=0.01)
        box((x, 2.21, 2.45), (1.2, 0.02, 1.4), m, bevel=0)
        ink = "black" if m == "yellow" else "white"
        text(a, (x, 2.2, 2.62), 0.19, ink)
        text(b, (x, 2.2, 2.32), 0.15, ink)


def lockers():
    """A row of lockers with a bench and a jacket."""
    for k in range(6):
        x = -1.66 + k * 0.665
        m = "teal" if k % 2 else "white"
        box((x, 0.35, 1.05), (0.65, 0.6, 2.0), m, bevel=0.015)
        box((x, 0.04, 1.05), (0.57, 0.02, 1.9), m, bevel=0.01)
        for z in range(4):
            box((x, 0.026, 1.7 + z * 0.05), (0.32, 0.01, 0.014), "black", bevel=0)
        box((x + 0.2, 0.0, 1.1), (0.03, 0.05, 0.14), "steel", bevel=0.005)
        box((x, 0.025, 1.52), (0.2, 0.01, 0.08), "paper", bevel=0)
    box((0, 0.35, 0.03), (4.0, 0.6, 0.08), "dark", bevel=0)
    box((0, -0.5, 0.44), (3.2, 0.34, 0.05), "wood", bevel=0.01)
    for x in (-1.3, 1.3):
        box((x, -0.5, 0.21), (0.06, 0.28, 0.42), "steel", bevel=0)
    _crate((-1.2, 0.35, 2.05), (0.5, 0.45, 0.34), turn=0.1)
    _crate((0.6, 0.35, 2.05), (0.6, 0.45, 0.28), turn=-0.1)
    for x in (0.4, 0.62):
        box((x, -0.5, 0.52), (0.11, 0.28, 0.1), "shoe", bevel=0.03)


def electrical():
    """Switchgear: cabinets with meters, breakers and conduits up to the cable tray."""
    for k, x in enumerate((-1.75, -0.6, 0.6, 1.75)):
        box((x, 0.3, 1.15), (1.1, 0.8, 2.15), "white" if k != 3 else "teal", bevel=0.02)
        box((x, -0.11, 1.15), (0.98, 0.03, 2.0), "white" if k != 3 else "teal", bevel=0.01)
        box((x + 0.4, -0.15, 1.2), (0.04, 0.06, 0.24), "dark", bevel=0.005)
        for z in (0.35, 0.45, 0.55):
            box((x, -0.13, z), (0.6, 0.02, 0.03), "black", bevel=0)
    gauge((-2.0, -0.15, 1.75))
    gauge((-1.6, -0.15, 1.75))
    box((-0.6, -0.135, 1.7), (0.6, 0.02, 0.4), "black", bevel=0)
    for k in range(6):
        box((-0.83 + k * 0.09, -0.15, 1.68), (0.06, 0.02, 0.18 - 0.02 * (k % 3)), "glow_cyan", bevel=0)
    for k in range(10):
        box((0.33 + (k % 5) * 0.13, -0.14, 1.75 - (k // 5) * 0.24), (0.08, 0.05, 0.14), "black", bevel=0.005)
    for k, m in enumerate(("glow_green", "glow_green", "glow_amber")):
        sphere((1.55 + k * 0.16, -0.14, 1.85), 0.035, m, seg=10)
    box((1.75, -0.14, 1.4), (0.42, 0.02, 0.36), "yellow", bevel=0)
    text("DANGER", (1.75, -0.155, 1.48), 0.09, "black")
    text("GPU POWER", (1.75, -0.155, 1.33), 0.065, "black")
    box((0, 0.3, 0.04), (4.6, 0.9, 0.08), "concrete", bevel=0.01)
    for k in range(8):
        x = -2.0 + k * 0.57
        limb((x, 0.5, 2.2), (x, 0.5, 4.5), 0.045, "steel", seg=10, joint=False)
        cyl((x, 0.5, 2.28), 0.07, 0.1, "dark", seg=12, bevel=0)
    box((0, -0.75, 0.006), (4.8, 0.1, 0.012), "hazard", bevel=0)


def pallets():
    """Goods on pallets, drums and a hand truck."""
    top = _pallet(-1.8, 0.4)
    rnd = random.Random(3)
    for layer in range(3):
        for i in range(2):
            for j in range(2):
                _crate((-2.09 + i * 0.58, 0.12 + j * 0.55, top + layer * 0.45), (0.56, 0.53, 0.44), turn=(rnd.random() - 0.5) * 0.06)
    top = _pallet(-0.2, 0.5)
    for k in range(4):
        z = _pallet(-0.2, 0.5, top + k * 0.15 - 0.0)
    _crate((-0.25, 0.45, z), (0.7, 0.6, 0.5), "wood", 0.2)
    _pallet(1.5, 0.4)
    for (x, y, m) in ((1.18, 0.1, "teal"), (1.82, 0.1, "teal"), (1.18, 0.72, "yellow"), (1.82, 0.72, "teal")):
        cyl((x, y, 0.6), 0.29, 0.88, m, seg=24, bevel=0.01)
        for z in (0.45, 0.75):
            torus((x, y, z), 0.295, 0.014, m, seg=24, sides=6)
        cyl((x, y, 1.03), 0.26, 0.02, "dark", seg=24, bevel=0)
    # hand truck
    for x in (-0.95, -0.55):
        limb((x, -0.55, 0.15), (x, -0.3, 1.3), 0.02, "red", seg=8)
        cyl((x + (0.07 if x > -0.7 else -0.07), -0.5, 0.14), 0.14, 0.06, "rubber", axis="X", seg=18, bevel=0.01)
    limb((-0.95, -0.3, 1.3), (-0.55, -0.3, 1.3), 0.02, "red", seg=8)
    for z in (0.5, 0.85):
        limb((-0.95, -0.55 + z * 0.2, z), (-0.55, -0.55 + z * 0.2, z), 0.015, "red", seg=8, joint=False)
    box((-0.75, -0.72, 0.05), (0.5, 0.3, 0.02), "steel", bevel=0)
    drum((2.4, -0.7), "red")


def forklift():
    """A forklift parked along the wall, forks towards -X."""
    box((0.35, 0, 0.5), (1.7, 1.05, 0.55), "yellow", bevel=0.08)
    box((1.2, 0, 0.75), (0.5, 1.05, 0.95), "dark", bevel=0.1)
    box((0.3, 0, 0.85), (0.6, 0.9, 0.16), "dark", bevel=0.03)
    box((0.35, 0, 1.0), (0.5, 0.5, 0.14), "chair", bevel=0.05)
    box((0.62, 0, 1.28), (0.12, 0.5, 0.5), "chair", bevel=0.05)
    for (x, r) in ((-0.35, 0.3), (0.95, 0.25)):
        for y in (-0.5, 0.5):
            cyl((x, y, r), r, 0.24, "rubber", axis="Y", seg=24, bevel=0.03)
            cyl((x, y + (0.125 if y > 0 else -0.125), r), r * 0.5, 0.02, "steel", axis="Y", seg=16, bevel=0)
    for y in (-0.46, 0.46):
        limb((-0.35, y, 0.8), (-0.15, y, 2.1), 0.035, "dark", seg=8)
        limb((0.95, y, 1.2), (0.85, y, 2.1), 0.035, "dark", seg=8)
        limb((-0.15, y, 2.1), (0.85, y, 2.1), 0.035, "dark", seg=8)
    for k in range(5):
        box((0.0 + k * 0.18, 0, 2.12), (0.05, 0.92, 0.03), "dark", bevel=0)
    for y in (-0.32, 0.32):
        box((-0.72, y, 1.15), (0.12, 0.08, 2.1), "dark", bevel=0.01)
        box((-1.35, y * 0.8, 0.08), (1.1, 0.12, 0.04), "steel", bevel=0.01)
        box((-0.83, y * 0.8, 0.35), (0.04, 0.12, 0.55), "steel", bevel=0.01)
    for z in (0.35, 0.65, 2.1):
        box((-0.76, 0, z), (0.05, 0.85, 0.08), "dark", bevel=0)
    limb((-0.2, 0, 0.9), (-0.05, 0, 1.25), 0.02, "black", seg=8, joint=False)
    torus((-0.04, 0, 1.27), 0.17, 0.018, "black", axis="X", seg=24, sides=6)
    sphere((0.6, 0, 2.2), 0.07, "glow_amber", seg=12)


def car():
    """The founder's car under a tarpaulin: it is still a garage."""
    # the tarp follows a car's outline: sections along X joined by a skin
    import bmesh
    import bpy

    import shapes
    prof = [(-2.35, 0.35, 0.78), (-2.25, 0.72, 0.86), (-1.3, 0.92, 0.92), (-0.75, 1.0, 0.92), (-0.15, 1.42, 0.80),
            (0.5, 1.5, 0.78), (1.1, 1.42, 0.80), (1.75, 1.05, 0.90), (2.25, 0.95, 0.86), (2.38, 0.5, 0.78)]
    bm = bmesh.new()
    rings = []
    rnd = random.Random(8)
    for (x, h, w) in prof:
        ring = []
        for k in range(17):
            a = math.pi * k / 16
            cx, cz = math.cos(a), math.sin(a)
            y = w * math.copysign(abs(cx) ** 0.35, cx)
            z = 0.14 + (h - 0.14) * abs(cz) ** 0.4
            fold = 0.03 * math.sin(x * 9 + k) if z < 0.7 else 0.0
            ring.append(bm.verts.new((x + (rnd.random() - 0.5) * 0.02, y + fold, z)))
        rings.append(ring)
    for a, b in zip(rings, rings[1:]):
        for k in range(16):
            bm.faces.new((a[k], b[k], b[k + 1], a[k + 1]))
    bm.faces.new(rings[0])
    bm.faces.new(list(reversed(rings[-1])))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new("tarp")
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new("tarp", me)
    shapes._link(o, "tarp", 0, smooth=True)
    sub = o.modifiers.new("sub", "SUBSURF")
    sub.levels = 2
    for x in (-1.45, 1.4):
        for y in (-0.78, 0.78):
            cyl((x, y, 0.32), 0.32, 0.22, "rubber", axis="Y", seg=24, bevel=0.03)
            cyl((x, y * 1.15, 0.32), 0.19, 0.03, "steel", axis="Y", seg=20, bevel=0.01)
    for x in (-0.6, 1.0):
        cable((x, -0.95, 0.35), (x, 0.95, 0.35), sag=-1.12, n=14, r=0.012, m="black")


def whiteboard():
    """A whiteboard on wheels: the whole business plan."""
    box((0, 0, 1.45), (3.2, 0.05, 1.5), "steel", bevel=0.01)
    box((0, -0.03, 1.45), (3.08, 0.01, 1.38), "paper", bevel=0)
    for x in (-1.4, 1.4):
        limb((x, 0.02, 0.1), (x, 0.02, 2.25), 0.025, "steel", seg=8, joint=False)
        limb((x, -0.35, 0.1), (x, 0.4, 0.1), 0.025, "steel", seg=8)
        for y in (-0.35, 0.4):
            sphere((x, y, 0.05), 0.05, "rubber", seg=10)
    text("PLAN", (-1.15, -0.04, 1.98), 0.2, "black")
    for k, (t, m) in enumerate((("1. AI", "black"), ("2. ???", "red"), ("3. IPO", "case_green"))):
        text(t, (-1.0, -0.04, 1.65 - k * 0.27), 0.2, m)
    # a hockey-stick chart
    limb((0.1, -0.045, 0.95), (0.1, -0.045, 2.0), 0.008, "black", seg=4, joint=False)
    limb((0.1, -0.045, 0.95), (1.4, -0.045, 0.95), 0.008, "black", seg=4, joint=False)
    pts = [(0.15, 1.0), (0.5, 1.03), (0.8, 1.1), (1.0, 1.3), (1.15, 1.6), (1.25, 1.95)]
    for (a, b), (c, d) in zip(pts, pts[1:]):
        limb((a, -0.045, b), (c, -0.045, d), 0.012, "marker_red", seg=6)
    for k in range(5):
        box((-0.35 + (k % 2) * 0.16, -0.045, 1.2 + k * 0.15), (0.13, 0.006, 0.13), ("sticky", "leaf", "tape_red")[k % 3], bevel=0)
    box((0, -0.1, 0.73), (1.4, 0.12, 0.02), "steel", bevel=0)


def vending():
    """A vending machine and a water cooler."""
    box((-0.6, 0.35, 1.0), (1.3, 0.95, 1.95), "red", bevel=0.03)
    box((-0.75, -0.135, 1.2), (0.85, 0.02, 1.3), "black", bevel=0.01)
    for r in range(5):
        box((-0.75, -0.142, 0.68 + r * 0.24), (0.8, 0.012, 0.02), "steel", bevel=0)
        for k in range(6):
            cyl((-1.08 + k * 0.13, -0.16, 0.77 + r * 0.24), 0.035, 0.13, ("jacket_blue", "yellow", "case_green", "white", "red")[(r + k) % 5], seg=10, bevel=0)
    box((-0.75, -0.15, 1.89), (0.85, 0.02, 0.06), "glow_white", bevel=0)
    box((-0.1, -0.14, 1.3), (0.2, 0.02, 0.4), "dark", bevel=0.005)
    box((-0.1, -0.155, 1.42), (0.14, 0.01, 0.06), "glow_cyan", bevel=0)
    box((-0.75, -0.145, 0.33), (0.7, 0.02, 0.2), "black", bevel=0)
    box((1.1, 0.45, 0.55), (0.42, 0.42, 1.05), "white", bevel=0.03)
    cyl((1.1, 0.45, 1.35), 0.17, 0.45, "jacket_blue", seg=20, bevel=0.03)
    for x in (1.02, 1.18):
        cyl((x, 0.21, 0.88), 0.02, 0.06, "red" if x > 1.1 else "jacket_blue", axis="Y", seg=8, bevel=0)


def boxes():
    """A heap of delivery boxes nobody has unpacked."""
    rnd = random.Random(21)
    for (x, y, z, w, d, h, t) in ((-0.9, 0.55, 0, 0.8, 0.7, 0.6, 0.1), (0.0, 0.6, 0, 0.7, 0.7, 0.75, -0.05), (0.85, 0.5, 0, 0.75, 0.65, 0.55, 0.2),
                                  (-0.5, 0.6, 0.62, 0.65, 0.6, 0.5, 0.3), (0.45, 0.6, 0.76, 0.6, 0.55, 0.42, -0.25), (-0.05, 0.6, 1.2, 0.5, 0.5, 0.4, 0.1),
                                  (-1.0, -0.35, 0, 0.6, 0.55, 0.42, -0.3), (0.2, -0.4, 0, 0.55, 0.5, 0.36, 0.4), (1.1, -0.35, 0, 0.5, 0.5, 0.5, 0.1)):
        _crate((x, y, z), (w, d, h), turn=t)
    for k in range(6):
        sphere((0.2 + (rnd.random() - 0.5) * 0.3, -0.4 + (rnd.random() - 0.5) * 0.3, 0.38), 0.05, "white", seg=6)


def plant():
    """A tall office plant in a concrete pot."""
    cyl((0, 0, 0.3), 0.3, 0.6, "concrete", r2=0.38, seg=24, bevel=0.02)
    cyl((0, 0, 0.58), 0.33, 0.04, "coffee", seg=24, bevel=0)
    rnd = random.Random(2)
    for k in range(15):
        a = k * 2.399
        lean = 0.18 + rnd.random() * 0.5
        h = 1.2 + rnd.random() * 1.0
        base = (0.06 * math.cos(a), 0.06 * math.sin(a), 0.6)
        top = (lean * 0.9 * math.cos(a), lean * 0.9 * math.sin(a), 0.6 + h * 0.8)
        limb(base, top, 0.012, "leaf", seg=5, joint=False)
        for j in range(3):
            t = 0.65 + j * 0.2
            c = tuple(base[i] + (top[i] - base[i]) * t for i in range(3))
            o = sphere(c, 0.2 - j * 0.03, "leaf", scale=(1.0, 0.42, 0.1), seg=10)
            o.rotation_euler = (0.2, -0.5 + j * 0.2, a + j * 1.3)


def arcade():
    """Two arcade cabinets: the only machines here that never hallucinate."""
    for k, (x, m, g) in enumerate(((-0.8, "jacket_blue", "glow_purple"), (0.6, "red", "glow_green"))):
        box((x, 0.3, 0.45), (0.85, 0.9, 0.9), m, bevel=0.02)
        box((x, 0.55, 1.4), (0.85, 0.4, 1.1), m, bevel=0.02)
        for sx in (-0.42, 0.42):
            box((x + sx, 0.33, 1.45), (0.04, 0.8, 1.05), "black", bevel=0.01)
        box((x, 0.27, 1.42), (0.72, 0.03, 0.55), g, bevel=0, rot=(-0.25, 0, 0))
        box((x, 0.18, 1.88), (0.8, 0.5, 0.2), m, bevel=0.02)
        box((x, -0.075, 1.88), (0.72, 0.01, 0.16), "glow_white", bevel=0)
        text(("FAKE GREEN", "TOKEN MAN")[k], (x, -0.085, 1.88), 0.1, "black")
        box((x, -0.05, 0.98), (0.8, 0.5, 0.08), "black", bevel=0.01, rot=(0.15, 0, 0))
        limb((x - 0.2, -0.05, 1.0), (x - 0.2, -0.05, 1.14), 0.012, "steel", seg=6, joint=False)
        sphere((x - 0.2, -0.05, 1.16), 0.035, "red", seg=10)
        for j in range(3):
            cyl((x + 0.05 + j * 0.1, -0.06, 1.03), 0.03, 0.03, ("yellow", "case_green", "jacket_blue")[j], seg=12, bevel=0)
        box((x, -0.16, 0.5), (0.3, 0.01, 0.4), "black", bevel=0)


MODELS = {
    "room_wall": wall, "room_wall_plain": wall_plain, "room_wall_door": wall_door, "room_gate": gate, "room_post": post, "room_corner": corner,
    "room_truss": truss, "room_roof": roof, "room_roof_skylight": roof_skylight, "room_duct": duct, "room_lamp": lamp,
    "room_sign": sign, "prop_workbench": workbench, "prop_rack": rack, "prop_lounge": lounge, "prop_lockers": lockers,
    "prop_electrical": electrical, "prop_pallets": pallets, "prop_forklift": forklift, "prop_car": car,
    "prop_whiteboard": whiteboard, "prop_vending": vending, "prop_boxes": boxes, "prop_plant": plant, "prop_arcade": arcade,
}
