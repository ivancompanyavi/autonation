"""What the game's opening is played with (`crates/client/src/cinema.rs`): the old office high up in the town, the
laptops on its desk, and what is left of them in the Garage: one laptop, and the sign over the south gate.

Not in the library: the web build leaves the library behind, and the web has the opening too.

The office stands with its window towards -Y. It is a stage: it is only seen from the places the opening's camera
goes to. Where the camera must know a place to the centimetre (the third laptop's screen), the numbers are in
`cinema.rs` too, and a test compares the two through `move_open`.
"""
import math

import bpy
from mathutils import Matrix

from shapes import Ctx, box, cyl, limb, part, turned

from library import kit
from library.pets import carton

WIDE, DEEP, HIGH = 9.0, 7.0, 2.9
SILL, HEAD = 0.42, 2.62
DESK = 0.74

FLAT = {
    # where pictures hung, the wall kept its colour
    "opening_ghost": ((0.95, 0.94, 0.90), 0.0, 0.85),
    "opening_wall": ((0.66, 0.64, 0.60), 0.0, 0.9),
    "opening_grey": ((0.30, 0.31, 0.33), 0.0, 0.6),
    "opening_paint": ((0.93, 0.90, 0.80), 0.0, 0.8),
    "opening_plank": ((0.10, 0.23, 0.25), 0.0, 0.8),
}
GLOW = {
    "opening_screen": (0.004, 0.012, 0.034),
    "opening_track": (0.015, 0.04, 0.085),
    "opening_letters": (0.35, 0.44, 0.50),
    "opening_dead": (0.10, 0.11, 0.12),
}


def note(words, x, y, z, s=0.076, turn=0.0):
    """A sticky note that lies on something, to be read from -Y."""
    box((x, y, z + 0.001), (s, s, 0.0015), "sticky", bevel=0, rot=(0, 0, turn))
    o = kit.letters(words, (x, y, z + 0.0025), s * 0.3, "black", "script", deep=0.0005, wide=s * 0.88)
    o.rotation_euler = (0, 0, turn)


# ------------------------------------------------------------------ laptops

BASE = (0.34, 0.24, 0.018)
LID = 0.225  # from the hinge to the top edge
LEAN = math.radians(14)
SCREEN = (0.312, 0.195)
SCREEN_UP = 0.118  # the screen's middle over the hinge, along the lid


def base(x, y, z):
    w, d, h = BASE
    box((x, y, z + h / 2), (w, d, h), "steel", bevel=0.004)
    box((x, y + 0.03, z + h + 0.0006), (w * 0.86, d * 0.42, 0.0012), "black", bevel=0)
    for j in range(4):
        for k in range(12):
            box((x - w * 0.40 + (k + 0.5) * w * 0.80 / 12, y + 0.068 - j * 0.0225, z + h + 0.002), (0.0195, 0.0175, 0.002), "opening_grey", bevel=0)
    box((x, y - 0.07, z + h + 0.0006), (0.10, 0.065, 0.0012), "opening_grey", bevel=0)


def on_lid(x, y, z):
    """Where things on the screen of an open laptop go: `at(u, v, out)` is u to the right and v up from its middle."""
    hy, hz = y + BASE[1] / 2, z + BASE[2]

    def at(u, v, out=0.0):
        up = SCREEN_UP + v
        return (x + u, hy + up * math.sin(LEAN) - out * math.cos(LEAN), hz + up * math.cos(LEAN) + out * math.sin(LEAN))
    return at


def lid(x, y, z):
    at = on_lid(x, y, z)
    tilt = (-LEAN, 0, 0)
    mid = LID / 2 - SCREEN_UP
    box(at(0, mid, -0.006), (BASE[0], 0.008, LID), "steel", bevel=0.003, rot=tilt)
    box(at(0, mid, -0.0015), (BASE[0] - 0.008, 0.002, LID - 0.008), "black", bevel=0, rot=tilt)
    box(at(0, 0, 0.0), (SCREEN[0], 0.001, SCREEN[1]), "opening_screen", bevel=0, rot=tilt)
    return at


def formatting(n, x, y, z, whose):
    """An open laptop that is being wiped: its bar grows from its left end."""
    base(x, y, z)
    at = lid(x, y, z)
    tilt = (-LEAN, 0, 0)
    o = kit.letters("FORMATTING", at(0, 0.026, 0.004), 0.046, "opening_letters", "narrow", deep=0.0002)
    o.rotation_euler = (math.pi / 2 - LEAN, 0, 0)
    w = 0.22
    box(at(0, -0.018, 0.0012), (w, 0.0008, 0.018), "opening_track", bevel=0, rot=tilt)
    with part(f"move_bar_{n}", at(-w / 2, -0.018, 0.002)):
        box(at(0, -0.018, 0.002), (w, 0.0008, 0.018), "opening_letters", bevel=0, rot=tilt)
    note(whose, x + 0.115, y - 0.075, z + BASE[2] + 0.001, 0.07, -0.1)


# where the third one stands: also in cinema.rs
PLACES = (-0.62, 0.0, 0.62)
LAPTOPS_Y = 1.28


def laptops():
    """Three in a row, seen from inside the room: they face +Y, so all of it is turned round their middle."""
    with turned(0.0, LAPTOPS_Y):
        # turned round, the first is at the left of whoever sits there
        formatting(1, PLACES[0], LAPTOPS_Y, DESK, "SALES")
        formatting(2, PLACES[1], LAPTOPS_Y, DESK, "DESIGN")
        x = PLACES[2]
        with part("move_shut", (x, LAPTOPS_Y, DESK)):
            box((x, LAPTOPS_Y, DESK + 0.009), BASE, "steel", bevel=0.004)
            box((x, LAPTOPS_Y, DESK + 0.0225), (BASE[0], BASE[1] - 0.004, 0.007), "steel", bevel=0.003)
            note("ARCHITECT", x + 0.03, LAPTOPS_Y + 0.01, DESK + 0.026, 0.1, 0.12)
        with part("move_open", (x, LAPTOPS_Y, DESK)):
            base(x, LAPTOPS_Y, DESK)
            lid(x, LAPTOPS_Y, DESK)
            note("ARCHITECT", x + 0.112, LAPTOPS_Y - 0.075, DESK + BASE[2] + 0.001, 0.075, 0.12)


    keepsake()


def keepsake():
    """The first day of the old company, framed. It is made round the origin, to be read from -Y; where it is, `cinema.rs` says."""
    w, h = 0.30, 0.23
    with part("move_frame", (0, 0, 0)):
        box((0, 0.004, 0), (w - 0.01, 0.008, h - 0.01), "black", bevel=0)
        for s in (-1, 1):
            box((s * (w / 2 - 0.009), 0, 0), (0.018, 0.018, h), "wood", bevel=0.002)
            box((0, 0, s * (h / 2 - 0.009)), (w - 0.036, 0.018, 0.018), "wood", bevel=0.002)
        box((0, -0.001, 0.012), (w - 0.05, 0.002, h - 0.075), "sticky", bevel=0)
        # five of them before a door, arms round each other
        for k, m in enumerate(("paint_blue", "tape_red", "opening_grey", "leaf", "coffee")):
            x, tall = -0.088 + 0.044 * k, 0.062 + 0.007 * ((k * 2) % 3)
            box((x, -0.0025, -0.062 + tall / 2), (0.034, 0.002, tall), m, bevel=0)
            cyl((x, -0.003, -0.062 + tall + 0.013), 0.012, 0.003, "cardboard", axis="Y", seg=12, bevel=0)
        kit.letters("DAY ONE", (0, -0.002, -0.084), 0.024, "paper", "script", deep=0.0005)


# ------------------------------------------------------------------ the old office

def pane_wall():
    """The window from wall to wall, and the front of the building round it: concrete, and the dark windows of the others."""
    n = 5
    for z0, z1 in ((0.0, SILL), (HEAD, HIGH)):
        box((0, -0.12, (z0 + z1) / 2), (WIDE, 0.24, z1 - z0), "white", bevel=0)
    box((0, 0.06, SILL + 0.015), (WIDE, 0.2, 0.03), "white", bevel=0.004)
    step = WIDE / n
    for k in range(n + 1):
        box((-WIDE / 2 + k * step, -0.1, (SILL + HEAD) / 2), (0.09, 0.14, HEAD - SILL), "dark", bevel=0.006)
    for z in (SILL + 0.05, HEAD - 0.05, 1.95):
        box((0, -0.1, z), (WIDE, 0.1, 0.06), "dark", bevel=0.004)
    # no pane: the low sun on it would hide the room
    # the storeys over and under it, and the offices at both sides
    storey = 3.3
    for j in range(-2, 4):
        z = j * storey
        box((0, -0.2, z - 0.14), (34, 0.42, HIGH - HEAD + 0.60), "stucco", bevel=0)
        if j == 0:
            for s in (-1, 1):
                box((s * (WIDE / 2 + 6.25), -0.02, 1.52), (12.5, 0.1, HEAD - SILL + 0.1), "window", bevel=0)
        elif j != 3:
            box((0, -0.02, z + 1.52), (34, 0.1, HEAD - SILL + 0.1), "window", bevel=0)
        for k in range(-9, 10):
            x = k * step
            if j != 0 or abs(x) > WIDE / 2 + 0.05:
                box((x, -0.16, z + 1.52), (0.09, 0.2, HEAD - SILL + 0.2), "dark", bevel=0)


def empty_desk(x, y, turn, left=None):
    with kit.placed(x, y, 0, turn):
        box((0, 0, DESK - 0.0175), (1.5, 0.75, 0.035), "wood", bevel=0.006)
        for sx in (-0.68, 0.68):
            for sy in (-0.3, 0.3):
                box((sx, sy, 0.35), (0.045, 0.045, 0.70), "dark", bevel=0.004)
        box((0, 0.3, 0.5), (1.32, 0.02, 0.36), "dark", bevel=0)
        # what was plugged in there
        for k in range(3):
            limb((-0.3 + 0.05 * k, 0.25, DESK), (-0.36 + 0.1 * k, 0.40, DESK - 0.05), 0.004, "black", seg=5)
            limb((-0.36 + 0.1 * k, 0.40, DESK - 0.05), (-0.3 + 0.16 * k, 0.42, 0.02), 0.004, "black", seg=5)
        if left:
            left()


def office_chair(x, y, turn, over=False):
    """Swivel chairs: `over` lies on its side."""
    before = set(Ctx.collection.objects)
    cyl((0, 0, 0.30), 0.025, 0.28, "steel", seg=10, bevel=0)
    for k in range(5):
        a = k * math.tau / 5
        limb((0, 0, 0.13), (0.27 * math.cos(a), 0.27 * math.sin(a), 0.07), 0.018, "black", seg=6, joint=False)
        cyl((0.27 * math.cos(a), 0.27 * math.sin(a), 0.03), 0.03, 0.03, "black", axis="X", seg=10, bevel=0)
    box((0, 0, 0.47), (0.46, 0.46, 0.08), "chair", bevel=0.03)
    box((0, 0.22, 0.80), (0.42, 0.06, 0.46), "chair", bevel=0.03, rot=(-0.12, 0, 0))
    limb((0, 0.2, 0.46), (0, 0.24, 0.66), 0.02, "black", seg=6)
    bpy.context.view_layer.update()
    m = Matrix.Translation((x, y, 0.26 if over else 0)) @ Matrix.Rotation(turn, 4, "Z") @ (Matrix.Rotation(1.5, 4, "Y") if over else Matrix())
    for o in Ctx.collection.objects:
        if o not in before:
            o.matrix_world = m @ o.matrix_world


def open_box(x, y, z, s, turn=0.0, words=None):
    """A carton with its flaps out and a few things in it."""
    w, d, h = s, s * 0.75, s * 0.62
    with kit.placed(x, y, z, turn):
        t = 0.008
        box((0, 0, t), (w, d, t), "cardboard", bevel=0)
        for sx in (-1, 1):
            box((sx * w / 2, 0, h / 2), (t, d, h), "cardboard", bevel=0)
            box((sx * (w / 2 + 0.07), 0, h - 0.03), (0.16, d * 0.96, t), "cardboard", bevel=0, rot=(0, sx * 0.5, 0))
        for sy in (-1, 1):
            box((0, sy * d / 2, h / 2), (w, t, h), "cardboard", bevel=0)
            box((0, sy * (d / 2 + 0.06), h - 0.04), (w * 0.96, 0.15, t), "cardboard", bevel=0, rot=(-sy * 0.65, 0, 0))
        # a plant that saw it all, folders, a frame, a cable
        cyl((-w * 0.27, d * 0.18, h * 0.62), 0.055, 0.13, "red", seg=14, r2=0.065, bevel=0)
        for k in range(6):
            a = k * 1.05
            limb((-w * 0.27, d * 0.18, h * 0.7), (-w * 0.27 + 0.11 * math.cos(a), d * 0.18 + 0.11 * math.sin(a), h * (0.98 + 0.07 * (k % 3))), 0.007, "leaf" if k % 2 else "coffee", seg=5)
        for k, m in enumerate(("paint_blue", "tape_red", "opening_grey", "paper")):
            box((w * 0.06 + k * 0.035, d * 0.16, h * 0.62), (0.025, d * 0.5, h * 0.95), m, bevel=0, rot=(0, 0.05 * k - 0.05, 0))
        box((w * 0.32, 0, h * 0.60), (0.02, d * 0.7, h * 0.9), "wood", bevel=0, rot=(0, 0.2, 0))
        if words:
            for s_, y_ in ((0, -d / 2 - 0.006), (math.pi, d / 2 + 0.006)):
                with kit.placed(0, y_, 0, s_):
                    kit.letters(words, (0, 0, h * 0.45), 0.075, "black", "type", deep=0.001, wide=w * 0.8)


def office():
    w, d, h = WIDE, DEEP, HIGH
    # floor, ceiling and three walls, thick enough to keep the sun out
    box((0, d / 2, -0.1), (w + 0.4, d + 0.4, 0.2), "carpet", bevel=0)
    box((0, d / 2, h + 0.1), (w + 0.4, d + 0.4, 0.2), "plaster", bevel=0)
    for s in (-1, 1):
        box((s * (w / 2 + 0.1), d / 2, h / 2), (0.2, d + 0.4, h + 0.4), "opening_wall", bevel=0)
        box((s * (w / 2 - 0.008), d / 2, 0.05), (0.016, d, 0.1), "white", bevel=0)
    box((0, d + 0.1, h / 2), (w + 0.4, 0.2, h + 0.4), "opening_wall", bevel=0)
    box((0, d - 0.008, 0.05), (w, 0.016, 0.1), "white", bevel=0)
    # ceiling: rails, two dead lights, a tile that never came back
    for k in range(1, 8):
        box((-w / 2 + k * w / 8, d / 2, h - 0.006), (0.03, d, 0.012), "white", bevel=0)
    for k in range(1, 7):
        box((0, k * d / 7, h - 0.006), (w, 0.03, 0.012), "white", bevel=0)
    for x in (-w * 0.1875, w * 0.1875):
        for y in (2.5, 5.5):
            box((x, y, h - 0.012), (1.06, 0.94, 0.02), "opening_dead", bevel=0)
    box((1.69, 4.5, h - 0.009), (1.09, 0.96, 0.02), "black", bevel=0)
    for k in range(3):
        limb((1.5 + 0.12 * k, 4.4, h), (1.46 + 0.16 * k, 4.42, h - 0.45 - 0.12 * k), 0.008, "black", seg=5)
    pane_wall()

    # the back wall: a door, and what hung beside it (front faces -Y, into the room)
    back = d - 0.012
    box((-3.2, back, 1.05), (0.95, 0.05, 2.1), "wood", bevel=0.004)
    box((-3.2, back + 0.005, 1.06), (1.07, 0.03, 2.2), "white", bevel=0.004)
    cyl((-2.83, back - 0.05, 1.0), 0.025, 0.06, "steel", axis="Y", seg=12, bevel=0)
    for x, z, pw, ph in ((-1.3, 1.65, 0.7, 0.95), (-0.35, 1.7, 0.6, 0.45), (0.45, 1.6, 0.5, 0.7)):
        box((x, back + 0.004, z), (pw, 0.012, ph), "opening_ghost", bevel=0)
        cyl((x, back - 0.01, z + ph / 2 - 0.04), 0.006, 0.03, "steel", axis="Y", seg=6, bevel=0)
    # the board: how much money was left, month by month
    with kit.placed(2.75, back, 0):
        box((0, -0.005, 1.55), (2.3, 0.03, 1.2), "steel", bevel=0.006)
        box((0, -0.022, 1.55), (2.2, 0.01, 1.1), "white", bevel=0)
        kit.letters("MONTHS OF MONEY LEFT", (0, -0.03, 1.94), 0.15, "paint_blue", "script", deep=0.001, wide=1.9)
        for k, n in enumerate(("6", "3", "1")):
            x = -0.78 + k * 0.5
            kit.letters(n, (x, -0.03, 1.50), 0.42, "paint_blue", "script", deep=0.001)
            box((x, -0.032, 1.50), (0.42, 0.002, 0.03), "marker_red", bevel=0, rot=(0, 0.6, 0))
        kit.letters("0", (0.78, -0.03, 1.50), 0.52, "marker_red", "script", deep=0.001)
        box((0, -0.06, 0.98), (1.6, 0.08, 0.025), "steel", bevel=0)

    # the desk he packs at, the one with the laptops, and the empty ones
    empty_desk(1.75, 2.55, 0.0)
    with kit.placed(0, LAPTOPS_Y, 0, math.pi):
        box((0, 0, DESK - 0.0175), (2.3, 0.72, 0.035), "wood", bevel=0.006)
        for sx in (-1.08, 1.08):
            for sy in (-0.3, 0.3):
                box((sx, sy, 0.35), (0.045, 0.045, 0.70), "dark", bevel=0.004)
    empty_desk(-1.4, 4.6, 0.0)
    empty_desk(1.6, 5.0, 0.12)
    office_chair(-2.9, 3.6, 0.8)
    office_chair(0.35, 4.0, -0.7, over=True)
    office_chair(-0.9, 5.4, 2.8)
    open_box(1.72, 2.50, DESK, 0.46, 0.06, "OFFICE")
    # what the companies before this one left behind
    carton(3.75, 3.4, 0, 0.62, 0.1, "COMPANY 1")
    carton(3.72, 3.42, 0.5, 0.55, -0.12, "COMPANY 2")
    carton(3.05, 3.75, 0, 0.6, -0.3, "COMPANY 3")
    carton(3.85, 4.3, 0, 0.66, 0.05, "COMPANY 4")
    carton(-3.8, 2.2, 0, 0.6, 1.2, "CABLES")
    carton(-3.75, 5.6, 0, 0.7, 0.4, "KEEP?")
    for k in range(5):
        box((-2.2 + 0.7 * k, 3.0 + 0.5 * math.sin(k * 2.1), 0.004), (0.21, 0.297, 0.002), "paper", bevel=0, rot=(0, 0, k * 1.3))

    # on the glass, for the street to read: its back is to the room
    x, z = -1.8, 1.43
    box((x, -0.17, z), (1.5, 0.012, 0.92), "white", bevel=0)
    box((x, -0.178, z + 0.17), (1.42, 0.006, 0.5), "tape_red", bevel=0)
    kit.letters("FOR LEASE", (x, -0.183, z + 0.17), 0.34, "white", "narrow", deep=0.002, wide=1.3)
    kit.letters("SUITS ANYONE WITH NO PLANS", (x, -0.179, z - 0.17), 0.12, "black", "narrow", deep=0.002, wide=1.3)
    kit.letters("VACANT & SONS", (x, -0.179, z - 0.33), 0.15, "paint_blue", "narrow", deep=0.002, wide=1.2)
    for sx in (-0.7, 0.7):
        for sz in (-0.42, 0.42):
            box((x + sx, -0.182, z + sz), (0.09, 0.004, 0.05), "opening_grey", bevel=0, rot=(0, 0.7 * sx * sz / abs(sx * sz), 0))


# ------------------------------------------------------------------ in the Garage

def aurora():
    """The laptop that was not wiped, at work: on the lounge's table."""
    base(0, 0, 0)
    at = lid(0, 0, 0)
    for words, v, size in (("AURORA", 0.045, 0.03), (":)", -0.015, 0.075)):
        o = kit.letters(words, at(0, v, 0.002), size, "opening_letters", "narrow", deep=0.0002)
        o.rotation_euler = (math.pi / 2 - LEAN, 0, 0)
    note("ARCHITECT", 0.115, -0.075, BASE[2] + 0.001, 0.075, -0.12)


# the companies' names, in the order of NAMES in saves.rs
NAMES = ("Hallucorp", "Runway Zero", "Ship Happens", "Stealth Mode Inc", "Post-Revenue Labs", "Promptwell", "Agentic Bakery", "Vibe Systems",
         "Disruptly", "Series Sea", "Pivot & Sons", "Works on My Machine")
SIGN = (7.4, 1.7)


def sign():
    """Painted by hand on five boards, by somebody who began with letters too big. One part for each name, and one for
    a company that was given another."""
    w, h = SIGN
    for k in range(5):
        z = h * (k + 0.5) / 5
        box((0.05 * math.sin(k * 2.3), -0.05, z), (w + 0.12 * math.cos(k * 1.7), 0.05, h / 5 - 0.015), "opening_plank", bevel=0.008, rot=(0, 0.004 * math.sin(k * 3.1), 0))
    for x in (-w * 0.36, w * 0.36):
        box((x, -0.012, h / 2), (0.14, 0.03, h + 0.1), "wood", bevel=0.004)
        for z in (0.2, h - 0.2):
            cyl((x, -0.08, z), 0.022, 0.02, "steel", axis="Y", seg=8, bevel=0)
    for k, name in enumerate((*NAMES, "Under new name")):
        with part(f"move_name_{k}", (0, 0, 0)):
            o = kit.letters(name, (0, -0.079, h * 0.64), 0.92, "opening_paint", "script", deep=0.003, wide=w * 0.86)
            o.rotation_euler = (math.pi / 2, 0.012, 0)
    # the last word had to fit
    x = -w * 0.455
    for words, size, wide, drop in (("ARTIFICIAL INTELLIGENCE", 0.6, w * 0.53, 0.0), ("CONSULTANCY", 0.6, w * 0.27, -0.01), ("FIRM", 0.32, w * 0.075, 0.01)):
        o = kit.letters(words, (x, -0.079, h * 0.2 + drop), size, "sticky", "tall", deep=0.003, align="LEFT", wide=wide)
        bpy.context.view_layer.update()
        x += o.dimensions.x + 0.10


MODELS = {
    "opening_office": office,
    "opening_laptops": laptops,
    "opening_aurora": aurora,
    "opening_sign": sign,
}
