"""The rest of the campus: walls, floors, roofs, stairs, the skybridge and what stands about in the office
hall, the second floor, the annex, the data center and the yard (built by build.py).

Where each piece stands is `crates/client/src/room.rs`. As in `room.py`, a wall piece's origin is on the
floor in the middle of its 8 m bay, on the wall's inner face, and its front (-Y) looks into the room. A
storey is 16 m from floor to floor: walls go on past the roof by that much, as a parapet or as the edge of
the floor above. Floors, roofs and their beams come in strips 8 m wide and as long as the room is deep, so
that a big room is a few dozen pieces.
"""
import math
import random

import bmesh
from mathutils import Vector

from room import BAY, ROOF
from shapes import _link, _obj, box, cable, cyl, flange, limb, sphere, text, torus

STOREY = 16.0
GATE_H, GATE_W = 6.2, 7.0  # clear height and width of a gate

# what a building is made of: low wall, high wall, window frames and bands, outside
STYLES = {
    "office": dict(low="wood", high="plaster", frame="dark", accent="teal", out="cladding"),
    "annex": dict(low="white", high="plaster", frame="white", accent="jacket_blue", out="white"),
    "data": dict(low="dark", high="dark", frame="black", accent="glow_cyan", out="dark"),
}


# ---------------------------------------------------------------- walls

def _panel(s, x0, x1, z0, z1):
    """A piece of wall: finished inside, clad outside."""
    if x1 - x0 < 0.01 or z1 - z0 < 0.01:
        return
    c, w, zc, h = (x0 + x1) / 2, x1 - x0, (z0 + z1) / 2, z1 - z0
    box((c, 0.12, zc), (w, 0.24, h), s["high"], bevel=0)
    box((c, 0.41, zc), (w, 0.34, h), s["out"], bevel=0)


def _crown(s):
    """The wall past the roof, up to the next floor or the parapet, with a cap."""
    box((0, 0.33, (ROOF + STOREY) / 2), (BAY, 0.5, STOREY - ROOF), s["out"], bevel=0)
    box((0, 0.62, ROOF + 0.5), (BAY, 0.1, 0.3), s["accent"] if s["accent"] != "glow_cyan" else "dark", bevel=0)
    box((0, 0.33, STOREY - 0.06), (BAY, 0.62, 0.1), "dark", bevel=0)


def _skirting(s, x0=-4.0, x1=4.0):
    c, w = (x0 + x1) / 2, x1 - x0
    box((c, -0.015, 0.09), (w, 0.05, 0.18), "dark", bevel=0)
    if s["low"] == "wood":
        # slats of wood to the height of a door
        box((c, -0.01, 1.3), (w, 0.04, 2.3), "dark", bevel=0)
        n = int(w / 0.2)
        for k in range(n):
            box((x0 + (k + 0.5) * w / n, -0.05, 1.3), (0.12, 0.06, 2.24), "wood", bevel=0)
        box((c, -0.05, 2.47), (w, 0.1, 0.06), "dark", bevel=0)
    elif s["low"] == "white":
        # wall panels with joints, and a stripe that leads the way
        for z in (1.2, 2.4):
            box((c, -0.004, z), (w, 0.01, 0.03), "steel", bevel=0)
        box((c, -0.01, 3.2), (w, 0.03, 0.5), "jacket_blue", bevel=0)
        box((c, -0.01, 3.6), (w, 0.03, 0.08), "line_yellow", bevel=0)
    else:
        for z in (2.4, 4.8, 7.2, 9.6, 12.0):
            box((c, -0.01, z), (w, 0.03, 0.05), "black", bevel=0)
        n = max(1, round(w / 1.0))
        for k in range(n + 1):
            box((x0 + k * w / n, -0.04, 7.0), (0.07, 0.1, 13.6), "black", bevel=0)


def _tray(z=4.62):
    box((0, -0.16, z), (BAY, 0.3, 0.02), "steel", bevel=0)
    for y in (-0.31, -0.01):
        box((0, y, z + 0.04), (BAY, 0.015, 0.1), "steel", bevel=0)
    for k, m in enumerate(("black", "jacket_blue", "black", "jacket_yellow", "jacket_blue")):
        cyl((0, -0.27 + k * 0.05, z + 0.035), 0.02, BAY, m, axis="X", seg=6, bevel=0)


def _window(s, x0, x1, z0, z1, cols, rows):
    """A window, its frame and its bars."""
    c, w, zc, h = (x0 + x1) / 2, x1 - x0, (z0 + z1) / 2, z1 - z0
    m = s["frame"]
    for x in (x0, x1):
        box((x, 0.2, zc), (0.14, 0.5, h + 0.14), m, bevel=0)
    for z in (z0, z1):
        box((c, 0.2, z), (w + 0.14, 0.5, 0.14), m, bevel=0)
    for k in range(1, cols):
        box((x0 + k * w / cols, 0.3, zc), (0.07, 0.14, h), m, bevel=0)
    for k in range(1, rows):
        box((c, 0.3, z0 + k * h / rows), (w, 0.12, 0.07), m, bevel=0)
    box((c, 0.32, zc), (w, 0.012, h), "glass", bevel=0)


def wall(style):
    """A bay with its windows (a bare one in the data center, which has none)."""
    s = STYLES[style]
    if style == "office":
        # glass from the hip to the ceiling: it is an office with a view, of a car park
        a, z0, z1 = 3.45, 3.0, 13.2
        _panel(s, -4, -a, 0, ROOF)
        _panel(s, a, 4, 0, ROOF)
        _panel(s, -a, a, 0, z0)
        _panel(s, -a, a, z1, ROOF)
        _window(s, -a, a, z0, z1, 4, 5)
        box((0, -0.06, z0 - 0.02), (2 * a + 0.3, 0.3, 0.06), "wood", bevel=0)
    elif style == "annex":
        # two ribbons of glass
        a = 4.0
        for (z0, z1) in ((0, 4.8), (7.4, 9.2), (11.8, ROOF)):
            _panel(s, -a, a, z0, z1)
        _window(s, -a, a, 4.8, 7.4, 4, 1)
        _window(s, -a, a, 9.2, 11.8, 4, 1)
    else:
        _panel(s, -4, 4, 0, ROOF)
        # two lines of light, since there is no daylight to compete with
        for z in (3.6, 9.9):
            box((0, -0.05, z), (BAY - 0.6, 0.04, 0.07), "glow_cyan", bevel=0)
    _skirting(s)
    if style == "data":
        _tray(4.9)
        _tray(6.1)
    _crown(s)


def wall_plain(style):
    """A bay without windows, for signs and tall things."""
    s = STYLES[style]
    _panel(s, -4, 4, 0, ROOF)
    _skirting(s)
    if style == "office":
        # sound panels, for all the calls
        for k in range(3):
            for j in range(3):
                box((-2.6 + k * 2.6, -0.03, 4.4 + j * 3.0), (2.4, 0.08, 2.8), "fabric" if (k + j) % 3 else "tarp", bevel=0)
    elif style == "annex":
        for z in (4.8, 7.4, 9.2, 11.8):
            box((0, -0.004, z), (BAY, 0.01, 0.03), "steel", bevel=0)
    else:
        # the air comes out of here
        box((0, -0.06, 9.0), (6.4, 0.1, 3.2), "black", bevel=0)
        for k in range(12):
            box((0, -0.12, 7.6 + k * 0.25), (6.2, 0.1, 0.03), "steel", bevel=0, rot=(0.5, 0, 0))
        _tray(4.9)
    _crown(s)


def wall_door(style):
    """A bay with a way out."""
    wall_plain(style)
    box((0, -0.1, 1.3), (1.9, 0.12, 2.6), "steel", bevel=0.02)
    for x in (-0.42, 0.42):
        box((x, -0.16, 1.24), (0.8, 0.06, 2.4), "teal" if style != "data" else "steel", bevel=0.02)
        box((x, -0.2, 1.75), (0.4, 0.02, 0.8), "window", bevel=0)
        limb((x - 0.3, -0.24, 1.05), (x + 0.3, -0.24, 1.05), 0.025, "dark", seg=8)
    box((0, -0.16, 3.0), (0.9, 0.12, 0.34), "dark", bevel=0.02)
    box((0, -0.225, 3.0), (0.82, 0.01, 0.27), "glow_green", bevel=0)
    text("EXIT", (0, -0.23, 3.0), 0.24, "white")
    for x in (1.6, 1.95):
        cyl((x, -0.2, 0.75), 0.09, 0.55, "red", seg=14, bevel=0)
        cyl((x, -0.2, 1.08), 0.03, 0.12, "black", seg=8, bevel=0)


GATES = {"office": "OPEN PLAN", "annex": "RESEARCH", "data": "BRING A COAT"}


def gate(style):
    """A bay with a gate 7 m wide and 6.2 m high, standing open."""
    s = STYLES[style]
    a = GATE_W / 2
    _panel(s, -4, -a, 0, GATE_H)
    _panel(s, a, 4, 0, GATE_H)
    _panel(s, -4, 4, GATE_H, ROOF)
    m = "teal" if style == "office" else "jacket_blue" if style == "annex" else "black"
    for x in (-a, a):
        box((x + (0.1 if x > 0 else -0.1), 0.2, GATE_H / 2), (0.3, 0.86, GATE_H), m, bevel=0.02)
        box((x + (0.1 if x > 0 else -0.1), -0.25, 0.7), (0.32, 0.03, 1.4), "hazard", bevel=0)
    box((0, 0.2, GATE_H + 0.16), (BAY - 0.4, 0.86, 0.32), m, bevel=0.02)
    # sliding leaves, pushed aside behind the wall, and their rail
    box((0, -0.28, GATE_H + 0.5), (BAY, 0.1, 0.16), "steel", bevel=0)
    box((0, -0.14, GATE_H + 1.4), (4.6, 0.12, 0.9), m, bevel=0.03)
    text(GATES[style], (0, -0.21, GATE_H + 1.4), 0.56, "white")
    for x in (-3.0, 3.0):
        sphere((x, -0.2, GATE_H + 1.0), 0.1, "glow_green" if style != "data" else "glow_cyan", seg=10)
    _crown(s)


def shutter():
    """The door of a building that nobody has bought yet, for a gate's opening."""
    n = 22
    for k in range(n):
        box((0, 0.12, (k + 0.5) * GATE_H / n), (GATE_W, 0.08, GATE_H / n - 0.02), "steel", bevel=0.01)
    box((0, 0.16, GATE_H / 2), (GATE_W, 0.04, GATE_H), "dark", bevel=0)
    for f, y in ((1, 0.0), (-1, 0.26)):
        box((0, y, 3.4), (4.4, 0.06, 2.1), "white", bevel=0.02)
        for (line, z, size, m) in (("TO LET", 3.75, 1.0, "tape_red"), ("ASK YOUR INVESTORS", 2.75, 0.3, "black")):
            o = text(line, (0, y - 0.045 * f, z), size, m)
            if f < 0:
                o.rotation_euler = (math.pi / 2, 0, math.pi)
        box((0, y, 0.25), (GATE_W, 0.05, 0.5), "hazard", bevel=0)


def passage():
    """The covered way between the Garage's gates and the office hall's: 3 m along X, 15 m wide."""
    w, h = 7.75, GATE_H + 0.3
    for y in (-w, w):
        box((0, y, h / 2), (3.0, 0.3, h), "cladding", bevel=0)
        box((0, y - 0.17 * (1 if y > 0 else -1), 0.6), (3.0, 0.05, 1.2), "hazard", bevel=0)
    box((0, 0, h + 0.12), (3.0, 2 * w + 0.3, 0.24), "dark", bevel=0)
    for y in (-4, 4):
        box((0, y, h - 0.03), (0.3, 3.0, 0.06), "white", bevel=0)
        box((0, y, h - 0.07), (0.2, 2.8, 0.02), "glow_cool", bevel=0)


def post(style):
    """A column between two bays."""
    if style == "office":
        box((0, -0.18, ROOF / 2), (0.36, 0.36, ROOF), "teal", bevel=0.02)
        box((0, -0.18, 0.15), (0.5, 0.5, 0.3), "dark", bevel=0.02)
        box((0, -0.37, 1.7), (0.24, 0.02, 0.34), "white", bevel=0)
    elif style == "annex":
        box((0, -0.16, ROOF / 2), (0.44, 0.32, ROOF), "white", bevel=0.03)
        box((0, -0.33, ROOF / 2), (0.1, 0.02, ROOF), "jacket_blue", bevel=0)
    else:
        box((0, -0.2, ROOF / 2), (0.4, 0.4, ROOF), "black", bevel=0.02)
        box((0, -0.41, 6.5), (0.06, 0.02, 9.0), "glow_cyan", bevel=0)
        box((0, -0.2, 0.7), (0.42, 0.42, 1.2), "hazard", bevel=0)


def corner(style):
    """Where two walls meet."""
    s = STYLES[style]
    m = "dark" if style == "data" else "white"
    box((0, 0, STOREY / 2), (1.3, 1.3, STOREY), m, bevel=0.03)
    box((0, 0, 0.2), (1.4, 1.4, 0.4), "concrete", bevel=0.02)
    box((0, 0, STOREY - 0.06), (1.4, 1.4, 0.14), s["frame"], bevel=0)


def annex_base():
    """A bay of the annex's ground storey, seen from outside only: a depot that is not ours."""
    box((0, 0.3, STOREY / 2), (BAY, 0.5, STOREY), "concrete", bevel=0)
    for z in (5.2, 10.6):
        box((0, 0.58, z), (BAY, 0.08, 0.12), "dark", bevel=0)
    box((0, 0.6, 2.4), (5.0, 0.1, 4.4), "dark", bevel=0)
    for k in range(16):
        box((0, 0.66, 0.35 + k * 0.27), (4.7, 0.05, 0.24), "steel", bevel=0)
    for x in (-2.7, 2.7):
        box((x, 0.68, 0.8), (0.3, 0.3, 1.6), "hazard", bevel=0)
    for x in (-2.4, 0, 2.4):
        box((x, 0.58, 8.0), (1.9, 0.06, 2.2), "window", bevel=0)
        box((x, 0.58, 13.2), (1.9, 0.06, 2.2), "window", bevel=0)
    for x in (-4, 4):
        box((x, 0.6, STOREY / 2), (0.5, 0.3, STOREY), "white", bevel=0)
    box((0, 0.62, STOREY - 0.3), (BAY, 0.2, 0.6), "jacket_blue", bevel=0)


# ---------------------------------------------------------------- floors and roofs, in strips

HOLE = 2.8  # how far the stairwell reaches from the north wall


def _beam(x, y0, y1, z0, z1, m):
    """An I-beam along Y."""
    c, w = (y0 + y1) / 2, y1 - y0
    for z in (z0 + 0.03, z1 - 0.03):
        box((x, c, z), (0.36, w, 0.06), m, bevel=0)
    box((x, c, (z0 + z1) / 2), (0.05, w, z1 - z0), m, bevel=0)


def deck(length, hole=False):
    """A strip of the floor above a room: slab, the beams that carry it and what hangs from them. (What one
    walks on is drawn by the game, one slab a cell.)"""
    a, b = -length / 2, length / 2
    top = b - HOLE if hole else b  # +Y is north: the stairwell is at the north wall
    c, w = (a + top) / 2, top - a
    box((0, c, 15.82), (BAY, w, 0.24), "concrete", bevel=0)
    box((0, c, 15.62), (BAY, w, 0.16), "cladding", bevel=0)
    _beam(-4, a, b, 13.7, 15.55, "white")
    n = int(length / 4)
    for k in range(n):
        y = a + (k + 0.5) * length / n
        if hole and y > top - 0.3:
            continue
        box((0, y, 15.35), (BAY, 0.05, 0.42), "white", bevel=0)
        box((0, y, 15.12), (BAY, 0.2, 0.04), "white", bevel=0)
    if hole:
        # a trimmed edge all round the stairwell
        box((0, top + 0.02, 15.4), (BAY, 0.12, 1.1), "hazard", bevel=0)
        for x in (-3.96, 3.96):
            box((x, top + HOLE / 2, 15.4), (0.08, HOLE, 1.1), "hazard", bevel=0)
    # a round duct, a cable tray and the sprinklers
    cyl((1.6, c, 14.6), 0.42, w - 1, "steel", axis="Y", seg=24, bevel=0)
    for k in range(int(w / 4)):
        cyl((1.6, a + 2 + k * 4, 14.6), 0.45, 0.06, "dark", axis="Y", seg=24, bevel=0)
    box((-1.6, c, 14.5), (0.5, w - 1, 0.03), "steel", bevel=0)
    for k, m in enumerate(("black", "jacket_yellow", "jacket_blue", "black")):
        cyl((-1.75 + k * 0.1, c, 14.55), 0.03, w - 1, m, axis="Y", seg=6, bevel=0)
    cyl((-0.4, c, 14.7), 0.06, w - 1, "pipe_red", axis="Y", seg=10, bevel=0)
    for k in range(int(w / 8)):
        cyl((-0.4, a + 4 + k * 8, 14.55), 0.05, 0.2, "steel", seg=8, bevel=0)


def _roof_truss(length, m, lo=12.3, hi=14.05):
    a = -length / 2
    for z in (lo, hi):
        box((-4, 0, z), (0.3, length, 0.14), m, bevel=0)
    n = int(length / 4)
    for k in range(n):
        y, y2 = a + k * length / n, a + (k + 1) * length / n
        p, q = ((-4, y, lo), (-4, y2, hi)) if k < n / 2 else ((-4, y, hi), (-4, y2, lo))
        limb(p, q, 0.055, m, seg=6, joint=False)
        box((-4, y2, (lo + hi) / 2), (0.09, 0.09, hi - lo), m, bevel=0)


def roof(length, m="white", sky=False):
    """A strip of roof on its truss; with a band of skylights down the middle, or without."""
    g = 1.6
    z = ROOF + 0.12
    if sky:
        end = 8.0
        for s in (-1, 1):
            box((s * (4 + g) / 2, 0, z), (4 - g, length, 0.2), "cladding", bevel=0)
            box((0, s * (length / 2 - end / 2), z), (2 * g, end, 0.2), "cladding", bevel=0)
            box((s * g, 0, z + 0.18), (0.12, length - 2 * end, 0.5), m, bevel=0)
        n = int((length - 2 * end) / 2)
        for k in range(n + 1):
            box((0, -length / 2 + end + k * (length - 2 * end) / n, z + 0.35), (2 * g, 0.09, 0.12), m, bevel=0)
        box((0, 0, z + 0.42), (2 * g, length - 2 * end, 0.012), "glass", bevel=0)
    else:
        box((0, 0, z), (BAY, length, 0.2), "cladding", bevel=0)
    for k in range(int(length / 2)):
        y = -length / 2 + 1 + k * 2
        for (x0, x1) in ((-4, -g), (g, 4)) if sky and abs(y) < length / 2 - 8 else ((-4, 4),):
            box(((x0 + x1) / 2, y, ROOF - 0.06), (x1 - x0, 0.08, 0.16), "steel", bevel=0)
    _roof_truss(length, m)
    if not sky:
        cyl((0.5, 0, 12.9), 0.45, length - 2, "steel", axis="Y", seg=24, bevel=0)
        for k in range(int(length / 4)):
            cyl((0.5, -length / 2 + 2 + k * 4, 12.9), 0.48, 0.06, "dark", axis="Y", seg=24, bevel=0)


def data_roof(length):
    """The data center's: dark, and full of the cables and cold air that everything below lives on."""
    box((0, 0, ROOF + 0.12), (BAY, length, 0.2), "dark", bevel=0)
    _roof_truss(length, "dark")
    for x in (-1.2, 2.0):
        box((x, 0, 12.2), (1.0, length - 2, 0.7), "steel", bevel=0)
        for k in range(int(length / 4)):
            y = -length / 2 + 2 + k * 4
            box((x, y, 12.2), (1.06, 0.08, 0.76), "dark", bevel=0)
            box((x, y + 1.5, 11.83), (0.7, 1.2, 0.05), "black", bevel=0)
    for (x, z, m) in ((0.4, 11.6, "jacket_blue"), (3.3, 11.6, "jacket_yellow")):
        box((x, 0, z), (0.6, length - 2, 0.03), "steel", bevel=0)
        for k in range(5):
            cyl((x - 0.2 + k * 0.1, 0, z + 0.06), 0.045, length - 2, m, axis="Y", seg=6, bevel=0)


def lamp(style):
    """A long lamp on wires; its light starts at 10.45 m."""
    glow = {"office": "glow_lamp", "annex": "glow_cool", "data": "glow_cyan"}[style]
    top = {"office": 13.8, "annex": 12.4, "data": 12.4}[style]
    n = 5.6
    body = "white" if style != "data" else "black"
    box((0, 0, 10.62), (0.34, n, 0.16), body, bevel=0.02)
    box((0, 0, 10.53), (0.26, n - 0.1, 0.02), glow, bevel=0)
    for y in (-n / 2 + 0.4, n / 2 - 0.4):
        limb((0, y, 10.7), (0, y, top), 0.012, "dark", seg=6, joint=False)


# ---------------------------------------------------------------- stairs and the skybridge

RUN, WIDE = 23.4, 2.4  # the stairs' length and width: they rise one storey


def stairs():
    """One flight up along the north wall. Origin at its foot, on the wall; it climbs towards +X."""
    steps = 80
    rise, run = STOREY / steps, RUN / steps
    slope = math.atan2(STOREY, RUN)
    for k in range(steps):
        box(((k + 0.5) * run, -WIDE / 2, (k + 1) * rise - 0.03), (run + 0.04, WIDE - 0.16, 0.06), "wood", bevel=0)
        box(((k + 1) * run, -WIDE / 2, (k + 0.6) * rise), (0.02, WIDE - 0.16, rise * 0.8), "dark", bevel=0)
    length = math.hypot(RUN, STOREY)
    for y in (-0.06, -WIDE + 0.06):
        box((RUN / 2, y, STOREY / 2 - 0.14), (length, 0.1, 0.5), "teal", bevel=0.01, rot=(0, -slope, 0))
    # railings on both sides
    for y in (-0.06, -WIDE + 0.06):
        for h, r in ((1.05, 0.035), (0.6, 0.015), (0.3, 0.015)):
            limb((0.1, y, h + rise), (RUN, y, STOREY + h), r, "yellow" if h > 1 else "steel", seg=8, joint=False)
        for k in range(20):
            t = k / 19
            x, z = 0.1 + t * (RUN - 0.1), rise + t * (STOREY - rise)
            limb((x, y, z), (x, y, z + 1.05), 0.022, "steel", seg=6, joint=False)
    # it stands on two pairs of legs
    for x in (8.0, 16.0):
        z = x / RUN * STOREY - 0.3
        for y in (-0.2, -WIDE + 0.2):
            box((x, y, z / 2), (0.2, 0.2, z), "teal", bevel=0.01)
        box((x, -WIDE / 2, z - 0.1), (0.2, WIDE, 0.2), "teal", bevel=0.01)
    box((-0.2, -WIDE / 2, 0.01), (0.5, WIDE, 0.02), "hazard", bevel=0)
    box((1.2, -WIDE - 0.02, 1.0), (0.9, 0.04, 0.5), "white", bevel=0.01)
    text("FLOOR 2", (1.2, -WIDE - 0.05, 1.07), 0.18, "black")
    text("NO LIFT. YET.", (1.2, -WIDE - 0.05, 0.86), 0.09, "tape_red")


def stairwell():
    """The railing round the opening in the floor above: 8 m by 2.8 m, open at its east end."""
    y = -HOLE - 0.05
    pts = [(0.0, 0.0), (0.0, y), (BAY, y)]
    for (a, b) in zip(pts, pts[1:]):
        for h, r in ((1.05, 0.035), (0.6, 0.015), (0.3, 0.015)):
            limb((*a, h), (*b, h), r, "yellow" if h > 1 else "steel", seg=8, joint=h > 1)
        n = 6 if a[0] != b[0] else 3
        for k in range(n + 1):
            t = k / n
            limb((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, 0), (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, 1.05), 0.022, "steel", seg=6, joint=False)
    box((BAY / 2, y, 0.08), (BAY, 0.06, 0.16), "yellow", bevel=0)


def barrier():
    """Across the foot of the stairs, while the floor above is somebody else's."""
    for y in (-0.3, -WIDE + 0.1):
        cyl((0, y, 0.03), 0.2, 0.06, "dark", seg=20, bevel=0)
        limb((0, y, 0.05), (0, y, 1.1), 0.04, "yellow", seg=10)
    for z in (0.45, 0.75, 1.05):
        box((0, -WIDE / 2, z), (0.04, WIDE - 0.3, 0.12), "hazard", bevel=0)
    box((-0.05, -WIDE / 2, 1.5), (0.05, 1.7, 0.7), "white", bevel=0.02)
    for (line, z, size, m) in (("TO LET", 1.6, 0.34, "tape_red"), ("ASK YOUR INVESTORS", 1.3, 0.11, "black")):
        o = text(line, (-0.09, -WIDE / 2, z), size, m)
        o.rotation_euler = (math.pi / 2, 0, -math.pi / 2)


SPAN = 28.0  # from the hall's east wall to the annex's west wall


def skybridge():
    """The glass bridge to the annex, 28 m. Origin at its west end, in the middle; it runs towards +X."""
    w = GATE_W / 2 + 0.1
    box((SPAN / 2, 0, -0.14), (SPAN, 2 * w, 0.22), "concrete", bevel=0)
    box((SPAN / 2, 0, -0.01), (SPAN, 2 * w - 0.4, 0.02), "fabric", bevel=0)
    for y in (-w, w):
        # a truss as deep as the parapet, glass over it
        for z in (-1.5, 0.05, 4.6):
            box((SPAN / 2, y, z), (SPAN, 0.24, 0.2), "teal", bevel=0)
        n = 14
        for k in range(n + 1):
            x = k * SPAN / n
            box((x, y, 2.3), (0.12, 0.16, 4.6), "teal" if k % 2 == 0 else "dark", bevel=0)
            if k < n:
                x2 = (k + 1) * SPAN / n
                limb((x, y, -1.5 if k % 2 else 0.05), (x2, y, 0.05 if k % 2 else -1.5), 0.07, "teal", seg=8, joint=False)
        box((SPAN / 2, y, 2.4), (SPAN, 0.02, 4.3), "glass", bevel=0)
        limb((0, y * 0.96, 1.05), (SPAN, y * 0.96, 1.05), 0.03, "steel", seg=8, joint=False)
    box((SPAN / 2, 0, 4.75), (SPAN, 2 * w + 0.4, 0.14), "cladding", bevel=0)
    for k in range(4):
        x = 3.5 + k * 7
        box((x, 0, 4.62), (2.6, 0.3, 0.06), "white", bevel=0)
        box((x, 0, 4.58), (2.4, 0.2, 0.02), "glow_cool", bevel=0)
    # two trestles, down to the ground
    for x in (9.0, 19.0):
        for y in (-w, w):
            limb((x, y * 1.35, -STOREY), (x, y, -1.5), 0.24, "white", seg=14, joint=False)
            box((x, y * 1.35, -STOREY + 0.25), (1.2, 1.2, 0.5), "concrete", bevel=0.03)
        for z in (-11.0, -6.0):
            t = (z + STOREY) / (STOREY - 1.5)
            u = w * (1.35 - 0.35 * t)
            limb((x, -u, z), (x, u, z), 0.12, "white", seg=10, joint=False)
        limb((x, -w * 1.25, -11.0), (x, w * 1.12, -6.0), 0.07, "white", seg=8, joint=False)
        limb((x, w * 1.25, -11.0), (x, -w * 1.12, -6.0), 0.07, "white", seg=8, joint=False)
    box((SPAN / 2, -w - 0.18, 5.2), (9.0, 0.1, 0.9), "dark", bevel=0.02)
    text("AUTONATION CAMPUS", (SPAN / 2, -w - 0.25, 5.2), 0.62, "white")


# ---------------------------------------------------------------- what links look like between their ends

TUBE = 36.0  # from the end at the second floor's wall to the one at the annex's


def bridge_tube():
    """A belt bridge between its two ends: a closed conveyor through the air. It runs towards +X."""
    box((TUBE / 2, 0, 0.12), (TUBE, 2.7, 0.24), "teal", bevel=0)
    for y in (-1.3, 1.3):
        box((TUBE / 2, y, 1.4), (TUBE, 0.06, 2.4), "cladding", bevel=0)
        box((TUBE / 2, y * 1.03, 1.7), (TUBE - 9, 0.05, 0.7), "window", bevel=0)
    box((TUBE / 2, 0, 2.7), (TUBE, 2.8, 0.2), "teal", bevel=0)
    for k in range(13):
        box((k * TUBE / 12, 0, 1.4), (0.16, 2.86, 2.86), "dark", bevel=0)


def trunk_tube(kind):
    """A trunk line between two buildings: a conduit at the height it leaves its cabinet."""
    m = "jacket_yellow" if kind == "power" else "jacket_blue"
    cyl((TUBE / 2, 0, 3.4), 0.42, TUBE, "steel", axis="X", seg=24, bevel=0)
    for k in range(10):
        flange((k * TUBE / 9, 0, 3.4), 0.4, "X", bolts=6)
    for k in range(5):
        cyl((TUBE * (k + 0.5) / 5, 0, 3.4), 0.435, 0.8, m, axis="X", seg=24, bevel=0)


def trunk_stub(kind):
    """From a trunk line's cabinet into the wall it faces."""
    m = "jacket_yellow" if kind == "power" else "jacket_blue"
    cyl((0, -1.85, 3.4), 0.42, 3.7, "steel", axis="Y", seg=24, bevel=0)
    cyl((0, -1.6, 3.4), 0.435, 0.8, m, axis="Y", seg=24, bevel=0)
    flange((0, -3.3, 3.4), 0.42, "Y")


def lift_shaft():
    """A belt lift from its lower end up to the floor above."""
    a, b = 5.3, STOREY + 0.05
    for x in (-1.2, 1.2):
        for y in (-1.2, 1.2):
            box((x, y, (a + b) / 2), (0.14, 0.14, b - a), "teal", bevel=0)
    for k in range(8):
        z = a + 0.5 + k * 1.4
        for s in (-1, 1):
            box((0, 1.2 * s, z), (2.4, 0.06, 0.1), "teal", bevel=0)
            box((1.2 * s, 0, z), (0.06, 2.4, 0.1), "teal", bevel=0)
    for s in (-1, 1):
        box((0, 1.18 * s, (a + b) / 2), (2.3, 0.02, b - a), "glass", bevel=0)
        box((1.18 * s, 0, (a + b) / 2), (0.02, 2.3, b - a), "glass", bevel=0)
        box((0.95 * s, 0, (a + b) / 2), (0.05, 0.12, b - a), "black", bevel=0)
    for k in range(9):
        z = a + 0.6 + k * 1.2
        if z < b - 0.4:
            box((0, 0, z), (1.75, 1.5, 0.07), "yellow", bevel=0)
    box((0, 0, b - 0.9), (3.0, 3.0, 0.5), "hazard", bevel=0.02)


def riser_shaft(kind):
    """A riser's cables, on up to the floor above."""
    m = "jacket_yellow" if kind == "power" else "jacket_blue"
    a, b = 4.9, STOREY + 0.05
    for k in range(7):
        t = k * math.tau / 7
        cyl((0.3 * math.cos(t), 0.3 * math.sin(t), (a + b) / 2), 0.09, b - a, m, seg=8, bevel=0)
    for k in range(7):
        cyl((0, 0, a + 0.8 + k * 1.5), 0.46, 0.1, "dark", seg=20, bevel=0)
    for x in (-0.55, 0.55):
        box((x, 0, (a + b) / 2), (0.06, 0.2, b - a), "steel", bevel=0)
    cyl((0, 0, b - 0.8), 0.8, 0.4, "dark", seg=24, bevel=0.02)


def generator_hood():
    """What a generator's stacks need under another floor: a hood, and a duct that takes the smoke away."""
    top = 13.4
    for x in (-1.5, 1.5):
        cyl((x, 1.9, 10.5), 0.9, 0.9, "steel", r2=0.42, seg=28, bevel=0)
        cyl((x, 1.9, (10.95 + top) / 2), 0.4, top - 10.95, "steel", seg=28, bevel=0)
        cyl((x, 1.9, 11.0), 0.46, 0.08, "dark", seg=28, bevel=0)
    box((0, 1.9, top + 0.2), (4.4, 1.3, 1.0), "steel", bevel=0.03)
    for x in (-2.0, 0, 2.0):
        box((x, 1.9, top + 0.2), (0.1, 1.36, 1.06), "dark", bevel=0)
    box((0, 1.24, top + 0.2), (1.5, 0.04, 0.5), "white", bevel=0)
    text("FRESH AIR", (0, 1.21, top + 0.2), 0.24, "black")


# ---------------------------------------------------------------- signs

def _neon(lines, glow, size, width, z=8.4):
    for h in (z - 1.6, z + 1.6):
        box((0, -0.42, h), (width, 0.08, 0.08), "dark", bevel=0)
    n = max(2, round(width / 3))
    for k in range(n + 1):
        box((-width / 2 + 0.3 + k * (width - 0.6) / n, -0.3, z), (0.08, 0.14, 3.4), "dark", bevel=0)
    for line, dz, scale in lines:
        text(line, (0, -0.48, z + dz), size * scale, "white")
        text(line, (0, -0.52, z + dz), size * scale, glow)


def sign_hall():
    _neon([("MOVE FAST", 0.75, 1.0), ("AND ROLL BACK", -0.85, 1.0)], "glow_neon", 1.7, 15.0)


def sign_floor():
    _neon([("PEOPLE FIRST", 0.65, 1.0), ("AGENTS SECOND, FOR NOW", -1.0, 0.5)], "glow_amber", 1.9, 15.0)


def sign_annex():
    _neon([("BUREAU OF BENCHMARKS", 0.5, 1.0), ("100% ON THE ONES WE PUBLISH", -0.95, 0.5)], "glow_cool", 1.5, 20.0)


def sign_data():
    _neon([("THERE IS NO CLOUD", 0.5, 1.0), ("ONLY THIS BUILDING, AND ITS BILL", -0.95, 0.5)], "glow_neon", 1.7, 18.0)


# ---------------------------------------------------------------- props

def reception():
    """A reception desk with a bell, two screens and nobody behind it."""
    box((0, -0.2, 0.55), (4.6, 0.8, 1.1), "wood", bevel=0.03)
    box((0, -0.62, 0.6), (4.4, 0.04, 0.9), "plaster", bevel=0.02)
    box((0, -0.2, 1.13), (4.8, 1.0, 0.07), "white", bevel=0.02)
    text("RECEPTION", (0, -0.65, 0.65), 0.34, "teal")
    for x in (-1.3, 1.3):
        box((x, 0.05, 1.42), (0.7, 0.04, 0.42), "black", bevel=0.01)
        box((x, 0.075, 1.42), (0.64, 0.005, 0.36), "glow_cyan", bevel=0)
        box((x, 0.05, 1.2), (0.05, 0.05, 0.1), "dark", bevel=0)
    sphere((0, -0.4, 1.17), 0.09, "yellow", scale=(1, 1, 0.6), seg=12)
    cyl((0, -0.4, 1.24), 0.012, 0.04, "steel", seg=6, bevel=0)
    for (x, y) in ((-1.3, 0.75), (1.3, 0.75)):
        cyl((x, y, 0.04), 0.3, 0.05, "dark", seg=16, bevel=0)
        cyl((x, y, 0.3), 0.04, 0.5, "steel", seg=8, bevel=0)
        box((x, y, 0.55), (0.5, 0.5, 0.1), "chair", bevel=0.04)
        box((x, y + 0.24, 0.9), (0.46, 0.08, 0.6), "chair", bevel=0.03)
    box((2.0, -0.3, 1.36), (0.3, 0.02, 0.4), "white", bevel=0)
    text("BACK IN 5", (2.0, -0.32, 1.4), 0.06, "black")
    text("EPOCHS", (2.0, -0.32, 1.3), 0.06, "tape_red")


def meeting():
    """A glass box for meetings that could have been an email."""
    w, d, h = 5.6, 3.2, 2.9
    box((0, 0, 0.03), (w, d, 0.06), "carpet", bevel=0)
    for x in (-w / 2, w / 2):
        for y in (-d / 2, d / 2):
            box((x, y, h / 2), (0.1, 0.1, h), "dark", bevel=0)
        box((x, 0, h / 2), (0.02, d, h), "glass", bevel=0)
    for (x0, x1) in ((-w / 2, 0.8), (1.9, w / 2)):
        box(((x0 + x1) / 2, -d / 2, h / 2), (x1 - x0, 0.02, h), "glass", bevel=0)
    box((0, d / 2, h / 2), (w, 0.06, h), "fabric", bevel=0)
    for (z, t) in ((h, 0.12), (0.06, 0.08)):
        for y in (-d / 2, d / 2):
            box((0, y, z), (w, 0.1, t), "dark", bevel=0)
        for x in (-w / 2, w / 2):
            box((x, 0, z), (0.1, d, t), "dark", bevel=0)
    box((0, 0, 0.76), (3.4, 1.1, 0.06), "wood", bevel=0.02)
    for x in (-1.1, 1.1):
        box((x, 0, 0.38), (0.1, 0.7, 0.72), "dark", bevel=0)
    for k in range(3):
        for s in (-1, 1):
            x, y = -1.1 + k * 1.1, 0.95 * s
            box((x, y, 0.48), (0.5, 0.46, 0.08), "chair", bevel=0.03)
            box((x, y + 0.22 * s, 0.82), (0.46, 0.06, 0.55), "chair", bevel=0.03)
            cyl((x, y, 0.24), 0.03, 0.44, "steel", seg=8, bevel=0)
    box((0, d / 2 - 0.08, 1.75), (2.2, 0.06, 1.2), "black", bevel=0.01)
    box((0, d / 2 - 0.115, 1.75), (2.1, 0.005, 1.1), "screen_cyan", bevel=0)
    text("THIS COULD HAVE", (0, d / 2 - 0.125, 1.92), 0.17, "glow_cyan")
    text("BEEN A PROMPT", (0, d / 2 - 0.125, 1.62), 0.17, "glow_cyan")


def shelves():
    """Bookshelves: strategy, culture and a cactus."""
    rnd = random.Random(21)
    for x in (-1.8, 0, 1.8):
        box((x, 0.38, 1.35), (1.76, 0.04, 2.7), "wood", bevel=0)
        for s in (-0.88, 0.88):
            box((x + s, 0.18, 1.35), (0.05, 0.42, 2.7), "wood", bevel=0)
        for k in range(6):
            z = 0.05 + k * 0.52
            box((x, 0.18, z), (1.76, 0.42, 0.04), "wood", bevel=0)
            if k == 5:
                break
            u = x - 0.82
            while u < x + 0.7:
                if rnd.random() < 0.15:
                    u += 0.22
                    continue
                t, h = 0.035 + rnd.random() * 0.05, 0.28 + rnd.random() * 0.14
                box((u + t / 2, 0.16, z + 0.02 + h / 2), (t, 0.26, h), rnd.choice(("jacket_blue", "tape_red", "paper", "leaf", "line_yellow", "dark", "case_purple")), bevel=0)
                u += t + 0.004
    cyl((1.3, 0.15, 2.76), 0.1, 0.14, "brick", seg=12, bevel=0)
    sphere((1.3, 0.15, 2.92), 0.11, "leaf", scale=(1, 1, 1.4), seg=10)


def lab_bench():
    """A bench where chips are looked at closely."""
    box((0, 0.1, 0.9), (4.8, 1.0, 0.07), "white", bevel=0.01)
    for x in (-2.2, -0.75, 0.75, 2.2):
        box((x, 0.1, 0.44), (0.7 if abs(x) > 1 else 0.06, 0.9, 0.86), "plaster", bevel=0.01)
        if abs(x) > 1:
            for k in range(3):
                box((x, -0.36, 0.2 + k * 0.27), (0.62, 0.02, 0.24), "white", bevel=0.005)
                box((x, -0.38, 0.27 + k * 0.27), (0.24, 0.02, 0.02), "steel", bevel=0)
    # a microscope, two screens, a fume box, trays of chips
    box((-1.6, 0.0, 0.96), (0.36, 0.46, 0.05), "black", bevel=0.01)
    box((-1.6, 0.16, 1.25), (0.1, 0.1, 0.56), "white", bevel=0.02)
    limb((-1.6, 0.12, 1.5), (-1.6, -0.12, 1.36), 0.06, "white", seg=12)
    cyl((-1.6, -0.12, 1.2), 0.045, 0.24, "black", seg=12, bevel=0)
    limb((-1.6, -0.06, 1.44), (-1.6, -0.3, 1.62), 0.04, "black", seg=10)
    for x in (-0.5, 0.35):
        monitor_dark(x, 0.35, 1.3)
    box((1.6, 0.25, 1.4), (1.4, 0.7, 0.95), "glass", bevel=0)
    for (x, y) in ((0.92, -0.08), (2.28, -0.08), (0.92, 0.58), (2.28, 0.58)):
        box((x, y, 1.4), (0.05, 0.05, 0.95), "steel", bevel=0)
    box((1.6, 0.25, 1.9), (1.5, 0.8, 0.08), "white", bevel=0.01)
    for k in range(6):
        box((1.15 + (k % 3) * 0.42, 0.1 + (k // 3) * 0.3, 0.955), (0.3, 0.22, 0.03), "case_green", bevel=0)
        box((1.15 + (k % 3) * 0.42, 0.1 + (k // 3) * 0.3, 0.98), (0.12, 0.12, 0.02), "black", bevel=0)
    for x in (-0.9, 0.9):
        cyl((x, -0.85, 0.62), 0.19, 0.07, "jacket_blue", seg=18, bevel=0.01)
        cyl((x, -0.85, 0.32), 0.03, 0.56, "steel", seg=8, bevel=0)
        cyl((x, -0.85, 0.02), 0.22, 0.04, "steel", seg=18, bevel=0)


def monitor_dark(x, y, z):
    box((x, y, z), (0.72, 0.04, 0.44), "black", bevel=0.01)
    box((x, y - 0.024, z), (0.66, 0.005, 0.38), "screen_green", bevel=0)
    for k in range(6):
        w = (0.5, 0.3, 0.44, 0.2, 0.38, 0.5)[k]
        box((x - 0.29 + w / 2, y - 0.03, z + 0.14 - k * 0.055), (w, 0.004, 0.02), "glow_green", bevel=0)
    box((x, y + 0.02, z - 0.28), (0.06, 0.05, 0.14), "dark", bevel=0)


def cooler():
    """A cooling unit as tall as two people, with pipes that sweat."""
    for x in (-1.25, 1.25):
        box((x, 0.2, 1.7), (2.4, 1.3, 3.2), "white", bevel=0.03)
        box((x, -0.47, 1.9), (2.0, 0.04, 2.2), "black", bevel=0.01)
        for z in (1.35, 2.45):
            for u in (-0.5, 0.5):
                torus((x + u, -0.5, z), 0.4, 0.03, "steel", axis="Y", seg=24, sides=6)
                for k in range(6):
                    a = k * math.tau / 6
                    limb((x + u, -0.49, z), (x + u + 0.36 * math.cos(a), -0.49, z + 0.36 * math.sin(a)), 0.03, "teal", seg=6, joint=False)
                cyl((x + u, -0.5, z), 0.08, 0.05, "dark", axis="Y", seg=12, bevel=0)
        box((x + 0.7, -0.46, 0.55), (0.6, 0.03, 0.34), "dark", bevel=0.01)
        box((x + 0.7, -0.48, 0.58), (0.4, 0.01, 0.16), "glow_cyan", bevel=0)
    box((0, 0.2, 0.05), (5.0, 1.4, 0.1), "concrete", bevel=0.01)
    for x, m in ((-0.35, "jacket_blue"), (0.0, "pipe_red"), (0.35, "jacket_blue")):
        limb((x, 0.6, 3.3), (x, 0.6, 5.6), 0.12, m, seg=14)
        limb((x, 0.6, 5.6), (x, 0.95, 5.6), 0.12, m, seg=14, joint=False)
        flange((x, 0.6, 3.6), 0.12)
    text("18 C", (-0.55, -0.49, 0.6), 0.2, "black")


def tapes():
    """A cage of backup tapes, and the one rack that was never switched off."""
    rnd = random.Random(4)
    for x in (-1.5, -0.5, 0.5, 1.5):
        box((x, 0.1, 1.15), (0.94, 1.0, 2.3), "black", bevel=0.01)
        for k in range(9):
            z = 0.2 + k * 0.235
            box((x, -0.41, z), (0.82, 0.02, 0.2), "dark", bevel=0)
            for j in range(3):
                box((x - 0.3 + j * 0.1, -0.425, z + 0.05), (0.05, 0.01, 0.03), rnd.choice(("glow_green", "glow_green", "glow_cyan", "glow_amber")), bevel=0)
    box((1.5, -0.44, 1.5), (0.6, 0.01, 0.26), "sticky", bevel=0, rot=(0, 0.06, 0))
    text("DO NOT", (1.5, -0.455, 1.55), 0.1, "black")
    text("TOUCH", (1.5, -0.455, 1.44), 0.1, "black")
    for j in range(4):
        cable((-1.5 + j, 0.2, 2.3), (-1.0 + j * 0.7, 0.8, 4.8), sag=0.2, n=5, r=0.03, m=("jacket_blue", "black")[j % 2])


def table():
    """A long table with a bench on each side, and what is left of lunch."""
    box((0, 0, 0.75), (4.4, 1.0, 0.06), "wood", bevel=0.015)
    for x in (-1.8, 1.8):
        for y in (-0.36, 0.36):
            limb((x, y * 1.2, 0), (x * 0.94, y * 0.6, 0.74), 0.03, "black", seg=8, joint=False)
    for y in (-0.95, 0.95):
        box((0, y, 0.44), (4.0, 0.36, 0.05), "wood", bevel=0.01)
        for x in (-1.7, 1.7):
            box((x, y, 0.21), (0.06, 0.3, 0.42), "black", bevel=0)
    for (x, y, m) in ((-1.4, 0.2, "white"), (-0.3, -0.25, "red"), (1.2, 0.22, "teal")):
        cyl((x, y, 0.83), 0.035, 0.1, m, seg=10, bevel=0)
    for (x, y) in ((-0.8, 0.0), (0.7, -0.1)):
        box((x, y, 0.79), (0.42, 0.42, 0.04), "cardboard", bevel=0, rot=(0, 0, x))


# ---------------------------------------------------------------- outdoors

def fence():
    """32 m of fence round the campus."""
    n, w, h = 8, 32.0, 2.4
    for k in range(n + 1):
        x = -w / 2 + k * w / n
        box((x, 0, h / 2), (0.1, 0.1, h), "dark", bevel=0)
        box((x, 0, 0.1), (0.4, 0.4, 0.2), "concrete", bevel=0)
    for z in (0.35, 1.3, 2.3):
        box((0, 0, z), (w, 0.05, 0.06), "dark", bevel=0)
    for k in range(int(w / 0.25)):
        box((-w / 2 + k * 0.25, 0, 1.3), (0.025, 0.025, 2.1), "dark", bevel=0)


def hoarding():
    """8 m of hoarding round ground that is not ours yet."""
    for k in range(4):
        x = -3 + k * 2
        box((x, 0, 1.2), (1.96, 0.06, 2.2), "white" if k % 2 else "teal", bevel=0)
        box((x, 0.2, 0.7), (0.08, 0.5, 1.4), "wood", bevel=0, rot=(0.3, 0, 0))
    for f in (-1, 1):
        for line, x in (("FUTURE", 1), ("CAMPUS", 3)):
            o = text(line, (x * -f - 2 * -f, 0.05 * f, 1.4), 0.4, "black")
            if f > 0:
                o.rotation_euler = (math.pi / 2, 0, math.pi)


def leaves(blobs, count, m, rnd):
    """Leaves over the outside of some round clumps, each a bent card seen from both sides."""
    bm = bmesh.new()
    for _ in range(count):
        c, r = rnd.choice(blobs)
        out = Vector((rnd.gauss(0, 1), rnd.gauss(0, 1), rnd.gauss(0.25, 1))).normalized()
        at = Vector(c) + Vector((out.x * r, out.y * r, out.z * r * 0.75)) * rnd.uniform(0.78, 1.12)
        face = (out + Vector((rnd.gauss(0, 0.45), rnd.gauss(0, 0.45), rnd.gauss(0.3, 0.4)))).normalized()
        along = face.cross(Vector((rnd.gauss(0, 1), rnd.gauss(0, 1), rnd.gauss(0, 1)))).normalized()
        across = face.cross(along)
        long, wide = rnd.uniform(0.15, 0.25), rnd.uniform(0.07, 0.11)
        tip, foot, bend = at + along * long, at - along * long, at + face * 0.035
        for side in (1, -1):
            v = [bm.verts.new(p) for p in (foot, bend - across * wide * side, tip, bend + across * wide * side)]
            bm.faces.new(v)
    return _link(_obj(bm, "leaves"), m, 0)


def big_tree():
    """A tree, in a square of earth: clumps of leaves at the ends of its boughs."""
    rnd = random.Random(6)
    box((0, 0, 0.1), (2.2, 2.2, 0.2), "concrete", bevel=0.03)
    box((0, 0, 0.16), (1.9, 1.9, 0.14), "cardboard", bevel=0)
    trunk = [(0, 0, 0.2), (0.05, 0.02, 1.4), (0.0, 0.1, 2.6), (0.08, 0.05, 3.6), (0.02, 0.0, 5.0), (0.1, -0.1, 6.3)]
    for k, (a, b) in enumerate(zip(trunk, trunk[1:])):
        limb(a, b, 0.17 - k * 0.026, "bark", seg=10)
    blobs = [((0.1, -0.1, 6.7), 0.95), ((0.0, 0.0, 5.6), 1.1)]
    for k in range(9):
        a, low = k * 2.4 + rnd.uniform(-0.3, 0.3), k / 8
        z = 2.9 + low * 2.2
        reach = 1.9 - low * 0.7 + rnd.uniform(-0.25, 0.25)
        end = (reach * math.cos(a), reach * math.sin(a), z + 1.1 + rnd.uniform(-0.2, 0.3))
        mid = (end[0] * 0.5, end[1] * 0.5, z + 0.35)
        limb((0.04, 0.03, z), mid, 0.06, "bark", seg=6)
        limb(mid, end, 0.04, "bark", seg=6, joint=False)
        blobs.append((end, rnd.uniform(0.75, 1.0)))
    for c, r in blobs:
        sphere(c, r * 0.72, "foliage_dark", scale=(1, 1, 0.75), seg=10)
    leaves(blobs, 1300, "foliage", rnd)
    leaves(blobs, 700, "foliage_dark", rnd)


def monument():
    """A paperclip eight metres tall. The board voted for it, once."""
    box((0, 0, 0.3), (4.2, 4.2, 0.6), "concrete", bevel=0.04)
    box((0, 0, 0.75), (3.0, 3.0, 0.4), "concrete", bevel=0.04)
    r = 0.15
    m = "brass"

    def bend(cx, cz, R, a0, a1):
        n = 14
        p = [(cx + R * math.cos(a0 + (a1 - a0) * k / n), 0, cz + R * math.sin(a0 + (a1 - a0) * k / n)) for k in range(n + 1)]
        for a, b in zip(p, p[1:]):
            limb(a, b, r, m, seg=12)
    z0 = 2.5
    limb((-1.35, 0, z0), (-1.35, 0, 8.0), r, m, seg=12)
    bend(0, 8.0, 1.35, math.pi, 0)
    limb((1.35, 0, 8.0), (1.35, 0, z0 + 0.4), r, m, seg=12)
    bend(0.25, z0 + 0.4, 1.1, 0, -math.pi)
    limb((-0.85, 0, z0 + 0.4), (-0.85, 0, 7.4), r, m, seg=12)
    bend(0, 7.4, 0.85, math.pi, 0)
    limb((0.85, 0, 7.4), (0.85, 0, 4.0), r, m, seg=12)
    limb((-1.35, 0, 0.9), (-1.35, 0, z0), r, m, seg=12)
    box((0, -1.54, 0.72), (2.2, 0.06, 0.34), "dark", bevel=0.01)
    text("OBJECTIVE ACHIEVED", (0, -1.58, 0.72), 0.17, "line_yellow")


def bench():
    """A bench, and a bin."""
    for k in range(4):
        box((0, -0.24 + k * 0.15, 0.46), (2.2, 0.12, 0.05), "wood", bevel=0)
    for k in range(3):
        box((0, 0.3, 0.6 + k * 0.16), (2.2, 0.04, 0.12), "wood", bevel=0)
    for x in (-0.9, 0.9):
        box((x, 0.02, 0.22), (0.07, 0.6, 0.44), "dark", bevel=0)
        box((x, 0.32, 0.65), (0.07, 0.05, 0.6), "dark", bevel=0)
    cyl((1.7, 0, 0.45), 0.25, 0.9, "teal", seg=16, bevel=0.01)
    cyl((1.7, 0, 0.9), 0.2, 0.03, "black", seg=16, bevel=0)


def street_lamp():
    """A lamp by the path."""
    cyl((0, 0, 0.1), 0.2, 0.2, "concrete", seg=14, bevel=0.01)
    limb((0, 0, 0.1), (0, 0, 5.2), 0.06, "dark", seg=10)
    limb((0, 0, 5.2), (0, -0.9, 5.4), 0.045, "dark", seg=8)
    box((0, -1.1, 5.4), (0.3, 0.7, 0.08), "dark", bevel=0.01)
    box((0, -1.1, 5.35), (0.24, 0.6, 0.02), "glow_lamp", bevel=0)


MODELS = {
    "campus_passage": passage,
    "campus_shutter": shutter, "campus_annex_base": annex_base, "campus_stairs": stairs, "campus_stairwell": stairwell,
    "campus_barrier": barrier, "campus_skybridge": skybridge,
    "campus_deck": lambda: deck(88.0), "campus_deck_hole": lambda: deck(88.0, hole=True),
    "campus_roof": lambda: roof(88.0), "campus_roof_sky": lambda: roof(88.0, sky=True), "campus_roof_data": lambda: data_roof(64.0),
    "link_bridge_tube": bridge_tube, "link_lift_shaft": lift_shaft, "generator_hood": generator_hood,
    "campus_sign_hall": sign_hall, "campus_sign_floor": sign_floor, "campus_sign_annex": sign_annex, "campus_sign_data": sign_data,
    "prop_reception": reception, "prop_meeting": meeting, "prop_shelves": shelves, "prop_lab": lab_bench,
    "prop_cooler": cooler, "prop_tapes": tapes, "prop_table": table,
    "yard_fence": fence, "yard_hoarding": hoarding, "yard_tree": big_tree, "yard_monument": monument, "yard_bench": bench,
    "yard_lamp": street_lamp,
}
for _k in ("power", "compute"):
    MODELS[f"link_{_k}_tube"] = (lambda k: lambda: trunk_tube(k))(_k)
    MODELS[f"link_{_k}_stub"] = (lambda k: lambda: trunk_stub(k))(_k)
    MODELS[f"link_{_k}_shaft"] = (lambda k: lambda: riser_shaft(k))(_k)
for _s in STYLES:
    for _n, _f in (("wall", wall), ("plain", wall_plain), ("door", wall_door), ("gate", gate), ("post", post), ("corner", corner), ("lamp", lamp)):
        MODELS[f"{_s}_{_n}"] = (lambda f, s: lambda: f(s))(_f, _s)
