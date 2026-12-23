"""The robots that take over the pavement. One maker made them all, the one of `shapes.robot`: white shells, dark
joints, a black visor with two square cyan eyes, and a red-tipped aerial.

Bodies are `Shell`s: smooth hulls through rounded-square rings. What is set into a hull (visors, eyes, doors, vents)
is a `plate` that follows its curve. `humanoid` makes the 1.7 m model in any pose, with or without legs.
Those that drive along the street look towards -Y and have wheels that turn, an axle a part, and no solid.
"""
import math

import bmesh
import bpy
from mathutils import Matrix, Vector

import shapes
from library import kit
from shapes import Ctx, box, cyl, limb, part, sphere, torus, turned

FLAT = {
    "robots_shell": ((0.90, 0.91, 0.90), 0.0, 0.32),
    "robots_joint": ((0.12, 0.125, 0.14), 0.35, 0.42),
    "robots_grey": ((0.46, 0.48, 0.51), 0.55, 0.38),
    "robots_orange": ((0.93, 0.36, 0.07), 0.0, 0.45),
    "robots_canvas": ((0.84, 0.77, 0.62), 0.0, 0.9),
}
SHELL, JOINT, GREY, ORANGE, CANVAS = FLAT
VISOR, EYE = "window", "glow_cyan"


ROUGH = [False]  # for models with many robots in them: fewer corners


def coarse(seg):
    return max(6, 2 * round(seg * 0.36)) if ROUGH[0] else seg


# ---------------------------------------------------------------- hulls

def _mesh(verts, faces, m, flat=()):
    me = bpy.data.meshes.new("hull")
    me.from_pydata([tuple(v) for v in verts], [], faces)
    for k, p in enumerate(me.polygons):
        p.use_smooth = k not in flat
    o = bpy.data.objects.new("hull", me)
    Ctx.collection.objects.link(o)
    shapes._own(o)
    me.materials.append(Ctx.material(m))
    return o


def pill(z0, z1, rx, ry, r, n=3, top=None):
    """Rings of a block with rounded ends. `top`: another radius for the upper end."""
    n = 1 if ROUGH[0] else n
    t = r if top is None else top
    low = [(z0 + r * (1 - math.cos(a)), rx - r * (1 - math.sin(a)), ry - r * (1 - math.sin(a))) for a in (k * math.pi / 2 / n for k in range(n + 1))]
    high = [(z1 - t * (1 - math.cos(a)), rx - t * (1 - math.sin(a)), ry - t * (1 - math.sin(a))) for a in (k * math.pi / 2 / n for k in range(n, -1, -1))]
    return low + high


class Shell:
    """A hull through rings (along, half width, half depth[, shift x, shift y]) that go from c in the direction
    `toward`. `square`: 2 is an ellipse, 4 a box with soft corners. Its sides are named as seen by the robot's
    maker: front (-y), back (+y), right (+x), left (-x); in a hull that lies along -Y, back is the top."""

    def __init__(self, c, rings, square=3.0, toward=(0, 0, 1)):
        self.c, self.sq = Vector(c), square
        self.rings = [(*r, 0.0, 0.0)[:5] for r in rings]
        z = Vector(toward).normalized()
        x = Vector((1, 0, 0)) if abs(z.x) < 0.95 else Vector((0, 0, 1))
        x = (x - z * x.dot(z)).normalized()
        self.axes = x, z.cross(x), z
        self.rx, self.ry = max(r[1] for r in self.rings), max(r[2] for r in self.rings)

    def ring(self, z):
        rs = self.rings
        if z <= rs[0][0]:
            return rs[0]
        for a, b in zip(rs, rs[1:]):
            if z <= b[0]:
                t = (z - a[0]) / max(1e-9, b[0] - a[0])
                return tuple(p + (q - p) * t for p, q in zip(a, b))
        return rs[-1]

    def at(self, th, z, off=0.0):
        _, rx, ry, dx, dy = self.ring(z)
        c, s, e = math.cos(th), math.sin(th), 2 / self.sq
        x, y = math.copysign(abs(c) ** e, c), math.copysign(abs(s) ** e, s)
        nx, ny = math.copysign(abs(x) ** (self.sq - 1), x) / rx, math.copysign(abs(y) ** (self.sq - 1), y) / ry
        n = math.hypot(nx, ny)
        px, py = dx + rx * x + off * nx / n, dy + ry * y + off * ny / n
        return self.c + self.axes[0] * px + self.axes[1] * py + self.axes[2] * z

    def draw(self, m, seg=16, ends=True):
        """`ends`: False leaves it open where nobody sees its ends."""
        seg = self.seg = coarse(seg)
        n = len(self.rings)
        v = [self.at(k * math.tau / seg, r[0]) for r in self.rings for k in range(seg)]
        f = [(j * seg + k, j * seg + (k + 1) % seg, (j + 1) * seg + (k + 1) % seg, (j + 1) * seg + k) for j in range(n - 1) for k in range(seg)]
        if ends:
            f += [tuple(range(seg - 1, -1, -1)), tuple(range((n - 1) * seg, n * seg))]
        _mesh(v, f, m)
        return self

    def seam(self, m, z, h=0.006, off=0.0025, seg=16):
        """A thin line round the hull: where two of its pieces meet. As many sides as the hull."""
        seg = coarse(seg)
        v = [self.at(k * math.tau / seg, zz, off) for zz in (z - h / 2, z + h / 2) for k in range(seg)]
        _mesh(v, [(k, (k + 1) % seg, seg + (k + 1) % seg, seg + k) for k in range(seg)], m)
        return self

    def angle(self, side, u):
        """Where on that side: u from -1 to 1 along +x (front, back) or +y (left, right)."""
        w = math.copysign(min(1.0, abs(u)) ** (self.sq / 2), u)
        return {"front": -math.acos(w), "back": math.acos(w), "right": math.asin(w), "left": math.pi - math.asin(w)}[side]

    def plate(self, m, side, a, b, z0, z1, off=0.006, n=6, cut=0.0, deep=0.012):
        """A plate that lies on the hull, from a to b (metres across) and z0 to z1, its corners cut by `cut`."""
        half = self.rx if side in ("front", "back") else self.ry
        if side in ("back", "left"):
            a, b = b, a
        zs = sorted({z0, z1, *((z0 + cut, z1 - cut) if cut else ()), *(r[0] for r in self.rings if z0 + cut + 0.004 < r[0] < z1 - cut - 0.004)})
        v, f = [], []
        for z in zs:
            c = cut * (1 - min(z - z0, z1 - z, cut) / cut) if cut else 0.0
            c = math.copysign(c, b - a)
            for k in range(n + 1):
                v.append(self.at(self.angle(side, (a + c + (b - a - 2 * c) * k / n) / half), z, off))
        w = n + 1
        for j in range(len(zs) - 1):
            f += [(j * w + k, j * w + k + 1, (j + 1) * w + k + 1, (j + 1) * w + k) for k in range(n)]
        flat = len(f)
        # its edge, down to the hull
        rim = [*range(w), *(j * w + n for j in range(1, len(zs))), *((len(zs) - 1) * w + k for k in range(n - 1, -1, -1)), *(j * w for j in range(len(zs) - 2, 0, -1))]
        th = {}
        for j, z in enumerate(zs):
            c = cut * (1 - min(z - z0, z1 - z, cut) / cut) if cut else 0.0
            c = math.copysign(c, b - a)
            for k in range(w):
                th[j * w + k] = (self.angle(side, (a + c + (b - a - 2 * c) * k / n) / half), z)
        base = len(v)
        v += [v[i] for i in rim]
        v += [self.at(*th[i], off - deep) for i in rim]
        r = len(rim)
        f += [(base + k, base + r + k, base + r + (k + 1) % r, base + (k + 1) % r) for k in range(r)]
        _mesh(v, f, m, flat=range(flat, len(f)))
        return self

    def on_facet(self, th, z, off):
        """Like `at`, but on the flat faces that `draw` made: letters must not hover over them."""
        step = math.tau / self.seg
        k = math.floor(th / step)
        a, b = self.at(k * step, z, off), self.at((k + 1) * step, z, off)
        p, d = self.at(th, z, off), b - a
        return a + d * max(0.0, min(1.0, (p - a).dot(d) / d.dot(d)))

    def words(self, words, side, z, size, m, font="plain", off=0.008, wide=None, along=None):
        """Letters that lie on the hull, their middle at height z. For a hull that lies along -Y, `along` is where
        on it they are, and z is from its axis up (sides only)."""
        lines = words.split("\n")
        half = self.rx if side in ("front", "back") else self.ry
        sign = 1 if side in ("front", "right") else -1
        for i, line in enumerate(lines):
            o = kit.letters(line, (0, 0, 0), size, m, font, deep=0.001, wide=wide)
            bpy.context.view_layer.update()
            me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
            bpy.data.objects.remove(o)
            zz = z + ((len(lines) - 1) / 2 - i) * size * 1.05
            for p in me.vertices:
                if along is None:
                    p.co = self.on_facet(self.angle(side, sign * p.co.x / half), zz + p.co.y, off)
                else:
                    p.co = self.on_facet(self.angle(side, (zz + p.co.y) / half), along - sign * p.co.x, off)
            new = bpy.data.objects.new("words", me)
            Ctx.collection.objects.link(new)
            shapes._own(new)


def bent(x, y, z, w, r, a0, a1, n, m=SHELL, t=0.012):
    """A sheet bent about X over a wheel or a roller, from angle a0 to a1 (degrees; 0 is up, 90 is +Y)."""
    v, f = [], []
    for k in range(n + 1):
        a = math.radians(a0 + (a1 - a0) * k / n)
        v += [(x + sx * w / 2, y + math.sin(a) * q, z + math.cos(a) * q) for q in (r, r + t) for sx in (-1, 1)]
    for k in range(n):
        a, b = 4 * k, 4 * k + 4
        f += [(a + 2, a + 3, b + 3, b + 2), (a, b, b + 1, a + 1), (a, a + 2, b + 2, b), (a + 1, b + 1, b + 3, a + 3)]
    f += [(0, 1, 3, 2), (4 * n, 4 * n + 2, 4 * n + 3, 4 * n + 1)]
    o = _mesh(v, f, m, flat=[k for k in range(len(f)) if k % 4 > 1 or k >= 4 * n])
    # its edges stay sharp
    for e in o.data.edges:
        a, b = (o.data.vertices[i].co for i in e.vertices)
        e.use_edge_sharp = abs(a.x - b.x) < 1e-6
    return o


# ---------------------------------------------------------------- parts of the family

def bone(a, b, rings, m, square=2.6, seg=10, ends=True):
    """A piece of a limb from a to b; rings (share of the way, half width, half depth[, dx, dy])."""
    a, b = Vector(a), Vector(b)
    d = b - a
    return Shell(a, [(r[0] * d.length, *r[1:]) for r in rings], square, d).draw(m, seg, ends)


def pivot(c, r, w, axis="X", cap=SHELL, seg=10):
    """A motor in a joint: a dark drum with a light cap on both ends."""
    cyl(c, r, w, JOINT, axis=axis, seg=coarse(seg), bevel=0)
    cyl(c, r * 0.68, w + 0.012, cap, axis=axis, seg=coarse(seg - 2), bevel=0)


def aerial(p, h=0.16, r=0.016, lean=0.0):
    q = (p[0], p[1] + lean, p[2] + h)
    cyl((p[0], p[1], p[2] + 0.008), 0.014, 0.02, JOINT, seg=6, bevel=0)
    limb(p, q, 0.005, JOINT, seg=4, joint=False)
    sphere(q, r, "glow_red", seg=6)


def eyes(shell, side, z, gap=0.05, w=0.045, h=0.05, off=0.012):
    for s in (-1, 1):
        shell.plate(EYE, side, s * gap - w / 2, s * gap + w / 2, z - h / 2, z + h / 2, off=off, n=1, cut=h * 0.18, deep=0.006)


def wheel(x, y, r, w, hub=SHELL, seg=18, lugs=0, spokes=5):
    """A tyre with a hub that shows it turning; it stands on the ground. Make it inside its axle's part."""
    c = (x, y, r)
    cyl(c, r, w, "tyre", axis="X", seg=seg, bevel=min(0.012, w * 0.2))
    cyl(c, r * 0.66, w + 0.008, JOINT, axis="X", seg=12, bevel=0)
    for k in range(spokes):
        a = k * math.tau / spokes
        box((x, y - math.sin(a) * r * 0.34, r + math.cos(a) * r * 0.34), (w + 0.018, r * 0.17, r * 0.62), hub, bevel=0, rot=(a, 0, 0))
    cyl(c, r * 0.22, w + 0.03, hub, axis="X", seg=8, bevel=0)
    for k in range(lugs):
        a = (k + 0.5) * math.tau / lugs
        box((x, y - math.sin(a) * r * 0.985, r + math.cos(a) * r * 0.985), (w * 0.92, r * 0.13, r * 0.05), "tyre", bevel=0, rot=(a, 0, 0))


def hand(p, d, curl, across, grip=0.6, m=GREY):
    """A palm at p that goes on along d, three fingers that bend towards `curl`, and a thumb."""
    p, d, curl, across = Vector(p), Vector(d).normalized(), Vector(curl).normalized(), Vector(across).normalized()
    # the palm: a flat block
    M = Matrix((across, curl, d)).transposed()
    o = box(p + d * 0.035, (0.075, 0.032, 0.08), JOINT, bevel=0.01)
    o.rotation_mode, o.rotation_quaternion = "QUATERNION", M.to_quaternion()
    for k in (-1, 0, 1):
        a = p + d * 0.072 + across * k * 0.025
        b = a + d * 0.04 * (1 - grip * 0.4) + curl * 0.028 * grip
        c = b + d * 0.032 * (1 - 1.3 * grip) + curl * 0.036 * grip
        if ROUGH[0]:
            limb(a, (b + c) / 2, 0.0105, m, seg=5, joint=False)
            continue
        limb(a, b, 0.0105, m, seg=5, joint=False)
        limb(b, c, 0.0095, m, seg=5, joint=False)
    a = p + d * 0.02 + across * 0.04
    limb(a, a + d * 0.045 + across * 0.004 + curl * 0.036, 0.011, m, seg=5, joint=False)


def upper_arm(sh, el):
    sphere(sh, 0.062, JOINT, seg=8)
    bone(sh, el, ((0.0, 0.03, 0.03), (0.06, 0.056, 0.058), (0.3, 0.06, 0.062), (0.72, 0.046, 0.048), (0.8, 0.034, 0.036)), SHELL)
    bone(sh, el, ((0.6, 0.03, 0.03), (1.0, 0.03, 0.03)), JOINT, 2, 8, False)


def forearm(el, wr, curl, across, grip=0.6):
    d = Vector(wr) - Vector(el)
    pivot(el, 0.042, 0.082)
    bone(el, wr, ((0.05, 0.028, 0.028), (0.95, 0.024, 0.024)), JOINT, 2, 8, False)
    bone(el, wr, ((0.2, 0.034, 0.034), (0.27, 0.046, 0.048), (0.5, 0.045, 0.046), (0.82, 0.034, 0.034), (0.86, 0.028, 0.028)), SHELL)
    hand(wr, d, curl, across, grip)


def head(x, y, z, turn=0.0, tilt=0.0):
    """z is the middle of the neck's foot. Turned heads are for robots that stand still."""
    cyl((x, y + 0.01, z + 0.03), 0.045, 0.1, JOINT, seg=coarse(10), bevel=0)
    for k in range(2):
        cyl((x, y + 0.01, z + 0.018 + k * 0.026), 0.056, 0.012, JOINT, seg=coarse(10), bevel=0)

    def made():
        s = Shell((0, 0, 0), ((0.0, 0.05, 0.055), (0.012, 0.075, 0.08), (0.04, 0.098, 0.102), (0.085, 0.109, 0.112), (0.15, 0.109, 0.114), (0.19, 0.098, 0.103), (0.214, 0.072, 0.078), (0.224, 0.035, 0.04)), 3.0).draw(SHELL, 14)
        s.plate(VISOR, "front", -0.094, 0.094, 0.055, 0.17, off=0.007, n=6, cut=0.028, deep=0.02)
        eyes(s, "front", 0.115, 0.043, 0.04, 0.046, off=0.0105)
        for k in (-1, 1):
            cyl((0.109 * k, 0.012, 0.11), 0.036, 0.026, JOINT, axis="X", seg=coarse(10), bevel=0)
            cyl((0.114 * k, 0.012, 0.11), 0.022, 0.026, GREY, axis="X", seg=coarse(8), bevel=0)
        s.plate(JOINT, "back", -0.05, 0.05, 0.05, 0.075, off=0.003, n=2)
        aerial((0.075, 0.03, 0.195), 0.1, 0.014)
    if turn or tilt:
        before = set(Ctx.collection.objects)
        made()
        bpy.context.view_layer.update()
        T = Matrix.Translation((x, y, z + 0.07)) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Rotation(tilt, 4, "X")
        for o in Ctx.collection.objects:
            if o not in before:
                o.matrix_world = T @ o.matrix_world
    else:
        with kit.placed(x, y, z + 0.07) if not Ctx.part else shifted(x, y, z + 0.07):
            made()


class shifted:
    """Like kit.placed, but only a shift, and moving parts may be in it."""

    def __init__(self, x, y, z):
        self.by = Vector((x, y, z))

    def __enter__(self):
        self.before = set(Ctx.collection.objects)

    def __exit__(self, *_):
        for o in Ctx.collection.objects:
            if o not in self.before:
                o.location += self.by


def torso(x, y, z, turn=0.0, tilt=0.0, pack=True, plate=True):
    """From the waist (z) up: 0.7 m with the head. Shoulders are at x +- 0.215, z + 0.37."""
    for k in range(3):
        cyl((x, y, z - 0.055 + k * 0.03), 0.088 - 0.004 * k, 0.02, JOINT, seg=coarse(12), bevel=0)
    cyl((x, y, z - 0.02), 0.07, 0.14, JOINT, seg=coarse(8), bevel=0)
    s = Shell((x, y, z), ((0.0, 0.085, 0.075), (0.015, 0.115, 0.098), (0.05, 0.13, 0.108), (0.17, 0.148, 0.118), (0.3, 0.176, 0.128), (0.38, 0.176, 0.122), (0.42, 0.15, 0.104), (0.445, 0.1, 0.078), (0.452, 0.06, 0.06)), 3.2).draw(SHELL, 16)
    s.seam(JOINT, 0.115, seg=16)
    if plate:
        s.plate(VISOR, "front", -0.105, 0.105, 0.2, 0.36, off=0.006, n=6, cut=0.025, deep=0.016)
        s.plate(EYE, "front", -0.022, 0.022, 0.262, 0.306, off=0.009, n=1, cut=0.008, deep=0.006)
    for k in (-1, 1):
        cyl((x + 0.185 * k, y, z + 0.355), 0.052, 0.07, JOINT, axis="X", seg=coarse(10), bevel=0)
    if pack:  # the battery on its back
        b = Shell((x, y + 0.13, z), pill(0.12, 0.36, 0.115, 0.045, 0.02, 1), 4).draw(GREY, 12)
        for k in range(3):
            b.plate(JOINT, "back", -0.07, 0.07, 0.17 + k * 0.028, 0.184 + k * 0.028, off=0.003, n=1)
        b.plate("glow_green", "back", -0.07, -0.045, 0.3, 0.312, off=0.004, n=1)
        limb((x - 0.05, y + 0.17, z + 0.352), (x + 0.05, y + 0.17, z + 0.352), 0.01, JOINT, seg=6, joint=False)
    head(x, y, z + 0.445, turn, tilt)
    return s


def leg(hip, knee, ankle, foot=True, toe=(0, -1, 0), up=(0, 0, 1)):
    pivot(hip, 0.062, 0.1)
    bone(hip, knee, ((0.05, 0.045, 0.05), (0.13, 0.066, 0.076), (0.35, 0.07, 0.082), (0.75, 0.054, 0.062), (0.84, 0.042, 0.048)), SHELL, 2.8)
    bone(hip, knee, ((0.7, 0.036, 0.036), (1.0, 0.036, 0.036)), JOINT, 2, 8, False)
    pivot(knee, 0.052, 0.098)
    bone(knee, ankle, ((0.0, 0.032, 0.032), (1.0, 0.026, 0.026)), JOINT, 2, 8, False)
    bone(knee, ankle, ((0.13, 0.042, 0.044), (0.2, 0.053, 0.06), (0.42, 0.054, 0.066), (0.8, 0.04, 0.044), (0.86, 0.033, 0.036)), SHELL, 2.8)
    if foot:
        x, y, z = ankle
        if not ROUGH[0]:
            pivot(ankle, 0.034, 0.075)
        s = Shell((x, y - 0.05, 0), pill(0.018, 0.085, 0.053, 0.13, 0.03, 1, top=0.036), 3).draw(SHELL, 12)
        s.plate(JOINT, "front", -0.03, 0.03, 0.03, 0.05, off=0.003, n=2)
        Shell((x, y - 0.05, 0), ((0.0, 0.05, 0.128), (0.02, 0.055, 0.133), (0.026, 0.05, 0.128)), 3).draw("tyre", 12)


def pelvis(x, y, z=0.88):
    Shell((x, y, z), pill(-0.075, 0.07, 0.115, 0.09, 0.03, 1), 3).draw(JOINT, 12)
    Shell((x, y - 0.012, z), pill(-0.045, 0.05, 0.085, 0.092, 0.02, 1), 3).draw(SHELL, 12)


def humanoid(x=0.0, y=0.0, arms=None, turn=0.0, tilt=0.0, stance=0.0, plate=True, pack=True):
    """1.7 m, on its feet, looking towards -Y. `arms`: for left (-1) and right (1): elbow, wrist, where the fingers bend
    to, across the palm, how tight; None leaves the forearm out. `stance`: one foot this much before the other."""
    for s in (-1, 1):
        f = stance * s
        leg((x + 0.095 * s, y, 0.86), (x + 0.102 * s, y - 0.035 - f * 0.55, 0.475), (x + 0.105 * s, y + 0.005 - f, 0.105))
    pelvis(x, y)
    t = torso(x, y, 1.02, turn, tilt, pack, plate)
    rest = {s: ((0.265 * s, 0.03, 1.11), (0.27 * s, -0.06, 0.87), (-s, 0, 0), (0, -1, 0), 0.5) for s in (-1, 1)}
    for s in (-1, 1):
        pose = (arms or {}).get(s, rest[s])
        el = (x + pose[0][0], y + pose[0][1], pose[0][2])
        upper_arm((x + 0.228 * s, y, 1.375), el)
        if pose[1]:
            forearm(el, (x + pose[1][0], y + pose[1][1], pose[1][2]), *pose[2:])
    return t


def sheet(c, w, h, m="paper", rot=(0, 0, 0), t=0.003):
    return box(c, (w, h, t), m, bevel=0, rot=rot)


# ---------------------------------------------------------------- those that drive

def courier():
    """0.72 m long, 0.56 wide, the body 0.6 high, the flag at 1.25."""
    for k, y in enumerate((-0.235, 0.0, 0.235)):
        with part(f"move_wheel_{'abc'[k]}", (0, y, 0.105)):
            for s in (-1, 1):
                wheel(0.235 * s, y, 0.105, 0.075, seg=14, lugs=6, spokes=4)
            limb((-0.2, y, 0.105), (0.2, y, 0.105), 0.014, GREY, seg=6, joint=False)
    # the rockers that hold the wheels
    for s in (-1, 1):
        x = 0.172 * s
        limb((x, -0.235, 0.115), (x, -0.1, 0.225), 0.018, GREY, seg=8)
        limb((x, 0.0, 0.115), (x, -0.1, 0.225), 0.018, GREY, seg=8)
        limb((x, 0.235, 0.115), (x, 0.13, 0.235), 0.018, GREY, seg=8)
        cyl((x, -0.1, 0.225), 0.03, 0.05, JOINT, axis="X", seg=10, bevel=0)
    Shell((0, 0, 0), pill(0.16, 0.27, 0.165, 0.29, 0.03, 2), 4.5).draw(JOINT, 20)
    b = Shell((0, 0, 0), ((0.225, 0.17, 0.29), (0.235, 0.195, 0.318), (0.262, 0.215, 0.338), (0.3, 0.222, 0.345), (0.46, 0.226, 0.349), (0.474, 0.222, 0.345)), 4.5).draw(SHELL, 24)
    Shell((0, 0, 0), ((0.465, 0.214, 0.337), (0.495, 0.214, 0.337)), 4.5).draw(JOINT, 24)
    lid = Shell((0, 0, 0), ((0.486, 0.222, 0.345), (0.496, 0.228, 0.351), (0.535, 0.224, 0.345), (0.562, 0.205, 0.322), (0.576, 0.17, 0.285), (0.581, 0.12, 0.23)), 4.5).draw(SHELL, 24)
    # its face: a visor with eyes, lamps under it, a bumper
    b.plate(VISOR, "front", -0.175, 0.175, 0.325, 0.45, off=0.006, n=10, cut=0.03, deep=0.02)
    eyes(b, "front", 0.39, 0.065, 0.055, 0.058, off=0.0095)
    for s in (-1, 1):
        b.plate("glow_white", "front", s * 0.13 - 0.035, s * 0.13 + 0.035, 0.278, 0.3, off=0.005, n=2)
        b.plate("glow_red", "back", s * 0.14 - 0.03, s * 0.14 + 0.03, 0.29, 0.32, off=0.005, n=2)
        # a stripe and words along each side
        side = "right" if s > 0 else "left"
        b.plate(ORANGE, side, -0.27, 0.27, 0.283, 0.306, off=0.003, n=8)
        b.words("NO TIP NEEDED", side, 0.385, 0.078, "black", "narrow", off=0.005, wide=0.5)
        cyl((0.226 * s, 0.24, 0.512), 0.014, 0.012, JOINT, axis="X", seg=8, bevel=0)
    Shell((0, -0.3, 0), pill(0.19, 0.245, 0.17, 0.07, 0.02, 2), 3).draw("tyre", 16)
    b.plate(JOINT, "back", -0.09, 0.09, 0.345, 0.44, off=0.004, n=3, cut=0.012)
    for k in range(4):
        b.plate(GREY, "back", -0.075, 0.075, 0.357 + k * 0.021, 0.366 + k * 0.021, off=0.008, n=2, deep=0.006)
    # the lid: a hinge, a handle, a lock, a pad on top
    for x in (-0.13, 0.13):
        cyl((x, 0.352, 0.49), 0.013, 0.07, GREY, axis="X", seg=8, bevel=0)
    lid.plate(JOINT, "front", -0.06, 0.06, 0.5, 0.53, off=0.004, n=2, cut=0.008)
    lid.plate("glow_green", "front", -0.012, 0.012, 0.51, 0.519, off=0.007, n=1, deep=0.005)
    box((0, -0.02, 0.582), (0.24, 0.36, 0.006), JOINT, bevel=0.002)
    box((0, -0.02, 0.585), (0.225, 0.345, 0.006), SHELL, bevel=0.002)
    # the flag that keeps lorries off it
    mast = (0.165, 0.25)
    cyl((*mast, 0.58), 0.02, 0.05, JOINT, seg=10, bevel=0)
    limb((*mast, 0.58), (mast[0], mast[1] + 0.03, 1.22), 0.006, GREY, seg=6, joint=False)
    sphere((mast[0], mast[1] + 0.03, 1.23), 0.018, "glow_red", seg=8)
    pennant(mast[0], mast[1] + 0.03, 1.2, 0.3, 0.19)


def pennant(x, y, z, long, high, m=ORANGE):
    """A little flag that streams towards +Y from its mast, with a wave in it."""
    n, t, v = 5, 0.002, []
    for k in range(n + 1):
        u = k / n
        dx, h = 0.022 * math.sin(u * 5.5), high * (1 - 0.8 * u) / 2
        v += [(x + dx + s * t, y + u * long, z - high / 2 + q * h) for s in (-1, 1) for q in (-1, 1)]
    f = []
    for k in range(n):
        a, b = 4 * k, 4 * (k + 1)
        f += [(a, a + 1, b + 1, b), (a + 2, b + 2, b + 3, a + 3), (a + 1, a + 3, b + 3, b + 1), (a, b, b + 2, a + 2)]
    f += [(0, 2, 3, 1), (4 * n, 4 * n + 1, 4 * n + 3, 4 * n + 2)]
    _mesh(v, f, m)


def tote(x, y, z, words, turn=0.0, w=0.4, h=0.4):
    """A cotton bag that hangs from (x, y, z), its print on both sides, with what was on the designer's desk."""
    with kit.placed(x, y, z, turn):
        top = -0.24
        s = Shell((0, 0, top - h), ((0.0, w * 0.46, 0.03), (0.012, w * 0.49, 0.044), (0.06, w * 0.5, 0.05), (h * 0.8, w * 0.495, 0.05), (h, w * 0.5, 0.034)), 5).draw(CANVAS, 12)
        s.plate("robots_joint", "front", -w * 0.4, w * 0.4, h - 0.001, h + 0.0, off=-0.02, n=1)
        for side in ("front", "back"):
            s.words(words, side, h * 0.47, 0.105, "black", "tall", off=0.004, wide=w * 0.84)
        for q in (-1, 1):
            for p in (-1, 1):
                strap = [(p * 0.1, q * 0.034, top - 0.05), (p * 0.095, q * 0.036, top), (p * 0.022, q * 0.014, 0.0)]
                for a, b in zip(strap, strap[1:]):
                    ribbon(a, b, 0.024)
            box((0, q * 0.014, 0.0), (0.05, 0.024, 0.006), CANVAS, bevel=0)
        # a roll of drafts and a ruler
        limb((-0.1, 0, top - 0.1), (-0.15, 0.0, top + 0.17), 0.027, "paper", seg=10, joint=False)
        limb((-0.147, 0, top + 0.155), (-0.1503, 0.0, top + 0.1725), 0.018, JOINT, seg=8, joint=False)
        box((0.13, 0.0, top + 0.03), (0.035, 0.005, 0.24), "sticky", bevel=0, rot=(0, 0.12, 0))


def ribbon(a, b, w, m=CANVAS):
    a, b = Vector(a), Vector(b)
    o = box((a + b) / 2, (w, 0.004, (b - a).length + 0.004), m, bevel=0)
    d = (b - a).normalized()
    o.rotation_euler = (-math.asin(max(-1, min(1, d.y))) if d.z > 0 else 0, math.atan2(d.x, d.z), 0)
    return o


def walker():
    """1.7 m tall, 0.62 wide over the wheels."""
    r = 0.2
    with part("move_wheel_axle", (0, 0.02, r)):
        for s in (-1, 1):
            wheel(0.225 * s, 0.02, r, 0.085, seg=18, spokes=5)
        limb((-0.19, 0.02, r), (0.19, 0.02, r), 0.03, GREY, seg=8, joint=False)
    # the base between the wheels, mudguards, a lamp
    b = Shell((0, 0.02, 0), ((0.075, 0.12, 0.13), (0.09, 0.145, 0.165), (0.13, 0.16, 0.19), (0.25, 0.16, 0.19), (0.34, 0.15, 0.17), (0.39, 0.125, 0.135), (0.41, 0.09, 0.1)), 3.2).draw(SHELL, 16)
    b.plate(VISOR, "front", -0.11, 0.11, 0.16, 0.26, off=0.006, n=6, cut=0.02, deep=0.016)
    b.plate("glow_white", "front", -0.08, 0.08, 0.195, 0.21, off=0.009, n=4, deep=0.006)
    b.plate("glow_red", "back", -0.08, 0.08, 0.2, 0.215, off=0.005, n=4)
    for s in (-1, 1):  # mudguards
        bent(0.225 * s, 0.02, r, 0.105, 0.222, -70, 70, 7)
        box((0.172 * s, 0.02, r + 0.2), (0.05, 0.09, 0.03), JOINT, bevel=0.006)
    # one leg where two would be: a strut with a knee that takes the kerbs
    knee = (0, -0.06, 0.61)
    pivot((0, 0.03, 0.42), 0.055, 0.15)
    bone((0, 0.03, 0.42), knee, ((0.1, 0.05, 0.045), (0.3, 0.064, 0.056), (0.7, 0.06, 0.055), (0.85, 0.05, 0.045)), SHELL, 3, 12)
    pivot(knee, 0.056, 0.15)
    bone(knee, (0, 0, 0.86), ((0.1, 0.05, 0.05), (0.3, 0.068, 0.066), (0.75, 0.08, 0.072), (0.95, 0.07, 0.06)), SHELL, 3, 12)
    for s in (-1, 1):
        limb((0.05 * s, 0.09, 0.4), (0.05 * s, 0.05, 0.84), 0.013, GREY, seg=6, joint=False)
        limb((0.05 * s, 0.09, 0.4), (0.05 * s, 0.07, 0.62), 0.02, JOINT, seg=5, joint=False)
    pelvis(0, 0)
    torso(0, 0, 1.02)
    # one arm swings, over the other hangs the bag
    el = (-0.265, 0.05, 1.11)
    upper_arm((-0.228, 0, 1.375), el)
    forearm(el, (-0.275, -0.06, 0.87), (1, 0, 0), (0, -1, 0), 0.5)
    el, wr = (0.27, 0.0, 1.1), (0.265, -0.25, 1.13)
    upper_arm((0.228, 0, 1.375), el)
    forearm(el, wr, (0, 0, 1), (-1, 0, 0), 1.0)
    tote(0.268, -0.17, 1.155, "I REPLACED\nA\nDESIGNER", 0.35)


def cleaner():
    """1.7 m long, 1.25 wide with its side brush, 1.2 high (1.43 with its aerial). The brush rolls at the front."""
    for name, y, r, x, w in (("rear", 0.42, 0.2, 0.36, 0.13), ("front", -0.22, 0.15, 0.34, 0.11)):
        with part(f"move_wheel_{name}", (0, y, r)):
            for s in (-1, 1):
                wheel(x * s, y, r, w, seg=16, spokes=5)
    box((0, 0.1, 0.27), (0.56, 1.1, 0.16), JOINT, bevel=0.03)
    # the body lies along the street: "back" is its top here, and along is measured from the tail
    tail = 0.74
    B = Shell((0, tail, 0), (
        (0.0, 0.3, 0.27, 0, 0.67), (0.02, 0.35, 0.33, 0, 0.67), (0.07, 0.385, 0.365, 0, 0.675), (0.16, 0.4, 0.38, 0, 0.68), (0.62, 0.4, 0.38, 0, 0.68),
        (0.8, 0.398, 0.36, 0, 0.66), (1.02, 0.385, 0.26, 0, 0.57), (1.16, 0.36, 0.185, 0, 0.51), (1.23, 0.33, 0.14, 0, 0.485), (1.25, 0.27, 0.1, 0, 0.475)),
        4.2, (0, -1, 0)).draw(SHELL, 24)
    B.seam(JOINT, 0.62, 0.008, 0.003, 24)
    B.plate(VISOR, "back", -0.31, 0.31, 0.72, 1.14, off=0.008, n=8, cut=0.05, deep=0.03)
    for s in (-1, 1):
        B.plate(EYE, "back", s * 0.12 - 0.05, s * 0.12 + 0.05, 0.9, 0.99, off=0.013, n=2, cut=0.016, deep=0.008)
    # arches over the wheels, a stripe, vents, words
    for s in (-1, 1):
        side = "right" if s > 0 else "left"
        cyl((0.355 * s, 0.42, 0.26), 0.255, 0.1, JOINT, axis="X", seg=20, bevel=0)
        cyl((0.33 * s, -0.22, 0.22), 0.2, 0.1, JOINT, axis="X", seg=16, bevel=0)
        B.words("SWEEPING\nCHANGES", side, 0.03, 0.14, "black", "tall", off=0.005, wide=0.5, along=0.34)
        B.plate(ORANGE, side, -0.16, -0.125, 0.09, 0.96, off=0.004, n=1)
        for k in range(4):
            B.plate(JOINT, side, -0.05, 0.07, 0.69 + k * 0.032, 0.704 + k * 0.032, off=0.004, n=2)
        rail = [(0.25 * s, 0.6, 1.04), (0.25 * s, 0.57, 1.095), (0.25 * s, 0.21, 1.095), (0.25 * s, 0.18, 1.04)]
        for a, b in zip(rail, rail[1:]):
            limb(a, b, 0.012, GREY, seg=6, joint=False)
    # the lid of the hopper, its hinge; the beacon and the aerial
    B.plate(GREY, "back", -0.2, 0.2, 0.12, 0.54, off=0.012, n=6, cut=0.03, deep=0.02)
    for k in range(4):
        B.plate(JOINT, "back", -0.17, 0.17, 0.2 + k * 0.06, 0.225 + k * 0.06, off=0.017, n=2, deep=0.008)
    cyl((0, 0.07, 1.08), 0.07, 0.05, JOINT, seg=14, bevel=0)
    cyl((0, 0.07, 1.145), 0.052, 0.09, "glow_amber", r2=0.044, seg=14, bevel=0)
    cyl((0, 0.07, 1.198), 0.05, 0.016, JOINT, seg=14, bevel=0)
    aerial((0.24, 0.12, 1.05), 0.36, 0.018, 0.04)
    # the brush: a roller in a hood
    c = (0, -0.7, 0.214)
    with part("move_wheel_brush", c):
        cyl(c, 0.085, 0.84, JOINT, axis="X", seg=10, bevel=0)
        n = 9
        for k in range(n):
            a = k * math.tau / n
            for i in range(3):  # the tufts wind round it
                b = a + i * 0.23
                box((-0.277 + i * 0.277, c[1] - math.sin(b) * 0.134, c[2] + math.cos(b) * 0.134), (0.27, 0.06, 0.115), ORANGE if k % 2 else "robots_joint", bevel=0, rot=(b, 0, 0))
    bent(0, c[1], c[2], 0.9, 0.198, -78, 98, 10, t=0.014)  # open below
    for s in (-1, 1):
        cyl((0.452 * s, *c[1:]), 0.212, 0.022, SHELL, axis="X", seg=20, bevel=0)
        cyl((0.466 * s, *c[1:]), 0.07, 0.03, JOINT, axis="X", seg=12, bevel=0)
        cyl((0.474 * s, *c[1:]), 0.035, 0.03, GREY, axis="X", seg=8, bevel=0)
        limb((0.27 * s, -0.42, 0.42), (0.27 * s, -0.66, 0.412), 0.028, JOINT, seg=8)
    box((0, -0.914, 0.235), (0.88, 0.006, 0.05), "hazard", bevel=0)
    # a side brush for the gutter
    g = (-0.615, -0.42, 0.06)
    limb((-0.3, -0.4, 0.42), (g[0], g[1], 0.24), 0.022, GREY, seg=8)
    cyl((g[0], g[1], 0.19), 0.045, 0.12, JOINT, seg=10, bevel=0)
    with part("move_turn_side", g):
        cyl((g[0], g[1], 0.115), 0.075, 0.03, SHELL, seg=14, bevel=0)
        for k in range(10):
            a = k * math.tau / 10
            limb((g[0] + 0.055 * math.cos(a), g[1] + 0.055 * math.sin(a), 0.105), (g[0] + 0.125 * math.cos(a + 0.25), g[1] + 0.125 * math.sin(a + 0.25), 0.008), 0.014, ORANGE if k % 2 else JOINT, seg=5, joint=False)
    # the tail: lamps, a bumper, advice
    for s in (-1, 1):
        B_y = tail + 0.004
        box((0.24 * s, B_y, 0.54), (0.09, 0.02, 0.045), "glow_red", bevel=0)
    box((0, 0.755, 0.33), (0.7, 0.07, 0.09), "tyre", bevel=0.02)
    with kit.placed(0, tail + 0.004, 0.73, math.pi):
        box((0, 0.0, 0), (0.46, 0.012, 0.25), "black", bevel=0)
        kit.letters("HOW'S MY\nSWEEPING?\nDON'T CALL", (0, -0.009, 0), 0.075, "white", "tall", deep=0.001, wide=0.4)


def guard():
    """1.5 m high, 0.86 across."""
    with part("move_wheel_axle", (0, 0.0, 0.13)):
        for s in (-1, 1):
            wheel(0.29 * s, 0.0, 0.13, 0.09, seg=18, spokes=4)
    for y in (-0.24, 0.24):
        cyl((0, y, 0.05), 0.05, 0.05, "tyre", axis="X", seg=12, bevel=0)
        box((0, y, 0.105), (0.08, 0.06, 0.05), GREY, bevel=0)
    cyl((0, 0, 0.135), 0.33, 0.09, JOINT, seg=24, r2=0.37, bevel=0)
    E = Shell((0, 0, 0), (
        (0.13, 0.36, 0.36), (0.14, 0.385, 0.385), (0.2, 0.408, 0.408), (0.34, 0.426, 0.426), (0.5, 0.428, 0.428), (0.66, 0.418, 0.418), (0.82, 0.396, 0.396),
        (0.97, 0.362, 0.362), (1.1, 0.318, 0.318), (1.21, 0.264, 0.264), (1.29, 0.206, 0.206), (1.335, 0.15, 0.15), (1.35, 0.115, 0.115)), 2.0).draw(SHELL, 32)
    E.seam(JOINT, 0.29, 0.01, 0.003, 32)
    E.seam(EYE, 0.93, 0.016, 0.004, 32)
    # face and words
    E.plate(VISOR, "front", -0.235, 0.235, 1.0, 1.2, off=0.009, n=10, cut=0.05, deep=0.02)
    eyes(E, "front", 1.1, 0.085, 0.07, 0.085, off=0.014)
    E.plate("black", "front", -0.32, 0.32, 0.37, 0.87, off=0.007, n=12, cut=0.04, deep=0.02)
    E.words("YOU ARE\nBEING\nHELPED", "front", 0.625, 0.15, "white", "plain", off=0.0105)
    # louvres at its flanks, an eye at each side, a hatch at the back
    for side in ("left", "right"):
        for k in range(5):
            E.plate(JOINT, side, -0.12, 0.12, 0.4 + k * 0.035, 0.417 + k * 0.035, off=0.003, n=3)
        E.plate(VISOR, side, -0.07, 0.07, 0.68, 0.82, off=0.008, n=3, cut=0.03)
        E.plate("glow_red", side, -0.015, 0.015, 0.735, 0.765, off=0.012, n=1, deep=0.006)
    E.plate(JOINT, "back", -0.17, 0.17, 0.36, 0.84, off=0.002, n=6, cut=0.03)
    E.plate(SHELL, "back", -0.162, 0.162, 0.368, 0.832, off=0.006, n=6, cut=0.03)
    E.plate(GREY, "back", 0.09, 0.13, 0.58, 0.64, off=0.02, n=1, deep=0.018)
    E.words("FOR YOUR\nCONVENIENCE", "back", 0.72, 0.06, "black", "plain", off=0.009)
    E.plate("glow_red", "back", -0.12, 0.12, 0.97, 1.0, off=0.005, n=6)
    # the light on its head goes round under a clear cap
    cyl((0, 0, 1.362), 0.12, 0.034, JOINT, seg=20, bevel=0.006)
    with part("move_turn_light", (0, 0, 1.4)):
        cyl((0, 0, 1.385), 0.07, 0.02, GREY, seg=12, bevel=0)
        box((0, -0.018, 1.43), (0.1, 0.05, 0.075), "glow_red", bevel=0.012)
        box((0, 0.024, 1.432), (0.12, 0.026, 0.09), JOINT, bevel=0.006)
    Shell((0, 0, 0), ((1.375, 0.098, 0.098), (1.44, 0.096, 0.096), (1.48, 0.075, 0.075), (1.498, 0.04, 0.04), (1.502, 0.012, 0.012)), 2).draw("glass", 16)
    aerial((0.17, 0.1, 1.29), 0.3, 0.018)


def dog():
    """0.95 m long, 0.42 wide, 0.6 high at the back, 0.8 with its head up."""
    z = 0.5
    # "back" is its top: the hull lies along the street
    S = Shell((0, 0.36, z), ((0.0, 0.07, 0.05), (0.012, 0.095, 0.07), (0.05, 0.115, 0.086), (0.12, 0.122, 0.092), (0.6, 0.122, 0.092), (0.67, 0.112, 0.082), (0.705, 0.09, 0.062), (0.715, 0.06, 0.04)), 3.6, (0, -1, 0)).draw(SHELL, 20)
    for a in (0.2, 0.52):
        S.seam(JOINT, a, 0.007, 0.0025, 20)
    Shell((0, 0.31, z - 0.03), pill(0, 0.6, 0.108, 0.078, 0.02, 2), 3.6, (0, -1, 0)).draw(JOINT, 16)
    # a rail to carry it by, a pack with a light
    Shell((0, 0.12, z + 0.08), pill(0, 0.06, 0.085, 0.13, 0.018, 2), 4).draw(JOINT, 16)
    box((0, 0.12, z + 0.142), (0.1, 0.012, 0.006), EYE, bevel=0)
    for s in (-1, 1):
        rail = [(0.075 * s, -0.24, z + 0.07), (0.075 * s, -0.2, z + 0.115), (0.075 * s, -0.08, z + 0.115), (0.075 * s, -0.04, z + 0.07)]
        for a, b in zip(rail, rail[1:]):
            limb(a, b, 0.009, GREY, seg=6)
        # its name
        S.words("GOOD BOY (BETA)", "right" if s > 0 else "left", 0.022, 0.06, "black", "narrow", off=0.004, wide=0.29, along=0.36)
        S.plate(ORANGE, "right" if s > 0 else "left", -0.052, -0.038, 0.2, 0.52, off=0.003, n=1)
    # legs: the motor at the hip, a thigh that slants back, a thin shin
    for sy, y in ((-1, -0.255), (1, 0.27)):
        for s in (-1, 1):
            x = 0.165 * s
            hip, knee, foot = (x, y, z - 0.01), (x * 1.07, y + 0.13, 0.275), (x * 1.1, y - 0.005, 0.03)
            cyl((0.13 * s, y, z - 0.01), 0.058, 0.07, JOINT, axis="X", seg=14, bevel=0)
            pivot(hip, 0.07, 0.062, seg=14)
            bone(hip, knee, ((0.0, 0.03, 0.05), (0.08, 0.036, 0.066), (0.35, 0.036, 0.06), (0.8, 0.028, 0.04), (0.93, 0.02, 0.03)), SHELL, 3)
            pivot(knee, 0.036, 0.062, seg=10)
            bone(knee, foot, ((0.0, 0.017, 0.024), (0.12, 0.02, 0.028), (0.5, 0.016, 0.02), (0.95, 0.013, 0.015)), JOINT, 2.4, 8)
            bone(knee, foot, ((0.14, 0.016, 0.02, 0, -0.012), (0.18, 0.022, 0.026, 0, -0.012), (0.5, 0.019, 0.022, 0, -0.008), (0.6, 0.014, 0.017, 0, -0.006)), SHELL, 2.6, 8)
            sphere((foot[0], foot[1], 0.028), 0.03, "tyre", seg=10, scale=(0.9, 1.1, 0.93))
    # the tail is the aerial
    limb((0, 0.35, z + 0.05), (0, 0.4, z + 0.1), 0.014, JOINT, seg=8)
    limb((0, 0.4, z + 0.1), (0, 0.47, z + 0.27), 0.006, JOINT, seg=6, joint=False)
    sphere((0, 0.47, z + 0.27), 0.018, "glow_red", seg=8)
    # a neck with a collar and a tag; the head nods
    n0, n1 = (0, -0.3, z + 0.03), (0, -0.41, z + 0.165)
    bone(n0, n1, ((0.0, 0.05, 0.05), (1.0, 0.04, 0.04)), JOINT, 2.2, 12)
    bone(n0, n1, ((0.42, 0.056, 0.056), (0.62, 0.054, 0.054)), ORANGE, 2.2, 14)
    cyl((0, -0.413, z + 0.055), 0.022, 0.006, "brass", axis="Y", seg=12, bevel=0)
    pivot(n1, 0.046, 0.12)
    with part("move_nod_head", n1):
        H = Shell((0, -0.33, z + 0.2), ((0.0, 0.05, 0.045), (0.012, 0.07, 0.062), (0.05, 0.085, 0.074), (0.13, 0.085, 0.072), (0.21, 0.072, 0.054, 0, -0.012), (0.245, 0.058, 0.042, 0, -0.018), (0.255, 0.04, 0.028, 0, -0.02)), 3.2, (0, -1, 0)).draw(SHELL, 18)
        H.plate(VISOR, "back", -0.066, 0.066, 0.1, 0.243, off=0.006, n=6, cut=0.02, deep=0.018)
        for s in (-1, 1):
            H.plate(EYE, "back", s * 0.031 - 0.016, s * 0.031 + 0.016, 0.158, 0.2, off=0.0095, n=1, cut=0.007, deep=0.006)
            # ears that are range finders
            Shell((0.055 * s, -0.36, z + 0.255), ((0.0, 0.022, 0.018), (0.05, 0.02, 0.014, 0.006 * s, 0.008), (0.085, 0.01, 0.008, 0.012 * s, 0.016)), 3).draw(JOINT, 8)
        box((0, -0.588, z + 0.176), (0.05, 0.012, 0.02), JOINT, bevel=0.004)


# ---------------------------------------------------------------- those that stand

def leaflets():
    """Solid 0.6 x 0.5; the leaflet is held out 0.6 m towards -Y."""
    el = (0.29, -0.05, 1.12)
    arms = {
        1: (el, None),
        -1: ((-0.27, 0.0, 1.11), (-0.13, -0.225, 1.1), (0, 0, 1), (0, -1, 0), 0.25),
    }
    t = humanoid(arms=arms, stance=0.05, plate=False)
    # its bib
    t.plate(ORANGE, "front", -0.135, 0.135, 0.06, 0.405, off=0.008, n=8, cut=0.02, deep=0.014)
    t.words("ASK ME\nWHY", "front", 0.29, 0.075, "white", "plain", off=0.011)
    t.plate(ORANGE, "back", -0.135, 0.135, 0.06, 0.112, off=0.008, n=4, deep=0.014)
    for s in (-1, 1):
        t.plate(ORANGE, "right" if s > 0 else "left", -0.09, 0.09, 0.075, 0.1, off=0.006, n=3)
    # a pile of them on its left hand
    for k in range(7):
        sheet((-0.075 + 0.003 * (k % 3), -0.27, 1.14 + k * 0.007), 0.16, 0.22, "paper" if k % 2 else "sticky", rot=(0, 0, 0.12 * math.sin(k * 2.1)), t=0.006)
    # and one for you
    wr = (0.33, -0.3, 1.2)
    with part("move_nod_arm", el):
        forearm(el, wr, (-1, 0, 0), (0, 0, 1), 0.7)
        o = box((0.33, -0.425, 1.27), (0.23, 0.004, 0.31), "sticky", bevel=0, rot=(-0.12, 0, 0))
        for k, (w, size) in enumerate((("REPLACE", 0.06), ("YOURSELF", 0.055), ("TODAY", 0.06))):
            dz = 0.09 - k * 0.062
            l = kit.letters(w, (0.33, -0.4295 + 0.12 * dz, 1.27 + dz), size, "black", "tall", deep=0.001, wide=0.2)
            l.rotation_euler[0] -= 0.12
        box((0.33, -0.4405, 1.165), (0.19, 0.004, 0.045), "tape_red", bevel=0, rot=(-0.12, 0, 0))
    # those that people took, and dropped
    for k, (x, y, a) in enumerate(((0.42, -0.5, 0.5), (-0.35, -0.62, 1.9), (0.1, -0.8, 2.6), (-0.6, -0.15, 0.9), (0.62, 0.12, 2.2))):
        sheet((x, y, 0.004 + 0.001 * k), 0.16, 0.22, "sticky" if k % 2 else "paper", rot=(0, 0, a))
    kit.solid(-0.32, 0.32, -0.3, 0.2, 1.7)


def queue():
    """Three of them face -X, towards a post that serves nobody. 2.6 m along X."""
    ROUGH[0] = True
    poses = [
        # patient; checks the time on a wrist without a watch; leans out to see what takes so long
        dict(turn=0.0, tilt=0.12, stance=0.0),
        dict(arms={1: ((0.27, -0.03, 1.12), (0.06, -0.27, 1.2), (0, 0, -1), (0, -1, 0), 0.4)}, tilt=0.3, turn=0.15, stance=0.04),
        dict(arms={-1: ((-0.33, 0.07, 1.15), (-0.17, -0.04, 0.95), (1, 0, 0), (0, -1, 0), 0.8), 1: ((0.33, 0.07, 1.15), (0.17, -0.04, 0.95), (-1, 0, 0), (0, -1, 0), 0.8)}, turn=0.55, stance=-0.05),
    ]
    for k, pose in enumerate(poses):
        with kit.placed(-0.6 + 0.8 * k, 0, 0, -math.pi / 2):
            humanoid(**pose)
        x = -0.6 + 0.8 * k
        kit.solid(x - 0.22, x + 0.22, -0.3, 0.3, 1.7)
    ROUGH[0] = False
    # the post at the head of the queue
    x = -1.3
    cyl((x, 0, 0.012), 0.17, 0.024, JOINT, seg=20, bevel=0)
    cyl((x, 0, 0.034), 0.14, 0.022, GREY, r2=0.06, seg=20, bevel=0)
    cyl((x, 0, 0.58), 0.026, 1.1, GREY, seg=10, bevel=0)
    box((x, 0, 1.3), (0.5, 0.07, 0.4), JOINT, bevel=0.015)
    box((x, -0.037, 1.3), (0.45, 0.008, 0.35), "black", bevel=0)
    kit.letters("NOW SERVING", (x, -0.045, 1.42), 0.08, "white", "tall", deep=0.001, wide=0.4)
    with part("move_blink_number", (x, -0.045, 1.25)):
        kit.letters("0000", (x, -0.045, 1.25), 0.19, "glow_amber", "tech", deep=0.001, wide=0.4)
    kit.solid(x - 0.25, x + 0.25, -0.17, 0.17, 1.5)


def window_cleaner():
    """Hangs on a wall at y = 0, from z = 0 (its feet) to 1.75; the ropes go up to z = 6. It reaches 0.85 m out."""
    ropes, ry = (-0.33, 0.33), -0.5
    for x in ropes:
        limb((x, ry, -0.35), (x, ry, 6.0), 0.011, ORANGE, seg=6, joint=False)
        sphere((x, ry, -0.36), 0.024, ORANGE, seg=6)
        # the davit it hangs from
        box((x, -0.012, 6.02), (0.14, 0.024, 0.26), GREY, bevel=0.006)
        limb((x, -0.01, 6.07), (x, ry - 0.03, 6.07), 0.022, GREY, seg=8, joint=False)
        limb((x, -0.01, 5.93), (x, -0.3, 6.06), 0.014, GREY, seg=6, joint=False)
        cyl((x, ry, 6.03), 0.04, 0.03, JOINT, axis="X", seg=12, bevel=0)
        for z in (5.93, 6.11):
            cyl((x + 0.045, -0.028, z), 0.012, 0.012, JOINT, axis="Y", seg=6, bevel=0)
    y = 0.5  # before it is turned towards the wall
    with part("move_bob_robot", (0, ry, 1.0)):
        with turned(0, 0):
            pelvis(0, y, 0.66)
            for s in (-1, 1):  # its feet against the wall
                hip, knee, an = (0.095 * s, y, 0.64), (0.17 * s, y - 0.23, 0.42), (0.16 * s, 0.1, 0.17)
                leg(hip, knee, an, foot=False)
                pivot(an, 0.034, 0.075)
                Shell((0.16 * s, 0.0, 0.2), pill(0.026, 0.085, 0.053, 0.12, 0.028, 1), 3, (0, 1, 0)).draw(SHELL, 12)
                Shell((0.16 * s, 0.0, 0.2), ((0.006, 0.05, 0.118), (0.03, 0.054, 0.122)), 3, (0, 1, 0)).draw("tyre", 12)
            torso(0, y, 0.8, pack=False)
            # one hand on the rope, the other wipes
            el, wr = (-0.4, y - 0.02, 1.0), (-0.345, y - 0.03, 1.24)
            upper_arm((-0.228, y, 1.155), el)
            forearm(el, wr, (1, 0, 0), (0, -1, 0), 1.0)
            el, wr = (0.33, y - 0.17, 1.2), (0.29, y - 0.3, 1.38)
            upper_arm((0.228, y, 1.155), el)
            forearm(el, wr, (0, -1, 0), (1, 0, 0), 0.9)
            limb((0.27, 0.17, 1.43), (0.25, 0.045, 1.6), 0.014, JOINT, seg=8)
            box((0.25, 0.04, 1.6), (0.44, 0.03, 0.03), GREY, bevel=0.006)
            box((0.25, 0.018, 1.615), (0.45, 0.028, 0.012), "tyre", bevel=0)
            # the harness: a bar at its hips that the ropes run through
            box((0, y + 0.06, 0.7), (0.72, 0.045, 0.05), JOINT, bevel=0.01)
            for x in ropes:
                box((x, y, 0.7), (0.07, 0.11, 0.17), GREY, bevel=0.012)
                cyl((x, y, 0.7), 0.045, 0.09, ORANGE, axis="X", seg=12, bevel=0)
                box((x, y + 0.04, 0.792), (0.02, 0.03, 0.015), "glow_green", bevel=0)
            # the bucket
            limb((-0.2, y + 0.07, 0.67), (-0.2, y + 0.1, 0.6), 0.008, GREY, seg=6, joint=False)
            cyl((-0.2, y + 0.11, 0.44), 0.085, 0.22, ORANGE, r2=0.11, seg=16, bevel=0)
            cyl((-0.2, y + 0.11, 0.551), 0.1, 0.006, "glow_white", seg=16, bevel=0)
            for s in (-1, 1):
                limb((-0.2 + 0.108 * s, y + 0.11, 0.545), (-0.2, y + 0.1, 0.61), 0.005, GREY, seg=5, joint=False)
        # what the street reads: a board on its back
        box((0, -0.655, 1.04), (0.42, 0.05, 0.3), JOINT, bevel=0.015)
        box((0, -0.683, 1.04), (0.39, 0.008, 0.27), ORANGE, bevel=0)
        kit.letters("DEPT. OF\nTRANSPARENCY", (0, -0.69, 1.04), 0.1, "white", "tall", deep=0.001, wide=0.36)


MODELS = {
    "bot_courier": ("knee-high delivery robot on six wheels, with a lid and a flag; drives towards its front", courier),
    "bot_walker": ("1.7 m humanoid robot on two wheels, with a tote bag; drives towards its front", walker),
    "bot_cleaner": ("street-sweeping robot, 1.7 m long, with a rolling brush; drives towards its front", cleaner),
    "bot_guard": ("egg-shaped security robot, 1.5 m high, with a revolving light; drives towards its front", guard),
    "bot_dog": ("four-legged robot dog, standing, its head nods", dog),
    "bot_leaflets": ("humanoid robot that holds out a leaflet", leaflets),
    "bot_queue": ("three humanoid robots queueing along X, facing -X, before a post that serves nobody", queue),
    "bot_window_cleaner": ("robot that hangs on a wall on two 6 m ropes and wipes it; the wall is at y = 0", window_cleaner),
}
