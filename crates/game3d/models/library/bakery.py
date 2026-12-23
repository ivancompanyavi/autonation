"""A corner bakery in Runway Row. It is the example the other shops follow.

A shop on the Row is a house 16 m wide and 18 m deep and up to three tenants for its ground floor. The house
(`row_bakery`) leaves the ground floor open from x = -7 to 7, up to z = 4.1 and 3.4 m deep; a tenant fills
that hole with a shop front, a lit room, a sign and whatever stands on the pavement (up to 1.6 m in front of
the wall). `_people` is the shop as it was, `_closing` its last weeks, `_ai` what moved in.
"""
import math

from library import kit
from shapes import box, cyl, limb, part, sphere, torus

FLAT = {
    "bakery_paint": ((0.13, 0.26, 0.22), 0.0, 0.35),
    "bakery_bread": ((0.72, 0.43, 0.17), 0.0, 0.75),
    "bakery_cream": ((0.93, 0.87, 0.74), 0.0, 0.6),
}
W, D = 8.0, 18.0
FLOORS = (4.8, 8.2, 11.4)  # where the floors over the shop begin
TOP = 14.4


def house():
    windows = [(x, z + 0.75, 1.25, 1.9) for z in FLOORS for x in (-5.6, -1.9, 1.9, 5.6)]
    kit.wall(-W, W, 4.6, TOP, "stucco", [(x - w / 2, x + w / 2, z, z + h) for (x, z, w, h) in windows])
    for i, (x, z, w, h) in enumerate(windows):
        kit.window(x, z, w, h, frame="white", blind="bakery_cream" if i % 5 == 1 else None, sill="stone", lintel="stone")
        if i % 3 == 0:  # a box of flowers
            box((x, -0.2, z + 0.08), (1.1, 0.22, 0.2), "stucco_rose", bevel=0.01)
            for k in range(6):
                sphere((x - 0.45 + k * 0.18, -0.2, z + 0.26), 0.12, "foliage" if k % 2 else "tape_red", seg=6)
    # the piers either side of the shop, and the stone band over it
    for s in (-1, 1):
        box((s * 7.5, 0.17, 2.3), (1.0, 0.44, 4.6), "stone", bevel=0.02)
        box((s * 7.5, 0.12, 0.3), (1.1, 0.5, 0.6), "stone", bevel=0.02)
        kit.solid(s * 7, s * 8, -0.15, 0.4, 4)
    box((0, 0.12, 4.4), (16.06, 0.6, 0.5), "stone", bevel=0.02)
    box((0, 0.0, 4.68), (16, 0.5, 0.1), "stone", bevel=0.01)
    for z in FLOORS[1:]:
        box((0, -0.02, z), (16, 0.14, 0.18), "stone", bevel=0.01)
    kit.plain_sides(-W, W, 0.3, D, TOP, "stucco")
    # a floor over the shop, and a wall behind it, so that nobody looks up into an empty house
    box((0, D / 2, 4.3), (15.4, D - 0.9, 0.2), "dark", bevel=0)
    box((0, 3.6, 2.1), (15.4, 0.1, 4.2), "dark", bevel=0)
    kit.cornice(-W, W, TOP - 0.1, "stone")
    # a tiled roof with dormers and a chimney
    tilt = math.radians(38)
    rise, run = 3.0, 3.0 / math.tan(tilt)
    box((0, run / 2, TOP + 0.4 + rise / 2), (16, math.hypot(run, rise), 0.12), "roof_tiles", bevel=0, rot=(tilt, 0, 0))
    kit.flat_roof(-W, W, run, D, TOP + 0.4 + rise, edge="stucco", high=0.3)
    kit.plain_sides(-W, W, run, D, TOP + 0.4 + rise, "stucco", z0=TOP)
    for s in (-1, 1):
        kit.gable(s * (W - 0.15), 0.15, run, TOP, TOP + 0.4 + rise, "stucco")
    for x in (-4.2, 0, 4.2):
        box((x, 1.7, TOP + 1.5), (1.5, 2.4, 1.9), "stucco", bevel=0)
        box((x, 0.47, TOP + 1.45), (1.0, 0.06, 1.3), "window", bevel=0)
        for sx in (-0.5, 0, 0.5):
            box((x + sx, 0.43, TOP + 1.45), (0.06, 0.05, 1.3), "white", bevel=0)
        box((x, 1.6, TOP + 2.5), (1.8, 2.8, 0.12), "dark", bevel=0.01)
    box((6.4, 6, TOP + 4.4), (1.1, 1.6, 2.6), "brick", bevel=0.01)
    for y in (5.6, 6.4):
        cyl((6.4, y, TOP + 6), 0.17, 0.7, "stucco_rose", seg=12, bevel=0)
    # rain pipe
    limb((7.75, -0.1, 4.7), (7.75, -0.1, TOP), 0.05, "dark", seg=8, joint=False)
    kit.solid(-8, 8, 0.0, D, 4)


def loaf(x, y, z, turn=0.0, long=0.3):
    with kit.placed(x, y, z, turn):
        sphere((0, 0, 0.06), 0.1, "bakery_bread", scale=(long * 5, 1, 0.75), seg=8)


def front(paint, sign, ink, words, font):
    kit.shopfront(-7, 7, door=-3.4, frame=paint, riser=paint, y=0.12, h=3.25)
    kit.fascia(words, -7, 7, 3.3, sign, ink, font=font, h=0.85, size=0.72, trim="brass")


def people():
    kit.shop_room(-7, 7, floor="checker", walls="bakery_cream")
    front("bakery_paint", "bakery_paint", "bakery_cream", "Grandma's Crumbs", "script")
    kit.awning(-2.4, 6.9, 3.25, ("bakery_paint", "bakery_cream"))
    kit.counter(1.6, 1.9, 7.0, front="bakery_paint")
    # the glass case on it, full of cakes
    box((3.4, 1.8, 1.32), (2.6, 0.5, 0.5), "glass", bevel=0)
    for k in range(9):
        cyl((2.3 + k * 0.28, 1.8, 1.13), 0.1, 0.1, ("bakery_bread", "tape_red", "bakery_cream")[k % 3], seg=10, bevel=0)
    for x in (-0.6, 1.9, 4.6):
        for j, z in enumerate(kit.shelves(x, 2.9, 2.2, m="wood")[1:]):
            for k in range(5):
                loaf(x - 0.85 + k * 0.42, 2.85, z, 0.4 if j % 2 else 1.4, 0.26)
    # baskets in the window
    for x in (0.2, 1.7, 5.2):
        cyl((x, 0.65, 0.72), 0.3, 0.24, "wood", r2=0.38, seg=14, bevel=0)
        box((x, 0.65, 0.3), (0.5, 0.5, 0.6), "wood", bevel=0.01)
        for k in range(5):
            loaf(x + 0.14 * math.cos(k * 1.3), 0.65 + 0.12 * math.sin(k * 1.3), 0.82, k, 0.2)
    kit.poster("FRESH AT 6\nLIKE EVERY DAY\nSINCE 1987", -5.2, 1.6, 0.9, 1.0, "bakery_cream", "bakery_paint", y=0.1, font="serif")
    for x in (3.4, 5.6):
        kit.cafe_table(x, -1.1)
        kit.bistro_chair(x - 0.62, -1.1, math.pi / 2)
        kit.bistro_chair(x + 0.62, -1.1, -math.pi / 2)
        kit.solid(x - 0.85, x + 0.85, -1.45, -0.75, 0.8)
    kit.sandwich_board(-1.6, -1.0, "BREAD\nMADE OF\nBREAD")
    kit.potted_plant(-6.4, -0.55)
    kit.solid(-6.7, -6.1, -0.85, -0.25, 1)
    kit.blade_sign("BREAD", -6.9, 3.9, "bakery_paint", "bakery_cream", font="script")
    kit.person(2.2, 2.45)
    kit.person(-1.9, 1.3, 1.7)


def closing():
    kit.shop_room(-7, 7, floor="checker", walls="bakery_cream", rows=1)
    front("bakery_paint", "bakery_paint", "bakery_cream", "Grandma's Crumbs", "script")
    kit.counter(1.6, 1.9, 7.0, front="bakery_paint")
    for x in (-0.6, 1.9, 4.6):
        kit.shelves(x, 2.9, 2.2)
    loaf(4.6, 2.85, 1.23)
    # paper over the panes, and the news
    for x in (0.0, 1.62, 5.0):
        box((x, 0.1, 1.5), (1.45, 0.01, 1.85), "cardboard", bevel=0)
    kit.board("CLOSING DOWN\nEVERYTHING MUST GO\n(INCLUDING GRANDMA)", (3.3, 0.02, 2.0), 3.0, 1.2, "tape_red", "white", font="tall")
    kit.poster("ACQUIRED!", -5.2, 1.7, 1.2, 0.5, "sticky", "black", y=0.1)
    for (x, y, s) in ((-5.6, -0.7, 0.6), (-5.0, -0.8, 0.5), (-5.5, -0.7, 0.42)):
        z = 0.0 if s != 0.42 else 0.6
        box((x, y, z + s / 2), (s, s, s), "cardboard", bevel=0.01, rot=(0, 0, s))
        box((x, y, z + s + 0.002), (s, 0.07, 0.004), "tape_red", bevel=0, rot=(0, 0, s))
    kit.solid(-5.96, -4.68, -1.1, -0.36, 1)
    kit.sandwich_board(-1.6, -1.0, "LAST\nBREAD", ink="sticky")
    kit.person(2.2, 2.45)


def ai():
    kit.shop_room(-7, 7, floor="white", walls="white", light="glow_cool", rows=3)
    front("white", "black", "glow_neon", "CRUMB.AI", "tech")
    kit.letters("BREAD, REIMAGINED", (4.6, -0.17, 3.45), 0.16, "white", "plain")
    # bread printers: a pedestal, a pane, an arm that never stops
    for i, x in enumerate((0.4, 3.0, 5.6)):
        box((x, 1.3, 0.5), (1.1, 0.9, 1.0), "white", bevel=0.05)
        box((x, 1.3, 1.02), (0.9, 0.7, 0.04), "black", bevel=0.01)
        for sx in (-0.5, 0.5):
            box((x + sx, 1.3, 1.5), (0.06, 0.06, 1.0), "steel", bevel=0.01)
        box((x, 1.3, 2.0), (1.1, 0.12, 0.12), "steel", bevel=0.01)
        with part(f"move_slide_{i}", (x, 1.3, 1.95)):
            box((x, 1.3, 1.65), (0.07, 0.07, 0.6), "dark", bevel=0.01)
            sphere((x, 1.3, 1.33), 0.05, "glow_cyan", seg=8)
    loaf(0.4, 1.3, 1.04)
    with kit.placed(3.0, 1.3, 1.04):  # it has seen pictures of croissants
        torus((0, 0, 0.08), 0.16, 0.07, "bakery_bread", seg=14, sides=7)
        torus((0.1, 0, 0.16), 0.12, 0.05, "bakery_bread", axis="X", seg=14, sides=7)
    box((5.6, 1.3, 1.14), (0.22, 0.22, 0.22), "bakery_bread", bevel=0.01)
    box((3.0, 3.1, 2.2), (6.0, 0.06, 1.3), "screen_cyan", bevel=0)
    kit.letters("99.2% OF OUR LOAVES CONTAIN BREAD", (3.0, 3.06, 2.4), 0.26, "glow_cyan", "tech", wide=5.6)
    kit.letters("the rest is being retrained", (3.0, 3.06, 1.95), 0.17, "white", "type")
    kit.board("GRANDMA IS NOW\nA FINE-TUNED MODEL", (-5.2, 0.09, 1.7), 1.5, 0.6, "black", "glow_cyan", font="plain")
    # where to scan before being let in
    box((-2.2, -0.5, 0.6), (0.28, 0.2, 1.2), "white", bevel=0.03)
    box((-2.2, -0.61, 1.05), (0.2, 0.01, 0.2), "glow_cyan", bevel=0)
    kit.solid(-2.4, -2.0, -0.65, -0.35, 1.2)
    kit.sandwich_board(6.0, -1.0, "BREAD FROM\n$9 / SEAT\n/ MONTH", m="white", ink="black", font="plain")


MODELS = {
    "row_bakery": ("four-storey stucco house with a tiled roof over a shop, 16 m wide", house),
    "row_bakery_people": ("shop floor: a bakery with a striped awning and two tables", people),
    "row_bakery_closing": ("shop floor: the bakery's last week", closing),
    "row_bakery_ai": ("shop floor: a start-up that prints bread", ai),
}
