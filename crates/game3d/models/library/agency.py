"""A corner house in Runway Row, of the years when jobs were for life: art deco, with a round tower on its corner.

Its left side (x = -8) stands on the avenue and has windows, showcases and a door of its own. The tenants of its
ground floor: a recruitment agency, the agency's last weeks, and the museum of what it used to recruit for. One can
walk in: the street door stands open, and a door in the shop's back wall leads to the back room, which is where the
company does its job for the agency. The sim's cells are in there (`crates/client/src/place.rs`), one a tile.

`sweep` runs a moulding along any line on the ground, round corners too; `deco_window`, `sunburst`, `showcase`,
`velvet_rope`, `filing_cabinet`, `mannequin` and `docent` can be used again elsewhere.
"""
import math

import bpy  # noqa: I001
from library import kit
from shapes import Ctx, box, cable, cyl, limb, loft, part, sphere, taper

FLAT = {
    "agency_cream": ((0.92, 0.86, 0.73), 0.0, 0.6),
    "agency_navy": ((0.07, 0.12, 0.21), 0.1, 0.3),
    "agency_lino": ((0.33, 0.42, 0.36), 0.0, 0.45),
    "agency_coral": ((0.80, 0.33, 0.20), 0.0, 0.7),
}
CREAM, NAVY, CORAL, BLUE = "agency_cream", "agency_navy", "agency_coral", "stucco_blue"
W, D = 8.0, 18.0
FLOORS = (4.75, 7.85, 10.95)  # where the floors over the shop begin; the fifth is set back
TOP, UPPER = 14.05, 17.1
SILL, HEAD = 0.9, 2.6  # of a window, over its floor
R, CX, CY = 2.4, -5.6, 2.4  # the round tower on the corner
BACK = 1.6  # how far the fifth floor stands back
FRONT_BAYS = (-3.9, -0.5, 2.9, 6.3)
SIDE_BAYS = (6.24, 3.12, 0.0, -3.12, -6.24)  # seen from the avenue; the one in the middle is the staircase
SIDE_MID = 10.2
DOOR, DOOR_W, DOOR_H = 1.4, 1.2, 2.35  # the street door and the one to the back room are in line
WAY = (DOOR - DOOR_W / 2, DOOR + DOOR_W / 2)
SHOP = 3.15  # from here on it is the back wall of the shop
ROOM = (-7.4, 7.4, 3.65, 16.4, 4.1)  # the back room: x, y and its ceiling
CELLS = (-6, 6, 6.6, 14.6)  # where things can be built in it, a metre a cell


# ---------------------------------------------------------------- shapes of its own

def mesh(verts, faces, m, smooth=()):
    me = bpy.data.meshes.new("shape")
    me.from_pydata(verts, [], faces)
    o = bpy.data.objects.new("shape", me)
    o.location.z = Ctx.lift
    Ctx.collection.objects.link(o)
    if Ctx.part:
        o["part"] = Ctx.part
    me.materials.append(Ctx.material(m))
    for i in smooth:
        me.polygons[i].use_smooth = True
    return o


def arc(cx, cy, r, a0, a1, n):
    """Points of a line along a circle, for `sweep`: from a0 down to a1 (degrees), its outside away from the middle."""
    out = []
    for k in range(n + 1):
        a = math.radians(a0 + (a1 - a0) * k / n)
        out.append((cx + r * math.cos(a), cy + r * math.sin(a), math.cos(a), math.sin(a), k < n))
    return out


def corner_line(x0, r, y1, n=8):
    """Along the front from x0 to the left, round the corner of the house, and along the avenue to y1."""
    return [(x0, 0, 0, -1, False), *arc(-W + r, r, r, 270, 180, n), (-W, y1, -1, 0, False)]


def sweep(line, profile, m, closed=False, whole=False):
    """A moulding: `profile` (how far out, how high; counter-clockwise) drawn along `line`, which goes with its
    outside at its left hand. Smooth round the bends, sharp along its edges. Its last side, the one towards the wall, is
    only made when `whole`."""
    verts, faces, smooth = [], [], []
    for (a, b) in list(zip(profile, [*profile[1:], profile[0]]))[:None if whole else -1]:
        base = len(verts)
        for (x, y, nx, ny, _) in line:
            verts += [(x + nx * a[0], y + ny * a[0], a[1]), (x + nx * b[0], y + ny * b[0], b[1])]
        for k in range(len(line) - 1):
            i = base + 2 * k
            if line[k][4]:
                smooth.append(len(faces))
            faces.append((i, i + 1, i + 3, i + 2))
    if not closed:
        for p, back in ((line[0], False), (line[-1], True)):
            base = len(verts)
            verts += [(p[0] + p[2] * o, p[1] + p[3] * o, z) for (o, z) in profile]
            f = tuple(range(base, len(verts)))
            faces.append(f[::-1] if back else f)
    return mesh(verts, faces, m, smooth)


def say(words, c, size, m, font="plain", deep=0.02, align="CENTER", wide=None):
    """kit.letters with fewer corners: raised only when they are big, and rounder the bigger they are."""
    o = kit.letters(words, c, size, m, font, deep if size > 0.3 else 0.004, align, wide)
    o.data.resolution_u = 1 if size < 0.7 else 2
    o.data.fill_mode = "FRONT"  # nobody sees the back of a letter
    return o


def name_board(words, x0, x1, z, m, ink, h=0.84, size=0.69, trim="brass", deep=0.14):
    """The board over the shop: like kit.fascia, with lighter letters."""
    w, c = x1 - x0, (x0 + x1) / 2
    box((c, -deep / 2, z + h / 2), (w, deep, h), m, bevel=0.015)
    for zz in (z + 0.04, z + h - 0.04):
        box((c, -deep - 0.01, zz), (w, 0.03, 0.05), trim, bevel=0)
    o = say(words or " ", (c, -deep - 0.012, z + h / 2), size, ink, "serif", wide=w * 0.72)
    o.data.space_character = 1.12


def notice(words, c, w, h, m, ink, font="plain", size=None, y_deep=0.06):
    """kit.board with lighter letters."""
    box(c, (w, y_deep, h), m, bevel=0)
    say(words, (c[0], c[1] - y_deep / 2 - 0.004, c[2]), size or h * 0.62 / (words.count("\n") + 1), ink, font, wide=w * 0.9)


def paper_notice(words, x, z, w, h, m, ink, y, font="narrow", size=None):
    sheet(x, z, w, h, y - 0.006, m)
    say(words, (x, y - 0.011, z), size or h * 0.5 / (words.count("\n") + 1), ink, font, wide=w * 0.86)


def chalk_board(x, y, words, m="black", ink=CREAM):
    """kit.sandwich_board with letters that cost less."""
    kit.sandwich_board(x, y, " ", m=m, ink=ink, font="narrow")
    o = say(words, (x, y - 0.202, 0.54), 0.15, ink, "narrow", wide=0.48)
    o.rotation_euler[0] += 0.2


def rect(inner, outer, z0, z1):
    return [(inner, z0), (outer, z0), (outer, z1), (inner, z1)]


def plate(points, z0, z1, m):
    """A flat slab of any outline (counter-clockwise from above)."""
    n = len(points)
    verts = [(x, y, z) for z in (z0, z1) for (x, y) in points]
    faces = [tuple(range(n))[::-1], tuple(range(n, 2 * n))]
    faces += [(k, (k + 1) % n, n + (k + 1) % n, n + k) for k in range(n)]
    return mesh(verts, faces, m)


def flat(points, y, m):
    """A flat figure on a wall that faces -Y: its corners (x, z), counter-clockwise as one looks at it."""
    return mesh([(x, y, z) for (x, z) in points], [tuple(range(len(points)))], m)


def sheet(x, z, w, h, y, m):
    return flat([(x - w / 2, z - h / 2), (x + w / 2, z - h / 2), (x + w / 2, z + h / 2), (x - w / 2, z + h / 2)], y, m)


def rib(x, w, z0, z1, out, m, y=0.0):
    """An upright rib on a wall: only its front and its two sides."""
    a, b = x - w / 2, x + w / 2
    v = [(a, y + 0.02, z0), (a, y - out, z0), (b, y - out, z0), (b, y + 0.02, z0)]
    mesh(v + [(p, q, z1) for (p, q, _) in v], [(k, k + 1, k + 5, k + 4) for k in range(3)], m)


def disc(x, z, r, y, m, n=20, a0=0, a1=360):
    return flat([(x + r * math.cos(math.radians(a0 + (a1 - a0) * k / n)), z + r * math.sin(math.radians(a0 + (a1 - a0) * k / n)))
                 for k in range(n + (a1 - a0 < 360))], y, m)


def sunburst(x, z, r, y, m, rays=9, inner=0.2, core=None):
    """Half a sun with its rays, the figure of the thirties. (x, z) is the middle of its lower edge."""
    for k in range(rays):
        a = math.pi * (k + 0.5) / rays
        h = math.pi / rays * 0.28
        flat([(x + q * math.cos(a + s * h), z + q * math.sin(a + s * h)) for (q, s) in ((inner * r * 1.25, -1), (r, -1), (r, 1), (inner * r * 1.25, 1))], y, m)
    disc(x, z, r * inner, y, core or m, 10, 0, 180)


# ---------------------------------------------------------------- the house

def deco_window(x, z, w, h, frame="white", deep=0.18, blind=0.0, rails=3):
    """A steel window that is wider than high: two mullions near its ends and thin rails right across. `blind`: how much
    of it is drawn down."""
    y = deep
    sheet(x, z + h / 2, w, h, y + 0.02, "window")
    verts, faces = [], []

    def bar(x0, x1, z0, z1, out, sides):
        """A bar before the pane: its front, and those of its sides (left, right, below, above) that can be seen."""
        n = len(verts)
        verts.extend((a, b, c) for b in (y - out, y + 0.03) for (a, c) in ((x0, z0), (x1, z0), (x1, z1), (x0, z1)))
        faces.append((n, n + 1, n + 2, n + 3))
        for side, (i, j) in {"l": (3, 0), "r": (1, 2), "b": (0, 1), "t": (2, 3)}.items():
            if side in sides:
                faces.append((n + j, n + i, n + 4 + i, n + 4 + j))
    l, e, t = x - w / 2, x + w / 2, z + h
    bar(l, l + 0.07, z, t, 0.05, "r")
    bar(e - 0.07, e, z, t, 0.05, "l")
    bar(l + 0.07, e - 0.07, z, z + 0.07, 0.05, "t")
    bar(l + 0.07, e - 0.07, t - 0.07, t, 0.05, "b")
    for s in (-1, 1):
        bar(x + s * w * 0.24 - 0.025, x + s * w * 0.24 + 0.025, z + 0.07, t - 0.07, 0.037, "lr")
    for k in range(1, rails + 1):
        bar(l + 0.07, e - 0.07, z + k * h / (rails + 1) - 0.016, z + k * h / (rails + 1) + 0.016, 0.022, "bt")
    mesh(verts, faces, frame)
    if blind:
        sheet(x, z + h - h * blind / 2, w - 0.14, h * blind, y + 0.012, CREAM)


def storey(x0, x1, bays, w, z, blinds=(), y=0.0, plain=()):
    """The part of a storey between the sills and the heads of its windows: piers with three ribs, and the windows."""
    lo, hi = z + SILL, z + HEAD
    edges = [x0, *(v for b in sorted(bays) for v in (b - w / 2, b + w / 2)), x1]
    for a, b in zip(edges[::2], edges[1::2]):
        box(((a + b) / 2, y + 0.175, (lo + hi) / 2), (b - a, 0.35, hi - lo), BLUE, bevel=0)
        n = 3 if b - a > 0.9 else 1
        for k in range(n):
            if b - a < 2.5:
                rib((a + b) / 2 + (k - (n - 1) / 2) * 0.27, 0.12, lo, hi, 0.08, CREAM, y)
    for i, b in enumerate(sorted(bays)):
        with kit.placed(0, y, 0):
            deco_window(b, lo, w, hi - lo, blind=dict(blinds).get(i, 0))


def tower():
    """The round corner: windows round the bend between fins that end in a stepped crown with a flagpole."""
    quarter = arc(CX, CY, R, 270, 180, 8)
    ring = arc(CX, CY, R, 360, 0, 20)
    outside = arc(CX, CY, R, 330, 120, 21)
    z5 = TOP + 0.05
    for z, line in (*((z, quarter) for z in FLOORS), (z5, outside)):
        lo, hi = z + SILL, z + HEAD
        sweep(line, rect(-0.35, -0.17, lo, hi), "window")
        for (a, b, m) in ((lo, lo + 0.07, "white"), (hi - 0.07, hi, "white")):
            sweep(line, rect(-0.2, -0.1, a, b), m)
        for k in (1, 2, 3):
            zz = lo + k * (hi - lo) / 4
            sweep(line, [(-0.14, zz - 0.018), (-0.14, zz + 0.018)], "white")
        n = 3 if line is quarter else 7
        for k in range(n):
            a = math.radians((255 if line is quarter else 315) - 30 * k)
            box((CX + (R - 0.14) * math.cos(a), CY + (R - 0.14) * math.sin(a), (lo + hi) / 2), (0.1, 0.05, hi - lo), "white", bevel=0, rot=(0, 0, a))
    # the drum above the roofs
    sweep(ring, rect(-0.5, 0, TOP - 0.1, z5 + SILL), BLUE, closed=True)
    sweep(ring, rect(-0.5, 0, z5 + HEAD, 17.75), BLUE, closed=True)
    sweep(arc(CX, CY, R, 120, -30, 15), rect(-0.5, -0.004, z5 + SILL, z5 + HEAD), BLUE)
    sweep(ring, rect(-0.3, 0.12, z5 + SILL - 0.15, z5 + SILL), CREAM, closed=True)
    sweep(ring, [(-0.6, z5 + HEAD), (0.12, z5 + HEAD), (0.12, z5 + HEAD + 0.15), (-0.6, z5 + HEAD + 0.15)], CREAM, closed=True)
    # the crown: every step smaller, each with a lip
    for (r, a, b, m) in ((R, 17.75, 17.95, CREAM), (1.95, 17.95, 18.5, BLUE), (1.95, 18.5, 18.64, CREAM), (1.4, 18.64, 19.05, BLUE), (1.4, 19.05, 19.17, CREAM)):
        lip = 0.1 if m == CREAM else 0
        cyl((CX, CY, (a + b) / 2), r + lip, b - a, m, seg=28, bevel=0)
    cyl((CX, CY, 19.35), 0.5, 0.36, CREAM, r2=0.2, seg=14, bevel=0)
    cyl((CX, CY, 21.5), 0.055, 4.2, "white", seg=8, bevel=0)
    sphere((CX, CY, 23.65), 0.13, "brass", seg=8)
    # the flag, in the wind of the avenue
    n = 8
    pts = [(CX + 0.06 + 2.0 * k / n, CY + 0.16 * math.sin(k * 0.95) * k / n) for k in range(n + 1)]
    verts = [(x, y, z - 0.10 * (k / n) ** 2) for z in (22.1, 23.4) for k, (x, y) in enumerate(pts)]
    faces = [(k, k + 1, n + 2 + k, n + 1 + k) for k in range(n)]
    mesh(verts, faces + [f[::-1] for f in faces], CORAL, range(2 * n))
    # the fins
    for k in range(8):
        a = math.radians(330 - 30 * k)
        low = FLOORS[0] - 0.05 if 180 <= 330 - 30 * k <= 270 else TOP + 0.88
        c, s = math.cos(a), math.sin(a)
        box((CX + (R + 0.05) * c, CY + (R + 0.05) * s, (low + 18.2) / 2), (0.62, 0.17, 18.2 - low), CREAM, bevel=0, rot=(0, 0, a))
        box((CX + 2.05 * c, CY + 2.05 * s, 18.42), (0.62, 0.17, 0.9), CREAM, bevel=0, rot=(0, 0, a))


def staircase():
    """On the avenue: the staircase behind one tall window, from the door up to over the roof."""
    out = 0.32
    top = TOP + 1.3
    for s in (-1, 1):
        box((s * 1.0, -out / 2, (4.72 + top) / 2), (0.7, out, top - 4.72), BLUE, bevel=0)
        for (x, o, t) in ((0.6, 0.62, 1.95), (0.93, 0.52, 1.55), (1.26, 0.42, 1.15)):
            box((s * x, -o / 2 + 0.05, (4.72 + TOP + t) / 2), (0.15, o + 0.1, TOP + t - 4.72), CREAM, bevel=0)
    lo, hi = 5.3, TOP + 0.35
    box((0, -0.03, (lo + hi) / 2), (1.06, 0.06, hi - lo), "window", bevel=0)
    for x in (-0.18, 0.18):
        box((x, -0.08, (lo + hi) / 2), (0.045, 0.06, hi - lo), "white", bevel=0)
    n = 18
    for k in range(n + 1):
        box((0, -0.08, lo + k * (hi - lo) / n), (1.06, 0.08, 0.05 if k % 3 else 0.12), "white", bevel=0)
    box((0, -out / 2, 5.0), (1.06, out, 0.6), BLUE, bevel=0)
    box((0, -out / 2, (hi + top) / 2 + 0.2), (1.06, out, top - hi + 0.4), BLUE, bevel=0)
    sunburst(0, hi + 0.2, 0.48, -out - 0.012, "brass", rays=7, inner=0.25)
    box((0, 0.3, (TOP + top) / 2), (2.7, 0.62, top - TOP), BLUE, bevel=0)


def showcase(x, z0, z1, w, words, picture):
    """A lit case in a wall, 0.45 m deep, with a poster in it. `picture(x, z, w, h, y)` draws it."""
    h, z = z1 - z0, (z0 + z1) / 2
    box((x, 0.47, z), (w, 0.04, h), NAVY, bevel=0)
    for s in (-1, 1):
        box((x + s * (w / 2 + 0.02), 0.25, z), (0.04, 0.48, h), CREAM, bevel=0)
    box((x, 0.25, z1 + 0.02), (w, 0.48, 0.04), CREAM, bevel=0)
    box((x, 0.25, z0 - 0.02), (w, 0.48, 0.04), CREAM, bevel=0)
    box((x, 0.14, z1 - 0.03), (w - 0.2, 0.08, 0.04), "glow_lamp", bevel=0)
    pw, ph = w * 0.7, h - 0.36
    box((x, 0.42, z - 0.03), (pw + 0.08, 0.05, ph + 0.08), "brass", bevel=0)
    sheet(x, z - 0.03, pw, ph, 0.39, CREAM)
    picture(x, z - 0.03, pw, ph, 0.384)
    if words:
        say(words, (x, 0.376, z - 0.03 - ph * 0.33), 0.2, NAVY, "tall", deep=0.004, wide=pw * 0.88)
    box((x, 0.06, z), (w, 0.012, h), "glass", bevel=0)
    for s in (-1, 1):
        box((x + s * (w / 2 - 0.03), 0.05, z), (0.06, 0.08, h), "brass", bevel=0)
        box((x, 0.05, z + s * (h / 2 - 0.03)), (w - 0.12, 0.08, 0.06), "brass", bevel=0)


def sun_poster(x, z, w, h, y):
    """A sun that comes up behind towers: the future, as it looked in 1931."""
    sheet(x, z + h * 0.17, w, h * 0.66, y, CORAL)
    sunburst(x, z - h * 0.1, w * 0.47, y - 0.004, "sticky", rays=9, inner=0.4)
    for k, (dx, t) in enumerate(((-0.34, 0.2), (-0.17, 0.34), (0.0, 0.46), (0.17, 0.3), (0.34, 0.24))):
        sheet(x + dx * w, z - h * 0.16 + t * h / 2, w * 0.13, t * h, y - 0.008, NAVY)
        sheet(x + dx * w, z - h * 0.16 + t * h + 0.05, w * 0.05, 0.1, y - 0.008, NAVY)


def ladder_poster(x, z, w, h, y):
    """Stairs that go up, with somebody on every step."""
    sheet(x, z + h * 0.17, w, h * 0.66, y, "stucco_blue")
    disc(x + w * 0.24, z + h * 0.3, w * 0.15, y - 0.004, "sticky", 16)
    for k in range(4):
        sx, t = x - w * 0.375 + k * w * 0.25, h * (0.08 + 0.09 * k)
        sheet(sx, z - h * 0.16 + t / 2, w * 0.25, t, y - 0.006, NAVY)
        zz = z - h * 0.16 + t
        flat([(sx - 0.05, zz), (sx + 0.05, zz), (sx + 0.075, zz + 0.24), (sx - 0.075, zz + 0.24)], y - 0.006, CREAM)
        disc(sx, zz + 0.3, 0.05, y - 0.006, CREAM, 8)


def avenue_door():
    """The door to the offices, in a frame of three steps, with a sun over it."""
    for (w, h, o) in ((1.55, 3.95, 0.10), (1.3, 3.75, 0.18), (1.05, 3.55, 0.26)):
        for s in (-1, 1):
            box((s * (w - 0.125), 0.1 - o / 2, h / 2), (0.25, o + 0.2, h), NAVY if o == 0.18 else CREAM, bevel=0)
        box((0, 0.1 - o / 2, h - 0.1), (2 * w - 0.5, o + 0.2, 0.2), NAVY if o == 0.18 else CREAM, bevel=0)
    box((0, 0.36, 1.7), (1.7, 0.04, 3.4), "dark", bevel=0)
    # two leaves with round lights and long handles
    for s in (-1, 1):
        box((s * 0.4, 0.27, 1.17), (0.76, 0.07, 2.3), NAVY, bevel=0.01)
        cyl((s * 0.4, 0.23, 1.62), 0.23, 0.03, "brass", axis="Y", seg=16, bevel=0)
        cyl((s * 0.4, 0.215, 1.62), 0.18, 0.03, "window", axis="Y", seg=16, bevel=0)
        limb((s * 0.1, 0.17, 0.75), (s * 0.1, 0.17, 1.4), 0.018, "brass", seg=6, joint=False)
        box((s * 0.4, 0.228, 0.2), (0.66, 0.015, 0.24), "brass", bevel=0)
    box((0, 0.25, 2.42), (1.6, 0.14, 0.14), "brass", bevel=0)
    box((0, 0.31, 2.92), (1.6, 0.03, 0.86), "window", bevel=0)
    sunburst(0, 2.5, 0.76, 0.285, "brass", rays=9)
    # lamps
    for s in (-1, 1):
        box((s * 1.42, -0.06, 2.35), (0.12, 0.12, 0.62), "glow_lamp", bevel=0)
        for z in (2.02, 2.68):
            box((s * 1.42, -0.06, z), (0.18, 0.17, 0.05), "brass", bevel=0)


def avenue_front():
    """The ground floor on the avenue, seen from there: showcases, the door, office windows. x from 9.4 (at the
    corner) to -7.8 (at the back)."""
    lo, hi, w = 0.95, 3.4, 2.1
    holes = [(b - w / 2, b + w / 2, lo, hi) for b in SIDE_BAYS if b] + [(-0.85, 0.85, 0, 3.4)]
    kit.wall(-7.8, 9.4, 0, 4.2, CREAM, holes)
    edges = (-7.8, -1.55, 1.55, 9.4)
    for a, b in (edges[:2], edges[2:]):
        box(((a + b) / 2, -0.03, 0.4), (b - a, 0.08, 0.8), NAVY, bevel=0)
        box(((a + b) / 2, -0.045, 0.84), (b - a, 0.13, 0.08), "brass", bevel=0)
        for z in (3.6, 3.8, 4.0):
            box(((a + b) / 2, -0.025, z), (b - a, 0.07, 0.07), BLUE, bevel=0)
    showcase(SIDE_BAYS[0], lo, hi, w, "WORK\nIT WILL ALWAYS BE THERE", sun_poster)
    showcase(SIDE_BAYS[1], lo, hi, w, "START AT THE BOTTOM\nTHE BOTTOM IS HIRING", ladder_poster)
    for i, b in enumerate(SIDE_BAYS[3:]):
        deco_window(b, lo, w, hi - lo, frame="white", blind=(0.45, 0.7)[i], rails=5)
        box((b, -0.06, lo - 0.01), (w + 0.2, 0.2, 0.07), CREAM, bevel=0)
    # ribs on the piers between them
    for x in (7.75, 8.0, 8.25, 4.95 - 0.27, 4.68 - 0.27, 4.95, -4.41, -4.68, -4.95):
        box((x, -0.02, 2.18), (0.12, 0.1, 2.5), CREAM, bevel=0)
    avenue_door()
    say("PERMANENCE HOUSE", (0, -0.375, 4.44), 0.36, "brass", "tall", deep=0.02, wide=5.5)


def house():
    line = corner_line(W, R, D)
    # walls: what is under and over the windows runs round the corner in one piece
    marks = [4.7, *(v for z in FLOORS for v in (z + SILL, z + HEAD)), TOP + 0.75]
    for a, b in zip(marks[::2], marks[1::2]):
        sweep(line, rect(-0.35, 0, a, b), BLUE)
    for i, z in enumerate(FLOORS):
        storey(CX, W, FRONT_BAYS, 2.3, z, (((1, 0.4), (3, 0.75)), ((0, 0.6),), ((2, 0.35), (3, 0.5)))[i])
        with kit.placed(-W, SIDE_MID, 0, -math.pi / 2):
            storey(-7.8, 7.8, [b for b in SIDE_BAYS if b], 2.0, z, (((0, 0.5), (2, 0.3)), ((3, 0.7),), ((1, 0.55),))[i])
        # the cream bands, with a step under each sill
        sweep(line, [(-0.2, z + SILL - 0.26), (0.05, z + SILL - 0.26), (0.05, z + SILL - 0.15), (0.13, z + SILL - 0.15), (0.13, z + SILL), (-0.2, z + SILL)], CREAM)
        sweep(line, rect(-0.2, 0.11, z + HEAD, z + HEAD + 0.13), CREAM)
    sweep(line, [(-0.42, TOP + 0.62), (0.08, TOP + 0.62), (0.08, TOP + 0.75), (0.16, TOP + 0.75), (0.16, TOP + 0.9), (-0.42, TOP + 0.9)], CREAM)
    # a ship's rail on it
    for z in (TOP + 1.2, TOP + 1.45):
        sweep(line, rect(-0.15, -0.11, z, z + 0.04), "white", whole=True)
    for x in (-3.0, -1.35, 0.3, 1.95, 3.6, 5.25, 6.9):
        box((x, 0.13, TOP + 1.17), (0.04, 0.04, 0.6), "white", bevel=0)
    for y in (4.6, 6.2, 7.8, 12.6, 14.2, 15.8, 17.6):
        box((-W + 0.13, y, TOP + 1.17), (0.04, 0.04, 0.6), "white", bevel=0)
    outline = [(p[0], p[1]) for p in corner_line(W - 0.05, 0.8, D - 0.1, 5)][::-1]
    # over the shop: a slab that is also its ceiling, and the ledge round it
    plate([*outline, (W - 0.05, D - 0.1)], 4.2, 4.71, "dark")
    sweep(corner_line(W, 0.8, D, 6), [(-0.3, 4.16), (0.26, 4.16), (0.26, 4.26), (0.36, 4.26), (0.36, 4.62), (0.26, 4.62), (0.26, 4.74), (-0.75, 4.74), (-0.75, 4.7), (-0.3, 4.7)], CREAM)
    # the floor behind the rail, the fifth storey, its roof
    ins = [(-W + 0.2, D - 0.2), *[(p[0], p[1]) for p in arc(CX, CY, R - 0.2, 180, 270, 6)], (W - 0.2, 0.2), (W - 0.2, D - 0.2)]
    plate(ins, TOP - 0.1, TOP + 0.1, "gravel")
    z5 = TOP + 0.05
    for (x0, x1, bays, w, at) in ((-3.6, W, FRONT_BAYS[1:], 2.3, (0, BACK, 0, 0)), (-7.78, 5.8, SIDE_BAYS[1:], 2.0, (-W + BACK, SIDE_MID, 0, -math.pi / 2))):
        with kit.placed(*at):
            c, l = (x0 + x1) / 2, x1 - x0
            for a, b in ((TOP, z5 + SILL), (z5 + HEAD, UPPER + 0.4)):
                box((c, 0.175, (a + b) / 2), (l, 0.35, b - a), BLUE, bevel=0)
            storey(x0, x1, bays, w, z5, ((1, 0.5),))
            for (z, o, h) in ((z5 + SILL - 0.15, 0.12, 0.15), (z5 + HEAD, 0.1, 0.13), (UPPER + 0.4, 0.14, 0.14)):
                box((c, 0.1 - o / 2, z + h / 2), (l + (-0.02 if z < UPPER else 0.1), o + 0.2, h), CREAM, bevel=0)
    box((0.8, 9.8, UPPER), (14.2, 16.2, 0.2), "gravel", bevel=0)
    tower()
    with kit.placed(-W, SIDE_MID, 0, -math.pi / 2):
        staircase()
        avenue_front()
    # the front's own step up, where the year stands
    for (w, h, o) in ((4.6, 1.3, 0.05), (3.4, 1.65, 0.12), (2.2, 2.0, 0.19)):
        box((1.2, 0.2 - (o + 0.4) / 2, TOP + h / 2), (w, o + 0.4, h), CREAM if o == 0.12 else BLUE, bevel=0)
    for (x, t) in ((-0.85, 1.8), (0.85, 1.8), (0, 2.25)):
        for k in ((-0.12, 0.12) if x else ()):
            box((1.2 + x + k, -0.34, TOP - 0.2 + t / 2), (0.1, 0.34, t + 0.4), CREAM, bevel=0)
    say("1931", (1.2, -0.402, TOP + 1.2), 0.8, "brass", "tall", deep=0.02, wide=1.3)
    # the piers either side of the shop
    sweep([(-7, 0, 0, -1, False), *arc(-7.2, 0.8, 0.8, 270, 180, 6), (-W, 0.81, -1, 0, False)], rect(-0.7, 0, 0, 4.2), CREAM)
    box((7.495, 0.25, 2.1), (0.99, 0.5, 4.2), CREAM, bevel=0)
    pier = [(-7, 0, 0, -1, False), *arc(-7.2, 0.8, 0.8, 270, 180, 6), (-W, 0.81, -1, 0, False)]
    right = [(W, 0, 0, -1, False), (7, 0, 0, -1, False)]
    for l in (pier, right):
        sweep(l, rect(-0.2, 0.07, 0, 0.8), NAVY)
        sweep(l, rect(-0.2, 0.11, 0.8, 0.88), "brass")
        for z in (3.565, 3.765, 3.965):
            sweep(l, rect(-0.2, 0.06, z, z + 0.07), BLUE)
    for x in (7.3, 7.5, 7.7):
        box((x, -0.02, 2.18), (0.09, 0.1, 2.5), CREAM, bevel=0)
    for a in (265, 235, 215, 185):
        t = math.radians(a)
        box((-7.2 + 0.8 * math.cos(t), 0.8 + 0.8 * math.sin(t), 2.18), (0.1, 0.09, 2.5), CREAM, bevel=0, rot=(0, 0, t))
    box((-7.1, 1.9, 2.1), (0.1, 3.3, 4.2), "dark", bevel=0)
    kit.wall(-7.3, 7.9, 0, 4.2, "dark", [(*WAY, 0, DOOR_H)], 3.55, 0.1)
    # the neighbour's side and the back
    box((W - 0.15, (D + 0.35) / 2, 7.4), (0.3, D - 0.35, 14.8), BLUE, bevel=0)
    box((W - 0.15, (BACK + 0.35 + D) / 2, (14.8 + UPPER + 0.4) / 2), (0.3, D - BACK - 0.35, UPPER + 0.4 - 14.8), BLUE, bevel=0)
    with kit.placed(0, D, 0, math.pi):
        holes = [(x - 0.6, x + 0.6, z + 0.9, z + 2.5) for z in FLOORS for x in (-5, 0, 5)]
        kit.wall(-7.7, 8, 0, TOP + 0.75, BLUE, holes)
        for (a, b, z, _) in holes:
            deco_window((a + b) / 2, z, b - a, 1.6, rails=1)
        for z in FLOORS:
            box((0.1, -0.02, z), (15.6, 0.1, 0.15), CREAM, bevel=0)
        kit.wall(-7.7, W - BACK - 0.35, TOP + 0.75, UPPER + 0.4, BLUE)
        limb((-2.6, -0.1, 0), (-2.6, -0.1, TOP), 0.06, "dark", seg=6, joint=False)
    # what stands on the roof
    box((3.2, 11, UPPER + 1.0), (3.4, 3.0, 1.9), BLUE, bevel=0)
    box((3.2, 11, UPPER + 2.0), (3.7, 3.3, 0.14), CREAM, bevel=0)
    box((3.2, 9.48, UPPER + 0.95), (0.9, 0.06, 1.6), "dark", bevel=0)
    for (x, y) in ((-2.5, 9), (-2.5, 13)):
        cyl((x, y, UPPER + 0.6), 0.22, 1.0, "steel", seg=8, bevel=0)
        cyl((x, y, UPPER + 1.15), 0.36, 0.2, "steel", r2=0.08, seg=8, bevel=0)
    # its walls; the shop and the back room are open
    for s in (-1, 1):
        kit.solid(s * 7, s * W, 0.0, SHOP, 4)
        kit.solid(s * ROOM[1], s * W, SHOP, D, 4)
    kit.solid(-W, W, ROOM[3], D, 4)
    kit.solid(-W, WAY[0], SHOP, ROOM[2] + 0.05, 4)
    kit.solid(WAY[1], W, SHOP, ROOM[2] + 0.05, 4)
    kit.solid(-W - 0.26, -W, SIDE_MID - 1.55, SIDE_MID + 1.55, 4)


# ---------------------------------------------------------------- what an office is made of

def filing_cabinet(x, y, drawers=4, m="steel", open_=(), files="cardboard"):
    """0.46 m wide, 0.6 deep; the drawers in open_ are pulled out, with their papers in them."""
    h = 0.34 * drawers + 0.06
    box((x, y, h / 2), (0.46, 0.6, h), m, bevel=0.008)
    for k in range(drawers):
        z = 0.05 + 0.34 * (k + 0.5)
        out = 0.38 if k in open_ else 0.0
        box((x, y - 0.31 - out, z), (0.42, 0.025, 0.31), m, bevel=0)
        if out:
            box((x, y - 0.3 - out / 2, z - 0.04), (0.38, out, 0.2), files, bevel=0)
            box((x + 0.03, y - 0.3 - out / 2, z + 0.08), (0.3, out * 0.6, 0.12), "paper", bevel=0, rot=(0.2, 0, 0))
        box((x, y - 0.335 - out, z + 0.03), (0.14, 0.03, 0.025), "brass", bevel=0)
        sheet(x, z + 0.09, 0.13, 0.05, y - 0.327 - out, "paper")


def office_desk(x, y, w=1.6, m="wood"):
    """A solid desk with a closed front towards the street and a leather top."""
    box((x, y, 0.75), (w, 0.8, 0.05), m, bevel=0.008)
    box((x, y - 0.02, 0.762), (w - 0.3, 0.55, 0.035), "case_green", bevel=0)
    for s in (-1, 1):
        box((x + s * (w / 2 - 0.22), y, 0.36), (0.4, 0.72, 0.72), m, bevel=0.008)
        for z in (0.2, 0.5):
            box((x + s * (w / 2 - 0.22), y - 0.365, z), (0.32, 0.02, 0.24), m, bevel=0.006)
    box((x, y - 0.3, 0.45), (w - 0.8, 0.04, 0.54), m, bevel=0)


def bankers_lamp(x, y, z=0.78, light="glow_lamp"):
    cyl((x, y, z + 0.015), 0.09, 0.03, "brass", seg=10, bevel=0)
    limb((x, y, z), (x, y, z + 0.32), 0.012, "brass", seg=6, joint=False)
    cyl((x, y, z + 0.34), 0.075, 0.34, "case_green", axis="X", seg=10, bevel=0)
    box((x, y, z + 0.275), (0.28, 0.08, 0.012), light, bevel=0)


def telephone(x, y, z=0.78):
    box((x, y, z + 0.04), (0.2, 0.18, 0.08), "black", bevel=0.02)
    cyl((x, y - 0.06, z + 0.09), 0.05, 0.03, "paper", seg=10, bevel=0)
    box((x, y + 0.02, z + 0.14), (0.24, 0.045, 0.04), "black", bevel=0.01)
    for s in (-1, 1):
        box((x + s * 0.1, y + 0.02, z + 0.115), (0.05, 0.055, 0.05), "black", bevel=0.01)


def typewriter(x, y, z=0.78):
    """Its keys are towards +Y."""
    box((x, y, z + 0.05), (0.34, 0.32, 0.1), "black", bevel=0.02)
    box((x, y - 0.06, z + 0.13), (0.3, 0.16, 0.08), "black", bevel=0.02)
    cyl((x, y - 0.09, z + 0.19), 0.022, 0.42, "steel", axis="X", seg=6, bevel=0)
    box((x, y - 0.1, z + 0.29), (0.22, 0.008, 0.2), "paper", bevel=0, rot=(0.15, 0, 0))
    for k in range(3):
        box((x, y + 0.06 + 0.04 * k, z + 0.112 - 0.012 * k), (0.26, 0.022, 0.012), "steel", bevel=0)


def papers(x, y, z=0.78, n=3, turn=0.1):
    for k in range(n):
        box((x + 0.01 * (k % 2), y, z + 0.02 + 0.035 * k), (0.22, 0.3, 0.034), ("paper", CREAM, "paper")[k % 3], bevel=0, rot=(0, 0, turn * (k + 1)))


def office_chair(x, y, turn=0.0, m="leather"):
    """A wooden swivel chair; its back is towards +Y before it is turned."""
    with kit.placed(x, y, 0, turn):
        box((0, 0, 0.47), (0.46, 0.44, 0.07), m, bevel=0.02)
        box((0, 0.22, 0.86), (0.42, 0.05, 0.36), m, bevel=0.02)
        for s in (-1, 1):
            box((s * 0.17, 0.225, 0.6), (0.035, 0.03, 0.3), "wood", bevel=0)
        cyl((0, 0, 0.27), 0.03, 0.36, "black", seg=6, bevel=0)
        for k in range(2):
            box((0, 0, 0.07), (0.52, 0.05, 0.05), "wood", bevel=0, rot=(0, 0, k * math.pi / 2 + 0.78))


def bench(x, y, w=2.2):
    """A slatted waiting bench with its back to +Y and iron legs."""
    for k in range(4):
        box((x, y - 0.17 + 0.115 * k, 0.45), (w, 0.09, 0.035), "wood", bevel=0.006)
    for z in (0.62, 0.74, 0.86):
        box((x, y + 0.25 + (z - 0.6) * 0.15, z), (w, 0.03, 0.09), "wood", bevel=0.006)
    for s in (-1, 1):
        a = x + s * (w / 2 - 0.2)
        limb((a, y - 0.2, 0), (a, y - 0.18, 0.44), 0.022, "black", seg=6, joint=False)
        limb((a, y + 0.27, 0), (a, y + 0.31, 0.92), 0.022, "black", seg=6, joint=False)
        box((a, y + 0.03, 0.425), (0.04, 0.46, 0.03), "black", bevel=0)
        limb((a, y - 0.2, 0.66), (a, y + 0.28, 0.68), 0.02, "black", seg=6, joint=False)
        limb((a, y - 0.19, 0.42), (a, y - 0.2, 0.66), 0.018, "black", seg=6, joint=False)
    kit.solid(x - w / 2, x + w / 2, y - 0.24, y + 0.33, 0.9)


def job_card(words, x, z, y, w=0.68, h=0.5, m="paper", filled=False):
    """A card in the window: one job in capitals, what it asks for under it."""
    sheet(x, z, w, h, y, m)
    head, rest = words.split("|")
    say(head, (x, y - 0.004, z + h * 0.24), 0.17, NAVY, "narrow", deep=0.002, wide=w * 0.9)
    say(rest, (x, y - 0.004, z - h * 0.18), 0.12, "black", "narrow", deep=0.002, wide=w * 0.88)
    if filled:
        with_stamp = say("FILLED", (x, y - 0.009, z), 0.26, "tape_red", "tall", deep=0.002, wide=w * 0.9)
        with_stamp.rotation_euler[1] = -0.25


def job_wall(x0, x1, y, z0=1.05, z1=2.5, left=None):
    """A board full of small cards. `left`: only these still hang there."""
    c, w = (x0 + x1) / 2, x1 - x0
    box((c, y, (z0 + z1) / 2), (w + 0.14, 0.05, z1 - z0 + 0.14), "wood", bevel=0.01)
    box((c, y - 0.02, (z0 + z1) / 2), (w, 0.03, z1 - z0), "cardboard", bevel=0)
    cols, rows = int(w / 0.3), int((z1 - z0) / 0.24)
    for i in range(cols):
        for j in range(rows):
            n = i * rows + j
            if n in left if left is not None else (n * 7) % 11 != 3:
                x, z = x0 + (i + 0.5) * w / cols, z0 + (j + 0.5) * (z1 - z0) / rows
                sheet(x, z, 0.23, 0.17, y - 0.04, ("paper", CREAM, "paper", "sticky", "paper")[(n * 3 + i) % 5])
                sheet(x, z + 0.045, 0.17, 0.03, y - 0.043, NAVY if n % 3 else "tape_red")
                sheet(x - 0.02, z - 0.02, 0.13, 0.012, y - 0.043, "black")


def velvet_rope(points, posts=True):
    """Brass posts with a red rope from one to the next."""
    for (x, y) in points if posts else ():
        cyl((x, y, 0.07), 0.15, 0.03, "brass", seg=12, bevel=0)
        cyl((x, y, 0.5), 0.022, 0.86, "brass", seg=6, bevel=0)
        sphere((x, y, 0.95), 0.045, "brass", seg=6)
    for (a, b) in zip(points, points[1:]):
        cable((*a, 0.86), (*b, 0.86), 0.17, 6, 0.022, "tape_red")


# ---------------------------------------------------------------- the tenants

def front(paint, trim="brass"):
    """The shop front all three share: thin frames, a panelled riser, a row of small panes on top, an open door."""
    kit.shopfront(-7, 7, door=DOOR, frame=paint, riser=paint, y=0.12, h=3.25, transom=2.6, door_w=DOOR_W, ajar=True)
    kit.solid(WAY[0] - 0.09, WAY[0] + 0.02, 0.0, 1.4, 2.4)
    for (a, b) in ((-7, WAY[0] - 0.08), (WAY[1] + 0.08, 7)):
        kit.solid(a, b, 0.0, 0.25, 3.3)
        n = round((b - a) / 1.7)
        for k in range(n):  # stepped panels in the riser
            x = a + (k + 0.5) * (b - a) / n
            box((x, 0.045, 0.25), (1.2, 0.03, 0.3), trim, bevel=0)
            box((x, 0.035, 0.25), (1.12, 0.03, 0.22), paint, bevel=0)


def agency_front(shut=False):
    front(NAVY)
    if not shut:
        name_board("HIRE & SONS", -7, 7, 3.3, NAVY, CREAM)
    for s in (-1, 1):  # suns at both ends of the sign
        sunburst(s * 5.6, 3.44, 0.5, -0.155, "brass", rays=7, inner=0.25)


def wainscot():
    """Along the shop's back wall, either side of the door."""
    for (a, b) in ((-6.95, WAY[0] - 0.08), (WAY[1] + 0.08, 6.95)):
        box(((a + b) / 2, 3.13, 0.5), (b - a, 0.06, 0.96), "wood", bevel=0)
        box(((a + b) / 2, 3.11, 0.99), (b - a, 0.1, 0.05), "wood", bevel=0)


def people():
    kit.shop_room(-7, 7, floor="wood", walls=CREAM, way=(*WAY, DOOR_H))
    agency_front()
    say("A POSITION FOR EVERYONE", (4.5, 0.095, 2.92), 0.3, NAVY, "tall", deep=0.004, wide=4.4)
    # the wall of jobs
    job_wall(-6.6, -0.9, 3.12)
    notice("TODAY'S POSITIONS", (-3.75, 3.1, 2.82), 3.6, 0.36, NAVY, CREAM, font="serif", size=0.26)
    wainscot()
    # the desks, each with a chair for who is looking for something
    for x, sign in ((-4.0, "HIRE"), (4.7, "SONS")):
        office_desk(x, 1.2)
        office_chair(x, 2.0, 0.2)
        bankers_lamp(x - 0.6, 1.15)
        telephone(x + 0.25, 1.1)
        papers(x + 0.6, 1.2)
        typewriter(x - 0.15, 1.25)
        notice(sign, (x, 0.81, 0.88), 0.6, 0.2, NAVY, "brass", font="serif", size=0.16, y_deep=0.03)
        office_chair(x + 1.35, 1.0, -1.9)
        kit.solid(x - 0.8, x + 0.8, 0.75, 1.62, 1.2)
        kit.solid(x - 0.3, x + 0.3, 1.62, 2.28, 1.1)
        kit.solid(x + 1.05, x + 1.65, 0.7, 1.3, 1.1)
    # filing cabinets, and over them the founder
    for k in range(8):
        filing_cabinet(2.6 + k * 0.49, 2.85, open_=(2,) if k == 1 else ())
    kit.solid(2.35, 6.3, 2.5, SHOP, 1.5)
    kit.solid(2.86, 3.32, 2.12, 2.5, 1.5)
    for k in range(3):
        papers(3.1 + k * 1.2, 2.85, 1.42, 2 + k, 0.2)
    box((3.4, 3.13, 2.25), (0.9, 0.05, 1.1), "brass", bevel=0.01)
    sheet(3.4, 2.25, 0.76, 0.96, 3.1, "leather")
    flat([(3.1, 1.77), (3.7, 1.77), (3.62, 2.1), (3.5, 2.18), (3.3, 2.18), (3.18, 2.1)], 3.096, NAVY)
    disc(3.4, 2.34, 0.15, 3.092, "cardboard", 14)
    box((5.4, 3.12, 2.3), (0.62, 0.05, 0.62), "wood", bevel=0.01)
    disc(5.4, 2.3, 0.26, 3.09, "paper", 18)
    limb((5.4, 3.08, 2.3), (5.4, 3.08, 2.49), 0.012, "black", seg=4, joint=False)
    limb((5.4, 3.08, 2.3), (5.52, 3.08, 2.25), 0.014, "black", seg=4, joint=False)
    # cards in the window, on two wires
    jobs = ("TYPIST|60 WORDS A MINUTE\nANY WORDS", "BOOKKEEPER|MUST LIKE BOOKS", "CLERK|DUTIES: CLERKING", "LIFT OPERATOR|ROOM TO GROW",
            "ASSISTANT|TO THE ASSISTANT", "TRANSLATOR|JOB FOR LIFE", "LAMPLIGHTER|START AT DUSK", "MANAGER|NO EXPERIENCE\nREQUIRED")
    for k, words in enumerate(jobs):
        job_card(words, (-6.58, -5.86, -3.48, -2.76)[k % 4], 2.05 if k < 4 else 1.45, 0.095, filled=k == 6)
    for x in (-6.22, -3.12):
        for z in (2.33, 1.73):
            box((x, 0.1, z), (1.44, 0.006, 0.006), "brass", bevel=0)
    # on the pavement: where one waits to be somebody
    bench(-5.0, -0.7)
    chalk_board(3.0, -1.0, "WE FIND\nPEOPLE\nFOR\nPEOPLE")
    kit.blade_sign("JOBS", 6.8, 3.7, NAVY, CREAM, font="narrow", h=0.5)
    kit.person(-2.4, -0.75, math.pi)
    kit.person(3.7, 2.0, 0.2)


def closing():
    kit.shop_room(-7, 7, floor="wood", walls=CREAM, rows=1, way=(*WAY, DOOR_H))
    agency_front(shut=True)
    # the sign is on its way out
    name_board("", -7, 7, 3.3, NAVY, CREAM)
    say("HIRE &", (-1.05, -0.152, 3.72), 0.66, CREAM, "serif")
    sons = say("SONS", (1.55, -0.165, 3.62), 0.66, CREAM, "serif")
    sons.rotation_euler[1] = 0.13
    job_wall(-6.6, -0.9, 3.12, left=(8, 51, 73))
    notice("TODAY'S POSITIONS", (-3.75, 3.1, 2.82), 3.6, 0.36, NAVY, CREAM, font="serif", size=0.26)
    wainscot()
    office_desk(5.1, 1.2)
    telephone(5.3, 1.1)
    papers(4.6, 1.25, n=2)
    for k in range(5):
        filing_cabinet(2.6 + k * 0.49 + (0.3 if k > 2 else 0), 2.85, open_=((3, 1), (), (2,), (0, 3), (1,))[k])
    kit.solid(2.35, 5.1, 2.5, SHOP, 1.5)
    kit.solid(2.37, 2.83, 2.12, 2.5, 1.5)
    kit.solid(3.36, 5.1, 2.12, 2.5, 1.5)
    kit.solid(4.3, 5.9, 0.75, 1.65, 1.2)
    office_chair(-4.4, 1.6, 2.3)
    kit.solid(-4.75, -4.05, 1.25, 1.95, 1.1)
    # the news, on paper and on the panes
    for (x, w) in ((-4.68, 1.42), (6.16, 1.5)):
        box((x, 0.1, 1.55), (w, 0.01, 1.95), "cardboard", bevel=0)
    notice("CLOSING DOWN\nALL POSITIONS TERMINATED", (4.1, 0.03, 2.05), 2.7, 0.95, "tape_red", "white", font="tall")
    job_card("LAST VACANCY|PERSON TO CLOSE\nTHE AGENCY", -6.22, 1.75, 0.095, 1.2, 0.74, "sticky")
    paper_notice("AFTER 95 YEARS\nWE ARE PLEASED\nTO ANNOUNCE THAT\nNOBODY IS NEEDED", -1.58, 1.65, 1.15, 1.1, "paper", "black", y=0.095, size=0.15)
    paper_notice("BACK\nNEVER", 2.45, 1.95, 0.42, 0.5, "paper", "tape_red", y=0.085)
    # what goes with the family, and what goes in the skip
    for i, (x, y, z, s, t) in enumerate(((-0.6, -0.65, 0, 0.55, 0.1), (-1.25, -0.75, 0, 0.5, -0.2), (-0.85, -0.68, 0.55, 0.42, 0.4), (-2.0, 1.2, 0, 0.6, 0.3), (-0.7, 1.8, 0, 0.55, 0.8))):
        box((x, y, z + s / 2 + 0.002), (s, s, s), "cardboard", bevel=0.008, rot=(0, 0, t))
        box((x, y, z + s + 0.004), (s, 0.07, 0.004), "sticky", bevel=0, rot=(0, 0, t))
    say("SONS", (-1.25, -1.04, 0.27), 0.15, "black", "narrow").rotation_euler[2] = -0.2
    kit.solid(-1.55, -0.3, -1.05, -0.35, 1)
    kit.solid(-2.4, -1.6, 0.8, 1.6, 1)
    kit.solid(-1.1, -0.3, 1.4, 2.2, 1)
    bench(-5.0, -0.7)
    filing_cabinet(5.9, -0.75, 3, open_=(1,))
    notice("FREE\n(LIKE US)", (5.9, -1.09, 0.92), 0.4, 0.3, "paper", "black", font="narrow", size=0.1, y_deep=0.01)
    kit.solid(5.66, 6.14, -1.44, -0.44, 1.1)
    chalk_board(3.0, -1.0, "WE FOUND\nEVERYONE\nA JOB\n(ALMOST)")
    kit.person(-5.0, -1.3, 0.2)
    kit.person(3.3, 1.5)


def mannequin(x, y, z=0.0, turn=0.0, suit=NAVY, shirt="paper", tie="tape_red", skin="plaster"):
    """A shop-window dummy that sits, its hands on a desk 0.76 m high in front of it (-Y before it is turned)."""
    with kit.placed(x, y, z, turn):
        for s in (-1, 1):
            taper((s * 0.1, 0, 0.55), (s * 0.12, -0.44, 0.54), 0.085, 0.065, suit, seg=8)
            taper((s * 0.12, -0.44, 0.54), (s * 0.12, -0.46, 0.1), 0.065, 0.05, suit, seg=8)
            box((s * 0.12, -0.52, 0.05), (0.09, 0.26, 0.09), "black", bevel=0.02)
            taper((s * 0.21, 0.02, 1.04), (s * 0.27, -0.1, 0.83), 0.06, 0.05, suit, seg=8)
            taper((s * 0.27, -0.1, 0.83), (s * 0.13, -0.4, 0.82), 0.05, 0.038, suit, seg=8)
            sphere((s * 0.12, -0.46, 0.815), 0.045, skin, scale=(0.8, 1.4, 0.55), seg=8)
        loft((0, 0, 0), ((0, 0.46, 0.15, 0.12), (0, 0.56, 0.18, 0.13), (0, 0.75, 0.165, 0.11), (0, 0.95, 0.2, 0.125), (0.01, 1.08, 0.2, 0.11), (0.01, 1.14, 0.08, 0.07)), suit, 14)
        flat([(0, 0.8), (0.06, 1.1), (-0.06, 1.1)], -0.133, shirt)
        flat([(0, 0.8), (0.022, 0.85), (0.012, 1.08), (-0.012, 1.08), (-0.022, 0.85)], -0.139, tie)
        cyl((0, 0.01, 1.17), 0.05, 0.12, skin, seg=8, bevel=0)
        sphere((0, -0.015, 1.34), 0.105, skin, scale=(0.86, 1.0, 1.25), seg=14)
        box((0, -0.12, 1.33), (0.022, 0.03, 0.05), skin, bevel=0.005)


def stapler(x, y, z, long=0.3, turn=0.0):
    k = long / 0.3
    with kit.placed(x, y, z, turn):
        box((0, 0, 0.012 * k), (long, 0.07 * k, 0.024 * k), "black", bevel=0.005)
        box((0.01 * k, 0, 0.075 * k), (0.28 * k, 0.045 * k, 0.03 * k), "white", bevel=0.003, rot=(0, -0.16, 0))
        box((0.01 * k, 0, 0.105 * k), (0.29 * k, 0.06 * k, 0.04 * k), "tape_red", bevel=0.012, rot=(0, -0.16, 0))
        box((0.12 * k, 0, 0.06 * k), (0.05 * k, 0.066 * k, 0.1 * k), "black", bevel=0.005)


def docent(x, y, name, h=1.5, facing=0.0, cap=False):
    """A museum guide on one wheel: white shell, a dark face with two lights, a bow tie. Its head nods."""
    k = h / 1.5
    cyl((x, y, 0.12 * k), 0.12 * k, 0.1 * k, "black", axis="X", seg=14, bevel=0)
    c, s = math.cos(facing), math.sin(facing)

    def at(dx, dy, z):
        return (x + k * (dx * c - dy * s), y + k * (dx * s + dy * c), z * k)
    loft((x, y, 0), ((0, 0.16 * k, 0.14 * k, 0.13 * k), (0, 0.3 * k, 0.2 * k, 0.17 * k), (0, 0.7 * k, 0.16 * k, 0.13 * k), (0, 1.0 * k, 0.2 * k, 0.14 * k), (0, 1.1 * k, 0.12 * k, 0.1 * k)), "white", 14)
    for sx in (-1, 1):
        limb(at(sx * 0.21, 0, 1.0), at(sx * 0.27, -0.05, 0.75), 0.035 * k, "black", seg=6)
        limb(at(sx * 0.27, -0.05, 0.75), at(sx * 0.2, -0.25, 0.72), 0.03 * k, "white", seg=6)
        box(at(sx * 0.05, -0.15, 1.0), (0.09 * k, 0.03 * k, 0.07 * k), "tape_red", bevel=0, rot=(0, 0, facing))
    limb(at(0, 0, 1.08), at(0, 0, 1.22), 0.035 * k, "black", seg=6, joint=False)
    with part(f"move_nod_{name}", at(0, 0, 1.2)):
        box(at(0, 0, 1.33), (0.34 * k, 0.26 * k, 0.26 * k), "white", bevel=0.05, rot=(0, 0, facing))
        box(at(0, -0.13, 1.33), (0.28 * k, 0.02 * k, 0.17 * k), "black", bevel=0.004, rot=(0, 0, facing))
        for sx in (-0.07, 0.07):
            box(at(sx, -0.143, 1.34), (0.05 * k, 0.012 * k, 0.07 * k), "glow_cyan", bevel=0, rot=(0, 0, facing))
        if cap:
            cyl(at(0, 0, 1.49), 0.15 * k, 0.07 * k, CORAL, seg=12, bevel=0)
            box(at(0, -0.17, 1.465), (0.24 * k, 0.16 * k, 0.015), CORAL, bevel=0, rot=(0, 0, facing))


def diorama(x, y0, y1, w, wall, title, years, h=2.75):
    """A stage 0.2 m high with a painted back and sides, a lamp over it and its label in front."""
    y, d = (y0 + y1) / 2, y1 - y0
    box((x, y, 0.13), (w, d, 0.2), NAVY, bevel=0.01)
    box((x, y, 0.235), (w - 0.1, d - 0.1, 0.02), "marble", bevel=0)
    box((x, y1 - 0.03, 0.2 + h / 2), (w, 0.06, h), wall, bevel=0)
    for s in (-1, 1):
        box((x + s * (w / 2 - 0.04), y + d * 0.15, 0.2 + h / 2), (0.08, d * 0.7, h), NAVY, bevel=0)
    box((x, y0 + d * 0.3, h + 0.05), (w, 0.1, 0.34), NAVY, bevel=0.01)
    say(title, (x, y0 + d * 0.3 - 0.056, h + 0.05), 0.24, "brass", "serif", deep=0.01, wide=w * 0.9)
    box((x, y0 + d * 0.3 + 0.12, h + 0.02), (w - 0.3, 0.1, 0.05), "glow_cool", bevel=0)
    # the label, on a slanted stand
    box((x + w * 0.28, y0 - 0.1, 0.45), (0.05, 0.05, 0.9), "brass", bevel=0)
    with kit.placed(x + w * 0.28, y0 - 0.14, 0.95):
        box((0, 0, 0), (0.78, 0.03, 0.36), CREAM, bevel=0.006)
        say(years, (0, -0.02, 0), 0.1, "black", "narrow", deep=0.002, wide=0.7)


def agent_poster(x, z, w, h, y):
    """The travel agent: a sun, a sea, an aeroplane, and the desk where one asked for them."""
    sheet(x, z, w, h, y + 0.004, CREAM)
    sheet(x, z + h * 0.12, w * 0.9, h * 0.66, y, "stucco_blue")
    disc(x + w * 0.16, z + h * 0.02, w * 0.25, y - 0.003, "brass", 20, 0, 180)
    sheet(x, z - h * 0.09, w * 0.9, h * 0.24, y - 0.004, NAVY)
    for k in range(3):
        sheet(x + w * 0.16, z - h * (0.02 + 0.05 * k), w * (0.42 - 0.1 * k), 0.018, y - 0.007, "brass")
    # the aeroplane
    a = x - w * 0.12, z + h * 0.32
    flat([(a[0] - 0.3, a[1] - 0.10), (a[0] + 0.27, a[1] + 0.07), (a[0] + 0.33, a[1] + 0.13), (a[0] + 0.25, a[1] + 0.14), (a[0] - 0.32, a[1] - 0.04)], y - 0.005, "paper")
    flat([(a[0] - 0.02, a[1]), (a[0] + 0.1, a[1] - 0.22), (a[0] + 0.16, a[1] - 0.2), (a[0] + 0.12, a[1] + 0.05)], y - 0.008, CORAL)
    flat([(a[0] - 0.32, a[1] - 0.06), (a[0] - 0.24, a[1] - 0.04), (a[0] - 0.33, a[1] + 0.12), (a[0] - 0.39, a[1] + 0.1)], y - 0.008, CORAL)
    # the agent
    b = x - w * 0.24, z - h * 0.21
    flat([(b[0] - 0.19, b[1]), (b[0] + 0.19, b[1]), (b[0] + 0.15, b[1] + 0.27), (b[0] + 0.05, b[1] + 0.33), (b[0] - 0.05, b[1] + 0.33), (b[0] - 0.15, b[1] + 0.27)], y - 0.009, CORAL)
    disc(b[0], b[1] + 0.43, 0.095, y - 0.009, "plaster", 14)
    disc(b[0], b[1] + 0.455, 0.1, y - 0.012, "black", 10, 0, 180)
    say("THE TRAVEL AGENT", (x, y - 0.006, z - h * 0.3), 0.19, NAVY, "tall", deep=0.003, wide=w * 0.88)
    say("THEY KNEW A NICE LITTLE HOTEL", (x, y - 0.006, z - h * 0.42), 0.13, CORAL, "tall", deep=0.003, wide=w * 0.88)


def ai():
    kit.shop_room(-7, 7, floor="marble", walls="white", light="glow_cool", rows=3, way=(*WAY, DOOR_H))
    front("black")
    name_board("THE MUSEUM OF JOBS", -7, 7, 3.3, "white", NAVY)
    box((-4.1, 0.05, 2.92), (5.0, 0.05, 0.44), "black", bevel=0)
    say("SEE A REAL ACCOUNTANT", (-4.1, 0.02, 2.92), 0.34, "glow_cyan", "tech", deep=0.01, wide=4.7)
    # the accountant
    x = -4.1
    diorama(x, 0.8, 2.8, 4.6, BLUE, "THE ACCOUNTANT", "ACCOUNTANT\nc. 1494 - LAST SPRING\nDO NOT ASK HIM\nABOUT TAX")
    with kit.placed(x + 0.1, 1.65, 0.245, -0.6):
        office_desk(0, 0, 1.7)
        bankers_lamp(-0.65, 0, light="glow_cool")
        papers(0.62, 0.0, n=5)
        # an adding machine with its paper
        box((0.1, -0.12, 0.84), (0.26, 0.26, 0.12), "black", bevel=0.02)
        box((0.1, -0.2, 0.96), (0.1, 0.006, 0.2), "paper", bevel=0)
        cyl((-0.33, -0.15, 0.83), 0.04, 0.1, "paper", seg=8, bevel=0)
        office_chair(0, 0.62, m="wood")
    c, s = math.cos(-0.6), math.sin(-0.6)
    mannequin(x + 0.1 - 0.58 * s, 1.65 + 0.58 * c, 0.245, -0.6, suit=NAVY)
    # the visor of the trade
    with kit.placed(x + 0.1 - 0.58 * s, 1.65 + 0.58 * c, 0.245, -0.6):
        cyl((0, -0.01, 1.40), 0.112, 0.03, "case_green", seg=14, bevel=0)
        box((0, -0.15, 1.385), (0.17, 0.11, 0.01), "case_green", bevel=0, rot=(0.25, 0, 0))
    filing_cabinet(x + 1.85, 2.4, 3, "white", (2,), "paper")
    box((x + 1.85, 2.4, 0.23), (0.44, 0.5, 0.05), "black", bevel=0)
    # what he looked at all day
    box((x - 1.35, 2.73, 2.0), (1.1, 0.03, 0.9), "paper", bevel=0)
    for k in range(6):
        box((x - 1.78 + k * 0.17, 2.71, 1.67 + 0.03 * k), (0.11, 0.02, 0.12 + 0.08 * k), "case_green" if k < 5 else "tape_red", bevel=0)
    velvet_rope([(-6.5, 0.42), (-5.0, 0.4), (-3.5, 0.4), (-1.75, 0.42)])
    kit.solid(-6.42, -1.78, 0.6, 2.8, 2.5)
    kit.solid(-6.65, -1.6, 0.27, 0.6, 1.1)
    # those who came to see him
    docent(-0.7, 1.0, "guide", 1.7, -0.35)
    kit.solid(-1.1, -0.42, 0.68, 1.25, 1.7)
    docent(-5.7, -0.75, "visitor", 1.05, math.pi - 0.3, cap=True)
    kit.solid(-5.9, -5.5, -0.95, -0.55, 1.05)
    # the stapler
    x = 2.75
    box((x, 0.7, 0.5), (0.8, 0.7, 0.96), "white", bevel=0.015)
    box((x, 0.7, 1.0), (0.86, 0.76, 0.05), "brass", bevel=0)
    box((x, 0.7, 1.06), (0.62, 0.44, 0.07), "tape_red", bevel=0.025)
    stapler(x, 0.7, 1.095, 0.44, 0.25)
    box((x, 0.7, 1.33), (0.78, 0.68, 0.6), "glass", bevel=0)
    for (sx, sy) in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        box((x + sx * 0.395, 0.7 + sy * 0.345, 1.33), (0.015, 0.015, 0.6), "brass", bevel=0)
    box((x, 0.7, 1.64), (0.82, 0.72, 0.03), "brass", bevel=0)
    notice("STAPLER\nPURPOSE\nUNKNOWN", (x, 0.34, 0.72), 0.56, 0.4, CREAM, "black", font="narrow", size=0.12, y_deep=0.02)
    kit.solid(x - 0.43, x + 0.43, 0.32, 1.08, 1.7)
    # the travel agent, larger than in life
    box((5.6, 3.1, 1.7), (2.5, 0.08, 2.5), "brass", bevel=0.01)
    box((3.2, 3.12, 2.1), (2.0, 0.06, 0.9), "black", bevel=0)
    say("NEXT SHOW: 3 PM\nA MAN SENDS A FAX", (3.2, 3.08, 2.1), 0.26, "glow_cyan", "tech", wide=1.8)
    agent_poster(5.6, 1.7, 2.35, 2.35, 3.05)
    box((4.5, 0.05, 2.92), (4.7, 0.05, 0.44), "black", bevel=0)
    say("EXIT THROUGH THE JOB MARKET", (4.5, 0.02, 2.92), 0.28, "glow_cyan", "plain", deep=0.004, wide=4.3)
    # tickets, from a machine
    x = 5.9
    box((x, -0.6, 0.06), (0.62, 0.52, 0.12), "black", bevel=0.01)
    box((x, -0.6, 0.87), (0.54, 0.42, 1.5), "agency_coral", bevel=0.03)
    box((x, -0.8, 1.27), (0.44, 0.04, 0.5), "black", bevel=0.008)
    sheet(x, 1.27, 0.4, 0.46, -0.824, "black")
    say("ADULTS $24\nROBOTS FREE\nEX-STAFF $30", (x, -0.829, 1.27), 0.12, "glow_cyan", "narrow", deep=0.002, wide=0.37)
    box((x + 0.1, -0.82, 0.85), (0.2, 0.03, 0.05), "black", bevel=0)
    box((x + 0.1, -0.86, 0.82), (0.12, 0.1, 0.006), "brass", bevel=0, rot=(0.3, 0, 0))
    box((x - 0.14, -0.82, 0.86), (0.09, 0.03, 0.12), "white", bevel=0)
    box((x, -0.6, 1.73), (0.6, 0.3, 0.24), NAVY, bevel=0.01)
    say("TICKETS", (x, -0.757, 1.73), 0.17, CREAM, "tall", deep=0.003, wide=0.52)
    kit.solid(x - 0.31, x + 0.31, -0.86, -0.34, 1.85)
    velvet_rope([(4.7, -0.5), (4.7, -1.4), (3.2, -1.4)])
    for (px, py) in ((4.7, -0.5), (4.7, -1.4), (3.2, -1.4)):
        kit.solid(px - 0.13, px + 0.13, py - 0.13, py + 0.13, 1.0)
    kit.solid(4.65, 4.75, -1.4, -0.5, 0.95, 0.5)  # and their ropes
    kit.solid(3.2, 4.7, -1.45, -1.35, 0.95, 0.5)
    chalk_board(-1.2, -1.0, "TODAY\nLUNCH HOUR\nRE-ENACTED", m="white", ink="black")
    kit.person(-3.6, -0.8, math.pi)


# ---------------------------------------------------------------- the back room

def lining(m, z0, z1, out=0.0):
    """Something along all four walls of the back room, except in its doorway: `out` metres into the room."""
    x0, x1, y0, y1, _ = ROOM
    t, z, h = 0.08 + out, (z0 + z1) / 2, z1 - z0
    for s in (-1, 1):
        box((s * (x1 + 0.08 - t / 2), (y0 + y1) / 2, z), (t, y1 - y0, h), m, bevel=0)
    box((0, y1 + 0.08 - t / 2, z), (x1 - x0, t, h), m, bevel=0)
    way = [(*WAY, 0, DOOR_H)] if z0 < DOOR_H else []
    kit.wall(x0, x1, z0, z1, m, way, y0, 0.04 + out)


def tiles():
    """Linoleum in two colours, a tile a cell; round the part where things are built runs a brass strip."""
    x0, x1, y0, y1, _ = ROOM
    kinds = {CREAM: ([], []), "agency_lino": ([], [])}
    xs = [x0, *range(-7, 8), x1]
    ys = [y0 - 0.1, *(CELLS[2] + k for k in range(-2, 10)), y1]
    for i, (a, b) in enumerate(zip(xs, xs[1:])):
        for k, (c, d) in enumerate(zip(ys, ys[1:])):
            verts, faces = kinds[CREAM if (i + k) % 2 else "agency_lino"]
            n = len(verts)
            verts += [(a, c, 0.012), (b, c, 0.012), (b, d, 0.012), (a, d, 0.012)]
            faces.append((n, n + 1, n + 2, n + 3))
    for m, (verts, faces) in kinds.items():
        mesh(verts, faces, m)
    a, b, c, d = CELLS
    for (cx, cy, w, l) in (((a + b) / 2, c, b - a, 0.04), ((a + b) / 2, d, b - a, 0.04), (a, (c + d) / 2, 0.04, d - c), (b, (c + d) / 2, 0.04, d - c)):
        box((cx, cy, 0.012), (w, l, 0.008), "brass", bevel=0)


def shelf_unit(w, h, d=0.42, shelves=5):
    """Steel shelves full of binders and boxes, their back to +Y at y = 0."""
    for s in (-1, 1):
        for y in (-d + 0.02, -0.02):
            box((s * (w / 2 - 0.02), y, h / 2), (0.04, 0.04, h), "dark", bevel=0)
    colours = ("tape_red", NAVY, "case_green", "cardboard", CREAM)
    for k in range(shelves):
        z = 0.1 + k * (h - 0.2) / (shelves - 1)
        box((0, -d / 2, z), (w, d, 0.03), "steel", bevel=0)
        if k == shelves - 1:
            continue
        x, n = -w / 2 + 0.08, k * 7
        while x < w / 2 - 0.4:
            n += 1
            if n % 5 == 0:  # a box
                box((x + 0.17, -d / 2, z + 0.145), (0.32, 0.32, 0.26), "cardboard", bevel=0)
                sheet(x + 0.17, z + 0.15, 0.16, 0.09, -d / 2 - 0.163, "paper")
                x += 0.38
                continue
            many = 3 + n % 3  # binders of one colour stand together
            box((x + many * 0.04, -d / 2, z + 0.17), (many * 0.08 - 0.01, 0.28, 0.31), colours[n % 5], bevel=0)
            sheet(x + many * 0.04, z + 0.2, many * 0.08 - 0.05, 0.1, -d / 2 - 0.142, "paper")
            x += many * 0.08 + 0.02


def coat(x, m, cap):
    """On a hook at 1.7 m, against a wall at y = 0."""
    limb((x, 0, 1.72), (x, -0.1, 1.72), 0.012, "brass", seg=6, joint=False)
    loft((x, -0.1, 0), ((0, 0.72, 0.21, 0.07), (0, 1.1, 0.19, 0.08), (0, 1.5, 0.2, 0.08), (0, 1.64, 0.07, 0.05)), m, 10)
    cyl((x, -0.11, 1.8), 0.17, 0.025, cap, seg=14, bevel=0)
    cyl((x, -0.11, 1.86), 0.1, 0.11, cap, seg=14, bevel=0)


def back():
    """Where the sons did what the shop promises. The aisle round the cells is theirs, for now."""
    x0, x1, y0, y1, top = ROOM
    tiles()
    lining(CREAM, 0, top + 0.02)
    lining(NAVY, 0, 1.0, 0.02)
    lining("brass", 1.0, 1.04, 0.035)
    lining("white", top - 0.16, top, 0.06)
    # the doorway, through both walls
    for x in (WAY[0] - 0.03, WAY[1] + 0.03):
        box((x, (SHOP + y0) / 2, DOOR_H / 2), (0.06, y0 - SHOP + 0.16, DOOR_H), "wood", bevel=0)
    box((DOOR, (SHOP + y0) / 2, DOOR_H + 0.03), (DOOR_W + 0.12, y0 - SHOP + 0.16, 0.06), "wood", bevel=0)
    box((DOOR, (3.2 + y0) / 2, 0.02), (DOOR_W, y0 - 3.2, 0.05), "wood", bevel=0)
    # along the wall to the shop: three desks for three sons, who face it
    for k in range(3):
        x = -1.5 - 2.05 * k
        with kit.placed(x, 4.12, 0, math.pi):
            notice("SON", (0, -0.42, 0.9), 0.44, 0.2, NAVY, "brass", font="serif", size=0.15, y_deep=0.03)
        office_desk(x, 4.12, 1.4)
        office_chair(x, 4.85, (0.3, -0.2, 0.9)[k])
        bankers_lamp(x - 0.5, 4.05)
        ((lambda: typewriter(x + 0.1, 4.15)), (lambda: papers(x + 0.1, 4.15, n=6)), (lambda: telephone(x + 0.1, 4.1)))[k]()
        papers(x + 0.5, 4.15, n=2 + k)
        kit.solid(x - 0.7, x + 0.7, y0, 4.54, 1.1)
        kit.solid(x - 0.3, x + 0.3, 4.54, 5.12, 1.1)
    with kit.placed(-3.55, y0 + 0.09, 0, math.pi):
        notice("DON'T THINK. MATCH.", (0, 0, 2.2), 3.0, 0.5, NAVY, CREAM, font="serif", size=0.3)
    # the other side of the door: everybody they ever placed
    for k in range(8):
        with kit.placed(2.85 + k * 0.5, 4.02, 0, math.pi):
            filing_cabinet(0, 0, open_=(3,) if k == 5 else ())
    kit.solid(2.6, 6.6, y0, 4.36, 1.5)
    kit.solid(5.1, 5.6, 4.36, 4.75, 1.5)
    for (x, s) in ((3.1, 0.5), (3.7, 0.42), (6.1, 0.46)):
        box((x, 4.0, 1.42 + s / 2), (s, s, s), "cardboard", bevel=0.008, rot=(0, 0, 0.2 - x * 0.05))
    with kit.placed(4.6, y0 + 0.09, 0, math.pi):
        notice("PEOPLE, A - Z", (0, 0, 2.4), 2.0, 0.34, CREAM, NAVY, font="serif", size=0.22)
    # shelves on the neighbour's side
    with kit.placed(x1 - 0.03, 10.6, 0, -math.pi / 2):
        for k in (-1, 0, 1):
            with kit.placed(k * 2.0, 0, 0):
                shelf_unit(1.96, 2.3)
    kit.solid(x1 - 0.47, x1, 7.6, 13.6, 2.3)
    # on the avenue's side: coats, a board nobody has touched since it filled up, a radiator
    with kit.placed(x0 + 0.03, 10.6, 0, math.pi / 2):
        box((-2.6, -0.02, 1.72), (1.7, 0.03, 0.14), "wood", bevel=0)
        for k, (m, cap) in enumerate((("leather", "black"), (NAVY, NAVY), ("case_green", "leather"))):
            coat(-3.15 + k * 0.55, m, cap)
        job_wall(-1.0, 1.9, -0.04, 1.25, 2.6)
        notice("POSITIONS FILLED BY HAND", (0.45, -0.04, 2.86), 2.7, 0.26, NAVY, CREAM, font="serif", size=0.17)
        for k in range(12):
            box((2.6 + k * 0.1, -0.1, 0.5), (0.07, 0.12, 0.7), "white", bevel=0)
        for z in (0.2, 0.8):
            box((3.15, -0.1, z), (1.2, 0.05, 0.05), "white", bevel=0)
    kit.solid(x0, x0 + 0.22, 7.1, 8.8, 1.9)
    kit.solid(x0, x0 + 0.22, 13.1, 14.4, 1.0)
    # the end wall: who they are; the founder watches
    say("HIRE & SONS", (0, y1 - 0.03, 3.3), 0.62, NAVY, "serif", deep=0.03)
    say("A PERSON FOR EVERY PLACE SINCE 1931", (0, y1 - 0.01, 2.82), 0.2, NAVY, "tall")
    box((-5.4, y1 - 0.04, 2.35), (1.0, 0.05, 1.3), "brass", bevel=0.01)
    sheet(-5.4, 2.35, 0.86, 1.16, y1 - 0.07, "leather")
    flat([(-5.76, 1.78), (-5.04, 1.78), (-5.14, 2.18), (-5.29, 2.28), (-5.51, 2.28), (-5.66, 2.18)], y1 - 0.074, NAVY)
    disc(-5.4, 2.48, 0.19, y1 - 0.078, "cardboard", 14)
    box((5.4, y1 - 0.04, 2.5), (0.74, 0.05, 0.74), "wood", bevel=0.01)
    disc(5.4, 2.5, 0.32, y1 - 0.07, "paper", 20)
    limb((5.4, y1 - 0.08, 2.5), (5.4, y1 - 0.08, 2.74), 0.014, "black", seg=4, joint=False)
    limb((5.4, y1 - 0.08, 2.5), (5.25, y1 - 0.08, 2.44), 0.016, "black", seg=4, joint=False)
    # tea, and what is thrown away
    box((-5.4, y1 - 0.3, 0.45), (2.0, 0.5, 0.9), "wood", bevel=0.01)
    box((-5.4, y1 - 0.3, 0.92), (2.1, 0.56, 0.05), "marble", bevel=0)
    cyl((-5.9, y1 - 0.3, 1.06), 0.1, 0.2, "steel", r2=0.07, seg=12, bevel=0)
    limb((-5.99, y1 - 0.3, 1.02), (-6.1, y1 - 0.3, 1.12), 0.018, "steel", seg=6, joint=False)
    for k, m in enumerate((NAVY, "tape_red", CREAM, "case_green")):
        cyl((-5.45 + k * 0.17, y1 - 0.32, 0.99), 0.04, 0.09, m, seg=10, bevel=0)
    kit.solid(-6.45, -4.35, y1 - 0.6, y1, 1.0)
    for (x, y, z, s, t) in ((5.0, 15.98, 0, 0.6, 0.1), (5.75, 15.95, 0, 0.66, -0.12), (5.35, 15.98, 0.63, 0.5, 0.3), (6.6, 15.9, 0, 0.7, 0.05)):
        box((x, y, z + s / 2 + 0.014), (s, s, s), "cardboard", bevel=0.008, rot=(0, 0, t))
        box((x, y, z + s + 0.017), (s, 0.07, 0.004), "sticky", bevel=0, rot=(0, 0, t))
    kit.solid(4.65, 7.0, 15.55, y1, 1.2)


def ceiling():
    """The ceiling of the back room, with its beams and six enamel lamps."""
    x0, x1, y0, y1, top = ROOM
    box((0, (y0 + y1) / 2, top + 0.03), (x1 - x0 + 0.1, y1 - y0 + 0.1, 0.06), "plaster", bevel=0)
    for x in (-7.1, -2.4, 2.4, 7.1):
        box((x, (y0 + y1) / 2, top - 0.12), (0.24, y1 - y0, 0.24), CREAM, bevel=0)
    for x in (-4.8, 0, 4.8):
        for y in (6.9, 13.1):
            cyl((x, y, top - 0.02), 0.09, 0.04, "brass", seg=10, bevel=0)
            limb((x, y, top), (x, y, 3.66), 0.014, "brass", seg=6, joint=False)
            cyl((x, y, 3.58), 0.36, 0.2, "case_green", r2=0.09, seg=20, bevel=0)
            cyl((x, y, 3.465), 0.3, 0.03, "glow_lamp", seg=20, bevel=0)


def door_leaf(front):
    """The leaf of the door to the back room, its middle at x = 0. `front`: the shop sees it."""
    w, h = DOOR_W - 0.02, DOOR_H - 0.02
    box((0, 0, h / 2), (w, 0.05, h), "wood", bevel=0.006)
    for s in (-1, 1):
        box((0, s * 0.03, 0.62), (w - 0.3, 0.012, 0.85), "leather", bevel=0)
        box((0, s * 0.03, 1.68), (w - 0.3, 0.012, 0.9), "paper", bevel=0)
        sphere((w / 2 - 0.09, s * 0.07, 1.08), 0.035, "brass", seg=8)
    if front:
        say("PRIVATE", (0, -0.04, 1.72), 0.2, NAVY, "serif", wide=0.75)
        say("SONS ONLY", (0, -0.04, 1.48), 0.11, NAVY, "narrow", wide=0.75)


def door():
    with kit.placed(DOOR, 3.6):
        door_leaf(True)


def door_open():
    with kit.placed(WAY[0] - 0.05, ROOM[2] + 0.08 + DOOR_W / 2, 0, math.pi / 2):
        door_leaf(True)
    kit.solid(WAY[0] - 0.12, WAY[0] + 0.02, ROOM[2], ROOM[2] + 0.1 + DOOR_W, 2.3)


MODELS = {
    "row_agency": ("five-storey art deco corner house, blue with cream bands, a round tower and a flagpole; windows on the avenue side (left) too, 16 m wide", house),
    "row_agency_people": ("shop floor: a recruitment agency with desks, filing cabinets, a wall of job cards and a waiting bench", people),
    "row_agency_closing": ("shop floor: the recruitment agency's last weeks, its sign coming down", closing),
    "row_agency_ai": ("shop floor: the Museum of Jobs, with an accountant behind velvet ropes, a stapler in a case and a ticket machine", ai),
    "row_agency_back": ("the agency's back room: floor, walls and what stands along them; 14.8 x 12.75 m, 12 x 8 m of it free", back),
    "row_agency_ceiling": ("the ceiling of the agency's back room, with its lamps", ceiling),
    "row_agency_door": ("the door between the agency's shop and its back room, shut", door),
    "row_agency_door_open": ("the same door, standing open into the back room", door_open),
}
