"""Buildings that people and agents work in: the product department, the shipping dock, the review room and the
pods. A building is a place (Ivan, 2026-12-23), so whoever works there has walls, a door and a name over it.

Front (the output side) towards -Y, as everywhere; build.py merges, paints and exports them.
"""
import math

from library.kit import board, letters, placed
from shapes import bollard, box, cable, cyl, desk, hazard_edge, limb, monitor, on_floor, pad, part, robot, sphere, torus


def hatch(x, y, side, m="teal", w=1.25, h=1.15, z=0.0):
    """Where a belt goes through a wall: a dark opening in a frame, with a strip curtain. side: -1 is a wall that
    faces -Y, 1 one that faces +Y."""
    box((x, y, z + h / 2), (w, 0.16, h), "black", bevel=0)
    for sx in (-1, 1):
        box((x + sx * (w / 2 + 0.04), y, z + h / 2), (0.1, 0.24, h), m, bevel=0.015)
    box((x, y, z + h + 0.05), (w + 0.18, 0.24, 0.12), m, bevel=0.015)
    for k in range(6):
        box((x - w / 2 + (k + 0.5) * w / 6, y + 0.09 * side, z + 0.32 + (h - 0.32) / 2), (w / 6 - 0.03, 0.012, h - 0.32), "rubber", bevel=0)


# ---------------------------------------------------------------- rooms of 2x2 cells

def room(words, m, top=4.4, ins=False, back="cladding", size=0.6, ink="white", font="plain", frames=None, name=True, bars="steel", sign=None,
         one_out=False, shut=False):
    """Walls round the open floor of a canopy: solid at the back, glass over a low wall at the sides, and a
    glass front with a doorway in the middle, the name over it, and a hatch for each belt. `ins`: hatches at the
    back too. `frames`: the colours of the two front hatches (-X first), when they let out different things.
    `bars`: what holds the glass. `sign`: the colour behind the name, when it isn't the walls'.
    `one_out`: belts leave at +X only, and there is a wall where the other hatch would be. `shut`: no belts at all."""
    H = top + 0.05
    box((0, 3.5, 0.33 + (H - 0.33) / 2), (6.9, 0.16, H - 0.33), back, bevel=0)
    for x in (-3.5, 3.5):
        box((x, 0, 0.8), (0.14, 6.8, 0.95), m, bevel=0.02)
        box((x, 0, 2.75), (0.05, 6.8, 2.95), "glass", bevel=0)
        for y in (-1.15, 1.15):
            box((x, y, 2.75), (0.09, 0.09, 2.95), bars, bevel=0.01)
        box((x, 0, 3.0), (0.09, 6.8, 0.07), bars, bevel=0)
    for sx in (-1, 1):
        x = 2.05 * sx
        if shut or (one_out and sx < 0):
            box((x, -3.5, 1.0), (1.7, 0.12, 1.4), m, bevel=0.01)
        else:
            hatch(x, -3.5, -1, frames[sx > 0] if frames else m, z=0.3)
        box((x, -3.5, 3.05), (2.55, 0.05, 2.45), "glass", bevel=0)
        for px in (0.78, 3.32):
            box((px * sx, -3.5, 2.35), (0.1, 0.12, 4.0), bars, bevel=0.01)
        box((x, -3.5, 1.72), (2.55, 0.1, 0.08), bars, bevel=0)
        # the wall beside the hatch
        for px in (1.02, 3.05):
            box((px * sx, -3.5, 1.0), (0.42, 0.12, 1.4), m, bevel=0.01)
        if ins:
            hatch(x, 3.56, 1, m, z=0.3)
    # over the doorway: a lintel, and a pane up to the roof
    box((0, -3.5, 2.75), (1.5, 0.12, 0.1), bars, bevel=0.01)
    box((0, -3.5, 3.55), (1.46, 0.05, 1.5), "glass", bevel=0)
    if not name:
        return
    # the name on the edge of the roof
    box((0, -3.68, top + 0.62), (6.4, 0.2, 0.95), sign or m, bevel=0.05)
    letters(words, (0, -3.79, top + 0.62), size, ink, font=font, deep=0.03, wide=5.9)
    for x in (-2.4, 2.4):
        box((x, -3.5, top + 0.45), (0.12, 0.2, 0.4), bars, bevel=0)


def notes(x, y, z, cols, rows, step=0.36, size=0.28, seed=0):
    """Sticky notes in rows on a wall that faces -Y, none of them quite straight."""
    colours = ("sticky", "line_yellow", "sticky", "case_green", "jacket_blue", "sticky", "tape_red")
    for i in range(cols):
        for k in range(rows):
            n = i * 5 + k * 3 + seed
            box((x + i * step, y, z - k * step), (size, 0.012, size), colours[n % 7], bevel=0, rot=(0, 0.13 * math.sin(n * 2.3), 0))


def chair(x, y):
    cyl((x, y, 0.44), 0.2, 0.06, "chair", seg=20, bevel=0.02)
    cyl((x, y, 0.23), 0.03, 0.4, "steel", seg=10, bevel=0)
    cyl((x, y, 0.02), 0.2, 0.03, "steel", seg=20, bevel=0)


def product_department(canopy):
    """Product department: whiteboards, and more sticky notes than wall, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "carpet", bevel=0)
    canopy()
    room("PRODUCT DEPARTMENT", "case_purple", ins=True)
    # the board, over the hatches where the requests come in: everything is a priority
    box((0, 3.24, 2.85), (6.3, 0.06, 2.3), "steel", bevel=0.01)
    box((0, 3.2, 2.85), (6.1, 0.06, 2.1), "white", bevel=0.01)
    for k, words in enumerate(("NOW", "ALSO NOW", "URGENT", "LATER")):
        x = -2.25 + 1.5 * k
        letters(words, (x, 3.16, 3.68), 0.3, "tape_red" if k == 2 else "black", font="narrow", deep=0)
        if k:
            box((x - 0.75, 3.165, 2.85), (0.02, 0.01, 1.9), "dark", bevel=0)
    notes(-2.65, 3.16, 3.32, 3, 4, seed=1)
    notes(-1.15, 3.16, 3.32, 3, 4, seed=4)
    box((2.25, 3.16, 3.32), (0.28, 0.012, 0.28), "sticky", bevel=0)
    # the story being written: its notes go up on the board one by one
    for k in range(4):
        with part(f"move_note_{k}", (0.6 + (k % 2) * 0.36, 3.16, 3.22 - (k // 2) * 0.36)):
            box((0.6 + (k % 2) * 0.36, 3.16, 3.22 - (k // 2) * 0.36), (0.3, 0.012, 0.3), "sticky", bevel=0)
    # the board ran out, so they went on over the wall and the windows
    notes(-2.9, 3.4, 4.18, 6, 1, seed=2)
    notes(1.0, -3.54, 3.75, 3, 2, step=0.4, size=0.3, seed=3)
    notes(-2.7, -3.54, 3.4, 2, 3, step=0.42, size=0.3, seed=6)
    with on_floor(0.36):
        # the table where it was agreed
        box((-1.1, -0.65, 0.745), (3.0, 1.3, 0.06), "wood", bevel=0.02)
        for x in (-2.35, 0.15):
            box((x, -0.65, 0.36), (0.08, 1.0, 0.72), "dark", bevel=0.01)
        for x in (-1.9, -0.3):
            chair(x, 0.25)
        chair(-1.1, -1.75)
        for x in (-1.9,):
            box((x, -0.16, 0.785), (0.4, 0.26, 0.02), "steel", bevel=0.005)
            box((x, -0.31, 0.93), (0.4, 0.02, 0.27), "steel", bevel=0.005, rot=(0.25, 0, 0))
        for k in range(9):
            a = k * 2.4
            box((-0.5 + 0.09 * k * math.cos(a), -0.7 + 0.05 * k * math.sin(a), 0.782 + 0.001 * k), (0.15, 0.15, 0.004), ("sticky", "case_green", "jacket_blue")[k % 3], bevel=0, rot=(0, 0, a))
        cyl((-1.35, -0.55, 0.83), 0.045, 0.11, "teal", seg=14, bevel=0.008)
        # a second whiteboard, on wheels: the plan
        for x in (1.75, 3.05):
            box((x, 0.95, 0.95), (0.05, 0.05, 1.85), "steel", bevel=0)
            box((x, 0.95, 0.05), (0.06, 0.6, 0.06), "dark", bevel=0.01)
        box((2.4, 0.93, 1.4), (1.5, 0.05, 1.05), "white", bevel=0.01)
        letters("ROADMAP", (2.4, 0.9, 1.77), 0.24, "black", font="narrow", deep=0)
        for k, words in enumerate(("Q1", "Q2", "AI", "AI")):
            letters(words, (1.88 + 0.35 * k, 0.9, 1.08), 0.18, "case_purple" if words == "AI" else "black", font="narrow", deep=0)
        for a, b in (((1.8, 1.3), (2.2, 1.42)), ((2.2, 1.42), (2.5, 1.28)), ((2.5, 1.28), (3.0, 1.6))):
            limb((a[0], 0.9, a[1]), (b[0], 0.9, b[1]), 0.014, "tape_red", seg=6, joint=False)
        # where the big thinking is done
        sphere((2.5, -1.5, 0.27), 0.55, "yellow", scale=(1.1, 1.1, 0.6), seg=14)
        sphere((2.55, -0.45, 0.25), 0.5, "red", scale=(1.1, 1.1, 0.6), seg=14)
        cyl((-2.95, 2.55, 0.25), 0.25, 0.5, "white", seg=16, r2=0.3, bevel=0.02)
        for k in range(8):
            a = k * 2.4
            sphere((-2.95 + 0.22 * math.cos(a), 2.55 + 0.22 * math.sin(a), 0.75 + 0.06 * k), 0.2, "foliage", scale=(1, 1, 0.6), seg=8)
    hazard_edge(8, -3.8)


# ---------------------------------------------------------------- the shipping dock

def parcel(x, y, z, s=0.55, words=None):
    box((x, y, z + s * 0.4), (s, s, s * 0.8), "cardboard", bevel=0.015)
    box((x, y, z + s * 0.803), (0.09, s, 0.006), "line_yellow", bevel=0)
    box((x, y - s / 2 - 0.003, z + s * 0.6), (0.09, 0.006, s * 0.4), "line_yellow", bevel=0)
    if words:
        letters(words, (x, y - s / 2 - 0.008, z + s * 0.25), s * 0.26, "black", deep=0)


def shipping_dock():
    """Shipping dock: software goes in at the back, is packed into boxes, and leaves by truck, 2x2 cells (8 m)."""
    pad(8)
    H, F = 5.3, -0.2  # the building's height, and where its front wall is
    box((0, 1.75, 0.95), (7.4, 3.9, 1.3), "concrete", bevel=0.03)
    # walls: back, sides, and a front with two dock doors
    box((0, 3.6, (H + 1.6) / 2), (7.4, 0.2, H - 1.6), "cladding", bevel=0)
    for x in (-3.6, 3.6):
        box((x, 1.7, (H + 1.6) / 2), (0.2, 3.8, H - 1.6), "cladding", bevel=0)
    for x, w in ((-3.4, 0.6), (0.0, 1.3), (3.4, 0.6)):
        box((x, F, (H + 1.6) / 2), (w, 0.2, H - 1.6), "cladding", bevel=0)
    box((0, F, 4.75), (7.4, 0.2, 1.1), "cladding", bevel=0)
    box((0, 1.7, H + 0.05), (7.6, 4.1, 0.16), "dark", bevel=0.03)
    for y in (F - 0.02, 3.72):
        box((0, y, H + 0.15), (7.6, 0.14, 0.3), "teal", bevel=0.03)
    for x in (-3.72, 3.72):
        box((x, 1.7, H + 0.15), (0.14, 4.1, 0.3), "teal", bevel=0.03)
    for x in (-2.05, 2.05):
        hatch(x, 3.66, 1, "teal", z=0.3)
    # inside, behind the open door: shelves of what is ready to go
    box((-1.88, 3.3, 2.9), (2.9, 0.05, 2.6), "white", bevel=0)
    for z in (1.62, 2.55, 3.45):
        box((-1.88, 3.0, z), (2.8, 0.55, 0.06), "steel", bevel=0.01)
        for k in range(4):
            parcel(-2.95 + 0.72 * k, 3.0, z + 0.03, 0.5 + 0.06 * ((k + int(z * 3)) % 3))
    box((-1.88, 1.6, 4.35), (1.8, 0.2, 0.05), "glow_white", bevel=0)
    # the doors: the left one rolls up as a load is packed, the right one has the truck in it
    for x in (-1.88, 1.88):
        for sx in (-1, 1):
            box((x + 1.27 * sx, F - 0.12, 2.75), (0.12, 0.12, 2.9), "hazard", bevel=0)
    box((-1.88, F - 0.1, 4.2), (2.7, 0.32, 0.32), "steel", bevel=0.05)
    with part("move_shutter", (-1.88, F - 0.02, 4.1)):
        box((-1.88, F - 0.02, 3.35), (2.42, 0.05, 1.5), "yellow", bevel=0)
        for k in range(6):
            box((-1.88, F - 0.05, 2.72 + k * 0.25), (2.42, 0.03, 0.03), "dark", bevel=0)
    # rubber cushions round the truck
    for sx in (-1, 1):
        box((1.88 + 1.12 * sx, F - 0.22, 2.75), (0.26, 0.4, 2.6), "rubber", bevel=0.06)
    box((1.88, F - 0.22, 4.05), (2.5, 0.4, 0.28), "rubber", bevel=0.06)
    # the names: what it is on the roof, what it says over the doors
    box((0, F - 0.05, H + 0.85), (6.6, 0.24, 0.95), "teal", bevel=0.05)
    letters("SHIPPING DOCK", (0, F - 0.18, H + 0.85), 0.66, "white", deep=0.03, wide=6.0)
    for x in (-2.5, 2.5):
        box((x, F + 0.12, H + 0.45), (0.12, 0.12, 0.5), "steel", bevel=0)
    board("SHIP IT", (0, F - 0.14, 4.74), 3.4, 0.78, "tape_red", "white", font="tech", size=0.56, frame="white")
    # a roller conveyor out of the open door, into the gate to the outside world
    for sx in (-1, 1):
        box((-1.88 + 0.42 * sx, -0.45, 1.6), (0.07, 3.7, 0.16), "teal", bevel=0.01)
        for y in (-2.0, -1.0):
            box((-1.88 + 0.42 * sx, y, 0.92), (0.08, 0.08, 1.25), "dark", bevel=0)
    for k in range(14):
        cyl((-1.88, 1.2 - 0.26 * k, 1.63), 0.05, 0.78, "steel", axis="X", seg=10, bevel=0)
    with part("move_boxes", (-1.88, 0.0, 1.68)):
        for k in range(4):
            parcel(-1.88, 1.0 - 0.9 * k, 1.68, 0.52, "v1.0")
    for sx in (-1, 1):
        box((-1.88 + 0.5 * sx, -2.35, 0.9), (0.1, 0.5, 1.25), "dark", bevel=0.01)
    box((-1.88, -2.35, 2.05), (1.2, 0.75, 1.1), "white", bevel=0.05)
    box((-1.88, -1.96, 1.98), (0.8, 0.04, 0.72), "black", bevel=0)
    board("TO USERS", (-1.88, -2.73, 2.2), 1.1, 0.36, "teal", "white", size=0.24)
    letters("no returns", (-1.88, -2.73, 1.8), 0.15, "tape_red", font="type", deep=0)
    with part("move_beacon", (-1.88, -2.35, 2.62)):
        cyl((-1.88, -2.35, 2.67), 0.12, 0.16, "glow_amber", seg=16, bevel=0)
    # stairs up to the dock, between the doors
    for k in range(4):
        box((-0.05, -1.55 + 0.32 * k, 0.45 + 0.16 * k), (0.95, 0.34, 0.3 + 0.32 * k), "concrete", bevel=0.01)
    for (x, y, s) in ((-3.2, -1.3, 0.7), (-3.2, -2.1, 0.6), (-0.2, -3.2, 0.62)):
        parcel(x, y, 0.3, s)
    parcel(-3.2, -1.3, 0.86, 0.55)
    truck(1.88, F - 0.35)
    bollard((0.45, -3.6))
    bollard((-3.5, -3.6))
    hazard_edge(8, -3.8)


def truck(x, y):
    """A small one, backed into the dock at y: it rocks as the boxes go in."""
    front = y - 3.1
    for (dy, r) in ((-0.75, 0.36), (-2.55, 0.36)):
        for sx in (-1, 1):
            cyl((x + 0.83 * sx, y + dy, 0.3 + r), r, 0.24, "tyre", axis="X", seg=24, bevel=0.03)
            cyl((x + 0.96 * sx, y + dy, 0.3 + r), r * 0.5, 0.03, "steel", axis="X", seg=16, bevel=0)
    with part("move_truck", (x, y, 0.6)):
        box((x, y - 1.55, 0.78), (1.5, 3.0, 0.2), "black", bevel=0.02)
        box((x, y - 1.0, 2.35), (2.0, 2.1, 2.9), "white", bevel=0.05)
        box((x, y - 1.0, 1.15), (2.03, 2.12, 0.16), "teal", bevel=0.01)
        for sx in (-1, 1):
            # a parcel with wings, on both sides
            box((x + 1.005 * sx, y - 1.0, 2.5), (0.02, 0.8, 0.62), "cardboard", bevel=0)
            for k in range(3):
                box((x + 1.005 * sx, y - 0.4 + 0.05 * k, 2.7 - 0.17 * k), (0.02, 0.42 - 0.1 * k, 0.07), "teal", bevel=0)
        # the cab
        box((x, y - 2.55, 1.35), (1.85, 1.05, 1.1), "teal", bevel=0.1)
        box((x, y - 2.48, 2.15), (1.75, 0.85, 0.75), "teal", bevel=0.14)
        box((x, front + 0.115, 2.14), (1.5, 0.04, 0.56), "window", bevel=0.01)
        for sx in (-1, 1):
            box((x + 0.87 * sx, y - 2.5, 2.14), (0.03, 0.55, 0.46), "window", bevel=0)
            box((x + 1.0 * sx, front + 0.2, 1.95), (0.1, 0.08, 0.34), "black", bevel=0.02)
            cyl((x + 0.66 * sx, front + 0.01, 1.25), 0.15, 0.05, "glow_white", axis="Y", seg=20, bevel=0)
        box((x, front + 0.01, 1.28), (0.8, 0.05, 0.26), "black", bevel=0.01)
        box((x, front - 0.01, 0.88), (1.85, 0.14, 0.2), "dark", bevel=0.03)
        box((x, front - 0.09, 0.9), (0.52, 0.015, 0.15), "white", bevel=0)
        letters("MVP 001", (x, front - 0.1, 0.9), 0.11, "black", deep=0)
        with part("move_flash", (x, front, 1.02)):
            for sx in (-1, 1):
                box((x + 0.66 * sx, front - 0.005, 1.04), (0.3, 0.04, 0.09), "glow_amber", bevel=0)


# ---------------------------------------------------------------- rooms and pods of one cell

def cabin(m, frame, height=2.95):
    """The shell of a one-cell building: a floor, four posts, a frame for a roof with a skylight in it, and a
    hatch on every side that a belt can come from. Room for a desk inside."""
    P, T = 1.76, height
    for x in (-P, P):
        for y in (-P, P):
            box((x, y, T / 2), (0.16, 0.16, T), frame, bevel=0.03)
    for s in (-1, 1):
        box((0, P * s, T - 0.09), (3.7, 0.2, 0.22), frame, bevel=0.04)
        box((P * s, 0, T - 0.09), (0.2, 3.7, 0.22), frame, bevel=0.04)
        # the side walls: a hatch in a low wall, and glass over it
        with placed(turn=s * math.pi / 2):
            hatch(0, -P, -1, frame, w=1.1, h=1.0)
            for x in (-1.13, 1.13):
                box((x, -P, 0.55), (1.05, 0.1, 1.1), m, bevel=0.01)
            box((0, -P, 1.93), (3.35, 0.04, 1.65), "glass", bevel=0)
            box((0, -P, 1.13), (3.35, 0.12, 0.07), frame, bevel=0)
    box((0, 0, T - 0.02), (3.4, 3.4, 0.03), "glass", bevel=0)
    for x in (-0.6, 0.6):
        box((x, 0, T - 0.03), (0.07, 3.4, 0.09), frame, bevel=0)
    for x in (-1.2, 1.2):
        box((x, 0.2, T - 0.12), (0.12, 1.6, 0.04), "glow_white", bevel=0)
    # the front: the hatch and a pane on one side of it, the doorway on the other
    hatch(0, -P, -1, frame, w=1.1, h=1.0)
    box((-0.62, -P, T / 2), (0.08, 0.12, T - 0.2), frame, bevel=0.01)
    box((0.55, -P, 1.93), (2.25, 0.04, 1.65), "glass", bevel=0)
    box((1.13, -P, 0.55), (1.05, 0.1, 1.1), m, bevel=0.01)
    box((0.55, -P, 1.13), (2.25, 0.12, 0.07), frame, bevel=0)
    # the back wall, with a hatch too
    with placed(turn=math.pi):
        hatch(0, -P, -1, frame, w=1.1, h=1.0)
        for x in (-1.13, 1.13):
            box((x, -P, 0.55), (1.05, 0.1, 1.1), m, bevel=0.01)
        box((0, -P, 1.9), (3.35, 0.08, 1.7), m, bevel=0)


def name_over(words, m, ink, z, w=3.3, size=0.36, font="plain"):
    box((0, -1.8, z), (w, 0.16, 0.52), m, bevel=0.04)
    letters(words, (0, -1.89, z), size, ink, deep=0.02, font=font, wide=w - 0.35)


def review_room():
    """Review room: a library for one, where a senior reads every line, 1 cell (4 m)."""
    desk(panels=False)
    cabin("wood", "dark")
    name_over("REVIEW ROOM", "wood", "brass", 3.12, font="serif")
    # two monitors, a lamp, and everything that has been read
    monitor(-0.59, -0.68, 1.06, "purple", who="_2", w=0.48, h=0.32)
    box((-0.59, -0.68, 0.83), (0.04, 0.03, 0.18), "dark", bevel=0)
    for k in range(9):
        box((0.6, -0.4, 0.765 + k * 0.022), (0.3, 0.22, 0.018), "paper", bevel=0, rot=(0, 0, 0.12 * math.sin(k * 2.1)))
    for z in (1.2, 1.65, 2.1):
        box((0, 1.55, z), (3.2, 0.28, 0.04), "wood", bevel=0.005)
        for k in range(22):
            tall = 0.3 + 0.06 * math.sin(k * 1.9 + z * 7)
            if (k + int(z * 10)) % 9:
                box((-1.5 + k * 0.143, 1.55, z + 0.02 + tall / 2), (0.1, 0.2, tall), ("tape_red", "case_green", "jacket_blue", "leather", "case_purple")[(k * 3 + int(z * 4)) % 5], bevel=0)
    # the lamp over the door: somebody is reading
    box((-1.17, -1.8, 2.63), (0.86, 0.12, 0.24), "black", bevel=0.02)
    with part("move_quiet", (-1.17, -1.87, 2.63)):
        letters("QUIET", (-1.17, -1.87, 2.63), 0.17, "glow_red", deep=0)


def pod(words, glow, lamp, accent, extra):
    """A cabin for one agent: white shell, a light round the roof, and its machine by the desk."""
    desk(glow, panels=False)
    robot(0, 0.12)
    box((0.55, -0.45, 0.32), (0.25, 0.5, 0.55), "black", bevel=0.01)
    for k in range(3):
        with part(f"move_led_{k}", (0.55, -0.195, 0.2 + k * 0.15)):
            box((0.55, -0.195, 0.2 + k * 0.15), (0.2, 0.006, 0.03), lamp, bevel=0)
    cable((0.55, -0.2, 0.5), (0.05, 0.25, 0.9), sag=0.3, n=6, r=0.015, m="black")
    cabin("white", "white")
    for s in (-1, 1):
        box((0, 1.87 * s, 2.72), (3.5, 0.02, 0.05), lamp, bevel=0)
        box((1.87 * s, 0, 2.72), (0.02, 3.5, 0.05), lamp, bevel=0)
    name_over(words, accent, "white", 3.14)
    board("DO NOT UNPLUG", (-0.95, 1.69, 1.9), 0.8, 0.26, "yellow", "black", size=0.09)
    # what cools it, on the roof
    box((-1.0, 1.0, 3.1), (1.0, 1.0, 0.3), "steel", bevel=0.04)
    cyl((-1.0, 1.0, 3.27), 0.4, 0.05, "black", seg=24, bevel=0)
    for k in range(4):
        box((-1.0, 1.0, 3.3), (0.76, 0.05, 0.02), "steel", bevel=0, rot=(0, 0, k * math.pi / 4))
    extra()


def coder_pod():
    """Coder pod: an agent with its own cabin, writing code, 1 cell (4 m)."""
    def extra():
        limb((1.3, 1.3, 2.95), (1.3, 1.3, 3.95), 0.025, "steel", seg=8, joint=False)
        sphere((1.3, 1.3, 3.98), 0.07, "glow_green", seg=10)
        torus((1.3, 1.3, 3.6), 0.2, 0.02, "steel", seg=20, sides=6)
    pod("CODER POD", "green", "glow_green", "case_green", extra)


def reviewer_pod():
    """Reviewer pod: an agent in the same cabin, looking at what the other one wrote, 1 cell (4 m)."""
    def extra():
        # the lens on the roof, bigger than it needs to be
        torus((0.75, 0.6, 3.75), 0.5, 0.06, "dark", axis="Y", seg=36)
        cyl((0.75, 0.6, 3.75), 0.47, 0.03, "glass", axis="Y", seg=32, bevel=0)
        limb((0.75, 0.6, 3.25), (0.75, 0.6, 2.95), 0.07, "dark", seg=12, joint=False)
        # and a smaller one on the desk
        torus((0.5, -0.35, 0.79), 0.09, 0.015, "black", axis="Z")
        limb((0.5, -0.26, 0.79), (0.5, -0.05, 0.79), 0.015, "black", seg=6)
    pod("REVIEWER POD", "purple", "glow_purple", "jacket_blue", extra)
