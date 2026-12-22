"""Trees, hedges, grass and hills (built by build.py).

Leaves are cards with a spray of scanned leaves on them (scenery_textures.py). They are lit as the round crown
they belong to, not as flat cards, so a tree has a sunny and a shady side; and they get darker towards the
middle of the crown. Each `*_far` tree is the same tree with a few big cards, for where nobody gets close.
Plants bring their own texture coordinates, colours and normals ("finished"), so build.py leaves them as they are.
"""
import math
import random

import bpy
from mathutils import Vector, noise

from shapes import Ctx, box, limb


def _finished(name, m, verts, faces, normals, colors, uvs=None):
    """A mesh with a normal, a colour (and a place in its picture) for every corner point."""
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    at = [v for f in faces for v in f]
    if uvs:
        layer = me.uv_layers.new(name="UVMap")
        for k, v in enumerate(at):
            layer.data[k].uv = uvs[v]
    paint = me.color_attributes.new("Color", "BYTE_COLOR", "CORNER")
    for k, v in enumerate(at):
        paint.data[k].color = (*colors[v], 1.0)
    me.color_attributes.active_color = paint
    for p in me.polygons:
        p.use_smooth = True
    me.normals_split_custom_set_from_vertices([Vector(n).normalized() for n in normals])
    me.materials.append(Ctx.material(m))
    o = bpy.data.objects.new(name, me)
    o["finished"] = True
    Ctx.collection.objects.link(o)
    return o


class Leaves:
    """Cards of leaves, collected into one mesh."""

    def __init__(self, middle, reach, row, tint=(1.0, 1.0, 1.0)):
        self.v, self.f, self.n, self.c, self.uv = [], [], [], [], []
        self.middle, self.reach, self.row, self.tint = Vector(middle), Vector(reach), row, tint

    def card(self, foot, way, size, rnd, shade=1.0):
        """A spray that grows from `foot` along `way`."""
        way = Vector(way).normalized()
        across = way.cross(Vector((rnd.gauss(0, 1), rnd.gauss(0, 1), rnd.gauss(0, 1)))).normalized()
        q = rnd.randrange(2)
        flip = rnd.random() < 0.5
        # the stalk is a fifth of the way up the picture
        low, high = Vector(foot) - way * size * 0.2, Vector(foot) + way * size * 0.8
        points = [low - across * size / 2, low + across * size / 2, high + across * size / 2, high - across * size / 2]
        u0, u1 = q * 0.5, q * 0.5 + 0.5
        if flip:
            u0, u1 = u1, u0
        v0 = 0.5 if self.row == 0 else 0.0
        corners = [(u0, v0), (u1, v0), (u1, v0 + 0.5), (u0, v0 + 0.5)]
        warm = rnd.uniform(0.86, 1.10)
        for side in (0, 1):
            k = len(self.v)
            for p, uv in zip(points, corners):
                d = Vector([(p[i] - self.middle[i]) / self.reach[i] for i in range(3)])
                deep = min(1.0, d.length)
                light = (0.42 + 0.58 * deep ** 1.4) * (0.88 + 0.12 * max(-1.0, min(1.0, d.z))) * shade
                self.v.append(tuple(p))
                self.n.append((d.x, d.y, d.z + 0.6))
                self.c.append(tuple(min(1.0, light * t * w) for t, w in zip(self.tint, (warm, 1.0, 1.0))))
                self.uv.append(uv)
            quad = (k, k + 1, k + 2, k + 3)
            self.f.append(quad if side == 0 else tuple(reversed(quad)))

    def done(self):
        return _finished("leaves", "leaves", self.v, self.f, self.n, self.c, self.uv)


def _clumps(leaves, clumps, each, size, rnd):
    for (c, r) in clumps:
        c = Vector(c)
        for k in range(each):
            # spread evenly over a ball
            z = 1 - 2 * (k + 0.5) / each
            a = k * 2.39996 + rnd.uniform(-0.3, 0.3)
            s = math.sqrt(1 - z * z)
            out = Vector((s * math.cos(a), s * math.sin(a), z))
            way = out + Vector((rnd.gauss(0, 0.3), rnd.gauss(0, 0.3), 0.25 + rnd.gauss(0, 0.2)))
            leaves.card(c + out * r * rnd.uniform(0.15, 0.6), way, size * rnd.uniform(0.8, 1.2), rnd)


def _broad(far):
    """A broad tree, nine metres tall: boughs that fork, a clump of leaves at the end of each."""
    rnd = random.Random(6)
    trunk = [(0, 0, -0.1), (0.06, 0.03, 1.5), (0.0, 0.12, 2.8), (0.12, 0.05, 4.2), (0.02, -0.05, 5.8), (0.1, -0.1, 7.2)]
    r = [0.27, 0.21, 0.18, 0.14, 0.10, 0.06]
    for k in range(5):
        limb(trunk[k], trunk[k + 1], (r[k] + r[k + 1]) / 2, "bark", seg=5 if far else 10, joint=not far)
    clumps = [((0.1, -0.1, 7.7), 1.15), ((0.0, 0.2, 6.3), 1.35)]
    for k in range(11):
        a, up = k * 2.4 + rnd.uniform(-0.3, 0.3), k / 10
        z = 2.7 + up * 2.9
        reach = (2.75 - up * 1.2) * rnd.uniform(0.85, 1.12)
        end = Vector((reach * math.cos(a), reach * math.sin(a), z + 1.35 + rnd.uniform(-0.3, 0.4)))
        mid = Vector((end.x * 0.5, end.y * 0.5, z + 0.45))
        if not far:
            limb((0.05, 0.05, z), mid, 0.085 - 0.03 * up, "bark", seg=7)
            limb(mid, end, 0.05, "bark", seg=6, joint=False)
            for s in (-1, 1):
                limb(mid, end + Vector((-s * math.sin(a), s * math.cos(a), 0.2)) * 0.7, 0.03, "bark", seg=5, joint=False)
        clumps.append((tuple(end), rnd.uniform(1.15, 1.6)))
    leaves = Leaves((0, 0, 5.4), (3.9, 3.9, 3.6), 0)
    _clumps(leaves, clumps, 6 if far else 30, 2.3 if far else 1.3, rnd)
    leaves.done()


def _slim(far):
    """A slim tree, eleven metres tall, with small light leaves: it stands along streets."""
    rnd = random.Random(12)
    limb((0, 0, -0.1), (0.05, 0.0, 4.5), 0.15, "bark", seg=5 if far else 10)
    limb((0.05, 0.0, 4.5), (0.0, 0.05, 9.8), 0.08, "bark", seg=5 if far else 8)
    clumps = []
    n = 12 if far else 24
    for k in range(n):
        up = k / (n - 1)
        z = 3.0 + up * 7.3
        wide = 1.45 * math.sin(math.pi * (0.16 + 0.80 * up)) ** 0.8
        a = k * 2.4
        end = (wide * math.cos(a), wide * math.sin(a), z)
        if not far:
            limb((0.03, 0.0, z - 1.0), end, 0.035, "bark", seg=5, joint=False)
        clumps.append((end, 1.15 * (1.05 - 0.45 * up)))
    leaves = Leaves((0, 0, 6.6), (2.3, 2.3, 5.0), 1)
    _clumps(leaves, clumps, 5 if far else 15, 2.0 if far else 1.2, rnd)
    leaves.done()


def hedge():
    """Four metres of clipped hedge."""
    rnd = random.Random(3)
    box((0, 0, 0.5), (3.9, 0.7, 0.95), "foliage_dark", bevel=0)
    leaves = Leaves((0, 0, 0.35), (2.6, 0.75, 0.95), 0, tint=(0.80, 0.86, 0.80))
    for k in range(210):
        x = rnd.uniform(-1.95, 1.95)
        if k % 5 < 2:
            foot, way = (x, rnd.uniform(-0.35, 0.35), 0.75), (rnd.gauss(0, 0.5), rnd.gauss(0, 0.4), 1)
        else:
            s = 1 if k % 2 else -1
            foot, way = (x, 0.22 * s, rnd.uniform(0.1, 0.85)), (rnd.gauss(0, 0.5), s, rnd.uniform(0.0, 0.9))
        leaves.card(foot, way, rnd.uniform(0.45, 0.62), rnd)
    leaves.done()


def shrub():
    """A round bush as tall as a person's chest."""
    rnd = random.Random(9)
    leaves = Leaves((0, 0, 0.45), (0.95, 0.95, 0.95), 1, tint=(0.9, 0.95, 0.9))
    for k in range(75):
        a, up = k * 2.4, rnd.uniform(0.05, 1.0)
        out = Vector((math.cos(a) * (1.1 - up), math.sin(a) * (1.1 - up), 0.25 + up))
        leaves.card(out.normalized() * 0.28 + Vector((0, 0, 0.12)), out, rnd.uniform(0.7, 0.95), rnd)
    leaves.done()


def grass(seed, far=False):
    """One cell (4 m) of lawn: tufts of blades, a few of them dry, and small flowers. It is lit like the ground
    it stands on, so it blends in where it ends. Blades have one side only: the game draws them from both.
    `far` is the same lawn with half the blades, each a single triangle and wide enough to cover as much."""
    rnd = random.Random(seed)
    v, f, n, c = [], [], [], []

    def leaf(root, lean, tall, wide, dark, light):
        side = Vector((-lean.y, lean.x, 0)).normalized() * wide / 2
        mid, tip = root + Vector((lean.x * 0.35, lean.y * 0.35, tall * 0.6)), root + Vector((lean.x, lean.y, tall))
        k = len(v)
        if far:
            v.extend(tuple(p) for p in (root - side * 2.6, root + side * 2.6, tip))
            n.extend([(0, 0, 1)] * 3)
            c.extend([dark, dark, light])
            f.append((k, k + 1, k + 2))
            return
        v.extend(tuple(p) for p in (root - side, root + side, mid + side * 0.8, mid - side * 0.8, tip))
        n.extend([(0, 0, 1)] * 5)
        half = tuple((a + b) / 2 for a, b in zip(dark, light))
        c.extend([dark, dark, half, half, light])
        f.extend([(k, k + 1, k + 2, k + 3), (k + 3, k + 2, k + 4)])

    for _ in range(300):
        x, y = rnd.uniform(-2, 2), rnd.uniform(-2, 2)
        tuft = rnd.uniform(0.6, 1.3) * (1.5 if rnd.random() < 0.08 else 1.0)
        dry = rnd.random() < 0.10
        green = rnd.uniform(0.85, 1.15)
        for blade in range(4):
            a, tall = rnd.uniform(0, math.tau), 0.11 * tuft * rnd.uniform(0.7, 1.3)
            lean = Vector((math.cos(a), math.sin(a), 0)) * tall * rnd.uniform(0.3, 0.9)
            root = Vector((x + rnd.gauss(0, 0.05), y + rnd.gauss(0, 0.05), -0.01))
            dark = (0.055 * green, 0.100 * green, 0.024)
            light = (0.24, 0.21, 0.10) if dry else (0.125 * green, 0.205 * green, 0.045)
            wide = rnd.uniform(0.014, 0.024)
            if not far or blade % 2:
                leaf(root, lean, tall, wide, dark, light)
    for _ in range(5 if seed % 2 else 0):
        x, y, tall = rnd.uniform(-2, 2), rnd.uniform(-2, 2), rnd.uniform(0.08, 0.16)
        bloom = (0.80, 0.80, 0.74) if rnd.random() < 0.6 else (0.80, 0.55, 0.05)
        if not far:
            leaf(Vector((x, y, 0)), Vector((0.01, 0.0, 0)), tall, 0.006, (0.05, 0.10, 0.02), (0.10, 0.18, 0.04))
        k = len(v)
        v.extend([(x + 0.022 * math.cos(i * math.tau / 6), y + 0.022 * math.sin(i * math.tau / 6), tall) for i in range(6)])
        n.extend([(0, 0, 1)] * 6)
        c.extend([bloom] * 6)
        f.append(tuple(range(k, k + 6)))
    _finished("blades", "blades", v, f, n, c)


def hills():
    """The land around the city, from its last streets to the horizon: fields, then wooded hills."""
    rings = [900, 1000, 1120, 1250, 1400, 1570, 1760, 1980, 2250, 2600]
    seg = 160
    v, f, c = [], [], []
    for j, r in enumerate(rings):
        t = j / (len(rings) - 1)
        for k in range(seg):
            a = k * math.tau / seg
            x, y = r * math.cos(a), r * math.sin(a)
            p = Vector((x / 520, y / 520, 3.7))
            rough = noise.fractal(p, 1.0, 2.1, 5)
            rise = max(0.0, t - 0.12) ** 1.15
            z = -0.5 + rise * (165 + 150 * rough) * (0.75 + 0.5 * noise.noise(Vector((math.cos(a) * 1.5, math.sin(a) * 1.5, 9))))
            v.append((x, y, z if j else -0.5))
            wood = noise.noise(Vector((x / 160, y / 160, 1.3))) + 0.9 * t - 0.25
            field, trees = (0.17, 0.22, 0.07), (0.030, 0.060, 0.024)
            if noise.noise(Vector((x / 210, y / 210, 7.7))) > 0.25:
                field = (0.30, 0.27, 0.12)
            m = min(1.0, max(0.0, wood * 3 + 0.5))
            grain = 1 + 0.25 * noise.noise(Vector((x / 45, y / 45, 0.2)))
            c.append(tuple((a * (1 - m) + b * m) * grain for a, b in zip(field, trees)))
    for j in range(len(rings) - 1):
        for k in range(seg):
            a, b = j * seg + k, j * seg + (k + 1) % seg
            f.append((a, a + seg, b + seg, b))
    # smooth normals from the faces around each point
    n = [Vector() for _ in v]
    for q in f:
        p = [Vector(v[i]) for i in q]
        up = (p[1] - p[0]).cross(p[3] - p[0])
        up = up if up.z > 0 else -up
        for i in q:
            n[i] += up
    f = [q if (Vector(v[q[1]]) - Vector(v[q[0]])).cross(Vector(v[q[3]]) - Vector(v[q[0]])).z > 0 else q[::-1] for q in f]
    _finished("hills", "hills", v, f, n, c)


MODELS = {
    "yard_tree": lambda: _broad(False), "yard_tree_far": lambda: _broad(True),
    "yard_slim_tree": lambda: _slim(False), "yard_slim_tree_far": lambda: _slim(True),
    "yard_hedge": hedge, "yard_shrub": shrub, "land_hills": hills,
    "yard_grass_0": lambda: grass(20), "yard_grass_1": lambda: grass(21), "yard_grass_2": lambda: grass(23),
    "yard_grass_0_far": lambda: grass(20, True), "yard_grass_1_far": lambda: grass(21, True), "yard_grass_2_far": lambda: grass(23, True),
}
