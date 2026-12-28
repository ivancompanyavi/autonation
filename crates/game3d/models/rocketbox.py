"""Makes the game's people from Microsoft Rocketbox: photographed faces and clothes, on the game's skeleton.

These are who one meets in the desktop game (Ivan, 2026-12-28). The web keeps the lighter ones of people.py.

Rocketbox (https://github.com/microsoft/Microsoft-Rocketbox) is under the MIT licence, copyright Microsoft: its
text goes with the models, in crates/game3d/assets/models/rocketbox-LICENSE.txt. Nothing of it may be shipped
without that file.

    pip install bpy==5.3.1 pillow numpy
    python crates/game3d/models/rocketbox.py [name ...]

The poses are the same as everybody's, so every bone points where it does in `people.JOINTS`, and the legs stand on
the usual joints, so that the feet meet the floor. But a body keeps its own shoulders and arms, as long as they were
photographed: stretching them to the usual ones narrows the jacket. Where its joints are goes to
crates/client/src/bodies.json, and `people::Figure::on` bends the arms so that the hands still reach what they hold.
"""
import json
import os
import sys
import urllib.request

import bpy  # noqa: I001 (bpy must come first)
import numpy as np
from PIL import Image, ImageFilter

import people
from people import AT, JOINTS, NAMES, OUT, Gltf, frame, normals, rotation, skin, unshared

COMMIT = "0943055db6ec570bcef9f2c8b41c9e5467c808f9"
SOURCE = f"https://raw.githubusercontent.com/microsoft/Microsoft-Rocketbox/{COMMIT}"
CACHE = os.path.join(people.CACHE, "rocketbox")
HEIGHT = 1.76
GREY = (0.74, 0.72, 0.69)

# our name: where Rocketbox keeps them, and what they can have in their hands
# (as in people.PEOPLE). grey: their hair is, but the pictures of it have the red of the skin in them.
LOOKS = {
    "junior": dict(of="Adults/Male_Adult_16", carry=("box", "pen")),
    "graduate": dict(of="Adults/Female_Adult_08", carry=("laptop",)),
    "intermediate": dict(of="Adults/Female_Adult_03", carry=("laptop", "pen")),
    "senior": dict(of="Adults/Male_Adult_05", carry=("mug", "pen")),
    "manager": dict(of="Professions/Business_Female_01", carry=("pen", "mug")),
    "barista": dict(of="Adults/Male_Adult_12", carry=("mug",)),
    "founder": dict(of="Adults/Male_Adult_09", carry=("pen",)),
    # the owner of the employment agency
    "hire": dict(of="Adults/Male_Adult_03", carry=(), grey=True),
}
BODIES = os.path.normpath(os.path.join(people.HERE, "..", "..", "client", "src", "bodies.json"))


def fetched(path):
    """A file of Rocketbox, downloaded once."""
    to = os.path.join(CACHE, COMMIT[:8], path)
    if not os.path.exists(to):
        os.makedirs(os.path.dirname(to), exist_ok=True)
        urllib.request.urlretrieve(f"{SOURCE}/{path}", to + ".part")
        os.replace(to + ".part", to)
    return to


def joint_of(bone):
    """Our joint that takes the weight of one of Rocketbox's bones."""
    name = bone.removeprefix("Bip01 ")
    whole = {"Pelvis": "hips", "Spine": "spine", "Spine1": "spine", "Spine2": "chest", "Neck": "neck"}
    if name in whole:
        return whole[name]
    side, _, part = name.partition(" ")
    if side not in ("L", "R") or not part:
        return "head"
    s = side.lower()
    if part.startswith("Finger"):
        number = part.removeprefix("Finger")
        return f"thumb_{s}" if number[0] == "0" else f"fingers_{s}" if len(number) == 1 else f"tips_{s}"
    limb = {"Clavicle": "clavicle", "UpperArm": "upperarm", "Forearm": "forearm", "Hand": "hand",
            "Thigh": "thigh", "Calf": "shin", "Foot": "foot", "Toe0": "foot"}
    return f"{limb[part]}_{s}"


class Body:
    """The mesh as Rocketbox has it, in our axes and at our height: points, corners, weights and joints."""

    def __init__(self, path):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.wm.fbx_import(filepath=path)
        o = next(o for o in bpy.data.objects if o.type == "MESH")
        rig = next(o for o in bpy.data.objects if o.type == "ARMATURE")
        me = o.data
        me.calc_loop_triangles()
        turn = np.array([[-1.0, 0, 0], [0, 0, 1], [0, 1, 0]])  # Blender's front -Y to -Z
        p = np.array([(o.matrix_world @ v.co)[:] for v in me.vertices]) @ turn.T
        self.floor = p[:, 1].min()
        self.scale = HEIGHT / (p[:, 1].max() - self.floor)
        self.points = self.placed(p)
        self.faces = np.array([t.vertices[:] for t in me.loop_triangles])
        self.materials = np.array([t.material_index for t in me.loop_triangles])
        uv = np.empty(len(me.loops) * 2, np.float32)
        me.uv_layers[0].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)[np.array([t.loops[:] for t in me.loop_triangles])]
        self.uvs = np.stack([uv[..., 0], 1 - uv[..., 1]], -1)
        # "m004_head": the number of their pictures, and the part of the body
        self.number, self.parts = me.materials[0].name.split("_")[0], [m.name.split("_")[1] for m in me.materials]
        self.weights = np.zeros((len(p), len(NAMES)))
        joint = [NAMES.index(joint_of(g.name)) for g in o.vertex_groups]
        for i, v in enumerate(me.vertices):
            for g in v.groups:
                self.weights[i, joint[g.group]] += g.weight
        self.weights /= self.weights.sum(1, keepdims=True)
        self.bones = {b.name.removeprefix("Bip01 "): self.placed(np.array((rig.matrix_world @ b.head_local)[:]) @ turn.T) for b in rig.data.bones}

    def placed(self, p):
        return (p - np.array([0, self.floor, 0])) * self.scale


def fitted(body):
    """Where our joints are in this body (at rest in our pose), and the transform that takes each joint's part there."""
    b = body.bones
    # Biped has the hips lower than ours: the leg turns around our point of the same thigh
    src = {"hips": np.array([0, JOINTS["hips"][2], b["Pelvis"][2]]), "spine": b["Spine"], "chest": b["Spine2"], "neck": b["Neck"], "head": b["Head"]}
    # the lower back starts above the hips
    src["spine"] = np.array([0, JOINTS["spine"][2], b["Spine"][2]])
    for s in "lr":
        S = s.upper()
        for ours, theirs in (("clavicle", "Clavicle"), ("upperarm", "UpperArm"), ("forearm", "Forearm"), ("hand", "Hand"), ("fingers", "Finger2"),
                             ("tips", "Finger21"), ("thumb", "Finger0"), ("thigh", "Thigh"), ("shin", "Calf"), ("foot", "Foot")):
            src[f"{ours}_{s}"] = b[f"{S} {theirs}"].copy()
        for part in ("thigh", "foot"):
            src[f"{part}_{s}"][1] = JOINTS[f"{part}_{s}"][2]
    at, turns = {}, {}
    for n in NAMES:
        parent = JOINTS[n][0]
        kind, _, s = n.partition("_")
        side = -1 if s == "l" else 1
        turn, stretch = np.eye(3), np.eye(3)
        # where the joint has gone with the part it hangs from
        at[n] = src[n] if parent is None else at[parent] + turns[parent] @ (src[n] - src[parent])
        tip = people.TIP.get(n)
        if kind in ("thigh", "shin", "foot"):
            at[n] = np.array(JOINTS[n][1:], float)
        if kind in ("upperarm", "forearm"):
            turn = rotation(src[tip] - src[n], AT[NAMES.index(tip)] - AT[NAMES.index(n)])
        elif kind in ("thigh", "shin"):
            old, new = src[tip] - src[n], AT[NAMES.index(tip)] - AT[NAMES.index(n)]
            along = new / np.linalg.norm(new)
            stretch = np.eye(3) + (np.linalg.norm(new) / np.linalg.norm(old) - 1) * np.outer(along, along)
            turn = rotation(old, new)
        elif kind == "hand":
            S = s.upper()
            fingers = b[f"{S} Finger2"] - b[f"{S} Hand"]
            palm = np.cross(fingers, b[f"{S} Finger1"] - b[f"{S} Finger4"]) * -side
            # fingers along the arm, thumb forward, palm towards the body
            turn = frame(np.array([side * 0.6, -0.8, 0.0]), np.array([-side * 0.8, -0.6, 0.0])) @ frame(fingers, palm).T
        elif kind in ("fingers", "tips", "thumb"):
            turn = turns[parent]
        elif kind == "foot":
            toe = b[f"{s.upper()} Toe0"] - src[n]
            toe[1] = 0
            turn = rotation(toe, np.array([side * 0.10, 0, -1.0]))
        turns[n] = stretch @ turn
    mats = np.tile(np.eye(4), (len(NAMES), 1, 1))
    for i, n in enumerate(NAMES):
        mats[i, :3, :3] = turns[n]
        mats[i, :3, 3] = at[n] - turns[n] @ src[n]
    return np.array([at[n] for n in NAMES]), mats


def greyed(head):
    """A head whose painted hair has lost the red of the skin under it, so that it goes with the grey strands."""
    small = np.asarray(head.resize((256, 256), Image.LANCZOS)).astype(np.float32)
    red = 1 - small.min(-1) / np.maximum(small.max(-1), 1)
    hair = np.clip((0.44 - red) / 0.10, 0, 1)
    hair[128:] = 0  # the face's lower half, the mouth and the eyes
    hair[60:, 90:166] = 0
    mask = Image.fromarray((hair * 255).astype(np.uint8)).filter(ImageFilter.MedianFilter(9)).filter(ImageFilter.GaussianBlur(3)).resize(head.size, Image.BICUBIC)
    grey = np.asarray(head.convert("L")).astype(np.float32)[..., None] * 1.25 * np.array(GREY) / max(GREY)
    return Image.composite(Image.fromarray(np.clip(grey, 0, 255).astype(np.uint8)), head, mask)


def spread(hair):
    """The picture is black where it is clear: spread the hair's colour there, or its edges turn dark."""
    a = np.array(hair)
    a[a[..., 3] < 8, :3] = a[a[..., 3] > 128][:, :3].mean(0)
    return Image.fromarray(a)


def pictures(name, number, part):
    """Saves the pictures of one part of somebody, and says which: colour, bumps, and how rough it is. Only the
    colours keep their full size: nobody sees the difference in the others."""
    who = LOOKS[name]

    def theirs(kind):
        return Image.open(fetched(f"Assets/Avatars/{who['of']}/Textures/{number}_{part}_{kind}.tga"))
    file = f"textures/person_photo_{name}_{part}"
    if part == "opacity":
        hair = theirs("color").convert("RGBA")
        hair = hair.resize((hair.width // 2, hair.height // 2), Image.LANCZOS)
        hair = people.tinted(hair, GREY) if who.get("grey") else spread(hair)
        hair.save(os.path.join(OUT, f"{file}.png"))
        return [f"{file}.png"]
    colour = theirs("color").convert("RGB")
    if part == "head" and who.get("grey"):
        colour = greyed(colour)
    colour.save(os.path.join(OUT, f"{file}.jpg"), quality=90)
    theirs("normal").convert("RGB").resize((1024, 1024), Image.LANCZOS).save(os.path.join(OUT, f"{file}_normal.jpg"), quality=90)
    # they say how much it shines; the engine wants how rough it is (green), and that it is no metal (blue)
    shine = np.asarray(theirs("specular").convert("L").resize((512, 512), Image.LANCZOS)).astype(np.float32) / 255
    rough = np.clip((0.80 if part == "head" else 0.92) - 0.5 * np.sqrt(shine), 0.25, 1)
    if part == "head":
        # an eye is wet: it is the round picture in the corner
        y, x = np.mgrid[0:512, 0:512] / 512
        rough[np.hypot(x - 0.262, y - 0.93) < 0.075] = 0.12
    flat = np.zeros((512, 512, 3), np.uint8)
    flat[..., 0], flat[..., 1] = 255, (rough * 255).astype(np.uint8)
    Image.fromarray(flat).save(os.path.join(OUT, f"{file}_orm.jpg"), quality=90, subsampling=0)
    return [f"{file}.jpg", f"{file}_normal.jpg", f"{file}_orm.jpg"]


def lit(body):
    """Smooth normals. Strands of hair take those of the head under them: they are flat cards, each there twice,
    once for either side, and by themselves they would be as dark as a wall in the shade."""
    n = normals(body.points, body.faces)
    if "opacity" in body.parts:
        cards = np.unique(body.faces[body.materials == body.parts.index("opacity")])
        head = np.unique(body.faces[body.materials == body.parts.index("head")])
        near = np.linalg.norm(body.points[cards][:, None] - body.points[head][None], axis=-1).argmin(1)
        n[cards] = n[head[near]]
    return n


def one_side(body, n, mine):
    """Of the faces `mine` only one of those that cover each other, turned to where its normals `n` point: seen from
    behind, the engine would light them from the other side."""
    faces = body.faces[mine]
    key = np.unique(np.round(body.points * 1e5).astype(np.int64), axis=0, return_inverse=True)[1].reshape(-1)[faces]
    mine = mine[np.sort(np.unique(np.sort(key, 1), axis=0, return_index=True)[1])]
    p = body.points[body.faces[mine]]
    away = mine[(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]) * n[body.faces[mine]].sum(1)).sum(1) < 0]
    body.faces[away], body.uvs[away] = body.faces[away][:, ::-1], body.uvs[away][:, ::-1]
    return mine


def write(name, body, at, images):
    """The model, and its size on disk."""
    g = Gltf()
    file = f"person_photo_{name}"
    materials, textures, prims = [], [], []
    n = lit(body)
    for k, part in enumerate(body.parts):
        first = len(textures)
        textures += images[part]
        look = {"baseColorTexture": {"index": first}, "metallicFactor": 0.0}
        if part == "opacity":
            materials.append({"name": "hair", "pbrMetallicRoughness": look | {"roughnessFactor": 0.65}, "alphaMode": "MASK", "alphaCutoff": 0.4, "doubleSided": True})
        else:
            materials.append({"name": part, "pbrMetallicRoughness": look | {"roughnessFactor": 1.0, "metallicRoughnessTexture": {"index": first + 2}},
                              "normalTexture": {"index": first + 1}})
        mine = np.nonzero(body.materials == k)[0]
        if part == "opacity":
            mine = one_side(body, n, mine)
        # the normals go along as three more weights
        p, uv, w, f = unshared(body.points, body.faces[mine], body.uvs[mine], np.c_[body.weights, n])
        w, own = w[:, :-3], w[:, -3:]
        order = np.argsort(-w, axis=1)[:, :4]
        four = np.take_along_axis(w, order, 1)
        four = (four / four.sum(1, keepdims=True)).astype(np.float32)
        order = np.where(four > 0, order, 0).astype(np.uint16)
        prims.append({"attributes": {"POSITION": g.add(p.astype(np.float32), "VEC3", 34962), "NORMAL": g.add(own.astype(np.float32), "VEC3", 34962),
                                     "TEXCOORD_0": g.add(uv.astype(np.float32), "VEC2", 34962),
                                     "JOINTS_0": g.add(order, "VEC4", 34962), "WEIGHTS_0": g.add(four, "VEC4", 34962)},
                      "indices": g.add(f.astype(np.uint16).reshape(-1), "SCALAR", 34963), "material": k})
    nodes = [{"name": "person", "mesh": 0, "skin": 0}]
    for i, joint in enumerate(NAMES):
        parent = JOINTS[joint][0]
        off = at[i] - (at[NAMES.index(parent)] if parent else 0)
        nodes.append({"name": f"bone_{joint}", "translation": [round(float(x), 5) for x in off]})
    for i, joint in enumerate(NAMES):
        kids = [NAMES.index(k) + 1 for k in NAMES if JOINTS[k][0] == joint]
        if kids:
            nodes[i + 1]["children"] = kids
    meshes = [{"name": "person", "primitives": prims}]
    first = len(nodes)
    people.hang(g, nodes, meshes, materials, {thing: people.carried(thing) for thing in LOOKS[name]["carry"]})
    for thing in nodes[first:]:
        # made to be where the usual joint has it, which is where the hands go to hold it
        joint = NAMES.index(people.CARRY[thing["name"].removeprefix("carry_")])
        if NAMES[joint] == "chest":
            thing["translation"] = [round(float(x), 5) for x in AT[joint] - at[joint]]
    inverse = np.tile(np.eye(4, dtype=np.float32), (len(NAMES), 1, 1))
    inverse[:, 3, :3] = -at  # column by column
    gltf = {
        "asset": {"version": "2.0", "generator": "autonation rocketbox.py", "copyright": "Microsoft Rocketbox, (c) 2020 Microsoft, MIT licence"},
        "scene": 0, "scenes": [{"nodes": [0, 1]}], "nodes": nodes, "meshes": meshes, "materials": materials,
        "skins": [{"joints": list(range(1, len(NAMES) + 1)), "skeleton": 1, "inverseBindMatrices": g.add(inverse.reshape(-1, 16), "MAT4")}],
        "textures": [{"source": i, "sampler": 0} for i in range(len(textures))],
        "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}],
        "images": [{"uri": u} for u in textures],
        "bufferViews": g.views, "accessors": g.accessors, "buffers": [{"uri": f"{file}.bin", "byteLength": len(g.data)}],
    }
    with open(os.path.join(OUT, f"{file}.gltf"), "w") as f:
        json.dump(gltf, f, indent=1)
        f.write("\n")
    with open(os.path.join(OUT, f"{file}.bin"), "wb") as f:
        f.write(g.data)
    size = sum(os.path.getsize(os.path.join(OUT, u)) for u in textures) + len(g.data)
    print(f"{name}: {len(body.faces)} triangles, {size / 1e6:.1f} MB, {body.points[:, 1].max():.2f} m tall, soles at {body.points[:, 1].min():.3f} m")


def main():
    with open(fetched("LICENSE.md")) as f, open(os.path.join(OUT, "rocketbox-LICENSE.txt"), "w") as to:
        to.write("The models person_photo_*.gltf and their pictures are made from Microsoft Rocketbox\n"
                 "(https://github.com/microsoft/Microsoft-Rocketbox), which has this licence:\n\n" + f.read())
    bodies = json.load(open(BODIES)) if os.path.exists(BODIES) else {}
    for name in sys.argv[1:] or LOOKS:
        folder = LOOKS[name]["of"]
        body = Body(fetched(f"Assets/Avatars/{folder}/Export/{folder.split('/')[1]}.fbx"))
        at, mats = fitted(body)
        body.points = skin(body.points, body.weights, mats)
        write(name, body, at, {part: pictures(name, body.number, part) for part in body.parts})
        bodies[f"models/person_photo_{name}.gltf"] = {n: [round(float(x), 4) for x in at[i]] for i, n in enumerate(NAMES)}
    with open(BODIES, "w") as f:
        f.write("{\n" + ",\n".join(f"  {json.dumps(k)}: {json.dumps(bodies[k])}" for k in sorted(bodies)) + "\n}\n")


if __name__ == "__main__":
    main()
