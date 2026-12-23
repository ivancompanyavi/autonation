"""Street furniture: benches, lamps, bins, planters and the rest of what stands on a pavement.

One family, so that any of it can stand next to any other: dark green cast iron, dark timber, a little brass. It is
serious furniture; the joke is only in the small print on its plates.
"""
import math
import random

import bpy  # noqa: I001 (bpy must come first: it makes bmesh importable)
import bmesh
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

from library import kit
from plants import Leaves
from shapes import Ctx, box, cyl, limb, part, sphere, torus

FLAT = {
    "furniture_iron": ((0.09, 0.17, 0.145), 0.25, 0.42),
    "furniture_petal": ((0.86, 0.36, 0.50), 0.0, 0.6),
    "furniture_cream": ((0.92, 0.87, 0.76), 0.0, 0.75),
    "furniture_mint": ((0.22, 0.74, 0.60), 0.0, 0.35),
    "furniture_lilac": ((0.52, 0.40, 0.78), 0.0, 0.6),
}
IRON = "furniture_iron"


# ---------------------------------------------------------------- shapes this module adds

def mesh(verts, faces, m, smooth=False, uvs=None):
    """Any mesh. With `uvs` (one a corner, in metres / 1.5) it keeps them: for grain that must follow a plank."""
    me = bpy.data.meshes.new("mesh")
    me.from_pydata([tuple(v) for v in verts], [], faces)
    if uvs:
        layer = me.uv_layers.new(name="UVMap")
        for k, uv in enumerate(uvs):
            layer.data[k].uv = uv
        bm = bmesh.new()  # the exporter wants triangles for the normal map
        bm.from_mesh(me)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bm.to_mesh(me)
        bm.free()
    for p in me.polygons:
        p.use_smooth = smooth
    me.materials.append(Ctx.material(m))
    o = bpy.data.objects.new("mesh", me)
    o.location.z = Ctx.lift
    if uvs:
        o["finished"] = True
    if Ctx.part:
        o["part"] = Ctx.part
    Ctx.collection.objects.link(o)
    return o


def lathe(profile, m, seg=16, c=(0, 0, 0), crease=32, start=0.0, cap=True):
    """A turned post: `profile` is (radius, height) from the bottom up. Bends sharper than `crease` degrees stay sharp.
    cap: close the top (a hoop has none)."""
    at = Vector(c)
    rings, faces, verts = [], [], []

    def ring(r, z):
        k = len(verts)
        verts.extend(at + Vector((r * math.cos(start + i * math.tau / seg), r * math.sin(start + i * math.tau / seg), z)) for i in range(seg))
        return k
    ways = [math.atan2(b[1] - a[1], b[0] - a[0]) for a, b in zip(profile, profile[1:])]
    below = None
    for k, (a, b) in enumerate(zip(profile, profile[1:])):
        lo = below if below is not None else ring(*a)
        hi = ring(*b)
        for i in range(seg):
            j = (i + 1) % seg
            faces.append((lo + i, lo + j, hi + j, hi + i))
        rings.append(hi)
        turn = abs((ways[k + 1] - ways[k] + math.pi) % math.tau - math.pi) if k + 1 < len(ways) else 9
        below = hi if turn < math.radians(crease) else None
    o = mesh(verts, faces, m, True)
    if cap and profile[-1][0] > 0.002:
        k = len(verts)
        mesh([at + Vector((profile[-1][0] * math.cos(start + i * math.tau / seg), profile[-1][0] * math.sin(start + i * math.tau / seg), profile[-1][1])) for i in range(seg)],
             [tuple(range(seg))], m)
    return o


def bend(points, n=4, closed=False):
    """A smooth line through the points, with n steps between two of them."""
    p = [Vector(q) for q in points]
    out = []
    count = len(p) if closed else len(p) - 1
    for i in range(count):
        a, b, c, d = ((p[(i + k) % len(p)] if closed else p[min(max(i + k, 0), len(p) - 1)]) for k in (-1, 0, 1, 2))
        for s in range(n):
            t = s / n
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3))
    if not closed:
        out.append(p[-1])
    return out


def tube(points, r, m, sides=6, closed=False, ends=True):
    """A bent pipe in one piece, without joints. `r` may be a list, one a point."""
    p = [Vector(q) for q in points]
    n = len(p)
    verts, faces = [], []
    normal = None
    for i in range(n):
        a = p[i - 1] if i or closed else p[i]
        b = p[(i + 1) % n] if i < n - 1 or closed else p[i]
        d = (b - a).normalized()
        if normal is None:
            normal = d.orthogonal().normalized()
        normal = (normal - d * normal.dot(d)).normalized()
        side = d.cross(normal)
        rr = r[i] if isinstance(r, (list, tuple)) else r
        verts.extend(p[i] + (normal * math.cos(k * math.tau / sides) + side * math.sin(k * math.tau / sides)) * rr for k in range(sides))
    for i in range(n if closed else n - 1):
        j = (i + 1) % n
        for k in range(sides):
            q = (k + 1) % sides
            faces.append((i * sides + k, i * sides + q, j * sides + q, j * sides + k))
    if ends and not closed:
        faces.append(tuple(reversed(range(sides))))
        faces.append(tuple(range((n - 1) * sides, n * sides)))
    return mesh(verts, faces, m, True)


def strap(points, wide, thick, m, x=0.0):
    """A flat iron bar bent in the plane (y, z), `wide` along X: scrolls, arms, mudguards."""
    p = [Vector((0, *q)) if len(q) == 2 else Vector(q) for q in points]
    n = len(p)
    inner, outer = [], []
    for i in range(n):
        d = (p[min(i + 1, n - 1)] - p[max(i - 1, 0)]).normalized()
        s = Vector((0, -d.z, d.y)) * thick / 2
        inner.append(p[i] - s)
        outer.append(p[i] + s)
    a, b = Vector((x - wide / 2, 0, 0)), Vector((x + wide / 2, 0, 0))
    verts, faces = [], []
    for one, two in (((inner, a), (inner, b)), ((outer, b), (outer, a)), ((outer, a), (inner, a)), ((inner, b), (outer, b))):
        k = len(verts)
        for i in range(n):
            verts += [one[0][i] + one[1], two[0][i] + two[1]]
        faces += [(k + 2 * i, k + 2 * i + 2, k + 2 * i + 3, k + 2 * i + 1) for i in range(n - 1)]
    k = len(verts)
    verts += [inner[0] + a, inner[0] + b, outer[0] + b, outer[0] + a, inner[-1] + a, inner[-1] + b, outer[-1] + b, outer[-1] + a]
    faces += [(k, k + 1, k + 2, k + 3), (k + 7, k + 6, k + 5, k + 4)]
    return mesh(verts, faces, m, True)


def spiral(y, z, r0, r1, a0, turns, n=12):
    """Points of a scroll round (y, z), from radius r0 at angle a0 (degrees) to r1; negative turns go clockwise."""
    return [(y + (r0 + (r1 - r0) * k / n) * math.cos(math.radians(a0) + turns * math.tau * k / n),
             z + (r0 + (r1 - r0) * k / n) * math.sin(math.radians(a0) + turns * math.tau * k / n)) for k in range(n + 1)]


class Timber:
    """Planks with their long edges taken off and the grain along them, all in one mesh."""

    def __init__(self, m="wood"):
        self.m, self.v, self.f, self.uv, self.n = m, [], [], [], 0

    def plank(self, c, long, wide, thick, along="X", tip=0.0, edge=0.006, ends=True):
        """`tip`: turned about its length, radians. ends: no end faces if they can't be seen. along: "X", "Y" or "Z" (upright, its wide side facing Y)."""
        w, t, e = wide / 2, thick / 2, edge
        ring = [(-w + e, -t), (w - e, -t), (w, -t + e), (w, t - e), (w - e, t), (-w + e, t), (-w, t - e), (-w, -t + e)] if e else [(-w, -t), (w, -t), (w, t), (-w, t)]
        n = len(ring)
        turn = Matrix.Rotation(tip, 3, "X")
        place = {"X": lambda s, a, b: turn @ Vector((s, a, b)), "Y": lambda s, a, b: Vector((a, s, b)),
                 "Z": lambda s, a, b: Vector((a, b, s))}[along]
        flip = along != "X"
        k, off = len(self.v), self.n * 0.137
        self.n += 1
        for s in (-long / 2, long / 2):
            self.v += [Vector(c) + place(s, a, b) for a, b in ring]
        run = 0.0
        for i in range(n):
            j = (i + 1) % n
            step = math.dist(ring[i], ring[j])
            f = [(k + i, run, 0), (k + j, run + step, 0), (k + n + j, run + step, long), (k + n + i, run, long)]
            run += step
            self._face(f, off, not flip)
        for side in (0, 1) if ends else ():
            f = [(k + n * side + i, ring[i][0], ring[i][1]) for i in range(n)]
            self._face(f, off, (side == 0) != flip)

    def _face(self, f, off, back):
        if back:
            f = f[::-1]
        self.f.append(tuple(q[0] for q in f))
        self.uv += [(q[1] / 1.5 + off, q[2] / 1.5 + off * 2) for q in f]

    def done(self):
        return mesh(self.v, self.f, self.m, uvs=self.uv)


class posed:  # noqa: N801 (used like kit.placed)
    """What is made inside is moved by a matrix: for things that lean or lie."""

    def __init__(self, matrix):
        self.matrix = matrix

    def __enter__(self):
        self.before = set(Ctx.collection.objects)

    def __exit__(self, *_):
        bpy.context.view_layer.update()
        for o in Ctx.collection.objects:
            if o not in self.before:
                o.matrix_world = self.matrix @ o.matrix_world


def words_on(words, c, size, m, font="plain", deep=0.001, wide=None, coarse=38):
    """`kit.letters` with fewer corners on its curves (bends under `coarse` degrees are cut, but not where two straight strokes meet): small print is long."""
    o = kit.letters(words, c, size, m, font, deep=deep, wide=wide)
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bm = bmesh.new()
    bm.from_mesh(me)
    if deep < 0.01 or size < 0.2:
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        size = o.data.size
        curved = [v for v in bm.verts if all(e.calc_length() < size * 0.2 for e in v.link_edges if len(e.link_faces) == 1)]
        bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(coarse), verts=curved, edges=bm.edges)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bm.to_mesh(me)
    bm.free()
    flat = bpy.data.objects.new("txt", me)
    flat.location, flat.rotation_euler = o.location, o.rotation_euler
    if Ctx.part:
        flat["part"] = Ctx.part
    Ctx.collection.objects.link(flat)
    bpy.data.objects.remove(o)
    return flat


def round_letters(words, z, r, size, m, font="plain", at=0.0):
    """Printed letters bent round an upright post of radius r; `at`: degrees from the front, to the right."""
    o = words_on(words, (0, 0, 0), size, m, font)
    me = o.data
    bpy.data.objects.remove(o)
    for v in me.vertices:
        a = v.co.x / r + math.radians(at)
        v.co = (r * math.sin(a), -r * math.cos(a), z + v.co.y)
    p = bpy.data.objects.new("txt", me)
    p.location.z = Ctx.lift
    Ctx.collection.objects.link(p)
    return p


def print_on(c, w, h, m):
    """A printed rectangle on something that faces -Y: two triangles, no thickness."""
    x, y, z = c
    mesh([(x - w / 2, y, z - h / 2), (x + w / 2, y, z - h / 2), (x + w / 2, y, z + h / 2), (x - w / 2, y, z + h / 2)], [(0, 1, 2, 3)], m)


def plate(words, c, w, h, size, m="brass", ink="black", font="tall", screws=True):
    """A small cast plate with small print, screwed to something that faces -Y."""
    x, y, z = c
    box((x, y, z), (w, 0.012, h), m, bevel=0.003)
    words_on(words, (x, y - 0.011, z), size, ink, font, deep=0.001, wide=w * 0.78)
    if screws:
        for s in (-1, 1):
            cyl((x + s * (w / 2 - 0.012), y - 0.008, z), 0.005, 0.006, ink, axis="Y", seg=5, bevel=0)


# ---------------------------------------------------------------- the furniture

def bench():
    back = bend([(0.31, 0.02), (0.25, 0.10), (0.19, 0.26), (0.185, 0.42), (0.235, 0.62), (0.31, 0.86)], 3)
    arm = bend([(-0.33, 0.02), (-0.27, 0.07), (-0.235, 0.2), (-0.255, 0.38), (-0.285, 0.52), (-0.245, 0.635), (-0.12, 0.665), (0.05, 0.655), (0.245, 0.665)], 3)
    for x in (-0.84, 0.0, 0.84):
        middle = x == 0
        strap(back, 0.05, 0.026, IRON, x)
        strap(arm[:10] if middle else arm, 0.05, 0.026, IRON, x)
        strap(bend([(-0.265, 0.415), (-0.1, 0.405), (0.06, 0.39), (0.19, 0.385)], 2), 0.05, 0.03, IRON, x)
        strap(bend([(-0.24, 0.22), (-0.12, 0.3), (0.0, 0.32), (0.11, 0.3), (0.2, 0.22)], 2), 0.035, 0.018, IRON, x)
        for y in (-0.33, 0.31):
            box((x, y, 0.012), (0.08, 0.09, 0.024), IRON, bevel=0)
        if not middle:
            strap(spiral(-0.185, 0.555, 0.075, 0.02, 150, -1.25, 11), 0.035, 0.014, IRON, x)
            strap(spiral(0.0, 0.235, 0.075, 0.075, 90, 1, 10), 0.03, 0.014, IRON, x)
    wood = Timber()
    for y, z, tip in ((-0.262, 0.437, 0.22), (-0.182, 0.445, 0.02), (-0.102, 0.440, -0.07), (-0.022, 0.434, -0.08), (0.058, 0.428, -0.08), (0.136, 0.424, -0.06)):
        wood.plank((0, y, z), 1.8, 0.068, 0.03, tip=tip)
    for y, z, tip in ((0.166, 0.525, 1.33), (0.190, 0.612, 1.29), (0.217, 0.699, 1.27), (0.245, 0.786, 1.26), (0.272, 0.870, 1.26)):
        wood.plank((0, y, z), 1.8, 0.075, 0.028, tip=tip)
    wood.done()
    with posed(Matrix.Translation((0, 0.226, 0.79)) @ Matrix.Rotation(-0.31, 4, "X")):
        plate("IN LOVING MEMORY OF THE LUNCH BREAK", (0, 0, 0), 0.62, 0.052, 0.040)
    kit.solid(-0.92, 0.92, -0.34, 0.33, 0.9)


def street_lamp():
    # an eight-sided foot, a turned base, a slim shaft
    lathe([(0.23, 0), (0.23, 0.07), (0.19, 0.10), (0.175, 0.55), (0.19, 0.58), (0.19, 0.63), (0.15, 0.67)], IRON, 8, start=math.pi / 8)
    lathe([(0.15, 0.67), (0.105, 0.80), (0.085, 0.98), (0.10, 1.0), (0.10, 1.05), (0.075, 1.08), (0.062, 2.4), (0.05, 4.32), (0.075, 4.35), (0.075, 4.40), (0.05, 4.43),
           (0.045, 4.72), (0.065, 4.74), (0.065, 4.77), (0.03, 4.82), (0.045, 4.87), (0.03, 4.93), (0.0, 5.0)], IRON, 12)
    box((0, -0.178, 0.33), (0.10, 0.02, 0.30), IRON, bevel=0.006)
    cyl((0.03, -0.19, 0.33), 0.009, 0.012, "brass", axis="Y", seg=6, bevel=0)
    for s in (-1, 1):
        # the arm, its scroll and the bell that hangs from it
        tube(bend([(s * 0.04, 0, 4.42), (s * 0.22, 0, 4.50), (s * 0.40, 0, 4.72), (s * 0.60, 0, 4.86), (s * 0.78, 0, 4.80), (s * 0.82, 0, 4.66)], 2), 0.022, IRON, 6)
        tube([(s * q[0], 0, q[1]) for q in spiral(0.225, 4.655, 0.115, 0.03, -75, 1.15, 13)], 0.011, IRON, 5)
        lathe([(0.262, 4.36), (0.255, 4.385), (0.225, 4.43), (0.15, 4.50), (0.075, 4.54), (0.055, 4.60), (0.055, 4.64), (0.03, 4.68)], IRON, 14, (s * 0.82, 0, 0), crease=50)
        lathe([(0.0, 4.30), (0.09, 4.312), (0.17, 4.345), (0.215, 4.40)], "glow_lamp", 14, (s * 0.82, 0, 0), crease=60)
        lathe([(0.21, 4.375), (0.255, 4.372)], IRON, 14, (s * 0.82, 0, 0), cap=False)
    # two bars for a banner, on the right
    for z in (2.62, 3.86):
        lathe([(0.072, -0.05), (0.08, -0.04), (0.08, 0.04), (0.072, 0.05)], IRON, 10, (0, 0, z), cap=False)
        tube([(0.06, 0, z), (0.74, 0, z)], 0.013, IRON, 6)
        sphere((0.755, 0, z), 0.026, "brass", seg=6)
        up = -1 if z > 3 else 1
        tube(bend([(0.06, 0, z - 0.2 * up * -1), (0.16, 0, z + 0.06 * up), (0.30, 0, z + 0.012 * up)], 3), 0.009, IRON, 5, ends=False)
    plate("LAMP 404\nLIGHT NOT FOUND", (0, -0.092, 1.62), 0.17, 0.085, 0.034)
    box((0, -0.075, 1.62), (0.05, 0.03, 0.05), IRON, bevel=0)
    kit.solid(-0.21, 0.21, -0.21, 0.21, 2.2)


def crumple(x, y, z, r, seed, m="paper"):
    """A ball of crumpled paper."""
    rnd = random.Random(seed)
    o = sphere((x, y, z), r, m, seg=6)
    for v in o.data.vertices:
        v.co *= rnd.uniform(0.7, 1.15)
    for p in o.data.polygons:
        p.use_smooth = False


def litter_bin():
    w, d = 1.10, 0.50
    for sx in (-1, 1):
        for sy in (-1, 1):
            box((sx * (w / 2 - 0.03), sy * (d / 2 - 0.03), 0.56), (0.06, 0.06, 1.12), IRON, bevel=0.006)
            cyl((sx * (w / 2 - 0.03), sy * (d / 2 - 0.03), 0.01), 0.045, 0.02, IRON, seg=8, bevel=0)
    box((0, 0, 0.41), (w - 0.08, d - 0.09, 0.66), "black", bevel=0)
    wood = Timber()
    for k in range(9):
        for sy in (-1, 1):
            wood.plank((-0.4365 + k * 0.1091, sy * (d / 2 - 0.028), 0.41), 0.60, 0.096, 0.022, "Z", ends=False)
    for k in range(3):
        for sx in (-1, 1):
            wood.plank((sx * (w / 2 - 0.028), 0, 0.41), 0.60, 0.096, 0.022, "Z", ends=False)
            for q in range(len(wood.v) - 16, len(wood.v)):  # turned to face the end
                v = wood.v[q]
                wood.v[q] = Vector((sx * (w / 2 - 0.028) - (v.y), (k - 1) * 0.118 + (v.x - sx * (w / 2 - 0.028)), v.z))
    wood.done()
    for z in (0.085, 0.735):
        box((0, 0, z), (w + 0.01, d + 0.01, 0.045), IRON, bevel=0.006)
    # the head: a wall with two mouths, dark behind them, open to both sides of the street
    holes = [(x - 0.17, x + 0.17, 0.885, 1.015) for x in (-0.255, 0.255)]
    for sy in (0, 1):
        with kit.placed(turn=math.pi * sy):
            kit.wall(-w / 2 + 0.03, w / 2 - 0.03, 0.75, 1.12, IRON, holes, y=-d / 2 + 0.02, thick=0.03)
            for i, x in enumerate((-0.255, 0.255)):
                for zz in (0.88, 1.02):
                    box((x, -d / 2 + 0.012, zz), (0.37, 0.03, 0.014), "brass", bevel=0)
                for s in (-1, 1):
                    box((x + s * 0.178, -d / 2 + 0.012, 0.95), (0.014, 0.03, 0.126), "brass", bevel=0)
                words_on(("WASTE", "TRAINING DATA")[i], (x, -d / 2 + 0.012, 1.066), 0.07, "furniture_cream", "tall", deep=0.001, wide=0.40)
            if not sy:
                words_on("BOTH ARE COLLECTED BY THE SAME TRUCK", (0, -d / 2 + 0.012, 0.815), 0.05, "furniture_cream", "tall", deep=0.001, wide=0.9)
    box((0, 0, 0.935), (w - 0.14, d - 0.12, 0.36), "black", bevel=0)
    for sx in (-1, 1):
        box((sx * (w / 2 - 0.045), 0, 0.935), (0.03, d - 0.08, 0.37), IRON, bevel=0)
    # what did not quite go in
    for (x, z, r, s) in ((0.17, 0.925, 0.045, 1), (0.25, 0.932, 0.05, 2), (0.34, 0.92, 0.04, 3), (0.29, 0.975, 0.035, 5)):
        crumple(x, -0.205, z, r, s)
    box((0.21, -0.225, 0.945), (0.10, 0.14, 0.004), "paper", bevel=0, rot=(0.35, 0.1, 0.2))
    # a low hipped lid
    lid(w + 0.10, d + 0.10, 1.12, 0.035, 0.085, IRON)
    kit.solid(-w / 2, w / 2, -d / 2, d / 2, 1.24)


def lid(w, d, z, edge, rise, m, y=0.0, top=0.42):
    """A slab with four slopes on it, its flat top `top` of its size."""
    a, b = w / 2, d / 2
    v = [Vector((sx * a * k, y + sy * b * k2, h)) for (k, k2, h) in ((1, 1, z), (1, 1, z + edge), (1 - (1 - top) * d / w, top, z + edge + rise))
         for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    f = [(3, 2, 1, 0), (8, 9, 10, 11)]
    for r in (0, 4):
        f += [(r + i, r + (i + 1) % 4, r + 4 + (i + 1) % 4, r + 4 + i) for i in range(4)]
    return mesh(v, f, m)


def flower(x, y, z, r, m, rnd):
    """Five petals round a yellow eye."""
    tip = Matrix.Rotation(rnd.uniform(0, 6.3), 3, "Z") @ Matrix.Rotation(rnd.uniform(0.1, 0.8), 3, "X")
    turn = Matrix.Rotation(rnd.uniform(0, 6.3), 3, "Z") @ tip
    c = Vector((x, y, z))
    v = [c]
    for k in range(10):
        a, rr = k * math.tau / 10, r if k % 2 == 0 else r * 0.74
        v.append(c + turn @ Vector((rr * math.cos(a), rr * math.sin(a), r * 0.35 if k % 2 == 0 else r * 0.2)))
    mesh(v, [(0, 1 + k, 1 + (k + 1) % 10) for k in range(10)], m)
    e = [c + turn @ Vector((r * 0.24 * math.cos(k * math.tau / 5), r * 0.24 * math.sin(k * math.tau / 5), r * 0.2)) for k in range(5)]
    mesh(e, [tuple(range(5))], "jacket_yellow")


def planter():
    w, d, h = 1.6, 0.8, 0.52
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * (w / 2 - 0.045), sy * (d / 2 - 0.045)
            box((x, y, 0.31), (0.09, 0.09, 0.56), IRON, bevel=0.008)
            box((x, y, 0.6), (0.11, 0.11, 0.025), IRON, bevel=0)
            sphere((x, y, 0.645), 0.04, IRON, seg=7)
            cyl((x, y, 0.017), 0.05, 0.034, IRON, seg=6, bevel=0)
    box((0, 0, 0.32), (w - 0.13, d - 0.13, 0.46), "black", bevel=0)
    wood = Timber()
    for k in range(4):
        z = 0.142 + k * 0.117
        for s in (-1, 1):
            wood.plank((0, s * (d / 2 - 0.055), z), w - 0.18, 0.108, 0.03, "X", tip=math.pi / 2, ends=False)
            wood.plank((s * (w / 2 - 0.055), 0, z), d - 0.18, 0.03, 0.108, "Y", ends=False)
    wood.done()
    for s in (-1, 1):
        box((0, s * (d / 2 - 0.05), h + 0.045), (w - 0.18, 0.07, 0.022), IRON, bevel=0)
        box((s * (w / 2 - 0.05), 0, h + 0.045), (0.07, d - 0.18, 0.022), IRON, bevel=0)
    box((0, 0, 0.545), (w - 0.18, d - 0.18, 0.03), "bark", bevel=0)
    rnd = random.Random(4)
    big = Leaves((0, 0, 0.45), (0.62, 0.30, 0.42), 1, tint=(1.5, 1.6, 1.3))
    for (cx, cy, r, n) in ((-0.42, 0.06, 0.25, 34), (0.06, 0.08, 0.32, 46), (0.48, 0.05, 0.24, 34)):
        for k in range(n):
            z = 1 - 1.15 * (k + 0.5) / n
            a, s = k * 2.39996, math.sqrt(max(0, 1 - z * z))
            out = Vector((s * math.cos(a), s * math.sin(a) * 0.8, max(z, 0) + 0.12))
            big.card(Vector((cx, cy, 0.60)) + out * r * 0.45, out + Vector((0, 0, 0.15)), r * rnd.uniform(0.95, 1.2), rnd)
    low = random.Random(8)
    for k in range(56):  # what grows low, and over the edge
        x, s = low.uniform(-0.68, 0.68), (-1 if k % 3 else 1)
        big.card((x, s * low.uniform(0.2, 0.29), 0.57), (low.gauss(0, 0.5), s * 0.6, low.uniform(0.35, 1.0)), low.uniform(0.19, 0.27), low)
    big.done()
    for k in range(44):
        x = -0.62 + 1.24 * ((k * 0.618) % 1)
        s = -1 if k % 4 else 1
        m = ("furniture_petal", "furniture_cream", "furniture_lilac")[int((x + 0.7) * 3.4 + rnd.uniform(-0.4, 0.4)) % 3]
        y = rnd.uniform(0.17, 0.31)
        flower(x, s * y, 0.86 - 0.75 * y + rnd.uniform(-0.03, 0.03), rnd.uniform(0.026, 0.038), m, rnd)
    plate("PLEASE DO NOT PROMPT THE FLOWERS", (0, -d / 2 + 0.031, 0.376), 0.64, 0.07, 0.05)
    kit.solid(-w / 2, w / 2, -d / 2, d / 2, 0.9)


def tree_grate():
    box((0, 0, -0.012), (1.54, 1.54, 0.03), "bark", bevel=0)
    top, t = 0.022, 0.026
    for s in (-1, 1):
        box((0, s * 0.78, 0.008), (1.6, 0.04, 0.034), IRON, bevel=0.004)
        box((s * 0.78, 0, 0.008), (0.04, 1.52, 0.034), IRON, bevel=0.004)
    # squares within squares, held by ribs, round a hole for the trunk
    for half in (0.715, 0.655, 0.595, 0.535, 0.475, 0.415):
        for s in (-1, 1):
            box((0, s * half, top - t / 2 - 0.003), (half * 2 + 0.034, 0.034, t), IRON, bevel=0)
            box((s * half, 0, top - t / 2 - 0.0035), (0.034, half * 2 - 0.034, t), IRON, bevel=0)
    for k in range(8):
        a = k * math.pi / 4
        r0, r1 = 0.36, 0.757 if k % 2 == 0 else 1.06
        box(((r0 + r1) / 2 * math.cos(a), (r0 + r1) / 2 * math.sin(a), 0.010), (r1 - r0, 0.04, 0.03), IRON, bevel=0, rot=(0, 0, a))
    lathe([(0.33, 0.0), (0.33, 0.028), (0.392, 0.028), (0.392, 0.0)], IRON, 24, cap=False)
    # the guard: slim bars that lean out at the top, three hoops
    for k in range(10):
        a = (k + 0.5) * math.tau / 10
        c, s = math.cos(a), math.sin(a)
        tube([(r * c, r * s, z) for r, z in ((0.355, 0.02), (0.30, 0.10), (0.285, 0.75), (0.285, 1.42), (0.315, 1.58), (0.355, 1.625), (0.363, 1.645), (0.37, 1.66))],
             [0.0085] * 5 + [0.009, 0.018, 0.008], IRON, 5)
    for z in (0.16, 0.86, 1.44):
        lathe([(0.272, z - 0.018), (0.297, z - 0.018), (0.297, z + 0.018), (0.272, z + 0.018), (0.272, z - 0.018)], IRON, 20, cap=False)
    plate("TREE 1.0\nSTILL IN PRODUCTION", (0, -0.305, 1.17), 0.25, 0.12, 0.046)
    for z in (1.2, 1.14):
        box((0, -0.293, z), (0.22, 0.012, 0.012), IRON, bevel=0)
    kit.solid(-0.34, 0.34, -0.34, 0.34, 1.65)


def wheel(x, z, r, tyre=0.018, spokes=10, m="paint_silver"):
    torus((x, 0, z), r - tyre, tyre, "tyre", axis="Y", seg=20, sides=4)
    torus((x, 0, z), r - tyre * 2.3, tyre * 0.62, m, axis="Y", seg=20, sides=3)
    cyl((x, 0, z), 0.02, 0.09, m, axis="Y", seg=6, bevel=0)
    for k in range(spokes):
        a = k * math.tau / spokes
        c, s, y = math.cos(a), math.sin(a), 0.032 * (-1 if k % 2 else 1)
        tube([(x + 0.02 * c, y, z + 0.02 * s), (x + (r - tyre * 2) * c, 0, z + (r - tyre * 2) * s)], 0.0022, m, 3, ends=False)


def arc(x, z, r, a0, a1, n=8):
    """Points round a wheel, for a mudguard (in the plane of `strap`, which is turned to X by the caller)."""
    return [(x + r * math.cos(math.radians(a0 + (a1 - a0) * k / n)), z + r * math.sin(math.radians(a0 + (a1 - a0) * k / n))) for k in range(n + 1)]


def bicycle(m, low=False, basket=False):
    """A city bicycle that points to +X, 1.75 m long. low: a frame to step through."""
    rear, frontw, bb = Vector((-0.53, 0, 0.34)), Vector((0.55, 0, 0.34)), Vector((-0.09, 0, 0.29))
    seat, head0, head1 = Vector((-0.235, 0, 0.80)), Vector((0.375, 0, 0.665)), Vector((0.325, 0, 0.87))
    wheel(rear.x, rear.z, 0.34)
    wheel(frontw.x, frontw.z, 0.34)
    tube([bb, seat], 0.016, m, 7)
    tube([head0, head1], 0.020, m, 7)
    if low:
        tube(bend([head0 + Vector((-0.01, 0, 0.03)), (0.2, 0, 0.42), (0.02, 0, 0.30), bb], 3), 0.019, m, 7)
        tube(bend([head1 + Vector((0.01, 0, -0.04)), (0.18, 0, 0.60), (-0.02, 0, 0.44), (-0.145, 0, 0.46)], 3), 0.014, m, 7)
    else:
        tube([head0, bb], 0.019, m, 7)
        tube([head1 + Vector((0.01, 0, -0.04)), seat + Vector((0.01, 0, -0.04))], 0.015, m, 7)
    for s in (-1, 1):
        y = Vector((0, s * 0.05, 0))
        tube([bb + y * 0.6, rear + y], 0.009, m, 5)
        tube([seat + Vector((0.01, s * 0.015, -0.04)), rear + y], 0.008, m, 5)
        tube(bend([head0 + y * 0.7, (0.42, s * 0.048, 0.56), frontw + y], 2), 0.010, m, 5)
        # crank and pedal
        crank = Vector((0.10 * s, s * 0.07, -0.13 * s))
        tube([bb + y * 1.2, bb + crank], 0.008, "paint_silver", 5)
        box(bb + crank + Vector((0, s * 0.05, 0)), (0.09, 0.08, 0.022), "black", bevel=0)
        # grips
        tube([(0.155, s * 0.26, 1.005), (0.06, s * 0.285, 0.985)], 0.016, "leather", 6)
    box(head0, (0.05, 0.11, 0.025), m, bevel=0)
    cyl(bb, 0.022, 0.12, "paint_silver", axis="Y", seg=8, bevel=0)
    cyl(bb + Vector((0, -0.045, 0)), 0.085, 0.006, "paint_silver", axis="Y", seg=14, bevel=0)
    # the chain's case
    mesh([Vector((x, y, z)) for y in (-0.062, -0.05) for x, z in ((-0.57, 0.31), (-0.09, 0.265), (0.01, 0.29), (0.0, 0.36), (-0.1, 0.39), (-0.56, 0.37))],
         [(0, 1, 2, 3, 4, 5), (11, 10, 9, 8, 7, 6), *((i + 6, (i + 1) % 6 + 6, (i + 1) % 6, i) for i in range(6))], m)
    # saddle and its post
    tube([seat, (-0.262, 0, 0.90)], 0.013, "paint_silver", 6)
    mesh([Vector(v) for v in ((-0.39, -0.075, 0.935), (-0.24, -0.06, 0.925), (-0.11, -0.018, 0.925), (-0.11, 0.018, 0.925), (-0.24, 0.06, 0.925), (-0.39, 0.075, 0.935),
                              (-0.38, -0.055, 0.975), (-0.24, -0.035, 0.955), (-0.115, -0.01, 0.95), (-0.115, 0.01, 0.95), (-0.24, 0.035, 0.955), (-0.38, 0.055, 0.975))],
         [(5, 4, 3, 2, 1, 0), (6, 7, 8, 9, 10, 11), *((i, (i + 1) % 6, (i + 1) % 6 + 6, i + 6) for i in range(6))], "leather", True)
    # stem and handlebar
    tube([head1, (0.305, 0, 0.965), (0.335, 0, 0.985)], 0.013, "paint_silver", 6)
    tube(bend([(0.10, -0.275, 0.993), (0.21, -0.245, 1.01), (0.32, -0.12, 1.0), (0.335, 0, 0.985), (0.32, 0.12, 1.0), (0.21, 0.245, 1.01), (0.10, 0.275, 0.993)], 2), 0.011, "paint_silver", 6)
    # mudguards: straps are bent in (y, z), so they are made there and turned
    with posed(Matrix.Rotation(-math.pi / 2, 4, "Z")):
        strap(arc(rear.x, rear.z, 0.362, 172, 38), 0.045, 0.005, m)
        strap(arc(frontw.x, frontw.z, 0.362, 150, 62), 0.045, 0.005, m)
    cyl((0.41, 0, 0.80), 0.032, 0.05, "paint_silver", axis="X", seg=8, bevel=0)
    cyl((-0.905, 0, 0.50), 0.018, 0.02, "tape_red", axis="X", seg=5, bevel=0)
    tube([(-0.07, 0.05, 0.27), (-0.16, 0.15, 0.012)], 0.007, "paint_silver", 5)
    if basket:
        with kit.placed(0.53, 0, 0.74):
            v = [Vector((sx * a, sy * b, z)) for a, b, z in ((0.09, 0.12, 0), (0.115, 0.155, 0.18), (0.107, 0.147, 0.18), (0.08, 0.11, 0.02)) for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            mesh(v, [(3, 2, 1, 0), *((r + i, r + (i + 1) % 4, r + 4 + (i + 1) % 4, r + 4 + i) for r in (0, 4, 8) for i in range(4)), (12, 13, 14, 15)], "wood")
            tube([(0.116, -0.156, 0.175), (0.116, 0.156, 0.175), (-0.116, 0.156, 0.175), (-0.116, -0.156, 0.175)], 0.011, "leather", 5, closed=True)
    else:
        for y in (-0.05, 0, 0.05):
            tube([(-0.26, y, 0.735), (-0.72, y, 0.735)], 0.006, "paint_silver", 4)
        for s in (-1, 1):
            tube([(-0.62, s * 0.05, 0.735), (-0.54, s * 0.055, 0.36)], 0.005, "paint_silver", 4)


def bike_rack():
    for x in (-0.8, 0.0, 0.8):
        tube(bend([(x, -0.38, 0.0), (x, -0.38, 0.40), (x, -0.37, 0.68), (x, -0.27, 0.80), (x, 0.0, 0.81), (x, 0.27, 0.80), (x, 0.37, 0.68), (x, 0.38, 0.40), (x, 0.38, 0.0)], 2), 0.025, IRON, 7)
        for y in (-0.38, 0.38):
            lathe([(0.065, 0), (0.065, 0.012), (0.035, 0.03)], IRON, 8, (x, y, 0))
    tube([(-0.8, -0.38, 0.14), (0.8, -0.38, 0.14)], 0.014, IRON, 6)
    with posed(Matrix.Translation((-0.66, 0.02, 0)) @ Matrix.Rotation(math.radians(-90), 4, "Z") @ Matrix.Rotation(math.radians(4), 4, "X")):
        bicycle("paint_green", low=True, basket=True)
    with posed(Matrix.Translation((0.62, -0.03, 0)) @ Matrix.Rotation(math.radians(93), 4, "Z") @ Matrix.Rotation(math.radians(3), 4, "X")):
        bicycle("furniture_cream")
    # a sign on the middle hoop
    box((0, -0.41, 0.56), (0.52, 0.012, 0.22), IRON, bevel=0.004)
    words_on("BICYCLES LEFT\nOVER 30 DAYS WILL\nBE TRAINED ON", (0, -0.42, 0.56), 0.075, "furniture_cream", "tall", deep=0.001, wide=0.47)
    kit.solid(-0.8, -0.52, -0.9, 0.9, 1.0)
    kit.solid(0.46, 0.82, -0.9, 0.9, 1.0)
    kit.solid(-0.98, -0.4, -0.65, 0.12, 1.0)  # handlebars and pedals
    kit.solid(0.4, 0.98, -0.2, 0.2, 1.0)
    kit.solid(-0.06, 0.06, -0.42, 0.42, 0.85)


def postbox():
    red = "paint_red"
    lathe([(0.262, 0), (0.262, 0.05), (0.248, 0.07), (0.248, 0.17), (0.235, 0.20)], "black", 24)
    lathe([(0.225, 0.19), (0.225, 1.28), (0.24, 1.295), (0.24, 1.325), (0.228, 1.34), (0.228, 1.385), (0.272, 1.405), (0.278, 1.43), (0.272, 1.455), (0.235, 1.485), (0.165, 1.53),
           (0.08, 1.555), (0.0, 1.56)], red, 28)
    # the door, proud of the body, with its hinges and its lock
    def shell(a0, a1, z0, z1, r, m, n=8, r0=0.22):
        pts = [(math.sin(math.radians(a0 + (a1 - a0) * k / n)), -math.cos(math.radians(a0 + (a1 - a0) * k / n))) for k in range(n + 1)]
        front = [Vector((r * x, r * y, z)) for z in (z0, z1) for x, y in pts]
        mesh(front, [(k, k + 1, n + 2 + k, n + 1 + k) for k in range(n)], m, True)
        for z, up in ((z0, False), (z1, True)):
            v = [Vector((q * x, q * y, z)) for q in (r0, r) for x, y in pts]
            mesh(v, [((k, n + 1 + k, n + 2 + k, k + 1) if up else (k, k + 1, n + 2 + k, n + 1 + k)) for k in range(n)], m)
        for (x, y), left in ((pts[0], True), (pts[-1], False)):
            v = [Vector((q * x, q * y, z)) for q, z in ((r0, z0), (r, z0), (r, z1), (r0, z1))]
            mesh(v, [(0, 1, 2, 3) if left else (3, 2, 1, 0)], m)
    shell(-62, 62, 0.27, 0.98, 0.234, red)
    for z in (0.38, 0.87):
        a = math.radians(-66)
        cyl((0.236 * math.sin(a), -0.236 * math.cos(a), z), 0.014, 0.11, red, seg=8, bevel=0)
    with kit.placed(turn=math.radians(48)):
        box((0, -0.237, 0.64), (0.035, 0.012, 0.07), "brass", bevel=0.003)
        cyl((0, -0.244, 0.65), 0.008, 0.006, "black", axis="Y", seg=8, bevel=0)
    # the mouth, under its hood
    shell(-46, 46, 1.095, 1.185, 0.246, red)
    shell(-37, 37, 1.115, 1.150, 0.2475, "black", r0=0.244)
    shell(-42, 42, 1.160, 1.182, 0.272, red)
    round_letters("LETTERS", 1.238, 0.23, 0.085, "furniture_cream", "serif")
    round_letters("(PDF ONLY)", 1.035, 0.23, 0.06, "furniture_cream", "serif")
    # the times
    shell(-27, 27, 0.60, 0.90, 0.238, "furniture_cream", 6, 0.23)
    round_letters("NEXT COLLECTION", 0.858, 0.243, 0.042, "black", "tall")
    round_letters("SYNCING", 0.785, 0.243, 0.085, "tape_red", "tall")
    round_letters("DO NOT FOLD OR LICK\nTHE ATTACHMENT", 0.68, 0.243, 0.036, "black", "tall")
    round_letters("POST", 1.362, 0.233, 0.042, "brass", "serif")
    for a in (180,):
        round_letters("POST", 1.362, 0.233, 0.042, "brass", "serif", at=a)
    kit.solid(-0.25, 0.25, -0.25, 0.25, 1.55)


def bill(words, x, y, z, w=0.52, h=0.70, size=0.155):
    """A news bill: today's headline behind wire, facing -Y."""
    box((x, y, z), (w, 0.012, h), "furniture_cream", bevel=0)
    print_on((x, y - 0.011, z + h / 2 - 0.055), w - 0.03, 0.075, "tape_red")
    words_on(words, (x, y - 0.011, z - 0.045), size, "black", "tall", wide=w * 0.82)
    for s in (-1, 1):
        box((x + s * w / 2, y - 0.008, z), (0.016, 0.03, h + 0.016), IRON, bevel=0)
        box((x, y - 0.008, z + s * h / 2), (w, 0.028, 0.016), IRON, bevel=0)


COVERS = (("PIVOT", "furniture_petal", "furniture_cream"), ("SEED", "furniture_mint", "black"), ("TOKEN", "furniture_lilac", "furniture_cream"), ("BURN", "tape_red", "furniture_cream"), ("RUNWAY", "sticky", "black"),
          ("SCALE", "paint_blue", "furniture_cream"), ("MODEL", "furniture_cream", "black"), ("CHURN", "black", "sticky"), ("IDLE", "furniture_mint", "furniture_cream"), ("AGENT", "furniture_cream", "tape_red"),
          ("HYPE", "sticky", "tape_red"), ("EXIT", "paint_blue", "sticky"))


def magazine(k, x, y, z, w=0.19, h=0.26):
    """A magazine on a rack; `k` picks its name and colours."""
    name, m, ink = COVERS[k % len(COVERS)]
    box((x, y, z), (w, 0.012, h), m, bevel=0, rot=(-0.12, 0, 0))
    with posed(Matrix.Translation((x, y, z)) @ Matrix.Rotation(-0.12, 4, "X")):
        words_on(name, (0, -0.011, h * 0.36), 0.075, ink, "tall", wide=w * 0.86)
        kind = k % 3
        if kind == 0:  # a face, more or less
            cyl((0, -0.0075, -h * 0.03), 0.042, 0.003, ink, axis="Y", seg=8, bevel=0)
            print_on((0, -0.011, -h * 0.33), 0.12, 0.06, ink)
        elif kind == 1:  # a line that goes up
            for i in range(3):
                print_on((-0.048 + i * 0.048, -0.011, -h * 0.40 + 0.028 * (i + 1)), 0.034, 0.056 * (i + 1), ink)
        else:
            print_on((0, -0.011, -h * 0.05), 0.12, 0.09, ink)
            print_on((-0.02, -0.011, -h * 0.34), 0.08, 0.02, ink)


def newsstand():
    w, y0, y1 = 1.05, -0.42, 0.76  # half its width; its front and back
    yc, d = (y0 + y1) / 2, y1 - y0
    box((0, yc, 0.06), (2 * w + 0.1, d + 0.1, 0.12), "stone", bevel=0.012)
    box((0, -0.62, 0.05), (2 * w + 0.02, 0.36, 0.10), "stone", bevel=0.012)
    # sides and back; a dado, a frame and a bill on each
    for s in (-1, 1):
        box((s * (w - 0.04), yc, 1.12), (0.06, d - 0.06, 2.04), IRON, bevel=0)
        for z, h in ((0.20, 0.16), (0.86, 0.05), (1.98, 0.08)):
            box((s * (w - 0.028), yc, z), (0.06, d - 0.10, h), IRON, bevel=0)
        for y in (y0 + 0.05, y1 - 0.05):
            box((s * (w - 0.05), y, 1.14), (0.12, 0.12, 2.04), IRON, bevel=0.012 if y < 0 else 0)
            box((s * (w - 0.05), y, 0.24), (0.15, 0.15, 0.26), IRON, bevel=0)
            box((s * (w - 0.05), y, 2.0), (0.15, 0.15, 0.05), "brass", bevel=0)
    box((0, y1 - 0.04, 1.12), (2 * w - 0.1, 0.06, 2.04), IRON, bevel=0)
    with kit.placed(w + 0.012, yc, 0, math.pi / 2):
        bill("PRINT\nIS NOT DEAD\nJUST\nBUFFERING", 0, 0, 1.42, 0.74, 1.02, 0.21)
    with kit.placed(-w - 0.012, yc, 0, -math.pi / 2):
        bill("LAST HUMAN\nCOLUMNIST\nLOGS OFF", 0, 0, 1.42, 0.74, 1.02, 0.24)
    with kit.placed(0, y1 + 0.012, 0, math.pi):  # the door at the back
        box((-0.45, 0.0, 1.06), (0.78, 0.04, 1.86), IRON, bevel=0)
        for z, h in ((0.62, 0.72), (1.5, 0.76)):
            box((-0.45, -0.02, z), (0.6, 0.02, h), IRON, bevel=0.01)
        limb((-0.14, -0.05, 1.0), (-0.14, -0.05, 1.16), 0.012, "brass", seg=6, joint=False)
        bill("STAFF\nONLY\n(NONE)", 0.5, 0, 1.36, 0.70, 0.96, 0.26)
    # the cabinet with today's headlines, papers lying on its slope
    box((0, -0.60, 0.47), (2 * w - 0.02, 0.34, 0.74), IRON, bevel=0)
    for k, words in enumerate(("AI TAKES JOB\nWANTS\nFRIDAY OFF", "LOCAL MAN\nREADS\nTERMS", "NO BUBBLE\nSAYS\nBUBBLE")):
        bill(words, (k - 1) * 0.68, -0.785, 0.47, 0.60, 0.66, 0.19)
    tilt = 0.42
    with posed(Matrix.Translation((0, -0.60, 0.93)) @ Matrix.Rotation(tilt, 4, "X")):
        box((0, 0, 0), (2 * w - 0.02, 0.44, 0.03), "wood", bevel=0)
        box((0, -0.215, 0.025), (2 * w - 0.02, 0.02, 0.05), "brass", bevel=0)
        for k in range(5):
            x = -0.82 + k * 0.41
            box((x, 0, 0.03 + 0.006 * (k % 3)), (0.345, 0.37, 0.03 + 0.012 * (k % 3)), "paper", bevel=0)
            z = 0.045 + 0.012 * (k % 3) + 0.004
            with posed(Matrix.Translation((x, 0, z)) @ Matrix.Rotation(-math.pi / 2, 4, "X")):
                if k % 2:
                    print_on((0, 0, 0.115), 0.27, 0.06, "tape_red")
                else:
                    words_on(("AI SORRY", "SUN UP", "RENT UP")[k // 2], (0, 0, 0.125), 0.09, "black", "tall", wide=0.31)
                print_on((-0.075, 0, -0.035), 0.15, 0.16, ("tarp", "paint_blue", "wood")[k % 3])
                for i in range(3):
                    print_on((0.085, 0, 0.025 - i * 0.055), 0.13 - 0.02 * i, 0.035, "tarp")
    for s in (-1, 1):  # the cheeks of the slope
        mesh([Vector((s * (w - 0.012) + e, y, z)) for e in (-0.012, 0.012) for y, z in ((-0.785, 0.82), (-0.42, 0.82), (-0.42, 1.03), (-0.785, 0.87))],
             [(3, 2, 1, 0), (4, 5, 6, 7), *((i, (i + 1) % 4, (i + 1) % 4 + 4, i + 4) for i in range(4))], IRON)
    # the window: racks at both sides, a lit shop between them
    box((0, y0 + 0.05, 0.6), (2 * w - 0.2, 0.06, 0.94), IRON, bevel=0)
    box((0, yc, 1.03), (2 * w - 0.16, d - 0.12, 0.04), "wood", bevel=0)
    for s in (-1, 1):
        box((s * 0.72, y0 + 0.08, 1.52), (0.46, 0.04, 0.98), "wood", bevel=0)
        box((s * 0.49, y0 + 0.05, 1.52), (0.05, 0.12, 0.98), IRON, bevel=0)
        for row in range(3):
            z = 1.205 + row * 0.30
            for i in range(2):
                magazine(row * 2 + i + (6 if s > 0 else 0), s * 0.72 + (i - 0.5) * 0.215, y0 + 0.025, z)
            box((s * 0.72, y0 - 0.005, z - 0.115), (0.44, 0.02, 0.035), "brass", bevel=0)
    box((0, y1 - 0.09, 1.54), (2 * w - 0.2, 0.03, 0.98), "furniture_cream", bevel=0)
    for z in (1.32, 1.66):
        box((0, y1 - 0.17, z), (1.6, 0.14, 0.02), "wood", bevel=0)
        for k in range(7):
            h = (0.20, 0.24, 0.17, 0.22)[(k * 7 + int(z * 10)) % 4]
            box((-0.45 + k * 0.15, y1 - 0.17, z + 0.012 + h / 2), (0.11, 0.09, h), ("tape_red", "paint_blue", "sticky", "furniture_mint", "furniture_petal")[(k * 3 + int(z * 10)) % 5], bevel=0)
    box((0, yc, 1.985), (1.5, 0.5, 0.02), "glow_lamp", bevel=0)
    box((0.26, y0 + 0.16, 1.12), (0.22, 0.16, 0.14), "black", bevel=0.01)  # the till
    box((0.26, y0 + 0.078, 1.14), (0.15, 0.006, 0.06), "furniture_mint", bevel=0)
    plate("BACK IN 5 MIN\n(SINCE MAY)", (-0.17, y0 + 0.08, 1.135), 0.36, 0.17, 0.09, m="furniture_cream", screws=False)
    # the fascia all round, the roof and its ridge
    box((0, yc, 2.03), (2 * w + 0.02, d + 0.02, 0.05), IRON, bevel=0)
    box((0, yc - 0.03, 2.19), (2 * w + 0.08, d + 0.14, 0.28), IRON, bevel=0)
    yf = yc - 0.03 - (d + 0.14) / 2
    words_on("NEWS", (-0.42, yf - 0.006, 2.185), 0.24, "furniture_cream", "serif", deep=0.001)
    words_on("AS PREDICTED", (0.42, yf - 0.006, 2.185), 0.14, "brass", "tall", deep=0.001, wide=0.95)
    for s in (-1, 1):
        with kit.placed(s * (w + 0.04), yc - 0.03, 0, s * math.pi / 2):
            words_on("NEWS", (0, -0.006, 2.185), 0.22, "furniture_cream", "tall", deep=0.001)
    box((0, yc - 0.05, 2.35), (2 * w + 0.3, d + 0.42, 0.05), IRON, bevel=0.012)
    box((0, yc - 0.05, 2.319), (2 * w + 0.2, d + 0.3, 0.02), "brass", bevel=0)
    lid(2 * w + 0.2, d + 0.32, 2.37, 0.02, 0.16, "paint_silver", y=yc - 0.05, top=0.3)
    for s in (-1, 1):
        sphere((s * 0.68, yc - 0.05, 2.585), 0.04, "brass", seg=6)
    tube([(-0.68, yc - 0.05, 2.565), (0.68, yc - 0.05, 2.565)], 0.018, "brass", 6)
    kit.solid(-w - 0.05, w + 0.05, -0.80, y1 + 0.05, 2.2)


def bollard():
    lathe([(0.125, 0), (0.125, 0.035), (0.105, 0.06), (0.092, 0.14), (0.098, 0.155), (0.098, 0.18), (0.074, 0.20), (0.062, 0.66), (0.082, 0.685), (0.086, 0.70), (0.086, 0.785), (0.082, 0.80),
           (0.052, 0.825), (0.047, 0.85), (0.072, 0.885), (0.078, 0.925), (0.062, 0.965), (0.03, 0.985), (0.0, 0.99)], IRON, 16)
    lathe([(0.0665, 0.63), (0.0705, 0.635), (0.0705, 0.65), (0.0665, 0.655)], "brass", 16, cap=False)
    for a in (0, 180):
        round_letters("STAKEHOLDER", 0.742, 0.0905, 0.032, "brass", "narrow", at=a)
    for k in range(8):  # flutes
        a = (k + 0.5) * math.tau / 8
        tube([(0.0745 * math.cos(a), 0.0745 * math.sin(a), 0.22), (0.0655 * math.cos(a), 0.0655 * math.sin(a), 0.60)], 0.008, IRON, 5)
    kit.solid(-0.1, 0.1, -0.1, 0.1, 1.0)


def hydrant():
    red, cap = "paint_red", "paint_silver"
    lathe([(0.17, 0), (0.17, 0.035), (0.115, 0.045), (0.115, 0.075), (0.165, 0.08), (0.165, 0.11), (0.112, 0.125), (0.105, 0.52), (0.15, 0.535), (0.15, 0.565), (0.135, 0.57), (0.135, 0.60),
           (0.125, 0.65), (0.095, 0.70), (0.05, 0.725), (0.04, 0.73)], red, 20)
    cyl((0, 0, 0.755), 0.03, 0.055, cap, seg=5, bevel=0)
    for k in range(8):
        a = (k + 0.5) * math.tau / 8
        for z, r in ((0.12, 0.142), (0.575, 0.142)):
            cyl((r * math.cos(a), r * math.sin(a), z), 0.012, 0.025, cap, seg=6, bevel=0)
    # two side mouths and the big one at the front, each with its cap and a chain
    def mouth(turn, r, z):
        with kit.placed(turn=turn):
            with posed(Matrix.Translation((0, 0, z)) @ Matrix.Rotation(math.pi / 2, 4, "X")):
                lathe([(r, 0.05), (r, 0.145), (r * 1.22, 0.15), (r * 1.22, 0.165)], red, 14)
                lathe([(r * 1.12, 0.165), (r * 1.12, 0.205), (r * 0.95, 0.22), (r * 0.4, 0.225), (r * 0.4, 0.25)], cap, 10)
    mouth(0, 0.066, 0.36)
    for s in (-1, 1):
        mouth(s * math.pi / 2, 0.046, 0.40)
        chain = bend([(s * 0.10, -0.045, 0.50), (s * 0.15, -0.085, 0.36), (s * 0.19, -0.06, 0.345), (s * 0.198, -0.045, 0.385)], 3)
        tube(chain, 0.005, "dark", 4)
    round_letters("FIREWALL", 0.462, 0.111, 0.048, "furniture_cream", "plain")
    kit.solid(-0.2, 0.2, -0.22, 0.16, 0.75)


def sign_post():
    lathe([(0.16, 0), (0.16, 0.04), (0.11, 0.07), (0.095, 0.30), (0.105, 0.32), (0.105, 0.35), (0.06, 0.38), (0.045, 0.9), (0.04, 3.36), (0.055, 3.38), (0.055, 3.42), (0.03, 3.45),
           (0.05, 3.50), (0.055, 3.54), (0.035, 3.585), (0.0, 3.6)], IRON, 12)
    fingers = (("SERIES B", "3 PIVOTS", 12, 1), ("THE CLOUD", "UP", 17, -1), ("WEEKEND", "CLOSED", -9, 1), ("PROFIT", "40 YEARS", -13, -1), ("PRODUCT FIT", "IT MOVED", 42, 1))
    for k, (place, far, turn, way) in enumerate(fingers):
        z = 3.24 - k * 0.215
        long, h = 1.16, 0.165
        with kit.placed(0, 0, z, math.radians(turn)):
            x0, x1, t = way * 0.05, way * (0.05 + long), 0.011
            outline = [(x0, -h / 2), (x1 - way * 0.09, -h / 2), (x1, 0), (x1 - way * 0.09, h / 2), (x0, h / 2)]
            if way < 0:
                outline = outline[::-1]

            def slab(grow, t, m):
                cx = (x0 + x1) / 2
                o = [(cx + (x - cx) * (1 + grow * 1.3), zz * (1 + grow * 8)) for x, zz in outline]
                mesh([Vector((x, y, zz)) for y in (-t, t) for x, zz in o],
                     [tuple(range(5)), tuple(range(9, 4, -1)), *((i + 5, (i + 1) % 5 + 5, (i + 1) % 5, i) for i in range(5))], m)
            slab(0.015, 0.008, "brass")
            slab(0, t, IRON)
            lathe([(0.047, -h / 2), (0.058, -h / 2 + 0.01), (0.058, h / 2 - 0.01), (0.047, h / 2)], IRON, 10, cap=False)
            for side in (0, 1):
                with kit.placed(turn=math.pi * side):
                    e = way * (-1 if side else 1)
                    a = e * 0.09 if e > 0 else e * (0.05 + long - 0.10)
                    b = e * (0.05 + long - 0.10) if e > 0 else e * 0.09
                    lo, hi = min(a, b), max(a, b)
                    # the distance stands nearest to the arrow
                    split = 0.62
                    cut = lo + (hi - lo) * (split if e > 0 else 1 - split)
                    p, q = ((lo + cut) / 2, (cut + hi) / 2) if e > 0 else ((cut + hi) / 2, (lo + cut) / 2)
                    words_on(place, (p, -t - 0.005, -0.004), 0.155, "furniture_cream", "tall", deep=0.001, wide=(hi - lo) * split - 0.05)
                    words_on(far, (q, -t - 0.005, -0.004), 0.115, "sticky", "tall", deep=0.001, wide=(hi - lo) * (1 - split) - 0.03)
    kit.solid(-0.13, 0.13, -0.13, 0.13, 2.2)


def charger():
    lathe([(0.25, 0), (0.25, 0.03), (0.23, 0.045)], "dark", 20)
    # a slim rounded post, its face leaning back a little
    def body(z0, z1, a, b, m, r=0.05, a1=None, b1=None):
        a1, b1 = a1 or a, b1 or b
        v = []
        for (aa, bb, z) in ((a, b, z0), (a1, b1, z1)):
            for cx, cy, q in ((1, 1, 0), (-1, 1, 1), (-1, -1, 2), (1, -1, 3)):
                for i in range(4):
                    t = (q + i / 3) * math.pi / 2
                    v.append(Vector((cx * (aa - r) + r * math.cos(t), cy * (bb - r) + r * math.sin(t), z)))
        mesh(v, [(i, (i + 1) % 16, (i + 1) % 16 + 16, i + 16) for i in range(16)], m, True)
        mesh([q + Vector((0, 0, 0)) for q in v[16:]], [tuple(range(16))], m)
    body(0.04, 0.20, 0.155, 0.115, "dark")
    body(0.20, 1.30, 0.145, 0.105, "white")
    body(1.30, 1.315, 0.140, 0.10, "black")
    with part("move_blink_charger", (0, 0, 1.33)):
        body(1.315, 1.345, 0.145, 0.105, "glow_cyan")
    body(1.345, 1.40, 0.145, 0.105, "white", a1=0.115, b1=0.075)
    # its face: a screen, a socket for the plug
    box((0, -0.105, 1.11), (0.23, 0.012, 0.26), "black", bevel=0.004)
    box((0, -0.1145, 1.135), (0.20, 0.004, 0.17), "screen_cyan", bevel=0)
    words_on("73%", (0, -0.1215, 1.165), 0.085, "glow_cyan", "tech", deep=0.001)
    for k in range(6):
        box((-0.075 + k * 0.03, -0.120, 1.085), (0.022, 0.003, 0.03), "glow_cyan" if k < 4 else "dark", bevel=0)
    words_on("ROBOTS ONLY", (0, -0.110, 0.93), 0.075, "black", "tall", deep=0.001, wide=0.19)
    words_on("HUMANS: SEE CAFE", (0, -0.110, 0.87), 0.05, "black", "tall", deep=0.001, wide=0.185)
    box((0, -0.12, 0.72), (0.13, 0.05, 0.16), "dark", bevel=0.012)
    # the plug sits in it, and its cable hangs in a loop to the foot of the side
    with posed(Matrix.Translation((0, -0.15, 0.735)) @ Matrix.Rotation(math.pi / 2 + 0.35, 4, "X")):
        lathe([(0.03, -0.02), (0.042, 0.0), (0.042, 0.06), (0.03, 0.075), (0.026, 0.16), (0.018, 0.18)], "black", 10)
        lathe([(0.0435, 0.02), (0.0435, 0.035)], "furniture_mint", 10)
    lead = bend([(0, -0.318, 0.673), (0.01, -0.40, 0.62), (0.06, -0.42, 0.42), (0.15, -0.36, 0.17), (0.25, -0.22, 0.10), (0.30, -0.07, 0.22), (0.25, 0.0, 0.40), (0.14, 0.0, 0.47)], 3)
    tube(lead, 0.0145, "rubber", 6)
    with posed(Matrix.Translation((0.14, 0, 0.47)) @ Matrix.Rotation(math.pi / 2, 4, "Y")):
        lathe([(0.036, -0.01), (0.036, 0.018), (0.022, 0.03), (0.02, 0.06)], "dark", 10)
    # a hook with a spare turn of cable on the other side
    for k in range(2):
        tube(bend([(-0.17 - 0.032 * k, 0.03, 0.86), (-0.172 - 0.032 * k, -0.075, 0.72), (-0.172 - 0.032 * k, -0.06, 0.44), (-0.17 - 0.032 * k, 0.03, 0.36), (-0.172 - 0.032 * k, 0.10, 0.46),
                   (-0.172 - 0.032 * k, 0.10, 0.74)], 2, closed=True), 0.0145, "rubber", 5, closed=True)
    box((-0.185, 0.03, 0.825), (0.09, 0.05, 0.04), "dark", bevel=0.006)
    box((-0.232, 0.03, 0.85), (0.014, 0.05, 0.08), "dark", bevel=0.004)
    for sx in (-1, 1):
        for sy in (-1, 1):
            cyl((sx * 0.13, sy * 0.155, 0.045), 0.014, 0.02, "steel", seg=6, bevel=0)
    words_on("AMPERSAND", (0, -0.110, 0.42), 0.045, "tarp", "tech", deep=0.001, wide=0.2)
    kit.solid(-0.22, 0.22, -0.2, 0.17, 1.4)
    kit.solid(-0.04, 0.22, -0.42, -0.2, 0.7)  # the loop of the cable


def scooter(words=("MOVE FAST", "")):
    """A rental scooter that points to +X, standing up, 1.15 m high."""
    for x in (-0.47, 0.47):
        torus((x, 0, 0.11), 0.078, 0.032, "tyre", axis="Y", seg=14, sides=5)
        cyl((x, 0, 0.11), 0.055, 0.05, "paint_silver", axis="Y", seg=10, bevel=0)
    box((-0.06, 0, 0.125), (0.66, 0.155, 0.05), "furniture_mint", bevel=0.012)
    box((-0.06, 0, 0.154), (0.60, 0.13, 0.010), "rubber", bevel=0)
    with posed(Matrix.Translation((-0.06, 0, 0.1645)) @ Matrix.Rotation(-math.pi / 2, 4, "X")):
        words_on(words[0], (0, 0, 0), 0.115, "white", "tall", deep=0.001, wide=0.56)
    # the tail and the mudguard over it
    for s in (-1, 1):
        box((-0.43, s * 0.046, 0.12), (0.16, 0.014, 0.045), "dark", bevel=0)
        tube([(0.47, s * 0.048, 0.11), (0.455, s * 0.048, 0.235)], 0.012, "dark", 5)
    with posed(Matrix.Rotation(-math.pi / 2, 4, "Z")):
        strap(arc(-0.47, 0.11, 0.128, 165, 35, 5), 0.075, 0.008, "furniture_mint")
        strap(arc(0.47, 0.11, 0.128, 150, 20, 5), 0.075, 0.008, "furniture_mint")
    # neck, stem with its battery, handlebar
    tube([(0.24, 0, 0.13), (0.36, 0, 0.17), (0.445, 0, 0.27)], [0.035, 0.035, 0.03], "furniture_mint", 7)
    box((0.455, 0, 0.24), (0.06, 0.11, 0.03), "dark", bevel=0.006)
    a, b = Vector((0.46, 0, 0.22)), Vector((0.335, 0, 1.10))
    tube([a, b], 0.024, "dark", 8)
    lean = -math.atan2(a.x - b.x, b.z - a.z)
    with posed(Matrix.Translation(a.lerp(b, 0.48)) @ Matrix.Rotation(lean, 4, "Y")):
        box((0, 0, 0), (0.075, 0.085, 0.50), "furniture_mint", bevel=0.016)
        with posed(Matrix.Rotation(math.pi, 4, "Z") @ Matrix.Rotation(math.pi / 2, 4, "Y")):  # the side that lies up
            words_on("lurch", (0, -0.0475, 0), 0.085, "white", "plain", deep=0.001)
    tube([(0.33, -0.25, 1.10), (0.335, 0, 1.115), (0.33, 0.25, 1.10)], 0.012, "dark", 6)
    for s in (-1, 1):
        tube([(0.331, s * 0.14, 1.108), (0.329, s * 0.262, 1.099)], 0.018, "rubber", 7)
        tube([(0.345, s * 0.115, 1.105), (0.40, s * 0.14, 1.09), (0.395, s * 0.235, 1.075)], 0.006, "paint_silver", 4)
    box((0.335, 0, 1.13), (0.075, 0.09, 0.035), "black", bevel=0.008)
    box((0.375, 0, 1.06), (0.03, 0.045, 0.035), "white", bevel=0.006)
    tube(bend([(0.38, 0.10, 1.10), (0.45, 0.06, 1.0), (0.45, 0.03, 0.75), (0.475, 0.03, 0.4), (0.47, 0.04, 0.24)], 2), 0.005, "black", 4)
    tube([(-0.02, 0.07, 0.10), (-0.16, 0.115, 0.075)], 0.008, "dark", 5)


def scooters():
    """They fall like dominoes: each goes over until it meets the ground or the one before it."""
    before = set(Ctx.collection.objects)
    scooter(("", ""))
    bpy.context.view_layer.update()
    deps = bpy.context.evaluated_depsgraph_get()
    points, polys = [], []
    for o in [o for o in Ctx.collection.objects if o not in before]:
        if o.type == "MESH":
            me = o.evaluated_get(deps).to_mesh()
            k = len(points)
            points += [o.matrix_world @ v.co for v in me.vertices]
            polys += [tuple(k + i for i in p.vertices) for p in me.polygons]
        bpy.data.objects.remove(o)

    def at(x, y, turn, lean):
        m = Matrix.Rotation(turn, 4, "Z") @ Matrix.Rotation(lean, 4, "X")
        m = Matrix.Translation((x, y, -min((m @ p).z for p in points))) @ m
        return m, [m @ p for p in points]
    lying = []
    fallen = ((-0.12, 0.02, 0.10), (0.16, 0.30, -0.13), (-0.10, 0.56, 0.16), (0.10, 0.84, -0.05))
    for k, (x, y, turn) in enumerate(fallen):
        best = None
        for step in range(30, 97):
            m, p = at(x, y, turn, math.radians(step))
            tree = BVHTree.FromPolygons(p, polys)
            if any(tree.overlap(t) for t in lying):
                break
            middle = sum((q.z for q in p), 0.0) / len(p)
            if best and middle > best[3]:
                break
            best = (m, tree, step, middle)
        lying.append(best[1])
        print(f"scooter {k} lies at {best[2]} degrees")
        with posed(Matrix.Translation((0, -0.05, 0)) @ best[0]):
            scooter((("MOVE FAST", "FALL OVER", "MOVE FAST", "BLAME USER")[k], ""))
    kit.solid(-0.65, 0.65, -0.3, 0.9, 0.6)
    kit.solid(0.28, 0.6, -1.05, -0.3, 0.6)


def chair():
    """A garden chair of iron and timber, its back towards +Y."""
    for s in (-1, 1):
        x = s * 0.19
        tube(bend([(x * 1.08, -0.21, 0.0), (x, -0.18, 0.25), (x, -0.185, 0.43)], 1), 0.011, IRON, 6)
        tube(bend([(x * 1.08, 0.25, 0.0), (x, 0.19, 0.25), (x, 0.175, 0.44), (x, 0.205, 0.66), (x * 0.95, 0.255, 0.85)], 1), 0.011, IRON, 6)
        tube([(x, -0.185, 0.43), (x, 0.175, 0.43)], 0.010, IRON, 4, ends=False)
        tube([(x, -0.18, 0.22), (x, 0.195, 0.22)], 0.007, IRON, 4, ends=False)
        # arms
        tube(bend([(x, -0.18, 0.43), (x * 1.16, -0.19, 0.56), (x * 1.18, -0.13, 0.645), (x * 1.12, 0.05, 0.655), (x, 0.205, 0.66)], 1), 0.009, IRON, 5, ends=False)
    tube(bend([(-0.18, 0.255, 0.85), (-0.12, 0.27, 0.885), (0, 0.275, 0.90), (0.12, 0.27, 0.885), (0.18, 0.255, 0.85)], 1), 0.011, IRON, 6)
    wood = Timber()
    for k in range(5):
        wood.plank((0, -0.165 + k * 0.078, 0.448), 0.42, 0.066, 0.018, edge=0)
    for y, z in ((0.186, 0.60), (0.207, 0.69), (0.234, 0.78)):
        wood.plank((0, y, z), 0.37, 0.07, 0.014, tip=1.29, edge=0)
    wood.done()


def cafe_set():
    # a round marble table, the parasol through its middle
    lathe([(0.0, 0.715), (0.37, 0.715), (0.385, 0.722), (0.385, 0.738), (0.375, 0.745), (0.0, 0.745)], "marble", 18)
    lathe([(0.30, 0.0), (0.30, 0.055), (0.27, 0.075), (0.06, 0.09), (0.04, 0.14), (0.034, 0.62), (0.10, 0.70), (0.10, 0.715)], IRON, 12)
    tube([(0, 0, 0.10), (0, 0, 2.86)], 0.021, "wood", 8)
    lathe([(0.032, 0.746), (0.032, 0.77), (0.022, 0.775)], "brass", 10)
    # eight sails of cloth, a little slack between their ribs
    n, R, low, high = 8, 1.30, 2.34, 2.78
    rim = [Vector((R * math.cos((k + 0.5) * math.tau / n), R * math.sin((k + 0.5) * math.tau / n), low)) for k in range(n)]
    top = Vector((0, 0, high))
    for k in range(n):
        a, b = rim[k], rim[(k + 1) % n]
        m = "paint_green" if k % 2 else "furniture_cream"
        rows = []
        for t in (0.07, 0.5, 1.0):
            p, q = top.lerp(a, t), top.lerp(b, t)
            rows.append([p, (p + q) / 2 - Vector((0, 0, 0.05 * math.sin(t * math.pi) + 0.012 * t)), q])
        v = [p for r in rows for p in r]
        mesh(v, [(3 * r + i, 3 * r + 3 + i, 3 * r + 4 + i, 3 * r + 1 + i) for r in range(2) for i in range(2)], m, True)
        # the valance, scalloped
        drop = Vector((0, 0, -0.17))
        c = rows[-1][1]
        v = [a, c, b, b + drop * 0.72, (b + c) / 2 + drop * 1.0, c + drop * 1.08, (a + c) / 2 + drop * 1.0, a + drop * 0.72]
        mesh(v, [(7, 6, 5, 4, 3, 2, 1, 0)], m)
        tube([top.lerp(a, 0.05) - Vector((0, 0, 0.012)), a - Vector((0, 0, 0.012))], 0.008, "wood", 3, ends=False)
        tube([(0.03 * a.x, 0.03 * a.y, 2.30), top.lerp(a, 0.52) - Vector((0, 0, 0.015))], 0.007, "wood", 3, ends=False)
    lathe([(0.10, high - 0.035), (0.085, high - 0.005), (0.03, high + 0.03)], "paint_green", 8, start=math.pi / 8)
    lathe([(0.035, 2.27), (0.045, 2.28), (0.045, 2.33), (0.035, 2.34)], "wood", 8)
    sphere((0, 0, 2.88), 0.036, "brass", seg=6)
    words_on("COFFEE AS A SERVICE", (0, -R * math.cos(math.pi / n) - 0.006, low - 0.082), 0.105, "furniture_cream", "narrow", deep=0.001, wide=0.88)
    for s in (-1, 1):
        with kit.placed(s * 0.62, -0.06, 0, -s * math.pi / 2 + s * 0.12):
            chair()
        # a cup on its saucer
        x, y = s * 0.22, -0.10 * s
        lathe([(0.03, 0.746), (0.062, 0.756), (0.062, 0.76)], "white", 8, (x, y, 0))
        lathe([(0.02, 0.757), (0.034, 0.775), (0.038, 0.812)], "white", 8, (x, y, 0))
        cyl((x, y, 0.8125), 0.033, 0.002, "coffee", seg=6, bevel=0)
        torus((x + 0.044, y, 0.787), 0.014, 0.004, "white", axis="Y", seg=7, sides=3)
    # the card
    with kit.placed(0.0, -0.23, 0.746):
        for s in (-1, 1):
            box((0, s * 0.028, 0.055), (0.21, 0.004, 0.118), "furniture_cream", bevel=0, rot=(0.48 * s, 0, 0))
        o = words_on("RESERVED FOR\nDEEP WORK", (0, -0.036, 0.055), 0.05, "black", "tall", deep=0.001, wide=0.18)
        o.rotation_euler[0] += -0.48
    kit.solid(-0.92, 0.92, -0.34, 0.27, 0.9)
    kit.solid(-0.35, 0.35, -0.4, 0.4, 0.9)


MODELS = {
    "street_bench": ("bench of dark timber on cast-iron legs, 1.8 m, with a small brass plate", bench),
    "street_lamp": ("lamp post 5 m tall with two bells and bars for a banner on its right", street_lamp),
    "street_bin": ("litter bin with two mouths, for waste and for training data", litter_bin),
    "street_planter": ("timber planter 1.6 x 0.8 m with shrubs and flowers", planter),
    "street_tree_grate": ("iron grate 1.6 m square with a guard for a tree's trunk (without the tree)", tree_grate),
    "street_bike_rack": ("three iron hoops with two bicycles parked", bike_rack),
    "street_postbox": ("red pillar box for letters (PDF only)", postbox),
    "street_newsstand": ("news kiosk full of papers and magazines, 2.4 x 1.8 x 2.6 m", newsstand),
    "street_bollard": ("cast-iron bollard, 1 m", bollard),
    "street_hydrant": ("red fire hydrant with silver caps", hydrant),
    "street_sign_post": ("finger post with five signs to unlikely places, 3.6 m", sign_post),
    "street_charger": ("charging post for robots with a cable, 1.4 m", charger),
    "street_scooters": ("four rental scooters fallen over each other", scooters),
    "street_cafe_set": ("cafe table with a parasol and two chairs", cafe_set),
}
