"""The buildings of the later rounds: the corner office, the coder hive, and the halls a public company buys.

Front (the output side) towards -Y, as everywhere; build.py merges, paints and exports them.
"""
import math

from shapes import (bollard, box, cable, cyl, flange, gauge, hazard_edge, lamp_wall, limb, monitor, on_floor, pad, part, pipe,
                    railing, robot, sphere, text, torus, turned, valve)


def sign(words, y, z, w, m, size=0.75):
    """A name on the roof edge, on two posts."""
    box((0, y, z), (w, 0.25, 0.95), m, bevel=0.05)
    text(words, (0, y - 0.14, z), size, "white")
    for x in (-w * 0.36, w * 0.36):
        box((x, y + 0.2, z - 0.35), (0.12, 0.12, 0.4), "steel", bevel=0)


def fan(c, r, blades=6, blade="teal"):
    """Fan blades around a hub, lying flat."""
    x, y, z = c
    cyl((x, y, z), r * 0.22, 0.06, "steel", seg=12, bevel=0)
    for k in range(blades):
        a = k * math.tau / blades
        box((x + 0.58 * r * math.cos(a), y + 0.58 * r * math.sin(a), z), (r * 0.8, r * 0.34, 0.015), blade if k == 0 else "steel", bevel=0, rot=(0.35, 0, a))


def tie(x, y):
    """What makes a robot a manager."""
    box((x, y - 0.128, 1.06), (0.05, 0.014, 0.05), "red", bevel=0.004)
    box((x, y - 0.13, 0.93), (0.065, 0.012, 0.22), "red", bevel=0.004)


def manager():
    """Corner office: an AI manager with a view of everybody else's work, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "carpet", bevel=0)
    # glass all round, so that it can see them and they know it
    for x in (-3.45, 3.45):
        for y in (-3.45, 3.45):
            box((x, y, 2.2), (0.26, 0.26, 3.8), "dark", bevel=0.03)
        box((x, 0, 0.6), (0.14, 6.7, 0.5), "wood", bevel=0.02)
        box((x, 0, 2.45), (0.05, 6.7, 3.2), "glass", bevel=0)
        for y in (-1.15, 1.15):
            box((x, y, 2.3), (0.08, 0.08, 3.5), "steel", bevel=0.01)
    for x in (-2.3, 2.3):
        box((x, -3.45, 2.2), (2.1, 0.05, 3.7), "glass", bevel=0)
        box((x * 0.55, -3.45, 2.2), (0.08, 0.1, 3.7), "steel", bevel=0.01)
    box((0, 3.45, 2.2), (6.7, 0.16, 3.8), "wood", bevel=0.02)
    box((0, 0, 4.2), (7.4, 7.4, 0.28), "dark", bevel=0.06)
    box((0, -3.72, 4.2), (7.0, 0.04, 0.08), "glow_amber", bevel=0)
    sign("CORNER OFFICE", -3.2, 4.86, 6.2, "case_green", size=0.68)
    with on_floor(0.36):
        # a desk twice as big as anybody else's, with one thing on it for show and one for work
        box((0, -0.55, 0.735), (3.0, 1.1, 0.07), "wood", bevel=0.02)
        box((0, -1.02, 0.4), (2.8, 0.06, 0.66), "wood", bevel=0.01)
        for x in (-1.2, 1.2):
            box((x, -0.5, 0.36), (0.5, 0.85, 0.7), "wood", bevel=0.02)
        box((-0.6, -0.72, 0.78), (0.22, 0.16, 0.015), "dark", bevel=0.005)
        box((-0.6, -0.72, 0.9), (0.04, 0.03, 0.28), "dark", bevel=0.005)
        box((0, -0.33, 0.78), (0.44, 0.15, 0.02), "dark", bevel=0.004)
        box((0.75, -0.9, 0.83), (0.62, 0.05, 0.13), "brass", bevel=0.01)
        cyl((1.1, -0.45, 0.83), 0.05, 0.12, "white", seg=16, bevel=0.01)
        # the chair is leather
        cyl((0, 0.15, 0.44), 0.3, 0.1, "leather", seg=20, bevel=0.03)
        box((0, 0.46, 0.95), (0.62, 0.12, 0.95), "leather", bevel=0.05)
        for x in (-0.36, 0.36):
            box((x, 0.18, 0.66), (0.09, 0.42, 0.07), "leather", bevel=0.03)
        cyl((0, 0.15, 0.24), 0.04, 0.4, "steel", seg=10, bevel=0)
        cyl((0, 0.15, 0.05), 0.3, 0.05, "steel", seg=20, bevel=0.01)
        robot(0, 0.12, wear=tie)
        # two low chairs, to be sat in while it talks
        for x in (-0.8, 0.8):
            box((x, -2.0, 0.24), (0.62, 0.6, 0.3), "fabric", bevel=0.06)
            box((x, -2.32, 0.5), (0.62, 0.12, 0.5), "fabric", bevel=0.05)
        # a plant that is doing better than the team
        cyl((-2.8, -2.7, 0.3), 0.32, 0.6, "white", seg=20, r2=0.4, bevel=0.02)
        for k in range(9):
            a = k * 2.4
            limb((-2.8, -2.7, 0.55), (-2.8 + 0.5 * math.cos(a), -2.7 + 0.5 * math.sin(a), 1.2 + 0.08 * k), 0.02, "bark", seg=5, joint=False)
            sphere((-2.8 + 0.5 * math.cos(a), -2.7 + 0.5 * math.sin(a), 1.25 + 0.08 * k), 0.24, "foliage", scale=(1, 1, 0.45), seg=8)
        # a putting mat: nobody has ever seen it used
        box((2.6, 0.6, 0.02), (0.7, 4.2, 0.03), "case_green", bevel=0)
        cyl((2.6, 2.3, 0.04), 0.1, 0.01, "black", seg=16, bevel=0)
        sphere((2.6, -0.9, 0.06), 0.04, "white", seg=8)
        limb((2.95, -0.8, 0.05), (3.2, -0.2, 1.0), 0.015, "steel", seg=6, joint=False)
    monitor(-0.6, -0.70, 1.44, "green")
    # the back wall: who answers to whom, and a clock that is five minutes ahead
    box((-1.2, 3.34, 2.5), (3.4, 0.05, 2.3), "white", bevel=0.01)
    for (x, z, w) in ((-1.2, 3.3, 0.7), (-2.2, 2.55, 0.55), (-1.2, 2.55, 0.55), (-0.2, 2.55, 0.55)):
        box((x, 3.3, z), (w, 0.03, 0.34), "case_green" if w > 0.6 else "jacket_blue", bevel=0.01)
        box((x, 3.3, z - 0.36), (0.03, 0.02, 0.42), "dark", bevel=0)
    box((-1.2, 3.3, 2.92), (2.03, 0.02, 0.03), "dark", bevel=0)
    text("ME", (-1.2, 3.27, 3.3), 0.24, "white")
    for k in range(6):
        with part(f"move_report_{k}", (-2.6 + k * 0.56, 3.3, 1.8)):
            box((-2.6 + k * 0.56, 3.3, 1.8), (0.4, 0.03, 0.26), "sticky", bevel=0.005)
    cyl((1.7, 3.33, 3.1), 0.5, 0.06, "white", axis="Y", seg=36, bevel=0.01)
    torus((1.7, 3.3, 3.1), 0.5, 0.04, "dark", axis="Y", seg=36)
    with part("move_clock_long", (1.7, 3.28, 3.1)):
        box((1.7, 3.28, 3.28), (0.035, 0.012, 0.38), "black", bevel=0)
    with part("move_clock_short", (1.7, 3.285, 3.1)):
        box((1.7, 3.285, 3.21), (0.05, 0.012, 0.24), "black", bevel=0)
    text("SYNERGY", (1.7, 3.35, 2.1), 0.42, "brass")
    # what the agents around it feel: a mast on the roof, and its rings
    cyl((0, 0.9, 4.45), 0.45, 0.24, "steel", seg=24, bevel=0.02)
    cyl((0, 0.9, 5.25), 0.07, 1.5, "steel", seg=12, bevel=0)
    sphere((0, 0.9, 6.05), 0.14, "glow_amber", seg=12)
    for k in range(3):
        with part(f"move_ring_{k}", (0, 0.9, 5.0 + k * 0.4)):
            torus((0, 0.9, 5.0 + k * 0.4), 1.15 - k * 0.32, 0.035, "glow_amber", seg=36, sides=6)
    for x in (-1.3, 1.3):
        bollard((x, -3.72))
    hazard_edge(8, -3.75)


def swarm():
    """Coder hive: four agents around one table, all wired to the same thought, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "rubber", bevel=0)
    for x in (-3.4, 3.4):
        for y in (-3.4, 3.4):
            box((x, y, 2.5), (0.28, 0.28, 4.4), "teal", bevel=0.03)
            box((x, y, 0.55), (0.36, 0.36, 0.5), "hazard", bevel=0.02)
    # an open crown for a roof: beams that meet over the table, and what hangs there
    for s in (-1, 1):
        box((0, 3.4 * s, 4.7), (7.1, 0.3, 0.36), "teal", bevel=0.04)
        box((3.4 * s, 0, 4.7), (0.3, 7.1, 0.36), "teal", bevel=0.04)
        limb((-3.3, 3.3 * s, 4.7), (3.3, -3.3 * s, 4.7), 0.11, "steel", seg=10, joint=False)
    sign("CODER HIVE", -3.4, 5.35, 5.2, "jacket_blue")
    cyl((0, 0, 4.55), 0.8, 0.5, "dark", seg=32, bevel=0.03)
    cyl((0, 0, 4.1), 0.18, 0.6, "steel", seg=16, bevel=0)
    # the shared context
    sphere((0, 0, 3.15), 0.5, "window", seg=24)
    with part("move_core", (0, 0, 3.15)):
        sphere((0, 0, 3.15), 0.6, "glow_cyan", seg=20)
    with part("move_ring_0", (0, 0, 3.15)):
        torus((0, 0, 3.15), 1.05, 0.045, "steel", seg=40)
        for k in range(4):
            a = (k + 0.5) * math.tau / 4
            box((1.05 * math.cos(a), 1.05 * math.sin(a), 3.15), (0.2, 0.2, 0.2), "yellow", bevel=0.03)
    # one table for four
    with on_floor(0.36):
        box((0, 0, 0.735), (3.7, 1.7, 0.05), "white", bevel=0.02)
        for x in (-1.6, 0, 1.6):
            box((x, 0, 0.36), (0.07, 1.3, 0.72), "dark", bevel=0.01)
        box((0, 0, 0.95), (3.5, 0.04, 0.38), "dark", bevel=0.01)
        cyl((0, 0, 1.0), 0.16, 0.5, "steel", seg=16, bevel=0.01)

    def pair(names):
        for x, who in zip((-0.95, 0.95), names):
            with on_floor(0.36):
                cyl((x, 0.92, 0.45), 0.24, 0.07, "chair", seg=20, bevel=0.02)
                box((x, 1.19, 0.8), (0.4, 0.06, 0.45), "chair", bevel=0.03)
                cyl((x, 0.92, 0.22), 0.04, 0.42, "steel", seg=10, bevel=0)
                cyl((x, 0.92, 0.03), 0.26, 0.04, "steel", seg=20, bevel=0.01)
                box((x, 0.42, 0.77), (0.44, 0.15, 0.02), "dark", bevel=0.004)
                robot(x, 0.89, who=who)
            box((x, 0.1, 1.24), (0.05, 0.05, 0.2), "dark", bevel=0)
            monitor(x, 0.1, 1.5, "cyan", who=who)
            cable((x, 0.05, 1.7), (0.25 * (1 if x > 0 else -1), 0.1, 4.35), sag=0.35, n=8, r=0.03, m="case_purple")
    pair(("_a", "_b"))
    with turned(0, 0):
        pair(("_c", "_d"))
    # their machine, in the corner, and the ducts that keep it cool
    for (x, y) in ((-2.7, 2.6), (2.7, 2.6)):
        box((x, y, 1.55), (1.1, 1.1, 2.4), "black", bevel=0.03)
        for r in range(6):
            box((x, y - 0.56, 0.65 + r * 0.36), (0.9, 0.02, 0.26), "dark", bevel=0)
        cable((x, y, 2.75), (0, 0.2, 4.6), sag=0.3, n=6, r=0.04, m="black")
    for g in range(3):
        with part(f"move_led_{g}", (0, 2.02, 1.5)):
            for i in range(12):
                if i % 3 == g:
                    x = (-2.7, 2.7)[i // 6] - 0.3
                    for d in range(4):
                        box((x + d * 0.14, 2.02, 0.65 + (i % 6) * 0.36), (0.08, 0.01, 0.05), "glow_cyan" if g else "glow_green", bevel=0)
    for x in (-1.3, 1.3):
        bollard((x, -3.72))
    hazard_edge(8, -3.75)


def overflow(junction, gate_light):
    """Overflow splitter: straight on while there is room, by the sides when there isn't, 1 cell (4 m)."""
    front, back, left, right = (0, -1), (0, 1), (-1, 0), (1, 0)
    junction("red", "OVERFLOW", [back], [front, left, right])
    gate_light(0, *front, "glow_green")
    gate_light(1, *left, "glow_amber")
    gate_light(2, *right, "glow_amber")
    # a basin on the roof that is always about to run over, and the two spouts for when it does
    cyl((0, 0, 2.86), 0.72, 0.5, "steel", seg=32, bevel=0.02)
    torus((0, 0, 3.12), 0.7, 0.05, "white", seg=32)
    with part("move_level", (0, 0, 2.95)):
        cyl((0, 0, 3.03), 0.63, 0.16, "glow_amber", seg=32, bevel=0)
    for s in (-1, 1):
        box((0.98 * s, 0, 2.95), (0.62, 0.36, 0.05), "white", bevel=0.01, rot=(0, 0.45 * s, 0))
        for y in (-0.18, 0.18):
            box((0.98 * s, y, 3.0), (0.62, 0.04, 0.16), "white", bevel=0.01, rot=(0, 0.45 * s, 0))


def turbine_hall():
    """Turbine hall: one long shaft that eight generators would envy, 3x3 cells (12 m)."""
    pad(12)
    box((0, 0, 0.33), (11.2, 11.2, 0.06), "concrete", bevel=0)
    # the boiler house along the back, with its fires showing
    H = 5.4
    box((0, 2.6, 0.3 + H / 2), (10.6, 4.6, H), "cladding")
    box((0, 2.6, H + 0.42), (11.0, 5.0, 0.3), "teal")
    railing(-5.3, 5.3, 0.3, 4.9, H + 0.55)
    for x in (-5.2, 5.2):
        for y in (0.4, 4.8):
            box((x, y, 0.3 + H / 2), (0.4, 0.4, H), "teal")
    for i, x in enumerate((-3.9, -1.3, 1.3, 3.9)):
        box((x, 0.27, 1.5), (1.5, 0.12, 1.5), "black", bevel=0.02)
        for (cx, cz, sx, sz) in ((x - 0.82, 1.5, 0.16, 1.8), (x + 0.82, 1.5, 0.16, 1.8), (x, 2.33, 1.8, 0.16)):
            box((cx, 0.22, cz), (sx, 0.14, sz), "yellow", bevel=0.02)
        with part(f"move_fire_{i}", (x, 0.2, 1.4)):
            box((x, 0.2, 1.45), (1.3, 0.02, 1.2), "glow_fire", bevel=0)
        for k in range(6):
            box((x - 0.55 + k * 0.22, 0.17, 1.5), (0.05, 0.04, 1.4), "dark", bevel=0.01)
        gauge((x, 0.2, 2.75))
        # steam comes down to the turbine
        pipe([(x, 0.3, 4.4), (x, -2.6, 4.4), (x, -2.6, 3.3)], 0.2, "steel")
        valve((x, -1.3, 4.72), 0.3)
    box((0, 0.24, 3.55), (9.6, 0.06, 0.7), "window", bevel=0.01)
    sign("TURBINE HALL", 0.2, H + 1.25, 7.6, "red", size=0.8)
    # four stacks in a row; the flues that go on through a roof are the generator's, twice
    for x in (-4.5, -1.5, 1.5, 4.5):
        cyl((x, 1.9, 7.75), 0.55, 4.5, "white", seg=32)
        cyl((x, 1.9, 9.9), 0.62, 0.25, "red", seg=32)
        cyl((x, 1.9, 9.6), 0.56, 0.4, "black", seg=32, bevel=0)
        for z in (6.4, 8.2):
            cyl((x, 1.9, z), 0.6, 0.12, "dark", seg=32)
    for z in (7.3, 9.1):
        box((0, 1.9, z), (9.0, 0.08, 0.12), "dark", bevel=0.01)
    # the shaft: casings that get wider with the steam, the open rotor, and the machine it turns
    y, z = -2.9, 2.05
    for (x, w, r) in ((-4.3, 1.1, 0.8), (-3.0, 1.3, 1.05), (-1.4, 1.7, 1.3)):
        cyl((x, y, z), r, w, "steel", axis="X", seg=48)
        for s in (-1, 1):
            cyl((x + s * (w / 2 - 0.05), y, z), r + 0.1, 0.16, "red", axis="X", seg=48)
            for k in range(14):
                a = k * math.tau / 14
                sphere((x + s * (w / 2 + 0.03), y + (r + 0.05) * math.cos(a), z + (r + 0.05) * math.sin(a)), 0.035, "steel", seg=6)
    with part("move_rotor", (0.5, y, z)):
        cyl((0.5, y, z), 0.32, 2.2, "dark", axis="X", seg=24, bevel=0)
        for d in range(5):
            x = -0.3 + d * 0.4
            cyl((x, y, z), 0.75, 0.07, "steel", axis="X", seg=32, bevel=0)
            for k in range(18):
                a = k * math.tau / 18
                box((x, y + 1.08 * math.cos(a), z + 1.08 * math.sin(a)), (0.16, 0.72, 0.05), "yellow" if k == 0 else "steel", bevel=0, rot=(a, 0, 0))
    cyl((3.2, y, z), 1.25, 2.9, "teal", axis="X", seg=48)
    for k in range(9):
        cyl((2.1 + k * 0.28, y, z), 1.33, 0.07, "teal", axis="X", seg=48, bevel=0)
    cyl((4.85, y, z), 0.7, 0.5, "dark", axis="X", seg=32)
    for x in (-4.3, -2.2, -0.75, 1.75, 3.2, 4.4):
        box((x, y, 0.7), (0.45, 1.9, 0.75), "dark", bevel=0.03)
    # the gallery in front, a control desk and what it reads
    railing(-5.4, 5.4, -5.35, -4.6, 0.36)
    box((-2.6, -5.0, 0.85), (1.6, 0.5, 1.0), "dark", bevel=0.03)
    monitor(-2.6, -5.27, 1.05, "cyan", w=1.1, h=0.55, facing=-1)
    for k in range(3):
        with part(f"move_led_{k}", (0.2 + k * 0.4, -5.22, 1.0)):
            box((0.2 + k * 0.4, -5.22, 1.0), (0.24, 0.02, 0.12), ("glow_green", "glow_amber", "glow_green")[k], bevel=0)
    box((0.6, -5.05, 0.95), (1.5, 0.3, 1.1), "yellow", bevel=0.03)
    # coal comes in over the back wall on two conveyors
    for i, x in enumerate((1.9, 5.0)):
        x = 4.0 if i else 0.0
        a, b = (x, 5.6, 0.9), (x, 4.9, 4.7)
        box((x, 5.25, 2.8), (0.8, 0.1, 3.9), "rubber", bevel=0.01, rot=(0.18, 0, 0))
        for s in (-1, 1):
            box((x + 0.43 * s, 5.25, 2.8), (0.07, 0.28, 3.9), "yellow", bevel=0.01, rot=(0.18, 0, 0))
        with part(f"move_coal_{i}", (x, 5.6, 1.0)):
            for k in range(7):
                t = 0.03 + k * 0.14
                for (dx, r) in ((-0.16, 0.15), (0.14, 0.13)):
                    sphere((x + dx, a[1] + (b[1] - a[1]) * t + 0.1, a[2] + (b[2] - a[2]) * t), r, "coal", scale=(1.1, 0.8, 1), seg=6)
    for x in (-4.6, 4.6):
        lamp_wall((x, 0.28, 4.7))
    for x in (-2.0, 2.0):
        bollard((x, -5.72))
    hazard_edge(12, -5.75)


def gpu_hall():
    """GPU hall: racks in aisles behind glass, and more cooling than anything needs, 3x3 cells (12 m)."""
    pad(12)
    box((0, 0, 0.33), (11.2, 11.2, 0.06), "rubber", bevel=0)
    H = 4.9
    box((0, 5.3, 0.3 + H / 2), (10.8, 0.25, H), "white")
    for x in (-5.35, 5.35):
        for y in (-5.3, 0, 5.3):
            box((x, y, 0.3 + H / 2), (0.36, 0.36, H), "white", bevel=0.04)
        box((x, 0, 0.8), (0.16, 10.3, 1.0), "white", bevel=0.03)
        box((x, 0, 3.2), (0.05, 10.3, 3.8), "glass", bevel=0)
    for x in (-3.6, -1.75, 1.75, 3.6):
        box((x, -5.3, 0.3 + H / 2), (0.12, 0.14, H), "steel", bevel=0.02)
    for x in (-3.55, 3.55):
        box((x, -5.3, 0.3 + H / 2), (3.5, 0.05, H - 0.1), "glass", bevel=0)
    box((0, 0, H + 0.5), (11.3, 11.3, 0.4), "white", bevel=0.1)
    box((0, -5.67, H + 0.5), (10.9, 0.05, 0.12), "glow_green", bevel=0)
    sign("GPU HALL", -5.1, H + 1.2, 6.0, "case_green", size=0.8)
    # four rows of racks, their doors towards the front
    lights = []
    for row, y in enumerate((-3.4, -0.9, 1.6, 4.1)):
        for k in range(6):
            x = -4.1 + k * 1.64
            if abs(x) < 0.9 and row == 0:
                continue  # room for the door
            box((x, y, 1.75), (1.4, 1.1, 2.8), "black", bevel=0.03)
            box((x, y - 0.56, 1.75), (1.24, 0.02, 2.6), "dark", bevel=0)
            for r in range(8):
                lights.append((x, y - 0.58, 0.65 + r * 0.32))
        box((0, y, 3.45), (10.0, 0.5, 0.1), "steel", bevel=0)
        # coolant, there and back
        pipe([(-5.0, y + 0.15, 3.8), (5.0, y + 0.15, 3.8)], 0.1, "jacket_blue", flanges=False)
        pipe([(-5.0, y - 0.2, 3.8), (5.0, y - 0.2, 3.8)], 0.1, "tape_red", flanges=False)
        for k in range(3):
            flange((-3.0 + k * 3.0, y + 0.15, 3.8), 0.1, axis="X")
    for g in range(6):
        with part(f"move_leds_{g}", (0, 0, 1.75)):
            for i, (x, y, z) in enumerate(lights):
                if (i * 7 + i // 8) % 6 == g:
                    box((x - 0.12, y, z), (0.8, 0.01, 0.05), "glow_green" if g % 3 else "glow_cyan", bevel=0)
                    box((x + 0.45, y, z), (0.1, 0.01, 0.05), "glow_white", bevel=0)
    # the chillers on the roof
    n = 0
    for x in (-3.6, 0.0, 3.6):
        for y in (-1.6, 2.8):
            box((x, y, H + 1.35), (3.1, 3.4, 1.3), "steel")
            for k in range(7):
                box((x, y - 1.72, H + 0.95 + k * 0.13), (2.7, 0.04, 0.05), "dark", bevel=0)
            cyl((x, y, H + 2.02), 1.25, 0.06, "black", seg=36, bevel=0)
            torus((x, y, H + 2.05), 1.25, 0.06, "dark", seg=36)
            with part(f"move_fan_{n}", (x, y, H + 2.12)):
                fan((x, y, H + 2.12), 1.15, blades=8, blade="case_green")
            n += 1
    for y in (-1.6, 2.8):
        pipe([(-3.6, y + 0.9, H + 2.25), (3.6, y + 0.9, H + 2.25)], 0.14, "jacket_blue")
    # the door, and the sign that says how loud it is
    box((0, -5.3, 1.7), (1.9, 0.12, 2.8), "dark", bevel=0.03)
    box((0, -5.37, 1.75), (1.6, 0.02, 2.5), "glass", bevel=0)
    box((0, -5.36, 3.35), (1.9, 0.1, 0.4), "yellow", bevel=0.02)
    text("QUIET PLEASE", (0, -5.42, 3.35), 0.2, "black")
    box((2.75, -5.62, 0.95), (0.9, 0.4, 1.3), "white", bevel=0.03)
    monitor(2.75, -5.84, 1.2, "green", w=0.7, h=0.42, facing=-1)
    for x in (-1.5, 1.5):
        bollard((x, -5.72))
    hazard_edge(12, -5.75)


def gear(c, r, m, teeth=10, axis="Y", thick=0.16):
    """A gear wheel that faces along `axis`."""
    x, y, z = c
    cyl(c, r, thick, m, axis=axis, seg=28, bevel=0.015)
    cyl(c, r * 0.3, thick + 0.08, "steel", axis=axis, seg=14, bevel=0.01)
    for k in range(teeth):
        a = k * math.tau / teeth
        u, v = r * 1.06 * math.cos(a), r * 1.06 * math.sin(a)
        if axis == "Y":
            box((x + u, y, z + v), (r * 0.26, thick * 0.96, r * 0.24), m, bevel=0.01, rot=(0, -a, 0))
        else:
            box((x + u, y + v, z), (r * 0.26, r * 0.24, thick * 0.96), m, bevel=0.01, rot=(0, 0, a))


def agent_desk(x, y, glow, who="", wear=None):
    """An agent at a small desk of its own, facing the front. Stands on whatever floor is set."""
    box((x, y - 0.55, 0.735), (1.7, 0.85, 0.05), "white", bevel=0.01)
    for sx in (-0.78, 0.78):
        box((x + sx, y - 0.55, 0.36), (0.06, 0.75, 0.71), "dark", bevel=0.01)
    box((x, y - 0.9, 0.46), (1.5, 0.03, 0.42), "teal", bevel=0.005)
    box((x + 0.45, y - 0.8, 0.9), (0.04, 0.03, 0.28), "dark", bevel=0.005)
    box((x + 0.45, y - 0.8, 0.77), (0.22, 0.16, 0.015), "dark", bevel=0.005)
    box((x, y - 0.4, 0.768), (0.44, 0.15, 0.02), "dark", bevel=0.004)
    cyl((x, y + 0.05, 0.45), 0.24, 0.07, "chair", seg=20, bevel=0.02)
    cyl((x, y + 0.05, 0.22), 0.035, 0.42, "steel", seg=10, bevel=0)
    cyl((x, y + 0.05, 0.03), 0.28, 0.04, "steel", seg=20, bevel=0.01)
    robot(x, y, who, wear)
    monitor(x + 0.45, y - 0.78, 1.12, glow, who)


def finisher():
    """Finishing shop: does what the model promised to do later, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "rubber", bevel=0)
    # the wall of promises: one note comes off the pile and onto it at a time
    box((0, 3.3, 2.5), (7.0, 0.2, 4.3), "wood", bevel=0.03)
    box((0, 3.17, 2.75), (6.5, 0.05, 2.9), "white", bevel=0.01)
    for x in (-3.4, 3.4):
        box((x, 3.3, 2.5), (0.3, 0.34, 4.5), "dark", bevel=0.03)
    text("TODO", (-2.0, 3.13, 3.8), 0.62, "black")
    text("DONE", (1.75, 3.13, 3.8), 0.62, "case_green")
    box((-0.1, 3.13, 2.75), (0.04, 0.02, 2.7), "dark", bevel=0)
    for k in range(20):
        x, z = -3.0 + 0.53 * (k % 5), 3.25 - 0.52 * (k // 5)
        box((x, 3.13, z), (0.4, 0.02, 0.4), ("sticky", "line_yellow", "sticky")[k % 3], bevel=0.004, rot=(0, 0.12 * math.sin(k * 2.3), 0))
        box((x, 3.115, z), (0.26, 0.01, 0.03), "black", bevel=0)
    for k in range(6):
        x, z = 0.55 + 0.9 * (k % 3), 3.1 - 0.75 * (k // 3)
        with part(f"move_note_{k}", (x, 3.13, z)):
            box((x, 3.13, z), (0.52, 0.02, 0.52), "case_green", bevel=0.004)
            limb((x - 0.15, 3.11, z), (x - 0.04, 3.11, z - 0.13), 0.025, "white", seg=6, joint=False)
            limb((x - 0.04, 3.11, z - 0.13), (x + 0.17, 3.11, z + 0.15), 0.025, "white", seg=6, joint=False)
    # the bench: a block that is half there, and the press that puts the other half on
    box((0.9, -0.3, 0.75), (3.6, 2.6, 0.8), "teal", bevel=0.05)
    box((0.9, -0.3, 1.18), (3.8, 2.8, 0.1), "steel", bevel=0.02)
    box((0.9, -1.72, 1.18), (3.8, 0.02, 0.1), "hazard", bevel=0)
    for x in (-0.65, 2.45):
        for y in (-1.3, 0.7):
            cyl((x, y, 2.75), 0.1, 3.1, "steel", seg=16, bevel=0)
    box((0.9, -0.3, 4.4), (3.7, 2.6, 0.5), "yellow", bevel=0.06)
    text("FINISHING SHOP", (0.9, -1.62, 4.4), 0.36, "black")
    box((0.9, -0.3, 1.55), (1.9, 1.4, 0.66), "case_green", bevel=0.06)
    box((0.9, -0.3, 1.89), (1.6, 1.1, 0.03), "black", bevel=0)
    for k in range(4):
        x = 0.3 + k * 0.4
        with part(f"move_led_{k}", (x, -0.3, 1.92)):
            box((x, -0.3, 1.92), (0.16, 0.8, 0.02), ("glow_amber", "glow_cyan", "glow_green", "glow_cyan")[k], bevel=0)
    text("</>", (0.9, -1.01, 1.55), 0.42, "white")
    with part("move_lid", (0.9, -0.3, 3.0)):
        cyl((0.9, -0.3, 3.65), 0.16, 1.3, "steel", seg=20, bevel=0)
        cyl((0.9, -0.3, 3.05), 0.5, 0.14, "dark", seg=24, bevel=0.02)
        box((0.9, -0.3, 2.83), (1.92, 1.42, 0.32), "case_green", bevel=0.06)
        box((0.9, -0.3, 2.99), (0.7, 0.16, 0.08), "black", bevel=0.02)
    with on_floor(0.36):
        agent_desk(-2.2, -1.5, "green")
        # screws left over; it says that is normal
        cyl((-2.3, 1.4, 0.35), 0.45, 0.7, "steel", seg=24, bevel=0.02)
        for k in range(9):
            a = k * 2.4
            limb((-2.3 + 0.3 * math.cos(a), 1.4 + 0.3 * math.sin(a), 0.68), (-2.3 + 0.12 * math.cos(a), 1.4 + 0.12 * math.sin(a), 0.95), 0.035, "brass", seg=6, joint=False)
    for x in (-1.3, 1.3):
        bollard((x, -3.72))
    hazard_edge(8, -3.75)


def compliance():
    """Compliance office: a very large rubber stamp, and a queue, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "carpet", bevel=0)
    # the stamp in its portal: columns, a pediment, and two tonnes of approval
    for x in (-1.0, 3.2):
        for y in (-1.6, 1.4):
            cyl((x, y, 2.6), 0.24, 4.5, "white", seg=28, bevel=0)
            box((x, y, 0.5), (0.72, 0.72, 0.3), "white", bevel=0.03)
            box((x, y, 4.75), (0.72, 0.72, 0.24), "white", bevel=0.03)
    box((1.1, -0.1, 5.1), (5.2, 4.0, 0.5), "white", bevel=0.05)
    box((1.1, -2.12, 5.1), (5.0, 0.04, 0.1), "brass", bevel=0)
    text("COMPLIANCE OFFICE", (1.1, -2.13, 5.12), 0.42, "case_purple")
    for k in range(4):
        box((1.1, -0.1, 5.45 + 0.2 * k), (4.4 - 1.1 * k, 3.4, 0.2), "white", bevel=0.02)
    box((1.1, -0.1, 0.75), (2.9, 2.3, 0.8), "wood", bevel=0.05)
    box((1.1, -0.1, 1.17), (2.6, 2.0, 0.06), "leather", bevel=0.01)
    # what waits for its signature: a drive, and the form that goes with it
    box((1.1, -0.1, 1.36), (1.5, 1.1, 0.3), "jacket_blue", bevel=0.04)
    box((1.1, -0.1, 1.53), (1.0, 0.8, 0.02), "paper", bevel=0)
    for k in range(3):
        box((1.1, -0.35 + 0.2 * k, 1.545), (0.75, 0.04, 0.006), "black", bevel=0)
    with part("move_stamp", (1.1, -0.1, 3.4)):
        cyl((1.1, -0.1, 2.55), 0.62, 0.2, "red", seg=32, bevel=0.02)
        cyl((1.1, -0.1, 2.78), 0.68, 0.28, "wood", seg=32, bevel=0.04)
        cyl((1.1, -0.1, 3.2), 0.2, 0.7, "wood", seg=24, r2=0.32, bevel=0.02)
        sphere((1.1, -0.1, 3.75), 0.42, "wood", seg=20)
        cyl((1.1, -0.1, 4.4), 0.09, 1.1, "steel", seg=14, bevel=0)
    # yes and no; no is the one that works all day
    box((-1.0, -1.95, 3.1), (0.5, 0.2, 1.1), "dark", bevel=0.04)
    for k, m in enumerate(("glow_green", "glow_red")):
        with part(f"move_led_{k}", (-1.0, -2.06, 2.85 + 0.5 * k)):
            cyl((-1.0, -2.07, 2.85 + 0.5 * k), 0.16, 0.03, m, axis="Y", seg=20, bevel=0)
    # everything it was ever sent, unread
    box((-0.2, 3.25, 2.2), (6.6, 0.5, 3.8), "wood", bevel=0.03)
    for row in range(4):
        z = 0.75 + 0.92 * row
        box((-0.2, 2.98, z + 0.36), (6.2, 0.04, 0.78), "dark", bevel=0)
        for k in range(20):
            tall = 0.6 + 0.06 * math.sin(k * 1.9 + row)
            box((-3.1 + k * 0.305, 2.9, z + tall / 2), (0.22, 0.24, tall), ("jacket_blue", "tape_red", "case_green", "paper", "case_purple")[(k * 3 + row) % 5], bevel=0.01)
    with on_floor(0.36):
        agent_desk(-2.3, -0.9, "purple", wear=tie)
        # the queue, and its number, which is not going down
        for (x, y) in ((-3.2, -3.0), (-1.7, -3.0), (-0.2, -3.0)):
            cyl((x, y, 0.5), 0.035, 1.0, "brass", seg=12, bevel=0)
            cyl((x, y, 0.03), 0.2, 0.05, "brass", seg=20, bevel=0.01)
            sphere((x, y, 1.03), 0.06, "brass", seg=10)
        for x in (-3.2, -1.7):
            for k in range(6):
                a, b = k / 6, (k + 1) / 6
                sag = lambda t: 0.9 - 0.9 * t * (1 - t)
                limb((x + 1.5 * a, -3.0, sag(a)), (x + 1.5 * b, -3.0, sag(b)), 0.035, "red", seg=8, joint=False)
    for x in (-1.3, 1.3):
        bollard((x, -3.72))
    hazard_edge(8, -3.75)


def simplifier():
    """Refactoring shop: Occam's razor, full size, 2x2 cells (8 m)."""
    pad(8)
    box((0, 0, 0.33), (7.4, 7.4, 0.06), "concrete", bevel=0)
    # what comes in: a machine for making a machine that says hello
    box((-0.6, 2.3, 0.6), (5.6, 1.9, 0.5), "dark", bevel=0.04)
    for (k, x, z, r, m, teeth) in ((0, -2.6, 1.85, 0.8, "brass", 12), (1, -1.25, 2.55, 0.62, "steel", 10), (2, -0.05, 1.75, 0.68, "yellow", 11),
                                   (3, 1.15, 2.5, 0.6, "case_purple", 10), (4, -0.1, 3.4, 0.55, "teal", 9)):
        with part(f"move_gear_{k}", (x, 2.0, z)):
            gear((x, 2.0, z), r, m, teeth)
        limb((x, 2.1, z), (x, 2.9, z), 0.07, "steel", seg=10, joint=False)
    box((-0.6, 2.95, 2.2), (5.4, 0.2, 3.4), "teal", bevel=0.04)
    pipe([(-3.1, 2.7, 0.9), (-3.1, 2.7, 4.3), (-1.8, 2.7, 4.3), (-1.8, 2.7, 3.7)], 0.1, "pipe_red")
    pipe([(1.7, 2.6, 0.9), (1.7, 2.6, 4.0), (0.8, 2.6, 4.0), (0.8, 2.6, 3.4)], 0.1, "steel")
    gauge((-2.3, 2.8, 3.5))
    # the razor: a post, a handle that stays, and a blade that comes down on whatever is not needed
    box((2.9, 0.4, 2.7), (0.6, 0.8, 4.8), "dark", bevel=0.06)
    box((2.9, 0.4, 0.55), (1.2, 1.6, 0.4), "hazard", bevel=0.03)
    cyl((2.9, -0.15, 4.6), 0.34, 0.5, "steel", axis="Y", seg=28, bevel=0.03)
    with part("move_blade", (2.9, -0.3, 4.6)):
        box((0.75, -0.3, 4.62), (4.0, 0.09, 0.95), "steel", bevel=0.02)
        box((0.75, -0.3, 4.12), (3.9, 0.035, 0.12), "white", bevel=0)
        box((-1.2, -0.3, 4.75), (0.3, 0.08, 0.7), "steel", bevel=0.02)
        text("OCCAM", (0.75, -0.35, 4.68), 0.55, "black")
    box((0.6, -0.3, 0.9), (3.0, 1.2, 1.1), "wood", bevel=0.05)
    box((0.6, -0.3, 1.47), (3.1, 1.3, 0.06), "steel", bevel=0.01)
    # what comes out: a box
    box((0.6, -0.3, 1.78), (0.9, 0.8, 0.56), "case_green", bevel=0.06)
    # and what was cut away
    for k in range(11):
        a = k * 2.4
        r = 0.18 + 0.05 * (k % 4)
        cyl((2.3 + 0.55 * math.cos(a), -2.3 + 0.45 * math.sin(a), 0.42 + 0.07 * (k // 3)), r, 0.09, ("brass", "steel", "yellow", "case_purple")[k % 4], seg=12, bevel=0.01)
    box((-0.6, -3.28, 1.2), (4.3, 0.14, 0.8), "teal", bevel=0.05)
    text("REFACTORING SHOP", (-0.6, -3.36, 1.2), 0.4, "white")
    for x in (-2.4, 1.2):
        box((x, -3.28, 0.6), (0.14, 0.14, 0.6), "steel", bevel=0)
    with on_floor(0.36):
        agent_desk(-2.3, -0.9, "cyan")
    for k in range(3):
        with part(f"move_led_{k}", (2.9, -0.02, 2.2 + 0.4 * k)):
            box((2.9, -0.02, 2.2 + 0.4 * k), (0.2, 0.04, 0.2), ("glow_red", "glow_amber", "glow_green")[k], bevel=0)
    for x in (-1.3, 1.3):
        bollard((x, -3.72))
    hazard_edge(8, -3.75)


def item_code_todo(item_code):
    """A code block with a note where its other half should be."""
    item_code("case_green")
    box((0.12, -0.27, 0.2), (0.26, 0.012, 0.26), "line_yellow", bevel=0.003, rot=(0, 0.12, 0))
    text("TODO", (0.12, -0.279, 0.2), 0.085, "black")
    box((-0.2, 0.05, 0.43), (0.26, 0.34, 0.02), "line_yellow", bevel=0.003, rot=(0, 0, 0.2))
    box((0.2, 0.0, 0.43), (0.24, 0.24, 0.02), "sticky", bevel=0.003, rot=(0, 0, -0.3))


def item_code_over(item_code):
    """An over-engineered code block: the same block, with a framework."""
    item_code("case_green")
    box((0, 0, 0.6), (0.52, 0.38, 0.24), "case_purple", bevel=0.04)
    box((0, 0, 0.81), (0.32, 0.26, 0.16), "yellow", bevel=0.03)
    gear((-0.05, -0.23, 0.6), 0.1, "brass", 8, thick=0.05)
    gear((0.14, -0.23, 0.66), 0.07, "steel", 7, thick=0.05)
    for x in (-0.33, 0.33):
        limb((x, 0.1, 0.4), (x * 0.4, 0.1, 0.86), 0.022, "steel", seg=6, joint=False)
    limb((0.1, 0.05, 0.88), (0.1, 0.05, 1.08), 0.012, "dark", seg=6, joint=False)
    sphere((0.1, 0.05, 1.09), 0.03, "glow_red", seg=8)


def item_data_signed(item_data):
    """Data somebody signed for: a form with a red seal on it."""
    item_data()
    box((0, 0.02, 0.25), (0.34, 0.4, 0.012), "paper", bevel=0, rot=(0, 0, 0.15))
    cyl((0.06, -0.04, 0.268), 0.11, 0.03, "tape_red", seg=18, bevel=0.005)
    for s in (-1, 1):
        box((0.06 + 0.05 * s, -0.17, 0.26), (0.05, 0.16, 0.01), "tape_red", bevel=0, rot=(0, 0, 0.25 * s))
