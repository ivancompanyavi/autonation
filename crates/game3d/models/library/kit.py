"""The pieces that streets are made of: walls with openings, windows, doors, shop fronts, signs, awnings, roofs.

Everything here faces -Y, like the models do: `y` is the plane of the wall, smaller y is nearer the street.
Metres, Z up. Sizes of real things: a door is 1.0 x 2.2, a sill 0.9 high, a shop's sign 0.6 to 0.8, a table 0.75.
Material names are build.py's (TEXTURED, FLAT, GLOW) and the module's own.
"""
import math
import os
from contextlib import contextmanager

import bpy
from mathutils import Matrix, Vector

from shapes import Ctx, box, cyl, limb, sphere

FONTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fonts")
BARLOW = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "assets", "fonts")
FACES = {
    "script": f"{FONTS}/script.ttf",  # a baker, a florist
    "serif": f"{FONTS}/serif.ttf",  # a bank, a lawyer
    "tall": f"{FONTS}/tall.ttf",  # posters, headlines
    "tech": f"{FONTS}/tech.ttf",  # a start-up that has raised too much
    "type": f"{FONTS}/type.ttf",  # notices, receipts
    "plain": f"{BARLOW}/Barlow-SemiBold.ttf",
    "narrow": f"{BARLOW}/BarlowCondensed-SemiBold.ttf",
}


# ---------------------------------------------------------------- what the game must know

class Card:
    """What is noted about the model being built (build.py clears and reads it)."""
    solids = []
    people = []


# a jump lifts the feet 1.5 m (player.rs): whoever could jump over a thing would come down inside it
OVER_A_JUMP = 1.65


def solid(x0, x1, y0, y1, top, bottom=0.0):
    """Nobody walks through here: an upright box. Few and simple; leave out what hangs over 2.2 m. A low thing
    is noted higher than it is, so that nobody jumps into it."""
    Card.solids.append((min(x0, x1), max(x0, x1), min(y0, y1), max(y0, y1), bottom + Ctx.lift, max(top + Ctx.lift, OVER_A_JUMP)))


def person(x, y, facing=0.0, z=0.0):
    """Somebody could stand here (the game puts one of its people there). facing: 0 looks to -Y, the street;
    radians, counter-clockwise from above."""
    Card.people.append((x, y, z + Ctx.lift, facing))


# ---------------------------------------------------------------- placing

@contextmanager
def placed(x=0.0, y=0.0, z=0.0, turn=0.0):
    """What is made inside is moved to (x, y, z) and turned (radians, counter-clockwise from above) around
    there. For using one piece many times. Not for moving parts (`part`), solids and people."""
    before = set(Ctx.collection.objects)
    yield
    bpy.context.view_layer.update()
    m = Matrix.Translation((x, y, z)) @ Matrix.Rotation(turn, 4, "Z")
    for o in Ctx.collection.objects:
        if o not in before:
            assert "part" not in o, "moving parts can't be placed: make them where they stand"
            o.matrix_world = m @ o.matrix_world


# ---------------------------------------------------------------- words

def letters(words, c, size, m, font="plain", deep=0.02, align="CENTER", wide=None):
    """Raised letters on a wall that faces -Y; c is their middle (or their left end with align="LEFT").
    `wide`: no wider than this, they shrink if they must."""
    cu = bpy.data.curves.new("txt", "FONT")
    path = os.path.normpath(FACES[font])
    cu.font = next((f for f in bpy.data.fonts if os.path.normpath(f.filepath) == path), None) or bpy.data.fonts.load(path)
    # letters with a depth of their own are for big signs; printed ones are flat, with fewer corners
    printed = deep < 0.01 or size < 0.2
    cu.body, cu.size, cu.extrude = words, size, 0 if printed else deep
    cu.resolution_u = 1 if size < 0.2 else 2 if size < 0.5 else 4
    cu.align_x, cu.align_y = align, "CENTER"
    o = bpy.data.objects.new("txt", cu)
    o.location = (c[0], c[1], c[2] + Ctx.lift)
    o.rotation_euler = (math.pi / 2, 0, 0)
    Ctx.collection.objects.link(o)
    if Ctx.part:
        o["part"] = Ctx.part
    if Ctx.about:
        o["about"] = Ctx.about
    o.data.materials.append(Ctx.material(m))
    if wide:
        bpy.context.view_layer.update()
        if o.dimensions.x > wide:
            cu.size = size * wide / o.dimensions.x
    return o


def board(words, c, w, h, m, ink, font="plain", size=None, frame=None, y_deep=0.06):
    """A flat sign with words on it, facing -Y. More than one line: separate them with \\n."""
    x, y, z = c
    if frame:
        box((x, y + 0.01, z), (w + 0.1, y_deep, h + 0.1), frame, bevel=0.01)
    box((x, y, z), (w, y_deep, h), m, bevel=0.005)
    lines = words.count("\n") + 1
    letters(words, (x, y - y_deep / 2 - 0.004, z), size or h * 0.62 / lines, ink, font, deep=0.006, wide=w * 0.9)


def blade_sign(words, x, z, m, ink, y=0.0, w=0.9, h=0.7, font="plain"):
    """A sign that hangs out over the pavement on an arm, with words on both sides."""
    limb((x, y, z + h / 2 + 0.12), (x, y - w - 0.3, z + h / 2 + 0.12), 0.022, "black", seg=8, joint=False)
    mid = y - 0.2 - w / 2
    box((x, mid, z), (0.06, w, h), m, bevel=0.01)
    for s in (-1, 1):
        box((x, mid + s * w * 0.35, z + h / 2 + 0.06), (0.015, 0.015, 0.12), "black", bevel=0)
        with placed(x + 0.034 * s, mid, z, s * math.pi / 2):
            letters(words, (0, 0, 0), h * 0.5 / (words.count("\n") + 1), ink, font, deep=0.004, wide=w * 0.88)


# ---------------------------------------------------------------- walls

def wall(x0, x1, z0, z1, m, holes=(), y=0.0, thick=0.35):
    """A wall whose outer face is at y, with rectangular openings (x0, x1, z0, z1)."""
    xs = sorted({x0, x1, *(min(max(v, x0), x1) for h in holes for v in h[:2])})
    for a, b in zip(xs, xs[1:]):
        if b - a < 1e-4:
            continue
        mid = (a + b) / 2
        open_ = sorted((max(h[2], z0), min(h[3], z1)) for h in holes if h[0] < mid < h[1])
        z = z0
        for lo, hi in [*open_, (z1, z1)]:
            if lo - z > 1e-4:
                box((mid, y + thick / 2, (z + lo) / 2), (b - a, thick, lo - z), m, bevel=0)
            z = max(z, hi)


def window(x, z, w, h, y=0.0, frame="white", bars=(2, 2), sill="stone", pane="window", deep=0.16, blind=None, lintel=None):
    """A window in a hole w x h whose bottom middle is (x, z), its pane `deep` behind the wall's face.
    blind: a material, drawn halfway down behind... well, in front of the pane."""
    f = 0.07
    yy = y + deep
    box((x, yy + 0.03, z + h / 2), (w, 0.02, h), pane, bevel=0)
    for s in (-1, 1):
        box((x + s * (w / 2 - f / 2), yy, z + h / 2), (f, 0.09, h), frame, bevel=0)
        box((x, yy, z + h / 2 + s * (h / 2 - f / 2)), (w, 0.09, f), frame, bevel=0)
    for k in range(1, bars[0]):
        box((x - w / 2 + k * w / bars[0], yy + 0.005, z + h / 2), (0.045, 0.06, h), frame, bevel=0)
    for k in range(1, bars[1]):
        box((x, yy + 0.005, z + k * h / bars[1]), (w, 0.06, 0.045), frame, bevel=0)
    if blind:
        box((x, yy + 0.012, z + h * 0.72), (w - 0.1, 0.012, h * 0.5), blind, bevel=0)
    if sill:
        box((x, y - 0.03, z - 0.05), (w + 0.24, 0.3, 0.1), sill, bevel=0.012)
    if lintel:
        box((x, y + 0.01, z + h + 0.12), (w + 0.3, 0.1, 0.24), lintel, bevel=0.01)


def cornice(x0, x1, z, m, y=0.0, out=0.45, h=0.5, dentils=True):
    """The moulding along the top of a wall: z is its underside."""
    w, c = x1 - x0, (x0 + x1) / 2
    for k, (share, t) in enumerate(((0.35, 0.3), (0.65, 0.3), (1.0, 0.4))):
        box((c, y - out * share / 2 + 0.1, z + h * (sum((0.3, 0.3)[:k]) + t / 2)), (w + (out * share if k else 0), out * share + 0.2, h * t), m, bevel=0.015)
    if dentils:
        n = int(w / 0.42)
        for k in range(n):
            box((x0 + (k + 0.5) * w / n, y - out * 0.42, z + h * 0.18), (0.18, 0.14, h * 0.28), m, bevel=0)


def flat_roof(x0, x1, y0, y1, z, m="gravel", edge="stone", high=0.7):
    """A roof with a parapet round it; z is the top of the walls."""
    box(((x0 + x1) / 2, (y0 + y1) / 2, z - 0.05), (x1 - x0, y1 - y0, 0.2), m, bevel=0)
    for (cx, cy, sx, sy) in (((x0 + x1) / 2, y0 + 0.15, x1 - x0, 0.3), ((x0 + x1) / 2, y1 - 0.15, x1 - x0, 0.3),
                             (x0 + 0.15, (y0 + y1) / 2, 0.3, y1 - y0), (x1 - 0.15, (y0 + y1) / 2, 0.3, y1 - y0)):
        box((cx, cy, z + high / 2), (sx, sy, high), edge, bevel=0)
        box((cx, cy, z + high + 0.04), (sx + 0.12, sy + 0.12, 0.09), edge, bevel=0.012)


def plain_sides(x0, x1, y0, y1, z, m, z0=0.0):
    """The three walls of a building that nobody looks at, from z0 up to z: left, right and back."""
    box((x0 + 0.15, (y0 + y1) / 2, (z0 + z) / 2), (0.3, y1 - y0, z - z0), m, bevel=0)
    box((x1 - 0.15, (y0 + y1) / 2, (z0 + z) / 2), (0.3, y1 - y0, z - z0), m, bevel=0)
    box(((x0 + x1) / 2, y1 - 0.15, (z0 + z) / 2), (x1 - x0 - 0.6, 0.3, z - z0), m, bevel=0)


def gable(x, y0, y1, z0, z1, m, thick=0.3):
    """The triangle that closes the side of a sloping roof: it stands at x, low at y0 and high (z1) at y1."""
    me = bpy.data.meshes.new("gable")
    a, b = x - thick / 2, x + thick / 2
    v = [(a, y0, z0), (a, y1, z0), (a, y1, z1), (b, y0, z0), (b, y1, z0), (b, y1, z1)]
    me.from_pydata(v, [], [(0, 2, 1), (3, 4, 5), (0, 1, 4, 3), (1, 2, 5, 4), (2, 0, 3, 5)])
    o = bpy.data.objects.new("gable", me)
    o.location.z = Ctx.lift
    Ctx.collection.objects.link(o)
    me.materials.append(Ctx.material(m))


# ---------------------------------------------------------------- shops

def glass_door(x, w=1.0, h=2.25, y=0.1, frame="dark", handle="brass", panel=None):
    """A door with a pane in it; `panel`: a material for its lower third instead of glass."""
    f = 0.09
    for s in (-1, 1):
        box((x + s * (w / 2 - f / 2), y, h / 2), (f, 0.06, h), frame, bevel=0.006)
    for z in (0.1, h - f / 2):
        box((x, y, z), (w, 0.06, 0.2 if z < 1 else f), frame, bevel=0.006)
    if panel:
        box((x, y, 0.45), (w - 0.1, 0.045, 0.7), panel, bevel=0.01)
        box((x, y, 0.82), (w, 0.06, 0.08), frame, bevel=0)
    box((x, y + 0.01, h / 2), (w - 0.1, 0.012, h - 0.2), "glass", bevel=0)
    limb((x + w * 0.36, y - 0.08, 0.9), (x + w * 0.36, y - 0.08, 1.3), 0.016, handle, seg=8, joint=False)


def shopfront(x0, x1, door=0.0, y=0.1, h=3.2, frame="dark", riser="dark", door_w=1.0, panes=None, transom=2.45, ajar=False):
    """Panes of clear glass from a low riser up to h, with a glass door whose middle is at x = door. `ajar`: the door
    stands wide open, inwards, for a shop one can walk into (its solids are up to the shop)."""
    d0, d1 = door - door_w / 2 - 0.08, door + door_w / 2 + 0.08
    t = 0.08
    for a, b in ((x0, d0), (d1, x1)):
        if b - a < 0.4:
            continue
        w, c = b - a, (a + b) / 2
        box((c, y, 0.25), (w, 0.14, 0.5), riser, bevel=0.012)
        box((c, y - 0.03, 0.52), (w, 0.22, 0.05), frame, bevel=0.006)
        box((c, y + 0.01, (0.55 + h) / 2), (w, 0.014, h - 0.55), "glass", bevel=0)
        n = panes or max(1, round(w / 1.7))
        for k in range(n + 1):
            box((a + t / 2 + k * (w - t) / n, y, (0.5 + h) / 2), (t, 0.1, h - 0.5), frame, bevel=0.006)
        box((c, y, transom), (w, 0.09, 0.06), frame, bevel=0)
    if ajar:
        with placed(d0 + 0.05, y + door_w / 2 + 0.04, 0, math.pi / 2):
            glass_door(0, door_w, 2.35, 0, frame)
    else:
        glass_door(door, door_w, 2.35, y, frame)
    box((door, y + 0.01, (transom + h) / 2), (door_w, 0.014, h - transom), "glass", bevel=0)
    for x in (d0 + 0.04, d1 - 0.04):
        box((x, y, h / 2), (t, 0.1, h), frame, bevel=0.006)
    box(((x0 + x1) / 2, y, h - t / 2), (x1 - x0, 0.12, t), frame, bevel=0)
    box((door, y + 0.02, transom), (door_w, 0.09, 0.06), frame, bevel=0)


def shop_room(x0, x1, y0=0.2, y1=3.2, h=3.3, floor="wood", walls="plaster", ceiling="white", light="glow_lamp", rows=2, way=None):
    """What one sees through the glass: a shallow room with its lights on. Put the counter and the goods in it.
    `way`: from which x to which, and how high, there is an opening in its back wall."""
    w, c, d, m = x1 - x0, (x0 + x1) / 2, y1 - y0, (y0 + y1) / 2
    box((c, m, 0.02), (w, d, 0.05), floor, bevel=0)
    box((c, m, h), (w, d, 0.06), ceiling, bevel=0)
    if way:
        wall(x0, x1, 0, h, walls, [(way[0], way[1], 0, way[2])], y1 - 0.04, 0.08)
    else:
        box((c, y1, h / 2), (w, 0.08, h), walls, bevel=0)
    for x in (x0, x1):
        box((x, m, h / 2), (0.08, d, h), walls, bevel=0)
    for k in range(rows):
        box((c, y0 + (k + 0.6) * d / rows, h - 0.06), (w * 0.8, 0.12, 0.04), light, bevel=0)


def fascia(words, x0, x1, z, m, ink, y=0.0, h=0.75, font="plain", size=None, deep=0.14, trim=None):
    """The board over a shop with its name: z is its bottom."""
    w, c = x1 - x0, (x0 + x1) / 2
    box((c, y - deep / 2, z + h / 2), (w, deep, h), m, bevel=0.015)
    if trim:
        for zz in (z + 0.04, z + h - 0.04):
            box((c, y - deep - 0.01, zz), (w, 0.03, 0.05), trim, bevel=0)
    letters(words, (c, y - deep - 0.012, z + h / 2), size or h * 0.6, ink, font, deep=0.02, wide=w * 0.86)


def awning(x0, x1, z, colours=("tape_red", "white"), y=0.0, out=1.3, drop=0.55, stripes=None, valance=True):
    """A striped cloth awning: z is where it meets the wall. Keep its low edge over 2.2 m."""
    n = stripes or max(4, round((x1 - x0) / 0.45))
    w = (x1 - x0) / n
    length, tilt = math.hypot(out, drop), math.atan2(drop, out)
    for k in range(n):
        m = colours[k % len(colours)]
        x = x0 + (k + 0.5) * w
        box((x, y - out / 2, z - drop / 2), (w, length, 0.025), m, bevel=0, rot=(tilt, 0, 0))
        if valance:
            box((x, y - out, z - drop - 0.11), (w, 0.02, 0.24), m, bevel=0)
    for x in (x0 + 0.05, x1 - 0.05):
        limb((x, y, z - drop - 0.05), (x, y - out + 0.03, z - drop - 0.02), 0.015, "dark", seg=6, joint=False)


# ---------------------------------------------------------------- things in and before a shop

def counter(x, y, w, d=0.7, h=1.05, front="wood", top="marble"):
    box((x, y, h / 2), (w, d, h), front, bevel=0.015)
    box((x, y, h + 0.02), (w + 0.1, d + 0.1, 0.05), top, bevel=0.01)


def shelves(x, y, w, h=2.2, n=5, m="wood", d=0.3, back=None):
    """Open shelves against a wall behind them (their middle is at y). Returns the heights things stand at."""
    zs = [0.15 + k * (h - 0.2) / (n - 1) for k in range(n)]
    for z in zs:
        box((x, y, z), (w, d, 0.035), m, bevel=0)
    for s in (-1, 1):
        box((x + s * (w / 2 - 0.02), y, h / 2), (0.04, d, h), m, bevel=0)
    if back:
        box((x, y + d / 2, h / 2), (w, 0.02, h), back, bevel=0)
    return [z + 0.018 for z in zs]


def cafe_table(x, y, m="marble", legs="black", r=0.34):
    cyl((x, y, 0.735), r, 0.03, m, seg=20, bevel=0.005)
    cyl((x, y, 0.37), 0.03, 0.7, legs, seg=8, bevel=0)
    cyl((x, y, 0.015), 0.22, 0.03, legs, seg=16, bevel=0)


def bistro_chair(x, y, turn=0.0, m="wood", legs="black"):
    """Its back is towards +Y before it is turned."""
    with placed(x, y, 0, turn):
        cyl((0, 0, 0.45), 0.2, 0.03, m, seg=14, bevel=0)
        for sx in (-0.15, 0.15):
            limb((sx, -0.14, 0), (sx * 0.9, -0.12, 0.45), 0.012, legs, seg=5, joint=False)
            limb((sx, 0.17, 0), (sx, 0.17, 0.88), 0.012, legs, seg=5, joint=False)
        box((0, 0.175, 0.78), (0.33, 0.02, 0.2), m, bevel=0.005)


def sandwich_board(x, y, words, m="black", ink="white", turn=0.0, font="type"):
    """A chalk board on the pavement, 0.6 x 1.0 m, with words on the side towards -Y (before turning)."""
    with placed(x, y, 0, turn):
        for s in (-1, 1):
            box((0, 0.16 * s, 0.5), (0.62, 0.03, 1.02), "wood", bevel=0.004, rot=(-0.2 * s, 0, 0))
        box((0, -0.178, 0.52), (0.54, 0.02, 0.86), m, bevel=0, rot=(0.2, 0, 0))
        o = letters(words, (0, -0.196, 0.54), 0.13, ink, font, deep=0.003, wide=0.48)
        o.rotation_euler[0] += 0.2
    solid(x - 0.35, x + 0.35, y - 0.35, y + 0.35, 1.0)


def potted_plant(x, y, h=1.1, pot="stucco_rose", m="foliage"):
    cyl((x, y, 0.2), 0.17, 0.4, pot, r2=0.22, seg=14, bevel=0.01)
    for k in range(7):
        a, r = k * 2.4, 0.05 + 0.02 * k
        sphere((x + r * math.cos(a), y + r * math.sin(a), 0.5 + (h - 0.6) * k / 6), 0.2 - 0.012 * k, m if k % 2 else "foliage_dark", scale=(1, 1, 0.85), seg=7)


def poster(words, x, z, w=0.6, h=0.85, m="paper", ink="black", y=0.0, font="tall", size=None):
    """A sheet of paper stuck on a wall or on the inside of a window."""
    box((x, y - 0.006, z), (w, 0.008, h), m, bevel=0)
    letters(words, (x, y - 0.013, z), size or h * 0.5 / (words.count("\n") + 1), ink, font, deep=0.002, wide=w * 0.86)


def vector(*c):
    return Vector(c)
