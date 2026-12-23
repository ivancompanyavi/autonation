"""Vehicles that are looked at from a metre away: a robotaxi, a delivery van, a cargo bike and a taco truck (before and after).

They stand along Y with their nose to -Y, the origin in the middle on the ground. A body is a `Shell`: a stack of
rounded outlines, bottom to top, that windows, doors, lamps and wheel arches are cut out of as if with a knife, seen
from the side ("X") or from the front ("Y"). Its shading comes from a much finer copy of the same shape, so a few hundred
faces look like pressed steel, and cuts leave no dents in the reflections.
"""
import math

import bpy  # noqa: I001 (bpy must come first: it makes bmesh importable)
import bmesh
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from library import kit
from shapes import Ctx, box, cyl, limb, part, sphere, torus

FLAT = {
    "vehicles_pearl": ((0.86, 0.88, 0.87), 0.05, 0.25),
    "vehicles_orange": ((0.86, 0.36, 0.09), 0.05, 0.28),
    "vehicles_turquoise": ((0.10, 0.50, 0.50), 0.05, 0.3),
    "vehicles_cream": ((0.93, 0.86, 0.70), 0.0, 0.35),
    "vehicles_tortilla": ((0.90, 0.64, 0.26), 0.0, 0.7),
}


# ---------------------------------------------------------------- shapes

def rounded(points, r=0.05, n=3):
    """A convex polygon with its corners rounded (r: one radius, or one a corner)."""
    pts, out = [Vector(p) for p in points], []
    for k, p in enumerate(pts):
        a, b = (pts[k - 1] - p), (pts[(k + 1) % len(pts)] - p)
        rk = r[k] if isinstance(r, (list, tuple)) else r
        if rk <= 0:
            out.append(tuple(p))
            continue
        half = a.angle(b) / 2
        cut = min(rk / math.tan(half), a.length * 0.49, b.length * 0.49)
        rk = cut * math.tan(half)
        mid = p + (a.normalized() + b.normalized()).normalized() * (rk / math.sin(half))
        s, e = p + a.normalized() * cut - mid, p + b.normalized() * cut - mid
        turn = math.atan2(s.x * e.y - s.y * e.x, s.dot(e))
        steps = n if rk > 0.07 else min(n, 2)
        for j in range(steps + 1):
            t = turn * j / steps
            out.append((mid.x + s.x * math.cos(t) - s.y * math.sin(t), mid.y + s.x * math.sin(t) + s.y * math.cos(t)))
    return out


def rect(a0, a1, b0, b1, r=0.05, n=3):
    return rounded([(a0, b0), (a1, b0), (a1, b1), (a0, b1)], r, n)


def circle(a, b, r, n=20):
    return [(a + r * math.cos((k + 0.5) * math.tau / n), b + r * math.sin((k + 0.5) * math.tau / n)) for k in range(n)]


def letters(words, c, size, m, font="plain", **more):
    """kit.letters, painted on flat, with only the corners that can be seen."""
    o = kit.letters(words, c, size, m, font, **{**more, "deep": 0.0})
    o.data.extrude, o.data.resolution_u = 0, 1 if size < 0.65 else 2
    return o


def add_mesh(name, verts, faces, m, smooth=True):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    for p in me.polygons:
        p.use_smooth = smooth
    o = bpy.data.objects.new(name, me)
    Ctx.collection.objects.link(o)
    if Ctx.part:
        o["part"] = Ctx.part
    me.materials.append(Ctx.material(m))
    return o


def lathe(c, profile, m, side=1, seg=20, sharp=()):
    """Turned around the X axis: profile is (x outwards, radius); side -1 turns it to the left. Rings named in
    `sharp` have an edge. A radius of 0 closes it."""
    verts, faces, rows = [], [], []
    for k, (x, r) in enumerate(profile):
        for _ in range(2 if k in sharp else 1):
            row = []
            for j in range(seg if r > 0 else 1):
                a = j * math.tau / seg
                row.append(len(verts))
                verts.append((c[0] + side * x, c[1] + r * math.cos(a), c[2] + r * math.sin(a)))
            rows.append((k, row))
    for (ka, a), (kb, b) in zip(rows, rows[1:]):
        if ka == kb:
            continue
        for j in range(seg):
            q = [a[j % len(a)], a[(j + 1) % len(a)], b[(j + 1) % len(b)], b[j % len(b)]]
            q = list(dict.fromkeys(q))
            faces.append(q if side < 0 else q[::-1])
    # outwards along +side, first row innermost: seen from outside
    return add_mesh("lathe", verts, faces, m)


def blob(c, s, m, r=0.35, seg=2, rot=None):
    """A soft box: seats, mirrors, helmets."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(s), verts=bm.verts)
    bmesh.ops.bevel(bm, geom=list(bm.edges), offset=min(s) * r, segments=seg, affect="EDGES", profile=0.5)
    me = bpy.data.meshes.new("blob")
    bm.to_mesh(me)
    bm.free()
    for p in me.polygons:
        p.use_smooth = True
    o = bpy.data.objects.new("blob", me)
    o.location = c
    if rot:
        o.rotation_euler = rot
    Ctx.collection.objects.link(o)
    if Ctx.part:
        o["part"] = Ctx.part
    me.materials.append(Ctx.material(m))
    return o


# ---------------------------------------------------------------- bodies

def spline(rows, sub):
    """Rows of numbers with `sub` steps from each to the next, on a smooth curve that does not overshoot."""
    out = []
    for i in range(len(rows) - 1):
        p0, p1, p2, p3 = rows[max(i - 1, 0)], rows[i], rows[i + 1], rows[min(i + 2, len(rows) - 1)]
        for k in range(sub):
            t, new = k / sub, []
            for a, b, c, d in zip(p0, p1, p2, p3):
                s0, s1, s2 = b - a, c - b, d - c
                m1 = 0 if s0 * s1 <= 0 else 2 * s0 * s1 / (s0 + s1)
                m2 = 0 if s1 * s2 <= 0 else 2 * s1 * s2 / (s1 + s2)
                if i == 0:
                    m1 = s1
                if i == len(rows) - 2:
                    m2 = s1
                h = (2 * t**3 - 3 * t**2 + 1, t**3 - 2 * t**2 + t, -2 * t**3 + 3 * t**2, t**3 - t**2)
                new.append(h[0] * b + h[1] * m1 + h[2] * c + h[3] * m2)
            out.append(new)
    out.append(list(rows[-1]))
    return out


def outline(row, nf, nc, ns, swell):
    """Half a plan of the body at one height, from the middle of the nose to the middle of the tail."""
    z, y0, y1, w, r0, r1, bow0, bow1 = row

    def end(r, bow):
        a0 = math.atan(2 * bow / (w - r))
        x0 = w - r + r * math.sin(a0)
        k = math.tan(a0) / (2 * x0)
        pts = [(x0 * j / nf, k * (x0 * j / nf) ** 2) for j in range(nf)]
        yc = k * x0 * x0 + r * math.cos(a0)
        for j in range(nc + 1):
            a = a0 + (math.pi / 2 - a0) * j / nc
            pts.append((w - r + r * math.sin(a), yc - r * math.cos(a)))
        return pts
    a = [(x, y0 + y) for (x, y) in end(r0, bow0)]
    b = [(x, y1 - y) for (x, y) in end(r1, bow1)][::-1]
    ya, yb = a[-1][1], b[0][1]
    side = [(w + swell * (1 - (2 * j / ns - 1) ** 2), ya + (yb - ya) * j / ns) for j in range(1, ns)]
    return [Vector((x, y, z)) for (x, y) in a + side + b]


def skin(rows, nf, nc, ns, swell, crown):
    """Vertices and faces of a body: outlines joined, and a roof over the last one."""
    verts, faces, rings = [], [], []
    for row in rows:
        half = outline(row, nf, nc, ns, swell)
        ring = half + [Vector((-p.x, p.y, p.z)) for p in half[-2:0:-1]]
        rings.append(range(len(verts), len(verts) + len(ring)))
        verts += ring
    n = len(rings[0])
    for a, b in zip(rings, rings[1:]):
        faces += [(a[j], a[(j + 1) % n], b[(j + 1) % n], b[j]) for j in range(n)]
    top, half = rings[-1], n // 2
    mid = [top[0]]
    for j in range(1, half):
        t = j / half
        verts.append(Vector((0, verts[top[j]].y, verts[top[j]].z + crown * min(1, 5 * t * (1 - t)))))
        mid.append(len(verts) - 1)
    mid.append(top[half])
    for j in range(half):
        for q in ((top[j], top[j + 1], mid[j + 1], mid[j]), (mid[j], mid[j + 1], top[(n - j - 1) % n], top[(n - j) % n])):
            q = tuple(dict.fromkeys(q))
            if len(q) > 2:
                faces.append(q)
    return verts, faces


class Shell:
    """A body from rows (z, nose y, tail y, half width, radius of the front corners, of the rear ones, bow of the nose, of the tail)."""

    def __init__(self, rows, *coats, nf=3, nc=4, ns=8, sub=1, swell=0.015, crown=0.03):
        self.names, self.coats, self.glass = list(coats), coats, []
        verts, faces = skin(spline(rows, 6 * sub), nf * 6, nc * 5, ns * 3, swell, crown)
        tris = [(f[0], f[k], f[k + 1]) for f in faces for k in range(1, len(f) - 1)]
        self.fine, self.tris = verts, tris
        self.normals = [Vector() for _ in verts]
        for t in tris:
            a, b, c = (verts[i] for i in t)
            n = (b - a).cross(c - a)
            for i in t:
                self.normals[i] += n
        for n in self.normals:
            n.normalize()
        self.tree = BVHTree.FromPolygons(verts, tris)
        self.bm = bm = bmesh.new()
        self.tag, self.whole = bm.faces.layers.int.new("tag"), bm.faces.layers.int.new("whole")
        self.ring = bm.faces.layers.int.new("ring")
        verts, faces = skin(spline(rows, sub), nf, nc, ns, swell, crown)
        vs = [bm.verts.new(v) for v in verts]
        for f in faces:
            bm.faces.new([vs[i] for i in f])
        bm.normal_update()

    # where the surface is
    def normal(self, p):
        at, _, i, _ = self.tree.find_nearest(p)
        a, b, c = (self.fine[k] for k in self.tris[i])
        na, nb, nc = (self.normals[k] for k in self.tris[i])
        v0, v1, v2 = b - a, c - a, at - a
        d00, d01, d11, d20, d21 = v0.dot(v0), v0.dot(v1), v1.dot(v1), v2.dot(v0), v2.dot(v1)
        den = d00 * d11 - d01 * d01 or 1e-12
        v, w = (d11 * d20 - d01 * d21) / den, (d00 * d21 - d01 * d20) / den
        return (na * (1 - v - w) + nb * v + nc * w).normalized()

    def x(self, y, z, side=1):
        hit = self.tree.ray_cast(Vector((4 * side, y, z)), Vector((-side, 0, 0)))[0]
        return hit.x if hit else 0.0

    def y(self, x, z, side=-1):
        hit = self.tree.ray_cast(Vector((x, 6 * side, z)), Vector((0, -side, 0)))[0]
        return hit.y if hit else 0.0

    def index(self, m):
        if m not in self.names:
            self.names.append(m)
        return self.names.index(m)

    # cutting
    def cut(self, poly, axis="X", side=1, inset=0.0, only=None):
        """The faces inside a convex polygon, seen from the side or the front: cut loose along its edges."""
        bm, tag = self.bm, self.tag
        i = 0 if axis == "X" else 1
        area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(poly, poly[1:] + poly[:1]))
        poly = poly if area > 0 else poly[::-1]
        j = 1 - i
        lo, hi = ([f(p[k] for p in poly) for k in (0, 1)] for f in (min, max))
        for k, f in enumerate(bm.faces):
            ok = f.normal[i] * side > 0.12 and f.calc_center_median()[i] * side > 0
            for c, a, b in ((j, lo[0], hi[0]), (2, lo[1], hi[1])):
                ok = ok and max(v.co[c] for v in f.verts) > a and min(v.co[c] for v in f.verts) < b
            f[self.whole] = k
            f[tag] = int(ok and (only is None or self.names[f.material_index] in only))
        for a, b in zip(poly, poly[1:] + poly[:1]):
            du, dv = b[0] - a[0], b[1] - a[1]
            long = math.hypot(du, dv)
            if long < 1e-5:
                continue
            nu, nv = -dv / long, du / long  # inwards
            u, v = a[0] + nu * inset, a[1] + nv * inset
            at, no = (Vector((0, u, v)), Vector((0, nu, nv))) if axis == "X" else (Vector((u, 0, v)), Vector((nu, 0, nv)))
            faces = [f for f in bm.faces if f[tag]]
            geom = faces + list({e for f in faces for e in f.edges}) + list({p for f in faces for p in f.verts})
            bmesh.ops.bisect_plane(bm, geom=geom, dist=2e-4, plane_co=at, plane_no=no)
            for f in bm.faces:
                if f[tag] and (f.calc_center_median() - at).dot(no) < 0:
                    f[tag] = 0
        # what was cut but lies outside is mended again
        seams = [e for e in bm.edges if len(e.link_faces) == 2 and e.link_faces[0][self.whole] == e.link_faces[1][self.whole]
                 and e.link_faces[0][tag] == e.link_faces[1][tag]]
        ends = {v for e in seams for v in e.verts}
        for e in seams:
            if e.is_valid and len(e.link_faces) == 2 and len(set(e.link_faces[0].edges) & set(e.link_faces[1].edges)) == 1:
                bmesh.utils.face_join(list(e.link_faces), True)
        loose = []
        for v in ends:
            if v.is_valid and len(v.link_edges) == 2:
                a, b = (e.other_vert(v).co - v.co for e in v.link_edges)
                if a.length > 0 and b.length > 0 and a.angle(b) > math.pi - 0.004:
                    loose.append(v)
        bmesh.ops.dissolve_verts(bm, verts=loose)
        return [f for f in bm.faces if f[tag]]

    def colour(self, faces, m):
        k = self.index(m)
        for f in faces:
            f.material_index = k
        return faces

    def patch(self, poly, m, axis="X", side=1, inset=0.0, only=None):
        return self.colour(self.cut(poly, axis, side, inset, only), m)

    def line(self, poly, axis="X", side=1, w=0.011, m="black"):
        """The gap round a door: a thin dark line."""
        for f in self.bm.faces:
            f[self.ring] = 0
        for f in self.cut(poly, axis, side, only=self.coats):
            f[self.ring] = 1
        for f in self.cut(poly, axis, side, w, only=self.coats):
            f[self.ring] = 0
        self.colour([f for f in self.bm.faces if f[self.ring]], m)

    def sink(self, faces, deep, wall="black"):
        """Push faces into the body (or out of it, if deep is negative), with walls round them."""
        inside = set(faces)
        colours = {f.material_index for f in faces}
        got = bmesh.ops.extrude_face_region(self.bm, geom=faces)["geom"]
        new = {f for f in got if isinstance(f, bmesh.types.BMFace)}
        verts = [v for v in got if isinstance(v, bmesh.types.BMVert)]
        for v in verts:
            v.co -= self.normal(v.co) * deep
        k = self.index(wall)
        for v in verts:
            for f in v.link_faces:
                if f not in new:
                    f.material_index = k
        gone = [f for f in inside if f.is_valid]
        if gone:
            bmesh.ops.delete(self.bm, geom=gone, context="FACES")
        self.bm.normal_update()
        return list(new), colours

    def opening(self, poly, axis="X", side=1, deep=0.03, rim="black", gasket=0.0, trim="black"):
        """A hole with a rim round it."""
        if gasket:
            self.patch(poly, trim, axis, side)
        return self._hole(self.cut(poly, axis, side, gasket), deep, rim)

    def _hole(self, faces, deep, rim, straight=None):
        edges = {}
        for f in faces:
            for e in f.edges:
                edges[e] = edges.get(e, 0) + 1
        border = [e for e, n in edges.items() if n == 1 and len(e.link_faces) == 2]
        taken = [[(v.co.copy()) for v in f.verts] for f in faces]
        bmesh.ops.delete(self.bm, geom=faces, context="FACES")
        border = [e for e in border if e.is_valid]
        got = bmesh.ops.extrude_edge_only(self.bm, edges=border)["geom"]
        k = self.index(rim)
        for g in got:
            if isinstance(g, bmesh.types.BMVert):
                g.co += straight if straight else -self.normal(g.co) * deep
            elif isinstance(g, bmesh.types.BMFace):
                g.material_index = k
        self.bm.normal_update()
        return taken

    def window(self, poly, axis="X", side=1, pane="glass", gasket=0.028, deep=0.014, trim="black"):
        """A pane set into the body, with a dark seal round it."""
        for face in self.opening(poly, axis, side, deep + 0.004, trim, gasket, trim):
            self.glass.append((pane, [p - self.normal(p) * deep for p in face], [self.normal(p) for p in face]))

    def arch(self, y, z, r, side, lip=0.045, out=0.012, m="black", deep=0.3, seg=20):
        """A wheel arch with a plastic lip, and the dark hollow the wheel stands in."""
        if lip:
            faces = self.cut(circle(y, z, r + lip, seg), "X", side)
            self.colour(faces, m)
            self.sink(faces, -out, m)
        x = self.x(y, z + r + 0.02, side)
        self._hole(self.cut(circle(y, z, r, seg), "X", side), 0, "black", Vector((-side * deep, 0, 0)))
        # the body's lower edge must not run across the wheel
        rest = [f for f in self.bm.faces if f.calc_center_median().x * side > 0
                and math.hypot(f.calc_center_median().y - y, f.calc_center_median().z - z) < r * 0.93
                and all(math.hypot(v.co.y - y, v.co.z - z) < r + lip * 1.2 for v in f.verts)]
        bmesh.ops.delete(self.bm, geom=rest, context="FACES")
        box((x - side * (deep - 0.03), y, (0.2 + z + r) / 2), (0.02, 2 * r, z + r - 0.2), "black", bevel=0)

    def words(self, words, u, v, size, m, axis="X", side=1, font="plain", wide=None, off=0.005):
        """Letters painted on the body: they follow its curves. (u, v) is their middle, in y and z or in x and z."""
        before = set(Ctx.collection.objects)
        turn = side * math.pi / 2 if axis == "X" else 0 if side < 0 else math.pi
        with kit.placed(0, 0, 0, turn):
            letters(words, (0, 0, 0), size, "black", font, wide=wide)
        bpy.context.view_layer.update()
        deps = bpy.context.evaluated_depsgraph_get()
        for o in [o for o in Ctx.collection.objects if o not in before]:
            me = bpy.data.meshes.new_from_object(o.evaluated_get(deps))
            verts = []
            for p in me.vertices:
                q = o.matrix_world @ p.co
                if axis == "X":
                    q.y, q.z = q.y + u, q.z + v
                    q.x = self.x(q.y, q.z, side) + side * off
                else:
                    q.x, q.z = q.x + u, q.z + v
                    q.y = self.y(q.x, q.z, side) + side * off
                verts.append(q)
            add_mesh("words", verts, [tuple(p.vertices) for p in me.polygons], m, smooth=False)
            bpy.data.objects.remove(o)

    def done(self):
        """Hand the body over, one mesh a colour; the paint and the panes bring their own normals."""
        bm = self.bm
        bmesh.ops.dissolve_degenerate(bm, edges=list(bm.edges), dist=0.0012)
        bmesh.ops.triangulate(bm, faces=list(bm.faces))
        for k, m in enumerate(self.names):
            faces = [f for f in bm.faces if f.material_index == k and f.calc_area() > 1e-8]
            if not faces:
                continue
            ids, verts = {}, []
            for f in faces:
                for v in f.verts:
                    if v not in ids:
                        ids[v] = len(verts)
                        verts.append(v.co.copy())
            o = add_mesh(m, verts, [tuple(ids[v] for v in f.verts) for f in faces], m)
            o.data.set_sharp_from_angle(angle=0.6)
            if m in self.coats:
                o["finished"] = True
                o.data.normals_split_custom_set([self.normal(verts[loop.vertex_index]) for loop in o.data.loops])
        for pane in {g[0] for g in self.glass}:
            verts, faces, normals = [], [], []
            for (m, face, ns) in self.glass:
                if m == pane:
                    faces.append(tuple(range(len(verts), len(verts) + len(face))))
                    verts += face
                    normals += ns
            o = add_mesh(pane, verts, faces, pane)
            o["finished"] = True
            o.data.normals_split_custom_set([normals[loop.vertex_index] for loop in o.data.loops])
        bm.free()


# ---------------------------------------------------------------- the parts of a vehicle

def wheel(x, y, r, side, w=0.2, rim="steel", kind="spokes", seg=20, n=5, share=0.66):
    """A wheel whose outer face is at x. kind: "spokes", "aero" (a flat cover with slots) or "steel" (an old truck's)."""
    c, q = (x, y, r), r * share
    lathe(c, [(-w + 0.01, r * 0.8), (-w + 0.04, r), (-0.045, r), (-0.012, r * 0.94), (0.0, r * 0.82), (-0.012, q)], "tyre", side, seg)
    lathe(c, [(-0.012, q), (0.004, q * 0.97), (-0.004, q * 0.9), (-0.06, q * 0.86)], rim, side, seg, sharp=(1,))
    if kind == "spokes":
        lathe(c, [(-0.06, q * 0.88), (-0.065, 0)], "black", side, seg)
        for k in range(n):
            a = k * math.tau / n + 0.3
            for d in (-0.13, 0.13):
                p, e = (a + d * 0.4), (a + d * 1.5)
                limb((x - side * 0.02, y + 0.12 * q * math.cos(p), r + 0.12 * q * math.sin(p)),
                     (x - side * 0.014, y + 0.9 * q * math.cos(e), r + 0.9 * q * math.sin(e)), 0.018, rim, seg=4, joint=False)
        lathe(c, [(-0.04, q * 0.24), (0.0, q * 0.22), (0.006, q * 0.12), (0.006, 0)], rim, side, 10, sharp=(1,))
    elif kind == "aero":
        lathe(c, [(-0.03, q * 0.9), (-0.004, q * 0.7), (0.006, 0)], rim, side, seg)
        for k in range(n):
            a = k * math.tau / n
            box((x, y + q * 0.62 * math.cos(a), r + q * 0.62 * math.sin(a)), (0.02, q * 0.42, 0.028), "black", bevel=0, rot=(a + 0.35, 0, 0))
    else:
        lathe(c, [(-0.06, q * 0.88), (0.0, q * 0.5), (0.0, q * 0.3), (0.03, q * 0.25), (0.034, 0)], rim, side, 12, sharp=(1, 2, 3))
        for k in range(8):
            a = k * math.tau / 8
            at = (x - side * 0.024, y + q * 0.72 * math.cos(a), r + q * 0.72 * math.sin(a))
            hole = [(at[0], at[1] + q * 0.1 * math.cos(b * math.tau / 6), at[2] + q * 0.1 * math.sin(b * math.tau / 6)) for b in range(6)]
            add_mesh("hole", hole, [tuple(range(6))[::side]], "black", smooth=False)


def mirror(x, y, z, side, m, h=0.22, w=0.17):
    """An outside mirror on a short arm; x is the body's side."""
    limb((x - side * 0.03, y, z - 0.03), (x + side * 0.12, y - 0.02, z), 0.02, "black", seg=6, joint=False)
    blob((x + side * (0.09 + w / 2), y - 0.02, z + 0.03), (w, 0.1, h), m, 0.38, 1)
    box((x + side * (0.09 + w / 2), y + 0.032, z + 0.03), (w - 0.04, 0.006, h - 0.05), "window", bevel=0)


def handle(shell, y, z, side, m="black", long=0.15):
    x = shell.x(y, z, side)
    box((x + side * 0.012, y, z), (0.03, long, 0.032), m, bevel=0)


def plate(shell, words, side, z=0.45, x=0.0):
    """A number plate on the nose (side -1) or the tail (1)."""
    y = shell.y(x, z, side) + side * 0.015
    box((x, y, z), (0.48, 0.02, 0.12), "white", bevel=0)
    with kit.placed(x, y + side * 0.014, z, 0 if side < 0 else math.pi):
        letters(words, (0, 0, 0), 0.095, "black", "narrow")


def seat(x, y, z, m="chair", turn=0.0, w=0.48):
    """A front seat; it faces -Y."""
    with kit.placed(x, y, z, turn):
        blob((0, 0, 0.0), (w, 0.48, 0.16), m, 0.35, 1)
        blob((0, 0.25, 0.32), (w, 0.14, 0.6), m, 0.35, 1, rot=(-0.18, 0, 0))
        blob((0, 0.33, 0.7), (0.26, 0.09, 0.17), m, 0.35, 1, rot=(-0.1, 0, 0))


def cab(x, y, z, w, m="black"):
    """A dashboard w wide with its front at y, a steering wheel at x and a screen. z is the dashboard's top."""
    blob((0, y + 0.2, z - 0.12), (w, 0.42, 0.24), m, 0.3, 1)
    torus((x, y + 0.47, z + 0.02), 0.18, 0.016, "black", axis="Y", seg=16, sides=5)
    limb((x, y + 0.3, z - 0.05), (x, y + 0.47, z + 0.02), 0.025, "black", seg=6, joint=False)
    box((x, y + 0.47, z + 0.02), (0.34, 0.015, 0.03), "black", bevel=0)
    box((x + 0.45, y + 0.38, z + 0.05), (0.26, 0.02, 0.16), "screen_cyan", bevel=0)


def taco(x, y, z, r=0.5, seg=16, cubes=9, fine=True):
    """A taco along Y, its fold on the ground at z."""
    fold = r * 0.17
    verts, faces = [], []

    def bent(a, b):  # a flat tortilla, folded round a pipe
        s = abs(b)
        t = min(s / fold, math.pi / 2 - 0.12)
        rest = max(0.0, s - fold * t)
        return (x + math.copysign(fold * math.sin(t) + rest * math.cos(t), b), y + a, z + fold * (1 - math.cos(t)) + rest * math.sin(t))
    # strips along the fold: close together where it bends
    cols = [-1, -0.75, -0.45, -0.2, -0.1, 0, 0.1, 0.2, 0.45, 0.75, 1] if fine else [-1, -0.55, -0.15, 0.15, 0.55, 1]
    for b in cols:
        half = math.sqrt(max(0.0, 1 - b * b))
        half = max(half, 0.3)
        for k in range(seg // 2 + 1):
            t = -math.cos(math.pi * k / (seg // 2))
            wave = 0.012 * r * math.sin(k * 2.1 + b * 3)
            verts.append(bent(half * t * r, b * r * 0.98 + wave))
    n = seg // 2 + 1
    for i in range(len(cols) - 1):
        for k in range(n - 1):
            faces.append((i * n + k, i * n + k + 1, (i + 1) * n + k + 1, (i + 1) * n + k))
    add_mesh("taco", verts, faces, "vehicles_tortilla", smooth=fine or r < 0.2)
    for k in range(cubes):
        t = (k + 0.5) / cubes * 2 - 1
        h = r * 0.95 * math.sqrt(1 - t * t * 0.8)
        dx = r * 0.07 * (1 if k % 2 else -1)
        sphere((x + dx, y + t * r * 0.86, z + h * 0.88), r * 0.17, "foliage" if k % 3 else "leather", scale=(0.9, 1.2, 0.8), seg=6)
        box((x - dx, y + t * r * 0.8, z + h + r * 0.06), (r * 0.13,) * 3, "tape_red" if k % 2 else "sticky", bevel=0, rot=(k, k * 1.7, k * 0.6))


# ---------------------------------------------------------------- the robotaxi

def robotaxi():
    """Four seats that face each other, and nobody to talk to. It has no front, so it is never wrong about it."""
    paint = "vehicles_pearl"
    rows = [  # z, nose, tail, half width, corner radii, bows
        (0.23, -1.67, 1.67, 0.79, 0.42, 0.42, 0.05, 0.05), (0.29, -1.745, 1.745, 0.835, 0.46, 0.46, 0.06, 0.06),
        (0.45, -1.81, 1.81, 0.868, 0.48, 0.48, 0.07, 0.07), (0.70, -1.835, 1.835, 0.88, 0.48, 0.48, 0.07, 0.07),
        (0.92, -1.81, 1.81, 0.876, 0.48, 0.48, 0.07, 0.07), (1.15, -1.74, 1.74, 0.855, 0.48, 0.48, 0.07, 0.07),
        (1.40, -1.63, 1.63, 0.82, 0.48, 0.48, 0.07, 0.07), (1.60, -1.50, 1.50, 0.775, 0.46, 0.46, 0.07, 0.07),
        (1.73, -1.37, 1.37, 0.71, 0.44, 0.44, 0.07, 0.07), (1.80, -1.22, 1.22, 0.62, 0.40, 0.40, 0.07, 0.07),
        (1.835, -1.0, 1.0, 0.46, 0.32, 0.32, 0.07, 0.07)]
    s = Shell(rows, paint, nf=2, nc=5, ns=4, swell=0.012, crown=0.02)
    for side in (-1, 1):
        # a dark sill, then doors and glass
        s.patch([(-3, 0.1), (3, 0.1), (3, 0.34), (-3, 0.34)], "black", "X", side)
        for e in (-1, 1):
            s.line(rounded([(0, 0.38), (e * 0.80, 0.38), (e * 0.80, 1.62), (0, 1.62)], [0.0, 0.05, 0.12, 0.0], 2), "X", side)
            s.window(rounded([(e * 0.045, 0.98), (e * 0.75, 0.98), (e * 0.75, 1.53), (e * 0.045, 1.53)], [0.05, 0.05, 0.12, 0.05], 3), "X", side, gasket=0.03)
            s.window(rounded([(e * 0.87, 1.0), (e * 1.36, 1.0), (e * 1.24, 1.5), (e * 0.87, 1.5)], [0.05, 0.08, 0.14, 0.05], 2), "X", side, gasket=0.03)
            s.arch(e * 1.2, 0.31, 0.365, side, lip=0.04, seg=18)
            wheel(side * 0.862, e * 1.2, 0.315, side, 0.2, "paint_silver", "aero", seg=16, n=5)
        s.words("NO DRIVER.", -side * 0.405, 0.79, 0.135, "black", "X", side, wide=0.68)
        s.words("NO REFUNDS.", side * 0.405, 0.79, 0.135, "black", "X", side, wide=0.68)
        for e in (-1, 1):
            handle(s, e * 0.09, 0.93, side, "steel", 0.05)
            box((s.x(e * 0.4, 1.625, side) + side * 0.004, e * 0.42, 1.628), (0.02, 0.8, 0.018), "black", bevel=0)
    for e in (-1, 1):  # nose and tail are the same, but for the colour of their lights
        s.window(rounded([(-0.70, 1.03), (0.70, 1.03), (0.60, 1.56), (-0.60, 1.56)], [0.1, 0.1, 0.16, 0.16], 3), "Y", e, gasket=0.035)
        face = s.patch(rect(-0.72, 0.72, 0.62, 0.94, 0.15, 3), "black", "Y", e)
        s.sink(face, 0.012, "black")
        s.patch(rect(-0.68, -0.44, 0.80, 0.86, 0.028, 2), "glow_white" if e < 0 else "glow_red", "Y", e)
        s.patch(rect(0.44, 0.68, 0.80, 0.86, 0.028, 2), "glow_white" if e < 0 else "glow_red", "Y", e)
        s.words("HI, HUMAN" if e < 0 else "BYE, HUMAN", 0, 0.78, 0.12, "glow_cyan", "Y", e, "tech", wide=0.76, off=0.0)
        s.patch(rect(-0.55, 0.55, 0.36, 0.44, 0.03, 2), "black", "Y", e)
        plate(s, "BETA" if e < 0 else "0 HANDS", e, 0.52)
        # an eye on each corner
        for side in (-1, 1):
            x, z = side * 0.6, 1.66
            y = s.y(x, z, e)
            sphere((x, y, z), 0.085, "black", scale=(1.1, 1.3, 0.8), seg=7)
            cyl((x + side * 0.02, y + e * 0.1, z), 0.036, 0.03, "window", axis="Y", seg=8, bevel=0)
    s.done()
    # inside: a floor, two benches, a table nobody asked for, and light
    box((0, 0, 0.36), (1.5, 2.7, 0.08), "rubber", bevel=0)
    box((0, 0, 0.24), (1.3, 3.1, 0.14), "black", bevel=0)
    for e in (-1, 1):
        blob((0, e * 1.02, 0.56), (1.3, 0.5, 0.36), "vehicles_turquoise", 0.25, 1)
        for side in (-1, 1):
            blob((side * 0.32, e * 1.27, 0.96), (0.56, 0.16, 0.66), "vehicles_turquoise", 0.35, 1, rot=(-e * 0.2, 0, 0))
        box((0, e * 0.62, 1.765), (0.9, 0.06, 0.02), "glow_cool", bevel=0)
    cyl((0, 0, 0.7), 0.03, 0.62, "steel", seg=8, bevel=0)
    blob((0, 0, 1.06), (0.3, 0.09, 0.24), "black", 0.3)
    for e in (-1, 1):
        box((0, e * 0.049, 1.06), (0.24, 0.006, 0.18), "screen_cyan", bevel=0)
    # what it sees with
    lathe_up((0, 0, 1.84), [(0.34, 0.0), (0.33, 0.035), (0.2, 0.06), (0.17, 0.09)], "black", 16)
    with part("move_turn_lidar", (0, 0, 1.95)):
        lathe_up((0, 0, 1.93), [(0.15, 0.0), (0.155, 0.02), (0.155, 0.05)], paint, 14)
        lathe_up((0, 0, 1.93), [(0.148, 0.05), (0.148, 0.15)], "window", 14)
        lathe_up((0, 0, 1.93), [(0.155, 0.15), (0.15, 0.19), (0.12, 0.235), (0.07, 0.262), (0, 0.27)], paint, 14)
        for a in (0, math.pi):
            box((0.15 * math.sin(a), -0.15 * math.cos(a), 2.03), (0.09, 0.02, 0.1), paint if a else "glow_cyan", bevel=0)
    kit.solid(-0.9, 0.9, -1.82, 1.82, 1.8)


def lathe_up(c, profile, m, seg=16):
    """Turned around the vertical: profile is (radius, height)."""
    verts, faces, rows = [], [], []
    for (r, z) in profile:
        n = seg if r > 0 else 1
        rows.append(list(range(len(verts), len(verts) + n)))
        verts += [(c[0] + r * math.cos(j * math.tau / seg), c[1] + r * math.sin(j * math.tau / seg), c[2] + z) for j in range(n)]
    for a, b in zip(rows, rows[1:]):
        for j in range(seg):
            q = [a[j % len(a)], a[(j + 1) % len(a)], b[(j + 1) % len(b)], b[j % len(b)]]
            faces.append(tuple(dict.fromkeys(q)))
    return add_mesh("lathe", verts, faces, m)


# ---------------------------------------------------------------- the van

def van(paint="vehicles_orange", name="SHIPPED*", small="*eventually"):
    """An electric delivery van."""
    b = (0.36, 0.14, 0.13, 0.02)
    rows = [
        (0.28, -2.46, 2.54, 0.93, 0.32, 0.12, 0.10, 0.02), (0.37, -2.55, 2.58, 0.965, 0.34, 0.14, 0.12, 0.02),
        (0.60, -2.60, 2.60, 0.985, *b), (0.86, -2.59, 2.60, 0.99, *b), (1.03, -2.52, 2.60, 0.99, *b), (1.14, -2.37, 2.60, 0.985, *b),
        (1.23, -2.13, 2.60, 0.98, *b), (1.55, -1.91, 2.60, 0.972, *b), (1.90, -1.66, 2.60, 0.958, *b), (2.13, -1.46, 2.595, 0.94, *b),
        (2.27, -1.26, 2.57, 0.90, 0.34, 0.14, 0.13, 0.02), (2.35, -1.02, 2.50, 0.83, 0.30, 0.12, 0.12, 0.02),
        (2.385, -0.76, 2.38, 0.72, 0.26, 0.10, 0.10, 0.02)]
    s = Shell(rows, paint, nf=2, nc=4, ns=6, swell=0.01, crown=0.025)
    for side in (-1, 1):
        s.patch([(-3, 0.1), (3, 0.1), (3, 0.45), (-3, 0.45)], "black", "X", side)
        s.line(rounded([(-1.27, 0.5), (-0.36, 0.5), (-0.36, 2.08), (-1.27, 2.08)], [0.05, 0.05, 0.08, 0.16], 2), "X", side)
        s.line(rect(-0.26, 0.98, 0.5, 2.14, 0.06, 2), "X", side)
        s.window(rounded([(-1.20, 1.24), (-0.44, 1.24), (-0.44, 1.98), (-1.20, 1.98)], [0.05, 0.05, 0.07, 0.1], 2), "X", side)
        s.window(rounded([(-1.80, 1.27), (-1.34, 1.24), (-1.34, 1.96), (-1.44, 1.93)], [0.04, 0.04, 0.05, 0.08], 2), "X", side, gasket=0.025)
        for y in (-1.76, 1.55):
            s.arch(y, 0.35, 0.42, side, lip=0.05, seg=18)
            wheel(side * 0.965, y, 0.35, side, 0.22, "steel", "spokes", seg=16)
        s.words(name, 1.08, 1.60, 0.62, "paper", "X", side, "plain", wide=2.45)
        s.words(small, 1.86, 1.12, 0.14, "paper", "X", side, "plain")
        s.patch([(1.12, 1.27), (2.36, 1.27), (2.36, 1.30), (1.12, 1.30)], "black", "X", side)
        handle(s, -0.47, 1.12, side)
        handle(s, -0.13, 1.12, side)
        mirror(s.x(-1.36, 1.3, side), -1.36, 1.32, side, "black", 0.3)
        # tail lamps, tall and thin
        s.patch(rounded([(2.50, 1.25), (2.57, 1.25), (2.57, 1.95), (2.50, 1.95)], 0.02, 1), "black", "X", side)
    s.window(rounded([(-0.84, 1.27), (0.84, 1.27), (0.76, 2.05), (-0.76, 2.05)], [0.08, 0.08, 0.14, 0.14], 3), "Y", -1, gasket=0.035)
    # the face: a dark band with lamps at its ends, an air intake, a plate
    band = s.patch(rect(-0.86, 0.86, 0.78, 0.98, 0.09, 3), "black", "Y", -1)
    s.sink(band, 0.012)
    for x in (-0.68, 0.68):
        s.patch(rect(x - 0.13, x + 0.13, 0.85, 0.91, 0.028, 2), "glow_white", "Y", -1)
    s.sink(s.patch(rect(-0.6, 0.6, 0.47, 0.62, 0.05, 2), "black", "Y", -1), 0.02)
    s.patch(rect(-0.5, 0.5, 0.535, 0.55, 0, 1), "steel", "Y", -1)
    for e in (-1, 1):
        s.patch([(-1, 0.1), (1, 0.1), (1, 0.45), (-1, 0.45)], "black", "Y", e)
    s.line(rounded([(-0.8, 1.04), (0.8, 1.04), (0.78, 1.21), (-0.78, 1.21)], 0.03, 1), "Y", -1)
    plate(s, "SOON", -1, 0.70)
    # the back: two doors, hinges, handles, lamps
    for e in (-1, 1):
        s.line(rounded([(0, 0.5), (e * 0.80, 0.5), (e * 0.80, 2.14), (0, 2.14)], [0, 0.04, 0.08, 0], 2), "Y", 1, w=0.008)
        s.patch(rect(e * 0.88 - 0.045, e * 0.88 + 0.045, 1.2, 1.95, 0.03, 2), "tape_red", "Y", 1)
        for z in (0.75, 1.3, 1.9):
            box((e * 0.815, 2.6, z), (0.05, 0.04, 0.1), "black", bevel=0)
    s.words("OUT FOR", 0.41, 1.45, 0.17, "paper", "Y", 1, wide=0.66)
    s.words("AGES", -0.41, 1.45, 0.17, "paper", "Y", 1, wide=0.66)
    box((0.12, 2.61, 1.12), (0.05, 0.04, 0.2), "black", bevel=0)
    blob((0, 2.60, 0.44), (1.8, 0.14, 0.14), "black", 0.3, 1)
    plate(s, "V1.0", 1, 0.62)
    s.done()
    box((0, 0, 0.32), (1.5, 4.5, 0.12), "black", bevel=0)
    box((0, -1.3, 0.62), (1.85, 1.9, 0.06), "rubber", bevel=0)
    box((0, -0.30, 1.35), (1.84, 0.04, 1.5), "rubber", bevel=0)
    cab(-0.45, -1.92, 1.25, 1.42)
    seat(-0.45, -0.85, 0.92)
    seat(0.45, -0.85, 0.92)
    box((0.45, -0.88, 1.13), (0.36, 0.3, 0.26), "cardboard", bevel=0)
    box((0.45, -0.88, 1.262), (0.36, 0.06, 0.004), "tape_red", bevel=0)
    kit.solid(-1.0, 1.0, -2.58, 2.6, 2.3)
    for side in (-1, 1):
        kit.solid(side * 0.98, side * 1.27, -1.45, -1.28, 1.55, 1.15)


# ---------------------------------------------------------------- the cargo bike

def bike_wheel(y, r):
    torus((0, y, r), r - 0.022, 0.022, "tyre", axis="X", seg=22, sides=5)
    torus((0, y, r), r - 0.052, 0.013, "steel", axis="X", seg=22, sides=4)
    cyl((0, y, r), 0.03, 0.09, "steel", axis="X", seg=8, bevel=0)
    for k in range(14):
        a = k * math.tau / 14
        limb((0.035 * (1 if k % 2 else -1), y, r), (0, y + (r - 0.055) * math.cos(a), r + (r - 0.055) * math.sin(a)), 0.0022, "steel", seg=3, joint=False)


def mudguard(y, r, a0, a1, m, n=8, w=0.06):
    verts = []
    for k in range(n + 1):
        a = math.radians(a0 + (a1 - a0) * k / n)
        for x, d in ((-w / 2, -0.012), (0, 0), (w / 2, -0.012)):
            verts.append((x, y + (r + 0.03 + d) * math.cos(a), r + (r + 0.03 + d) * math.sin(a)))
    add_mesh("guard", verts, [(3 * k + i, 3 * k + i + 1, 3 * k + i + 4, 3 * k + i + 3) for k in range(n) for i in (0, 1)], m)


def cargo_bike(paint="paint_red"):
    """A long bike with a box before its rider."""
    ry, rr, fy, fr = 0.82, 0.335, -1.02, 0.25
    bike_wheel(ry, rr)
    bike_wheel(fy, fr)
    mudguard(ry, rr, -15, 165, paint)
    mudguard(fy, fr, 15, 170, paint)

    def tube(a, b, r=0.02, m=paint, seg=7):
        limb(a, b, r, m, seg=seg, joint=False)
    crank, seat_top = (0, 0.36, 0.29), (0, 0.545, 0.80)
    head, column = (0, -0.86, 0.70), (0, 0.13, 0.93)
    tube(crank, seat_top, 0.019)
    tube(crank, (0, 0.10, 0.36), 0.024)
    tube((0, 0.10, 0.30), column, 0.024)
    tube((0, 0.115, 0.62), (0, 0.50, 0.68), 0.021)
    for x in (-1, 1):
        tube((x * 0.05, 0.10, 0.27), (x * 0.20, -0.02, 0.25), 0.018)
        tube((x * 0.20, -0.02, 0.25), (x * 0.20, -0.70, 0.25), 0.018)
        tube((x * 0.20, -0.70, 0.25), (0, -0.84, 0.60), 0.018)
        tube((x * 0.055, ry, rr), (x * 0.03, crank[1], crank[2]), 0.011)
        tube((x * 0.055, ry, rr), (x * 0.02, 0.53, 0.74), 0.010)
        # the fork
        tube((x * 0.05, fy, fr), (x * 0.05, -0.93, 0.53), 0.013)
        # it stands on its own two feet
        tube((x * 0.17, -0.10, 0.25), (x * 0.25, 0.02, 0.015), 0.012, "steel", 6)
        box((x * 0.25, 0.02, 0.012), (0.05, 0.07, 0.022), "rubber", bevel=0)
        # handlebars
        tube((0, 0.13, 1.08), (x * 0.22, 0.12, 1.12), 0.012, "steel", 6)
        tube((x * 0.22, 0.12, 1.12), (x * 0.31, 0.27, 1.09), 0.012, "steel", 6)
        tube((x * 0.285, 0.23, 1.10), (x * 0.325, 0.30, 1.085), 0.018, "leather", 7)
        tube((x * 0.24, 0.10, 1.105), (x * 0.31, 0.21, 1.075), 0.005, "steel", 4)
        # pedals
        a = 0.6 if x > 0 else 0.6 + math.pi
        e = (x * 0.085, crank[1] + 0.17 * math.cos(a), crank[2] + 0.17 * math.sin(a))
        tube((x * 0.075, crank[1], crank[2]), e, 0.009, "steel", 5)
        box((x * 0.14, e[1], e[2]), (0.10, 0.08, 0.022), "rubber", bevel=0)
        # carrier over the back wheel
        tube((x * 0.07, 0.62, 0.76), (x * 0.07, 1.12, 0.76), 0.007, "steel", 5)
        tube((x * 0.055, ry, rr), (x * 0.07, 1.0, 0.76), 0.006, "steel", 5)
    tube((-0.05, -0.93, 0.53), (0.05, -0.93, 0.53), 0.016)
    tube((0, -0.93, 0.53), (0, -0.84, 0.76), 0.022)
    for y in (0.7, 0.9, 1.1):
        tube((-0.07, y, 0.76), (0.07, y, 0.76), 0.006, "steel", 4)
    tube((0, 0.14, 0.90), (0, 0.13, 1.09), 0.014, "steel")
    tube((0.03, 0.10, 0.30), (0.03, -0.92, 0.50), 0.007, "steel", 5)
    tube((0, 0.54, 0.78), (0, 0.565, 0.89), 0.013, "steel")
    # chain wheel, chain, saddle
    cyl((0.06, crank[1], crank[2]), 0.09, 0.006, "steel", axis="X", seg=16, bevel=0)
    cyl((0.06, ry, rr), 0.045, 0.012, "steel", axis="X", seg=10, bevel=0)
    for d in (0.088, -0.088):
        tube((0.06, crank[1], crank[2] + d), (0.06, ry, rr + d * 0.5), 0.004, "black", 4)
    blob((0, 0.62, 0.925), (0.17, 0.16, 0.06), "leather", 0.45)
    blob((0, 0.51, 0.93), (0.055, 0.17, 0.045), "leather", 0.45)
    # the box: boards, corner irons, parcels under half a tarpaulin
    y0, y1, z0, z1, w = -0.76, 0.02, 0.29, 0.76, 0.30
    box((0, (y0 + y1) / 2, z0), (2 * w, y1 - y0, 0.025), "wood", bevel=0)
    for k in range(3):
        z = z0 + 0.085 + k * 0.157
        for x in (-1, 1):
            box((x * w, (y0 + y1) / 2, z), (0.02, y1 - y0, 0.15), "wood", bevel=0.004)
        for y in (y0, y1):
            box((0, y, z), (2 * w - 0.02, 0.02, 0.15), "wood", bevel=0.004)
    for x in (-1, 1):
        for y in (y0, y1):
            box((x * (w + 0.002), y, (z0 + z1) / 2), (0.034, 0.034, z1 - z0 + 0.03), "black", bevel=0)
        turn = x * math.pi / 2
        with kit.placed(x * (w + 0.016), (y0 + y1) / 2, 0.52, turn):
            box((0, 0.002, 0), (0.68, 0.008, 0.3), "vehicles_cream", bevel=0)
            letters("BY HAND", (0, -0.007, 0.0), 0.2, "black", "plain", wide=0.62)
    for (x, y, z, a, b, c, t) in ((-0.12, -0.22, 0.56, 0.3, 0.32, 0.5, 0.05), (0.15, -0.17, 0.52, 0.22, 0.26, 0.42, -0.1), (0.13, -0.17, 0.80, 0.2, 0.22, 0.13, 0.4)):
        box((x, y, z), (a, b, c), "cardboard", bevel=0, rot=(0, 0, t))
        box((x, y, z + c / 2 + 0.002), (a, 0.05, 0.004), "sticky", bevel=0, rot=(0, 0, t))
    blob((0, -0.56, 0.77), (0.62, 0.42, 0.09), "tarp", 0.4)
    cyl((0.10, -0.36, 0.868), 0.05, 0.62, "paper", axis="X", seg=10, bevel=0)  # somebody's plans, in a roll
    # lamps, a bell, a helmet on the bars
    cyl((0, -0.90, 0.80), 0.045, 0.05, "black", axis="Y", seg=10, bevel=0)
    cyl((0, -0.929, 0.80), 0.036, 0.01, "glow_white", axis="Y", seg=10, bevel=0)
    box((0, 1.13, 0.74), (0.08, 0.02, 0.04), "glow_red", bevel=0)
    sphere((-0.14, 0.125, 1.14), 0.026, "brass", seg=8)
    with kit.placed(-0.05, -0.59, 0.812, 0.5):
        lathe_up((0, 0, 0), [(0.118, 0.0), (0.124, 0.02), (0.115, 0.075), (0.08, 0.12), (0, 0.137)], "vehicles_turquoise", 12)
        for x in (-0.05, 0, 0.05):
            box((x, 0, 0.118 - abs(x) * 0.25), (0.018, 0.12, 0.024), "black", bevel=0)
    kit.solid(-0.14, 0.14, -1.27, -0.8, 0.85)
    kit.solid(-0.32, 0.32, -0.8, 0.05, 0.85)
    kit.solid(-0.33, 0.33, 0.05, 0.35, 1.1)
    kit.solid(-0.12, 0.12, 0.35, 1.16, 0.9)


# ---------------------------------------------------------------- the taco truck

def taco_truck(robots=False):
    """A step van with a kitchen in it; what is sold at the hatch depends on who works there."""
    upper, lower = ("vehicles_pearl", "case_purple") if robots else ("vehicles_cream", "vehicles_turquoise")
    b = (0.26, 0.12, 0.07, 0.02)
    rows = [
        (0.44, -2.66, 2.70, 1.02, 0.24, 0.10, 0.06, 0.02), (0.54, -2.72, 2.74, 1.045, *b), (0.95, -2.75, 2.75, 1.05, *b),
        (1.22, -2.735, 2.75, 1.05, *b), (1.34, -2.66, 2.75, 1.05, *b), (1.42, -2.48, 2.75, 1.05, *b), (1.52, -2.41, 2.75, 1.05, *b),
        (2.32, -2.22, 2.75, 1.05, *b), (2.52, -2.15, 2.75, 1.045, *b), (2.70, -2.05, 2.73, 1.02, *b), (2.82, -1.90, 2.64, 0.93, 0.24, 0.1, 0.07, 0.02),
        (2.875, -1.66, 2.45, 0.76, 0.2, 0.08, 0.06, 0.02)]
    s = Shell(rows, upper, lower, nf=2, nc=4, ns=6, swell=0.008, crown=0.035)
    hatch = (-0.95, 1.65, 1.16, 2.32)
    for side in (-1, 1):
        s.patch([(-3, 0.1), (3, 0.1), (3, 1.08), (-3, 1.08)], lower, "X", side)
    for e in (-1, 1):
        s.patch([(-2, 0.1), (2, 0.1), (2, 1.08), (-2, 1.08)], lower, "Y", e)
    for side in (-1, 1):
        s.patch([(-3, 1.075), (3, 1.075), (3, 1.10), (-3, 1.10)], "steel", "X", side)
        s.window(rounded([(-2.10, 1.50), (-1.34, 1.50), (-1.34, 2.22), (-1.97, 2.22)], [0.05, 0.05, 0.08, 0.08], 2), "X", side)
        for y in (-1.88, 1.68):
            s.arch(y, 0.38, 0.46, side, lip=0.04, m="steel" if not robots else "black", seg=18)
            wheel(side * 1.03, y, 0.38, side, 0.22, "white" if not robots else "black", "steel", seg=16)
        mirror(s.x(-2.12, 1.75, side), -2.10, 1.75, side, "black", 0.32)
    s.opening(rect(*hatch, 0.05, 2), "X", 1, deep=0.05, rim="steel", gasket=0.035, trim="steel")
    s.line(rounded([(-1.22, 0.6), (-0.62, 0.6), (-0.62, 2.4), (-1.22, 2.4)], 0.05, 2), "X", -1)
    handle(s, -0.72, 1.35, -1, "steel")
    # the face of an old van: two panes, round lamps, a grille
    for e in (-1, 1):
        s.window(rounded([(e * 0.03, 1.56), (e * 0.90, 1.56), (e * 0.88, 2.28), (e * 0.03, 2.28)], [0.04, 0.08, 0.12, 0.04], 2), "Y", -1)
        x, z = e * 0.72, 0.98
        y = s.y(x, z)
        lathe_front((x, y + 0.02, z), [(0.125, 0.0), (0.125, 0.035), (0.10, 0.05), (0.092, 0.03)], "steel")
        lathe_front((x, y + 0.02, z), [(0.095, 0.03), (0.06, 0.045), (0, 0.05)], "glow_white", 12)
        cyl((x, y - 0.005, z - 0.21), 0.05, 0.04, "glow_amber", axis="Y", seg=10, bevel=0)
    s.sink(s.patch(rect(-0.46, 0.46, 0.76, 1.14, 0.08, 2), "black", "Y", -1), 0.03)
    for k in range(5):
        z = 0.82 + 0.065 * k
        box((0, s.y(0, z) + 0.01, z), (0.86, 0.03, 0.022), "steel", bevel=0)
    blob((0, -2.80, 0.52), (2.06, 0.16, 0.17), "steel", 0.3, 1)
    box((0, -2.888, 0.53), (0.46, 0.02, 0.11), "white", bevel=0)
    letters("404 TACO" if robots else "SALSA 1", (0, -2.901, 0.53), 0.09, "black", "narrow")
    for e in (-1, 1):  # a windscreen wiper each
        limb((e * 0.25, s.y(e * 0.25, 1.56) - 0.012, 1.55), (e * 0.62, s.y(e * 0.62, 1.72) - 0.014, 1.72), 0.008, "black", seg=4, joint=False)
    # the back: a door, lamps, a step, gas bottles
    s.line(rect(-0.42, 0.42, 0.62, 2.35, 0.05, 2), "Y", 1)
    s.window(rect(-0.28, 0.28, 1.55, 2.1, 0.05, 2), "Y", 1)
    for e in (-1, 1):
        for k, m in enumerate(("glow_red", "glow_amber")):
            cyl((e * 0.88, 2.75, 1.22 + k * 0.17), 0.06, 0.05, m, axis="Y", seg=10, bevel=0)
    box((0, 2.86, 0.48), (1.9, 0.3, 0.05), "steel", bevel=0)
    for x in (-0.78, -0.50):
        lathe_up((x, 2.89, 0.505), [(0.12, 0), (0.125, 0.04), (0.125, 0.42), (0.10, 0.49), (0.04, 0.52), (0.04, 0.58), (0, 0.58)], "white" if not robots else "black", 10)
    # words: what it is called on the side away from the hatch, a motto under the hatch
    if robots:
        s.words("TACO-AS-\nA-SERVICE", 0.95, 1.78, 0.52, "case_purple", "X", -1, "tech", wide=3.0)
        s.words("FORMERLY LOVED", 0.1, 0.80, 0.2, "white", "X", -1, wide=2.2)
        s.words("NOW 40% FEWER INGREDIENTS", 0.0, 0.82, 0.17, "white", "X", 1, wide=2.3)
    else:
        s.words("GRADIENT DESCENT", 0.95, 2.10, 0.40, "tape_red", "X", -1, "plain", wide=2.95)
        s.words("Tacos", 0.95, 1.56, 0.80, "tape_red", "X", -1, "script")
        s.words("ALWAYS DOWNHILL", 0.0, 0.82, 0.19, "vehicles_cream", "X", 1, wide=2.3)
    s.done()
    box((0, 0, 0.50), (1.6, 4.9, 0.14), "black", bevel=0)
    # the cab
    cab(-0.45, -2.30, 1.53, 1.5)
    seat(-0.45, -1.42, 1.12)
    # the kitchen's room
    m = 0.76  # its middle in y
    light = "glow_cool" if robots else "glow_lamp"
    box((0, m, 0.58), (1.98, 3.7, 0.04), "rubber", bevel=0)
    box((0, m, 2.66), (1.86, 3.6, 0.03), "white", bevel=0)
    box((0, -1.06, 1.62), (1.98, 0.04, 2.05), "steel", bevel=0)
    box((-0.985, 0.8, 1.6), (0.03, 3.78, 2.0), "steel", bevel=0)
    box((0.2, 0.35, 2.63), (0.12, 2.2, 0.03), light, bevel=0)
    box((0.80, 0.35, 0.86), (0.38, 2.66, 0.52), "steel", bevel=0)
    # the shelf outside
    box((1.22, 0.35, 1.12), (0.34, 2.66, 0.035), "steel", bevel=0.008)
    for y in (-0.7, 0.35, 1.4):
        limb((1.055, y, 0.90), (1.34, y, 1.10), 0.012, "steel", seg=5, joint=False)
    vent(0, 2.3, 2.84)
    box((0, 2.66, 1.05), (1.9, 0.03, 0.95), "steel", bevel=0)
    if robots:
        machine()
    else:
        kitchen()
    if robots:
        only(chair="black", rubber="black", dark="black", glow_amber="glow_red", glow_green="glow_neon", glow_cyan="glow_neon",
             glow_white="glow_cool", screen_cyan="screen_purple", leather="tape_red", white="vehicles_pearl")
    else:
        only(chair="black", rubber="black", dark="black", brass="vehicles_tortilla", paper="white", glow_white="glow_lamp",
             glow_amber="sticky", screen_cyan="window")
    kit.solid(-1.06, 1.06, -2.88, 3.0, 2.85)
    kit.solid(1.05, 1.39, -0.98, 1.68, 1.15)
    kit.solid(1.05, 1.35, -2.2, -2.02, 1.95, 1.55)
    kit.solid(-1.35, -1.05, -2.2, -2.02, 1.95, 1.55)


def only(**swaps):
    """Every material is one more thing to draw: what is hardly seen makes do with what is there."""
    for o in Ctx.collection.objects:
        name = o.data.materials[0].name
        if name in swaps:
            o.data.materials[0] = Ctx.material(swaps[name])


def lathe_front(c, profile, m, seg=12):
    """Turned around Y, towards the nose: profile is (radius, how far forward)."""
    verts, faces, rows = [], [], []
    for (r, d) in profile:
        n = seg if r > 0 else 1
        rows.append(list(range(len(verts), len(verts) + n)))
        verts += [(c[0] + r * math.cos(j * math.tau / seg), c[1] - d, c[2] + r * math.sin(j * math.tau / seg)) for j in range(n)]
    for a, b in zip(rows, rows[1:]):
        for j in range(seg):
            q = [a[j % len(a)], a[(j + 1) % len(a)], b[(j + 1) % len(b)], b[j % len(b)]]
            faces.append(tuple(dict.fromkeys(q)))
    return add_mesh("lathe", verts, faces, m)


def vent(x, y, z):
    """The turning cowl that lets the smoke out."""
    cyl((x, y, z + 0.06), 0.15, 0.2, "steel", seg=12, bevel=0)
    with part("move_turn_vent", (x, y, z + 0.3)):
        n = 12
        verts, faces = [], []
        for k in range(n):
            a = k * math.tau / n
            for (r, h, d) in ((0.13, 0.17, 0), (0.20, 0.27, 0.12), (0.19, 0.37, 0.24), (0.06, 0.45, 0.34)):
                for t in (0, 0.42):
                    q = a + d + t
                    rr = r * (1 if t else 0.86)
                    verts.append((x + rr * math.cos(q), y + rr * math.sin(q), z + h))
            i = k * 8
            faces += [(i + 2 * j, i + 2 * j + 1, i + 2 * j + 3, i + 2 * j + 2) for j in range(3)]
        add_mesh("vanes", verts, faces, "steel")
        cyl((x, y, z + 0.45), 0.075, 0.02, "steel", seg=10, bevel=0)


def roof_sign(words, m, ink, font, y0=-0.72, y1=2.0, z0=2.98, h=0.46, size=0.36, trim=None):
    """A board along the roof with the name on both sides."""
    y, w = (y0 + y1) / 2, y1 - y0
    for yy in (y0 + 0.3, y, y1 - 0.3):
        for x in (-0.3, 0.3):
            limb((x, yy, 2.86), (0, yy, z0 + 0.22), 0.016, "black", seg=5, joint=False)
    if trim:
        box((0, y, z0 + h / 2), (0.07, w + 0.07, h + 0.07), trim, bevel=0.01)
    box((0, y, z0 + h / 2), (0.11, w, h), m, bevel=0)
    for side in (-1, 1):
        with kit.placed(side * 0.06, y, z0 + h / 2, side * math.pi / 2):
            letters(words, (0, 0, 0), size, ink, font, wide=w - 0.2)


def menu(lines, m, ink, head, y=2.12, x=1.075, frame="wood", font="narrow"):
    """The board beside the hatch: a title and lines, 0.72 x 1.1 m."""
    with kit.placed(x, y, 1.72, math.pi / 2):
        box((0, 0, 0), (0.78, 0.03, 1.14), frame, bevel=0.006)
        box((0, -0.012, 0), (0.70, 0.03, 1.06), m, bevel=0)
        letters(lines[0], (0, -0.031, 0.42), 0.17, head, font, deep=0.0, wide=0.62)
        for k, (what, price) in enumerate(lines[1:]):
            z = 0.23 - k * 0.16
            letters(what, (-0.31, -0.031, z), 0.125, ink, font, deep=0.0, align="LEFT", wide=0.47)
            letters(price, (0.25, -0.031, z), 0.125, head, font)


def kitchen():
    """People cook here: griddle, pots, salsas, a string of bulbs, and a taco on the roof to be seen from afar."""
    with kit.placed(1.045, 0.35, 0, math.pi / 2):
        kit.awning(-1.36, 1.36, 2.60, ("tape_red", "vehicles_cream"), out=1.0, drop=0.14, stripes=9)
        for x in (-1.3, 1.3):
            limb((x, -0.02, 2.0), (x, -0.95, 2.42), 0.014, "steel", seg=5, joint=False)
        for k in range(8):
            sphere((-1.22 + k * 0.35, -0.90, 2.36), 0.03, "glow_lamp", scale=(1, 1, 1.25), seg=5)
    # along the back wall: griddle under a hood, pots, a shelf of jars
    box((-0.70, 0.45, 1.02), (0.55, 3.0, 0.84), "steel", bevel=0)
    box((-0.70, 0.35, 1.455), (0.5, 0.9, 0.03), "black", bevel=0)
    box((-0.72, 0.35, 2.38), (0.5, 1.1, 0.3), "steel", bevel=0.01)
    for k in range(6):
        cyl((-0.82 + 0.2 * (k % 2), 0.05 + 0.13 * k, 1.475), 0.075, 0.012, "vehicles_tortilla" if k % 3 else "leather", seg=8, bevel=0)
    for (y, r, h) in ((1.12, 0.15, 0.26), (1.5, 0.12, 0.2)):
        cyl((-0.70, y, 1.44 + h / 2), r, h, "steel", seg=12, bevel=0)
        cyl((-0.70, y, 1.45 + h), r * 0.9, 0.01, "tape_red" if r > 0.13 else "leather", seg=12, bevel=0)
        limb((-0.66, y, 1.45 + h), (-0.52, y + 0.06, 1.65 + h), 0.01, "wood", seg=5, joint=False)
    for z in (1.86, 2.12):
        box((-0.86, 1.45, z), (0.24, 1.0, 0.02), "wood", bevel=0)
        box((-0.86, -0.62, z), (0.24, 0.7, 0.02), "wood", bevel=0)
        for k in range(7):
            y = -0.85 + k * 0.22 if k < 3 else 1.06 + (k - 3) * 0.24
            cyl((-0.86, y, z + 0.085), 0.05, 0.15, ("tape_red", "foliage", "sticky", "leather")[(k + int(z * 9)) % 4], seg=7, bevel=0)
    # on the counter and on the shelf outside
    for k, c in enumerate(("tape_red", "foliage", "sticky")):
        cyl((1.20, 1.18 + k * 0.10, 1.22), 0.03, 0.17, c, seg=8, bevel=0)
        cyl((1.20, 1.18 + k * 0.10, 1.33), 0.024, 0.06, c, r2=0.006, seg=6, bevel=0)
    box((1.20, -0.75, 1.20), (0.15, 0.17, 0.12), "wood", bevel=0)
    box((1.20, -0.75, 1.265), (0.12, 0.14, 0.03), "paper", bevel=0)
    box((0.80, -0.1, 1.14), (0.26, 0.5, 0.03), "wood", bevel=0)
    box((1.21, 0.5, 1.145), (0.24, 0.5, 0.012), "paper", bevel=0)
    for k in range(3):
        with kit.placed(1.21, 0.36 + k * 0.14, 1.152, math.pi / 2):
            taco(0, 0, 0, 0.09, 8, 2, False)
    cyl((0.86, -0.55, 1.24), 0.07, 0.24, "glass", seg=10, bevel=0)
    cyl((0.86, -0.55, 1.15), 0.06, 0.06, "brass", seg=10, bevel=0)  # tips
    menu(["MENU", ("AL PASTOR", "4"), ("CARNITAS", "4"), ("OVERFIT", "6"), ("LOCAL MIN.", "3")], "black", "white", "sticky")
    roof_sign("GRADIENT DESCENT TACOS", "tape_red", "vehicles_cream", "plain", trim="brass")
    for x in (-0.2, 0.2):
        box((x * 0.3, -1.28 + x, 2.91), (0.05, 0.05, 0.2), "black", bevel=0)
    taco(0, -1.30, 2.95, 0.56, 18)
    kit.person(0.18, 0.25, math.pi / 2, 0.6)


def machine():
    """What moved in: a wall of steel with a screen, an arm behind glass, and a slot."""
    with kit.placed(1.045, 0.35, 0, math.pi / 2):  # a plain flap where the awning was
        box((0, -0.42, 2.52), (2.7, 0.86, 0.035), "white", bevel=0.01, rot=(0.12, 0, 0))
        for x in (-1.3, 1.3):
            limb((x, -0.0, 2.05), (x, -0.78, 2.42), 0.014, "steel", seg=5, joint=False)
        box((0, -0.40, 2.485), (2.3, 0.05, 0.02), "glow_cool", bevel=0, rot=(0.12, 0, 0))
    # left: the screen one orders at; right: the arm
    box((0.85, -0.42, 1.74), (0.2, 1.0, 1.12), "black", bevel=0.01)
    box((0.955, -0.42, 1.90), (0.012, 0.88, 0.66), "screen_purple", bevel=0)
    with kit.placed(0.965, -0.42, 0, math.pi / 2):
        letters("YOU ARE\nNo. 4,096\nIN THE QUEUE", (0, 0, 1.93), 0.14, "glow_cyan", "tech", deep=0.0, wide=0.8)
        box((-0.2, 0, 1.40), (0.32, 0.03, 0.18), "steel", bevel=0)
        box((-0.2, -0.018, 1.40), (0.24, 0.01, 0.05), "black", bevel=0)
        box((0.22, -0.01, 1.42), (0.18, 0.03, 0.22), "rubber", bevel=0)
        box((0.22, -0.028, 1.46), (0.13, 0.01, 0.08), "glow_green", bevel=0)
    box((0.93, 0.87, 1.80), (0.012, 1.5, 1.0), "glass", bevel=0)
    box((0.93, 0.11, 1.74), (0.05, 0.05, 1.12), "steel", bevel=0)
    # the slot the taco comes out of
    box((1.02, 0.87, 1.24), (0.2, 0.5, 0.2), "steel", bevel=0.01)
    box((1.123, 0.87, 1.235), (0.01, 0.40, 0.12), "black", bevel=0)
    taco(1.22, 0.87, 1.14, 0.10, 8, 3, False)
    # behind the glass: a line of hoppers, a tray of tacos and the arm over it
    box((-0.70, 0.75, 1.4), (0.5, 2.6, 1.6), "white", bevel=0.01)
    box((-0.44, 0.9, 1.95), (0.02, 1.5, 0.3), "screen_cyan", bevel=0)
    with kit.placed(-0.425, 0.9, 1.95, math.pi / 2):
        letters("TACO UPTIME 99.2%", (0, 0, 0), 0.13, "glow_cyan", "tech", deep=0.0, wide=1.4)
    box((0.42, 0.9, 1.13), (0.6, 1.3, 0.04), "black", bevel=0)
    for k in range(3):
        taco(0.45, 0.48 + k * 0.40, 1.16, 0.12, 8, 3, False)
    for k, c in enumerate(("tape_red", "foliage", "sticky", "leather")):
        lathe_up((0.0, 0.36 + k * 0.34, 1.9), [(0.03, 0), (0.12, 0.16), (0.12, 0.42)], c, 8)
    box((0.15, 0.9, 2.42), (0.95, 0.1, 0.08), "steel", bevel=0)
    with part("move_slide_arm", (0.3, 0.9, 2.36)):
        box((0.3, 0.9, 2.34), (0.16, 0.16, 0.10), "white", bevel=0.02)
        limb((0.3, 0.9, 2.3), (0.3, 0.9, 1.78), 0.035, "white", seg=8, joint=False)
        sphere((0.3, 0.9, 1.76), 0.065, "black", seg=8)
        for d in (-1, 1):
            limb((0.3, 0.9 + d * 0.03, 1.74), (0.3, 0.9 + d * 0.08, 1.60), 0.012, "steel", seg=5, joint=False)
        cyl((0.3, 0.9, 1.96), 0.045, 0.03, "glow_cyan", seg=8, bevel=0)
    menu(["PLANS", ("1 BITE", "$0"), ("TACO PRO", "$29"), ("SALSA API", "$99"), ("HUMAN", "N/A")], "white", "black", "case_purple", frame="steel")
    roof_sign("TACO-AS-A-SERVICE", "black", "glow_neon", "tech", trim="steel")
    # the taco on the roof has been simplified
    box((0, -1.3, 2.92), (0.3, 0.3, 0.06), "black", bevel=0)
    taco(0, -1.30, 2.95, 0.56, 6, 0, False)
    for k, c in enumerate(("tape_red", "foliage", "sticky", "foliage", "tape_red")):
        box((0, -1.74 + k * 0.22, 3.36 + 0.09 * (2 - abs(k - 2))), (0.17, 0.17, 0.17), c, bevel=0)
    limb((-0.6, -0.9, 2.84), (-0.6, -0.9, 3.45), 0.012, "steel", seg=5, joint=False)


MODELS = {
    "vehicle_robotaxi": ("driverless pod taxi, 3.7 m long, sliding doors on both sides, a turning lidar on the roof", robotaxi),
    "vehicle_van": ("electric delivery van, 5.2 m long, orange, with SHIPPED* on its sides", van),
    "vehicle_cargo_bike": ("a courier's cargo bike on its stand, 2.4 m long, a wooden box with parcels in front", cargo_bike),
    "vehicle_taco_truck": ("food truck run by people, 5.8 m long, its hatch and awning on the +X side", taco_truck),
    "vehicle_taco_truck_ai": ("the taco truck after automation: a dispensing machine in the hatch on the +X side", lambda: taco_truck(True)),
}
