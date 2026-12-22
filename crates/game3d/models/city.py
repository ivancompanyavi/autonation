"""The town around the campus: streets, neighbours, blocks and towers (built by build.py).

The player never leaves the fence, so nothing here is seen from nearer than its street. A neighbour's origin is
on the ground in the middle of its front, which looks to -Y; it stands on a plot 48 m wide. Blocks (84 m) and
towers have their origin in the middle. Their walls are pictures of windows that repeat every 12 m (8 bays) and
14 m (4 floors), so keep corners on whole bays (1.5 m) and roofs on whole floors (3.5 m).
"""
import math
import random

from shapes import box, cyl, lattice, limb, sphere, text

FLOOR = 3.5


def house(x0, x1, y0, y1, floors, m, roof="gravel", edge="concrete"):
    """A plain building: walls with windows, a parapet and a flat roof."""
    h = floors * FLOOR
    box(((x0 + x1) / 2, (y0 + y1) / 2, h / 2), (x1 - x0, y1 - y0, h), m, bevel=0)
    for (cx, cy, sx, sy) in (((x0 + x1) / 2, y0, x1 - x0 + 0.5, 0.5), ((x0 + x1) / 2, y1, x1 - x0 + 0.5, 0.5),
                             (x0, (y0 + y1) / 2, 0.5, y1 - y0), (x1, (y0 + y1) / 2, 0.5, y1 - y0)):
        box((cx, cy, h + 0.35), (sx, sy, 0.9), edge, bevel=0)
    box(((x0 + x1) / 2, (y0 + y1) / 2, h + 0.05), (x1 - x0 - 0.4, y1 - y0 - 0.4, 0.1), roof, bevel=0)
    return h


def on_the_roof(x0, x1, y0, y1, h, rnd, n=5):
    """What roofs are for: machines, ducts, the shed over the stairs."""
    w = max(3.0, min(6.0, (x1 - x0) * 0.25))
    x = rnd.uniform(x0 + w, x1 - w)
    box((x, (y0 + y1) / 2, h + 1.6), (w, 4.0, 3.0), "plaster", bevel=0)
    box((x, (y0 + y1) / 2, h + 3.15), (w + 0.3, 4.3, 0.15), "dark", bevel=0)
    for _ in range(n):
        x, y = rnd.uniform(x0 + 2.5, x1 - 2.5), rnd.uniform(y0 + 2.5, y1 - 2.5)
        s = rnd.uniform(1.4, 2.8)
        box((x, y, h + 0.8), (s, s * 0.8, 1.3), "steel", bevel=0)
        cyl((x, y, h + 1.5), s * 0.3, 0.12, "black", seg=12, bevel=0)
    y = rnd.uniform(y0 + 2, y1 - 2)
    box(((x0 + x1) / 2, y, h + 0.5), ((x1 - x0) * 0.6, 0.6, 0.5), "steel", bevel=0)


def shop(x0, x1, y, name, awning, letters="white", size=0.75):
    """A shop front on the ground floor, on the wall at y."""
    w, c = x1 - x0, (x0 + x1) / 2
    box((c, y - 0.1, 1.55), (w - 0.3, 0.25, 3.1), "dark", bevel=0)
    n = max(2, round(w / 2.2))
    for k in range(n):
        box((x0 + 0.35 + (k + 0.5) * (w - 0.7) / n, y - 0.24, 1.35), ((w - 0.7) / n - 0.15, 0.04, 2.3), "window", bevel=0)
    box((c, y - 0.3, 3.05), (w - 0.2, 0.3, 0.8), awning, bevel=0)
    text(name, (c, y - 0.47, 3.05), size * 0.75, letters)
    box((c, y - 1.0, 2.55), (w - 0.6, 1.5, 0.08), awning, bevel=0, rot=(0.3, 0, 0))


def roof_sign(words, x, y, z, size, m, frame="dark"):
    """Letters on legs, on the edge of a roof."""
    w = len(words) * size * 0.68
    for k in range(5):
        px = x - w / 2 + k * w / 4
        box((px, y + 0.25, z + size * 0.5), (0.12, 0.12, size * 1.4 + 0.6), frame, bevel=0)
    for dz in (0.15, 0.95):
        box((x, y + 0.2, z + size * dz + 0.3), (w, 0.1, 0.12), frame, bevel=0)
    text(words, (x, y, z + size * 0.55 + 0.3), size, m)


def apron(depth=44.0, m="paving"):
    """The ground of a plot."""
    box((0, depth / 2 - 4, -0.04), (47.8, depth, 0.16), m, bevel=0)


# ---------------------------------------------------------------- streets

def street():
    """32 m of street along X: ten metres of asphalt between two pavements."""
    w = 32.0
    box((0, 0, -0.06), (w, 10.0, 0.1), "asphalt", bevel=0)
    for s in (-1, 1):
        box((0, 5.1 * s, 0.02), (w, 0.25, 0.26), "concrete", bevel=0)
        box((0, 6.6 * s, 0.01), (w, 2.8, 0.26), "paving", bevel=0)
        # where cars stand, and the drain
        for k in range(5):
            box((-w / 2 + 0.4 + k * 6.4 + 3.2, 3.9 * s, -0.007), (0.1, 2.1, 0.006), "road_white", bevel=0)
        box((-9.0 * s, 4.75 * s, -0.007), (0.7, 0.4, 0.008), "black", bevel=0)
    for k in range(4):
        box((-w / 2 + 4 + k * 8, 0, -0.007), (3.2, 0.14, 0.006), "road_white", bevel=0)
    cyl((6.0, 1.7, -0.008), 0.34, 0.01, "dark", seg=20, bevel=0)


def crossing():
    """Where two streets meet, 16 m square, with zebra crossings on all four sides."""
    box((0, 0, -0.06), (16.0, 10.0, 0.1), "asphalt", bevel=0)
    for s in (-1, 1):
        box((0, 6.5 * s, -0.06), (10.0, 3.0, 0.1), "asphalt", bevel=0)
        for t in (-1, 1):
            box((6.6 * s, 6.6 * t, 0.01), (2.8, 2.8, 0.26), "paving", bevel=0)
            box((6.5 * s, 5.1 * t, 0.02), (3.0, 0.25, 0.26), "concrete", bevel=0)
            box((5.1 * s, 6.5 * t, 0.02), (0.25, 3.0, 0.26), "concrete", bevel=0)
        for k in range(8):
            box((6.6 * s, -4.2 + k * 1.2, -0.007), (2.2, 0.55, 0.006), "road_white", bevel=0)
            box((-4.2 + k * 1.2, 6.6 * s, -0.007), (0.55, 2.2, 0.006), "road_white", bevel=0)


def traffic_light():
    """A traffic light for whoever comes along Y."""
    limb((0, 0, 0.1), (0, 0, 5.6), 0.08, "dark", seg=8, joint=False)
    limb((0, 0, 5.4), (-3.2, 0, 5.6), 0.06, "dark", seg=8, joint=False)
    for (x, z) in ((-3.0, 5.2), (0, 3.0)):
        box((x, -0.12, z), (0.36, 0.22, 1.0), "black", bevel=0.02)
        for k, m in enumerate(("glow_green", "black", "tape_red")):
            cyl((x, -0.24, z - 0.3 + k * 0.3), 0.1, 0.03, m, axis="Y", seg=12, bevel=0)


def vehicle(paint, kind="car"):
    """A car along Y, its nose to -Y; or a delivery van."""
    van = kind == "van"
    w = 1.8
    if van:
        box((0, 0.3, 1.25), (w, 4.0, 1.9), paint, bevel=0.12)
        box((0, -2.0, 0.85), (w, 1.1, 1.05), paint, bevel=0.14)
        box((0, -1.66, 1.68), (w - 0.14, 0.9, 0.8), "window", bevel=0.1, rot=(0.35, 0, 0))
        for s in (-1, 1):
            box((s * 0.905, 0.7, 1.5), (0.02, 2.6, 0.7), "white", bevel=0)
    else:
        box((0, 0, 0.62), (w, 4.3, 0.58), paint, bevel=0.14)
        box((0, 0.35, 1.1), (w - 0.22, 2.1, 0.62), "window", bevel=0.2)
        box((0, 0.4, 1.4), (w - 0.34, 1.6, 0.08), paint, bevel=0.03)
    length = 2.55 if van else 2.15
    for y in (-1.4, 1.4):
        for s in (-1, 1):
            cyl((s * 0.82, y, 0.33), 0.33, 0.22, "tyre", axis="X", seg=18, bevel=0.02)
            cyl((s * 0.935, y, 0.33), 0.19, 0.02, "steel", axis="X", seg=12, bevel=0)
    for s in (-1, 1):
        box((s * 0.62, -length + 0.01, 0.72), (0.36, 0.06, 0.14), "glow_white", bevel=0)
        box((s * 0.65, (2.3 if van else 2.14), 0.76), (0.3, 0.05, 0.14), "tape_red", bevel=0)
    box((0, -length, 0.42), (1.5, 0.08, 0.2), "black", bevel=0)
    box((0, 2.3 if van else 2.13, 0.45), (0.5, 0.05, 0.12), "white", bevel=0)


# ---------------------------------------------------------------- the neighbours

def lofts():
    """An old brick warehouse, now full of founders."""
    rnd = random.Random(1)
    apron()
    h = house(-18, 18, 2, 26, 4, "front_brick")
    for x in (-18, -9, 0, 9, 18):
        box((x, 1.85, h / 2), (0.7, 0.5, h), "brick", bevel=0)
    box((0, 1.8, h - 0.1), (36.8, 0.7, 0.5), "concrete", bevel=0)
    box((0, 1.85, FLOOR + 0.1), (36.6, 0.5, 0.35), "concrete", bevel=0)
    shop(-17.5, -9.5, 1.9, "PIVOT COFFEE", "case_green")
    shop(-8.5, -0.5, 1.9, "STEALTH BAGELS", "black")
    shop(0.5, 8.5, 1.9, "ZERO TO ONE YOGA", "case_purple")
    shop(9.5, 17.5, 1.9, "EX-CRYPTO PAWN", "tape_red")
    # a water tower on the roof, and a fire escape
    for (x, y) in ((8, 14), (11, 14), (11, 17), (8, 17)):
        limb((x, y, h), (x, y, h + 3.4), 0.09, "dark", seg=6, joint=False)
    cyl((9.5, 15.5, h + 5.2), 2.1, 3.6, "wood", seg=20, bevel=0)
    cyl((9.5, 15.5, h + 7.7), 2.35, 1.5, "dark", r2=0.1, seg=20, bevel=0)
    for k in range(1, 4):
        z = k * FLOOR + 0.2
        box((-13.5, 1.0, z), (4.6, 1.3, 0.08), "black", bevel=0)
        for dz in (0.5, 1.0):
            box((-13.5, 0.38, z + dz), (4.6, 0.05, 0.05), "black", bevel=0)
        limb((-15.4, 0.8, z), (-11.8, 0.8, z + FLOOR), 0.05, "black", seg=4, joint=False)
    text("DISRUPT & SONS", (4.5, 1.58, h - 1.0), 1.3, "plaster")
    on_the_roof(-17, 4, 4, 24, h, rnd)


def offices():
    """Six floors of an office that does something with synergies."""
    rnd = random.Random(2)
    apron()
    h = house(-21, 21, 3, 21, 6, "front_ribbon")
    house(-21, -9, 1.5, 24, 7, "front_ribbon")
    box((3, 2.7, 1.75), (24, 0.6, 3.5), "dark", bevel=0)
    for k in range(8):
        box((-7.4 + k * 3.0, 2.38, 1.6), (2.7, 0.05, 2.8), "window", bevel=0)
    box((3, 1.2, 3.7), (9, 3.4, 0.3), "concrete", bevel=0)
    for x in (-1, 7):
        cyl((x, 0.0, 1.8), 0.14, 3.6, "steel", seg=10, bevel=0)
    text("SYNERGY HOUSE", (3, -0.55, 4.35), 0.95, "black")
    roof_sign("WE USED TO DO FAX", 6, 3.4, h + 0.7, 1.7, "tape_red")
    on_the_roof(-8, 20, 6, 20, h, rnd, 7)


def rival():
    """The competitor over the road: taller, shinier and also not profitable."""
    rnd = random.Random(3)
    apron()
    h = house(-16.5, 16.5, 4, 28, 9, "front_glass", edge="steel")
    house(-22.5, 22.5, 2.5, 31, 2, "front_glass", edge="steel")
    for k in range(10):
        box((-15 + k * 3.33, 3.8, 7 + (h - 7) / 2), (0.16, 0.5, h - 7), "steel", bevel=0)
    box((0, 1.0, 3.4), (10, 3.6, 0.25), "white", bevel=0)
    box((0, 2.3, 1.6), (7, 0.3, 3.2), "window", bevel=0)
    roof_sign("PROMPTLY", 0, 4.2, h + 0.8, 3.4, "glow_neon")
    text("AI-FIRST SINCE LAST TUESDAY", (0, 2.1, 5.9), 0.8, "white")
    on_the_roof(-15, 15, 8, 27, h, rnd, 6)


def storage():
    """Self storage for things that never existed."""
    apron()
    box((0, 14, 3.6), (42, 24, 7.2), "cladding", bevel=0)
    box((0, 14, 7.4), (42.6, 24.6, 0.5), "case_purple", bevel=0)
    box((0, 1.9, 5.7), (42.2, 0.2, 2.2), "case_purple", bevel=0)
    text("NFT STORAGE", (-6, 1.75, 5.7), 1.7, "white")
    text("YOUR APES ARE SAFE WITH US", (12.2, 1.75, 5.7), 0.62, "white")
    for k in range(7):
        x = -18 + k * 6
        box((x, 1.9, 2.0), (4.2, 0.2, 3.8), "jacket_yellow", bevel=0)
        for j in range(6):
            box((x, 1.78, 0.5 + j * 0.62), (4.1, 0.05, 0.06), "dark", bevel=0)
    for k in range(5):
        box((-16 + k * 8, 14, 7.9), (2.0, 12, 0.5), "window", bevel=0)
    for x in (-21, 21):
        cyl((x * 0.96, 1.2, 0.5), 0.14, 1.0, "yellow", seg=10, bevel=0)


def homes():
    """Flats whose tenants write to the council about our generator."""
    rnd = random.Random(5)
    apron()
    h = house(-18, 18, 4, 18, 7, "front_flats")
    for f in range(1, 7):
        for x in (-16.5, -10.5, -4.5, 1.5, 7.5, 13.5):
            # a balcony at each of the wall's doors
            z = f * FLOOR
            box((x, 3.3, z), (2.9, 1.5, 0.16), "concrete", bevel=0)
            box((x, 2.6, z + 0.55), (2.9, 0.06, 0.95), "window" if (f + round(x)) % 3 else "wood", bevel=0)
            for s in (-1, 1):
                box((x + 1.42 * s, 3.3, z + 0.55), (0.06, 1.4, 0.95), "dark", bevel=0)
            what = rnd.random()
            if what < 0.3:
                sphere((x + 0.7, 3.1, z + 0.6), 0.4, "foliage", seg=6)
            elif what < 0.5:
                box((x - 0.3, 2.5, z + 0.75), (0.8, 0.05, 0.7), rnd.choice(["jacket_blue", "tape_red", "white", "sticky"]), bevel=0)
    box((0, 3.4, 1.7), (5, 1.4, 3.4), "wood", bevel=0)
    box((0, 2.68, 1.4), (2.4, 0.05, 2.6), "window", bevel=0)
    box((8.0, 3.7, h - 5.0), (9.0, 0.08, 1.7), "white", bevel=0)
    text("TURN IT OFF", (8.0, 3.62, h - 5.0), 1.25, "tape_red")
    on_the_roof(-17, 17, 6, 17, h, rnd, 3)


def parking():
    """Five open decks: the only part of the metaverse plan that got built."""
    apron(m="asphalt")
    rnd = random.Random(6)
    paints = ["paint_red", "paint_blue", "paint_green", "paint_silver", "white", "black"]
    for f in range(5):
        z = 0.2 + f * 3.2
        box((0, 14, z), (42, 24, 0.35), "concrete", bevel=0)
        if f:
            box((0, 2.0, z + 0.65), (42, 0.2, 1.0), "concrete", bevel=0)
            box((0, 26.0, z + 0.65), (42, 0.2, 1.0), "concrete", bevel=0)
            for x in (-21, 21):
                box((x, 14, z + 0.65), (0.2, 24, 1.0), "concrete", bevel=0)
        for k in range(15):
            if rnd.random() < 0.7:
                x = -19.5 + k * 2.75
                box((x, 5.0, z + 0.62), (1.75, 4.2, 0.55), rnd.choice(paints), bevel=0)
                box((x, 5.3, z + 1.1), (1.5, 2.1, 0.5), "window", bevel=0)
    for k in range(8):
        for y in (2.4, 14, 25.6):
            box((-20.4 + k * 5.83, y, 6.6), (0.5, 0.5, 12.8), "concrete", bevel=0)
    box((17, 1.4, 9.0), (6.2, 1.4, 18.0), "concrete", bevel=0)
    box((17, 0.66, 10.0), (3.0, 0.05, 12.0), "window", bevel=0)
    text("P", (17, 0.6, 16.6), 1.8, "jacket_blue")
    box((-4, 1.86, 5.0), (15, 0.12, 1.3), "jacket_blue", bevel=0)
    text("METAVERSE PARKING", (-4, 1.77, 5.0), 0.95, "white")


def works():
    """A small factory that makes the boxes other companies ship nothing in."""
    apron(m="asphalt")
    # a saw-tooth roof
    box((-3, 15, 3.4), (36, 24, 6.8), "brick", bevel=0)
    for k in range(6):
        x = -18 + k * 6
        box((x + 0.15, 15, 8.2), (0.12, 23.6, 2.8), "window", bevel=0)
        box((x + 3.05, 15, 8.2), (6.7, 24.2, 0.2), "dark", bevel=0, rot=(0, 0.43, 0))
        for y in (3.05, 26.95):
            box((x + 1.6, y, 7.4), (3.0, 0.1, 1.4), "brick", bevel=0)
    for k in range(5):
        x = -17.5 + k * 6
        box((x, 2.95, 3.4), (3.6, 0.12, 3.0), "window", bevel=0)
        for d in (-0.6, 0.6):
            box((x + d, 2.86, 3.4), (0.08, 0.06, 3.0), "dark", bevel=0)
        box((x, 2.88, 3.4), (3.6, 0.06, 0.08), "dark", bevel=0)
    box((12.2, 2.9, 2.4), (4.6, 0.2, 4.6), "teal", bevel=0)
    cyl((19, 20, 11), 1.1, 22, "brick", r2=0.8, seg=20, bevel=0)
    for z in (6, 12, 18):
        cyl((19, 20, z), 1.12, 0.2, "dark", seg=20, bevel=0)
    text("THINKING OUTSIDE LTD", (-5, 2.8, 5.9), 1.0, "plaster")
    for k in range(3):
        cyl((19 + (k % 2) * 2.0, 6 + k * 3.0, 2.4), 1.2, 4.8, "steel", seg=18, bevel=0)


def billboard():
    """An advertisement on two legs, 10 x 4 m."""
    for x in (-3.4, 3.4):
        box((x, 0.4, 3.5), (0.35, 0.35, 7.0), "dark", bevel=0)
    box((0, 0.1, 7.2), (10.4, 0.35, 4.4), "dark", bevel=0)
    box((0, -0.1, 7.2), (10.0, 0.06, 4.0), "jacket_yellow", bevel=0)
    text("YOUR JOB HERE", (0, -0.16, 8.0), 1.25, "black")
    text("until Thursday", (0, -0.16, 6.4), 0.8, "black")
    box((0, -0.7, 4.8), (10.0, 1.0, 0.08), "dark", bevel=0)


# ---------------------------------------------------------------- farther away

def block(seed):
    """A block of the town, 84 m square: buildings round a yard."""
    rnd = random.Random(40 + seed)
    box((0, 0, -0.04), (84, 84, 0.16), "paving", bevel=0)
    box((0, 0, 0.0), (36, 36, 0.12), "foliage_dark" if seed % 2 else "asphalt", bevel=0)
    kinds = ["front_brick", "front_ribbon", "front_flats", "front_glass"]
    # each side is cut into three plots; corners belong to the north and south rows
    plots = [(x0, x1, y0, y1) for (y0, y1) in ((-40.5, -21), (21, 40.5)) for (x0, x1) in ((-40.5, -15), (-13.5, 12), (13.5, 40.5))]
    plots += [(x0, x1, y0, y1) for (x0, x1) in ((-40.5, -22.5), (22.5, 40.5)) for (y0, y1) in ((-19.5, 0), (1.5, 19.5))]
    for (x0, x1, y0, y1) in plots:
        if rnd.random() < 0.08:
            continue
        floors = rnd.choice([3, 4, 5, 6, 7, 9] if seed < 3 else [2, 3, 3, 4, 5])
        m = rnd.choice(kinds)
        h = house(x0, x1, y0, y1, floors, m, roof=rnd.choice(["gravel", "gravel", "dark"]), edge="steel" if m == "front_glass" else "concrete")
        box(((x0 + x1) / 2, (y0 + y1) / 2, h + 1.4), (rnd.uniform(3, 6), rnd.uniform(3, 6), 2.8), rnd.choice(["plaster", "steel", "dark"]), bevel=0)
        for _ in range(2):
            box((rnd.uniform(x0 + 3, x1 - 3), rnd.uniform(y0 + 3, y1 - 3), h + 0.7), (2.4, 1.8, 1.3), "steel", bevel=0)


def tower(kind):
    """An office tower for the skyline."""
    box((0, 0, -0.04), (84, 84, 0.16), "paving", bevel=0)
    if kind == 0:
        house(-15, 15, -12, 12, 34, "front_glass", edge="steel")
        house(-24, 24, -18, 18, 4, "front_ribbon")
        box((0, 0, 34 * FLOOR + 3), (18, 14, 6), "dark", bevel=0)
        limb((0, 0, 34 * FLOOR + 6), (0, 0, 34 * FLOOR + 30), 0.35, "steel", seg=6, joint=False)
    elif kind == 1:
        # one that steps back as it climbs
        for (w, d, floors) in ((42, 36, 10), (33, 27, 22), (24, 21, 33), (15, 12, 40)):
            house(-w / 2, w / 2, -d / 2, d / 2, floors, "front_ribbon")
        cyl((0, 0, 40 * FLOOR + 9), 3.0, 18, "steel", r2=0.15, seg=8, bevel=0)
    elif kind == 2:
        for s in (-1, 1):
            house(s * 21 - 10.5, s * 21 + 10.5, -10.5, 10.5, 26 if s < 0 else 30, "front_glass", edge="steel")
        box((0, 0, 20 * FLOOR), (22, 9, 7), "front_glass", bevel=0)
        house(-34.5, 34.5, -16.5, 16.5, 2, "front_ribbon")
    elif kind == 3:
        house(-18, 18, -9, 9, 24, "front_ribbon")
        house(-18, -6, -13.5, 13.5, 27, "front_brick")
        box((6, -9.4, 23 * FLOOR), (20, 0.5, 6), "dark", bevel=0)
        text("VALUATION", (6, -9.75, 23 * FLOOR), 2.7, "glow_neon")
    else:
        # the one that ran out of money halfway: bare floors under a crane
        house(-15, 15, -12, 12, 9, "front_glass", edge="steel")
        for f in range(10, 19):
            box((0, 0, f * FLOOR), (30, 24, 0.4), "concrete", bevel=0)
        for x in (-13.5, -4.5, 4.5, 13.5):
            for y in (-10.5, 0, 10.5):
                box((x, y, 14 * FLOOR), (0.7, 0.7, 9.5 * FLOOR), "concrete", bevel=0)
        lattice(20, 0, 2.2, 86, "yellow", r=0.14, step=4.3)
        box((20, 0, 87), (3, 3, 2.4), "yellow", bevel=0)
        for z in (87.5, 89.6):
            limb((38, 0, z), (-26 if z < 88 else 8, 0, z), 0.2, "yellow", seg=4, joint=False)
        limb((20, 0, 97), (-22, 0, 88), 0.09, "dark", seg=4, joint=False)
        limb((20, 0, 97), (37, 0, 88), 0.09, "dark", seg=4, joint=False)
        limb((20, 0, 88), (20, 0, 97), 0.3, "yellow", seg=4, joint=False)
        box((35, 0, 86), (5, 2, 3), "concrete", bevel=0)
        limb((-14, 0, 87), (-14, 0, 72), 0.06, "black", seg=4, joint=False)


MODELS = {
    "street_run": street, "street_cross": crossing, "street_light": traffic_light,
    "street_car_red": lambda: vehicle("paint_red"), "street_car_blue": lambda: vehicle("paint_blue"),
    "street_car_silver": lambda: vehicle("paint_silver"), "street_van": lambda: vehicle("paint_green", "van"),
    "city_lofts": lofts, "city_offices": offices, "city_rival": rival, "city_storage": storage, "city_homes": homes,
    "city_parking": parking, "city_works": works, "city_billboard": billboard,
}
for _k in range(4):
    MODELS[f"city_block_{_k}"] = (lambda k: lambda: block(k))(_k)
for _k in range(5):
    MODELS[f"city_tower_{_k}"] = (lambda k: lambda: tower(k))(_k)
