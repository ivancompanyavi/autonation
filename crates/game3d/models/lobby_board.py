"""What hangs on the back wall of the lobby: a frame for every client, and what the company amounts to.

It says nothing by itself: `crates/client/src/lobby.rs` shows and moves its parts. Figures are of seven segments,
`move_<figure>_<digit from the left>_<segment>`; the logo of client k is `move_logo_<k>`, and hides a plate behind it.
12.8 x 2.7 m, hangs at z = 0, faces -Y.
"""
from library.kit import letters
from shapes import box, cyl, part, torus

CLIENTS = 10
WIDE, TALL = 12.8, 2.7
FACE = -0.05
# the segments of a digit: middle (share of its width and height), and whether it lies
SEGMENTS = [(0, 1, True), (1, 0.5, False), (1, -0.5, False), (0, -1, True), (-1, -0.5, False), (-1, 0.5, False), (0, 0, True)]


def digit(name, x, z, h, m):
    """One digit, h metres high, dark until it is lit."""
    w, t = h * 0.5, h * 0.11
    for k, (sx, sz, lies) in enumerate(SEGMENTS):
        c = (x + sx * w / 2, FACE - 0.008, z + sz * h / 2)
        size = (w - t * 1.1, 0.006, t) if lies else (t, 0.006, h / 2 - t * 1.1)
        box(c, size, "dark", bevel=0)
        lit = (c[0], FACE - 0.014, c[2])
        with part(f"move_{name}_{k}", lit):
            box(lit, size, m, bevel=0)


def figure(name, digits, x, z, h, m):
    """A row of digits; x is the middle of the first. Returns where the next one would be."""
    for k in range(digits):
        digit(f"{name}_{k}", x + k * h * 0.78, z, h, m)
    return x + digits * h * 0.78


def frame(k, x, z):
    """Where the logo of a client goes, 1.3 x 0.86 m."""
    box((x, FACE - 0.01, z), (1.34, 0.03, 0.9), "line_yellow", bevel=0.008)
    box((x, FACE - 0.026, z), (1.24, 0.012, 0.8), "tarp", bevel=0)
    letters("YOUR LOGO\nHERE", (x, FACE - 0.034, z), 0.15, "paper", "plain", deep=0.001)
    if k in LOGOS:
        with part(f"move_logo_{k}", (x, FACE - 0.04, z)):
            LOGOS[k](x, FACE - 0.04, z)


def hire_and_sons(x, y, z):
    box((x, y, z), (1.24, 0.012, 0.8), "paper", bevel=0)
    # two people, and the third one that nobody checked
    for i, m in enumerate(("paint_green", "paint_green", "steel")):
        px = x + (i - 1) * 0.24
        cyl((px, y - 0.009, z + 0.23), 0.06, 0.006, m, axis="Y", seg=16, bevel=0)
        box((px, y - 0.009, z + 0.09), (0.17, 0.006, 0.14), m, bevel=0)
    letters("Hire & Sons", (x, y - 0.009, z - 0.13), 0.19, "paint_green", "serif", deep=0.001, wide=1.1)
    letters("PEOPLE, MOSTLY", (x, y - 0.009, z - 0.29), 0.09, "dark", "type", deep=0.001)


# by the client's place in the list (`lobby.rs`)
LOGOS = {0: hire_and_sons}


def medals(x, z):
    """Under the shop whose job earned it."""
    for name, m in (("bronze", "leather"), ("silver", "paint_silver"), ("gold", "line_yellow")):
        with part(f"move_{name}", (x, FACE - 0.05, z)):
            cyl((x, FACE - 0.06, z), 0.13, 0.02, m, axis="Y", seg=24, bevel=0)
            torus((x, FACE - 0.072, z), 0.105, 0.012, m, axis="Y", seg=24, sides=6)
            for s in (-1, 1):
                box((x + s * 0.05, FACE - 0.052, z + 0.15), (0.06, 0.006, 0.16), "tape_red", bevel=0, rot=(0, -s * 0.35, 0))


def lobby_board():
    box((0, -0.02, TALL / 2), (WIDE, 0.04, TALL), "wood", bevel=0.01)
    box((0, FACE + 0.006, TALL / 2), (WIDE - 0.16, 0.012, TALL - 0.16), "black", bevel=0)
    letters("THEY TRUST US WITH THEIR LOGO", (-6.2, FACE - 0.004, 2.4), 0.24, "paper", "plain", deep=0.001, align="LEFT")
    first = -5.5
    for k in range(CLIENTS):
        frame(k, first + k % 5 * 1.5, 1.68 - k // 5 * 1.06)
    medals(first + 0.52, 1.34)
    box((1.45, FACE - 0.004, TALL / 2), (0.02, 0.004, TALL - 0.4), "steel", bevel=0)

    # people against agents
    letters("PEOPLE", (1.75, FACE - 0.004, 2.4), 0.24, "glow_amber", "plain", deep=0.001, align="LEFT")
    letters("AGENTS", (6.15, FACE - 0.004, 2.4), 0.24, "glow_cyan", "plain", deep=0.001, align="RIGHT")
    figure("people", 3, 1.95, 1.94, 0.44, "glow_amber")
    figure("agents", 3, 5.26, 1.94, 0.44, "glow_cyan")
    letters("vs", (3.95, FACE - 0.004, 1.94), 0.26, "paper", "script", deep=0.001)
    # the track is 4.4 m: the mark stands nearer to whoever there are more of
    box((3.95, FACE - 0.006, 1.5), (4.4, 0.006, 0.05), "dark", bevel=0)
    for s in range(5):
        box((1.75 + s * 1.1, FACE - 0.008, 1.5), (0.015, 0.006, 0.13), "steel", bevel=0)
    with part("move_mark", (3.95, FACE - 0.02, 1.5)):
        box((3.95, FACE - 0.02, 1.5), (0.09, 0.016, 0.2), "glow_white", bevel=0)
    letters("This is not a competition.", (3.95, FACE - 0.004, 1.28), 0.11, "paper", "type", deep=0.001)

    # what we are said to be worth
    letters("WORTH, ON PAPER", (1.75, FACE - 0.004, 1.0), 0.14, "paper", "plain", deep=0.001, align="LEFT")
    letters("$", (1.88, FACE - 0.008, 0.66), 0.44, "glow_green", "narrow", deep=0.001)
    end = figure("worth", 4, 2.2, 0.66, 0.36, "glow_green")
    with part("move_point", (end - 0.42, FACE - 0.014, 0.49)):
        box((end - 0.42, FACE - 0.014, 0.49), (0.045, 0.006, 0.045), "glow_green", bevel=0)
    for unit in "KMBT":
        at = (end + 0.06, FACE - 0.012, 0.66)
        with part(f"move_unit_{unit}", at):
            letters(unit, at, 0.44, "glow_green", "narrow", deep=0.001)
    # and where our best model stands
    letters("BENCHMARK", (4.6, FACE - 0.004, 1.0), 0.14, "paper", "plain", deep=0.001, align="LEFT")
    letters("No.", (4.78, FACE - 0.008, 0.62), 0.26, "glow_purple", "narrow", deep=0.001)
    figure("rank", 2, 5.2, 0.66, 0.36, "glow_purple")
    letters("dark until we are public", (4.6, FACE - 0.004, 0.32), 0.09, "paper", "type", deep=0.001, align="LEFT")
    letters("by our own estimate", (1.75, FACE - 0.004, 0.32), 0.09, "paper", "type", deep=0.001, align="LEFT")


MODELS = {"lobby_board": lobby_board}
