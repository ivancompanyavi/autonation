"""The company's lobby: a glass pavilion by the road in from the west gate, open to whoever walks by.

What hangs on its back wall and changes with the company (the clients' logos, the figures) is a model of its own,
`../lobby_board.py`. The roof is another, so that the view from above looks into it.
"""
import math

from shapes import box, cyl, limb, sphere

from . import kit

WIDE, DEEP, HIGH = 14.0, 9.0, 3.6
DOOR = 2.6  # how wide it stands open in the middle of the front
W = WIDE / 2

FLAT = {"lobby_carpet": ((0.10, 0.22, 0.24), 0.0, 0.9)}


def glazing(x0, x1, y, panes):
    """Panes of glass from floor to roof between dark posts, along X."""
    step = (x1 - x0) / panes
    for k in range(panes + 1):
        box((x0 + k * step, y, HIGH / 2), (0.08, 0.14, HIGH), "dark", bevel=0.006)
    for z in (0.06, HIGH - 0.06):
        box(((x0 + x1) / 2, y, z), (x1 - x0, 0.12, 0.12), "dark", bevel=0.006)
    box(((x0 + x1) / 2, y, HIGH / 2), (x1 - x0, 0.02, HIGH - 0.24), "glass", bevel=0)


def side(x):
    """The same along Y."""
    panes = 4
    step = DEEP / panes
    for k in range(panes + 1):
        box((x, k * step, HIGH / 2), (0.14, 0.08, HIGH), "dark", bevel=0.006)
    for z in (0.06, HIGH - 0.06):
        box((x, DEEP / 2, z), (0.12, DEEP, 0.12), "dark", bevel=0.006)
    box((x, DEEP / 2, HIGH / 2), (0.02, DEEP, HIGH - 0.24), "glass", bevel=0)


def reception(x, y):
    """The desk, with a bell and nobody behind it."""
    box((x, y, 0.53), (2.8, 0.7, 1.06), "wood", bevel=0.02)
    box((x, y - 0.02, 1.085), (3.0, 0.86, 0.05), "marble", bevel=0.01)
    box((x, y - 0.355, 0.1), (2.7, 0.012, 0.06), "glow_lamp", bevel=0)
    kit.letters("AUTONATION", (x, y - 0.362, 0.66), 0.3, "brass", "plain", deep=0.012, wide=2.3)
    # the bell
    cyl((x + 0.75, y - 0.18, 1.12), 0.075, 0.02, "dark", seg=16, bevel=0)
    sphere((x + 0.75, y - 0.18, 1.13), 0.062, "brass", scale=(1, 1, 0.75), seg=14)
    cyl((x + 0.75, y - 0.18, 1.185), 0.01, 0.03, "brass", seg=8, bevel=0)
    # what the bell is for
    with kit.placed(x + 1.12, y - 0.14, 1.11, 0.18):
        box((0, 0, 0.12), (0.42, 0.02, 0.24), "black", bevel=0.004)
        kit.letters("RING FOR\nA HUMAN", (0, -0.013, 0.12), 0.075, "white", "type", deep=0.001)
    # and the screen that answers instead
    cyl((x - 0.8, y, 1.12), 0.12, 0.02, "dark", seg=16, bevel=0)
    limb((x - 0.8, y, 1.12), (x - 0.8, y, 1.34), 0.018, "dark", seg=8, joint=False)
    box((x - 0.8, y - 0.02, 1.5), (0.62, 0.035, 0.38), "black", bevel=0.008)
    box((x - 0.8, y - 0.041, 1.5), (0.57, 0.006, 0.33), "screen_cyan", bevel=0)
    kit.letters("Hi! You are number 1\nin the queue of 1.", (x - 0.8, y - 0.047, 1.5), 0.05, "glow_cyan", "type", deep=0.001)
    kit.solid(x - 1.5, x + 1.5, y - 0.45, y + 0.36, 1.4)


def sofa(x, y, turn):
    """Two seats, its back towards +Y before it is turned."""
    with kit.placed(x, y, 0, turn):
        box((0, 0, 0.24), (1.9, 0.82, 0.24), "tarp", bevel=0.04)
        box((0, 0.36, 0.56), (1.9, 0.2, 0.56), "tarp", bevel=0.05)
        for s in (-1, 1):
            box((s * 0.88, 0, 0.42), (0.2, 0.84, 0.36), "tarp", bevel=0.05)
            box((s * 0.4, -0.06, 0.42), (0.76, 0.66, 0.16), "lobby_carpet", bevel=0.04)
            for q in (-0.32, 0.32):
                cyl((s * 0.84, q, 0.06), 0.022, 0.12, "steel", seg=8, bevel=0)


def lobby():
    # the floor: slabs, and a carpet from the door to the wall of clients
    box((0, DEEP / 2, 0.0), (WIDE + 0.3, DEEP + 0.3, 0.02), "checker", bevel=0)
    box((0, DEEP / 2 - 0.4, 0.014), (2.4, DEEP - 1.6, 0.012), "lobby_carpet", bevel=0)
    # the front, open in the middle, and the sides
    glazing(-W, -DOOR / 2, 0, 4)
    glazing(DOOR / 2, W, 0, 4)
    box((0, 0, HIGH - 0.45), (DOOR, 0.1, 0.1), "dark", bevel=0.006)
    box((0, 0, HIGH - 0.22), (DOOR, 0.02, 0.4), "glass", bevel=0)
    kit.solid(-W, -DOOR / 2, -0.07, 0.07, HIGH)
    kit.solid(DOOR / 2, W, -0.07, 0.07, HIGH)
    for s in (-1, 1):
        side(s * W)
        kit.solid(s * W - 0.07, s * W + 0.07, 0, DEEP, HIGH)
    # the back wall
    box((0, DEEP + 0.1, HIGH / 2), (WIDE + 0.14, 0.2, HIGH), "plaster", bevel=0)
    box((0, DEEP - 0.01, 0.08), (WIDE - 0.2, 0.02, 0.14), "dark", bevel=0)
    box((0, DEEP + 0.21, HIGH / 2), (WIDE + 0.14, 0.03, HIGH), "planks", bevel=0)
    kit.solid(-W, W, DEEP - 0.02, DEEP + 0.22, HIGH)
    # who receives
    reception(-4.2, 2.6)
    sofa(5.6, 2.0, -math.pi / 2)
    kit.solid(5.15, 6.05, 1.0, 3.0, 0.8)
    kit.cafe_table(4.3, 2.0, "marble", "dark", 0.36)
    kit.solid(4.0, 4.6, 1.7, 2.3, 0.75)
    box((4.25, 1.95, 0.756), (0.21, 0.29, 0.008), "paper", bevel=0, rot=(0, 0, 0.3))
    for x, y in ((6.4, 0.6), (6.4, 3.5), (-6.4, 0.6)):
        kit.potted_plant(x, y, 1.5, "dark")
        kit.solid(x - 0.2, x + 0.2, y - 0.2, y + 0.2, 1.2)
    # rope before the wall: one looks, one doesn't touch
    posts = [-5.6, -3.6, -1.6, 1.6, 3.6, 5.6]
    for x in posts:
        cyl((x, 7.4, 0.02), 0.15, 0.03, "brass", seg=16, bevel=0)
        cyl((x, 7.4, 0.47), 0.02, 0.9, "brass", seg=8, bevel=0)
        sphere((x, 7.4, 0.94), 0.035, "brass", seg=8)
    for a, b in ((0, 1), (1, 2), (3, 4), (4, 5)):
        x0, x1 = posts[a], posts[b]
        n = 6
        at = [(x0 + (x1 - x0) * k / n, 7.4, 0.86 - 0.22 * math.sin(math.pi * k / n)) for k in range(n + 1)]
        for p, q in zip(at, at[1:]):
            limb(p, q, 0.018, "tape_red", seg=6, joint=False)
    kit.solid(posts[0], posts[2], 7.34, 7.46, 0.95)
    kit.solid(posts[3], posts[5], 7.34, 7.46, 0.95)


def roof():
    """A flat roof that reaches over the front, slats and strips of light under it, the name on its edge."""
    z = HIGH
    box((0, DEEP / 2 - 0.5, z + 0.2), (WIDE + 1.2, DEEP + 2.0, 0.28), "white", bevel=0.02)
    box((0, DEEP / 2 - 0.5, z + 0.36), (WIDE + 0.9, DEEP + 1.7, 0.04), "gravel", bevel=0)
    for k in range(29):
        box((-W + 0.25 + k * 0.4821, DEEP / 2 - 0.4, z + 0.035), (0.1, DEEP + 1.2, 0.05), "wood", bevel=0)
    for x in (-4.6, 0.0, 4.6):
        box((x, DEEP / 2, z - 0.02), (0.12, DEEP - 1.2, 0.05), "dark", bevel=0)
        box((x, DEEP / 2, z - 0.05), (0.08, DEEP - 1.3, 0.012), "glow_lamp", bevel=0)
    y = -1.5
    kit.letters("LOBBY", (0, y + 0.1, z + 0.74), 0.9, "dark", "plain", deep=0.05)
    box((0, y + 0.1, z + 0.4), (2.9, 0.06, 0.06), "dark", bevel=0)
    kit.letters("please look successful", (W - 0.2, y - 0.012, z + 0.2), 0.16, "dark", "type", deep=0.004, align="RIGHT")
    for s in (-1, 1):
        cyl((s * (W + 0.3), -1.2, z / 2 + 0.03), 0.06, z + 0.06, "dark", seg=12, bevel=0)
    kit.solid(-W - 0.38, -W - 0.22, -1.28, -1.12, HIGH)
    kit.solid(W + 0.22, W + 0.38, -1.28, -1.12, HIGH)


MODELS = {
    "campus_lobby": ("glass pavilion, 14 x 9 m, open in front, with a reception desk nobody sits at", lobby),
    "campus_lobby_roof": ("the pavilion's flat roof with timber slats and strips of light", roof),
}
