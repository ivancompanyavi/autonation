"""A pet shop on Runway Row, in a rose town house with a Dutch gable.

The house (`row_pets`) and its three tenants, by the rules of README.md. For use elsewhere: `puppy`, `parrot`,
`birdcage`, `kennel`, `sack` and `robodog` (a robot dog in any pose), and for houses `prism` (any flat outline
made solid), `coping` (the moulding along it), `shutter` and `railing`.
"""
import math
from contextlib import contextmanager

import bpy  # noqa: I001 (bpy must come first: it makes bmesh importable)
import bmesh
from mathutils import Matrix, Vector
from mathutils.geometry import tessellate_polygon

from library import kit
from shapes import Ctx, box, cyl, limb, on_floor, part, sphere, taper, torus

FLAT = {
    "pets_paint": ((0.09, 0.33, 0.36), 0.0, 0.55),
    "pets_cream": ((0.95, 0.88, 0.74), 0.0, 0.6),
    "pets_fur": ((0.74, 0.47, 0.22), 0.0, 0.9),
    "pets_orange": ((0.95, 0.38, 0.06), 0.0, 0.4),
}
GLOW = {"pets_water": (0.05, 0.36, 0.62)}
W, D = 8.0, 18.0
EAVES = 11.6


# ---------------------------------------------------------------- shapes

@contextmanager
def posed(x=0.0, y=0.0, z=0.0, turn=0.0, scale=1.0):
    """kit.placed, for things with moving parts too: give the parts' pivots where they end up."""
    before = set(Ctx.collection.objects)
    yield
    bpy.context.view_layer.update()
    m = Matrix.Translation((x, y, z)) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Scale(scale, 4)
    for o in Ctx.collection.objects:
        if o not in before:
            o.matrix_world = m @ o.matrix_world


def mesh(verts, faces, m):
    me = bpy.data.meshes.new("pets")
    me.from_pydata(verts, [], faces)
    o = bpy.data.objects.new("pets", me)
    o.location.z = Ctx.lift
    Ctx.collection.objects.link(o)
    if Ctx.part:
        o["part"] = Ctx.part
    me.materials.append(Ctx.material(m))
    return o


def backless(o, corners=2):
    """Raised letters without the side that nobody sees, their curves in few steps."""
    o.data.resolution_u = corners
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.normal.z < -0.9], context="FACES")
    bm.to_mesh(me)
    bm.free()
    new = bpy.data.objects.new("words", me)
    new.matrix_world = o.matrix_world
    Ctx.collection.objects.link(new)
    bpy.data.objects.remove(o)


def plain():
    """Square edges for what has been made so far: they will do on thin and on far things."""
    for o in Ctx.collection.objects:
        o.modifiers.clear()


def area(pts):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(pts, pts[1:] + pts[:1])) / 2


def prism(outline, y0, y1, m, holes=(), back=True):
    """A flat outline [(x, z), ...] made solid from y0 (the front) to y1, with holes cut through it."""
    loops = [list(outline) if area(list(outline)) > 0 else list(outline)[::-1]]
    loops += [list(h)[::-1] if area(list(h)) > 0 else list(h) for h in holes]
    flat = [p for loop in loops for p in loop]
    n = len(flat)
    verts = [(x, y0, z) for x, z in flat] + [(x, y1, z) for x, z in flat]
    faces = []
    for t in tessellate_polygon([[Vector((x, z, 0)) for x, z in loop] for loop in loops]):
        a = area([flat[i] for i in t])
        if abs(a) < 1e-9:
            continue
        t = t if a > 0 else t[::-1]
        faces += [tuple(t), tuple(i + n for i in reversed(t))] if back else [tuple(t)]
    at = 0
    for loop in loops:
        k = len(loop)
        faces += [(at + i, at + i + n, at + (i + 1) % k + n, at + (i + 1) % k) for i in range(k)]
        at += k
    return mesh(verts, faces, m)


def coping(line, y0, y1, thick, m):
    """A moulding that follows an open outline [(x, z), ...], outside it (its left hand side)."""
    pts = [Vector(p) for p in line]
    outer = []
    for i, p in enumerate(pts):
        dirs = [(b - a).normalized() for a, b in ((pts[i - 1], p) if i else (None, None), (p, pts[i + 1]) if i + 1 < len(pts) else (None, None)) if a]
        normals = [Vector((-d.y, d.x)) for d in dirs]
        n = sum(normals, Vector((0, 0))).normalized()
        outer.append(p + n * thick / max(0.5, n.dot(normals[0])))
    n = len(pts)
    ring = [(p, y) for y in (y0, y1) for p in (*pts, *outer)]
    verts = [(p.x, y, p.y) for p, y in ring]
    faces = []
    for i in range(n - 1):
        a, b, c, d = i, i + 1, n + i + 1, n + i  # inner, inner, outer, outer
        faces += [(b, a, d, c), (a + 2 * n, b + 2 * n, c + 2 * n, d + 2 * n), (d, d + 2 * n, c + 2 * n, c), (a, b, b + 2 * n, a + 2 * n)]
    faces += [(0, 2 * n, 3 * n, n), (n - 1, 2 * n - 1, 4 * n - 1, 3 * n - 1)]
    return mesh(verts, faces, m)


def circle(x, z, r, n=16, rz=None):
    return [(x + r * math.cos(k * math.tau / n), z + (rz or r) * math.sin(k * math.tau / n)) for k in range(n)]


def shutter(x, z, w, h, m="pets_paint", y=0.0, slats=9):
    """A louvred shutter, open against the wall: (x, z) is the middle of its lower edge."""
    t, f = 0.05, 0.07
    yy = y - 0.035
    for s in (-1, 1):
        box((x + s * (w / 2 - f / 2), yy, z + h / 2), (f, t, h), m, bevel=0)
    for zz in (z + f / 2, z + h - f / 2):
        box((x, yy + 0.001, zz), (w - 2 * f, t, f), m, bevel=0)
    a, b, step = x - w / 2 + f, x + w / 2 - f, (h - 2 * f) / slats
    verts, faces = [], []
    for k in range(slats):
        lo = z + f + k * step
        i = len(verts)
        verts += [(a, yy - 0.02, lo), (b, yy - 0.02, lo), (b, yy + 0.02, lo + step), (a, yy + 0.02, lo + step),
                  (b, yy - 0.02, lo + step), (a, yy - 0.02, lo + step)]
        faces += [(i, i + 1, i + 2, i + 3), (i + 3, i + 2, i + 4, i + 5)]
    mesh(verts, faces, m)


def bar(a, b, r, m="black"):
    """A thin iron bar: square, without ends."""
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    u = d.cross(Vector((0, 1, 0)) if abs(d.y) < 0.9 else Vector((1, 0, 0))).normalized()
    v = d.cross(u)
    ring = [u * r + v * r, v * r - u * r, -u * r - v * r, u * r - v * r]
    verts = [tuple(p + o) for p in (a, b) for o in ring]
    mesh(verts, [(k, (k + 1) % 4, (k + 1) % 4 + 4, k + 4) for k in range(4)], m)


def bow(c, r, a0, a1, n, thick, m="black", side=1):
    """A curl of iron in the plane of the wall, winding in from a0 to a1."""
    pts = []
    for k in range(n + 1):
        a, q = a0 + (a1 - a0) * k / n, r * (1 - 0.65 * k / n)
        pts.append((c[0] + side * q * math.cos(a), c[1], c[2] + q * math.sin(a)))
    for p, q in zip(pts, pts[1:]):
        bar(p, q, thick, m)


def railing(x, z, w, h=0.95, y=-0.22, deep=0.2, m="black"):
    """A wrought-iron French balcony before a tall window; `deep` is how far back its sides reach."""
    for zz, t in ((z + 0.05, 0.016), (z + h * 0.8, 0.012), (z + h, 0.022)):
        bar((x - w / 2, y, zz), (x + w / 2, y, zz), t, m)
        for s in (-1, 1):
            bar((x + s * w / 2, y, zz), (x + s * w / 2, y + deep, zz), t, m)
    n = max(4, round(w / 0.13))
    for k in range(n + 1):
        xx = x - w / 2 + k * w / n
        bar((xx, y, z + 0.05), (xx, y, z + h), 0.016 if k in (0, n) else 0.009, m)
    for s in (-1, 1):
        for up in (-1, 1):
            bow((x + s * 0.13, y - 0.014, z + h * 0.42 + up * 0.13), 0.13, math.pi - up * math.pi / 2, math.pi - up * math.pi / 2 - up * 4.4, 5, 0.011, m, s)
        for k in range(1, max(2, int(w / 0.7))):  # a wide one has more to show
            xx = x + s * (0.13 + k * 0.6)
            if abs(xx - x) < w / 2 - 0.2:
                bow((xx, y - 0.014, z + h * 0.42), 0.14, 0, 5.0, 5, 0.011, m, s)


def flowers(x, y, z, w, blooms=("tape_red", "pets_cream")):
    """A box of geraniums: z is its bottom."""
    box((x, y, z + 0.09), (w, 0.2, 0.18), "pets_paint", bevel=0)
    n = round(w / 0.24)
    for k in range(n):
        xx = x - w / 2 + (k + 0.5) * w / n
        sphere((xx, y + 0.03 * (-1) ** k, z + 0.23), 0.14, "foliage" if k % 2 else "foliage_dark", scale=(1, 1, 0.8), seg=6)
        sphere((xx + 0.03, y - 0.05, z + 0.33 + 0.03 * (k % 3)), 0.075, blooms[k % len(blooms)], seg=5)


# ---------------------------------------------------------------- the house

def surround(x, z, w, h, m="plaster"):
    for s in (-1, 1):
        box((x + s * (w / 2 + 0.07), 0.05, z + h / 2), (0.14, 0.2, h), m, bevel=0)
    box((x, 0.045, z + h + 0.09), (w + 0.28, 0.23, 0.18), m, bevel=0)
    box((x, 0.02, z + h + 0.22), (w + 0.46, 0.26, 0.08), m, bevel=0)
    box((x, 0.01, z + h + 0.1), (0.2, 0.26, 0.26), m, bevel=0)


def gable_line():
    """The right half of the Dutch gable's outline, from its foot to the middle of its top."""
    q = [k * math.pi / 12 for k in range(7)]
    line = [(5.3, EAVES), (5.3, 12.5)]
    line += [(4.85 - 1.35 * math.sin(t), 14.4 - 1.9 * math.cos(t)) for t in q]
    line += [(3.15, 14.4), (3.15, 14.75)]
    line += [(1.9 + 1.25 * math.cos(t), 14.75 + 1.25 * math.sin(t)) for t in q[1:]]
    line += [(1.5, 16.0), (1.5, 16.2)]
    line += [(1.5 * math.cos(t), 16.2 + 0.8 * math.sin(t)) for t in q[1:]]
    return line


def ball(x, z, r=0.17, y=0.15):
    box((x, y, z + 0.09), (0.36, 0.36, 0.18), "plaster", bevel=0)
    cyl((x, y, z + 0.22), 0.07, 0.1, "plaster", seg=8, bevel=0)
    sphere((x, y, z + 0.26 + r), r, "plaster", seg=8)


def house():
    bays = (-6.05, -3.05, 0.0, 3.05, 6.05)
    doors = [(x, 4.98, 1.25, 2.35) for x in bays]
    sashes = [(x, 8.35, 1.15, 1.95) for x in bays]
    attic = [(x, 12.05, 1.0, 1.65) for x in (-2.25, 0.0, 2.25)]
    hole = [(x - w / 2, x + w / 2, z, z + h) for (x, z, w, h) in doors + sashes]
    kit.wall(-W, W, 4.6, EAVES, "stucco_rose", hole)
    for i, (x, z, w, h) in enumerate(doors + sashes + attic):
        up = i >= 5
        kit.window(x, z, w, h, frame="white", bars=(2, 3 if i < 10 else 2), sill=None,
                   blind="pets_cream" if i in (1, 8, 10) else None)
        surround(x, z, w, h)
        if up:
            box((x, -0.03, z - 0.05), (w + 0.34, 0.34, 0.1), "plaster", bevel=0)
        sw = 0.5 if i < 10 else 0.42
        for s in (-1, 1):
            shutter(x + s * (w / 2 + 0.17 + sw / 2), z, sw, h)
        if i < 5 and i != 2:
            railing(x, z - 0.05, 1.6)
        elif i in (5, 7, 9, 11):
            flowers(x, -0.27, z - 0.03, w * 0.9)
    # the balcony in the middle, on its brackets
    box((0, -0.42, 4.86), (3.1, 0.92, 0.14), "plaster", bevel=0.02)
    for s in (-1, 1):
        box((s * 1.2, -0.24, 4.7), (0.2, 0.5, 0.2), "plaster", bevel=0.02)
    railing(0, 4.93, 2.96, 0.98, y=-0.82, deep=0.8)
    for s in (-1, 1):
        flowers(s * 0.95, -0.66, 4.93, 0.8)
    # piers of white blocks either side of the shop, each with a lantern
    for s in (-1, 1):
        box((s * 7.5, 0.19, 2.1), (0.94, 0.44, 4.2), "plaster", bevel=0)
        for k in range(6):
            box((s * 7.5, 0.16, 0.98 + k * 0.57), (0.99, 0.46, 0.51), "plaster", bevel=0)
        box((s * 7.5, 0.13, 0.33), (1.0, 0.5, 0.66), "stone", bevel=0.03)
        kit.solid(s * 7, s * 8, -0.12, 0.4, 4)
        box((s * 7.5, -0.1, 3.05), (0.1, 0.06, 0.3), "black", bevel=0)
        bar((s * 7.5, -0.1, 3.15), (s * 7.5, -0.34, 3.15), 0.015)
        cyl((s * 7.5, -0.34, 2.86), 0.07, 0.3, "glow_lamp", r2=0.1, seg=6, bevel=0)
        cyl((s * 7.5, -0.34, 3.06), 0.15, 0.12, "black", r2=0.03, seg=6, bevel=0)
        cyl((s * 7.5, -0.34, 2.69), 0.05, 0.05, "black", r2=0.09, seg=6, bevel=0)
        for k in range(16):  # corner stones
            w = 0.62 if k % 2 else 0.4
            if k * 0.43 + 5.1 < EAVES - 0.45:
                box((s * (W - w / 2 - 0.005), 0.05, 5.0 + k * 0.43), (w, 0.16, 0.4), "plaster", bevel=0)
    # bands
    box((0, 0.12, 4.36), (15.98, 0.56, 0.4), "plaster", bevel=0.02)
    box((0, 0.0, 4.62), (15.99, 0.58, 0.12), "plaster", bevel=0.02)
    box((0, 0.02, 7.95), (15.98, 0.18, 0.16), "plaster", bevel=0.02)
    kit.plain_sides(-W, W, 0.3, D, EAVES, "stucco_rose")
    box((0, D / 2, 4.3), (15.4, D - 0.9, 0.2), "dark", bevel=0)
    box((0, 3.6, 2.1), (15.4, 0.1, 4.2), "dark", bevel=0)
    # the Dutch gable
    right = gable_line()
    left = [(-x, z) for x, z in reversed(right)]
    line = right + left[1:]
    prism(line, 0.0, 0.4, "stucco_rose",
          [[(x - w / 2, z), (x + w / 2, z), (x + w / 2, z + h), (x - w / 2, z + h)] for (x, z, w, h) in attic] + [circle(0, 15.25, 0.5)])
    coping([(-x, z) for x, z in line][::-1], -0.1, 0.5, -0.15, "plaster")
    box((0, 0.17, 15.25), (1.1, 0.02, 1.1), "window", bevel=0)
    torus((0, -0.01, 15.25), 0.55, 0.09, "plaster", axis="Y", seg=16, sides=5)
    for s in (0, math.pi / 2):
        box((0, 0.13, 15.25), (1.05, 0.05, 0.05), "white", bevel=0, rot=(0, s, 0))
    box((0, -0.005, 11.55), (10.72, 0.24, 0.26), "plaster", bevel=0.02)
    backless(kit.letters("1897", (0, -0.03, 14.35), 0.36, "plaster", "plain", deep=0.03), 1)
    for s in (-1, 1):
        ball(s * 5.08, 12.66)
        ball(s * 3.32, 14.56, 0.13)
        torus((s * 4.72, -0.04, 12.98), 0.2, 0.07, "plaster", axis="Y", seg=10, sides=4)  # the scroll at its foot
        cyl((s * 4.72, -0.03, 12.98), 0.09, 0.12, "plaster", axis="Y", seg=10, bevel=0)
    ball(0, 17.13, 0.15)
    # the beam that pianos were pulled up with
    box((0, -0.4, 16.25), (0.18, 1.1, 0.22), "pets_paint", bevel=0.02)
    bar((0, -0.8, 16.14), (0, -0.8, 15.98), 0.02)
    torus((0, -0.8, 15.9), 0.075, 0.018, "black", axis="X", seg=10, sides=4)
    # roofs: one along the street, one behind the gable
    tilt, rise = math.radians(49), 3.4
    run, top = rise / math.tan(tilt), EAVES + rise
    box((0, run / 2 + 0.05, EAVES + rise / 2 + 0.05), (15.98, math.hypot(run, rise), 0.14), "roof_tiles", bevel=0, rot=(tilt, 0, 0))
    prism([(-4.85, EAVES), (4.85, EAVES), (0, 16.75)], 0.39, 9.0, "roof_tiles")
    box((0, 4.7, 16.76), (0.24, 8.6, 0.12), "stucco_rose", bevel=0.02)
    y0 = run + 0.02
    box((0, (y0 + D) / 2, top - 0.05), (2 * W - 0.1, D - y0 - 0.1, 0.2), "gravel", bevel=0)
    for (x, y, w, d) in ((0, y0 + 0.15, 2 * W, 0.3), (0, D - 0.15, 2 * W, 0.3), *((s * (W - 0.15), (y0 + D) / 2, 0.3, D - y0 - 0.6) for s in (-1, 1))):
        box((x, y, top + 0.13), (w, d, 0.26), "stucco_rose", bevel=0)
        lap = 0.1 if w > 1 else 0.0  # the caps meet end to end, never one in the other
        box((x, y, top + 0.3), (w + (0.0 if lap else 0.1), d + (0.1 if lap else -0.1), 0.08), "plaster", bevel=0)
    kit.plain_sides(-W, W, run, D, top, "stucco_rose", z0=EAVES)
    for s in (-1, 1):
        kit.gable(s * (W - 0.15), 0.12, run, EAVES, top + 0.12, "stucco_rose")
        a, b = sorted((s * 5.42, s * 8))
        kit.cornice(a, b, EAVES - 0.42, "plaster", out=0.35, h=0.42)
        # a dormer
        x, z = s * 6.7, EAVES + 0.45
        prism([(x - 0.62, z), (x + 0.62, z), (x + 0.62, z + 1.35), (x, z + 1.85), (x - 0.62, z + 1.35)], 0.42, 2.6, "stucco_rose")
        coping([(x - 0.8, z + 1.22), (x, z + 1.87), (x + 0.8, z + 1.22)], 0.3, 2.7, 0.08, "plaster")
        box((x, 0.41, z + 0.72), (0.86, 0.03, 1.16), "window", bevel=0)
        for k in (-1, 0, 1):
            box((x + k * 0.43, 0.385, z + 0.72), (0.08 if k else 0.045, 0.06, 1.24), "white", bevel=0)
        for zz in (z + 0.12, z + 0.8, z + 1.32):
            box((x, 0.38, zz), (0.94, 0.06, 0.07), "white", bevel=0)
    for x in (-5.6, 5.9):
        box((x, 5.5, top + 1.0), (0.9, 1.5, 2.2), "stucco_rose", bevel=0)
        box((x, 5.5, top + 2.12), (1.06, 1.66, 0.14), "plaster", bevel=0.02)
        for y in (5.1, 5.9):
            cyl((x, y, top + 2.45), 0.15, 0.55, "stucco_rose", r2=0.12, seg=10, bevel=0)
    limb((7.86, -0.12, 4.7), (7.86, -0.12, EAVES - 0.45), 0.05, "dark", seg=8, joint=False)
    for z in (5.6, 8.2, 10.6):
        box((7.86, -0.09, z), (0.14, 0.1, 0.05), "dark", bevel=0)
    kit.solid(-8, 8, 0.0, D, 4)
    plain()


# ---------------------------------------------------------------- animals

def tilted(o, x=0.0, y=0.0, z=0.0):
    o.rotation_euler = (x, y, z)
    return o


def puppy(x, y, z=0.0, turn=0.0, fur="pets_fur", ears="wood", light="pets_cream", lying=False, scale=1.0, collar="tape_red", seg=9):
    """A puppy, 0.5 m tall when it sits. It looks to -Y before it is turned."""
    with posed(x, y, z, turn, scale):
        if lying:
            sphere((0, 0.1, 0.1), 0.11, fur, scale=(1.05, 1.9, 0.9), seg=seg)
            hx, hy, hz = 0.0, -0.17, 0.13
            for s in (-1, 1):
                taper((s * 0.07, -0.05, 0.05), (s * 0.075, -0.24, 0.025), 0.035, 0.026, fur, seg=6)
                sphere((s * 0.1, 0.2, 0.07), 0.07, fur, scale=(0.7, 1.2, 0.9), seg=8)
            taper((0, 0.3, 0.09), (0.12, 0.38, 0.03), 0.025, 0.012, fur, seg=6)
        else:
            hx, hy, hz = 0.0, -0.09, 0.41
            sphere((0, 0.07, 0.1), 0.115, fur, scale=(1.05, 1.05, 0.88), seg=seg)
            taper((0, 0.06, 0.13), (0, -0.05, 0.29), 0.1, 0.075, fur, seg=seg)
            sphere((0, -0.075, 0.22), 0.066, light, scale=(0.85, 0.65, 1.3), seg=8)
            for s in (-1, 1):
                taper((s * 0.055, -0.07, 0.22), (s * 0.055, -0.11, 0.04), 0.034, 0.026, fur, seg=6)
                sphere((s * 0.055, -0.13, 0.024), 0.034, light, scale=(0.9, 1.3, 0.7), seg=6)
                sphere((s * 0.095, 0.02, 0.09), 0.072, fur, scale=(0.6, 1.2, 1.1), seg=8)
                sphere((s * 0.1, -0.065, 0.024), 0.036, light, scale=(0.85, 1.6, 0.65), seg=6)
            taper((0, 0.16, 0.06), (0.05, 0.27, 0.2), 0.026, 0.012, fur, seg=6)
            if collar:
                tilted(torus((0, -0.06, 0.315), 0.072, 0.014, collar, seg=10, sides=4), x=0.5)
        sphere((hx, hy, hz), 0.093, fur, scale=(1, 1, 0.95), seg=seg)
        sphere((hx, hy - 0.085, hz - 0.028), 0.05, light, scale=(0.95, 1.15, 0.78), seg=8)
        sphere((hx, hy - 0.14, hz - 0.01), 0.018, "black", scale=(1.2, 0.8, 0.9), seg=6)
        for s in (-1, 1):
            sphere((hx + s * 0.038, hy - 0.08, hz + 0.024), 0.014, "black", seg=6)
            tilted(sphere((hx + s * 0.093, hy + 0.012, hz - 0.005), 0.062, ears, scale=(0.3, 0.75, 1.2), seg=8), y=-s * 0.2)


def parrot(x, y, z, turn=0.0, scale=1.0):
    """A macaw: (x, y, z) is the top of what it stands on. It looks to -Y before it is turned."""
    with posed(x, y, z, turn, scale):
        tilted(sphere((0, 0.0, 0.13), 0.085, "tape_red", scale=(0.95, 0.9, 1.75), seg=10), x=0.3)
        sphere((0, -0.055, 0.3), 0.072, "tape_red", scale=(0.9, 1.05, 1), seg=10)
        for s in (-1, 1):
            sphere((s * 0.043, -0.085, 0.3), 0.035, "white", scale=(0.7, 1, 1), seg=6)
            sphere((s * 0.066, -0.09, 0.312), 0.01, "black", seg=5)
            for (dy, dz, m, k) in ((0.005, 0.2, "tape_red", 1.0), (0.035, 0.12, "sticky", 0.9), (0.07, 0.03, "jacket_blue", 1.05)):
                tilted(sphere((s * 0.075, dy, dz), 0.062, m, scale=(0.32, 0.85, 1.45 * k), seg=8), x=0.4)
            limb((s * 0.035, 0.0, 0.05), (s * 0.035, -0.01, -0.005), 0.012, "black", seg=5, joint=False)
        tilted(sphere((0, -0.135, 0.292), 0.036, "white", scale=(0.6, 1.0, 1.05), seg=8), x=-0.5)
        sphere((0, -0.148, 0.262), 0.02, "black", scale=(0.6, 0.8, 1.4), seg=6)
        for (dx, m, long) in ((-0.022, "jacket_blue", 0.42), (0.0, "tape_red", 0.52), (0.022, "jacket_blue", 0.42)):
            box((dx, 0.09 + long * 0.13, 0.02 - long * 0.42), (0.026, 0.014, long), m, bevel=0, rot=(0.3, 0, 0))


def small_bird(x, y, z, m, turn=0.0):
    with posed(x, y, z, turn):
        tilted(sphere((0, 0, 0.055), 0.04, m, scale=(0.9, 1, 1.4), seg=6), x=0.4)
        sphere((0, -0.025, 0.115), 0.03, m, seg=6)
        cyl((0, -0.06, 0.113), 0.011, 0.03, "pets_orange", axis="Y", r2=0.001, seg=4, bevel=0)
        box((0, 0.06, -0.005), (0.025, 0.012, 0.11), m, bevel=0, rot=(0.7, 0, 0))


def birdcage(x, y, z, r=0.2, h=0.36, bird="sticky", m="brass", hang=None, ajar=False, turn=0.7):
    """A domed cage, its floor at z. `hang`: the height of the ceiling it hangs from."""
    cyl((x, y, z + 0.02), r + 0.015, 0.05, m, seg=10, bevel=0)
    n = 10
    for k in range(n):
        a = (k + 0.5) * math.tau / n
        u, v = math.cos(a), math.sin(a)
        if ajar and 0.6 < (a / math.pi) % 2 - 0.8 < 0.95:
            continue
        pts = [(1, 0.04), (1, h), (0.72, h + r * 0.62), (0, h + r * 0.92)]
        for p, q in zip(pts, pts[1:]):
            bar((x + p[0] * r * u, y + p[0] * r * v, z + p[1]), (x + q[0] * r * u, y + q[0] * r * v, z + q[1]), 0.006, m)
    torus((x, y, z + h), r, 0.009, m, seg=10, sides=3)
    torus((x, y, z + h * 0.55), r, 0.008, m, seg=10, sides=3)
    top = z + h + r * 0.92
    torus((x, y, top + 0.04), 0.035, 0.007, m, axis="Y", seg=6, sides=3)
    if hang:
        bar((x, y, top + 0.07), (x, y, hang), 0.006, "black")
    bar((x - r, y, z + h * 0.4), (x + r, y, z + h * 0.4), 0.008, "wood")
    if bird:
        small_bird(x + 0.03, y, z + h * 0.4, bird, turn)


def fish(x, y, z, long=0.22, m="pets_orange", way=1, stripe=None):
    sphere((x, y, z), long * 0.36, m, scale=(1, 0.35, 0.62), seg=8)
    t = long * 0.3
    mesh([(x - way * long * 0.28, y, z), (x - way * long * 0.62, y - 0.01, z + t * 0.7), (x - way * long * 0.5, y, z), (x - way * long * 0.62, y + 0.01, z - t * 0.7)],
         [(0, 1, 2), (0, 2, 3), (2, 1, 0), (3, 2, 0)], m)
    mesh([(x + way * long * 0.12, y, z + long * 0.18), (x - way * long * 0.15, y, z + long * 0.36), (x - way * long * 0.16, y, z + long * 0.15)], [(0, 1, 2), (2, 1, 0)], m)
    sphere((x + way * long * 0.23, y - long * 0.09, z + 0.015), long * 0.05, "black", seg=5)
    if stripe:
        sphere((x + way * long * 0.03, y, z), long * 0.36, stripe, scale=(0.22, 0.385, 0.64), seg=8)


def aquarium(x, y, z, w=2.8, d=0.7, h=1.25, living=True):
    """A big tank on a cabinet, its glass from z up. Its water is a lit wall at the back."""
    box((x, y, z / 2), (w + 0.06, d, z - 0.02), "pets_paint", bevel=0.01)
    for k in range(3):
        box((x + (k - 1) * w / 3, y - d / 2 - 0.008, z / 2), (w / 3 - 0.06, 0.02, z - 0.14), "pets_paint", bevel=0.006)
    for zz, t in ((z + 0.03, 0.07), (z + h, 0.1)):
        for s in (-1, 1):
            box((x, y + s * (d / 2 - 0.025), zz), (w + 0.06, 0.05, t), "black", bevel=0)
            box((x + s * w / 2, y, zz), (0.05, d - 0.06, t), "black", bevel=0)
    for sx in (-1, 1):
        for sy in (-1, 1):
            box((x + sx * w / 2, y + sy * (d / 2 - 0.025), z + h / 2), (0.045, 0.045, h), "black", bevel=0)
    back = y + d / 2 - 0.06
    box((x, back, z + h / 2), (w - 0.05, 0.03, h - 0.06), "pets_water" if living else "plaster", bevel=0)
    box((x, y, z + 0.06), (w - 0.06, d - 0.1, 0.1), "pets_cream", bevel=0)
    if not living:
        return
    box((x, y, z + h + 0.035), (w - 0.1, d - 0.12, 0.05), "black", bevel=0)
    box((x, y, z + h - 0.02), (w - 0.3, 0.12, 0.03), "glow_lamp", bevel=0)
    # a castle, rocks, weed
    for (dx, r, hh) in ((0.55, 0.09, 0.42), (0.85, 0.075, 0.3)):
        cyl((x + dx, y + 0.1, z + 0.1 + hh / 2), r, hh, "pets_cream", seg=10, bevel=0)
        cyl((x + dx, y + 0.1, z + 0.18 + hh), r * 1.25, 0.18, "tape_red", r2=0.005, seg=10, bevel=0)
    box((x + 0.7, y + 0.1, z + 0.2), (0.24, 0.1, 0.2), "pets_cream", bevel=0)
    for (dx, r) in ((-0.2, 0.13), (-0.38, 0.09), (1.15, 0.1)):
        sphere((x + dx, y + 0.05, z + 0.13), r, "pets_cream", scale=(1.2, 1, 0.8), seg=7)
    for k in range(15):
        dx = -1.25 + (k % 8) * 0.13 if k < 11 else 0.98 + (k - 11) * 0.09
        tall = 0.45 + 0.3 * math.sin(k * 2.1) ** 2 + (0.1 if k < 8 else 0)
        yy = y + 0.12 * math.sin(k * 1.7)
        pts = [(x + dx + 0.045 * math.sin(k + 5 * t), z + 0.1 + tall * t) for t in (0, 0.33, 0.66, 1.0)]
        for i, (p, q) in enumerate(zip(pts, pts[1:])):
            a, b = 0.028 * (1 - i / 4), 0.028 * (1 - (i + 1) / 3.05)
            mesh([(p[0] - a, yy, p[1]), (p[0] + a, yy, p[1]), (q[0] + b, yy, q[1]), (q[0] - b, yy, q[1])], [(0, 1, 2, 3)], "foliage")
    with part("move_slide_fish", (x, y, z + h / 2)):
        for (dx, dz, long, m, st) in ((-0.55, 0.92, 0.3, "pets_orange", "white"), (0.15, 0.78, 0.26, "pets_orange", "white"), (-0.1, 1.02, 0.2, "sticky", None),
                                      (0.62, 0.95, 0.22, "sticky", None)):
            fish(x + dx, y - 0.12, z + dz, long, m, 1, st)
    with part("move_bob_fish", (x, y, z + h / 2)):
        for (dx, dz, long, m, way) in ((-0.45, 0.5, 0.34, "jacket_blue", -1), (0.18, 0.42, 0.24, "jacket_blue", -1), (0.95, 0.62, 0.18, "pets_orange", -1)):
            fish(x + dx, y - 0.16, z + dz, long, m, way)
        for k in range(6):
            sphere((x + 0.38 + 0.03 * (k % 2), y, z + 0.4 + k * 0.12), 0.012 + 0.003 * k, "white", seg=4)


# ---------------------------------------------------------------- what a pet shop has

def sack(x, y, z, m="pets_cream", band="tape_red", words="WOOF", turn=0.0, h=0.62, w=0.42):
    """A standing bag of food."""
    with posed(x, y, z, turn):
        rings = [(-0.095, 0.0, 0.46), (-0.12, 0.06, 0.5), (-0.125, h * 0.5, 0.5), (-0.09, h * 0.82, 0.48), (-0.02, h * 0.93, 0.46), (-0.015, h, 0.46)]
        v, f = [], []
        for (yy, zz, half) in rings:
            v += [(-half * w, yy, zz), (half * w, yy, zz), (half * w, -yy, zz), (-half * w, -yy, zz)]
        for i in range(len(rings) - 1):
            f += [(4 * i + k, 4 * i + (k + 1) % 4, 4 * i + 4 + (k + 1) % 4, 4 * i + 4 + k) for k in range(4)]
        f += [(3, 2, 1, 0), tuple(4 * len(rings) - 4 + k for k in range(4))]
        mesh(v, f, m)
        box((0, -0.127, h * 0.42), (w * 0.94, 0.012, h * 0.3), band, bevel=0)
        kit.letters(words, (0, -0.136, h * 0.42), 0.13, "white", "tall", deep=0.002, wide=w * 0.8)
        box((0, -0.02, h * 0.965), (w * 0.92, 0.05, 0.02), band, bevel=0)


def bone(x, y, z, w, m, deep=0.06):
    """A bone, flat against a wall."""
    r = w * 0.14
    box((x, y, z), (w * 0.7, deep, w * 0.15), m, bevel=0.01)
    for s in (-1, 1):
        for t in (-1, 1):
            cyl((x + s * w * 0.37, y - 0.003 * (t + 1), z + t * r * 0.75), r, deep + 0.006 * (t + 1), m, axis="Y", seg=10, bevel=0)


def paw(x, y, z, r, m, deep=0.04):
    prism(circle(x, z - r * 0.35, r * 0.62, 12, r * 0.5), y - deep, y, m, back=False)
    for (a, k) in ((-0.68, 0.2), (-0.25, 0.23), (0.25, 0.23), (0.68, 0.2)):
        prism(circle(x + r * a, z + r * (0.62 - 0.55 * abs(a)), r * k, 8, r * k * 1.3), y - deep, y, m, back=False)


SITTING = [(0.2, 0), (0.19, 0.04), (0.28, 0.07), (0.31, 0.3), (0.27, 0.48), (0.3, 0.62), (0.22, 0.64), (0.07, 0.65), (0.03, 0.7), (0.04, 0.76), (0.19, 0.8),
           (0.25, 0.9), (0.35, 0.94), (0.44, 0.9), (0.52, 0.76), (0.54, 0.62), (0.47, 0.6), (0.5, 0.52), (0.64, 0.4), (0.74, 0.22), (0.75, 0.08), (0.9, 0.1),
           (0.98, 0.24), (1.03, 0.22), (1.0, 0.08), (0.9, 0.0)]


def dog_sign(x, z, m="black"):
    """A sheet-iron dog that sits on an arm over the pavement, under a gilded bone."""
    limb((x, 0.0, z), (x, -1.1, z), 0.022, "black", seg=8, joint=False)
    limb((x, 0.0, z + 0.55), (x, -0.45, z + 0.02), 0.014, "black", seg=6, joint=False)
    with posed(x, -0.58, z + 0.02, math.pi / 2):
        prism([(0.62 * (a - 0.5), 0.62 * b) for a, b in SITTING], -0.02, 0.02, m)
    with posed(x, -0.65, z - 0.2, math.pi / 2):
        bone(0, 0, 0, 0.62, "brass", 0.05)
    for s in (-0.2, 0.2):
        bar((x, -0.65 + s, z), (x, -0.65 + s, z - 0.16), 0.008)


def kennel(x, y, words, turn=0.0, m="tape_red", roof="pets_paint"):
    """A dog's house, 0.9 x 1.0 m and 1.05 m tall, with a word over its door."""
    with posed(x, y, 0, turn):
        door = [(-0.19, 0.1), (0.19, 0.1), (0.19, 0.42), (0.13, 0.53), (0, 0.58), (-0.13, 0.53), (-0.19, 0.42)]
        wall = [(-0.4, 0.05), (0.4, 0.05), (0.4, 0.66), (0, 1.0), (-0.4, 0.66)]
        prism(wall, -0.45, -0.41, m, [door])
        prism([(0.98 * a, b * 0.995 + 0.001) for a, b in wall], -0.32, 0.45, m)
        prism([(1.0 * a, b) for a, b in door], -0.335, -0.325, "black")
        for zz in (0.24, 0.43):
            for s in (-1, 1):
                box((s * 0.402, 0.02, zz), (0.012, 0.86, 0.016), "black", bevel=0)
        for s in (-1, 1):
            box((s * 0.385, -0.385, 0.35), (0.03, 0.12, 0.6), m, bevel=0)
            box((s * 0.235, 0, 0.85), (0.64, 1.06, 0.04), roof, bevel=0.008, rot=(0, s * math.atan2(0.34, 0.4), 0))
            box((s * 0.36, 0, 0.03), (0.06, 0.88, 0.06), "wood", bevel=0)
        box((0, -0.462, 0.68), (0.5, 0.024, 0.15), "pets_cream", bevel=0)
        kit.letters(words, (0, -0.478, 0.68), 0.13, "black", "tall", deep=0.002, wide=0.45)


def carton(x, y, z, s, turn=0.0, words=None, tape="tape_red"):
    with posed(x, y, z, turn):
        box((0, 0, s * 0.4), (s, s * 0.8, s * 0.8), "cardboard", bevel=0.008)
        box((0, 0, s * 0.8 + 0.002), (0.07, s * 0.8, 0.006), tape, bevel=0)
        if words:
            kit.letters(words, (0, -s * 0.4 - 0.004, s * 0.42), 0.14, "black", "tall", deep=0.002, wide=s * 0.85)


def shelf_goods(x, zs, w=1.7, y=2.95, some=1.0):
    """Tins, boxes and balls on shelves."""
    looks = ("tape_red", "sticky", "pets_paint", "pets_cream", "pets_orange")
    for j, z in enumerate(zs):
        n = 6
        for k in range(n):
            i = j * 5 + k * 3
            if (i * 7 % 10) / 10 >= some:
                continue
            xx = x - w / 2 + 0.16 + k * (w - 0.32) / (n - 1)
            if j % 3 == 0:
                cyl((xx, y, z + 0.09), 0.075, 0.18, looks[(k + j) % 5], seg=6, bevel=0)
            elif j % 3 == 1:
                box((xx, y, z + 0.14), (0.17, 0.12, 0.28), looks[(k // 2 + j) % 5], bevel=0)
            else:
                sphere((xx, y, z + 0.08), 0.08, looks[(k + 1) % 5], seg=5)


def front(paint, sign, ink, words, font, door, size=0.62):
    kit.shopfront(-7, 7, door=door, frame=paint, riser=paint, y=0.12, h=3.25)
    plain()
    kit.fascia(words, -7, 7, 3.3, sign, ink, font=font, h=0.8, size=size, trim="brass" if paint == "pets_paint" else None)
    for o in [o for o in Ctx.collection.objects if o.type == "FONT"]:
        backless(o, 1 if font == "serif" else 2)


def pet_front():
    front("pets_paint", "pets_paint", "pets_cream", "Paws for Thought", "serif", -0.9)
    for s in (-1, 1):
        bone(s * 5.7, -0.17, 3.7, 1.15, "brass", 0.05)
        paw(s * 4.35, -0.145, 3.7, 0.25, "pets_cream", 0.03)
    dog_sign(-6.88, 3.75)
    # the two window stages
    for a, b in ((-6.85, -1.6), (-0.2, 6.85)):
        box(((a + b) / 2, 0.82, 0.26), (b - a, 1.1, 0.5), "wood", bevel=0.01)


def perch(x, y, z, h=0.95):
    cyl((x, y, z + 0.015), 0.2, 0.03, "brass", seg=14, bevel=0)
    limb((x, y, z), (x, y, z + h), 0.018, "brass", seg=8, joint=False)
    limb((x - 0.24, y, z + h), (x + 0.24, y, z + h), 0.02, "wood", seg=8)
    for s in (-1, 1):
        cyl((x + s * 0.22, y, z + h + 0.03), 0.04, 0.06, "white", r2=0.05, seg=8, bevel=0)


def pen(x0, x1, y0, y1, z, h=0.27, m="brass"):
    """A low fence round puppies."""
    for a, b in (((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))):
        n = max(2, round(math.dist(a, b) / 0.13))
        for zz in (z + 0.05, z + h):
            bar((*a, zz), (*b, zz), 0.012, m)
        for k in range(n):
            p = [a[i] + (b[i] - a[i]) * k / n for i in (0, 1)]
            bar((*p, z), (*p, z + h), 0.013 if k == 0 else 0.007, m)


def people():
    kit.shop_room(-6.95, 6.95, floor="wood", walls="pets_cream", rows=2)
    pet_front()
    # left window: the aquarium, and the parrot by the door
    with on_floor(0.51):
        aquarium(-5.15, 0.8, 0.22)
        perch(-2.75, 0.75, 0.0, 0.88)
    parrot(-2.7, 0.75, 1.41, 0.85, 1.55)
    # right window: the puppies, then food, with cages over it
    pen(0.05, 3.05, 0.42, 1.28, 0.51)
    box((1.55, 0.85, 0.53), (2.96, 0.82, 0.03), "pets_cream", bevel=0)
    puppy(0.42, 0.78, 0.545, 0.25, scale=1.2)
    puppy(1.1, 0.86, 0.545, -0.5, fur="pets_cream", ears="pets_fur", light="white", collar="jacket_blue", scale=1.2)
    cyl((2.45, 0.85, 0.6), 0.36, 0.12, "jacket_blue", r2=0.4, seg=14, bevel=0.02)
    puppy(2.42, 0.85, 0.62, 1.1, fur="wood", ears="black", lying=True)
    sphere((0.75, 0.56, 0.61), 0.065, "tape_red", seg=8)
    bone(2.0, 0.52, 0.59, 0.22, "white", 0.03)
    for k, (x, y, z, m, b, w) in enumerate(((3.55, 0.75, 0.51, "pets_cream", "tape_red", "WOOF"), (4.05, 0.8, 0.51, "sticky", "pets_paint", "CHEW"),
                                            (4.55, 0.75, 0.51, "pets_cream", "tape_red", "WOOF"), (5.1, 0.8, 0.51, "pets_paint", "pets_orange", "MEOW"),
                                            (5.62, 0.75, 0.51, "sticky", "pets_paint", "CHEW"), (6.2, 0.8, 0.51, "pets_paint", "pets_orange", "MEOW"))):
        sack(x, y, z, m, b, w, 0.12 * math.sin(k * 2.0))
    for x, z, b in ((3.8, 1.75, "sticky"), (4.95, 2.0, "jacket_blue"), (6.05, 1.72, "sticky")):
        birdcage(x, 0.75, z, 0.25, 0.42, b, hang=3.3, turn=0.6 if x < 5 else -0.7)
    # the back of the shop
    kit.counter(3.2, 2.05, 2.6, 0.6, 1.0, front="pets_paint", top="wood")
    box((3.9, 2.0, 1.14), (0.36, 0.3, 0.2), "black", bevel=0.02)
    cyl((2.5, 2.0, 1.16), 0.1, 0.24, "sticky", seg=10, bevel=0)
    for x in (-3.4, 0.6, 5.5):
        shelf_goods(x, kit.shelves(x, 2.95, 2.3, m="wood")[1:])
    kit.poster("DOGS WELCOME\nOWNERS\nTOLERATED", -1.95, 1.55, 0.7, 0.8, "pets_cream", "pets_paint", y=0.1)
    # the pavement
    kennel(5.6, -0.8, "STUDIO FLAT", 0.35)
    kit.solid(5.04, 6.16, -1.38, -0.22, 1.05)
    kit.sandwich_board(-2.3, -1.05, "A FRIEND\nTHAT NEEDS\nNO UPDATE", turn=-0.12, font="narrow")
    cyl((-0.15, -0.35, 0.05), 0.19, 0.1, "white", r2=0.14, seg=14, bevel=0.01)  # water for passers-by
    cyl((-0.15, -0.35, 0.102), 0.12, 0.006, "jacket_blue", seg=14, bevel=0)
    cyl((-6.45, -0.5, 0.21), 0.2, 0.42, "white", r2=0.25, seg=12, bevel=0)
    for k in range(7):
        a, q = k * 2.4, 0.05 + 0.02 * k
        sphere((-6.45 + q * math.cos(a), -0.5 + q * math.sin(a), 0.52 + 0.09 * k), 0.21 - 0.012 * k, "foliage", scale=(1, 1, 0.85), seg=7)
    kit.solid(-6.7, -6.2, -0.75, -0.25, 1.1)
    kit.person(3.2, 2.6)
    kit.person(-0.7, 1.75, 0.5)


def closing():
    kit.shop_room(-6.95, 6.95, floor="wood", walls="pets_cream", rows=1)
    pet_front()
    with on_floor(0.51):
        aquarium(-5.15, 0.8, 0.22, living=False)
        perch(-2.75, 0.75, 0.0, 0.88)
    kit.poster("THE FISH\nHAVE MIGRATED\nTO THE CLOUD", -4.24, 1.5, 1.35, 0.95, "white", "pets_paint", y=0.1, size=0.21)
    parrot(-2.7, 0.75, 1.41, 0.85, 1.55)
    kit.poster("NOT FOR SALE.\nKNOWS TOO MUCH.", -2.3, 0.86, 1.0, 0.46, "sticky", "black", y=0.1)
    # the pen without puppies
    pen(0.05, 3.05, 0.42, 1.28, 0.51)
    cyl((0.62, 0.85, 0.6), 0.36, 0.12, "jacket_blue", r2=0.4, seg=14, bevel=0.02)
    sphere((1.35, 0.62, 0.575), 0.065, "tape_red", seg=8)
    kit.poster("ALL PUPPIES HAVE\nFOUND A HOME.\nWE ARE LOOKING.", 2.43, 1.6, 1.4, 0.95, "white", "pets_paint", y=0.1, size=0.21)
    for x in (4.26, 6.09):
        box((x, 0.1, 1.5), (1.72, 0.01, 1.86), "cardboard", bevel=0)
    kit.board("CLOSING DOWN\nSIT.  STAY.  GO.", (5.15, 0.035, 1.75), 3.3, 1.25, "tape_red", "white", font="tall")
    kit.poster("50% OFF\nALL BALLS", 0.6, 2.05, 0.8, 0.62, "sticky", "tape_red", y=0.1)
    birdcage(3.0, 0.9, 1.95, 0.25, 0.42, None, hang=3.3)
    kit.counter(3.2, 2.05, 2.6, 0.6, 1.0, front="pets_paint", top="wood")
    for x in (-3.4, 0.6, 5.5):
        shelf_goods(x, kit.shelves(x, 2.95, 2.3, m="wood")[1:], some=0.15)
    # what is on its way out
    carton(-5.5, -0.75, 0, 0.72, 0.15, "LEADS")
    carton(-4.65, -0.7, 0, 0.6, -0.2, "TOYS")
    carton(-5.45, -0.74, 0.58, 0.52, -0.1, "HAMSTERS?")
    kit.solid(-5.95, -4.25, -1.02, -0.36, 1)
    kit.solid(-4.25, -3.6, -0.82, -0.4, 1)
    kit.solid(-6.65, -6.1, -0.88, -0.35, 1)
    sack(-3.85, -0.6, 0, "pets_cream", "tape_red", "WOOF", 0.3)
    birdcage(-6.4, -0.6, 0, 0.23, 0.4, None, ajar=True)
    kennel(5.6, -0.85, "FREE", 0.35)
    kit.solid(5.04, 6.16, -1.43, -0.27, 1.05)
    kit.sandwich_board(0.35, -1.05, "ACQUIRED.\nWHO'S A\nGOOD EXIT?", ink="sticky", turn=-0.12, font="narrow")
    kit.person(3.2, 2.6)
    kit.person(1.5, -0.9, 0.4)


# ---------------------------------------------------------------- the robot dogs

def strut(a, b, ra, rb, m, seg=8):
    """A thinning limb without ends: joints cover them."""
    a, b = Vector(a), Vector(b)
    o = cyl((a + b) / 2, ra, (b - a).length, m, seg=seg, r2=rb, bevel=0, caps=False)
    for p in o.data.polygons:
        p.use_smooth = True
    o.rotation_euler = (b - a).to_track_quat("Z", "Y").to_euler()


def robodog(x, y, z=0.0, turn=0.0, rear=(-0.28, 0.5), chest=(0.28, 0.5), front_legs=None, back_legs=None, head=(0.5, 0.68), pitch=0.0, roll=0.0,
            shell="white", trim="pets_orange", eyes="glow_cyan", nod=None, scale=1.0):
    """A robot dog about 1 m long in any pose. Points are (how far forward, how high) from the middle of the floor
    under it: `rear` and `chest` are the hips and shoulders, a leg is (knee, foot), one for both sides or [left, right].
    It looks to -Y before it is turned. `nod`: the name of its head as a moving part."""
    front_legs = front_legs or ((0.2, 0.28), (0.3, 0.03))
    back_legs = back_legs or ((-0.38, 0.28), (-0.26, 0.03))

    def p(v, dx=0.0):
        return Vector((dx, -v[0], v[1]))
    with posed(x, y, z, turn, scale):
        a, b = p(rear), p(chest)
        d = b - a
        tilt = -math.atan2(d.z, -d.y)
        mid, up = (a + b) / 2, Vector((0, math.sin(-tilt), math.cos(tilt)))
        rot = (tilt, 0, 0)
        box(mid + up * 0.03, (0.25, d.length + 0.12, 0.15), shell, bevel=0.05, rot=rot)
        box(mid - up * 0.055, (0.2, d.length - 0.02, 0.09), "black", bevel=0.02, rot=rot)
        box(mid + up * 0.107, (0.11, d.length * 0.62, 0.02), "black", bevel=0.006, rot=rot)
        for s in (-1, 1):
            box(mid + up * 0.045 + Vector((s * 0.126, 0, 0)), (0.008, d.length * 0.5, 0.03), trim, bevel=0, rot=rot)
        for joint, legs, (kx, r) in ((a, back_legs, (0.2, 0.082)), (b, front_legs, (0.2, 0.075))):
            pair = legs if isinstance(legs[0][0], tuple) else (legs, legs)
            for s, (knee, foot) in zip((-1, 1), pair):
                j = joint + Vector((s * 0.165, 0, 0))
                cyl(j, r, 0.09, "black", axis="X", seg=14, bevel=0)
                cyl(j + Vector((s * 0.05, 0, 0)), r * 0.55, 0.02, trim, axis="X", seg=10, bevel=0)
                k, f = p(knee, s * kx), p(foot, s * kx)
                strut(joint + Vector((s * kx, 0, 0)), k, 0.056, 0.042, shell)
                sphere(joint + Vector((s * kx, 0, 0)), 0.056, shell, seg=8)
                cyl(k, 0.043, 0.095, "black", axis="X", seg=10, bevel=0)
                strut(k, f, 0.033, 0.023, "paint_silver")
                sphere(f, 0.037, trim, seg=8)
        # a tail with a light on it
        t = a - d.normalized() * 0.08 + up * 0.05
        e = t - d.normalized() * 0.12 + Vector((0, 0, 0.2))
        limb(t, e, 0.011, "black", seg=6, joint=False)
        sphere(e, 0.022, eyes, seg=6)

        def skull():
            h = p(head)
            limb(b + up * 0.03, h, 0.045, "black", seg=8, joint=False)
            before = set(Ctx.collection.objects)
            box((0, -0.03, 0.02), (0.2, 0.24, 0.16), shell, bevel=0.045)
            box((0, -0.152, 0.03), (0.17, 0.02, 0.1), "black", bevel=0.006)
            box((0, -0.17, -0.035), (0.11, 0.1, 0.06), shell, bevel=0.018)
            box((0, -0.222, -0.022), (0.05, 0.012, 0.028), "black", bevel=0)
            for s in (-1, 1):
                if eyes == "glow_amber":  # it is thinking
                    box((s * 0.045, -0.164, 0.035), (0.045, 0.006, 0.012), eyes, bevel=0)
                else:
                    cyl((s * 0.045, -0.164, 0.036), 0.023, 0.006, eyes, axis="Y", seg=8, bevel=0)
                box((s * 0.095, 0.03, 0.1), (0.022, 0.085, 0.13), trim, bevel=0.008, rot=(-0.25, s * 0.18, 0))
            bpy.context.view_layer.update()
            m = Matrix.Translation(h) @ Matrix.Rotation(-pitch, 4, "X") @ Matrix.Rotation(roll, 4, "Y")
            for o in Ctx.collection.objects:
                if o not in before:
                    o.matrix_world = m @ o.matrix_world
        if nod:
            r = Matrix.Rotation(turn, 3, "Z") @ (p(chest) * scale)
            with part(nod, (x + r.x, y + r.y, z + r.z)):
                skull()
        else:
            skull()


SIT = {"rear": (-0.2, 0.19), "chest": (0.1, 0.56), "front_legs": ((0.06, 0.31), (0.17, 0.034)), "back_legs": ((0.06, 0.27), (0.0, 0.034)), "head": (0.24, 0.78)}
BEG = {"rear": (-0.13, 0.19), "chest": (0.0, 0.66), "front_legs": ((0.17, 0.55), (0.27, 0.72)), "back_legs": ((0.14, 0.24), (0.03, 0.034)), "head": (0.12, 0.89), "pitch": 0.2}
STUCK = {"front_legs": (((0.42, 0.33), (0.5, 0.12)), ((0.2, 0.28), (0.28, 0.034))), "back_legs": (((-0.38, 0.28), (-0.22, 0.034)), ((-0.42, 0.29), (-0.34, 0.034))),
         "head": (0.46, 0.7), "roll": 0.3}


def plinth(x, y, r, h, words, glow="glow_cyan"):
    cyl((x, y, h / 2), r, h, "white", seg=24, bevel=0)
    cyl((x, y, h - 0.07), r + 0.006, 0.025, glow, seg=24, bevel=0, caps=False)
    box((x, y - r - 0.012, h - 0.26), (0.86, 0.03, 0.2), "black", bevel=0)
    kit.letters(words, (x, y - r - 0.032, h - 0.26), 0.13, "white", "plain", deep=0.002, wide=0.78)


def hydrant(x, y, m="white"):
    """What a robot dog looks for on a walk: a hydrant that charges."""
    cyl((x, y, 0.03), 0.19, 0.06, m, seg=14, bevel=0.01)
    cyl((x, y, 0.33), 0.125, 0.6, m, seg=14, bevel=0)
    for z in (0.12, 0.58):
        cyl((x, y, z), 0.155, 0.045, "pets_orange", seg=14, bevel=0)
    sphere((x, y, 0.62), 0.128, m, scale=(1, 1, 0.95), seg=10)
    cyl((x, y, 0.77), 0.03, 0.06, "pets_orange", seg=6, bevel=0)
    for s in (-1, 1):
        cyl((x + s * 0.15, y, 0.43), 0.052, 0.1, "pets_orange", axis="X", seg=8, bevel=0)
    cyl((x, y - 0.14, 0.4), 0.07, 0.08, "black", axis="Y", seg=10, bevel=0)
    cyl((x, y - 0.183, 0.4), 0.05, 0.008, "glow_cyan", axis="Y", seg=12, bevel=0)
    pts = [(x + 0.2, y, 0.43), (x + 0.32, y - 0.02, 0.3), (x + 0.36, y - 0.06, 0.06), (x + 0.28, y - 0.2, 0.02), (x + 0.08, y - 0.3, 0.02), (x - 0.12, y - 0.28, 0.02)]
    for p, q in zip(pts, pts[1:]):
        limb(p, q, 0.014, "black", seg=5)


def ai():
    # dark walls: the dogs are white
    kit.shop_room(-6.95, 6.95, floor="white", walls="black", light="glow_cool", rows=3)
    front("white", "white", "black", "GOOD BOY 2.0", "tech", -4.6)
    for s in (-1, 1):
        paw(s * 5.6, -0.145, 3.7, 0.29, "pets_orange", 0.03)
    # on show, one behind each pane
    y, h = 0.98, 0.86
    a, b, c, d = -3.1, -1.27, 0.57, 2.4
    plinth(a, y, 0.62, h, "SIT: INCLUDED")
    with part("move_turn_sitting", (a, y, h)):
        cyl((a, y, h + 0.012), 0.5, 0.024, "black", seg=20, bevel=0)
        robodog(a, y, h + 0.024, 0.8, **SIT, scale=1.28)
    plinth(b, y, 0.62, h, "BEG: ADD-ON")
    robodog(b, y, h, 0.4, **BEG, nod="move_nod_begging", scale=1.2)
    plinth(c, y, 0.66, h, "WALK: BETA", glow="glow_amber")
    robodog(c, y, h, 1.0, **STUCK, eyes="glow_amber", scale=1.18)
    # a loading sign over the one that froze
    box((c, y + 0.4, 1.5), (0.05, 0.05, 1.3), "white", bevel=0)
    box((c, y + 0.31, 2.12), (1.56, 0.05, 0.6), "white", bevel=0.02)
    box((c, y + 0.283, 2.12), (1.5, 0.02, 0.54), "black", bevel=0)
    kit.letters("GOOD BOY IS LOADING", (c, y + 0.27, 2.28), 0.16, "white", "narrow", deep=0.002, wide=1.38)
    box((c, y + 0.27, 2.12), (1.34, 0.008, 0.11), "white", bevel=0)
    box((c - 0.08, y + 0.263, 2.12), (1.14, 0.01, 0.075), "glow_amber", bevel=0)
    with part("move_blink_loading", (c + 0.57, y + 0.263, 2.12)):
        box((c + 0.57, y + 0.263, 2.12), (0.12, 0.01, 0.075), "glow_amber", bevel=0)
    kit.letters("99%  (SINCE TUESDAY)", (c, y + 0.27, 1.95), 0.15, "glow_amber", "narrow", deep=0.002, wide=1.38)
    # the next one is still in its box
    plinth(d, y, 0.62, h, "2.1: WAITLIST")
    box((d, y, h + 0.36), (0.74, 0.62, 0.72), "white", bevel=0.012, rot=(0, 0, 0.2))
    box((d, y, h + 0.36), (0.12, 0.632, 0.732), "pets_orange", bevel=0, rot=(0, 0, 0.2))
    with posed(d, y, h, 0.2):
        for k in range(6):  # it does not need to breathe, but it sells better
            cyl((-0.29 + (k % 3) * 0.09, -0.312, 0.5 + 0.1 * (k // 3)), 0.027, 0.006, "black", axis="Y", seg=8, bevel=0)
        paw(0.21, -0.311, 0.22, 0.12, "pets_orange", 0.006)
    # the plans, on the pane
    px, py = 5.16, -0.02
    box((px, py + 0.04, 1.62), (3.0, 0.06, 2.02), "black", bevel=0.015)
    kit.letters("CHOOSE YOUR BEST FRIEND", (px, py + 0.006, 2.44), 0.22, "white", "narrow", deep=0.002, wide=2.7)
    for k, (name, what, price, m) in enumerate((("BASIC", "FETCH", "$9", "white"), ("PRO", "FETCH AND RETURN", "$29", "pets_orange"),
                                                ("ENTERPRISE", "STAYS WITH YOU", "CALL US", "white"))):
        z = 2.0 - k * 0.56
        box((px, py, z), (2.8, 0.03, 0.49), m, bevel=0)
        kit.letters(name, (px - 1.3, py - 0.02, z + 0.14), 0.15, "black", "narrow", deep=0.002, align="LEFT")
        kit.letters(what, (px - 1.3, py - 0.02, z - 0.08), 0.28, "black", "tall", deep=0.002, align="LEFT", wide=1.8)
        kit.letters(price, (px + 0.98, py - 0.02, z), 0.3, "black", "tall", deep=0.002, wide=0.68)
    # the wall behind them
    box((-2.2, 3.1, 2.3), (4.8, 0.08, 0.86), "screen_cyan", bevel=0)
    kit.letters("WHO'S A GOOD BOY?", (-2.2, 3.05, 2.42), 0.42, "glow_cyan", "tech", deep=0.002, wide=4.4).data.resolution_u = 1
    kit.letters("free plan: 5 answers a day", (-2.2, 3.05, 2.04), 0.19, "white", "narrow", deep=0.002, wide=4.2)
    # left of the door: who may come in
    box((-6.05, 0.45, 1.3), (1.3, 0.08, 1.6), "white", bevel=0.02)
    box((-6.05, 0.4, 1.3), (1.22, 0.01, 1.52), "screen_cyan", bevel=0)
    kit.letters("REAL DOGS\nMUST WAIT\nOUTSIDE", (-6.05, 0.39, 1.6), 0.25, "glow_cyan", "tall", deep=0.002, wide=1.05)
    paw(-6.05, 0.394, 0.86, 0.23, "white", 0.01)
    box((-6.05, 0.5, 0.26), (0.5, 0.4, 0.5), "white", bevel=0)
    # a real one, looking in
    puppy(-2.15, -0.75, 0, math.pi - 0.25, scale=1.45, seg=10, ears="black", collar="pets_orange")
    limb((-1.55, -0.6, 0), (-1.55, -0.6, 0.85), 0.03, "black", seg=8)
    pts = [(-1.55, -0.6, 0.75), (-1.72, -0.62, 0.45), (-1.92, -0.64, 0.36), (-2.11, -0.64, 0.46)]
    for p, q in zip(pts, pts[1:]):
        bar(p, q, 0.01, "pets_orange")
    kit.solid(-2.36, -1.85, -1.1, -0.43, 0.85)
    kit.solid(-1.85, -1.5, -0.68, -0.55, 0.85)
    hydrant(6.3, -0.75)
    kit.solid(6.1, 6.62, -0.98, -0.54, 0.8)
    kit.sandwich_board(2.4, -1.05, "NO WALKS\nNO MESS\nNO REFUNDS", m="white", ink="black", font="tall", turn=0.1)
    kit.person(-2.85, -0.85, math.pi)


MODELS = {
    "row_pets": ("four-storey rose stucco town house with a curved Dutch gable, shutters and iron balconies over a shop, 16 m wide", house),
    "row_pets_people": ("shop floor: a pet shop with an aquarium, a parrot, bird cages and a puppy pen", people),
    "row_pets_closing": ("shop floor: the pet shop's last weeks, its tank and pen empty", closing),
    "row_pets_ai": ("shop floor: a showroom of subscription robot dogs", ai),
}
