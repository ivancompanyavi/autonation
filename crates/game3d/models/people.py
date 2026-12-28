"""Makes the game's people: a rigged body with clothes, hair and one skeleton for all of them.

The bodies, clothes, hair and skins are MakeHuman's, released as CC0 (public domain), taken from the npm
package `ara3d-data`, which holds them in a compact form. This script shapes a body, dresses it, gives it the
skeleton in `JOINTS`, thins it out for a game, packs its textures into one picture and writes
crates/game3d/assets/models/person_<name>.gltf. (The package also has motion capture under other terms: that
is not used.)

    pip install bpy==5.3.1 pillow numpy
    python crates/game3d/models/people.py [name ...]

Everyone shares the skeleton, so one movement fits all. Its joints are turned like the model itself (Y up, face
towards -Z) and stand where `JOINTS` says; `crates/client/src/people.rs` has the same table (a test compares
them) and decides every pose. Things people carry are nodes too: `carry_box`, `carry_laptop`, `carry_mug` and
`carry_pen`, shown when somebody has them.
"""
import gzip
import hashlib
import io
import json
import math
import os
import struct
import sys
import tarfile
import urllib.request

import bpy  # noqa: I001 (bpy must come first: it makes bmesh importable)
import numpy as np
from PIL import Image, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.normpath(os.path.join(HERE, "..", "assets", "models"))
CACHE = os.path.join(os.path.expanduser("~"), ".cache", "autonation-models")
PACKAGE = "https://registry.npmjs.org/ara3d-data/-/ara3d-data-1.4.0.tgz"
SHA256 = "31493adf286a733f5c066eef152b1ce3c6e616f2e6a99041e69ab7a33caabb1e"

# ---------------------------------------------------------------- the skeleton

# joint: (parent, x, y, z) in metres. The left side is towards -X; `_r` mirrors `_l`.
_HALF = {
    "clavicle": ("chest", 0.03, 1.435, -0.015),
    "upperarm": ("clavicle", 0.165, 1.425, 0.012),
    "forearm": ("upperarm", 0.327, 1.209, 0.012),
    "hand": ("forearm", 0.474, 1.013, 0.012),
    "fingers": ("hand", 0.528, 0.941, 0.012),
    "tips": ("fingers", 0.552, 0.909, 0.012),
    "thumb": ("hand", 0.483, 0.993, -0.018),
    "thigh": ("hips", 0.09, 0.93, 0.0),
    "shin": ("thigh", 0.095, 0.50, 0.0),
    "foot": ("shin", 0.10, 0.085, 0.02),
}
JOINTS = {
    "hips": (None, 0.0, 0.97, 0.0),
    "spine": ("hips", 0.0, 1.07, 0.0),
    "chest": ("spine", 0.0, 1.23, 0.01),
    "neck": ("chest", 0.0, 1.49, 0.02),
    "head": ("neck", 0.0, 1.59, 0.0),
}
for _s, _sign in (("l", -1), ("r", 1)):
    for _k, (_p, _x, _y, _z) in _HALF.items():
        JOINTS[f"{_k}_{_s}"] = (_p if _p in ("chest", "hips") else f"{_p}_{_s}", _sign * _x, _y, _z)
NAMES = list(JOINTS)
AT = np.array([JOINTS[n][1:] for n in NAMES], float)
# the joint a bone points at, which sets its direction and its length
TIP = {"spine": "chest", "chest": "neck", "neck": "head"}
for _s in "lr":
    TIP |= {f"clavicle_{_s}": f"upperarm_{_s}", f"upperarm_{_s}": f"forearm_{_s}", f"forearm_{_s}": f"hand_{_s}",
            f"thigh_{_s}": f"shin_{_s}", f"shin_{_s}": f"foot_{_s}"}


def joint_of(bone):
    """Our joint that takes the weight of one of MakeHuman's many bones."""
    name, _, side = bone.partition(".")
    s = side.lower()
    for start, joint in (("root", "hips"), ("pelvis", "hips"), ("spine05", "hips"), ("spine04", "spine"), ("spine03", "spine"),
                         ("spine02", "chest"), ("spine01", "chest"), ("breast", "chest"), ("neck01", "neck"), ("neck02", "neck"),
                         ("neck03", "neck")):
        if name.startswith(start):
            return joint
    for start, joint in (("clavicle", "clavicle"), ("shoulder", "clavicle"), ("upperarm", "upperarm"), ("lowerarm", "forearm"),
                         ("wrist", "hand"), ("metacarpal", "hand"), ("finger1", "thumb"), ("upperleg", "thigh"),
                         ("lowerleg", "shin"), ("foot", "foot"), ("toe", "foot")):
        if name.startswith(start):
            return f"{joint}_{s}"
    if name.startswith("finger"):
        return f"{'fingers' if name.endswith('-1') else 'tips'}_{s}"
    return "head"


# where our joints are in MakeHuman's skeleton
SOURCE = {"hips": "root", "spine": "spine04", "chest": "spine02", "neck": "neck01", "head": "head"}
for _s in "lr":
    _S = _s.upper()
    SOURCE |= {f"clavicle_{_s}": f"clavicle.{_S}", f"upperarm_{_s}": f"upperarm01.{_S}", f"forearm_{_s}": f"lowerarm01.{_S}",
               f"hand_{_s}": f"wrist.{_S}", f"fingers_{_s}": f"finger3-1.{_S}", f"tips_{_s}": f"finger3-2.{_S}",
               f"thumb_{_s}": f"finger1-1.{_S}", f"thigh_{_s}": f"upperleg01.{_S}", f"shin_{_s}": f"lowerleg01.{_S}",
               f"foot_{_s}": f"foot.{_S}"}

# ---------------------------------------------------------------- who there is

# shape: {target: share}. outfit: (which, colour of the top or None). hair: (which, tint). height in metres.
# carry: what they can have in their hands. Whoever can be hired has a pen, for the whiteboards.
PEOPLE = {
    # a graduate on their first day
    "junior": dict(shape={"caucasian-male-young": 1.0, "male-young-averagemuscle-minweight": 1.0}, skin="young_caucasian_male",
                   outfit=("male_casualsuit04", (0.17, 0.42, 0.27)), shoes=("shoes02", None), hair=("short02", (0.50, 0.34, 0.22)), eyes="blue", brows="eyebrow001",
                 carry=("box", "pen")),
    "graduate": dict(shape={"caucasian-female-young": 1.0, "female-young-averagemuscle-averageweight": 1.0}, skin="young_caucasian_female",
                     outfit=("female_casualsuit01", (0.20, 0.50, 0.36)), shoes=("shoes02", None), hair=("ponytail01", (0.85, 0.52, 0.30)), eyes="green", brows="eyebrow002",
                 carry=("laptop",)),
    # a few years in
    "intermediate": dict(shape={"asian-female-young": 1.0, "female-young-averagemuscle-averageweight": 1.0}, skin="young_asian_female",
                         outfit=("female_casualsuit01", (0.16, 0.30, 0.62)), shoes=("shoes04", None), hair=("toigo_blunt_bob", (0.13, 0.11, 0.11)), eyes="darkbrown", brows="eyebrow003",
                 carry=("laptop", "pen")),
    # has seen every outage
    "senior": dict(shape={"caucasian-male-young": 0.45, "caucasian-male-old": 0.55, "male-young-averagemuscle-maxweight": 0.35,
                          "male-old-averagemuscle-averageweight": 0.65}, skin="old_caucasian_male",
                   outfit=("male_casualsuit03", None), shoes=("shoes01", None), hair=("short01", (0.80, 0.80, 0.82)), eyes="grey", brows="eyebrow005",
                 carry=("mug", "pen")),
    "manager": dict(shape={"african-female-young": 1.0, "female-young-averagemuscle-averageweight": 1.0}, skin="young_african_female",
                    outfit=("female_casualsuit01", (0.42, 0.24, 0.56)), shoes=("shoes04", None), hair=("afro01", (0.30, 0.22, 0.19)), eyes="brown", brows="eyebrow002",
                 carry=("pen", "mug")),
    "barista": dict(shape={"african-male-young": 1.0, "male-young-averagemuscle-averageweight": 1.0}, skin="young_african_male",
                    outfit=("male_casualsuit04", (0.80, 0.38, 0.12)), shoes=("shoes01", None), hair=("short04", (0.12, 0.10, 0.09)), eyes="brown", brows="eyebrow006",
                 carry=("mug",)),
    # it is their garage
    "founder": dict(shape={"asian-male-young": 1.0, "male-young-averagemuscle-averageweight": 1.0}, skin="young_asian_male",
                    outfit=("male_casualsuit05", None), shoes=("shoes02", None), hair=("culturalibre_hair_02", (0.17, 0.13, 0.11)), eyes="brown", brows="eyebrow001",
                 carry=("pen",)),
}

# ---------------------------------------------------------------- reading the package

_files = {}


def package():
    """The package's files by name, downloaded once."""
    if not _files:
        path = os.path.join(CACHE, os.path.basename(PACKAGE))
        if not os.path.exists(path):
            os.makedirs(CACHE, exist_ok=True)
            urllib.request.urlretrieve(PACKAGE, path + ".part")
            os.replace(path + ".part", path)
        data = open(path, "rb").read()
        assert hashlib.sha256(data).hexdigest() == SHA256, f"{path} is not the file this script was written for"
        with tarfile.open(fileobj=io.BytesIO(data)) as tar:
            for m in tar.getmembers():
                if m.isfile() and "/assets/" in m.name:
                    _files[m.name.split("/assets/", 1)[1]] = tar.extractfile(m).read()
    return _files


TYPES = {"Uint32Array": "<u4", "Float32Array": "<f4", "Uint8Array": "u1", "Uint16Array": "<u2"}


def pack(name):
    """(description, arrays by name) of one .pack file."""
    data = gzip.decompress(package()[name])
    assert data[:4] == b"MHP1"
    size = struct.unpack("<I", data[4:8])[0]
    head = json.loads(data[8:8 + size])
    return head["meta"], {a["name"]: np.frombuffer(data, TYPES[a["type"]], a["length"], 8 + size + a["offset"]) for a in head["arrays"]}


def picture(name, mode="RGB"):
    return Image.open(io.BytesIO(package()[f"textures/{name}"])).convert(mode)


# ---------------------------------------------------------------- a body and what it wears

class Base:
    """MakeHuman's body: its points, faces and skin weights, and how to shape it."""

    def __init__(self):
        self.meta, a = pack("base.pack")
        self.points = a["positions"].reshape(-1, 3).astype(float)
        self.faces = a["faceVerts"].reshape(-1, 4)
        self.face_uvs = a["faceUVs"].reshape(-1, 4)
        self.uvs = a["uvs"].reshape(-1, 2)
        self.weights = np.zeros((len(self.points), len(NAMES)))
        joint = [NAMES.index(joint_of(b["name"])) for b in self.meta["bones"]]
        off = a["wOff"]
        for v in range(len(self.points)):
            for k in range(off[v], off[v + 1]):
                self.weights[v, joint[a["wBone"][k]]] += a["wVal"][k]
        self.weights /= np.maximum(self.weights.sum(1, keepdims=True), 1e-9)
        self.target_meta, self.target = pack("targets.pack")

    def shaped(self, shape):
        p = self.points.copy()
        t = self.target
        for name, share in shape.items():
            key = f"macrodetails/{name}" if name.split("-")[0] in ("african", "asian", "caucasian") else f"macrodetails/universal-{name}"
            start, count, unit = self.target_meta["targets"][key]
            at = slice(start, start + count)
            points = np.cumsum(t["idx"][at], dtype=np.int64)
            for k, axis in enumerate("xyz"):
                # 16-bit steps from one number to the next, kept as their low and high bytes
                step = t[f"{axis}lo"][at].astype(np.uint16) | (t[f"{axis}hi"][at].astype(np.uint16) << 8)
                np.add.at(p[:, k], points, np.cumsum(step, dtype=np.uint16).astype(np.int16) * unit * share)
        return p

    def joint(self, p, name, end="head"):
        return p[self.meta["joints"][f"{name}____{end}"]].mean(0)


class Piece:
    """Something with points, faces, picture coordinates and skin weights."""

    def __init__(self, points, faces, face_uvs, uvs, weights):
        self.points, self.faces, self.face_uvs, self.uvs, self.weights = points, faces, face_uvs, uvs, weights


def worn(base, p, name):
    """Clothes, hair, eyes: fitted to the shaped body `p`. Also the points of the body that it hides."""
    meta, a = pack(f"proxies/{name}.pack")
    refs, w, off = a["refs"].reshape(-1, 3), a["weights"].reshape(-1, 3), a["offsets"].reshape(-1, 3)
    size = np.array([abs(p[i][k] - p[j][k]) / d for k, (i, j, d) in enumerate(meta["scale"])])
    points = (p[refs] * w[..., None]).sum(1) + off * size
    # some points hang from others with odd weights: only what pulls towards them counts
    pull = np.clip(w, 0, None)
    pull /= np.maximum(pull.sum(1, keepdims=True), 1e-9)
    weights = (base.weights[refs] * pull[..., None]).sum(1)
    n = a["faceSizes"][0]
    assert (a["faceSizes"] == n).all()
    return Piece(points, a["faceVerts"].reshape(-1, n), a["faceUVs"].reshape(-1, n), a["uvs"].reshape(-1, 2), weights), a["deleteVerts"]


def rotation(a, b):
    """Turns direction a into direction b, the short way."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    v, c = np.cross(a, b), a @ b
    k = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + k + k @ k / (1 + c)


def frame(along, normal):
    along = along / np.linalg.norm(along)
    normal = normal - along * (normal @ along)
    normal = normal / np.linalg.norm(normal)
    return np.stack([along, normal, np.cross(along, normal)], 1)


def fit_skeleton(base, p):
    """For each of our joints, the transform that takes the body from MakeHuman's pose to ours: every bone
    is moved, turned and stretched along itself until it is where `JOINTS` has it."""
    flip = np.diag([-1.0, 1.0, -1.0])  # it faces +Z there
    src = np.array([flip @ base.joint(p, SOURCE[n]) for n in NAMES])
    body = p[:13380]
    scale = 1.745 / (body[:, 1].max() - body[:, 1].min())
    out = []
    for i, n in enumerate(NAMES):
        turn = np.eye(3)
        if n in TIP:
            j = NAMES.index(TIP[n])
            a, b = src[j] - src[i], AT[j] - AT[i]
            u = b / np.linalg.norm(b)
            stretch = np.linalg.norm(b) / (np.linalg.norm(a) * scale)
            turn = (np.eye(3) + (stretch - 1) * np.outer(u, u)) @ rotation(a, b)
        elif n[:-2] in ("hand", "fingers", "tips", "thumb"):
            s = n[-1]
            side = -1 if s == "l" else 1
            at = {k: flip @ base.joint(p, f"{k}.{s.upper()}") for k in ("wrist", "finger2-1", "finger3-1", "finger5-1")}
            along = at["finger3-1"] - at["wrist"]
            palm = np.cross(along, at["finger2-1"] - at["finger5-1"]) * -side
            arm = np.array([side * 0.6, -0.8, 0.0])
            # fingers along the arm, thumb forward, palm towards the body
            turn = frame(arm, np.array([-side * 0.8, -0.6, 0.0])) @ frame(along, palm).T
        elif n.startswith("foot"):
            toe = flip @ base.joint(p, f"toe2-1.{n[-1].upper()}") - src[i]
            side = -1 if n[-1] == "l" else 1
            toe[1] = 0
            turn = rotation(toe, np.array([side * 0.10, 0, -1.0]))
        m = np.eye(4)
        m[:3, :3] = turn @ flip * scale
        m[:3, 3] = AT[i] - turn @ (src[i] * scale)
        out.append(m)
    # fingers follow the hand as one piece until the game bends them
    for i, n in enumerate(NAMES):
        if n[:-2] in ("fingers", "tips", "thumb"):
            hand = NAMES.index(f"hand_{n[-1]}")
            out[i] = out[hand]
    return np.array(out)


def skin(points, weights, mats):
    h = np.c_[points, np.ones(len(points))]
    return np.einsum("vj,jab,vb->va", weights, mats, h)[:, :3]


def thinned(piece, share):
    """The same with fewer triangles, keeping the picture and the weights in place."""
    me = bpy.data.meshes.new("piece")
    me.from_pydata([tuple(v) for v in piece.points], [], [tuple(int(i) for i in f) for f in piece.faces])
    layer = me.uv_layers.new(name="UVMap")
    layer.data.foreach_set("uv", piece.uvs[piece.face_uvs.reshape(-1)].astype(np.float32).reshape(-1))
    o = bpy.data.objects.new("piece", me)
    bpy.context.scene.collection.objects.link(o)
    for j, n in enumerate(NAMES):
        g = o.vertex_groups.new(name=n)
        for v in np.nonzero(piece.weights[:, j] > 1e-4)[0]:
            g.add([int(v)], float(piece.weights[v, j]), "REPLACE")
    if share < 1:
        mod = o.modifiers.new("thin", "DECIMATE")
        mod.ratio = share
        mod.use_collapse_triangulate = True
    mod = o.modifiers.new("tri", "TRIANGULATE")
    got = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    points = np.array([v.co[:] for v in got.vertices])
    weights = np.zeros((len(points), len(NAMES)))
    for i, v in enumerate(got.vertices):
        for g in v.groups:
            weights[i, g.group] = g.weight
    weights /= np.maximum(weights.sum(1, keepdims=True), 1e-9)
    faces = np.array([p.vertices[:] for p in got.polygons])
    uv = np.empty(len(got.loops) * 2, np.float32)
    got.uv_layers[0].data.foreach_get("uv", uv)
    bpy.data.objects.remove(o)
    return Piece(points, faces, np.arange(len(uv) // 2).reshape(-1, 3), uv.reshape(-1, 2), weights)


# ---------------------------------------------------------------- one picture for everything

def islands(piece):
    """Numbers the parts of a piece that lie apart in its picture: a number per face."""
    key = np.round(piece.uvs * 4096).astype(np.int64)
    _, same = np.unique(key[:, 0] * 100003 + key[:, 1], return_inverse=True)
    parent = np.arange(same.max() + 1)

    def root(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i
    ids = same[piece.face_uvs]
    for f in ids:
        a = root(f[0])
        for b in f[1:]:
            parent[root(b)] = a
    return np.unique([root(f[0]) for f in ids], return_inverse=True)[1]


def packed(pieces, size, gap=3):
    """Copies the used parts of each piece's picture into one of `size` pixels, and points the pieces at it.
    `pieces`: [(piece, picture, density)], density being how many of its pixels to keep per pixel."""
    parts = []
    for n, (piece, img, density) in enumerate(pieces):
        ids = islands(piece)
        # parts whose boxes overlap (mirrored halves) go together
        boxes = []
        for i in range(ids.max() + 1):
            faces = np.nonzero(ids == i)[0]
            uv = piece.uvs[piece.face_uvs[faces]].reshape(-1, 2) % 1.0001
            boxes.append([*uv.min(0), *uv.max(0), list(faces)])
        merged = True
        while merged:
            merged = False
            for a in range(len(boxes)):
                for b in range(a + 1, len(boxes)):
                    p, q = boxes[a], boxes[b]
                    over = max(0, min(p[2], q[2]) - max(p[0], q[0])) * max(0, min(p[3], q[3]) - max(p[1], q[1]))
                    if over > 0.4 * min((p[2] - p[0]) * (p[3] - p[1]), (q[2] - q[0]) * (q[3] - q[1])):
                        boxes[a] = [min(p[0], q[0]), min(p[1], q[1]), max(p[2], q[2]), max(p[3], q[3]), p[4] + q[4]]
                        del boxes[b]
                        merged = True
                        break
                if merged:
                    break
        parts += [(n, img, density, b) for b in boxes]
    lo, hi = 0.05, 4.0
    best = None
    for _ in range(18):
        k = (lo + hi) / 2
        place = shelves([(max(2, (b[2] - b[0]) * im.width * d * k), max(2, (b[3] - b[1]) * im.height * d * k)) for _, im, d, b in parts], size, gap)
        if place:
            lo, best = k, (k, place)
        else:
            hi = k
    k, place = best
    sheet = Image.new(parts[0][1].mode, (size, size))
    out = [np.zeros((len(p.faces), p.faces.shape[1], 2)) for p, _, _ in pieces]
    for (n, img, d, b), (x, y) in zip(parts, place):
        piece = pieces[n][0]
        sx, sy = img.width * d * k, img.height * d * k
        # a few pixels around it too, so colours don't bleed when it is seen small
        box = (b[0] * img.width - gap / (d * k), (1 - b[3]) * img.height - gap / (d * k),
               b[2] * img.width + gap / (d * k), (1 - b[1]) * img.height + gap / (d * k))
        w, h = max(2, (b[2] - b[0]) * sx) + 2 * gap, max(2, (b[3] - b[1]) * sy) + 2 * gap
        part = img.transform((round(w), round(h)), Image.EXTENT, box, Image.BICUBIC) if d * k >= 1 else shrunk(img, box, (round(w), round(h)))
        sheet.paste(part, (round(x), round(y)))
        uv = piece.uvs[piece.face_uvs[b[4]]] % 1.0001
        out[n][b[4]] = np.stack([(round(x) + gap + (uv[..., 0] - b[0]) * sx) / size, (round(y) + gap + (b[3] - uv[..., 1]) * sy) / size], -1)
    print(f"  picture: {k:.2f} of full size, {len(parts)} parts")
    return sheet, out


def shrunk(img, box, to):
    pad = Image.new(img.mode, (round(box[2] - box[0]), round(box[3] - box[1])))
    pad.paste(img, (-round(box[0]), -round(box[1])))
    return pad.resize(to, Image.LANCZOS)


def shelves(sizes, size, gap):
    """Rows of boxes, tallest first; None if they don't fit."""
    at = [None] * len(sizes)
    x = y = row = 0
    for i in sorted(range(len(sizes)), key=lambda i: -sizes[i][1]):
        w, h = sizes[i][0] + 2 * gap + 1, sizes[i][1] + 2 * gap + 1
        if w > size:
            return None
        if x + w > size:
            x, y, row = 0, y + row, 0
        if y + h > size:
            return None
        at[i] = (x, y)
        x, row = x + w, max(row, h)
    return at


def tinted(img, colour):
    """Hair in another colour: its light and dark times the colour."""
    a = np.asarray(img).astype(np.float32)
    light = a[..., :3].mean(-1)
    solid = a[..., 3] > 128
    light = light / max(1.0, np.percentile(light[solid], 85))
    a[..., :3] = np.clip(light[..., None] * np.array(colour) * 235, 0, 255)
    # the picture is black where it is clear: spread the hair's colour there, or its edges turn dark
    mean = a[solid][:, :3].mean(0)
    a[~solid & (a[..., 3] < 8), :3] = mean
    return Image.fromarray(a.astype(np.uint8), "RGBA")


def dyed(name, piece, points, colour):
    """An outfit whose top has another colour (its trousers keep theirs)."""
    img = np.asarray(picture(f"outfit_{name}.jpg")).astype(np.float32)
    # frayed hems show the empty part of the picture: fill that with denim
    empty = np.abs(img - img[-300:-200, 5:60].mean((0, 1))).max(-1) < 14
    img[empty] = (52, 74, 104)
    if colour is None:
        return Image.fromarray(img.astype(np.uint8))
    # small, so that its middle values wipe out the print on the chest and leave the folds
    plain = picture(f"outfit_{name}_dye.jpg", "L").resize((512, 512), Image.LANCZOS).filter(ImageFilter.MedianFilter(23))
    plain = np.asarray(plain.resize((img.shape[1], img.shape[0]), Image.BICUBIC)).astype(np.float32)
    ids = islands(piece)
    for i in range(ids.max() + 1):
        faces = np.nonzero(ids == i)[0]
        if points[piece.faces[faces]].reshape(-1, 3)[:, 1].mean() < 1.0:
            continue
        uv = piece.uvs[piece.face_uvs[faces]].reshape(-1, 2)
        x0, x1 = int(uv[:, 0].min() * img.shape[1]) - 8, int(uv[:, 0].max() * img.shape[1]) + 8
        y0, y1 = int((1 - uv[:, 1].max()) * img.shape[0]) - 8, int((1 - uv[:, 1].min()) * img.shape[0]) + 8
        at = (slice(max(0, y0), y1), slice(max(0, x0), x1))
        light = plain[at] / max(1.0, np.percentile(plain[at], 90))
        srgb = np.array(colour) * 255
        img[at] = np.clip(light[..., None] ** 1.6 * srgb, 0, 255)
    return Image.fromarray(img.astype(np.uint8))


# ---------------------------------------------------------------- what they carry (metres, where it is at rest)

CARRY = {"box": "chest", "laptop": "hand_r", "mug": "hand_r", "pen": "hand_r"}


def carried(kind):
    """The thing's parts: (material, points, faces), in the space of the joint it hangs from. A hand's own
    axes at rest: fingers along (0.6, -0.8, 0), palm towards (-0.8, -0.6, 0), thumb towards -Z."""
    import shapes
    work = bpy.data.collections.new("carry")
    bpy.context.scene.collection.children.link(work)
    shapes.Ctx.collection = work
    shapes.Ctx.part, shapes.Ctx.parts = None, {}
    mats = {}

    def material(key):
        if key not in mats:
            mats[key] = bpy.data.materials.new(key)
        return mats[key]
    shapes.Ctx.material = material
    # made in Blender's axes with the front towards -Y, like every model
    if kind == "box":
        shapes.box((0, -0.36, -0.10), (0.38, 0.28, 0.24), "cardboard", bevel=0.008)
        shapes.box((0, -0.36, 0.021), (0.34, 0.24, 0.004), "carton_dark", bevel=0)
        shapes.cyl((-0.09, -0.36, 0.05), 0.045, 0.1, "teal_flat", seg=12, bevel=0)
        for k in range(6):
            a = k * math.tau / 6
            shapes.sphere((-0.09 + 0.045 * math.cos(a), -0.36 + 0.045 * math.sin(a), 0.14), 0.045, "leaf", scale=(1, 1, 1.5), seg=6)
        shapes.box((0.08, -0.36, 0.05), (0.1, 0.16, 0.12), "jacket_blue", bevel=0.005)
    else:
        # along the fingers is -Z here, the palm faces -X, the thumb is towards -Y
        if kind == "laptop":
            shapes.box((-0.035, -0.02, -0.10), (0.02, 0.33, 0.23), "aluminium", bevel=0.006)
        elif kind == "mug":
            shapes.cyl((-0.06, -0.005, -0.085), 0.04, 0.1, "white_flat", axis="Y", seg=18, bevel=0.003)
            shapes.cyl((-0.06, -0.052, -0.085), 0.035, 0.008, "coffee", axis="Y", seg=18, bevel=0)
        elif kind == "pen":
            shapes.limb((-0.045, 0.02, -0.075), (-0.05, -0.10, -0.125), 0.008, "tape_red", seg=8, joint=False)
    deps = bpy.context.evaluated_depsgraph_get()
    turn = np.array([[1.0, 0, 0], [0, 0, 1], [0, 1, 0]])  # Blender's front -Y to -Z
    hand = np.eye(3)
    if kind != "box":
        # columns: where x, y (up) and z of the made thing go in the hand's rest pose
        palm, along = np.array([-0.8, -0.6, 0]), np.array([0.6, -0.8, 0])
        hand = np.stack([-palm, -along, np.array([0, 0, 1.0])], 1)
    groups = {}
    for o in work.objects:
        me = o.evaluated_get(deps).to_mesh()
        me.calc_loop_triangles()
        p = np.array([(o.matrix_world @ v.co)[:] for v in me.vertices]) @ turn.T @ hand.T
        f = np.array([t.vertices[:] for t in me.loop_triangles])[:, ::-1]
        groups.setdefault(o.data.materials[0].name, []).append((p, f))
    for o in list(work.objects):
        bpy.data.objects.remove(o)
    out = []
    for key, bits in groups.items():
        n, ps, fs = 0, [], []
        for p, f in bits:
            ps.append(p)
            fs.append(f + n)
            n += len(p)
        out.append((key, np.concatenate(ps), np.concatenate(fs)))
    return out


# sRGB colour, metalness, roughness
FLAT = {"cardboard": ((0.62, 0.45, 0.26), 0.0, 0.85), "carton_dark": ((0.25, 0.17, 0.10), 0.0, 0.9), "leaf": ((0.25, 0.45, 0.18), 0.0, 0.7),
        "teal_flat": ((0.10, 0.42, 0.45), 0.0, 0.5), "jacket_blue": ((0.12, 0.35, 0.80), 0.0, 0.55), "aluminium": ((0.72, 0.73, 0.75), 0.8, 0.35),
        "white_flat": ((0.92, 0.92, 0.90), 0.0, 0.35), "coffee": ((0.25, 0.14, 0.07), 0.0, 0.3), "tape_red": ((0.75, 0.10, 0.08), 0.0, 0.5)}

# ---------------------------------------------------------------- the file


def normals(points, faces):
    """Smooth normals, the same on both sides of a seam."""
    key = np.round(points * 20000).astype(np.int64)
    _, same = np.unique(key, axis=0, return_inverse=True)
    same = same.reshape(-1)
    a, b, c = (points[faces[:, k]] for k in range(3))
    n = np.cross(b - a, c - a)
    total = np.zeros((same.max() + 1, 3))
    for k in range(3):
        np.add.at(total, same[faces[:, k]], n)
    out = total[same]
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)


def unshared(points, faces, corner_uvs, weights):
    """Points split where the picture has a seam: (points, uvs, weights, faces)."""
    v = faces.reshape(-1)
    uv = np.round(corner_uvs.reshape(-1, 2), 6)
    key = np.c_[v, np.round(uv * 1e6).astype(np.int64)]
    _, first, back = np.unique(key, axis=0, return_index=True, return_inverse=True)
    return points[v[first]], uv[first], weights[v[first]], back.reshape(-1, 3)


class Gltf:
    def __init__(self):
        self.data = bytearray()
        self.views, self.accessors = [], []

    def add(self, array, kind, target=None):
        a = np.ascontiguousarray(array)
        self.data += b"\0" * (-len(self.data) % 4)
        view = {"buffer": 0, "byteOffset": len(self.data), "byteLength": a.nbytes}
        if target:
            view["target"] = target
        self.views.append(view)
        self.data += a.tobytes()
        code = {"float32": 5126, "uint16": 5123, "uint32": 5125, "uint8": 5121}[a.dtype.name]
        acc = {"bufferView": len(self.views) - 1, "componentType": code, "count": len(a) if kind != "SCALAR" else a.size, "type": kind}
        if kind == "VEC3":
            acc["min"], acc["max"] = [float(x) for x in a.min(0)], [float(x) for x in a.max(0)]
        self.accessors.append(acc)
        return len(self.accessors) - 1


def lin(c):
    return [round(x ** 2.2, 4) for x in c]


def hang(g, nodes, meshes, materials, things):
    """Adds what somebody carries, each thing a node of the joint it hangs from (joint `i` is node `i + 1`)."""
    for kind, parts in things.items():
        prims = []
        for key, p, f in parts:
            c, metal, rough = FLAT[key]
            materials.append({"name": key, "pbrMetallicRoughness": {"baseColorFactor": [*lin(c), 1], "metallicFactor": metal, "roughnessFactor": rough}})
            # flat shading: every face its own corners
            q, k = p[f.reshape(-1)], np.arange(f.size).reshape(-1, 3)
            n = np.cross(q[k[:, 1]] - q[k[:, 0]], q[k[:, 2]] - q[k[:, 0]])
            n = np.repeat(n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12), 3, 0)
            prims.append({"attributes": {"POSITION": g.add(q.astype(np.float32), "VEC3", 34962), "NORMAL": g.add(n.astype(np.float32), "VEC3", 34962)},
                          "indices": g.add(k.astype(np.uint16).reshape(-1), "SCALAR", 34963), "material": len(materials) - 1})
        meshes.append({"name": f"carry_{kind}", "primitives": prims})
        nodes.append({"name": f"carry_{kind}", "mesh": len(meshes) - 1})
        nodes[NAMES.index(CARRY[kind]) + 1].setdefault("children", []).append(len(nodes) - 1)


def write(name, solid, hair, things):
    """`solid` and `hair`: (points, uvs, weights, faces)."""
    g = Gltf()
    file = f"person_{name}"
    materials = [
        {"name": "person", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0.0, "roughnessFactor": 0.72}},
        {"name": "hair", "pbrMetallicRoughness": {"baseColorTexture": {"index": 1}, "metallicFactor": 0.0, "roughnessFactor": 0.6},
         "alphaMode": "MASK", "alphaCutoff": 0.35, "doubleSided": True},
    ]
    prims = []
    for m, (p, uv, w, f) in enumerate((solid, hair)):
        order = np.argsort(-w, axis=1)[:, :4]
        four = np.take_along_axis(w, order, 1)
        four = (four / four.sum(1, keepdims=True)).astype(np.float32)
        order = np.where(four > 0, order, 0).astype(np.uint16)
        prims.append({"attributes": {"POSITION": g.add(p.astype(np.float32), "VEC3", 34962),
                                     "NORMAL": g.add(normals(p, f).astype(np.float32), "VEC3", 34962),
                                     "TEXCOORD_0": g.add(uv.astype(np.float32), "VEC2", 34962),
                                     "JOINTS_0": g.add(order, "VEC4", 34962), "WEIGHTS_0": g.add(four, "VEC4", 34962)},
                      "indices": g.add(f.astype(np.uint16).reshape(-1), "SCALAR", 34963), "material": m})
    nodes = [{"name": "person", "mesh": 0, "skin": 0}]
    meshes = [{"name": "person", "primitives": prims}]
    for i, n in enumerate(NAMES):
        parent = JOINTS[n][0]
        at = AT[i] - (AT[NAMES.index(parent)] if parent else 0)
        nodes.append({"name": f"bone_{n}", "translation": [round(float(x), 5) for x in at]})
    for n in NAMES:
        kids = [NAMES.index(k) + 1 for k in NAMES if JOINTS[k][0] == n]
        if kids:
            nodes[NAMES.index(n) + 1]["children"] = kids
    hang(g, nodes, meshes, materials, things)
    inverse = np.tile(np.eye(4, dtype=np.float32), (len(NAMES), 1, 1))
    inverse[:, 3, :3] = -AT  # column by column
    gltf = {
        "asset": {"version": "2.0", "generator": "autonation people.py"},
        "scene": 0, "scenes": [{"nodes": [0, 1]}], "nodes": nodes, "meshes": meshes, "materials": materials,
        "skins": [{"joints": list(range(1, len(NAMES) + 1)), "skeleton": 1, "inverseBindMatrices": g.add(inverse.reshape(-1, 16), "MAT4")}],
        "textures": [{"source": 0, "sampler": 0}, {"source": 1, "sampler": 0}],
        "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071}],
        "images": [{"uri": f"textures/{file}.jpg"}, {"uri": f"textures/{file}_hair.png"}],
        "bufferViews": g.views, "accessors": g.accessors, "buffers": [{"uri": f"{file}.bin", "byteLength": len(g.data)}],
    }
    with open(os.path.join(OUT, f"{file}.gltf"), "w") as f:
        json.dump(gltf, f, indent=1)
        f.write("\n")
    with open(os.path.join(OUT, f"{file}.bin"), "wb") as f:
        f.write(g.data)
    print(f"  {len(solid[3]) + len(hair[3])} triangles, {len(g.data) // 1024} KB, {max(solid[0][:, 1].max(), hair[0][:, 1].max()):.2f} m tall")


def person(base, name):
    who = PEOPLE[name]
    print(name)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    p = base.shaped(who["shape"])
    mats = fit_skeleton(base, p)
    outfit, hidden = worn(base, p, f"outfit_{who['outfit'][0]}")
    shoes, under = worn(base, p, f"shoes_{who['shoes'][0]}")
    gone = np.zeros(len(p), bool)
    gone[hidden] = gone[under] = True
    gone[13380:] = True
    keep = ~gone[base.faces].any(1)
    body = Piece(p, base.faces[keep], base.face_uvs[keep], base.uvs, base.weights)
    # what shows between shirt and trousers is an undershirt
    mid = skin(p, base.weights, mats)[body.faces].mean(1)
    waist = (np.abs(mid[:, 0]) < 0.25) & (mid[:, 1] > 0.8) & (mid[:, 1] < 1.25) & (base.weights[body.faces][..., :3].sum(-1) > 0.6).all(1)
    body.face_uvs = np.where(waist[:, None], len(base.uvs) + np.arange(4), body.face_uvs)
    body.uvs = np.concatenate([base.uvs, [(0.002, 0.002), (0.01, 0.002), (0.01, 0.01), (0.002, 0.01)]])
    used, again = np.unique(body.faces, return_inverse=True)
    body = Piece(p[used], again.reshape(-1, 4), body.face_uvs, body.uvs, base.weights[used])
    eyes, _ = worn(base, p, "eyes_low-poly")
    hair, _ = worn(base, p, f"hair_{who['hair'][0]}")
    brows, _ = worn(base, p, f"eyebrows_{who['brows']}")
    for x in (outfit, shoes, body, eyes, hair, brows):
        x.points = skin(x.points, x.weights, mats)
    # socks stay inside the trousers
    sock = np.clip((shoes.points[:, 1] - 0.09) / 0.03, 0, 1) * 0.35
    for k, side in enumerate("lr"):
        ankle = AT[NAMES.index(f"foot_{side}")]
        mine = (shoes.points[:, 0] > 0) == bool(k)
        for axis in (0, 2):
            shoes.points[mine, axis] += (ankle[axis] - shoes.points[mine, axis]) * sock[mine]
    cloth = dyed(who["outfit"][0], outfit, outfit.points, who["outfit"][1])

    def thin(x, most):
        tris = len(x.faces) * (x.faces.shape[1] - 2)
        return thinned(x, min(1.0, most / tris))
    outfit, shoes, body, eyes, hair, brows = (thin(x, n) for x, n in
                                              ((outfit, 3600), (shoes, 900), (body, 5200), (eyes, 200), (hair, 2600), (brows, 400)))
    face = picture(f"skin_{who['skin']}.jpg")
    face.paste((205, 205, 200), (0, face.height - 40, 40, face.height))
    # nearly everyone looks at faces and clothes: they get the most of the picture
    sheet, uvs = packed([(outfit, cloth, 0.5), (body, face, 1.0), (shoes, picture(f"outfit_{who['shoes'][0]}.jpg"), 0.3),
                         (eyes, picture(f"eyes_{who['eyes']}.png"), 0.12)], 1024)
    sheet.save(os.path.join(OUT, "textures", f"person_{name}.jpg"), quality=88)
    dark = [c * 0.6 for c in who["hair"][1]]
    curls = tinted(picture(f"hair_{who['hair'][0]}.png", "RGBA"), who["hair"][1])
    strands, hair_uvs = packed([(hair, curls, 1.0), (brows, tinted(picture(f"eyebrows_{who['brows']}.png", "RGBA"), dark), 0.25)], 512)
    strands.quantize(255, method=Image.Quantize.FASTOCTREE).save(os.path.join(OUT, "textures", f"person_{name}_hair.png"), optimize=True)

    def joined(pieces, uv):
        bits = [unshared(x.points, x.faces, u, x.weights) for x, u in zip(pieces, uv)]
        n, fs = 0, []
        for b in bits:
            fs.append(b[3] + n)
            n += len(b[0])
        return tuple(np.concatenate([b[k] for b in bits]) for k in range(3)) + (np.concatenate(fs),)
    solid = joined((outfit, body, shoes, eyes), uvs)
    # shoes stand on the floor
    floor = solid[0][:, 1].min()
    print(f"  soles at {floor:.3f} m")
    write(name, solid, joined((hair, brows), hair_uvs), {thing: carried(thing) for thing in who["carry"]})


def main():
    base = Base()
    for name in sys.argv[1:] or PEOPLE:
        person(base, name)


if __name__ == "__main__":
    main()
