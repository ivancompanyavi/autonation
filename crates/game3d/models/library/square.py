"""What stands on the small square at the end of Runway Row: the monument to a unicorn, a pitch stage, two market
stalls, a chess table and an advertising screen. Origins are in the middle of each footprint, fronts face -Y.

The unicorn is sculpted here, not drawn by hand: `Clay` is a block of space in which every point knows how far it is
from the surface; muscles, bones and locks of hair are added to it and flow into each other, then its skin is taken
as a mesh, thinned out, and given the normals and the dark hollows of the fine one.
"""
import math
import random
from contextlib import contextmanager

import bpy  # noqa: I001 (bpy must come first: it makes bmesh importable)
import bmesh
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

from library import kit
from shapes import Ctx, box, cyl, limb, part, sphere, torus

FLAT = {
    "square_bronze": ((0.42, 0.315, 0.19), 0.9, 0.38),
    "square_spray": ((0.80, 0.90, 0.94), 0.0, 0.12),
    "square_orange": ((0.90, 0.42, 0.05), 0.0, 0.5),
    "square_plum": ((0.24, 0.08, 0.22), 0.0, 0.3),
    "square_apple": ((0.45, 0.62, 0.12), 0.0, 0.4),
}


# ---------------------------------------------------------------- clay

class Clay:
    FAR = 0.16  # further out than this, nobody needs to know how far

    def __init__(self, lo, hi, step):
        self.lo, self.step = np.array(lo, "f4"), step
        n = [int((b - a) / step) + 1 for a, b in zip(lo, hi)]
        self.f = np.full(n, self.FAR, "f4")

    def _near(self, lo, hi):
        a = np.maximum(((np.array(lo) - self.FAR - self.lo) / self.step).astype(int), 0)
        b = np.minimum(((np.array(hi) + self.FAR - self.lo) / self.step).astype(int) + 2, self.f.shape)
        cut = tuple(slice(i, j) for i, j in zip(a, b))
        axes = [self.lo[i] + self.step * np.arange(a[i], b[i], dtype="f4") for i in range(3)]
        return cut, np.meshgrid(*axes, indexing="ij", sparse=True)

    def _mix(self, cut, d, k, dig):
        f = self.f[cut]
        if dig:
            f, d = -f, d
        h = np.maximum(k - np.abs(f - d), 0) / k
        out = np.minimum(f, d) - h * h * k / 4
        self.f[cut] = -out if dig else out

    def rod(self, a, b, ra, rb, k=0.05, flat=1.0, dig=False):
        """A limb from a to b, thicker or thinner towards b; `flat` squeezes it sideways (y)."""
        a, b = np.array(a, "f4"), np.array(b, "f4")
        r = max(ra, rb)
        cut, p = self._near(np.minimum(a, b) - r, np.maximum(a, b) + r)
        s = np.array((1, 1 / flat, 1), "f4")
        d = (b - a) * s
        q = [(p[i] - a[i]) * s[i] for i in range(3)]
        t = np.clip(sum(q[i] * d[i] for i in range(3)) / max(float(d @ d), 1e-9), 0, 1)
        dist = np.sqrt(sum((q[i] - t * d[i]) ** 2 for i in range(3))) - (ra + (rb - ra) * t)
        self._mix(cut, dist * (0.5 + 0.5 * flat), k, dig)

    def strand(self, points, radii, k=0.05, flat=1.0, steps=7, dig=False):
        """A limb along a smooth curve through the points."""
        P, R = [np.array(p, "f4") for p in points], list(radii)
        P, R = [2 * P[0] - P[1], *P, 2 * P[-1] - P[-2]], [R[0], *R, R[-1]]
        pts = []
        for i in range(1, len(P) - 2):
            for j in range(steps):
                t = j / steps
                w = (-t + 2 * t * t - t ** 3, 2 - 5 * t * t + 3 * t ** 3, t + 4 * t * t - 3 * t ** 3, -t * t + t ** 3)
                pts.append((sum(P[i - 1 + n] * w[n] for n in range(4)) / 2, R[i] + (R[i + 1] - R[i]) * t))
        pts.append((P[-2], R[-2]))
        for (a, ra), (b, rb) in zip(pts, pts[1:]):
            self.rod(a, b, ra, rb, k, flat, dig)

    def lump(self, c, size, k=0.05, along=(1, 0, 0), dig=False):
        """An egg with half axes `size`: the first one points along `along` (in the plane of the horse, mostly)."""
        u = Vector(along).normalized()
        v = Vector((0, 1, 0))
        v = (v - u * v.dot(u)).normalized()
        w = u.cross(v)
        r = max(size)
        cut, p = self._near([x - r for x in c], [x + r for x in c])
        q = [p[i] - c[i] for i in range(3)]
        e = [sum(q[i] * ax[i] for i in range(3)) / s for ax, s in zip((u, v, w), size)]
        n = np.sqrt(sum(x * x for x in e))
        g = np.sqrt(sum((x / s) ** 2 for x, s in zip(e, size)))
        self._mix(cut, n * (n - 1) / np.maximum(g, 1e-6), k, dig)

    def hoof(self, a, b, ra, rb, k=0.012):
        """A cone cut off flat at both ends."""
        a, b = np.array(a, "f4"), np.array(b, "f4")
        n = float(np.linalg.norm(b - a))
        u = (b - a) / n
        cut, p = self._near(np.minimum(a, b) - rb, np.maximum(a, b) + rb)
        q = [p[i] - a[i] for i in range(3)]
        t = sum(q[i] * u[i] for i in range(3))
        rad = np.sqrt(np.maximum(sum(x * x for x in q) - t * t, 0)) - (ra + (rb - ra) * np.clip(t / n, 0, 1))
        self._mix(cut, np.maximum(rad, np.abs(t - n / 2) - n / 2), k, False)

    def at(self, p):
        i = np.clip(np.rint((p - self.lo) / self.step).astype(int), 0, np.array(self.f.shape) - 1)
        return self.f[i[:, 0], i[:, 1], i[:, 2]]

    def skin(self):
        """The surface as points and quads (surface nets)."""
        f = self.f
        inside = f < 0
        n = np.array(f.shape) - 1
        total, count = np.zeros((*n, 3), "f4"), np.zeros(n, "f4")
        base = np.stack(np.meshgrid(*[np.arange(m, dtype="f4") for m in n], indexing="ij"), -1)
        for ax in range(3):
            o1, o2 = [i for i in range(3) if i != ax]
            for d1 in (0, 1):
                for d2 in (0, 1):
                    c0 = [0, 0, 0]
                    c0[o1], c0[o2] = d1, d2
                    c1 = list(c0)
                    c1[ax] = 1
                    s0, s1 = (tuple(slice(c[i], c[i] + n[i]) for i in range(3)) for c in (c0, c1))
                    hit = np.nonzero(inside[s0] != inside[s1])
                    fa, fb = f[s0][hit], f[s1][hit]
                    q = base[hit] + np.array(c0, "f4")
                    q[:, ax] += fa / (fa - fb)
                    total[hit] += q
                    count[hit] += 1
        cells = np.nonzero(count)
        index = np.full(n, -1, int)
        index[cells] = np.arange(len(cells[0]))
        verts = self.lo + self.step * total[cells] / count[cells][:, None]
        quads = []
        for ax in range(3):
            o1, o2 = (ax + 1) % 3, (ax + 2) % 3
            s0, s1 = [slice(None)] * 3, [slice(None)] * 3
            s0[ax], s1[ax] = slice(0, -1), slice(1, None)
            A, B = inside[tuple(s0)], inside[tuple(s1)]
            e = np.stack(np.nonzero(A != B), -1)
            e = e[(e[:, o1] > 0) & (e[:, o2] > 0) & (e[:, o1] < n[o1]) & (e[:, o2] < n[o2])]
            out = A[tuple(e.T)]
            ring = []
            for d1, d2 in ((1, 1), (0, 1), (0, 0), (1, 0)):
                c = e.copy()
                c[:, o1] -= d1
                c[:, o2] -= d2
                ring.append(index[tuple(c.T)])
            q = np.stack(ring, -1)
            q[~out] = q[~out][:, ::-1]
            quads.append(q)
        return verts, np.concatenate(quads)


def cast(clay, m, tris, place, smooth=2, careful=None):
    """Clay to bronze: its skin with about `tris` triangles, put where the matrix `place` says. The fine skin's
    normals and hollows stay on the coarse one. `careful(points)` says from 0 to 1 where to spare the detail. (It brings its own corners, so build.py leaves it as it is.)"""
    verts, quads = clay.skin()
    fine = bpy.data.meshes.new("fine")
    fine.from_pydata(verts.tolist(), [], quads.tolist())
    o = bpy.data.objects.new("cast", fine)
    Ctx.collection.objects.link(o)
    s = o.modifiers.new("s", "SMOOTH")
    s.factor, s.iterations = 0.5, smooth
    bpy.context.view_layer.update()
    even = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    d = o.modifiers.new("d", "DECIMATE")
    d.ratio = tris / (2 * len(quads))
    if careful:
        group = o.vertex_groups.new(name="careful")
        for v, w in enumerate(careful(verts)):
            group.add([v], 1 - 0.65 * float(w), "REPLACE")
        d.vertex_group, d.vertex_group_factor = "careful", 1.0
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    tree = BVHTree.FromPolygons([v.co for v in even.vertices], [p.vertices for p in even.polygons])
    normals, shade = [], []
    for v in me.vertices:
        _, _, face, _ = tree.find_nearest(v.co)
        near = [even.vertices[i].normal for i in even.polygons[face].vertices]
        n = sum(near, Vector()).normalized()
        n = n if n.dot(v.normal) > 0.2 else v.normal.copy()
        normals.append(n)
        p, a = np.array([v.co]), np.array(n)
        open_ = sum(min(1.0, max(0.0, float(clay.at(p + a * r)[0]) / r)) for r in (0.03, 0.06, 0.11)) / 3
        shade.append(0.30 + 0.70 * min(1.0, max(0.0, open_)) ** 1.3)
    uv = me.uv_layers.new(name="UVMap")
    tint = me.color_attributes.new("Color", "BYTE_COLOR", "CORNER")
    for i, loop in enumerate(me.loops):
        c, g = me.vertices[loop.vertex_index].co, shade[loop.vertex_index]
        uv.data[i].uv = (c.x + c.y * 0.3, c.z)
        # what the rain does not reach goes brown-black, with a breath of green
        tint.data[i].color = (g, g ** 0.92, g ** 0.9, 1)
    me.color_attributes.active_color = tint
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.normals_split_custom_set_from_vertices(normals)
    me.materials.clear()
    me.materials.append(Ctx.material(m))
    o.modifiers.clear()
    o.data = me
    o.matrix_world = place
    o["finished"] = True
    return o


# ---------------------------------------------------------------- the unicorn

def unicorn_clay(step=0.0125):
    """A rearing horse 2.9 m tall. x is forward, z up, its hind hooves on z = 0."""
    c = Clay((-1.65, -0.62, -0.16), (1.45, 0.62, 3.2), step)
    # trunk
    c.strand([(-0.62, 0, 0.98), (-0.38, 0, 1.25), (-0.08, 0, 1.50), (0.18, 0, 1.76), (0.27, 0, 1.92)], (0.31, 0.29, 0.335, 0.32, 0.25), 0.06, 0.82)
    # neck, arched, and the crest along it
    c.strand([(0.16, 0, 1.92), (0.14, 0, 2.20), (0.20, 0, 2.44), (0.36, 0, 2.62)], (0.27, 0.20, 0.155, 0.125), 0.1, 0.62)
    for s in (-1, 1):
        # hindquarters: croup, thigh, the muscles behind it
        c.lump((-0.60, 0.13 * s, 1.06), (0.33, 0.17, 0.25), 0.05, (0.6, 0, 0.75))
        c.lump((-0.70, 0.15 * s, 0.84), (0.27, 0.13, 0.15), 0.035, (0.35, 0, -1))
        # shoulder blade, upper arm, breast, ribs
        c.lump((0.16, 0.17 * s, 1.86), (0.31, 0.105, 0.17), 0.035, (0.25, 0, -1))
        c.lump((0.33, 0.18 * s, 1.63), (0.19, 0.10, 0.13), 0.03, (0.8, 0, -0.4))
        c.lump((0.42, 0.10 * s, 1.80), (0.19, 0.115, 0.13), 0.03, (0.15, 0, 1))
        # the long muscle of the neck, and the groove under it
        c.strand([(0.40, 0.09 * s, 2.52), (0.28, 0.115 * s, 2.28), (0.30, 0.13 * s, 1.98)], (0.045, 0.055, 0.06), 0.03)
        c.strand([(0.37, 0.120 * s, 2.40), (0.35, 0.155 * s, 2.20), (0.38, 0.185 * s, 2.02)], (0.008, 0.014, 0.003), 0.04, dig=True)
        # where the shoulder ends and the ribs begin; the flank
        c.strand([(-0.06, 0.27 * s, 1.96), (0.06, 0.32 * s, 1.72), (0.22, 0.31 * s, 1.50)], (0.02, 0.03, 0.02), 0.06, dig=True)
        c.strand([(-0.52, 0.29 * s, 1.36), (-0.32, 0.31 * s, 1.14), (-0.16, 0.26 * s, 1.02)], (0.03, 0.045, 0.03), 0.09, dig=True)
        for r in range(4):
            x, z = -0.03 - r * 0.075, 1.60 - r * 0.075
            c.strand([(x - 0.05, 0.262 * s, z + 0.09), (x + 0.05, 0.266 * s, z - 0.06), (x + 0.15, 0.20 * s, z - 0.19)], (0.010, 0.012, 0.008), 0.05)

    def hind(y, hip, stifle, hock, fetlock, toe):
        s = 1 if y > 0 else -1
        k = Vector(hock)
        c.strand([(hip[0], y * 0.75, hip[1]), (stifle[0] - 0.06, y * 0.95, stifle[1] + 0.05)], (0.235, 0.165), 0.06, 0.7)
        c.lump((stifle[0], y, stifle[1]), (0.10, 0.08, 0.11), 0.05)
        a, b = Vector((stifle[0], y, stifle[1])), Vector((k.x, y, k.y))
        c.strand([a, a.lerp(b, 0.4) + Vector((-0.015, 0, -0.01)), b], (0.125, 0.105, 0.056), 0.05, 0.78)
        c.lump(a.lerp(b, 0.32) + Vector((-0.02, 0.045 * s, 0.03)), (0.17, 0.05, 0.07), 0.03, b - a)
        heel = b + Vector((-0.075, 0, 0.065))
        c.strand([a.lerp(b, 0.35) + Vector((-0.08, 0, 0.07)), heel], (0.045, 0.024), 0.025)  # the big tendon
        c.strand([heel, b + Vector((-0.02, 0, -0.03))], (0.034, 0.05), 0.03)
        c.lump(b, (0.075, 0.062, 0.062), 0.03, b - a)
        f = Vector((fetlock[0], y, fetlock[1]))
        lower(b, f, Vector((toe[0], y, toe[1])))

    def lower(b, f, t):
        """From hock or knee to the ground: cannon bone, tendon, fetlock, pastern, hoof."""
        d = (f - b).normalized()
        back = Vector((d.z, 0, -d.x))
        if back.x > 0:
            back = -back
        c.strand([b, b.lerp(f, 0.5), f], (0.050, 0.038, 0.042), 0.03)
        c.strand([b + back * 0.035 + d * 0.05, f + back * 0.035 - d * 0.03], (0.024, 0.022), 0.015)
        c.lump(f + back * 0.008, (0.058, 0.05, 0.058), 0.025)
        c.lump(f + back * 0.05, (0.035, 0.028, 0.03), 0.02)
        u = (t - f).normalized()
        n = (t - f).length
        c.rod(f, f + u * n * 0.5, 0.044, 0.046, 0.025)
        c.lump(f + u * n * 0.5, (0.024, 0.062, 0.062), 0.02, u)  # the coronet
        c.hoof(f + u * n * 0.52, t, 0.058, 0.082)

    def fore(y, elbow, knee, fetlock, toe):
        s = 1 if y > 0 else -1
        a, b = Vector((elbow[0], y, elbow[1])), Vector((knee[0], y, knee[1]))
        c.strand([(0.26, y * 0.9, 1.68), a], (0.13, 0.115), 0.05, 0.75)
        c.strand([a, a.lerp(b, 0.35), b], (0.115, 0.092, 0.053), 0.05, 0.8)
        c.lump(a.lerp(b, 0.28) + Vector((0, 0.035 * s, 0.045)), (0.17, 0.045, 0.05), 0.02, b - a)
        c.lump(a.lerp(b, 0.26) + Vector((0, 0.02 * s, -0.05)), (0.15, 0.045, 0.05), 0.02, b - a)
        c.lump(b, (0.068, 0.06, 0.066), 0.025, b - a)
        f = Vector((fetlock[0], y, fetlock[1]))
        lower(b, f, Vector((toe[0], y, toe[1])))

    hind(-0.20, (-0.56, 0.98), (-0.20, 0.80), (-0.60, 0.46), (-0.27, 0.17), (-0.17, 0.03))
    hind(0.20, (-0.54, 1.00), (-0.14, 0.83), (-0.46, 0.46), (-0.08, 0.17), (0.02, 0.03))
    fore(-0.18, (0.46, 1.54), (0.88, 1.70), (1.01, 1.36), (0.93, 1.20))
    fore(0.18, (0.46, 1.64), (0.84, 1.95), (1.15, 1.71), (1.17, 1.52))

    # head: h runs down the nose, n is its brow side
    h, n = Vector((0.70, 0, -0.714)), Vector((0.714, 0, 0.70))
    o = Vector((0.37, 0, 2.68))

    def at(a, b, y=0.0):
        return o + h * a + n * b + Vector((0, y, 0))
    c.strand([at(0.02, -0.01), at(0.20, 0.0), at(0.40, 0.005), at(0.58, -0.005)], (0.115, 0.115, 0.078, 0.068), 0.05, 0.74)
    c.rod(at(0.10, 0.05), at(0.50, 0.045), 0.055, 0.034, 0.04, 0.9)  # the bridge of the nose
    c.strand([at(0.18, -0.10), at(0.40, -0.06), at(0.57, -0.055)], (0.07, 0.042, 0.040), 0.04, 0.7)  # jaw
    c.lump(at(0.61, 0.005), (0.055, 0.062, 0.062), 0.03, h)  # muzzle
    c.lump(at(0.60, -0.062), (0.045, 0.042, 0.03), 0.02, h)  # chin
    for s in (-1, 1):
        c.lump(at(0.16, -0.07, 0.05 * s), (0.125, 0.045, 0.105), 0.025, h)  # cheek
        c.rod(at(0.20, 0.0, 0.082 * s), at(0.44, -0.005, 0.055 * s), 0.016, 0.010, 0.025)  # cheekbone
        c.lump(at(0.165, 0.055, 0.075 * s), (0.065, 0.034, 0.03), 0.018, h)  # brow
        c.lump(at(0.18, 0.030, 0.094 * s), (0.044, 0.020, 0.030), 0.014, h, dig=True)
        c.lump(at(0.18, 0.030, 0.080 * s), (0.031, 0.024, 0.024), 0.004, h)  # eye
        c.lump(at(0.60, 0.028, 0.046 * s), (0.040, 0.026, 0.032), 0.012, h)  # nostril
        c.lump(at(0.612, 0.026, 0.068 * s), (0.027, 0.022, 0.018), 0.008, h, dig=True)
        c.rod(at(0.53, -0.038, 0.062 * s), at(0.66, -0.036, 0.04 * s), 0.012, 0.012, 0.012, dig=True)  # mouth
        ear = at(-0.03, 0.05, 0.062 * s)
        c.strand([ear, ear + Vector((0.005, 0.02 * s, 0.10)), ear + Vector((0.03, 0.012 * s, 0.205))], (0.040, 0.052, 0.008), 0.018, 0.8)
        c.strand([ear + Vector((0.04, 0.03 * s, 0.05)), ear + Vector((0.045, 0.03 * s, 0.14))], (0.026, 0.014), 0.01, dig=True)

    # hair: every lock leaves the crest, falls back with the wind and turns up at its end
    rnd = random.Random(11)
    crest = [(0.27, 2.75), (0.15, 2.70), (0.055, 2.60), (-0.005, 2.48), (-0.045, 2.35), (-0.075, 2.22), (-0.10, 2.10), (-0.12, 1.99)]
    for i, (x, z) in enumerate(crest):
        for s in (-1, 1):
            w = rnd.uniform(0.85, 1.2) * (1.0 - 0.035 * i)
            y, up = 0.03 * s, rnd.uniform(-0.03, 0.05)
            c.strand([(x + 0.09, y * 0.5, z - 0.05), (x - 0.05 * w, y * 2.2, z + 0.03 + up), (x - 0.19 * w, y * 3.4, z - 0.035 + up),
                      (x - 0.31 * w, y * 3.0 + 0.02, z - 0.03 + up), (x - 0.42 * w, y * 2.2 + rnd.uniform(-0.04, 0.05), z + 0.05 + up)],
                     (0.055, 0.056, 0.046, 0.030, 0.006), 0.016, 0.62)
    for i in range(7):  # shorter locks that lie on the neck and fill the roots
        for s in (-1, 1):
            x, z, w = 0.22 - 0.045 * i + 0.006 * i * i, 2.71 - 0.105 * i, rnd.uniform(0.8, 1.2)
            c.strand([(x + 0.05, 0.05 * s, z), (x - 0.03, 0.115 * s, z - 0.05), (x - 0.12 * w, 0.14 * s, z - 0.16), (x - 0.25 * w, 0.13 * s, z - 0.20)],
                     (0.045, 0.045, 0.034, 0.006), 0.014, 0.7)
    for s in (-1, 1):  # forelock, parted by the horn
        c.strand([at(-0.05, 0.06, 0.02 * s), at(0.0, 0.125, 0.045 * s), at(0.10, 0.125, 0.075 * s), at(0.22, 0.10, 0.075 * s), at(0.29, 0.125, 0.10 * s)],
                 (0.035, 0.034, 0.028, 0.018, 0.005), 0.012)
    for i in range(10):
        a = i * math.tau / 10
        y, dx, r = 0.125 * math.sin(a), 0.115 * math.cos(a), rnd.uniform(0.8, 1.25)
        z = rnd.uniform(-0.05, 0.06)
        c.strand([(-0.88, y * 0.15, 1.10), (-1.03 + dx * 0.4, y * 0.5, 1.10 + dx * 0.4), (-1.17 + dx * 0.9, y * 0.95, 0.86 + z),
                  (-1.19 + dx * 1.25, y * 1.35 + z * 0.6, 0.55), (-1.08 + dx * 1.5, y * 1.8 - z * 0.7, 0.27), (-1.15 + dx * 2.4 * r, y * 2.5, 0.09),
                  (-1.27 + dx * 3.2 * r, y * 3.0, 0.10 + 0.05 * r)],
                 (0.055, 0.050, 0.047, 0.044, 0.040, 0.028, 0.006), 0.012)
    # the ground it was cast with
    c.lump((-0.45, 0, -0.09), (1.02, 0.50, 0.13), 0.03)
    for i in range(9):
        a = i * 2.4
        c.lump((-0.45 + 0.65 * math.cos(a), 0.32 * math.sin(a), -0.005), (0.2, 0.13, 0.04 + 0.012 * (i % 3)), 0.04, (math.cos(i), 0, 0.1))
    return c


def horn(a, b, r, m, turns=5, seg=8, rings=20):
    """A twisted horn from a to its tip b."""
    a, b = Vector(a), Vector(b)
    verts, faces = [], []
    for i in range(rings):
        t = i / rings
        for k in range(seg):
            u = k * math.tau / seg
            q = r * (1 - t) ** 0.85 * (1 + 0.2 * math.cos(2 * u - t * turns * math.tau))
            verts.append((q * math.cos(u), q * math.sin(u), t * (b - a).length))
    verts.append((0, 0, (b - a).length))
    for i in range(rings - 1):
        for k in range(seg):
            n = (k + 1) % seg
            faces.append((i * seg + k, i * seg + n, i * seg + seg + n, i * seg + seg + k))
    faces += [((rings - 1) * seg + k, (rings - 1) * seg + (k + 1) % seg, rings * seg) for k in range(seg)]
    return mesh(verts, faces, m, Matrix.Translation(a) @ (b - a).to_track_quat("Z", "Y").to_matrix().to_4x4(), smooth=True)


def mesh(verts, faces, m, place=None, smooth=False):
    me = bpy.data.meshes.new("mesh")
    me.from_pydata(verts, [], faces)
    o = bpy.data.objects.new("mesh", me)
    if place:
        o.matrix_world = place
    o.location.z += Ctx.lift
    Ctx.collection.objects.link(o)
    if Ctx.part:
        o["part"] = Ctx.part
    me.materials.append(Ctx.material(m))
    me.polygons.foreach_set("use_smooth", [smooth] * len(faces))
    return o


def turned_on_lathe(c, outline, m, seg=8, smooth=True, closed=False, cap=True, tip=False):
    """A round thing from its outline (radius, height), from the bottom up; `closed` joins the last to the first."""
    verts = [(c[0] + r * math.cos(k * math.tau / seg), c[1] + r * math.sin(k * math.tau / seg), c[2] + z) for r, z in outline for k in range(seg)]
    n = len(outline)
    faces = [(i * seg + k, i * seg + (k + 1) % seg, (i + 1) % n * seg + (k + 1) % seg, (i + 1) % n * seg + k)
             for i in range(n if closed else n - 1) for k in range(seg)]
    if tip:  # the last ring is a point
        verts = verts[:(n - 1) * seg + 1]
        faces = faces[:(n - 2) * seg] + [((n - 2) * seg + k, (n - 2) * seg + (k + 1) % seg, (n - 1) * seg) for k in range(seg)]
    elif cap and not closed:
        faces.append(tuple(range((n - 1) * seg, n * seg)))
    return mesh(verts, faces, m, smooth=smooth)


def basin(r, rim=0.46, seg=40):
    """A round fountain: a stone kerb, water, and the coins people threw in."""
    turned_on_lathe((0, 0, 0), [(r, 0), (r, 0.10), (r - 0.07, 0.13), (r - 0.07, rim - 0.12), (r - 0.01, rim - 0.09), (r - 0.01, rim),
                                (r - 0.36, rim), (r - 0.36, rim - 0.07), (r - 0.31, rim - 0.09), (r - 0.31, 0.0)], "stone", seg, smooth=False)
    cyl((0, 0, 0.08), r - 0.3, 0.16, "stucco_blue", seg=seg, bevel=0)
    cyl((0, 0, 0.335), r - 0.32, 0.01, "glass", seg=seg, bevel=0)
    rnd = random.Random(4)
    for _ in range(18):
        a, d = rnd.uniform(0, math.tau), rnd.uniform(1.35, r - 0.45)
        cyl((d * math.cos(a), d * math.sin(a), 0.165), 0.035, 0.012, "brass", seg=5, bevel=0)


def jet(a, reach, high=0.55, z=0.36, r=2.0):
    """Water thrown from the rim of the basin towards the middle."""
    d = Vector((math.cos(a), math.sin(a), 0))
    s = d * r + Vector((0, 0, z))
    cyl((s.x, s.y, z + 0.01), 0.035, 0.1, "brass", r2=0.022, seg=5, bevel=0)
    pts = [s + d * (-reach * t) + Vector((0, 0, 0.06 + 4 * high * t * (1 - t) - 0.08 * t)) for t in (0, 0.14, 0.3, 0.5, 0.7, 0.86, 1.0)]
    for i, (p, q) in enumerate(zip(pts, pts[1:])):
        rod(p, q, 0.009 + 0.0015 * i, "square_spray", 4, 0.0105 + 0.0015 * i)
    e = pts[-1]
    turned_on_lathe((e.x, e.y, 0.342), [(0.10, 0), (0.06, 0.02), (0.02, 0.05)], "square_spray", 5)


def rod(a, b, r, m, seg=4, rb=None):
    """A thin bar without ends."""
    a, b = Vector(a), Vector(b)
    o = cyl((a + b) / 2, r, (b - a).length, m, seg=seg, r2=rb, bevel=0, caps=False)
    o.rotation_euler = (b - a).to_track_quat("Z", "Y").to_euler()
    return o


def unicorn():
    basin(2.5)
    for x, y in ((2.46, 0.55), (2.34, 1.0), (2.1, 1.46), (1.8, 1.8), (1.46, 2.1), (1.0, 2.34), (0.55, 2.46)):  # a circle, in boxes
        kit.solid(-x, x, -y, y, 0.46)
    # plinth: steps out of the water, die, cap
    W, D = 2.2, 1.5
    box((0, 0, 0.32), (W + 0.5, D + 0.5, 0.36), "stone", bevel=0.02)
    box((0, 0, 0.57), (W + 0.22, D + 0.22, 0.16), "stone", bevel=0.03)
    box((0, 0, 1.05), (W, D, 0.84), "stone", bevel=0.01)
    box((0, 0, 1.49), (W + 0.12, D + 0.12, 0.08), "stone", bevel=0.02)
    box((0, 0, 1.56), (W + 0.26, D + 0.26, 0.09), "stone", bevel=0.02)
    kit.solid(-1.1, 1.1, -0.75, 0.75, 1.6)
    TOP = 1.605
    # a marble tablet a side
    for turn in (0, math.pi):
        with kit.placed(turn=turn):
            box((0, -D / 2 - 0.005, 1.06), (W - 0.24, 0.05, 0.62), "marble", bevel=0.012)
            for sx in (-1, 1):
                for sz in (-1, 1):
                    cyl((sx * (W / 2 - 0.19), -D / 2 - 0.034, 1.06 + sz * 0.24), 0.02, 0.02, "brass", axis="Y", seg=6, bevel=0)
            f = -D / 2 - 0.034
            if not turn:
                words("TO ALL WHO\nWERE VALUED", (0, f, 1.06), 0.24, "black", "serif")
            else:
                words("PRE-REVENUE\nPOST-MONEY", (0, f, 1.06), 0.23, "black", "plain")
    for k in range(8):
        jet((k + 0.5) * math.tau / 8, 0.62)
    turn = math.radians(-24)
    place = Matrix.Translation((0.2, -0.02, TOP + 0.03)) @ Matrix.Rotation(turn, 4, "Z")
    place = place @ Matrix.Translation((0.28, 0, 0))
    cast(unicorn_clay(), "square_bronze", 7500, place, careful=lambda v: np.clip(1.25 - np.linalg.norm(v - np.array((0.58, 0, 2.52)), axis=1) / 0.45, 0, 1))
    a = place @ Vector((0.37 + 0.70 * 0.06 + 0.714 * 0.09, 0, 2.68 - 0.714 * 0.06 + 0.70 * 0.09))
    d = place.to_3x3() @ Vector((0.62, 0, 0.78))
    horn(a - d * 0.03, a + d * 0.56, 0.042, "brass")



# ---------------------------------------------------------------- pieces

def simple_outlines(me, off):
    """The edges of a flat mesh as loops of points, without the points that matter less than `off`."""
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    after = {}
    for e in bm.edges:
        if e.is_boundary:
            a = e.link_loops[0].vert
            after.setdefault(a, []).append(e.other_vert(a))
    loops = []
    while after:
        first = v = next(iter(after))
        loop = []
        while v in after:
            loop.append(v.co.copy())
            nexts = after[v]
            n = nexts.pop()
            if not nexts:
                del after[v]
            v = n
            if v is first:
                break
        while len(loop) > 4:
            n = len(loop)
            lost = [((loop[i] - loop[i - 1]).cross(loop[(i + 1) % n] - loop[i - 1]).length / max((loop[(i + 1) % n] - loop[i - 1]).length, 1e-9), i)
                    for i in range(n)]
            d, i = min(lost)
            if d > off:
                break
            loop.pop(i)
        if len(loop) > 2:
            loops.append(loop)
    bm.free()
    return loops


def words(text, c, size, m, font="plain", deep=0.0, wide=None):
    """kit.letters, flat and with few corners however big: for screens and printed signs."""
    k = max(1.0, size / 0.19)
    o = kit.letters(text, c, size / k, m, font, deep=0.002, wide=wide and wide / k)
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    outlines = simple_outlines(me, 0.012 * size / k)
    cu = bpy.data.curves.new("words", "CURVE")
    cu.dimensions, cu.fill_mode = "2D", "BOTH"
    for loop in outlines:
        sp = cu.splines.new("POLY")
        sp.points.add(len(loop) - 1)
        for q, v in zip(sp.points, loop):
            q.co = (v.x, v.y, 0, 1)
        sp.use_cyclic_u = True
    tmp = bpy.data.objects.new("words", cu)
    Ctx.collection.objects.link(tmp)
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(tmp.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(tmp)
    if me.polygons and me.polygons[0].normal.z < 0:
        me.flip_normals()
    flat = bpy.data.objects.new("words", me)
    flat.location, flat.rotation_euler, flat.scale = o.location, o.rotation_euler, (k, k, 1)
    if Ctx.part:
        flat["part"] = Ctx.part
    if not me.materials:
        me.materials.append(Ctx.material(m))
    bpy.data.objects.remove(o)
    Ctx.collection.objects.link(flat)
    return flat


@contextmanager
def tipped(x, y, z, tilt):
    """Like kit.placed, but what is made inside is tipped about X: positive raises its back."""
    before = set(Ctx.collection.objects)
    yield
    bpy.context.view_layer.update()
    m = Matrix.Translation((x, y, z)) @ Matrix.Rotation(tilt, 4, "X")
    for o in Ctx.collection.objects:
        if o not in before:
            o.matrix_world = m @ o.matrix_world


def dome(c, r, m, seg=5, squash=0.9):
    """The upper half of a round fruit."""
    turned_on_lathe(c, [(r * 0.97, 0), (r * 0.74, r * 0.66 * squash), (0.0, r * squash)], m, seg, cap=False, tip=True)


def crate(x, y, z, m, tilt=0.32, w=0.72, d=0.46, h=0.15, n=(4, 3), r=0.092, wood="wood", seed=0):
    """A slatted crate full of fruit, tipped towards whoever buys it."""
    rnd = random.Random(seed)
    with tipped(x, y, z, tilt):
        box((0, 0, h * 0.42), (w - 0.03, d - 0.03, h * 0.8), "black", bevel=0)
        for s in (-1, 1):
            box((s * w / 2, 0, h * 0.55), (0.025, d, h * 1.1), wood, bevel=0)
            for k in range(2 if s < 0 else 1):
                box((0, s * d / 2, h * (0.25 + 0.52 * k)), (w + 0.02, 0.016, h * 0.4), wood, bevel=0)
        for i in range(n[0]):
            for j in range(n[1]):
                px, py = (i + 0.5) / n[0] - 0.5, (j + 0.5) / n[1] - 0.5
                dome((px * (w - 0.07) + rnd.uniform(-0.012, 0.012), py * (d - 0.06) + rnd.uniform(-0.012, 0.012), h * 0.78 + rnd.uniform(-0.01, 0.025)),
                     r * rnd.uniform(0.92, 1.08), m)


def tag(price, x, y, z, m="paper", ink="black", w=0.24, h=0.15):
    """A price on a stick, leaning back."""
    rod((x, y + 0.012, z - 0.12), (x, y + 0.012, z), 0.006, "dark", 4)
    box((x, y, z), (w, 0.008, h), m, bevel=0)
    words(price, (x, y - 0.007, z), h * 0.8, ink, "narrow", wide=w * 0.85)


def striped_tent(x, y0, y1, z, rise, colours, n=9, hem=0.2):
    """A tent roof whose ridge runs along X, 2x wide, from y0 to y1; z is its eaves. Cloth has two sides."""
    ridge = (y0 + y1) / 2
    for k in range(n):
        a, b = -x + 2 * x * k / n, -x + 2 * x * (k + 1) / n
        m = (a + b) / 2
        v = [(a, y0, z), (b, y0, z), (b, ridge, z + rise), (a, ridge, z + rise), (b, y1, z), (a, y1, z),
             (a, y0, z - hem * 0.72), (m, y0, z - hem), (b, y0, z - hem * 0.72), (a, y1, z - hem * 0.72), (m, y1, z - hem), (b, y1, z - hem * 0.72)]
        f = [(0, 1, 2, 3), (3, 2, 4, 5), (6, 7, 8, 1, 0), (11, 10, 9, 5, 4)]
        under = [(p[0], p[1] + (0.006 if p[1] == y0 else -0.006 if p[1] == y1 else 0), p[2] - (0.006 if p[2] >= z else 0)) for p in v]
        mesh(v + under, f + [tuple(12 + i for i in reversed(q)) for q in f], colours[k % len(colours)])
    for s in (-1, 1):
        v = [(s * x, y0, z), (s * x, y1, z), (s * x, ridge, z + rise)]
        w = [(p[0] - s * 0.006, *p[1:]) for p in v]
        out = (0, 1, 2) if s > 0 else (2, 1, 0)
        mesh(v + w, [out, tuple(3 + i for i in reversed(out))], colours[0])


def truss(a, b, w=0.24, m="steel", bay=0.5, r=0.02):
    """A box truss from a to b (along X or Z): four tubes and a zigzag on each side."""
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    u = Vector((0, 1, 0))
    v = d.cross(u)
    c = [(u * i + v * j) * w / 2 for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    for q in c:
        rod(a + q, b + q, r, m, 5)
    n = max(1, round((b - a).length / bay))
    for i in range(n):
        for k in range(4):
            p, q = c[k], c[(k + 1) % 4]
            if i % 2:
                p, q = q, p
            rod(a.lerp(b, i / n) + p, a.lerp(b, (i + 1) / n) + q, r * 0.5, m, 3)


# ---------------------------------------------------------------- the stage

def stage():
    H = 0.5
    box((0, 0, H - 0.04), (5.0, 3.0, 0.08), "planks", bevel=0.01)
    box((0, 0, (H - 0.08) / 2), (4.86, 2.86, H - 0.08), "black", bevel=0)
    box((0, -1.505, H - 0.04), (5.0, 0.02, 0.05), "glow_amber", bevel=0)
    words("PITCH DAY, DAILY", (0, -1.437, 0.21), 0.26, "white", "narrow")
    for k in range(2):  # steps at its left end
        box((2.5 + 0.15 + 0.3 * (1 - k), 0.7, (0.17 + 0.165 * k) / 2), (0.3, 1.0, 0.17 + 0.165 * k), "dark", bevel=0.01)
    kit.solid(-2.5, 2.5, -1.5, 1.5, H)
    kit.solid(2.5, 3.1, 0.2, 1.2, 0.33)
    # the goal: two towers and a beam, with the lamps on it
    Y, T = 1.15, 3.75
    for s in (-1, 1):
        box((s * 2.25, Y, H + 0.02), (0.5, 0.5, 0.04), "dark", bevel=0)
        truss((s * 2.25, Y, H + 0.04), (s * 2.25, Y, T + 0.12), bay=0.8)
        kit.solid(s * 2.25 - 0.14, s * 2.25 + 0.14, Y - 0.14, Y + 0.14, 2.2)
    truss((-2.13, Y, T), (2.13, Y, T), bay=0.6)
    for i, x in enumerate((-1.7, -0.6, 0.6, 1.7)):
        with tipped(x, Y - 0.32, T - 0.12, -0.75):
            cyl((0, 0, 0), 0.10, 0.26, "black", r2=0.075, seg=8, bevel=0)
            cyl((0, 0, -0.132), 0.088, 0.008, "glow_lamp", seg=8, bevel=0)
        for sx in (-1, 1):
            rod((x + sx * 0.112, Y - 0.12, T - 0.02), (x + sx * 0.112, Y - 0.34, T - 0.12), 0.01, "dark", 4)
    # the screen
    box((0, Y - 0.02, 2.3), (3.9, 0.1, 2.1), "black", bevel=0.015)
    box((0, Y - 0.075, 2.3), (3.76, 0.01, 1.96), "screen_purple", bevel=0)
    words("IT'S LIKE EMAIL,", (0, Y - 0.086, 2.78), 0.44, "glow_white", "plain", wide=3.4)
    words("BUT FOR EMAIL", (0, Y - 0.086, 2.25), 0.52, "glow_amber", "plain", wide=3.4)
    words("SLIDE 1 OF 94", (0, Y - 0.086, 1.62), 0.15, "glow_white", "narrow")
    box((0, Y + 0.036, 2.3), (3.0, 0.03, 0.12), "dark", bevel=0)
    for x in (-1.2, 1.2):
        rod((x, Y, 3.35), (x, Y, T - 0.1), 0.02, "dark", 4)
    # the lectern, with a microphone and a glass of confidence
    lx, ly = -1.35, -0.75
    box((lx, ly, H + 0.03), (0.6, 0.46, 0.06), "dark", bevel=0.01)
    box((lx, ly, H + 0.55), (0.46, 0.3, 1.0), "wood", bevel=0.015)
    box((lx, ly + 0.03, H + 1.09), (0.62, 0.46, 0.04), "wood", bevel=0.008, rot=(-0.28, 0, 0))
    cyl((lx, ly - 0.155, H + 0.72), 0.13, 0.014, "brass", axis="Y", seg=14, bevel=0)
    words("$", (lx, ly - 0.165, H + 0.72), 0.19, "black", "serif")
    rod((lx + 0.1, ly - 0.14, H + 1.05), (lx + 0.06, ly + 0.06, H + 1.38), 0.008, "black", 4)
    sphere((lx + 0.057, ly + 0.075, H + 1.40), 0.032, "black", seg=6)
    kit.solid(lx - 0.31, lx + 0.31, ly - 0.24, ly + 0.26, H + 1.15)
    kit.person(lx, ly + 0.55, 0.0, H)
    # the stopwatch, as tall as a founder's hopes
    wx, wy, wz = 1.55, -0.85, H + 1.12
    for a in (-0.5, 0.5):
        rod((wx + a * 0.7, wy - 0.12, H), (wx, wy + 0.05, wz - 0.36), 0.018, "dark", 5)
    rod((wx, wy + 0.4, H), (wx, wy + 0.05, wz - 0.36), 0.018, "dark", 5)
    cyl((wx, wy, wz), 0.42, 0.12, "brass", axis="Y", seg=20, bevel=0)
    cyl((wx, wy - 0.062, wz), 0.37, 0.008, "white", axis="Y", seg=20, bevel=0)
    for k in range(8):
        a = k * math.tau / 8
        box((wx + 0.33 * math.sin(a), wy - 0.069, wz + 0.33 * math.cos(a)), (0.016, 0.004, 0.05), "black", bevel=0, rot=(0, a, 0))
    cyl((wx, wy, wz + 0.47), 0.045, 0.1, "brass", seg=8, bevel=0)
    cyl((wx, wy, wz + 0.545), 0.07, 0.06, "brass", seg=10, bevel=0)
    with kit.placed(wx, wy, wz):
        o = cyl((0.29, 0, 0.36), 0.035, 0.09, "brass", seg=8, bevel=0)
        o.rotation_euler = (0, 0.7, 0)
    box((wx, wy - 0.069, wz - 0.02), (0.5, 0.012, 0.22), "black", bevel=0)
    words("0", (wx - 0.13, wy - 0.079, wz - 0.02), 0.19, "glow_red", "plain")
    words("07", (wx + 0.09, wy - 0.079, wz - 0.02), 0.19, "glow_red", "plain")
    with part("move_blink_square_colon", (wx - 0.045, wy - 0.079, wz - 0.02)):
        for dz in (-0.04, 0.04):
            box((wx - 0.045, wy - 0.079, wz - 0.02 + dz), (0.022, 0.006, 0.022), "glow_red", bevel=0)
    kit.solid(wx - 0.42, wx + 0.42, wy - 0.15, wy + 0.4, H + 1.6)
    # loudspeakers
    for s in (-1, 1):
        x = s * 2.2
        box((x, -1.2, H + 0.3), (0.36, 0.34, 0.6), "black", bevel=0)
        for z, r in ((0.2, 0.13), (0.45, 0.07)):
            cyl((x, -1.374, H + z), r, 0.01, "dark", axis="Y", seg=10, bevel=0)
        kit.solid(x - 0.18, x + 0.18, -1.38, -1.02, H + 0.6)


# ---------------------------------------------------------------- the market

def stall_people():
    for sx in (-1, 1):
        for y in (-0.82, 0.86):
            box((sx * 1.22, y, 1.2), (0.07, 0.07, 2.4), "wood", bevel=0)
        box((sx * 1.22, 0.02, 2.2), (0.05, 1.7, 0.06), "wood", bevel=0)
    striped_tent(1.36, -0.98, 1.0, 2.44, 0.5, ("paint_green", "paper"))
    # the table, with a cloth down to the ground
    box((0, -0.3, 0.70), (2.3, 0.98, 0.05), "wood", bevel=0)
    box((0, -0.3, 0.35), (2.2, 0.88, 0.66), "planks", bevel=0)
    for k, m in enumerate(("tape_red", "square_apple", "square_orange")):
        crate(-0.76 + 0.76 * k, -0.55, 0.77, m, seed=k)
    for k, m in enumerate(("line_yellow", "square_plum", "tape_red")):
        crate(-0.76 + 0.76 * k, -0.10, 0.94, m, seed=5 + k, n=(4, 2), d=0.38)
        box((-0.76 + 0.76 * k, -0.06, 0.82), (0.66, 0.3, 0.2), "wood", bevel=0)
    for x, price in ((-0.76, "$2"), (0, "$1"), (0.76, "$3")):
        tag(price, x + 0.2, -0.42, 1.09)
    # the sign on the front
    box((0, -0.79, 0.36), (1.8, 0.03, 0.48), "black", bevel=0)
    words("REAL TOMATOES\nSOME ARE UGLY", (0, -0.811, 0.36), 0.2, "white", "narrow", wide=1.6)
    # the scales hang from the beam
    box((0, -0.35, 2.2), (2.4, 0.05, 0.06), "wood", bevel=0)
    x, y = 0.62, -0.35
    rod((x, y, 2.18), (x, y, 1.98), 0.01, "dark", 4)
    cyl((x, y, 1.86), 0.14, 0.07, "paint_green", axis="Y", seg=14, bevel=0)
    cyl((x, y - 0.038, 1.86), 0.12, 0.006, "paper", axis="Y", seg=14, bevel=0)
    rod((x, y - 0.045, 1.86), (x + 0.05, y - 0.045, 1.94), 0.007, "tape_red", 4)
    for k in range(3):
        a = k * math.tau / 3 + 0.5
        rod((x, y, 1.72), (x + 0.17 * math.cos(a), y + 0.17 * math.sin(a), 1.47), 0.005, "steel", 3)
    turned_on_lathe((x, y, 1.42), [(0.19, 0.05), (0.13, 0.01), (0.12, 0.018), (0.004, 0.012)], "steel", 10, cap=False)
    turned_on_lathe((x, y, 1.40), [(0.004, 0), (0.06, 0), (0.15, 0.03), (0.19, 0.07)], "steel", 10, cap=False)
    for k in range(3):
        dome((x + 0.07 * math.cos(k * 2.1), y + 0.07 * math.sin(k * 2.1), 1.442), 0.055, "tape_red")
    kit.solid(-1.26, 1.26, -0.86, 0.2, 1.2)
    for sx in (-1, 1):
        kit.solid(sx * 1.18, sx * 1.26, 0.82, 0.9, 2.2)
    kit.person(0.1, 0.62)


def low_poly(x, y, z, r, turn):
    """A tomato, as far as the budget went: 20 triangles, and a cap of three."""
    g = (1 + 5 ** 0.5) / 2
    v = [(-1, g, 0), (1, g, 0), (-1, -g, 0), (1, -g, 0), (0, -1, g), (0, 1, g), (0, -1, -g), (0, 1, -g), (g, 0, -1), (g, 0, 1), (-g, 0, -1), (-g, 0, 1)]
    f = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2),
         (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]
    n = r / math.hypot(1, g)
    place = Matrix.Translation((x, y, z + r * 0.8)) @ Matrix.Rotation(turn, 4, "Z")
    mesh([tuple(n * q for q in p) for p in v], f, "tape_red", place)
    t = [(r * 0.62 * math.cos(k * math.tau / 3), r * 0.62 * math.sin(k * math.tau / 3), r * 0.93) for k in range(3)] + [(0, 0, r * 1.25)]
    mesh(t, [(0, 1, 3), (1, 2, 3), (2, 0, 3), (2, 1, 0)], "foliage", place)


def stall_ai():
    # a counter without anybody behind it
    box((0, -0.3, 0.42), (2.3, 0.98, 0.74), "white", bevel=0.02)
    box((0, -0.3, 0.03), (2.16, 0.84, 0.06), "black", bevel=0)
    box((0, -0.3, 0.81), (2.4, 1.06, 0.05), "black", bevel=0.01)
    box((0, -0.80, 0.115), (2.2, 0.012, 0.03), "glow_cyan", bevel=0)
    words("NOW WITH FLAVOUR (BETA)", (0, -0.797, 0.47), 0.17, "black", "plain", wide=2.1)
    rnd = random.Random(2)
    for k in range(3):
        x = -0.76 + 0.76 * k
        with tipped(x, -0.32, 0.95, 0.26):
            box((0, 0, 0.0), (0.68, 0.8, 0.05), "white", bevel=0)
            box((0, 0, 0.03), (0.6, 0.72, 0.012), "black", bevel=0)
            for i in range(3):
                for j in range(3):
                    if (k, i, j) == (1, 2, 1):  # one was rendered at the lowest setting
                        box(((i - 1) * 0.19, (j - 1) * 0.22, 0.11), (0.13, 0.13, 0.13), "tape_red", bevel=0)
                    elif (k, i, j) != (2, 0, 2):
                        low_poly((i - 1) * 0.19, (j - 1) * 0.22, 0.035, 0.085, rnd.uniform(0, 6))
        box((x, -0.1, 0.9), (0.5, 0.3, 0.16), "black", bevel=0)
    # canopy on two posts, with the name on its edge
    for sx in (-1, 1):
        box((sx * 1.2, 0.86, 1.25), (0.09, 0.09, 2.5), "black", bevel=0)
        box((sx * 1.2, 0.86, 0.02), (0.26, 0.26, 0.04), "black", bevel=0)
        kit.solid(sx * 1.13, sx * 1.27, 0.79, 0.93, 2.2)
    box((0, 0.0, 2.56), (2.72, 1.98, 0.12), "white", bevel=0.02)
    box((0, 0.0, 2.49), (2.5, 1.76, 0.03), "black", bevel=0)
    for y in (-0.5, 0.4):
        box((0, y, 2.468), (2.1, 0.07, 0.02), "glow_cool", bevel=0)
    box((0, -1.0, 2.60), (2.72, 0.06, 0.62), "black", bevel=0.01)
    words("SYNTHETIC TOMATOES", (0, -1.036, 2.71), 0.23, "glow_cyan", "plain", wide=2.5)
    words("(LOW POLY)", (0, -1.036, 2.45), 0.19, "white", "plain")
    # the back: a panel that says who is to blame
    box((0, 0.88, 1.55), (2.2, 0.05, 1.1), "black", bevel=0)
    for s in (0, math.pi):
        with kit.placed(0, 0.88, 0, s):
            words("NO REFUNDS" if s else "STAFF: 0\nQUEUE: ALSO 0", (0, -0.031, 1.6), 0.19, "white", "narrow")
    # it is watching the tomatoes
    rod((0.95, 0.2, 2.48), (0.95, 0.2, 2.3), 0.02, "dark", 5)
    with part("move_turn_square_camera", (0.95, 0.2, 2.24)):
        box((0.95, 0.16, 2.24), (0.11, 0.26, 0.11), "white", bevel=0.01)
        cyl((0.95, 0.02, 2.24), 0.042, 0.05, "black", axis="Y", seg=8, bevel=0)
        cyl((0.95, -0.007, 2.24), 0.02, 0.006, "glow_red", axis="Y", seg=6, bevel=0)
    # and here one pays
    px, py = -1.52, -0.72
    cyl((px, py, 0.02), 0.17, 0.04, "black", seg=12, bevel=0)
    box((px, py, 0.6), (0.08, 0.08, 1.16), "white", bevel=0)
    with tipped(px, py - 0.03, 1.26, -0.3):
        box((0, 0, 0), (0.42, 0.05, 0.42), "black", bevel=0.01)
        box((0, -0.028, 0.0), (0.38, 0.008, 0.38), "screen_cyan", bevel=0)
        words("BLINK\nTO PAY", (0, -0.036, 0.05), 0.13, "glow_white", "narrow", wide=0.34)
        box((0, -0.034, -0.13), (0.2, 0.006, 0.03), "glow_green", bevel=0)
    kit.solid(-1.13, 1.13, 0.82, 0.93, 2.1, 1.0)  # the panel at the back
    kit.solid(px - 0.17, px + 0.17, py - 0.17, py + 0.17, 1.45)
    kit.solid(-1.2, 1.2, -0.84, 0.23, 1.15)


# ---------------------------------------------------------------- chess

PIECES = {  # radius and height of the outline, for a square of 60 mm
    "pawn": [(0.019, 0), (0.017, 0.008), (0.009, 0.014), (0.008, 0.03), (0.014, 0.037), (0.012, 0.05), (0.003, 0.055)],
    "rook": [(0.021, 0), (0.019, 0.01), (0.012, 0.016), (0.012, 0.042), (0.018, 0.047), (0.018, 0.063)],
    "queen": [(0.023, 0), (0.020, 0.012), (0.011, 0.02), (0.009, 0.06), (0.018, 0.08), (0.012, 0.086), (0.003, 0.095)],
    "king": [(0.023, 0), (0.021, 0.012), (0.012, 0.02), (0.010, 0.07), (0.018, 0.076), (0.016, 0.095), (0.004, 0.1), (0.004, 0.118)],
}


def chess():
    Z = 0.76
    turned_on_lathe((0, 0, 0), [(0.34, 0), (0.34, 0.06), (0.17, 0.12), (0.13, 0.3), (0.15, 0.55), (0.30, 0.63)], "concrete", 12, smooth=False)
    box((0, 0, Z - 0.07), (0.86, 0.86, 0.14), "concrete", bevel=0.02)
    kit.solid(-0.43, 0.43, -0.43, 0.43, Z)
    # the board: marble with dark squares let into it
    S = 0.066
    box((0, 0, Z + 0.004), (S * 8 + 0.05, S * 8 + 0.05, 0.012), "black", bevel=0)
    box((0, 0, Z + 0.008), (S * 8, S * 8, 0.012), "marble", bevel=0)

    def spot(file, rank):
        return (file - 3.5) * S, (rank - 3.5) * S, Z + 0.0155
    v, f = [], []
    for i in range(8):
        for j in range(8):
            if (i + j) % 2 == 0:
                x, y, z = spot(i, j)
                n = len(v)
                v += [(x - S / 2, y - S / 2, z), (x + S / 2, y - S / 2, z), (x + S / 2, y + S / 2, z), (x - S / 2, y + S / 2, z)]
                f.append((n, n + 1, n + 2, n + 3))
    mesh(v, f, "dark")
    # white (the person, at the front) was mated on the back rank; the machine lost one pawn, to be polite
    for kind, m, file, rank in (("pawn", "paper", 5, 1), ("pawn", "paper", 6, 1), ("pawn", "paper", 7, 1), ("rook", "paper", 1, 6),
                                ("rook", "black", 3, 0), ("king", "black", 6, 7), ("pawn", "black", 5, 6), ("pawn", "black", 7, 6), ("queen", "black", 2, 4)):
        turned_on_lathe(spot(file, rank), PIECES[kind], m, 6)
    o = turned_on_lathe((0, 0, 0), PIECES["king"], "paper", 6)  # he has laid himself down
    x, y, z = spot(6, 0)
    o.matrix_world = Matrix.Translation((x - 0.035, y - 0.004, z + 0.021)) @ Matrix.Rotation(-0.12, 4, "Z") @ Matrix.Rotation(math.pi / 2 + 0.03, 4, "Y")
    # what was taken stands beside the board
    for k in range(4):
        turned_on_lathe((0.36, 0.05 + k * 0.055, Z), PIECES["pawn" if k else "queen"], "paper", 6)
    # the clock: one side has used a second
    box((-0.36, 0, Z + 0.05), (0.08, 0.22, 0.1), "wood", bevel=0.008)
    for s in (-1, 1):
        cyl((-0.317, s * 0.055, Z + 0.052), 0.04, 0.008, "paper", axis="X", seg=10, bevel=0)
        rod((-0.311, s * 0.055, Z + 0.052), (-0.311, s * 0.055 + (0.02 if s < 0 else 0), Z + (0.075 if s > 0 else 0.03)), 0.003, "black", 3)
        cyl((-0.36, s * 0.06, Z + 0.105), 0.012, 0.02, "brass", seg=6, bevel=0)
    # two stools; the machine is bolted onto its own
    for y in (-0.82, 0.82):
        turned_on_lathe((0, y, 0), [(0.19, 0), (0.17, 0.06), (0.13, 0.14), (0.13, 0.32), (0.19, 0.38), (0.2, 0.45), (0.18, 0.47)], "concrete", 12, smooth=False)
        kit.solid(-0.19, 0.19, y - 0.19, y + 0.19, 0.47 if y < 0 else 1.15)
    by = 0.82
    cyl((0, by, 0.485), 0.13, 0.03, "dark", seg=12, bevel=0)
    for k in range(4):
        a = (k + 0.5) * math.pi / 2
        cyl((0.105 * math.cos(a), by + 0.105 * math.sin(a), 0.505), 0.012, 0.015, "steel", seg=6, bevel=0)
    cyl((0, by, 0.58), 0.09, 0.17, "white", r2=0.075, seg=12, bevel=0)
    cyl((0, by, 0.70), 0.075, 0.17, "dark", axis="X", seg=10, bevel=0)
    elbow = (0, by + 0.10, 1.10)
    limb((0, by, 0.70), elbow, 0.05, "white", seg=8, joint=False)
    cyl(elbow, 0.062, 0.15, "dark", axis="X", seg=10, bevel=0)
    with part("move_nod_square_arm", elbow):  # it waits, nodding: another game?
        wrist = (0, 0.36, 1.16)
        limb(elbow, wrist, 0.038, "white", seg=8, joint=False)
        cyl(wrist, 0.045, 0.11, "dark", axis="X", seg=8, bevel=0)
        limb(wrist, (0, 0.35, 1.06), 0.024, "steel", seg=6, joint=False)
        for s in (-1, 1):
            box((s * 0.028, 0.35, 1.02), (0.012, 0.03, 0.10), "dark", bevel=0)
        box((0, 0.35, 1.065), (0.08, 0.045, 0.025), "dark", bevel=0)
        cyl((0, 0.298, 1.18), 0.018, 0.02, "glow_cyan", axis="Y", seg=6, bevel=0)
    # the score, on the side the street sees
    box((0, -0.437, Z - 0.07), (0.78, 0.014, 0.11), "brass", bevel=0)
    words("YOU 0  ARM 4,812", (0, -0.450, Z - 0.07), 0.12, "black", "narrow", wide=0.74)


# ---------------------------------------------------------------- the billboard

def billboard():
    B, W, H = 2.3, 2.0, 3.0
    mid = B + H / 2
    box((0, 0, 0.06), (1.0, 0.8, 0.12), "concrete", bevel=0.02)
    box((0, 0, 0.14), (0.56, 0.5, 0.04), "steel", bevel=0)
    for sx in (-1, 1):
        for sy in (-1, 1):
            cyl((sx * 0.22, sy * 0.19, 0.175), 0.025, 0.035, "dark", seg=6, bevel=0)
    box((0, 0, 1.2), (0.3, 0.2, 2.2), "dark", bevel=0.02)
    box((0, -0.105, 0.75), (0.2, 0.014, 0.5), "steel", bevel=0)
    box((0, 0, B - 0.05), (0.9, 0.26, 0.12), "dark", bevel=0.01)
    kit.solid(-0.5, 0.5, -0.4, 0.4, 0.12)
    kit.solid(-0.15, 0.15, -0.11, 0.11, 2.2)
    box((0, 0, mid), (W + 0.14, 0.30, H + 0.14), "black", bevel=0.03)
    box((0, 0, B + H + 0.10), (W + 0.2, 0.42, 0.05), "dark", bevel=0)
    for sx in (-1, 1):  # vents, where it sheds the heat of its ideas
        for k in range(5):
            box((sx * (W / 2 + 0.075), 0, B + 0.5 + k * 0.4), (0.012, 0.2, 0.2), "dark", bevel=0)
    f = -0.158
    box((0, -0.152, mid), (W, 0.012, H), "screen_purple", bevel=0)
    # one side: a bed, crossed out
    words("SLEEP IS", (0, f - 0.004, B + 2.62), 0.36, "glow_white", "plain", wide=1.8)
    words("A LEGACY", (0, f - 0.004, B + 2.24), 0.36, "glow_white", "plain", wide=1.8)
    words("FEATURE", (0, f - 0.004, B + 1.86), 0.36, "glow_white", "plain", wide=1.8)
    y, z = f - 0.004, B + 1.02
    box((-0.6, y, z + 0.08), (0.06, 0.006, 0.6), "glow_cyan", bevel=0)
    box((0, y, z - 0.08), (1.2, 0.006, 0.12), "glow_cyan", bevel=0)
    box((0.6, y, z - 0.06), (0.06, 0.006, 0.3), "glow_cyan", bevel=0)
    box((0.13, y, z + 0.05), (0.8, 0.006, 0.1), "glow_cyan", bevel=0)
    cyl((-0.42, y, z + 0.09), 0.1, 0.006, "glow_cyan", axis="Y", seg=14, bevel=0)
    box((0, y - 0.008, z + 0.05), (1.5, 0.006, 0.09), "glow_red", bevel=0, rot=(0, 0.5, 0))
    words("NAPLESS PRO", (0, y, B + 0.42), 0.24, "glow_amber", "plain", wide=1.7)
    words("$99 A NIGHT", (0, y, B + 0.18), 0.17, "glow_white", "plain")
    with kit.placed(turn=math.pi):  # the other: a face that agrees
        box((0, -0.152, mid), (W, 0.012, H), "screen_cyan", bevel=0)
        words("REPLACE", (0, y, B + 2.64), 0.34, "glow_white", "plain", wide=1.8)
        words("YOUR CEO", (0, y, B + 2.28), 0.34, "glow_white", "plain", wide=1.8)
        words("WITH THIS SIGN", (0, y, B + 1.94), 0.26, "glow_amber", "plain", wide=1.8)
        c = B + 1.18
        o = torus((0, y, c), 0.48, 0.035, "glow_cyan", axis="Y", seg=20, sides=4)
        o.scale = (1, 1, 0.12)
        for s in (-1, 1):
            box((s * 0.17, y, c + 0.13), (0.09, 0.006, 0.16), "glow_cyan", bevel=0)
        for k in range(7):
            a = math.pi * (1.17 + 0.66 * k / 6)
            box((0.27 * math.cos(a), y, c + 0.27 * math.sin(a)), (0.05, 0.006, 0.14), "glow_cyan", bevel=0, rot=(0, -a, 0))
        words("IT ALREADY\nAGREES WITH YOU", (0, y, B + 0.34), 0.195, "glow_white", "plain", wide=1.8)


MODELS = {
    "square_unicorn": ("bronze monument of a rearing unicorn on a stone plinth in a round fountain, 5 m across, 4.8 m tall", unicorn),
    "square_stage": ("a small open-air pitch stage with a truss, a screen, a lectern and a giant stopwatch, 5 x 3 m", stage),
    "square_stall_people": ("a farmers' market stall with crates of fruit, hanging scales and a striped tent roof, 2.7 m wide", stall_people),
    "square_stall_ai": ("an unattended market stall that sells low-poly tomatoes, with a camera and a payment pole, 2.7 m wide", stall_ai),
    "square_chess": ("a stone chess table with two stools; a small robot arm sits on one and has just won", chess),
    "square_billboard": ("a double-sided advertising screen of 2 x 3 m on a post, 5.4 m tall", billboard),
}
