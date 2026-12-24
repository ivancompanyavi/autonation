"""What hangs on the back wall of the lobby: a frame for every client, and what the company amounts to.

It says nothing by itself: `crates/client/src/lobby.rs` shows and moves its parts. Figures are of seven segments,
`move_<figure>_<digit from the left>_<segment>`; the logo of client k is `move_logo_<k>`, and hides a plate behind it.
12.8 x 2.7 m, hangs at z = 0, faces -Y.
"""
from library.kit import letters
from library.pets import paw, prism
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


def card(x, y, z, m):
    box((x, y, z), (1.24, 0.012, 0.8), m, bevel=0)


def words(x, y, z, name, line, ink, font, size=0.17, second=None):
    """The client's name and, under it, what they say of themselves."""
    letters(name, (x, y - 0.009, z - 0.15), size, ink, font, deep=0.001, wide=1.12)
    letters(line, (x, y - 0.009, z - 0.31), 0.085, second or ink, "type", deep=0.001, wide=1.12)


def disc(x, y, z, r, m, over=0, seg=20):
    """A flat disc on the card; `over`: how many others it lies on."""
    cyl((x, y - 0.009 - 0.003 * over, z), r, 0.006, m, axis="Y", seg=seg, bevel=0)


def shape(points, x, y, z, m, over=0):
    """A flat outline on the card, its points counted from (x, z)."""
    front = y - 0.012 - 0.003 * over
    prism([(x + a, z + b) for a, b in points], front, front + 0.006, m, back=False)


def bar(x, y, z, w, h, m, over=0, tilt=0.0):
    box((x, y - 0.009 - 0.003 * over, z), (w, 0.006, h), m, bevel=0, rot=(0, tilt, 0))


def daily_grind(x, y, z):
    card(x, y, z, "cafe_teal")
    torus((x + 0.16, y - 0.009, z + 0.12), 0.055, 0.014, "cafe_cream", axis="Y", seg=16, sides=6)
    shape([(-0.15, 0.2), (-0.11, 0.02), (0.11, 0.02), (0.15, 0.2)], x, y, z, "cafe_cream", 1)
    bar(x, y, z - 0.005, 0.4, 0.02, "cafe_cream")
    for k in (-1, 0, 1):  # what rises from it is a week that has only begun
        bar(x + k * 0.07, y, z + 0.29 - abs(k) * 0.015, 0.014, 0.1, "cafe_milk", 0, 0.25)
    words(x, y, z, "THE DAILY GRIND", "EVERY DAY. DAILY.", "cafe_cream", "tall", 0.2)


def sweat_equity(x, y, z):
    card(x, y, z, "black")
    bar(x, y, z + 0.16, 0.62, 0.035, "steel")
    for s in (-1, 1):
        for out, h in ((0.17, 0.3), (0.235, 0.22), (0.29, 0.13)):
            bar(x + s * out, y, z + 0.16, 0.045, h, "gym_lime", 1)
    words(x, y, z, "SWEAT EQUITY", "FULLY VESTED IN FOUR YEARS", "gym_lime", "tall", 0.23, "paper")


def grandmas_crumbs(x, y, z):
    card(x, y, z, "bakery_cream")
    disc(x - 0.05, y, z + 0.17, 0.17, "bakery_bread", 0, 28)
    for a, b, r in ((0.13, 0.08, 0.06), (0.16, 0.0, 0.05), (0.06, 0.15, 0.05)):  # the bite
        disc(x - 0.05 + a, y, z + 0.17 + b, r, "bakery_cream", 1, 14)
    for a, b in ((-0.08, 0.05), (-0.02, -0.07), (-0.1, -0.05), (0.01, 0.03)):
        disc(x - 0.05 + a, y, z + 0.17 + b, 0.022, "coffee", 1, 10)
    for a, b, r in ((0.2, 0.2, 0.018), (0.26, 0.13, 0.013), (0.23, 0.05, 0.02), (0.32, 0.03, 0.011)):
        disc(x + a, y, z + b, r, "bakery_bread", 0, 8)
    words(x, y, z, "Grandma's Crumbs", "SECRET RECIPE, OPEN WEIGHTS", "bakery_paint", "script", 0.24)


def first_savings(x, y, z):
    card(x, y, z, "bank_green")
    disc(x, y, z + 0.18, 0.17, "bank_gilt", 0, 28)
    torus((x, y - 0.012, z + 0.18), 0.148, 0.006, "bank_bronze", axis="Y", seg=28, sides=4)
    letters("1¢", (x, y - 0.016, z + 0.18), 0.21, "bank_bronze", "plain", deep=0.001)
    words(x, y, z, "First Savings & Patience", "PLEASE HOLD. YOUR MONEY IS.", "bank_gilt", "serif", 0.16)


def suds_and_duds(x, y, z):
    card(x, y, z, "laundry_blue")
    disc(x, y, z + 0.17, 0.18, "paper", 0, 28)
    disc(x, y, z + 0.17, 0.135, "window", 1, 24)
    # one sock goes round; the other is why there is a complaints form
    sock = [(-0.035, 0.09), (-0.035, -0.02), (-0.03, -0.06), (0.06, -0.06), (0.075, -0.035), (0.06, -0.01), (0.025, 0.0), (0.025, 0.09)]
    shape(sock, x, y, z + 0.16, "laundry_orange", 2)
    for a, b, r in ((-0.27, 0.06, 0.05), (-0.36, 0.17, 0.035), (-0.27, 0.26, 0.025), (0.28, 0.1, 0.035), (0.35, 0.22, 0.055), (0.25, 0.29, 0.02)):
        disc(x + a, y, z + b, r, "laundry_mint", 0, 14)
    words(x, y, z, "SUDS & DUDS", "ONE SOCK GUARANTEED", "paper", "plain", 0.18)


def paws_for_thought(x, y, z):
    card(x, y, z, "pets_paint")
    paw(x, y - 0.006, z + 0.17, 0.19, "pets_orange", 0.006)
    words(x, y, z, "Paws for Thought", "WHO IS A GOOD CLIENT?", "pets_cream", "serif", 0.18)


def dog_eared_books(x, y, z):
    card(x, y, z, "books_cream")
    for s in (-1, 1):  # an open book, and the corner somebody folded
        shape([(s * a, b) for a, b in ((0.0, 0.0), (0.27, 0.05), (0.27, 0.3), (0.0, 0.25))], x, y, z + 0.0, "books_paint")
        shape([(s * a, b) for a, b in ((0.012, 0.03), (0.25, 0.075), (0.25, 0.285), (0.012, 0.24))], x, y, z + 0.02, "paper", 1)
        for k in range(3):
            shape([(s * a, b - k * 0.045) for a, b in ((0.04, 0.2), (0.17, 0.225), (0.17, 0.215), (0.04, 0.19))], x, y, z + 0.02, "books_slate", 2)
    shape([(0.16, 0.31), (0.275, 0.33), (0.275, 0.2)], x, y, z, "books_cream", 3)
    shape([(0.16, 0.29), (0.18, 0.2), (0.265, 0.21)], x, y, z, "books_rust", 4)
    words(x, y, z, "Dog-Eared Books", "WE READ THE TERMS, TOO", "books_paint", "serif", 0.18)


def accelerator(x, y, z):
    card(x, y, z, "accelerator_hot")
    # the only chart anybody shows there
    for k, h in enumerate((0.05, 0.08, 0.13, 0.21)):
        bar(x - 0.24 + k * 0.12, y, z + 0.02 + h / 2, 0.08, h, "accelerator_green")
    shape([(-0.29, 0.1), (0.13, 0.28), (0.115, 0.315), (0.24, 0.32), (0.16, 0.22), (0.145, 0.25), (-0.28, 0.07)], x, y, z, "paper", 1)
    words(x, y, z, "THE ACCELERATOR", "SLOWING DOWN IS EXTRA", "paper", "plain", 0.17)


def promptheus(x, y, z):
    card(x, y, z, "black")
    flame = [(0.0, 0.33), (-0.05, 0.24), (-0.12, 0.16), (-0.12, 0.07), (-0.06, 0.0), (0.06, 0.0), (0.12, 0.07), (0.11, 0.16), (0.07, 0.2), (0.05, 0.17), (0.03, 0.26)]
    shape(flame, x, y, z, "accelerator_hot")
    shape([(a * 0.5, b * 0.5) for a, b in flame], x, y, z + 0.015, "sticky", 1)
    words(x, y, z, "PROMPTHEUS", "STOLE FIRE. TRAINED ON IT.", "paper", "tech", 0.18)


# by the client's place in the list (`lobby.rs`)
LOGOS = dict(enumerate((
    hire_and_sons, daily_grind, sweat_equity, grandmas_crumbs, first_savings,
    suds_and_duds, paws_for_thought, dog_eared_books, accelerator, promptheus,
)))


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
    medals(first + 0.66, 1.3)
    box((1.45, FACE - 0.004, TALL / 2), (0.02, 0.004, TALL - 0.4), "steel", bevel=0)

    # people against agents
    letters("PEOPLE", (1.75, FACE - 0.004, 2.4), 0.24, "glow_amber", "plain", deep=0.001, align="LEFT")
    letters("AGENTS", (6.15, FACE - 0.004, 2.4), 0.24, "glow_cyan", "plain", deep=0.001, align="RIGHT")
    figure("people", 3, 1.95, 1.94, 0.44, "glow_amber")
    figure("agents", 3, 5.26, 1.94, 0.44, "glow_cyan")
    letters("VS", (3.95, FACE - 0.004, 1.94), 0.24, "paper", "plain", deep=0.001)
    # the track is 4.4 m: the mark stands nearer to whoever there are more of
    box((3.95, FACE - 0.006, 1.5), (4.4, 0.006, 0.05), "tarp", bevel=0)
    for s in range(5):
        box((1.75 + s * 1.1, FACE - 0.008, 1.5), (0.015, 0.006, 0.13), "paper", bevel=0)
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
