"""Modelling helpers for build.py: bevelled boxes, cylinders, limbs, pipes, people and desks.

Blender is Z-up. A model is built around the origin with its front (the building's output side) towards
-Y; build.py turns it to glTF's convention (front towards -Z) on export. Units are metres.

What the game moves is made inside `with part("move_...", pivot):`. It becomes a node of its own that
turns around its pivot; `crates/client/src/motion.rs` names those nodes and decides how each one moves.
"""
import math
from contextlib import contextmanager

import bpy  # noqa: I001 (bpy must come first: it makes bmesh importable)
import bmesh
from mathutils import Vector

BEVEL = 0.05


class Ctx:
    """Where new objects go, and how materials are looked up (set by build.py)."""

    collection = None
    material = None  # key -> bpy material
    part = None  # the moving part new objects belong to
    parts = {}  # moving part -> (pivot, the part it is attached to, whether it is turned around)
    lift = 0.0  # height of the floor things are put on
    about = None  # (x, y) that things are turned around, to face +Y


@contextmanager
def on_floor(z):
    """What is made inside stands on a floor at height z."""
    before = Ctx.lift
    Ctx.lift = before + z
    yield
    Ctx.lift = before


@contextmanager
def part(name, pivot):
    """What is made inside moves by itself, around `pivot`. Parts can be nested: a hand on an arm."""
    assert name.startswith("move_") and name not in Ctx.parts, name
    outer = Ctx.part
    p = Vector(pivot) + Vector((0, 0, Ctx.lift))
    if Ctx.about:
        p = Vector((2 * Ctx.about[0] - p.x, 2 * Ctx.about[1] - p.y, p.z))
    Ctx.parts[name] = (p, outer, Ctx.about is not None)
    Ctx.part = name
    yield
    Ctx.part = outer


@contextmanager
def turned(x, y):
    """What is made inside is turned half around (x, y): it faces the back, +Y."""
    Ctx.about = (x, y)
    yield
    Ctx.about = None


def _own(obj):
    obj.location.z += Ctx.lift
    if Ctx.about:
        obj["about"] = Ctx.about
    if Ctx.part:
        obj["part"] = Ctx.part


def _link(obj, m, bevel=BEVEL, smooth=False):
    Ctx.collection.objects.link(obj)
    _own(obj)
    obj.data.materials.append(Ctx.material(m))
    if bevel > 0:
        mod = obj.modifiers.new("bev", "BEVEL")
        mod.width = bevel
        mod.segments = 2
        mod.limit_method = "ANGLE"
    if smooth:
        for p in obj.data.polygons:
            p.use_smooth = True
    return obj


def _obj(bm, name):
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    return bpy.data.objects.new(name, me)


def box(c, s, m, bevel=BEVEL, rot=None):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(s), verts=bm.verts)
    o = _obj(bm, "box")
    o.location = c
    if rot:
        o.rotation_euler = rot
    return _link(o, m, min(bevel, min(s) * 0.3))


def cyl(c, r, d, m, axis="Z", seg=24, r2=None, bevel=None, caps=True):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=caps, segments=seg, radius1=r, radius2=r if r2 is None else r2, depth=d)
    o = _obj(bm, "cyl")
    o.location = c
    if axis == "X":
        o.rotation_euler = (0, math.pi / 2, 0)
    elif axis == "Y":
        o.rotation_euler = (math.pi / 2, 0, 0)
    bw = BEVEL * 0.5 if bevel is None else bevel
    _link(o, m, min(bw, r * 0.25, d * 0.25))
    for p in o.data.polygons:
        p.use_smooth = abs(p.normal.z) < 0.5
    return o


def sphere(c, r, m, scale=(1, 1, 1), seg=16):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=seg, v_segments=max(4, seg // 2), radius=r)
    o = _obj(bm, "sph")
    o.location = c
    o.scale = scale
    return _link(o, m, 0, smooth=True)


def limb(a, b, r, m, seg=12, joint=True):
    a, b = Vector(a), Vector(b)
    d = b - a
    o = cyl((a + b) / 2, r, d.length, m, seg=seg, bevel=0)
    o.rotation_euler = d.to_track_quat("Z", "Y").to_euler()
    if joint:
        sphere(b, r, m, seg=seg)
    return o


def loft(c, rings, m, seg=20):
    """A smooth body through oval rings (dy, z, half width, half depth), bottom to top, closed at both ends."""
    bm = bmesh.new()
    loops = []
    for (dy, z, rx, ry) in rings:
        loops.append([bm.verts.new((rx * math.cos(k * math.tau / seg), dy + ry * math.sin(k * math.tau / seg), z)) for k in range(seg)])
    for a, b in zip(loops, loops[1:]):
        for k in range(seg):
            bm.faces.new((a[k], a[(k + 1) % seg], b[(k + 1) % seg], b[k]))
    bm.faces.new(list(reversed(loops[0])))
    bm.faces.new(loops[-1])
    o = _obj(bm, "loft")
    o.location = c
    return _link(o, m, 0, smooth=True)


def taper(a, b, ra, rb, m, seg=12):
    """A limb that gets thinner from a to b, round at both ends."""
    a, b = Vector(a), Vector(b)
    d = b - a
    o = cyl((a + b) / 2, ra, d.length, m, seg=seg, r2=rb, bevel=0)
    for p in o.data.polygons:
        p.use_smooth = len(p.vertices) == 4
    o.rotation_euler = d.to_track_quat("Z", "Y").to_euler()
    sphere(a, ra, m, seg=seg)
    sphere(b, rb, m, seg=seg)
    return o


def torus(c, R, r, m, axis="Z", seg=24, sides=8):
    bm = bmesh.new()
    verts = []
    for i in range(seg):
        a = i * math.tau / seg
        for j in range(sides):
            t = j * math.tau / sides
            verts.append(bm.verts.new(((R + r * math.cos(t)) * math.cos(a), (R + r * math.cos(t)) * math.sin(a), r * math.sin(t))))
    for i in range(seg):
        for j in range(sides):
            bm.faces.new((verts[i * sides + j], verts[((i + 1) % seg) * sides + j],
                          verts[((i + 1) % seg) * sides + (j + 1) % sides], verts[i * sides + (j + 1) % sides]))
    o = _obj(bm, "torus")
    o.location = c
    if axis == "X":
        o.rotation_euler = (0, math.pi / 2, 0)
    elif axis == "Y":
        o.rotation_euler = (math.pi / 2, 0, 0)
    return _link(o, m, 0, smooth=True)


def text(body, c, size, m):
    """Raised letters on a wall facing -Y."""
    cu = bpy.data.curves.new("txt", "FONT")
    cu.body = body
    cu.size = size
    cu.extrude = 0.02
    cu.align_x = "CENTER"
    cu.align_y = "CENTER"
    o = bpy.data.objects.new("txt", cu)
    o.location = c
    o.rotation_euler = (math.pi / 2, 0, 0)
    Ctx.collection.objects.link(o)
    _own(o)
    o.data.materials.append(Ctx.material(m))
    return o


def cable(a, b, sag=0.3, n=6, r=0.015, m="black"):
    a, b = Vector(a), Vector(b)
    pts = []
    for k in range(n + 1):
        t = k / n
        p = a.lerp(b, t)
        p.z -= sag * 4 * t * (1 - t)
        pts.append(p)
    for p, q in zip(pts, pts[1:]):
        limb(p, q, r, m, seg=6, joint=False)


def flange(c, r, axis="Z", bolts=8):
    cyl(c, r * 1.6, 0.06, "steel", axis=axis, seg=20, bevel=0.01)
    for k in range(bolts):
        a = k * math.tau / bolts
        u, v = math.cos(a) * r * 1.35, math.sin(a) * r * 1.35
        p = {"Z": (c[0] + u, c[1] + v, c[2] + 0.04), "X": (c[0] + 0.04, c[1] + u, c[2] + v), "Y": (c[0] + u, c[1] - 0.04, c[2] + v)}[axis]
        cyl(p, 0.022, 0.06, "dark", axis=axis, seg=6, bevel=0)


def pipe(points, r, m="steel", flanges=True):
    pts = [Vector(p) for p in points]
    for a, b in zip(pts, pts[1:]):
        limb(a, b, r, m)
        if flanges:
            d = b - a
            axis = "X" if abs(d.x) > 0.5 * d.length else ("Y" if abs(d.y) > 0.5 * d.length else "Z")
            flange(tuple((a + b) / 2), r, axis)


def valve(c, r=0.22):
    torus(c, r, 0.025, "teal", axis="Y")
    for k in range(3):
        a = k * math.tau / 3
        limb(c, (c[0] + math.cos(a) * r, c[1], c[2] + math.sin(a) * r), 0.015, "teal", seg=6, joint=False)


def gauge(c):
    cyl(c, 0.11, 0.05, "dark", axis="Y", seg=20, bevel=0.01)
    cyl((c[0], c[1] - 0.026, c[2]), 0.09, 0.005, "white", axis="Y", seg=20, bevel=0)


def bollard(c):
    cyl((c[0], c[1], 0.45), 0.09, 0.9, "yellow", seg=16, bevel=0.02)
    cyl((c[0], c[1], 0.72), 0.095, 0.1, "black", seg=16, bevel=0)


def lamp_wall(c):
    box(c, (0.12, 0.18, 0.08), "dark", bevel=0.01)
    box((c[0], c[1] - 0.18, c[2]), (0.35, 0.3, 0.06), "dark", bevel=0.01)
    box((c[0], c[1] - 0.18, c[2] - 0.035), (0.3, 0.24, 0.01), "glow_white", bevel=0)


def drum(c, m):
    cyl((c[0], c[1], 0.45), 0.3, 0.88, m, seg=20, bevel=0.01)
    for z in (0.3, 0.6):
        cyl((c[0], c[1], z), 0.31, 0.03, m, seg=20, bevel=0)


def railing(x0, x1, y0, y1, z, m="yellow"):
    for (ax, ay, bx, by) in ((x0, y0, x1, y0), (x1, y0, x1, y1), (x1, y1, x0, y1), (x0, y1, x0, y0)):
        limb((ax, ay, z + 1.0), (bx, by, z + 1.0), 0.025, m, seg=8, joint=False)
        limb((ax, ay, z + 0.5), (bx, by, z + 0.5), 0.018, m, seg=8, joint=False)
        n = max(2, int(math.hypot(bx - ax, by - ay) / 1.2))
        for k in range(n):
            t = k / n
            x, y = ax + (bx - ax) * t, ay + (by - ay) * t
            limb((x, y, z), (x, y, z + 1.0), 0.02, m, seg=8, joint=False)


def pad(s, inset=0.2):
    box((0, 0, 0.15), (s - inset * 2, s - inset * 2, 0.3), "dark", bevel=0.04)


def hazard_edge(s, y):
    box((0, y, 0.31), (s - 0.6, 0.12, 0.02), "hazard", bevel=0)


# ---------------------------------------------------------------- people and robots

def head(x, y, z, hair="hair", cut="short"):
    """A person's head; z is the top of the neck. Moves by itself (the caller makes the part)."""
    taper((x, y + 0.01, z - 0.1), (x, y, z), 0.052, 0.048, "skin", seg=12)
    loft((x, y, z), [(-0.045, -0.035, 0.022, 0.02), (-0.03, -0.02, 0.05, 0.06), (-0.018, 0.03, 0.066, 0.083), (-0.008, 0.08, 0.074, 0.093),
                     (0.0, 0.125, 0.076, 0.096), (0.004, 0.17, 0.066, 0.084), (0.006, 0.2, 0.04, 0.052), (0.006, 0.212, 0.012, 0.016)], "skin")
    # nose, ears, eyes and brows
    loft((x, y, z), [(-0.105, 0.052, 0.014, 0.014), (-0.108, 0.062, 0.015, 0.016), (-0.1, 0.085, 0.009, 0.012), (-0.092, 0.105, 0.006, 0.008)], "skin", seg=8)
    for sx in (-1, 1):
        sphere((x + 0.076 * sx, y + 0.008, z + 0.085), 0.024, "skin", scale=(0.45, 0.8, 1.2), seg=8)
        sphere((x + 0.03 * sx, y - 0.09, z + 0.098), 0.0115, "black", scale=(1, 0.7, 1.1), seg=8)
        box((x + 0.031 * sx, y - 0.097, z + 0.122), (0.034, 0.012, 0.007), hair, bevel=0)
    box((x, y - 0.077, z + 0.028), (0.036, 0.012, 0.006), "tape_red", bevel=0)
    # hair: a shell over the top and the back of the head
    loft((x, y, z), [(0.052, 0.03, 0.062, 0.052), (0.036, 0.075, 0.08, 0.073), (0.026, 0.125, 0.084, 0.088), (0.008, 0.155, 0.084, 0.1),
                     (0.004, 0.19, 0.068, 0.084), (0.006, 0.217, 0.042, 0.054), (0.006, 0.226, 0.012, 0.016)], hair)
    if cut == "long":
        loft((x, y, z), [(0.075, -0.1, 0.05, 0.022), (0.062, -0.02, 0.078, 0.045), (0.045, 0.08, 0.086, 0.065)], hair)
    elif cut == "bun":
        sphere((x, y + 0.1, z + 0.17), 0.045, hair, seg=10)


def torso(x, y, z, shirt):
    """From the belt (z) to the shoulders, 0.55 m above it."""
    loft((x, y, z), [(0.0, -0.02, 0.15, 0.1), (0.0, 0.06, 0.15, 0.102), (0.0, 0.2, 0.158, 0.107), (0.004, 0.34, 0.182, 0.115),
                     (0.01, 0.44, 0.188, 0.105), (0.012, 0.5, 0.155, 0.082), (0.012, 0.535, 0.085, 0.062), (0.012, 0.55, 0.06, 0.055)], shirt)


def hand(c, m="skin"):
    sphere(c, 0.042, m, scale=(0.85, 1.25, 0.6), seg=10)


def seated(x, y, kind, shirt="shirt_green", who="", hair="hair", cut="short"):
    """A person or robot sitting at (x, y) facing -Y, hands on a desk 0.75 m high. The body, the head and the
    forearms move, and all of it leaves when nobody works there; `who` tells two people in one model apart."""
    human = kind == "human"
    legs = "pants" if human else "dark"
    with part(f"move_legs{who}", (x, y, 0.55)):
        for sx in (-0.1, 0.1):
            taper((x + sx, y, 0.55), (x + sx, y - 0.45, 0.55), 0.085, 0.062, legs)
            taper((x + sx, y - 0.45, 0.55), (x + sx, y - 0.48, 0.1), 0.06, 0.045, legs)
            box((x + sx, y - 0.53, 0.05), (0.1, 0.26, 0.09), "shoe" if human else "dark", bevel=0.03)
        box((x, y, 0.55), (0.32, 0.24, 0.17), legs, bevel=0.06)
    with part(f"move_body{who}", (x, y, 0.55)):
        if human:
            torso(x, y + 0.02, 0.6, shirt)
            with part(f"move_head{who}", (x, y + 0.02, 1.17)):
                head(x, y + 0.01, 1.23, hair, cut)
        else:
            box((x, y + 0.02, 0.9), (0.38, 0.24, 0.46), "white", bevel=0.06)
            box((x, y - 0.105, 0.95), (0.22, 0.02, 0.16), "black", bevel=0.01)
            with part(f"move_beacon{who}", (x, y, 0.95)):
                box((x, y - 0.117, 0.95), (0.06, 0.01, 0.06), "glow_cyan", bevel=0)
            with part(f"move_head{who}", (x, y, 1.18)):
                limb((x, y + 0.02, 1.12), (x, y, 1.24), 0.04, "dark")
                box((x, y, 1.33), (0.24, 0.22, 0.2), "white", bevel=0.05)
                box((x, y - 0.108, 1.34), (0.2, 0.012, 0.09), "black", bevel=0.004)
                with part(f"move_eyes{who}", (x, y - 0.112, 1.34)):
                    for sx in (-0.05, 0.05):
                        box((x + sx, y - 0.116, 1.34), (0.05, 0.008, 0.05), "glow_cyan", bevel=0)
                limb((x + 0.07, y + 0.02, 1.43), (x + 0.07, y + 0.02, 1.62), 0.008, "dark", seg=6, joint=False)
                sphere((x + 0.07, y + 0.02, 1.63), 0.022, "glow_red", seg=8)
        for sx, side in ((-1, "l"), (1, "r")):
            sh = (x + 0.19 * sx, y + 0.025, 1.05)
            el = (x + 0.25 * sx, y - 0.1, 0.83)
            ha = (x + 0.11 * sx, y - 0.39, 0.805)
            taper(sh, el, 0.062 if human else 0.045, 0.047 if human else 0.045, shirt if human else "white")
            with part(f"move_arm_{side}{who}", el):
                taper(el, ha, 0.04, 0.03, "skin" if human else "dark")
                if human:
                    taper(el, Vector(el).lerp(Vector(ha), 0.3), 0.049, 0.046, shirt)
                hand((ha[0], ha[1] - 0.03, ha[2]), "skin" if human else "steel")


def monitor(x, y, z, glow, who="", w=0.62, h=0.37, facing=1):
    """A screen that is dark until its machine works; then lines appear on it as the work gets done.
    (x, y, z) is the middle of its case; it faces +Y (towards who sits behind the desk), or -Y with facing=-1."""
    box((x, y, z), (w, 0.03, h), "black", bevel=0.008)
    f = y + 0.0165 * facing
    sw, sh = w - 0.04, h - 0.04
    with part(f"move_screen{who}", (x, f, z)):
        box((x, f, z), (sw, 0.002, sh), "screen_" + glow, bevel=0)
    widths = (0.55, 0.8, 0.4, 0.7, 0.6, 0.3)
    step = sh / (len(widths) + 1)
    for k, share in enumerate(widths):
        lw = (sw - 0.06) * share
        # lines start at the reader's left
        cx = x + ((sw - 0.06) / 2 - lw / 2) * facing
        lz = z + sh / 2 - (k + 1) * step
        with part(f"move_line_{k}{who}", (cx, f, lz)):
            box((cx, f + 0.002 * facing, lz), (lw, 0.002, step * 0.42), "glow_" + glow, bevel=0)


def desk(worker, shirt="shirt_green", top="white", hair="hair", cut="short"):
    """A 4 m cubicle: carpet, side and back panels, a desk at the front, a chair and a worker."""
    box((0, 0, 0.02), (3.7, 3.7, 0.04), "carpet", bevel=0.01)
    for (cx, cy, sx, sy) in ((-1.8, 0.4, 0.06, 2.6), (1.8, 0.4, 0.06, 2.6), (0, 1.7, 3.6, 0.06)):
        box((cx, cy, 0.65), (sx, sy, 1.3), "fabric", bevel=0.02)
        box((cx, cy, 1.32), (sx + 0.03, sy + 0.03, 0.04), "dark", bevel=0.01)
    box((0, -0.45, 0.735), (1.6, 0.8, 0.04), top, bevel=0.01)
    for sx in (-0.75, 0.75):
        box((sx, -0.45, 0.36), (0.05, 0.7, 0.72), "dark", bevel=0.01)
    box((0, -0.78, 0.45), (1.45, 0.02, 0.4), "dark", bevel=0.005)
    # monitor, keyboard, mug, chair
    box((0, -0.72, 0.76), (0.22, 0.16, 0.015), "dark", bevel=0.005)
    box((0, -0.72, 0.9), (0.04, 0.03, 0.28), "dark", bevel=0.005)
    monitor(0, -0.70, 1.08, "cyan" if worker == "human" else "green")
    box((0, -0.33, 0.765), (0.44, 0.15, 0.02), "dark", bevel=0.004)
    cyl((0, 0.15, 0.45), 0.24, 0.07, "chair", seg=20, bevel=0.02)
    box((0, 0.42, 0.85), (0.42, 0.06, 0.55), "chair", bevel=0.03)
    cyl((0, 0.15, 0.25), 0.03, 0.4, "steel", seg=10, bevel=0)
    for k in range(5):
        a = k * math.tau / 5
        box((0.15 * math.sin(a), 0.15 + 0.15 * math.cos(a), 0.06), (0.04, 0.3, 0.03), "chair", bevel=0.01, rot=(0, 0, -a))
    seated(0, 0.12, worker, shirt, hair=hair, cut=cut)


def standing(x, y, shirt="shirt_green", arm_up=False, hair="hair", cut="short", carry=None):
    """A person standing at (x, y), facing -Y. The body sways around the feet and the head
    turns. `arm_up`: the right arm writes on a board. `carry`: a box, a laptop or a mug."""
    for sx in (-0.1, 0.1):
        box((x + sx, y - 0.05, 0.05), (0.1, 0.27, 0.09), "shoe", bevel=0.03)
    with part("move_body", (x, y, 0.08)):
        for sx in (-1, 1):
            taper((x + 0.085 * sx, y, 0.9), (x + 0.1 * sx, y - 0.02, 0.5), 0.088, 0.062, "pants")
            taper((x + 0.1 * sx, y - 0.02, 0.5), (x + 0.1 * sx, y, 0.1), 0.06, 0.045, "pants")
        box((x, y, 0.95), (0.32, 0.22, 0.17), "pants", bevel=0.06)
        torso(x, y, 1.0, shirt)
        with part("move_head", (x, y, 1.57)):
            head(x, y - 0.01, 1.63, hair, cut)
        for sx in (-1, 1):
            sh = (x + 0.19 * sx, y + 0.005, 1.45)
            if arm_up and sx > 0:
                with part("move_arm_up", sh):
                    taper(sh, (x + 0.33, y - 0.18, 1.56), 0.062, 0.047, shirt)
                    taper((x + 0.33, y - 0.18, 1.56), (x + 0.32, y - 0.4, 1.72), 0.04, 0.03, "skin")
                    hand((x + 0.32, y - 0.43, 1.74))
                    limb((x + 0.32, y - 0.42, 1.72), (x + 0.32, y - 0.52, 1.79), 0.01, "red", seg=6, joint=False)
                continue
            if carry == "box":
                el, ha = (x + 0.26 * sx, y - 0.06, 1.18), (x + 0.2 * sx, y - 0.31, 1.08)
            elif carry and sx > 0:
                el, ha = (x + 0.25, y - 0.04, 1.18), (x + 0.12, y - 0.26, 1.2)
            else:
                el, ha = (x + 0.24 * sx, y + 0.03, 1.17), (x + 0.24 * sx, y - 0.05, 0.9)
            taper(sh, el, 0.062, 0.047, shirt)
            taper(el, ha, 0.04, 0.03, "skin")
            taper(el, Vector(el).lerp(Vector(ha), 0.3), 0.049, 0.046, shirt)
            hand(ha)
        if carry == "box":
            # the first day: everything they own, in one box
            box((x, y - 0.33, 1.13), (0.36, 0.28, 0.22), "cardboard", bevel=0.008)
            cyl((x - 0.09, y - 0.33, 1.27), 0.045, 0.1, "teal", seg=12, bevel=0)
            for k in range(5):
                a = k * math.tau / 5
                sphere((x - 0.09 + 0.045 * math.cos(a), y - 0.33 + 0.045 * math.sin(a), 1.36), 0.045, "leaf", scale=(1, 1, 1.5), seg=6)
            box((x + 0.08, y - 0.33, 1.27), (0.1, 0.16, 0.12), "jacket_blue", bevel=0.005)
        elif carry == "laptop":
            box((x + 0.1, y - 0.19, 1.2), (0.34, 0.025, 0.24), "steel", bevel=0.008, rot=(0.12, 0, 0))
        elif carry == "mug":
            cyl((x + 0.12, y - 0.31, 1.24), 0.042, 0.1, "white", seg=14, bevel=0)
            cyl((x + 0.12, y - 0.31, 1.285), 0.036, 0.012, "coffee", seg=14, bevel=0)


def lattice(x, y, w, h, m="steel", r=0.06, step=1.5):
    """A square steel lattice tower, w wide, from the ground to h."""
    c = [(x - w / 2, y - w / 2), (x + w / 2, y - w / 2), (x + w / 2, y + w / 2), (x - w / 2, y + w / 2)]
    for (a, b) in c:
        limb((a, b, 0.3), (a, b, h), r, m, seg=8, joint=False)
    z = 0.3
    while z + step <= h + 0.01:
        for i in range(4):
            (a, b), (p, q) = c[i], c[(i + 1) % 4]
            limb((a, b, z + step), (p, q, z + step), r * 0.6, m, seg=6, joint=False)
            limb((a, b, z), (p, q, z + step), r * 0.5, m, seg=6, joint=False)
        z += step


def tree(x, y, h=4.0):
    limb((x, y, 0.3), (x, y, h * 0.55), 0.12, "wood", seg=8, joint=False)
    for (dx, dy, dz, r) in ((0, 0, 0.75, 0.9), (0.4, 0.2, 0.6, 0.7), (-0.35, -0.25, 0.65, 0.7), (0.1, -0.4, 0.85, 0.6)):
        sphere((x + dx, y + dy, h * dz), r, "leaf", seg=10)
