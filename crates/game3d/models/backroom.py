"""What stands in the back room of a shop that hires us: desk-sized machines, the papers, and the meter.

One cell each, and a cell is a metre there. Belts are a quarter of the campus's size and lie on the floor, so
everything takes its paper through a mouth at the skirting: green lips where paper comes out, red where it is
turned away, white where it goes in. One looks down at these machines, so what matters is on top.

A machine is made facing its output, -Y. Its input is at +Y, its right hand (rejects) at -X and its left hand
(power, compute) at +X. The papers are made four times too big, like everything on a belt; the game shrinks them.
"""
import math

from shapes import box, cable, cyl, limb, part, sphere, text, torus

FRONT, BACK, RIGHT, LEFT = (0, -1), (0, 1), (-1, 0), (1, 0)
LIPS = {"in": "paper", "out": "case_green", "reject": "case_red"}


def mouth(side, kind, d):
    """Where a belt meets a machine whose wall is `d` from its middle."""
    dx, dy = side
    size = lambda along, across, h: (across if dx else along, along if dx else across, h)
    at = lambda out, z: (dx * (d + out), dy * (d + out), z)
    box(at(0.004, 0.12), size(0.38, 0.02, 0.17), "black", bevel=0)
    box(at(0.03, 0.22), size(0.44, 0.08, 0.035), LIPS[kind], bevel=0.008)
    for s in (-0.21, 0.21):
        c = at(0.02, 0.11)
        box((c[0] + (s if dy else 0), c[1] + (s if dx else 0), 0.11), size(0.03, 0.06, 0.2), LIPS[kind], bevel=0.005)


def socket(kinds=("yellow",), d=0.4):
    """Where the lines plug in, on the left hand."""
    for k, m in enumerate(kinds):
        y = (k - (len(kinds) - 1) / 2) * 0.2
        box((d + 0.012, y, 0.1), (0.03, 0.15, 0.13), m, bevel=0.008)
        for s in (-0.03, 0.03):
            cyl((d + 0.03, y + s, 0.1), 0.013, 0.006, "black", axis="X", seg=8, bevel=0)


def flat_text(body, c, size, m, turn=0.0):
    """Letters lying on a top, read by who stands in front (turned by `turn`)."""
    o = text(body, c, size, m)
    o.rotation_euler = (0, 0, turn)
    o.data.extrude = 0.003
    return o


def wall_text(body, c, size, m, side):
    """Letters on the wall at `side`."""
    o = text(body, c, size, m)
    o.data.extrude = 0.004
    o.rotation_euler = (math.pi / 2, 0, {FRONT: 0, LEFT: math.pi / 2, BACK: math.pi, RIGHT: -math.pi / 2}[side])
    return o


def sheet_of(c, m="paper", w=0.21, d=0.29, turn=0.0, lines=True):
    box(c, (w, d, 0.004), m, bevel=0, rot=(0, 0, turn))
    if lines:
        for k in range(4):
            y = (0.09 - k * 0.05) * d / 0.29
            box((c[0] - math.sin(turn) * y, c[1] + math.cos(turn) * y, c[2] + 0.0025), (w * (0.7 if k % 2 else 0.55), 0.01, 0.001), "dark", bevel=0,
                rot=(0, 0, turn))


def pile(x, y, z, n, m="paper"):
    for k in range(n):
        a = 0.35 * math.sin(k * 2.4)
        box((x + 0.012 * math.sin(k * 5.1), y + 0.012 * math.cos(k * 3.7), z + 0.012 * (k + 0.5)), (0.21, 0.29, 0.011), m, bevel=0, rot=(0, 0, a * 0.3))
    sheet_of((x, y, z + 0.012 * n + 0.002), m)


def in_tray():
    """Applications pour in through a pipe in the wall and pile up faster than anybody reads."""
    box((0, 0.02, 0.36), (0.76, 0.72, 0.72), "wood", bevel=0.015)
    box((0, 0.02, 0.735), (0.82, 0.78, 0.03), "dark", bevel=0.008)
    mouth(FRONT, "out", 0.34)
    for x in (-0.19, 0.19):
        box((x, -0.345, 0.49), (0.34, 0.012, 0.3), "wood", bevel=0.006)
        cyl((x, -0.362, 0.49), 0.018, 0.02, "brass", axis="Y", seg=10, bevel=0)
    # a wire basket that gave up
    for x in (-0.26, 0.26):
        for z in (0.78, 0.86):
            limb((x, -0.26, z), (x, 0.22, z), 0.006, "steel", seg=6, joint=False)
    for y in (-0.26, 0.22):
        for z in (0.78, 0.86):
            limb((-0.26, y, z), (0.26, y, z), 0.006, "steel", seg=6, joint=False)
    pile(-0.12, -0.04, 0.75, 15)
    pile(0.13, 0.02, 0.75, 9)
    with part("move_sheet", (0.13, 0.02, 0.88)):
        sheet_of((0.13, 0.0, 0.88), turn=0.12)
    # the sign stands behind, over the paper
    for x in (-0.3, 0.3):
        cyl((x, 0.33, 0.95), 0.012, 0.42, "steel", seg=8, bevel=0)
    box((0, 0.33, 1.13), (0.72, 0.03, 0.24), "teal", bevel=0.01)
    text("IN", (0, 0.312, 1.13), 0.2, "white")
    wall_text("IN", (0, 0.348, 1.13), 0.2, "white", BACK)


CARDS = ("sticky", "paper", "jacket_blue", "case_green", "sticky", "case_red", "paper", "sticky")


def card_wall():
    """Every job in town, pinned to a board. It never runs out."""
    box((0, 0.2, 0.3), (0.92, 0.42, 0.6), "wood", bevel=0.015)
    mouth(FRONT, "out", 0.01)
    box((0, 0.36, 1.12), (0.94, 0.05, 1.06), "wood", bevel=0.01)
    box((0, 0.33, 1.12), (0.88, 0.012, 1.0), "cardboard", bevel=0)
    n = 0
    for row in range(5):
        for col in range(4):
            x, z = -0.315 + col * 0.21, 1.4 - row * 0.155
            m = CARDS[(row * 3 + col) % len(CARDS)]
            tilt = 0.09 * math.sin(n * 2.9)
            loose = row == 2
            if loose:
                with part(f"move_note_{col}", (x, 0.318, z)):
                    box((x, 0.318, z), (0.17, 0.006, 0.115), m, bevel=0, rot=(0, tilt, 0))
            else:
                box((x, 0.318, z), (0.17, 0.006, 0.115), m, bevel=0, rot=(0, tilt, 0))
            sphere((x, 0.312, z + 0.045), 0.009, "tape_red", seg=6)
            n += 1
    text("JOBS", (0, 0.316, 1.555), 0.11, "black")
    # the drawer they are dealt from
    box((0, 0.1, 0.62), (0.5, 0.26, 0.05), "dark", bevel=0.008)
    for k in range(9):
        box((0, 0.0 + k * 0.024, 0.67), (0.17, 0.006, 0.1), CARDS[k % len(CARDS)], bevel=0, rot=(-0.25, 0, 0))


def out_tray():
    """A counter with a bell on it: whoever gets here has a job. Read from the room, at its back."""
    box((0, -0.05, 0.42), (0.8, 0.66, 0.84), "teal", bevel=0.02)
    box((0, -0.05, 0.86), (0.88, 0.74, 0.04), "wood", bevel=0.01)
    mouth(BACK, "in", 0.28)
    wall_text("OUT", (0, 0.284, 0.56), 0.24, "white", BACK)
    box((-0.2, -0.05, 0.9), (0.3, 0.38, 0.03), "steel", bevel=0.006)
    pile(-0.2, -0.05, 0.915, 6)
    flat_text("HIRED", (-0.2, -0.05, 1.0), 0.07, "case_green", math.pi - 0.3)
    cyl((0.2, 0.08, 0.89), 0.085, 0.02, "dark", seg=20, bevel=0)
    with part("move_bell", (0.2, 0.08, 0.9)):
        sphere((0.2, 0.08, 0.905), 0.075, "brass", scale=(1, 1, 0.75), seg=16)
        cyl((0.2, 0.08, 0.968), 0.012, 0.03, "steel", seg=8, bevel=0)
    cyl((0.2, -0.2, 0.94), 0.035, 0.12, "dark", seg=12, bevel=0)
    with part("move_beacon", (0.2, -0.2, 1.05)):
        sphere((0.2, -0.2, 1.05), 0.06, "glow_green", seg=12)


def power_strip():
    """Four sockets for a whole room, from a hole in the wall."""
    box((0, 0, 0.05), (0.34, 0.78, 0.1), "white", bevel=0.02)
    for k in range(4):
        y = -0.24 + k * 0.17
        cyl((0, y, 0.103), 0.06, 0.012, "dark", seg=20, bevel=0)
        for s in (-0.022, 0.022):
            cyl((0, y + s, 0.11), 0.01, 0.006, "steel", seg=8, bevel=0)
        with part(f"move_led_{k}", (-0.12, y, 0.104)):
            box((-0.12, y, 0.104), (0.03, 0.05, 0.01), "glow_amber", bevel=0)
    # the plug that is never far enough in
    box((0, -0.24, 0.15), (0.07, 0.07, 0.08), "black", bevel=0.01)
    cable((0, -0.24, 0.19), (0.4, -0.3, 0.06), sag=-0.02, r=0.012)
    box((0, 0.345, 0.108), (0.1, 0.05, 0.02), "case_red", bevel=0.006)
    cable((0.1, 0.37, 0.05), (0.45, 0.38, 0.2), sag=0.04, r=0.014)
    box((0.46, 0.38, 0.24), (0.03, 0.16, 0.16), "white", bevel=0.01)
    box((-0.19, 0, 0.05), (0.03, 0.3, 0.07), "yellow", bevel=0.006)


def router():
    """The shop's internet, on a crate. The password is on a note, where everybody can see it."""
    box((0.05, 0, 0.17), (0.5, 0.6, 0.34), "cardboard", bevel=0.01)
    box((0.05, 0, 0.342), (0.12, 0.6, 0.004), "sticky", bevel=0)
    box((0.05, 0, 0.385), (0.3, 0.42, 0.07), "dark", bevel=0.02)
    for k, y in enumerate((-0.17, 0, 0.17)):
        limb((0.17, y, 0.4), (0.2 + 0.02 * k, y * 1.25, 0.76), 0.011, "black", seg=8)
    for k in range(5):
        with part(f"move_led_{k}", (-0.1, -0.14 + k * 0.07, 0.39)):
            box((-0.102, -0.14 + k * 0.07, 0.39), (0.006, 0.035, 0.018), "glow_cyan" if k else "glow_green", bevel=0)
    box((-0.202, -0.12, 0.2), (0.004, 0.2, 0.16), "sticky", bevel=0, rot=(0.06, 0, 0))
    wall_text("password1", (-0.206, -0.12, 0.2), 0.038, "black", RIGHT)
    box((-0.215, 0.18, 0.09), (0.05, 0.16, 0.12), "teal", bevel=0.008)


def matching_desk():
    """An application on one side, a job card on the other, and a press that asks no questions."""
    box((0, 0, 0.3), (0.8, 0.8, 0.6), "wood", bevel=0.015)
    box((0, 0, 0.62), (0.86, 0.86, 0.04), "dark", bevel=0.008)
    mouth(FRONT, "out", 0.4)
    mouth(BACK, "in", 0.4)
    mouth(RIGHT, "in", 0.4)
    socket()
    # what goes in, laid out where it comes from
    pile(0.02, 0.24, 0.64, 3)
    box((-0.28, 0.0, 0.65), (0.17, 0.12, 0.02), "sticky", bevel=0)
    # the press
    box((0, -0.06, 0.65), (0.34, 0.34, 0.02), "steel", bevel=0.005)
    sheet_of((0, -0.06, 0.664))
    box((0.03, -0.1, 0.668), (0.12, 0.085, 0.004), "sticky", bevel=0)
    for x in (-0.21, 0.21):
        cyl((x, -0.06, 0.86), 0.022, 0.44, "steel", seg=12, bevel=0)
    box((0, -0.06, 1.09), (0.54, 0.2, 0.09), "case_green", bevel=0.02)
    wall_text("MATCH", (0, -0.164, 1.09), 0.085, "white", FRONT)
    wall_text("MATCH", (0, 0.044, 1.09), 0.085, "white", BACK)
    with part("move_stamp", (0, -0.06, 0.95)):
        cyl((0, -0.06, 0.98), 0.03, 0.2, "steel", seg=12, bevel=0)
        box((0, -0.06, 0.87), (0.36, 0.26, 0.05), "dark", bevel=0.01)
        sphere((0, -0.06, 0.845), 0.05, "case_red", scale=(1, 0.8, 0.35), seg=12)
    # the cup of the son who did this by hand
    cyl((0.32, -0.3, 0.69), 0.035, 0.09, "white", seg=14, bevel=0)
    cyl((0.32, -0.3, 0.73), 0.03, 0.006, "coffee", seg=14, bevel=0)


def screening_bot():
    """A machine that reads CVs with great confidence. The red hand is for people it wonders about."""
    box((0, 0.04, 0.27), (0.8, 0.72, 0.54), "white", bevel=0.05)
    box((0, 0.04, 0.55), (0.7, 0.62, 0.03), "dark", bevel=0.01)
    mouth(FRONT, "out", 0.32)
    mouth(BACK, "in", 0.4)
    mouth(RIGHT, "reject", 0.4)
    socket(("yellow", "teal"))
    # the reading table, with a light that runs over the page
    box((0, -0.18, 0.575), (0.3, 0.3, 0.02), "steel", bevel=0.004)
    sheet_of((0, -0.18, 0.588))
    with part("move_scan", (0, -0.31, 0.6)):
        box((0, -0.31, 0.602), (0.28, 0.015, 0.012), "glow_cyan", bevel=0)
    with part("move_body", (0, 0.14, 0.56)):
        box((0, 0.14, 0.72), (0.34, 0.2, 0.3), "white", bevel=0.05)
        box((0, 0.036, 0.73), (0.2, 0.012, 0.13), "black", bevel=0.004)
        with part("move_beacon", (0, 0.03, 0.73)):
            for k in range(3):
                box((0, 0.028, 0.765 - k * 0.032), (0.14 - 0.03 * k, 0.006, 0.014), "glow_cyan", bevel=0)
        with part("move_head", (0, 0.13, 0.89)):
            cyl((0, 0.13, 0.9), 0.04, 0.08, "dark", seg=12, bevel=0)
            box((0, 0.11, 1.05), (0.36, 0.26, 0.24), "white", bevel=0.06)
            box((0, -0.022, 1.05), (0.3, 0.012, 0.15), "black", bevel=0.005)
            with part("move_eyes", (0, -0.03, 1.06)):
                for x in (-0.075, 0.075):
                    cyl((x, -0.03, 1.06), 0.038, 0.008, "glow_cyan", axis="Y", seg=16, bevel=0)
            # reading glasses, for the look of it
            for x in (-0.075, 0.075):
                torus((x, -0.04, 1.06), 0.062, 0.008, "brass", axis="Y", seg=20, sides=6)
            limb((-0.015, -0.04, 1.06), (0.015, -0.04, 1.06), 0.006, "brass", seg=6, joint=False)
        # thumbs: green for its left hand, red for its right
        for x, m in ((0.27, "case_green"), (-0.27, "case_red")):
            limb((x * 0.65, 0.12, 0.8), (x * 1.1, 0.02, 0.74), 0.026, "dark", seg=10)
            box((x * 1.1, -0.03, 0.76), (0.075, 0.09, 0.07), m, bevel=0.015)
            limb((x * 1.1, -0.03, 0.78), (x * 1.1, -0.03, 0.85 if x > 0 else 0.67), 0.018, m, seg=8)


def reference_phone():
    """A telephone as big as the patience it takes. Somebody at their last job picks up, or nobody has heard of them."""
    box((0, 0, 0.27), (0.76, 0.76, 0.54), "wood", bevel=0.02)
    box((0, 0, 0.555), (0.84, 0.84, 0.03), "leather", bevel=0.01)
    mouth(FRONT, "out", 0.38)
    mouth(BACK, "in", 0.38)
    mouth(RIGHT, "reject", 0.38)
    socket(d=0.38)
    # the telephone
    box((0.02, 0.06, 0.62), (0.5, 0.42, 0.1), "case_red", bevel=0.04)
    box((0.02, 0.1, 0.7), (0.36, 0.28, 0.12), "case_red", bevel=0.04)
    with part("move_dial", (0.02, -0.055, 0.715)):
        cyl((0.02, -0.055, 0.715), 0.105, 0.02, "white", axis="Y", seg=24, bevel=0)
        for k in range(10):
            a = 0.5 + k * 0.52
            cyl((0.02 + 0.075 * math.cos(a), -0.068, 0.715 + 0.075 * math.sin(a)), 0.014, 0.006, "black", axis="Y", seg=8, bevel=0)
        cyl((0.02, -0.068, 0.715), 0.035, 0.008, "brass", axis="Y", seg=16, bevel=0)
    for x in (-0.1, 0.14):
        box((x, 0.12, 0.79), (0.05, 0.12, 0.07), "case_red", bevel=0.012)
    with part("move_receiver", (0.02, 0.12, 0.86)):
        limb((-0.2, 0.12, 0.9), (0.24, 0.12, 0.9), 0.036, "case_red", seg=12)
        for x in (-0.22, 0.26):
            cyl((x, 0.12, 0.865), 0.068, 0.07, "case_red", seg=18)
            cyl((x, 0.12, 0.828), 0.05, 0.006, "black", seg=16, bevel=0)
    # who is being asked about
    sheet_of((-0.26, -0.26, 0.574), turn=0.15)
    with part("move_led_0", (0.3, -0.27, 0.6)):
        cyl((0.3, -0.27, 0.59), 0.035, 0.04, "glow_amber", seg=14, bevel=0)
    wall_text("REFERENCES", (0, -0.386, 0.4), 0.09, "brass", FRONT)
    wall_text("REFERENCES", (0, 0.386, 0.4), 0.09, "brass", BACK)


def shredder():
    """It asks nobody."""
    box((0, 0, 0.27), (0.62, 0.62, 0.54), "dark", bevel=0.03)
    for side in (FRONT, BACK, RIGHT, LEFT):
        mouth(side, "in", 0.31)
    box((0, 0, 0.56), (0.68, 0.68, 0.06), "black", bevel=0.02)
    box((0, 0, 0.592), (0.42, 0.09, 0.006), "steel", bevel=0)
    for k in range(9):
        box((-0.18 + k * 0.045, 0, 0.597), (0.012, 0.08, 0.006), "black", bevel=0)
    with part("move_sheet", (0, 0, 0.6)):
        box((0, 0, 0.7), (0.21, 0.004, 0.2), "paper", bevel=0, rot=(0.12, 0, 0))
    flat_text("NO QUESTIONS", (0, -0.2, 0.592), 0.06, "white")
    flat_text("NO QUESTIONS", (0, 0.2, 0.592), 0.06, "white", math.pi)
    # what is left of people
    for k in range(26):
        a, r = k * 2.4, 0.34 + 0.09 * ((k * 7) % 5) / 5
        x, y = r * math.cos(a), r * math.sin(a)
        if min(abs(x), abs(y)) < 0.2 and max(abs(x), abs(y)) > 0.3:
            continue
        box((x, y, 0.008 + 0.004 * (k % 3)), (0.012, 0.13, 0.004), "paper", bevel=0, rot=(0, 0, a * 1.7))


def tray(colour, name, ins, outs):
    """The low box of a sorting or a joining tray: belts run into its sides."""
    box((0, 0, 0.13), (0.72, 0.72, 0.26), colour, bevel=0.02)
    box((0, 0, 0.27), (0.76, 0.76, 0.03), "dark", bevel=0.008)
    for side in ins:
        mouth(side, "in", 0.36)
    for side in outs:
        mouth(side, "out", 0.36)
    flat_text(name, (0, -0.31, 0.286), 0.075, "white")
    flat_text(name, (0, 0.31, 0.286), 0.075, "white", math.pi)


def arrow(x, y, angle, m, z=0.29, size=1.0):
    """An arrow lying at (x, y), pointing at `angle` (0 is the front)."""
    c, s = math.sin(angle), -math.cos(angle)
    box((x - c * 0.025 * size, y - s * 0.025 * size, z), (0.035 * size, 0.1 * size, 0.008), m, bevel=0, rot=(0, 0, angle))
    tip = (x + c * 0.05 * size, y + s * 0.05 * size)
    for t in (-0.75, 0.75):  # its two barbs go back from the tip
        back = (-math.sin(angle + t) * 0.04 * size, math.cos(angle + t) * 0.04 * size)
        box((tip[0] + back[0], tip[1] + back[1], z), (0.03 * size, 0.09 * size, 0.008), m, bevel=0, rot=(0, 0, angle + t))


def lights(sides):
    for k, (dx, dy) in enumerate(sides):
        with part(f"move_led_{k}", (dx * 0.3, dy * 0.22, 0.29)):
            cyl((dx * 0.3, dy * 0.22, 0.295), 0.028, 0.02, "glow_green", seg=14, bevel=0)


def sorting_tray():
    tray("jacket_blue", "SORT", [BACK], [FRONT, LEFT, RIGHT])
    lights([FRONT, LEFT, RIGHT])
    cyl((0, 0, 0.3), 0.13, 0.03, "steel", seg=24, bevel=0.005)
    with part("move_pointer", (0, 0, 0.32)):
        arrow(0, 0, 0, "case_green", z=0.322, size=1.7)


def joining_tray():
    tray("teal", "JOIN", [BACK, LEFT, RIGHT], [FRONT])
    lights([BACK, LEFT, RIGHT])
    for s in (-1, 1):  # two rollers that pull the paper in
        with part("move_roller_a" if s < 0 else "move_roller_b", (0, s * 0.07, 0.33)):
            cyl((0, s * 0.07, 0.33), 0.05, 0.3, "rubber", axis="X", seg=16, bevel=0)
            for k in range(3):
                a = k * math.tau / 3
                box((0, s * 0.07 + 0.05 * math.cos(a), 0.33 + 0.05 * math.sin(a)), (0.28, 0.008, 0.008), "steel", bevel=0)
    for x in (-0.17, 0.17):
        box((x, 0, 0.33), (0.03, 0.26, 0.09), "steel", bevel=0.006)


# ---------------------------------------------------------------- the papers, four times their size

def photo(x, y, z, k=1.0):
    """A face on a page."""
    box((x, y, z), (0.24 * k, 0.3 * k, 0.008), "jacket_blue", bevel=0)
    cyl((x, y + 0.03 * k, z + 0.006), 0.06 * k, 0.006, "cardboard", seg=14, bevel=0)
    box((x, y - 0.1 * k, z + 0.006), (0.17 * k, 0.09 * k, 0.006), "dark", bevel=0)


def page():
    box((0, 0, 0.02), (0.84, 1.16, 0.04), "paper", bevel=0)
    photo(-0.24, 0.34, 0.043)
    box((0.14, 0.42, 0.042), (0.42, 0.075, 0.006), "black", bevel=0)
    box((0.08, 0.3, 0.042), (0.3, 0.04, 0.006), "dark", bevel=0)
    for k, w in enumerate((0.7, 0.62, 0.68, 0.4)):
        box((-0.35 + w / 2, 0.08 - k * 0.1, 0.042), (w, 0.035, 0.006), "tarp", bevel=0)


def stamp(word, m, y=-0.38, size=0.2):
    """What a check made of them, across the page."""
    w = 0.62 * size * len(word) + 0.1
    box((0, y, 0.048), (min(0.8, w), size * 1.35, 0.008), m, bevel=0, rot=(0, 0, 0.12))
    flat_text(word, (0, y, 0.056), size, "white", 0.12)


def item_application():
    """An application. Honest ones and fabricated ones look the same: that is the trouble."""
    page()


def item_application_doubted():
    page()
    stamp("DOUBTED", "case_red", size=0.16)


def item_application_cleared():
    page()
    stamp("REAL", "case_green")


def item_job_card():
    """A job, on a card."""
    box((0, 0, 0.02), (0.76, 0.52, 0.04), "sticky", bevel=0)
    flat_text("JOB", (0, 0.12, 0.044), 0.19, "black")
    for k, w in enumerate((0.6, 0.4)):
        box((-0.31 + w / 2, -0.06 - k * 0.1, 0.042), (w, 0.035, 0.006), "dark", bevel=0)


def item_placement():
    """A person with a job: the card is clipped to them."""
    page()
    box((0.12, -0.3, 0.06), (0.56, 0.4, 0.03), "sticky", bevel=0, rot=(0, 0, -0.1))
    flat_text("HIRED", (0.12, -0.3, 0.08), 0.14, "black", -0.1)
    box((0.12, 0.6 - 0.05, 0.06), (0.2, 0.06, 0.06), "steel", bevel=0.01)


# ---------------------------------------------------------------- the meter on the wall

PEOPLE_ON_METER = 20
RATE_ON_METER = 10


def job_meter():
    """What the owner looks at: placements a minute against what was asked, and the last people placed, green for
    real and red for nobody. The client lights it (`crates/client/src/shop.rs`). 3.6 x 1.7 m, hangs at z = 0."""
    box((0, 0, 0.85), (3.6, 0.08, 1.7), "wood", bevel=0.02)
    f = -0.045
    box((0, f, 0.85), (3.48, 0.01, 1.58), "black", bevel=0)
    wall_text("PLACED A MINUTE", (0, f - 0.004, 1.52), 0.14, "paper", FRONT)
    for k in range(RATE_ON_METER):
        x = -1.53 + k * 0.34
        box((x, f - 0.006, 1.2), (0.3, 0.006, 0.26), "dark", bevel=0)
        with part(f"move_bars_{k}", (x, f - 0.012, 1.2)):
            box((x, f - 0.012, 1.2), (0.27, 0.006, 0.23), "glow_amber", bevel=0)
        with part(f"move_enough_{k}", (x, f - 0.012, 1.2)):
            box((x, f - 0.012, 1.2), (0.27, 0.006, 0.23), "glow_green", bevel=0)
    # as many as were asked for: the mark stands before the first bar and is moved along
    with part("move_mark", (-1.7, f - 0.016, 1.2)):
        box((-1.7, f - 0.016, 1.2), (0.03, 0.01, 0.4), "glow_white", bevel=0)
    wall_text("THE LAST PEOPLE PLACED", (0, f - 0.004, 0.86), 0.12, "paper", FRONT)
    for k in range(PEOPLE_ON_METER):
        x = -1.615 + k * 0.17
        for name, m in (("real", "glow_green"), ("nobody", "glow_red")):
            with part(f"move_{name}_{k}", (x, f - 0.01, 0.55)):
                cyl((x, f - 0.01, 0.65), 0.036, 0.006, m, axis="Y", seg=14, bevel=0)
                box((x, f - 0.01, 0.53), (0.1, 0.006, 0.13), m, bevel=0)
        box((x, f - 0.004, 0.53), (0.1, 0.004, 0.13), "dark", bevel=0)
        cyl((x, f - 0.004, 0.65), 0.036, 0.004, "dark", axis="Y", seg=14, bevel=0)
    for x, m, words in ((-1.1, "glow_green", "A REAL PERSON"), (0.35, "glow_red", "NOBODY: FABRICATED")):
        box((x, f - 0.008, 0.24), (0.1, 0.006, 0.1), m, bevel=0)
        o = wall_text(words, (x + 0.12, f - 0.004, 0.24), 0.1, "paper", FRONT)
        o.data.align_x = "LEFT"


MODELS = {
    "in_tray": in_tray,
    "card_wall": card_wall,
    "out_tray": out_tray,
    "power_strip": power_strip,
    "router": router,
    "matching_desk": matching_desk,
    "screening_bot": screening_bot,
    "reference_phone": reference_phone,
    "shredder": shredder,
    "sorting_tray": sorting_tray,
    "joining_tray": joining_tray,
    "item_application": item_application,
    "item_application_doubted": item_application_doubted,
    "item_application_cleared": item_application_cleared,
    "item_job_card": item_job_card,
    "item_placement": item_placement,
    "job_meter": job_meter,
}
