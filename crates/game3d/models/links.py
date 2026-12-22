"""The link buildings: what carries belts, power and compute to another floor or building of the campus.

One cell each (4 m). A belt comes in at the back (+Y) and goes out at the front (-Y), as in the junctions.
The two ends of a link share a model where they do the same thing, so a pair is recognised at a glance.
"""
import math

from shapes import box, cyl, flange, gauge, hazard_edge, limb, part, text, torus

# the paint, jacket and light of a line building, as on the lines themselves
KIND = {"power": ("yellow", "jacket_yellow", "glow_amber", "PWR"), "compute": ("teal", "jacket_blue", "glow_cyan", "NET")}


def signs(name, z, m="paper", d=1.97, size=0.24):
    """The name on all four sides."""
    for k in range(4):
        a = k * math.pi / 2
        o = text(name, (d * math.sin(a), -d * math.cos(a), z), size, m)
        o.rotation_euler = (math.pi / 2, 0, a)


def strips(y, z=1.15, h=1.7, w=1.7):
    """A strip curtain over a belt's way in or out."""
    n = 6
    for k in range(n):
        box((-w / 2 + (k + 0.5) * w / n, y + 0.02 * (k % 2), z), (w / n - 0.01, 0.02, h), "tarp", bevel=0)


def shaft(name, colour):
    """The foot of a belt lift: a caged shaft with trays going round on two chains."""
    box((0, 0, 0.06), (3.96, 3.96, 0.12), "dark", bevel=0.02)
    # a roller table from the back to the front, at belt height
    for k in range(13):
        y = -1.8 + k * 0.3
        if abs(y) > 0.85:
            cyl((0, y, 0.2), 0.07, 1.5, "steel", axis="X", seg=12, bevel=0)
    for x in (-0.82, 0.82):
        box((x, 0, 0.24), (0.1, 3.8, 0.24), "dark", bevel=0.02)
    # posts, beams and the mesh of the cage
    for x in (-1.25, 1.25):
        for y in (-1.25, 1.25):
            box((x, y, 2.45), (0.2, 0.2, 4.7), colour, bevel=0.02)
            box((x, y, 0.4), (0.3, 0.3, 0.56), "hazard", bevel=0.02)
    for z in (2.35, 4.7):
        for s in (-1, 1):
            box((0, 1.25 * s, z), (2.7, 0.16, 0.2), colour, bevel=0.02)
            box((1.25 * s, 0, z), (0.16, 2.7, 0.2), colour, bevel=0.02)
    for s in (-1, 1):
        for k in range(8):  # bars on the two closed sides, and above the openings
            box((1.25 * s, -1.05 + k * 0.3, 2.45), (0.025, 0.025, 4.5), "steel", bevel=0)
            box((-1.05 + k * 0.3, 1.25 * s, 3.52), (0.025, 0.025, 2.2), "steel", bevel=0)
        for k in range(9):
            box((1.25 * s, 0, 0.6 + k * 0.5), (0.02, 2.4, 0.02), "steel", bevel=0)
        strips(1.3 * s, z=1.3, h=1.9, w=2.2)
    # the chains and the trays they carry, one tray every 1.2 m
    for x in (-0.95, 0.95):
        box((x, 0, 2.5), (0.05, 0.12, 4.6), "black", bevel=0)
        cyl((x, 0, 4.72), 0.22, 0.1, "steel", axis="X", seg=20, bevel=0.01)
    with part("move_trays", (0, 0, 0.35)):
        for k in range(3):
            z = 0.35 + k * 1.2
            box((0, 0, z), (1.75, 1.5, 0.07), "yellow", bevel=0.02)
            for s in (-1, 1):
                box((0, 0.74 * s, z + 0.07), (1.75, 0.04, 0.12), "yellow", bevel=0)
                box((0.95 * s, 0, z), (0.16, 0.3, 0.16), "dark", bevel=0.02)
    # the head: a motor, its belt cover and the crown of the shaft
    box((0, 0, 4.92), (2.9, 2.9, 0.16), "dark", bevel=0.03)
    for (y, s) in ((0.72, 1), (-0.72, -1)):
        cyl((0.35, y, 5.2), 0.24, 0.9, "teal", axis="X", seg=24)
        for k in range(6):
            cyl((0.1 + k * 0.1, y, 5.2), 0.265, 0.03, "teal", axis="X", seg=24, bevel=0)
        with part(f"move_motor_{0 if s > 0 else 1}", (-0.25, y, 5.2)):
            cyl((-0.25, y, 5.2), 0.2, 0.12, "steel", axis="X", seg=20, bevel=0.01)
            box((-0.32, y, 5.2), (0.03, 0.34, 0.06), "red", bevel=0)
    for (x, y) in ((-1.3, -1.3), (1.3, -1.3), (-1.3, 1.3), (1.3, 1.3)):
        cyl((x, y, 5.04), 0.08, 0.1, "steel", seg=6, bevel=0)
    # name boards, control box, lights over the gates
    for s, turn in ((-1, 0), (1, math.pi)):
        box((0, 1.4 * s, 2.62), (1.9, 0.08, 0.42), "dark", bevel=0.02)
        o = text(name, (0, 1.45 * s, 2.62), 0.26, "paper")
        o.rotation_euler = (math.pi / 2, 0, turn)
    box((1.6, -1.55, 0.95), (0.4, 0.28, 0.6), "dark", bevel=0.03)
    limb((1.6, -1.55, 0.1), (1.6, -1.55, 0.7), 0.05, "steel", seg=8, joint=False)
    for k, m in enumerate(("glow_green", "glow_amber")):
        with part(f"move_led_{k}", (1.5 + k * 0.2, -1.7, 1.05)):
            box((1.5 + k * 0.2, -1.7, 1.05), (0.1, 0.03, 0.1), m, bevel=0)
    arrow_up(-1.42)
    arrow_up(1.42)


def arrow_up(y):
    """A double-headed arrow: this goes to another floor."""
    s = 1 if y > 0 else -1
    box((0, y, 3.35), (0.72, 0.06, 0.9), "white", bevel=0.02)
    box((0, y + 0.035 * s, 3.35), (0.1, 0.02, 0.5), "black", bevel=0)
    for d in (-1, 1):
        for e in (-1, 1):
            box((0.09 * e, y + 0.035 * s, 3.35 + 0.2 * d), (0.3, 0.02, 0.09), "black", bevel=0, rot=(0, e * d * 0.8, 0))


def belt_lift():
    """Belt lift: takes what the belt brings up or down one floor."""
    shaft("LIFT IN", "teal")


def belt_lift_exit():
    """Where a belt lift lets things out."""
    shaft("LIFT OUT", "yellow")


def portal(name, colour, glow):
    """The head of a belt bridge: a covered conveyor that goes through the wall."""
    box((0, 0, 0.06), (3.96, 3.96, 0.12), "dark", bevel=0.02)
    box((0, 0, 0.17), (1.5, 3.9, 0.12), "rubber", bevel=0.01)
    for x in (-0.82, 0.82):
        box((x, 0, 0.24), (0.1, 3.9, 0.26), "dark", bevel=0.02)
    # the tunnel: ribs, glass sides and a cladding roof
    for k in range(5):
        y = -1.8 + k * 0.9
        for x in (-1.3, 1.3):
            box((x, y, 1.45), (0.2, 0.16, 2.7), colour, bevel=0.03)
        box((0, y, 2.85), (2.8, 0.16, 0.22), colour, bevel=0.03)
    for x in (-1.3, 1.3):
        box((x, 0, 1.75), (0.05, 3.6, 1.5), "glass", bevel=0)
        box((x, 0, 0.6), (0.12, 3.8, 0.85), "cladding", bevel=0.01)
        box((x, 0, 1.04), (0.2, 3.8, 0.07), "dark", bevel=0.01)
    box((0, 0, 3.0), (3.0, 3.8, 0.12), "cladding", bevel=0.02)
    for x in (-1.5, 1.5):
        box((x, 0, 2.98), (0.12, 3.9, 0.2), colour, bevel=0.03)
    for s in (-1, 1):
        strips(1.9 * s, z=1.4, h=2.1, w=2.3)
        for x in (-1.42, 1.42):
            box((x, 1.92 * s, 1.4), (0.14, 0.08, 2.6), "hazard", bevel=0.01)
        box((0, 1.93 * s, 3.05), (2.5, 0.1, 0.46), "dark", bevel=0.02)
        o = text(name, (0, 1.99 * s, 3.05), 0.27, "paper")
        o.rotation_euler = (math.pi / 2, 0, 0 if s < 0 else math.pi)
    # the drive on its roof
    box((0, 0.2, 3.22), (1.5, 1.5, 0.34), "steel", bevel=0.04)
    for n, y in enumerate((-0.15, 0.55)):
        for x in (-0.62, 0.62):
            box((x, y, 3.5), (0.08, 0.3, 0.34), "dark", bevel=0.02)
        with part(f"move_roller_{n}", (0, y, 3.56)):
            cyl((0, y, 3.56), 0.2, 1.14, "red", axis="X", seg=20, bevel=0.01)
            for q in range(4):
                a = q * math.pi / 2
                box((0, y + 0.2 * math.cos(a), 3.56 + 0.2 * math.sin(a)), (1.1, 0.05, 0.05), "white", bevel=0)
    # which way it goes, painted on the roof in front of the drive
    for k in range(3):
        for e in (-1, 1):
            box((0.17 * e, -0.85 - k * 0.32, 3.07), (0.44, 0.1, 0.02), "line_yellow", bevel=0, rot=(0, 0, e * 0.7))
    # running lights along both sides
    for k in range(4):
        with part(f"move_led_{k}", (0, 1.35 - k * 0.9, 2.62)):
            for x in (-1.42, 1.42):
                box((x, 1.35 - k * 0.9, 2.62), (0.06, 0.3, 0.08), glow, bevel=0)


def belt_bridge():
    """Belt bridge: takes a belt through the wall and across to the next building."""
    portal("BRIDGE IN", "teal", "glow_cyan")


def belt_bridge_exit():
    """Where a belt bridge lets things out."""
    portal("BRIDGE OUT", "yellow", "glow_green")


def cabinet(kind, name):
    """The switchgear at the foot of a riser or a trunk line. Lines plug in on all sides."""
    paint, jacket, glow, _ = KIND[kind]
    box((0, 0, 0.06), (3.6, 3.6, 0.12), "dark", bevel=0.02)
    box((0, 0, 0.2), (2.7, 2.7, 0.2), "concrete", bevel=0.03)
    for k in range(4):  # a gland on every side, where a line comes in
        a = k * math.pi / 2
        c, s = math.cos(a), math.sin(a)
        box((1.6 * c, 1.6 * s, 0.2), (0.5 if abs(c) > 0.5 else 0.7, 0.5 if abs(s) > 0.5 else 0.7, 0.22), "steel", bevel=0.03)
        for d in (-0.16, 0, 0.16):
            limb((1.4 * c - d * s, 1.4 * s + d * c, 0.32), (0.75 * c - d * s, 0.75 * s + d * c, 0.62), 0.055, jacket, seg=8)
    box((0, 0, 1.25), (1.7, 1.7, 1.9), paint, bevel=0.05)
    box((0, 0, 2.23), (1.84, 1.84, 0.1), "dark", bevel=0.02)
    for x in (-0.42, 0.42):  # doors
        box((x, -0.86, 1.25), (0.78, 0.04, 1.6), paint, bevel=0.02)
        box((x - 0.3 * (1 if x > 0 else -1), -0.9, 1.2), (0.05, 0.05, 0.3), "steel", bevel=0.01)
        for k in range(4):
            box((x, -0.885, 0.62 + k * 0.08), (0.5, 0.02, 0.03), "black", bevel=0)
    for s in (-1, 1):
        for k in range(7):  # cooling fins on the sides
            box((0.93 * s, -0.6 + k * 0.2, 1.25), (0.16, 0.05, 1.4), "dark", bevel=0.01)
    signs(name, 2.0, "white" if kind == "compute" else "black", 0.88, 0.17)
    if kind == "power":
        for x in (-0.42, 0.42):
            gauge((x, -0.9, 1.72))
            with part(f"move_needle_{0 if x < 0 else 1}", (x, -0.935, 1.68)):
                box((x, -0.935, 1.72), (0.012, 0.006, 0.09), "tape_red", bevel=0)
    else:
        for r in range(3):
            with part(f"move_leds_{r}", (0, -0.89, 1.5 + r * 0.12)):
                for k in range(8):
                    box((-0.62 + k * 0.177, -0.89, 1.5 + r * 0.12), (0.09, 0.012, 0.045), "glow_green" if (k + r) % 4 else "glow_cyan", bevel=0)


def bundle(jacket, x0, y0, r, n, a, b, axis="Z"):
    """Cables in a ring, side by side, from a to b along an axis."""
    for k in range(n):
        t = k * math.tau / n
        u, v = x0 + r * math.cos(t), y0 + r * math.sin(t)
        if axis == "Z":
            cyl((u, v, (a + b) / 2), 0.09, b - a, jacket, seg=10, bevel=0)
        else:
            cyl((u, (a + b) / 2, v), 0.09, b - a, jacket, axis="Y", seg=10, bevel=0)


def riser(kind):
    """A riser: a thick bundle of cables that goes up through the floor above."""
    _, jacket, glow, _ = KIND[kind]
    cabinet(kind, "RISER")
    bundle(jacket, 0, 0, 0.3, 7, 2.25, 4.9)
    cyl((0, 0, 3.55), 0.2, 2.6, "steel", seg=16, bevel=0)
    for z in (2.45, 3.3, 4.2):
        cyl((0, 0, z), 0.5, 0.12, "dark", seg=28, bevel=0.02)
    for k in range(4):
        a = (k + 0.5) * math.pi / 2
        limb((0.75 * math.cos(a), 0.75 * math.sin(a), 2.28), (0.45 * math.cos(a), 0.45 * math.sin(a), 3.3), 0.04, "steel", seg=8, joint=False)
    cyl((0, 0, 4.86), 0.72, 0.1, "steel", seg=28, bevel=0.02)
    flange((0, 0, 4.92), 0.42)
    for k in range(3):  # a pulse that climbs the cables
        with part(f"move_ring_{k}", (0, 0, 2.85 + k * 0.7)):
            torus((0, 0, 2.85 + k * 0.7), 0.44, 0.045, glow, seg=28)


def trunk(kind):
    """A trunk line's end: the cables bend over and leave at the front, through the wall."""
    _, jacket, glow, _ = KIND[kind]
    cabinet(kind, "TRUNK")
    # up out of the roof, over in a bend, and out in a steel conduit
    cyl((0, 0.1, 2.5), 0.46, 0.5, "steel", seg=28, bevel=0.02)
    flange((0, 0.1, 2.32), 0.42)
    n = 6
    last = None
    for k in range(n + 1):
        a = k / n * math.pi / 2
        p = (0, 0.1 - 0.7 * (1 - math.cos(a)), 2.7 + 0.7 * math.sin(a))
        if last:
            limb(last, p, 0.44, "steel", seg=24)
        last = p
    cyl((0, -1.27, 3.4), 0.44, 1.36, "steel", axis="Y", seg=28, bevel=0.01)
    flange((0, -1.0, 3.4), 0.4, "Y")
    cyl((0, -1.9, 3.4), 0.6, 0.12, "dark", axis="Y", seg=28, bevel=0.02)
    bundle(jacket, 0, 3.4, 0.24, 6, -1.99, -1.8, "Y")
    for x in (-0.62, 0.62):  # it rests on a portal frame
        box((x, -1.45, 1.75), (0.12, 0.12, 3.3), "dark", bevel=0.02)
    box((0, -1.45, 2.86), (1.5, 0.16, 0.14), "dark", bevel=0.02)
    for k in range(3):
        y = -0.72 - k * 0.38
        with part(f"move_ring_{k}", (0, y, 3.4)):
            torus((0, y, 3.4), 0.46, 0.04, glow, axis="Y", seg=28)
    hazard_edge(3.6, -1.62)


MODELS = {
    "belt_lift": belt_lift,
    "belt_lift_exit": belt_lift_exit,
    "belt_bridge": belt_bridge,
    "belt_bridge_exit": belt_bridge_exit,
    "power_riser": lambda: riser("power"),
    "compute_riser": lambda: riser("compute"),
    "power_trunk": lambda: trunk("power"),
    "compute_trunk": lambda: trunk("compute"),
}
