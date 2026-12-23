"""What makes a street look lived in: what hangs over it, what is screwed to its walls, what was pasted on them.

Things that span the street (`row_...`) reach from y = -8 to 8 and are read by people who walk along X. Things for a
wall (`wall_...`, `poster_wall`) have their back on y = 0 and their own bottom edge at z = 0: hang them where they
belong. Cloth and paper follow what they hang on: draw them flat, inside `shaped`.
"""
import math
import random
from contextlib import contextmanager

import bpy  # noqa: I001 (bpy must come first: it makes bmesh importable)
import bmesh
from mathutils import Matrix, Vector

from library import kit
from shapes import Ctx, _link, box, cyl, limb, part, sphere, torus

FLAT = {
    "dressing_cream": ((0.90, 0.84, 0.70), 0.0, 0.85),
    "dressing_teal": ((0.10, 0.42, 0.42), 0.0, 0.8),
    "dressing_orange": ((0.86, 0.38, 0.12), 0.0, 0.8),
    "dressing_pigeon": ((0.40, 0.43, 0.48), 0.0, 0.7),
    "dressing_sheen": ((0.13, 0.30, 0.27), 0.45, 0.35),
}
GLOW = {"dressing_pink": (1.0, 0.03, 0.30)}


# ---------------------------------------------------------------- pieces

def mesh(verts, faces, m, smooth=False):
    me = bpy.data.meshes.new("dressing")
    me.from_pydata([tuple(v) for v in verts], [], faces)
    return _link(bpy.data.objects.new("dressing", me), m, 0, smooth)


def tube(points, r, m, sides=6, closed=False):
    """A round wire, hose or neon tube through all the points. It has no ends: hide them in something."""
    pts = [Vector(p) for p in points]
    n = len(pts)
    verts, side = [], None
    for k, p in enumerate(pts):
        a = pts[k - 1] if k or closed else p
        b = pts[(k + 1) % n] if k < n - 1 or closed else p
        along = (b - a).normalized()
        if side is None:
            side = along.cross(Vector((0, 0, 1)) if abs(along.z) < 0.9 else Vector((0, 1, 0)))
        side = (side - along * side.dot(along)).normalized()
        up = side.cross(along)
        verts += [p + r * (side * math.cos(j * math.tau / sides) + up * math.sin(j * math.tau / sides)) for j in range(sides)]
    faces = [(k * sides + j, (k + 1) % n * sides + j, (k + 1) % n * sides + (j + 1) % sides, k * sides + (j + 1) % sides)
             for k in range(n if closed else n - 1) for j in range(sides)]
    return mesh(verts, faces, m, True)


def arc(cx, cz, rx, rz, a0, a1, n, y=0.0):
    """Points along an ellipse on a wall, degrees counter-clockwise from the right."""
    return [(cx + rx * math.cos(math.radians(a0 + (a1 - a0) * k / n)), y, cz + rz * math.sin(math.radians(a0 + (a1 - a0) * k / n)))
            for k in range(n + 1)]


def patch(points, m, y=0.0):
    """A flat piece of paper or paint on a wall: its outline (x, z), counter-clockwise."""
    return mesh([(x, y, z) for x, z in points], [tuple(range(len(points)))], m)


def disc(x, z, r, m, y=0.0, n=14, rz=None):
    return patch([p[::2] for p in arc(x, z, r, rz or r, 0, 360, n)[:-1]], m, y)


def sheet(x0, x1, z0, z1, m, nx=1, nz=1, y=0.0):
    """A cloth or paper with enough folds in it to be bent by `shaped`."""
    v = [(x0 + (x1 - x0) * i / nx, y, z0 + (z1 - z0) * j / nz) for j in range(nz + 1) for i in range(nx + 1)]
    f = [(j * (nx + 1) + i, j * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i) for j in range(nz) for i in range(nx)]
    return mesh(v, f, m, True)


def words(text, x, z, size, m, font="tall", y=0.0, wide=None, fine=1, bold=0.0):
    """Printed letters; few corners unless `fine`."""
    o = kit.letters(text, (x, y, z), size, m, font, deep=0.004, wide=wide)
    o.data.resolution_u = fine
    o.data.offset = bold
    return o


@contextmanager
def shaped(bend, cuts=()):
    """What is made inside is bent: `bend(x, y, z)` says where a point goes. Not for moving parts. Shapes (not letters:
    they are small) are cut at every x in `cuts` first, so that wide ones can follow a curve."""
    before = set(Ctx.collection.objects)
    yield
    bpy.context.view_layer.update()
    deps = bpy.context.evaluated_depsgraph_get()
    for o in [o for o in Ctx.collection.objects if o not in before]:
        me = bpy.data.meshes.new_from_object(o.evaluated_get(deps))
        me.transform(o.matrix_world)
        if cuts and o.type == "MESH":
            bm = bmesh.new()
            bm.from_mesh(me)
            for x in cuts:
                bmesh.ops.bisect_plane(bm, geom=[*bm.verts, *bm.edges, *bm.faces], dist=1e-4, plane_co=(x, 0, 0), plane_no=(1, 0, 0))
            bm.to_mesh(me)
            bm.free()
        for v in me.vertices:
            v.co = bend(*v.co)
        if not me.materials:
            me.materials.append(o.data.materials[0])
        Ctx.collection.objects.link(bpy.data.objects.new("bent", me))
        bpy.data.objects.remove(o)


def eye_plate(y, z):
    """Where a cable ends: a plate on the wall at y = -8 or 8, with a ring."""
    s = 1 if y > 0 else -1
    box((0, y - 0.012 * s, z), (0.14, 0.024, 0.2), "steel", bevel=0)
    torus((0, y - 0.06 * s, z), 0.035, 0.01, "steel", axis="X", seg=8, sides=4)


# ---------------------------------------------------------------- over the street

def hang(y, high=7.5, low=6.5):
    return low + (high - low) * (y / 8) ** 2


def string_lights(bulbs=23):
    tube([(0, -7.93 + 15.86 * k / 20, hang(-7.93 + 15.86 * k / 20)) for k in range(21)], 0.014, "black", sides=4)
    for s in (-1, 1):
        eye_plate(8 * s, 7.5)
    for k in range(bulbs):
        y = -7.35 + 14.7 * k / (bulbs - 1)
        z = hang(y)
        cyl((0, y, z - 0.055), 0.026, 0.13, "black", seg=5, r2=0.02, bevel=0, caps=False)
        # a bulb: thin at the cap, round below
        rings = ((-0.115, 0.024), (-0.18, 0.058), (-0.235, 0.05))
        v = [(r * math.cos(j * math.tau / 6), y + r * math.sin(j * math.tau / 6), z + dz) for dz, r in rings for j in range(6)]
        f = [(a * 6 + j, (a + 1) * 6 + j, (a + 1) * 6 + (j + 1) % 6, a * 6 + (j + 1) % 6) for a in range(2) for j in range(6)]
        v.append((0, y, z - 0.265))
        f += [(12 + j, 18, 12 + (j + 1) % 6) for j in range(6)]
        mesh(v, f, "glow_lamp", True)


def bunting(flags=39):
    colours = ("tape_red", "dressing_cream", "dressing_teal", "sticky", "paint_blue", "dressing_orange")
    tube([(0, -7.93 + 15.86 * k / 24, hang(-7.93 + 15.86 * k / 24)) for k in range(25)], 0.012, "dressing_cream", sides=4)
    for s in (-1, 1):
        eye_plate(8 * s, 7.5)
    rng = random.Random(4)
    for k in range(flags):
        y = -7.4 + 14.8 * k / (flags - 1)
        swing, curl = rng.uniform(-0.25, 0.4), rng.uniform(-0.07, 0.07)
        # three rows of points, down to the tip; the wind has each of them a little differently
        v = []
        for t in (0, 0.33, 0.66):
            for u in (-1, 0, 1):
                yy = y + u * 0.17 * (1 - t)
                v.append((swing * 0.4 * t + curl * (1 - u * u) * (t + 0.3), yy, hang(yy) - 0.46 * t * math.cos(swing)))
        v.append((swing * 0.4 + curl * 0.5, y, hang(y) - 0.46 * math.cos(swing)))
        f = [(a + j, a + j + 1, a + j + 4, a + j + 3) for a in (0, 3) for j in (0, 1)] + [(6, 7, 9), (7, 8, 9)]
        mesh(v, f, colours[k % len(colours)], True)


BANNERS = (  # what hangs over the street in each round: big words, small words, cloth, ink, second ink, letters
    ("STREET PARTY SATURDAY", "bring a chair", "dressing_cream", "tape_red", "dressing_teal", "tall"),
    ("STREET PARTY SATURDAY*", "*now with networking", "dressing_cream", "tape_red", "paint_blue", "tall"),
    ("STREET SUMMIT 1.0", "the party has moved to Q3", "sticky", "black", "black", "narrow"),
    ("COMMUNITY-LED GROWTH WEEK", "your attendance is a metric", "dressing_teal", "paper", "sticky", "plain"),
    ("STREET AS A SERVICE", "neighbours sold separately", "paint_blue", "paper", "dressing_orange", "tech"),
    ("THIS STREET HAS EXITED", "thank you for your data", "black", "paper", "brass", "serif"),
)


def banner(k):
    big, small, cloth, ink, second, font = BANNERS[k]
    w, h, z0 = 7.0, 1.2, 6.14

    def bend(x, y, z):
        t = (z - z0) / h
        # straight from top to bottom, so that letters lie on it without being cut up
        out = 0.05 * math.sin(x * 2.0 + 0.6 * k) + (0.12 * math.sin(x * 1.1 + k) + 0.03 * math.sin(x * 3.1)) * (1 - t)
        return x, y + out, z - 0.14 * (1 - (x / 3.5) ** 2)

    with kit.placed(turn=math.pi / 2):
        with shaped(bend):
            sheet(-w / 2, w / 2, z0, z0 + h, cloth, 28, 1)
            for turn in (0, math.pi):
                with kit.placed(turn=turn):
                    y = -0.016
                    lift = 0.0
                    if k < 2:  # painted by hand by somebody with a stencil and an afternoon
                        n = 20
                        for i in range(n):
                            x = -w / 2 + 0.16 + i * (w - 0.32) / (n - 1)
                            for z, d in ((z0 + h - 0.05, -1), (z0 + 0.05, 1)):
                                if d > 0 and (abs(x) < 1.6 + 0.4 * k):
                                    continue
                                a, b = (x - 0.11, z), (x + 0.11, z)
                                patch([a, b, (x, z + 0.13 * d)] if d > 0 else [b, a, (x, z + 0.13 * d)], (second, "dressing_orange", ink)[i % 3], y)
                        lift = -0.055
                    elif k == 2:
                        for s in (-1, 1):  # a "modern" slash at each end
                            for j in range(2):
                                x = s * (3.05 - j * 0.3)
                                patch([(x - 0.17, z0 + 0.12), (x - 0.03, z0 + 0.12), (x + 0.17, z0 + h - 0.12), (x + 0.03, z0 + h - 0.12)], ink, y)
                    elif k == 3:  # a chart that only goes up
                        for j in range(5):
                            x = 2.35 + j * 0.2
                            top = z0 + 0.3 + 0.13 * j
                            patch([(x, z0 + 0.14), (x + 0.14, z0 + 0.14), (x + 0.14, top), (x, top)], second, y)
                    elif k == 4:  # three dots joined up: a platform
                        for (dx, dz) in ((-3.1, 0.35), (-2.72, 0.85), (-2.5, 0.35)):
                            disc(dx, z0 + dz, 0.12, second, y, 10)
                        for (a, b, c, d) in ((-3.1, 0.35, -2.72, 0.85), (-2.72, 0.85, -2.5, 0.35)):
                            n = Vector((b - d, c - a)).normalized() * 0.022
                            patch([(a - n.x, z0 + b - n.y), (c - n.x, z0 + d - n.y), (c + n.x, z0 + d + n.y), (a + n.x, z0 + b + n.y)], second, y + 0.005)
                    else:  # a thin gold frame, like a notice of a death
                        for (a, b, c, d) in ((-3.38, 0.1, 3.38, 0.13), (-3.38, 1.07, 3.38, 1.1), (-3.38, 0.13, -3.35, 1.07), (3.35, 0.13, 3.38, 1.07)):
                            nx = 14 if c - a > 1 else 1
                            sheet(a, c, z0 + b, z0 + d, second, nx, 1, y)
                    x = {3: -0.55, 4: 0.45}.get(k, 0)
                    big_size = 0.82 if font == "tall" else 0.74
                    wide = {0: 6.5, 1: 6.5, 2: 4.9, 3: 5.4, 4: 5.3, 5: 6.1}[k]
                    words(big, x, z0 + 0.73 + lift, big_size, ink, font, y, wide, fine=2 if font in ("tall", "tech") else 1, bold=0.012 if font == "tech" else 0)
                    words(small, x, z0 + 0.24, 0.33, second if k != 5 else ink, "narrow" if k < 2 or k == 5 else font, y, 5.2)
            # a hem, and an eyelet every metre
            for z in (z0 + 0.012, z0 + h - 0.012):
                sheet(-w / 2, w / 2, z - 0.016, z + 0.016, "dressing_cream" if k < 2 else "dark", 28, 1, -0.008)
        # ropes along the top and the bottom, on to the walls
        for z, wall in ((z0 + h, 7.75), (z0, 6.5)):
            row = [bend(-3.5 + 7 * i / 14, 0, z) for i in range(15)]
            tube([(-7.93, 0, wall), *row, (7.93, 0, wall)], 0.013, "dressing_cream" if k < 2 else "steel", sides=4)
            for s in (-1, 1):
                sphere(bend(3.5 * s, 0, z), 0.035, "steel", seg=6)
    for y in (-8, 8):
        for z in (7.75, 6.5):
            eye_plate(y, z)


# ---------------------------------------------------------------- on the walls

def wall_ac():
    w, h, d = 0.86, 0.62, 0.32
    y, z = -0.14 - d / 2, 0.16 + h / 2
    f = y - d / 2
    # two brackets, rubber feet
    for x in (-0.27, 0.27):
        box((x, -0.015, 0.2), (0.045, 0.03, 0.4), "steel", bevel=0)
        box((x, -0.25, 0.118), (0.045, 0.5, 0.03), "steel", bevel=0)
        limb((x, -0.03, 0.02), (x, -0.42, 0.11), 0.013, "steel", seg=5, joint=False)
        for yy in (-0.2, -0.4):
            cyl((x, yy, 0.147), 0.025, 0.03, "rubber", seg=6, bevel=0)
    box((0, y, z), (w, d, h), "white", bevel=0.02)
    box((0, y, z + h / 2 + 0.008), (w + 0.03, d + 0.03, 0.03), "white", bevel=0.008)
    # the fan behind its guard
    fx, r = -0.13, 0.255
    cyl((fx, f - 0.003, z), r, 0.012, "black", axis="Y", seg=20, bevel=0)
    for k in range(3):
        a = k * math.tau / 3 + 0.3
        c, s = math.cos(a), math.sin(a)
        mesh([(fx + u * c - v * s, f - 0.013 - t, z + u * s + v * c) for u, v, t in ((0.04, -0.03, 0), (0.22, -0.09, 0), (0.235, 0.05, 0.012), (0.05, 0.04, 0.012))],
             [(0, 1, 2, 3)], "steel")
    cyl((fx, f - 0.018, z), 0.055, 0.03, "dark", axis="Y", seg=10, bevel=0)
    for q in (0.09, 0.145, 0.2, 0.255):
        torus((fx, f - 0.035, z), q, 0.0045 if q < 0.25 else 0.009, "white", axis="Y", seg=18, sides=3 if q < 0.25 else 4)
    for k in range(4):
        a = k * math.pi / 4
        box((fx, f - 0.037, z), (2 * r, 0.006, 0.009), "white", bevel=0, rot=(0, a, 0))
    # the service side: a seam, a badge, louvres round the corner
    box((0.2, f - 0.001, z), (0.006, 0.006, h - 0.04), "dark", bevel=0)
    box((0.315, f - 0.003, z + 0.2), (0.15, 0.008, 0.045), "dark", bevel=0)
    words("COOL-ISH", 0.315, z + 0.2, 0.034, "white", "plain", f - 0.012)
    for k in range(6):
        box((w / 2 + 0.004, y - 0.02, z - 0.17 + k * 0.06), (0.012, 0.2, 0.022), "dark", bevel=0, rot=(0, 0.4, 0))
    # valves, lagged pipes into the wall, the drain, and what has dripped from it for years
    box((w / 2 + 0.02, y + 0.09, z - 0.2), (0.05, 0.08, 0.12), "dark", bevel=0)
    for j, t in enumerate((0.0, 0.05)):
        x = w / 2 + 0.05
        tube([(x - 0.03, y + 0.07 + t, z - 0.2 + t), (x + 0.05 + t, y + 0.09 + t, z - 0.21 + t), (x + 0.08 + t, y + 0.13, z - 0.1),
              (x + 0.08 + t, -0.05, z + 0.1), (x + 0.08 + t, 0.0, z + 0.16)], 0.02, "dressing_cream" if j else "rubber", sides=6)
    cyl((w / 2 + 0.155, -0.012, z + 0.15), 0.065, 0.024, "white", axis="Y", seg=10, bevel=0)
    tube([(0.3, -0.3, 0.165), (0.3, -0.29, 0.07), (0.33, -0.12, 0.05), (0.36, -0.03, 0.04), (0.36, -0.03, 0.0)], 0.011, "rubber", sides=5)


def dish_shape(c, aim, r, m, seg=16, deep=0.17):
    """A dish of radius r whose middle is at c, open towards `aim`."""
    aim = Vector(aim).normalized()
    side = aim.cross(Vector((0, 0, 1))).normalized()
    up = side.cross(aim)
    c = Vector(c)
    v, f = [c], []
    for i in range(1, 5):
        q = i / 4
        v += [c + aim * (deep * r * 2 * q * q) + (side * math.cos(j * math.tau / seg) + up * 1.08 * math.sin(j * math.tau / seg)) * r * q for j in range(seg)]
    f = [(0, 1 + (j + 1) % seg, 1 + j) for j in range(seg)]
    for i in range(3):
        a, b = 1 + i * seg, 1 + (i + 1) * seg
        f += [(a + j, a + (j + 1) % seg, b + (j + 1) % seg, b + j) for j in range(seg)]
    mesh(v, f, m, True)
    tube(v[-seg:], 0.011, m, sides=4, closed=True)
    return aim, side, up


def wall_dish():
    c = Vector((0.0, -0.36, 0.5))
    aim, side, up = dish_shape(c, (0.42, -1, 0.42), 0.36, "white")
    # the arm to the receiver, and two stays
    eye = c + aim * 0.44 - up * 0.13
    low = c - up * 0.36 + aim * 0.1
    limb(tuple(low), tuple(eye), 0.012, "steel", seg=6, joint=False)
    for s in (-1, 1):
        limb(tuple(c + side * 0.33 * s + aim * 0.11), tuple(eye), 0.005, "steel", seg=4, joint=False)
    limb(tuple(eye + aim * 0.05), tuple(eye - aim * 0.05 + up * 0.02), 0.035, "dark", seg=10, joint=False)
    limb(tuple(eye - aim * 0.045 + up * 0.018), tuple(eye - aim * 0.075 + up * 0.03), 0.042, "white", seg=10, joint=False)
    # the clamp behind it, on a bent pipe from the wall
    back = c - aim * 0.05
    limb(tuple(c - aim * 0.002), tuple(back - aim * 0.03), 0.07, "steel", seg=8, joint=False)
    knee = Vector((back.x - aim.x * 0.05, back.y + 0.03, 0.26))
    tube([(knee.x, -0.02, 0.2), (knee.x, knee.y + 0.06, 0.2), knee, (knee.x, knee.y, 0.56)], 0.02, "steel", sides=8)
    cyl((knee.x, knee.y, 0.57), 0.022, 0.02, "black", seg=8, bevel=0)
    box((knee.x, -0.01, 0.2), (0.15, 0.02, 0.26), "steel", bevel=0)
    for sx in (-0.05, 0.05):
        for z in (0.1, 0.3):
            cyl((knee.x + sx, -0.024, z), 0.012, 0.016, "dark", axis="Y", seg=6, bevel=0)
    # its cable: along the arm, a loop, and into the wall
    tube([eye + Vector((0, 0, -0.03)), low + Vector((0, 0.03, -0.03)), (knee.x + 0.1, -0.18, 0.06), (knee.x + 0.17, -0.06, 0.02), (knee.x + 0.2, -0.02, 0.16),
          (knee.x + 0.2, 0.0, 0.3)], 0.007, "black", sides=4)
    cyl((knee.x + 0.2, -0.008, 0.3), 0.025, 0.016, "black", axis="Y", seg=8, bevel=0)


def bullet_camera(k, x, y, z, dx, dz):
    """A camera hung at (x, y, z) on a joint, looking to -Y, a little aside (dx) and down (dz)."""
    aim = Vector((dx, -1, dz)).normalized()
    p = Vector((x, y, z))
    yaw, pitch = math.atan2(dx, 1), math.asin(aim.z)
    sphere(p, 0.032, "dark", seg=8)
    with part(f"move_nod_cam_{k}", (x, y, z)):
        c = p + Vector((0, 0, -0.085))
        limb(p, c, 0.014, "dark", seg=6, joint=False)
        rot = (-pitch, 0, yaw)
        box(tuple(c), (0.11, 0.3, 0.1), "white", bevel=0.018, rot=rot)
        up = Vector((0, 0, 1)) - aim * aim.z
        box(tuple(c + up.normalized() * 0.06 + aim * 0.035), (0.135, 0.36, 0.014), "white", bevel=0, rot=rot)
        limb(tuple(c + aim * 0.14), tuple(c + aim * 0.166), 0.043, "black", seg=12, joint=False)
        limb(tuple(c + aim * 0.16), tuple(c + aim * 0.171), 0.024, "window", seg=10, joint=False)
        side = aim.cross(Vector((0, 0, 1))).normalized()
        sphere(tuple(c + aim * 0.165 + side * 0.031 - up * 0.028), 0.008, "glow_red", seg=6)


def wall_camera():
    # a post on the wall with a rail in front; everything that watches hangs from the rail
    box((0, -0.02, 0.98), (0.2, 0.04, 0.34), "steel", bevel=0.006)
    box((0, -0.19, 1.0), (0.07, 0.34, 0.07), "steel", bevel=0.005)
    box((0, -0.38, 1.0), (1.1, 0.06, 0.06), "steel", bevel=0.005)
    for s in (-1, 1):
        box((0.551 * s, -0.38, 1.0), (0.01, 0.066, 0.066), "black", bevel=0)
        for z in (0.88, 1.08):
            cyl((0.07 * s, -0.045, z), 0.013, 0.014, "dark", axis="Y", seg=6, bevel=0)
    for k, (x, dx, dz) in enumerate(((-0.44, -0.55, -0.42), (0.0, 0.0, -0.55), (0.44, 0.55, -0.42))):
        cyl((x, -0.38, 0.955), 0.03, 0.03, "dark", seg=8, bevel=0)
        bullet_camera(k, x, -0.38, 0.925, dx, dz)
    # two domes, for what the three might miss, and an aerial to tell somebody
    for x in (-0.22, 0.22):
        cyl((x, -0.38, 0.945), 0.075, 0.05, "white", seg=14, r2=0.06, bevel=0)
        sphere((x, -0.38, 0.92), 0.06, "window", seg=10)
    limb((0.33, -0.38, 1.02), (0.33, -0.38, 1.3), 0.008, "black", seg=5, joint=False)
    box((-0.3, -0.38, 1.085), (0.2, 0.12, 0.11), "white", bevel=0.01)
    box((-0.3, -0.443, 1.085), (0.06, 0.006, 0.02), "glow_green", bevel=0)
    tube([(-0.2, -0.38, 1.08), (-0.12, -0.36, 1.12), (-0.05, -0.2, 1.06), (-0.04, -0.03, 1.12), (-0.04, 0, 1.2)], 0.009, "black", sides=4)
    # why
    box((0, -0.02, 0.24), (1.5, 0.03, 0.48), "dressing_teal", bevel=0.006)
    for sx in (-0.7, 0.7):
        for z in (0.05, 0.43):
            cyl((sx, -0.037, z), 0.013, 0.01, "steel", axis="Y", seg=6, bevel=0)
    words("FOR YOUR", 0, 0.345, 0.17, "white", "plain", -0.042, fine=2)
    words("EXPERIENCE", 0, 0.145, 0.2, "white", "plain", -0.042, 1.3, fine=2)


def wall_lease():
    # board: along Y from 0.2 to 1.3 off the wall, 0 to 1.5 m up; a bracket over it
    y0, y1, h = -0.16, -1.36, 1.36
    mid, w = (y0 + y1) / 2, y0 - y1
    box((0, -0.015, h + 0.02), (0.12, 0.03, 0.56), "black", bevel=0.004)
    for z in (h - 0.18, h + 0.22):
        for sx in (-0.035, 0.035):
            cyl((sx, -0.036, z), 0.013, 0.014, "steel", axis="Y", seg=6, bevel=0)
    limb((0, -0.02, h + 0.12), (0, y1 - 0.06, h + 0.12), 0.024, "black", seg=8, joint=False)
    sphere((0, y1 - 0.06, h + 0.12), 0.04, "black", seg=8)
    tube([(0, -0.02, h + 0.26), (0, -0.3, h + 0.24), (0, -0.55, h + 0.125)], 0.012, "black", sides=6)
    for y in (y0 - 0.15, y1 + 0.15):
        torus((0, y, h + 0.075), 0.034, 0.007, "steel", axis="X", seg=8, sides=4)
        box((0, y, h + 0.02), (0.02, 0.05, 0.06), "steel", bevel=0)
    box((0, mid, h / 2), (0.036, w, h), "white", bevel=0.004)
    for s in (-1, 1):
        x = s * 0.018
        with kit.placed(x, mid, 0, s * math.pi / 2):
            box((0, -0.004, h - 0.31), (w - 0.06, 0.008, 0.54), "tape_red", bevel=0)
            words("TO LET", 0, h - 0.31, 0.5, "white", "narrow", -0.014, w * 0.86, fine=2)
            words("SUITS ANYONE", 0, 0.63, 0.22, "black", "narrow", -0.006, w * 0.88)
            words("WITH NO PLANS", 0, 0.41, 0.22, "black", "narrow", -0.006, w * 0.88)
            box((0, -0.004, 0.15), (w - 0.06, 0.008, 0.2), "paint_blue", bevel=0)
            words("VACANT & SONS", 0, 0.15, 0.15, "white", "narrow", -0.014, w * 0.8)


def neon(points, r, m, y, closed=False):
    tube([(p[0], y, p[-1]) for p in points], r, m, sides=6, closed=closed)


def wall_neon_agi():
    w, h = 1.5, 1.1
    box((0, -0.05, h / 2), (w, 0.05, h), "black", bevel=0.012)
    for sx in (-0.6, 0.6):
        for z in (0.15, h - 0.15):
            box((sx, -0.014, z), (0.06, 0.028, 0.06), "steel", bevel=0)
            cyl((sx * 1.13, -0.08, z + (0.09 if z > 0.5 else -0.09)), 0.014, 0.014, "steel", axis="Y", seg=8, bevel=0)
    f = -0.115
    big = 0.017
    # a frame of one tube with round corners
    a, b, q = w / 2 - 0.09, h - 0.09, 0.1
    ring = [*arc(a - q, b - q, q, q, 0, 90, 4), *arc(-a + q, b - q, q, q, 90, 180, 4), *arc(-a + q, 0.09 + q, q, q, 180, 270, 4), *arc(a - q, 0.09 + q, q, q, 270, 360, 4)]
    neon(ring, 0.011, "glow_neon", f + 0.01, True)
    # A G I *
    z0, z1 = 0.4, 0.9
    ink = "dressing_pink"
    neon([(-0.56, z0), (-0.375, z1), (-0.355, z1), (-0.17, z0)], big, ink, f)
    neon([(-0.497, z0 + 0.17), (-0.233, z0 + 0.17)], big, ink, f - 0.002)
    neon([*arc(0.115, 0.65, 0.2, 0.25, 48, 360 - 28, 14), (0.315, 0.625), (0.15, 0.625)], big, ink, f)
    neon([(0.425, z0), (0.425, z1)], big, ink, f)
    for k in range(3):
        c, s = math.cos(k * math.pi / 3 + math.pi / 2) * 0.065, math.sin(k * math.pi / 3 + math.pi / 2) * 0.065
        neon([(0.56 - c, 0.83 - s), (0.56 + c, 0.83 + s)], 0.009, "glow_white", f - 0.003 * k)
    # *soon: the tube is there whether or not it is lit
    def soon(m, r, y):
        for k in range(3):
            c, s = math.cos(k * math.pi / 3 + math.pi / 2) * 0.035, math.sin(k * math.pi / 3 + math.pi / 2) * 0.035
            neon([(0.09 - c, 0.31 - s), (0.09 + c, 0.31 + s)], r, m, y - 0.002 * k)
        neon([*arc(0.185, 0.275, 0.032, 0.029, 30, 270, 6), *arc(0.185, 0.217, 0.034, 0.029, 90, -150, 6)], r, m, y)
        for x in (0.295, 0.41):
            neon(arc(x, 0.246, 0.042, 0.058, 0, 330, 9), r, m, y, True)
        neon([(0.485, 0.19), (0.485, 0.3)], r, m, y)
        neon([(0.485, 0.265), *arc(0.525, 0.265, 0.037, 0.037, 150, 0, 5), (0.562, 0.19)], r, m, y)
    soon("rubber", 0.006, f + 0.012)
    with part("move_blink_soon", (0.33, f, 0.25)):
        soon("glow_white", 0.0085, f)
    # stand-offs that carry the tubes, and what feeds them
    for (x, z) in ((-0.51, z0 + 0.13), (-0.22, z0 + 0.13), (-0.085, 0.65), (0.2, 0.41), (0.425, z0 + 0.05), (0.425, z1 - 0.05), (-0.3, 0.09), (0.3, h - 0.09), (-0.3, h - 0.09), (0.3, 0.09)):
        limb((x, -0.07, z), (x, f + 0.004, z), 0.008, "steel", seg=5, joint=False)
    box((-0.36, -0.1, 0.24), (0.34, 0.06, 0.12), "dark", bevel=0.01)
    for (x, z) in ((-0.5, z0), (0.425, z0)):
        limb((x - 0.06 if x < 0 else x, f, z), (x - 0.06 if x < 0 else x, f + 0.05, z - 0.01), 0.02, "rubber", seg=6, joint=False)
    tube([(-0.2, -0.1, 0.24), (-0.05, -0.085, 0.2), (0.0, -0.085, 0.3), (0.2, -0.083, 0.37), (0.425, -0.085, z0 - 0.01)], 0.007, "rubber", sides=4)
    tube([(-0.53, -0.09, 0.24), (-0.6, -0.085, 0.3), (-0.6, -0.085, 0.38), (-0.56, -0.085, z0)], 0.007, "rubber", sides=4)


# ---------------------------------------------------------------- posters: drawn flat round (0, 0), w x h, in layers 6 mm apart

L1, L2, L3 = -0.006, -0.012, -0.018


def cat(x, z, s, m, y):
    disc(x, z, 0.5 * s, m, y, 12, 0.42 * s)
    for k in (-1, 1):
        pts = [(x + k * 0.46 * s, z + 0.1 * s), (x + k * 0.42 * s, z + 0.66 * s), (x + k * 0.08 * s, z + 0.36 * s)]
        patch(pts if k > 0 else pts[::-1], m, y)
        disc(x + k * 0.2 * s, z + 0.06 * s, 0.09 * s, "sticky", y - 0.006, 8)
    patch([(x - 0.06 * s, z - 0.1 * s), (x, z - 0.18 * s), (x + 0.06 * s, z - 0.1 * s)], "stucco_rose", y - 0.006)


def p_tour(w, h):
    disc(0, 0.17 * h, 0.4 * w, "dressing_orange", L1, 18)
    words("THE", 0, 0.38 * h, 0.17, "dressing_cream", "tall", L2)
    words("HUMANS", 0, 0.17 * h, 0.42, "dressing_cream", "tall", L2, w * 0.84)
    words("FAREWELL", 0, -0.2 * h, 0.23, "dressing_orange", "tall", L1, w * 0.86)
    words("TOUR", 0, -0.38 * h, 0.23, "dressing_orange", "tall", L1)


def p_cat(w, h):
    words("LOST CAT", 0, 0.38 * h, 0.26, "black", "tall", L1, w * 0.88)
    cat(0, 0.07 * h, 0.42, "black", L1)
    words("SEEN BY", 0, -0.24 * h, 0.16, "black", "tall", L1)
    words("41 CAMERAS", 0, -0.39 * h, 0.19, "tape_red", "tall", L1, w * 0.88)


def p_jobs(w, h):
    words("JOB FAIR", 0, 0.33 * h, 0.34, "black", "tall", L1, w * 0.88)
    patch([(-w / 2 + 0.03, -0.02 * h), (w / 2 - 0.03, 0.06 * h), (w / 2 - 0.03, 0.12 * h), (-w / 2 + 0.03, 0.04 * h)], "tape_red", L1)
    words("BRING", 0, -0.13 * h, 0.2, "black", "tall", L1)
    words("YOUR OWN", 0, -0.32 * h, 0.22, "black", "tall", L1, w * 0.88)


def p_opera(w, h):
    for k in (0, 2, 4):  # a curtain
        for s in (-1, 1):
            x = s * (w / 2 - 0.03 - k * 0.035)
            patch([(x - 0.012, -h * 0.33), (x + 0.012, -h * 0.33), (x + 0.012, h * 0.46), (x - 0.012, h * 0.46)], "brass", L1)
    words("OPERA", 0, 0.4 * h, 0.19, "brass", "tall", L1)
    words("THE\nBARISTA\nOF\nSEVILLE", 0, 0.0, 0.2, "dressing_cream", "tall", L1, w * 0.62)
    words("SELF-SERVICE", 0, -0.41 * h, 0.14, "brass", "tall", L1, w * 0.8)


def p_yoga(w, h):
    disc(0, 0.225 * h, 0.08, "dressing_orange", L1, 12)
    # somebody sitting very still
    patch([(-0.32, -0.05 * h), (-0.24, -0.09 * h), (0.24, -0.09 * h), (0.32, -0.05 * h), (0.24, -0.02 * h), (0.12, -0.01 * h), (0.15, 0.1 * h), (0.09, 0.145 * h),
           (-0.09, 0.145 * h), (-0.15, 0.1 * h), (-0.12, -0.01 * h), (-0.24, -0.02 * h)], "dressing_orange", L1)
    words("BREATHE IN", 0, 0.39 * h, 0.19, "dressing_cream", "tall", L1, w * 0.86)
    words("BURN OUT", 0, -0.2 * h, 0.27, "dressing_cream", "tall", L1, w * 0.86)
    words("FOUNDER YOGA", 0, -0.39 * h, 0.15, "sticky", "tall", L1, w * 0.86)


def p_vote(w, h):
    words("VOTE", 0, 0.27 * h, 0.54, "white", "tall", L1, w * 0.84, 2)
    patch([(-w / 2 + 0.05, -0.02 * h), (w / 2 - 0.05, -0.02 * h), (w / 2 - 0.05, 0.05 * h), (-w / 2 + 0.05, 0.05 * h)], "tape_red", L1)
    words("RESULTS ARE", 0, -0.17 * h, 0.21, "white", "tall", L1, w * 0.86)
    words("ALREADY IN", 0, -0.35 * h, 0.21, "white", "tall", L1, w * 0.86)


def p_code(w, h):
    words("LEARN", 0, 0.35 * h, 0.27, "black", "tall", L1)
    words("TO CODE", 0, 0.13 * h, 0.27, "black", "tall", L1, w * 0.86)
    words("{ }", 0, -0.12 * h, 0.3, "dressing_teal", "plain", L1)
    words("MONDAYS", 0, -0.37 * h, 0.19, "black", "tall", L1)
    # and the news
    a = 0.3
    c, s = math.cos(a), math.sin(a)
    patch([(u * c - v * s, u * s + v * c - 0.05) for u, v in ((-0.46, -0.1), (0.46, -0.1), (0.46, 0.1), (-0.46, 0.1))], "tape_red", L2)
    o = words("CANCELLED", 0, -0.05, 0.2, "white", "tall", L3, 0.84)
    o.rotation_euler = (math.pi / 2, -a, 0)


def p_fit(w, h):
    words("MISSING", 0, 0.36 * h, 0.28, "tape_red", "tall", L1, w * 0.86)
    patch([(-0.24, -0.04 * h), (0.24, -0.04 * h), (0.24, 0.23 * h), (-0.24, 0.23 * h)], "dressing_pigeon", L1)
    words("?", 0, 0.095 * h, 0.33, "white", "plain", L2)
    words("PRODUCT-", 0, -0.13 * h, 0.17, "black", "tall", L1)
    words("MARKET FIT", 0, -0.26 * h, 0.17, "black", "tall", L1, w * 0.86)
    words("REWARD: EQUITY", 0, -0.4 * h, 0.13, "black", "tall", L1, w * 0.86)


def on_column(r, turn):
    def bend(x, y, z):
        a = x / r + turn
        return (r - y) * math.sin(a), -(r - y) * math.cos(a), z
    return bend


def poster_column():
    r = 0.62
    cyl((0, 0, 0.09), 0.7, 0.18, "stone", seg=24, bevel=0.015)
    cyl((0, 0, 0.27), 0.66, 0.2, "paint_green", r2=0.64, seg=24, bevel=0)
    cyl((0, 0, 1.66), r, 2.6, "dressing_pigeon", seg=24, bevel=0)
    # the crown: a moulding, a drum with a band, a dome, a knob
    for z, d, a, b in ((2.99, 0.08, 0.64, 0.7), (3.06, 0.06, 0.7, 0.7), (3.12, 0.06, 0.66, 0.62), (3.23, 0.16, 0.6, 0.6)):
        cyl((0, 0, z), a, d, "paint_green", r2=b, seg=24, bevel=0)
    cyl((0, 0, 3.3), 0.63, 0.03, "brass", seg=24, bevel=0)
    for (z, a, b, d) in ((3.35, 0.6, 0.5, 0.08), (3.42, 0.5, 0.3, 0.06), (3.465, 0.3, 0.08, 0.03)):
        cyl((0, 0, z), a, d, "paint_green", r2=b, seg=24, bevel=0)
    sphere((0, 0, 3.53), 0.07, "brass", seg=8)
    top = ((p_tour, "paint_blue"), (p_cat, "paper"), (p_vote, "dressing_teal"), (p_opera, "pipe_red"))
    low = ((p_jobs, "sticky"), (p_yoga, "case_purple"), (p_fit, "dressing_cream"), (p_code, "paper"))
    w, h = 0.86, 1.22
    for row, z, shift in ((top, 2.29, 0.0), (low, 1.03, 0.62)):
        for k, (draw, paper) in enumerate(row):
            with shaped(on_column(r, shift + k * math.tau / 4), [w * (i / 7 - 0.5) for i in range(1, 7)]):
                with kit.placed(0, 0, z + 0.02 * (-1) ** k):
                    sheet(-w / 2, w / 2, -h / 2, h / 2, paper, 7, 1, -0.008)
                    with kit.placed(0, -0.008, 0):
                        draw(w, h)
    kit.solid(-0.62, 0.62, -0.62, 0.62, 3.6)


def torn(x0, x1, z0, z1, rng, rough=0.05, sides="", step=0.13):
    """The outline of a sheet; the named sides (l, r, t, b) are torn."""
    out = []
    for name, a, b, n in (("b", (x0, z0), (x1, z0), (0, 1)), ("r", (x1, z0), (x1, z1), (-1, 0)), ("t", (x1, z1), (x0, z1), (0, -1)), ("l", (x0, z1), (x0, z0), (1, 0))):
        length = math.hypot(b[0] - a[0], b[1] - a[1])
        many = max(1, round(length / step)) if name in sides else 1
        for k in range(many):
            t = (k + (rng.uniform(-0.3, 0.3) if k else 0)) / many
            d = rng.uniform(0, rough) * (1 + 1.5 * (k % 3 == 2)) if 1 < k < many - 1 else 0
            out.append((a[0] + (b[0] - a[0]) * t + n[0] * d, a[1] + (b[1] - a[1]) * t + n[1] * d))
    return out


def poster_wall():
    rng = random.Random(11)

    def glue(x, z, w, h, m, y, sides, tilt=0.0, edge=True):
        """A sheet stuck on at (x, z); where it is torn one sees the white of the paper."""
        with kit.placed(0, y, 0):
            made = []
            line = torn(-w / 2, w / 2, -h / 2, h / 2, rng, 0.055, sides)
            c, s = math.cos(tilt), math.sin(tilt)
            put = lambda pts: [(x + u * c - v * s, z + u * s + v * c) for u, v in pts]  # noqa: E731
            made.append(patch(put(line), m, -0.006))
            if edge and sides:
                wider = [(u + (0.028 if u > 0 and "r" in sides else -0.028 if u < 0 and "l" in sides else 0) * rng.uniform(0.6, 1.0),
                          v + (0.028 if v > 0 and "t" in sides else -0.028 if v < 0 and "b" in sides else 0) * rng.uniform(0.6, 1.0)) for u, v in line]
                made.append(patch(put(wider), "paper", 0))
        return made

    # what is left of last year
    glue(-0.05, 0.95, 2.8, 1.66, "dressing_pigeon", -0.004, "lrtb", 0.01, edge=False)
    glue(-1.2, 0.42, 0.55, 0.8, "dressing_cream", -0.01, "ltb")
    glue(1.22, 1.62, 0.5, 0.7, "dressing_teal", -0.01, "rt")
    glue(1.2, 0.35, 0.56, 0.66, "sticky", -0.01, "rb", 0.03)

    words("SOLD OUT", 1.19, 1.7, 0.14, "dressing_cream", "tall", -0.022)
    words("10X", 1.24, 0.3, 0.3, "black", "tall", -0.022)
    words("SUMMER FAIR", 0.35, 0.3, 0.2, "dressing_cream", "tall", -0.016)

    def on(x, z, y, draw, w, h, tilt=0.0):
        """The print on a sheet: flat, turned like the sheet."""
        before = set(Ctx.collection.objects)
        draw(w, h)
        bpy.context.view_layer.update()
        m = Matrix.Translation((x, y, z)) @ Matrix.Rotation(-tilt, 4, "Y")
        for o in Ctx.collection.objects:
            if o not in before:
                o.matrix_world = m @ o.matrix_world

    def hiring(w, h):
        words("WE ARE", 0, 0.27 * h, 0.36, "white", "tall", L1, w * 0.86, 2)
        words("HIRING", 0, -0.06 * h, 0.42, "white", "tall", L1, w * 0.86, 2)
        words("APPLY WITHIN", 0.1, -0.35 * h, 0.15, "white", "tall", L1)

    def were(w, h):
        words("WERE", 0, 0, 0.27, "black", "tall", L1, w * 0.86, 2)

    def kettle(w, h):
        words("DISRUPT", 0, 0.36 * h, 0.25, "black", "tall", L1, w * 0.86)
        # a kettle that has not asked for this
        patch([(-0.2, -0.12 * h), (0.2, -0.12 * h), (0.13, 0.14 * h), (-0.13, 0.14 * h)], "black", L1)
        patch([(0.16, 0.0), (0.33, 0.12 * h), (0.29, 0.14 * h), (0.13, 0.07 * h)], "black", L1)
        disc(0, 0.17 * h, 0.035, "black", L1, 8)
        tube([(-0.17, L1, -0.06 * h), (-0.29, L1, -0.04 * h), (-0.29, L1, 0.1 * h), (-0.13, L1, 0.12 * h)], 0.012, "black", sides=4)
        words("THE", 0, -0.2 * h, 0.13, "black", "tall", L1)
        words("KETTLE", 0, -0.36 * h, 0.27, "black", "tall", L1, w * 0.86)

    def space(w, h):
        words("THIS WALL", 0, 0.33 * h, 0.2, "white", "narrow", L1, w * 0.86)
        words("LEARNS", 0, 0.1 * h, 0.26, "sticky", "narrow", L1, w * 0.86)
        words("FROM YOU", 0, -0.13 * h, 0.2, "white", "narrow", L1, w * 0.86)

    # the same two pasted again and again, the newest on top
    glue(-1.0, 1.28, 0.82, 1.14, "dressing_orange", -0.018, "lb", -0.02)
    on(-1.0, 1.28, -0.024, kettle, 0.82, 1.14, -0.02)
    glue(1.0, 0.98, 0.82, 1.14, "dressing_orange", -0.018, "r", 0.025)
    on(1.0, 0.98, -0.024, kettle, 0.82, 1.14, 0.025)
    glue(0.02, 1.12, 1.2, 1.34, "paint_blue", -0.036, "br", 0.012)
    on(0.02, 1.12, -0.042, hiring, 1.2, 1.34, 0.012)
    glue(0.27, 1.49, 0.58, 0.3, "sticky", -0.048, "", -0.07)
    on(0.27, 1.49, -0.054, were, 0.58, 0.3, -0.07)
    glue(-0.72, 0.38, 0.9, 0.7, "black", -0.05, "lb", 0.03)
    on(-0.72, 0.38, -0.056, space, 0.9, 0.7, 0.03)


# ---------------------------------------------------------------- in the air and on the ground

def drone_parcel():
    z = 0.5
    # the parcel in its claws
    box((0, 0, 0.14), (0.36, 0.28, 0.28), "cardboard", bevel=0.008)
    box((0, 0, 0.14), (0.05, 0.286, 0.286), "dressing_cream", bevel=0)
    words("SORRY WE", -0.1, 0.175, 0.045, "black", "plain", -0.147, 0.12)
    words("MISSED YOU", -0.1, 0.125, 0.045, "black", "plain", -0.147, 0.12)
    for s in (-1, 1):
        tube([(0.12 * s, 0, z - 0.05), (0.2 * s, 0, 0.34), (0.2 * s, 0, 0.12), (0.17 * s, 0, 0.1)], 0.011, "dark", sides=5)
        box((0.192 * s, 0, 0.15), (0.012, 0.14, 0.06), "rubber", bevel=0)
    # the body: a shell, a dark belly, a face
    sphere((0, 0, z), 0.17, "white", scale=(0.95, 1.2, 0.45), seg=14)
    box((0, 0, z - 0.045), (0.2, 0.28, 0.06), "dark", bevel=0.015)
    box((0, 0.02, z + 0.075), (0.09, 0.14, 0.012), "dressing_teal", bevel=0)
    limb((0, -0.17, z - 0.03), (0, -0.215, z - 0.045), 0.036, "black", seg=10, joint=False)
    limb((0, -0.21, z - 0.044), (0, -0.219, z - 0.046), 0.02, "window", seg=8, joint=False)
    for s in (-1, 1):
        box((0.06 * s, -0.185, z + 0.015), (0.035, 0.012, 0.012), "glow_cyan", bevel=0)
        # skids
        tube([(0.08 * s, -0.1, z - 0.05), (0.24 * s, -0.17, 0.34)], 0.008, "dark", sides=4)
        tube([(0.08 * s, 0.1, z - 0.05), (0.24 * s, 0.17, 0.34)], 0.008, "dark", sides=4)
        tube([(0.24 * s, -0.24, 0.35), (0.24 * s, -0.2, 0.335), (0.24 * s, 0.2, 0.335), (0.24 * s, 0.24, 0.35)], 0.011, "rubber", sides=5)
    k = 0
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = 0.29 * sx, 0.29 * sy
            limb((0.08 * sx, 0.1 * sy, z), (x, y, z + 0.03), 0.018, "dark", seg=6, joint=False)
            cyl((x, y, z + 0.035), 0.032, 0.06, "steel", seg=10, bevel=0)
            torus((x, y, z + 0.075), 0.158, 0.008, "white", seg=20, sides=4)
            for a in (math.atan2(sy, sx), math.atan2(sy, sx) + math.pi / 2, math.atan2(sy, sx) - math.pi / 2):
                limb((x + 0.03 * math.cos(a), y + 0.03 * math.sin(a), z + 0.04), (x + 0.158 * math.cos(a), y + 0.158 * math.sin(a), z + 0.072), 0.006, "dark", seg=4, joint=False)
            sphere((x + 0.028 * sx, y + 0.028 * sy, z + 0.01), 0.013, "glow_red" if sx < 0 else "glow_green", seg=6)
            with part(f"move_turn_rotor_{k}", (x, y, z + 0.08)):
                cyl((x, y, z + 0.082), 0.017, 0.03, "black", seg=8, bevel=0)
                a = 0.5 + k * 0.7
                for s in (0, math.pi):
                    c, n = math.cos(a + s), math.sin(a + s)
                    mesh([(x + u * c - v * n, y + u * n + v * c, z + 0.086 + t) for u, v, t in ((0.01, -0.01, 0), (0.05, -0.02, -0.004), (0.142, -0.009, 0), (0.145, 0.006, 0.003), (0.05, 0.014, 0.008), (0.01, 0.01, 0.004))],
                         [(0, 1, 2, 3, 4, 5)], "black")
            k += 1


def pigeon(k, x, y, turn, pose, coat="dressing_pigeon", nods=False):
    """A pigeon 0.32 m long with its feet at (x, y). pose: how far its head is down, from 0 (looking about) to 1 (pecking)."""
    c, s = math.cos(turn), math.sin(turn)
    tip = 0.10 + 0.32 * pose  # the whole bird leans when it pecks

    def at(u, f, z):
        """From the bird's own left, front and up to the street's."""
        f, z = f * math.cos(tip) + (z - 0.12) * math.sin(tip), 0.12 + (z - 0.12) * math.cos(tip) - f * math.sin(tip)
        return x + u * c + f * s, y + u * s - f * c, z

    def body(rings, m, seg=8):
        v = [at(rx * math.cos(j * math.tau / seg), f, z + rz * math.sin(j * math.tau / seg)) for f, z, rx, rz in rings for j in range(seg)]
        n = len(rings)
        faces = [(i * seg + j, (i + 1) * seg + j, (i + 1) * seg + (j + 1) % seg, i * seg + (j + 1) % seg) for i in range(n - 1) for j in range(seg)]
        faces += [tuple(range(seg)), tuple(reversed(range((n - 1) * seg, n * seg)))]
        mesh(v, faces, m, True)

    dark = coat if coat in ("leather", "plaster") else "black"
    # tail, belly, breast
    body([(-0.13, 0.13, 0.022, 0.012), (-0.085, 0.132, 0.045, 0.034), (-0.02, 0.13, 0.06, 0.054), (0.045, 0.135, 0.057, 0.056), (0.085, 0.15, 0.04, 0.044), (0.105, 0.165, 0.022, 0.025)], coat)
    mesh([at(*p) for p in ((-0.016, -0.1, 0.14), (0.016, -0.1, 0.14), (0.034, -0.2, 0.122), (-0.034, -0.2, 0.122), (0, -0.1, 0.122))], [(0, 1, 2, 3), (4, 3, 2), (0, 3, 4), (1, 4, 2)], coat)
    mesh([at(*p) for p in ((-0.0325, -0.18, 0.1325), (0.0325, -0.18, 0.1325), (0.036, -0.206, 0.127), (-0.036, -0.206, 0.127))], [(0, 1, 2, 3)], dark)
    for q in (-1, 1):
        # a folded wing: shoulder, back edge, tip over the tail; with two bars
        w = [(0.05, 0.06, 0.158), (0.064, 0.03, 0.125), (0.066, -0.05, 0.122), (0.03, -0.165, 0.137), (0.03, -0.06, 0.182), (0.036, 0.03, 0.187), (0.071, -0.01, 0.152)]
        mesh([at(q * a, b, d) for a, b, d in w], [t if q > 0 else t[::-1] for t in ((0, 1, 6), (1, 2, 6), (2, 3, 6), (3, 4, 6), (4, 5, 6), (5, 0, 6))], coat, True)
        for b in (-0.035, -0.065):
            mesh([at(q * a, b + e, d) for a, e, d in ((0.0725, 0.0, 0.129), (0.0715, -0.014, 0.129), (0.058, -0.03, 0.166), (0.058, -0.014, 0.168))], [(0, 1, 2, 3)], dark)
        mesh([at(q * a, b, d) for a, b, d in ((0.04, -0.15, 0.142), (0.05, -0.1, 0.133), (0.044, -0.1, 0.155), (0.02, -0.19, 0.139))], [(0, 1, 2), (0, 2, 3)], dark)
        # a pink leg, its three toes
        hip = at(q * 0.024, 0.0, 0.095)
        step = 0.02 * q if pose < 0.4 else 0
        fx, fy = x + q * 0.026 * c + step * s, y + q * 0.026 * s - step * c
        tube([hip, (fx, fy, 0.004)], 0.0055, "stucco_rose", sides=4)
        for a in (-0.5, 0.0, 0.5, math.pi):
            g = turn + a
            tube([(fx, fy, 0.006), (fx + 0.032 * math.sin(g), fy - 0.032 * math.cos(g), 0.004)], 0.0045, "stucco_rose", sides=3)

    def head():
        drop, reach = 0.125 * pose, 0.055 * pose
        f, z = 0.112 + reach, 0.262 - drop
        body([(0.066, 0.156, 0.052, 0.052), (0.088 + 0.3 * reach, 0.195 - 0.35 * drop, 0.032, 0.03), (0.1 + 0.7 * reach, 0.232 - 0.75 * drop, 0.022, 0.02)], "dressing_sheen" if coat != "plaster" else coat)
        sphere(at(0, f, z), 0.027, coat, scale=(0.95, 1.1, 1), seg=8)
        v = [at(*p) for p in ((-0.009, f + 0.02, z + 0.004), (0.009, f + 0.02, z + 0.004), (0, f + 0.02, z - 0.012), (0, f + 0.055, z - 0.01 - 0.01 * pose))]
        mesh(v, [(0, 1, 3), (1, 2, 3), (2, 0, 3)], "black")
        mesh([at(*p) for p in ((-0.008, f + 0.022, z + 0.008), (0.008, f + 0.022, z + 0.008), (0, f + 0.036, z + 0.002))], [(0, 1, 2)], "white")
        for q in (-1, 1):
            sphere(at(q * 0.0225, f + 0.008, z + 0.006), 0.0065, "dressing_orange", seg=5)

    if nods:
        with part(f"move_nod_pigeon_{k}", at(0, 0.075, 0.165)):
            head()
    else:
        head()


def pigeons():
    flock = ((-0.55, -0.35, 0.15, 1.0, "dressing_pigeon", True), (0.1, -0.62, -0.35, 0.85, "dressing_pigeon", True), (0.62, -0.2, -1.3, 0.0, "plaster", False),
             (-0.15, 0.1, 0.9, 0.1, "dressing_pigeon", False), (0.42, 0.45, 3.0, 0.9, "leather", True), (-0.8, 0.5, 2.0, 0.0, "dressing_pigeon", False),
             (1.05, 0.62, -2.2, 0.35, "dressing_pigeon", False))
    for k, (x, y, turn, pose, coat, nods) in enumerate(flock):
        pigeon(k, x, y, turn, pose, coat, nods)
    # what they came for
    rng = random.Random(3)
    for _ in range(9):
        a, r = rng.uniform(0, math.tau), rng.uniform(0.05, 0.5)
        box((-0.1 + r * math.cos(a), -0.5 + 0.5 * r * math.sin(a), 0.006), (0.02, 0.014, 0.012), "dressing_cream", bevel=0, rot=(0, 0, a))


# ---------------------------------------------------------------- on the roof

def aerial(x, y, h, turn, rods=7):
    """An old television aerial on a mast."""
    limb((x, y, 0), (x, y, h), 0.02, "steel", seg=6, joint=False)
    box((x, y, 0.04), (0.3, 0.3, 0.08), "concrete", bevel=0)
    c, s = math.cos(turn), math.sin(turn)
    limb((x - 0.6 * c, y - 0.6 * s, h - 0.08), (x + 0.6 * c, y + 0.6 * s, h - 0.08), 0.012, "steel", seg=4, joint=False)
    for k in range(rods):
        u, half = -0.55 + 1.1 * k / (rods - 1), 0.42 - 0.035 * k
        a, b = x + u * c, y + u * s
        limb((a + half * s, b - half * c, h - 0.065), (a - half * s, b + half * c, h - 0.065), 0.006, "steel", seg=4, joint=False)


def staves(x, y, z, r0, r1, h, seg=18):
    """The side of a barrel. It brings its own texture coordinates, so that the planks stand upright."""
    v = [(x + r * math.cos(k * math.tau / seg), y + r * math.sin(k * math.tau / seg), zz) for r, zz in ((r0, z), (r1, z + h)) for k in range(seg)]
    o = mesh(v, [(k, (k + 1) % seg, seg + (k + 1) % seg, seg + k) for k in range(seg)], "planks", True)
    uv = o.data.uv_layers.new(name="UVMap")
    for k in range(seg):
        a, b = k * math.tau * r0 / seg / 2, (k + 1) * math.tau * r0 / seg / 2
        for j, c in enumerate(((0, a), (0, b), (h / 2, b), (h / 2, a))):
            uv.data[4 * k + j].uv = c
    o["finished"] = True


def water_tank(x, y, r=0.85, legs=1.3, h=1.7):
    """A wooden tank on steel legs, as old as the roof it stands on."""
    q = r * 0.68
    for sx in (-1, 1):
        for sy in (-1, 1):
            box((x + q * sx, y + q * sy, legs / 2), (0.08, 0.08, legs), "dark", bevel=0)
            box((x + q * sx, y + q * sy, 0.03), (0.22, 0.22, 0.06), "concrete", bevel=0)
        limb((x + q * sx, y - q, 0.15), (x + q * sx, y + q, legs - 0.15), 0.014, "dark", seg=4, joint=False)
        limb((x + q * sx, y + q, 0.15), (x + q * sx, y - q, legs - 0.15), 0.014, "dark", seg=4, joint=False)
        limb((x - q, y + q * sx, 0.15), (x + q, y + q * sx, legs - 0.15), 0.014, "dark", seg=4, joint=False)
        limb((x + q, y + q * sx, 0.15), (x - q, y + q * sx, legs - 0.15), 0.014, "dark", seg=4, joint=False)
        box((x, y + q * sx, legs + 0.05), (2 * r, 0.1, 0.12), "dark", bevel=0)
    for k in range(5):
        box((x - r * 0.8 + k * r * 0.4, y, legs + 0.14), (0.14, 2 * r * (0.72 if k in (0, 4) else 1), 0.07), "wood", bevel=0)
    z = legs + 0.18
    staves(x, y, z, r, r * 0.96, h)
    for t in (0.06, 0.2, 0.37, 0.58, 0.85):
        cyl((x, y, z + h * t), r * (1.012 - 0.04 * t), 0.035, "steel", seg=18, bevel=0, caps=False)
    cyl((x, y, z + h + 0.03), r * 1.08, 0.06, "dark", seg=18, bevel=0)
    cyl((x, y, z + h + 0.3), r * 1.06, 0.5, "dark", r2=0.06, seg=18, bevel=0)
    sphere((x, y, z + h + 0.56), 0.07, "dark", seg=6)
    # the way up, and the way out
    for s in (-1, 1):
        limb((x + 0.17 * s, y - r - 0.1, 0), (x + 0.17 * s, y - r - 0.1, z + h), 0.014, "steel", seg=4, joint=False)
    for k in range(int((z + h) / 0.32)):
        box((x, y - r - 0.1, 0.25 + k * 0.32), (0.34, 0.02, 0.02), "steel", bevel=0)
    limb((x, y, 0), (x, y, z), 0.06, "steel", seg=8, joint=False)


def roof_clutter():
    water_tank(-1.4, 0.75)
    # an air handler and its duct
    box((1.2, 1.1, 0.12), (1.5, 1.0, 0.12), "dark", bevel=0)
    box((1.2, 1.1, 0.65), (1.4, 0.9, 0.94), "cladding", bevel=0.015)
    box((1.2, 1.1, 1.14), (1.46, 0.96, 0.05), "steel", bevel=0)
    box((1.05, 0.645, 0.68), (0.9, 0.02, 0.66), "black", bevel=0)
    for k in range(7):
        box((1.05, 0.63, 0.42 + k * 0.09), (0.88, 0.05, 0.02), "steel", bevel=0, rot=(0.6, 0, 0))
    cyl((1.2, 1.1, 1.2), 0.34, 0.1, "dark", seg=16, bevel=0)
    for k in range(4):
        box((1.2, 1.1, 1.258), (0.66, 0.02, 0.012), "steel", bevel=0, rot=(0, 0, k * math.pi / 4))
    box((2.12, 1.1, 0.5), (0.46, 0.4, 0.4), "steel", bevel=0)
    box((2.2, 0.0, 0.5), (0.36, 2.0, 0.4), "steel", bevel=0)
    for y in (-0.6, 0.2):
        box((2.2, y, 0.5), (0.41, 0.04, 0.45), "steel", bevel=0)
        box((2.2, y, 0.15), (0.3, 0.06, 0.3), "dark", bevel=0)
    cyl((2.2, -0.8, 0.16), 0.17, 0.32, "steel", seg=10, bevel=0)
    # a ventilator that turns in the wind, two cowls, a bent pipe, a hatch
    x, y = 0.55, -0.7
    cyl((x, y, 0.3), 0.15, 0.6, "steel", seg=12, bevel=0)
    with part("move_turn_ventilator", (x, y, 0.75)):
        cyl((x, y, 0.64), 0.2, 0.05, "steel", seg=12, bevel=0)
        for k in range(10):
            a = k * math.tau / 10
            box((x + 0.19 * math.cos(a), y + 0.19 * math.sin(a), 0.76), (0.09, 0.012, 0.22), "steel", bevel=0, rot=(0, 0, a + 0.8))
        cyl((x, y, 0.76), 0.13, 0.2, "black", seg=8, bevel=0)
        cyl((x, y, 0.92), 0.22, 0.11, "steel", r2=0.05, seg=12, bevel=0)
    for (x, y, h) in ((1.3, -1.35, 0.75), (1.62, -1.1, 0.5)):
        cyl((x, y, h / 2), 0.07, h, "steel", seg=8, bevel=0)
        cyl((x, y, h + 0.06), 0.14, 0.1, "dark", r2=0.04, seg=10, bevel=0)
    tube([(0.1, -1.6, 0), (0.1, -1.6, 0.5), (0.1, -1.66, 0.62), (0.1, -1.78, 0.62), (0.1, -1.84, 0.5)], 0.06, "white", sides=8)
    cyl((0.1, -1.838, 0.505), 0.052, 0.01, "black", seg=8, bevel=0)
    box((-1.5, -1.35, 0.16), (1.0, 0.8, 0.32), "concrete", bevel=0)
    box((-1.5, -1.35, 0.36), (1.1, 0.9, 0.07), "steel", bevel=0.01)
    box((-1.5, -1.83, 0.33), (0.16, 0.03, 0.06), "dark", bevel=0)
    # aerials, a dish, and the cable nobody dares to remove
    aerial(0.1, 1.75, 3.0, 0.7)
    aerial(-0.45, -1.0, 2.1, 2.4, 6)
    dish_shape((0.75, -1.72, 0.75), (-0.5, -1, 0.5), 0.3, "white", seg=12)
    limb((0.75, -1.7, 0), (0.75, -1.7, 0.75), 0.025, "steel", seg=6, joint=False)
    limb((0.75, -1.72, 0.5), (0.58, -2.0, 0.78), 0.01, "steel", seg=4, joint=False)
    sphere((0.58, -2.0, 0.79), 0.035, "dark", seg=6)
    box((0.75, -1.7, 0.04), (0.3, 0.3, 0.08), "concrete", bevel=0)
    tube([(0.75, -1.66, 0.3), (0.72, -1.5, 0.02), (0.3, -1.25, 0.02), (-0.2, -1.05, 0.02), (-0.45, -0.97, 0.3)], 0.01, "black", sides=4)
    kit.solid(-2.15, -0.65, -0.25, 1.5, 2.2)
    kit.solid(0.45, 1.98, 0.6, 1.6, 1.3)
    kit.solid(1.98, 2.42, -1.0, 1.32, 0.75)
    kit.solid(-2.05, -0.95, -1.82, -0.9, 0.4)
    kit.solid(0.33, 0.77, -0.92, -0.48, 0.98)


MODELS = {
    "row_string_lights": ("Warm bulbs on a sagging cable across a street 16 m wide (along Y), 6.2 to 7.5 m up", string_lights),
    "row_bunting": ("A line of small coloured flags across a street 16 m wide (along Y), 6.1 to 7.5 m up", bunting),
    **{f"row_banner_{k}": (f"A cloth banner across a street 16 m wide (along Y), 6 m up, words on both sides: \"{b[0]}\", \"{b[1]}\" (funding round {k})",
                           (lambda k=k: banner(k))) for k, b in enumerate(BANNERS)},
    "wall_ac": ("An air-conditioning unit on two brackets, 0.9 m wide, for a wall", wall_ac),
    "wall_dish": ("A satellite dish, 0.7 m across, on a bent pipe, for a wall", wall_dish),
    "wall_camera": ("Three nodding security cameras and two domes on a rail, over a sign \"FOR YOUR EXPERIENCE\", for a wall", wall_camera),
    "wall_lease": ("An estate agent's board at right angles to a wall, words on both sides: \"TO LET: SUITS ANYONE WITH NO PLANS\"", wall_lease),
    "wall_neon_agi": ("A neon sign 1.5 x 1.1 m for a wall or a window: \"AGI*\", and small, blinking, \"*soon\"", wall_neon_agi),
    "poster_column": ("A round advertising column, 3.6 m tall, with eight different satirical posters", poster_column),
    "poster_wall": ("Torn posters pasted over each other, 3 x 2 m, for a bare wall: \"WE WERE HIRING\", \"DISRUPT THE KETTLE\"", poster_wall),
    "drone_parcel": ("A delivery drone with four turning rotors, 0.9 m across, carrying a parcel", drone_parcel),
    "pigeons": ("Seven pigeons on the ground, three of them pecking at crumbs", pigeons),
    "roof_clutter": ("For a flat roof, 5 x 4 m: a wooden water tank, an air handler, vents, two aerials and a dish", roof_clutter),
}
