"""Bakes the bounced light of the campus's rooms with Cycles, for the 3D game (the engine only does direct light).

    cargo run -q -p autonation-client --example room-layout > layout.json
    python crates/game3d/models/bake.py layout.json [room ...] [--preview out.png]

Writes into crates/game3d/assets/light/, for each room (all of them if none is named, by its area's id):
  - <room>_volume.ktx2: light arriving from six sides at a grid of points, for whatever stands there;
  - <room>_specular.ktx2 and <room>_diffuse.ktx2: what shiny things reflect, blurrier per mip level.
Values are in thousands of cd/m2. Run it again after changing the room's layout, lamps or sun.
Needs `bpy` and numpy, like build.py; one to three minutes a room on four cores.
"""
import json
import math
import os
import struct
import sys

import bpy  # noqa: I001
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
ASSETS = os.path.normpath(os.path.join(HERE, "..", "assets"))
OUT = os.path.join(ASSETS, "light")
SPACING = 4.0  # metres between grid points along x and z...
SMALL, CLOSER = 20.0, 2.0  # ...and in a room shorter than this
ROWS_UP = 5  # grid points from floor to ceiling
SKY = (0.42, 0.62, 1.0)  # colour of the sky seen through the windows...
AROUND = 45.0  # metres around a room whose walls and lamps count
SKY_LEVEL = 1.1  # ...and its brightness, thousands of cd/m2


def to_blender(v):
    """Game (x, y up, z) to Blender (x, -z, y)."""
    return Vector((v[0], -v[2], v[1]))


def near(layout, pos):
    lo, hi = layout["lo"], layout["hi"]
    return all(lo[k] - AROUND < pos[k] < hi[k] + AROUND for k in range(3))


def scene_from(layout):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    models = {}
    for piece in layout["pieces"]:
        if not near(layout, piece["pos"]):
            continue
        f = piece["file"]
        if f not in models:
            before = set(bpy.data.objects)
            bpy.ops.import_scene.gltf(filepath=os.path.join(ASSETS, f))
            models[f] = [(o.data, o.matrix_world.copy()) for o in set(bpy.data.objects) - before if o.type == "MESH"]
            for o in set(bpy.data.objects) - before:
                bpy.data.objects.remove(o)
        place = Matrix.Translation(to_blender(piece["pos"])) @ Matrix.Rotation(piece["yaw"], 4, "Z")
        for mesh, own in models[f]:
            o = bpy.data.objects.new("piece", mesh)
            o.matrix_world = place @ own
            scene.collection.objects.link(o)
    # clear glass lets the light through
    for m in bpy.data.materials:
        if m.name.startswith("glass"):
            nt = m.node_tree
            nt.nodes.clear()
            out = nt.nodes.new("ShaderNodeOutputMaterial")
            clear = nt.nodes.new("ShaderNodeBsdfTransparent")
            clear.inputs[0].default_value = (0.85, 0.9, 0.9, 1)
            nt.links.new(clear.outputs[0], out.inputs[0])
    lo, hi = layout["lo"], layout["hi"]
    ground("floor", ((lo[0] + hi[0]) / 2, -(lo[2] + hi[2]) / 2), (hi[0] - lo[0] + 1, hi[2] - lo[2] + 1), lo[1] + 0.002, layout["floor"])
    ground("yard", ((lo[0] + hi[0]) / 2, -(lo[2] + hi[2]) / 2), (400, 400), -0.02, (0.30, 0.29, 0.27))
    ground("grass", (0, 0), (2400, 2400), -0.05, (0.07, 0.13, 0.04))
    world = bpy.data.worlds.new("sky")
    scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (*SKY, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = SKY_LEVEL
    lights = []
    s = layout["sun"]
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy = s["lux"] / 1000
    sun.color = s["rgb"]
    sun.angle = math.radians(0.5)
    lights.append(light(sun, (0, 0, 50), to_blender(s["toward"])))
    for k in layout["lamps"]:
        # a floor stops the ones above and below
        if not near(layout, k["pos"]):
            continue
        d = bpy.data.lights.new("lamp", "SPOT")
        d.energy = k["lumens"] / 1000
        d.color = k["rgb"]
        d.spot_size = 2 * k["angle"]
        d.spot_blend = 0.6
        d.shadow_soft_size = 0.3
        lights.append(light(d, to_blender(k["pos"]), Vector((0, 0, -1))))
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.max_bounces = 8
    scene.cycles.diffuse_bounces = 6
    scene.cycles.sample_clamp_indirect = 20
    return lights


def light(data, pos, toward):
    o = bpy.data.objects.new(data.name, data)
    o.location = pos
    o.rotation_euler = toward.to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(o)
    return o


def ground(name, c, size, z, color):
    me = bpy.data.meshes.new(name)
    x, y = size[0] / 2, size[1] / 2
    me.from_pydata([(-x, -y, 0), (x, -y, 0), (x, y, 0), (-x, y, 0)], [], [(0, 1, 2, 3)])
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = 0.8
    me.materials.append(m)
    o = bpy.data.objects.new(name, me)
    o.location = (*c, z)
    bpy.context.scene.collection.objects.link(o)


# ---------------------------------------------------------------- the volume

SIDES = [np.array(s, float) for s in ((-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1))]


def bake_volume(layout, lights):
    """A tiny card per grid point and side; Cycles bakes the light each one receives into one pixel."""
    lo, hi = np.array(layout["lo"]), np.array(layout["hi"])
    gap = CLOSER if hi[0] - lo[0] < SMALL else SPACING
    nx, ny, nz = round((hi[0] - lo[0]) / gap), ROWS_UP, round((hi[2] - lo[2]) / gap)
    pts = [lo + (hi - lo) * np.array([(x + 0.5) / nx, (y + 0.5) / ny, (z + 0.5) / nz]) for z in range(nz) for y in range(ny) for x in range(nx)]
    n = len(pts) * 6
    w = 128
    h = math.ceil(n / w)
    verts, faces, uvs = [], [], []
    e = 0.004
    for i, p in enumerate(pts):
        for s, side in enumerate(SIDES):
            c = to_blender(p + side * 0.01)
            nor = to_blender(side)
            u = nor.orthogonal().normalized()
            v = nor.cross(u)
            k = len(verts)
            verts += [c - u * e - v * e, c + u * e - v * e, c + u * e + v * e, c - u * e + v * e]
            faces.append((k, k + 1, k + 2, k + 3))
            t = i * 6 + s
            x0, y0 = (t % w) / w, (t // w) / h
            uvs += [(x0, y0), (x0 + 1 / w, y0), (x0 + 1 / w, y0 + 1 / h), (x0, y0 + 1 / h)]
    me = bpy.data.meshes.new("cards")
    me.from_pydata(verts, [], faces)
    layer = me.uv_layers.new()
    for i, uv in enumerate(uvs):
        layer.data[i].uv = uv
    m = bpy.data.materials.new("cards")
    m.use_nodes = True
    img = bpy.data.images.new("bake", w, h, float_buffer=True, is_data=True)
    node = m.node_tree.nodes.new("ShaderNodeTexImage")
    node.image = img
    m.node_tree.nodes.active = node
    me.materials.append(m)
    o = bpy.data.objects.new("cards", me)
    scene = bpy.context.scene
    scene.collection.objects.link(o)
    for other in bpy.context.view_layer.objects:
        other.select_set(False)
    o.select_set(True)
    bpy.context.view_layer.objects.active = o
    scene.cycles.samples = 512
    scene.cycles.use_denoising = False
    scene.render.bake.margin = 0

    def bake(passes):
        bpy.ops.object.bake(type="DIFFUSE", pass_filter=passes, margin=0, use_clear=True)
        px = np.empty(w * h * 4, np.float32)
        img.pixels.foreach_get(px)
        return px.reshape(-1, 4)[:n, :3].reshape(nz, ny, nx, 6, 3)

    total = bake({"INDIRECT"})  # bounced lamp and sun light
    for x in lights:
        x.hide_render = True
    total = total + bake({"DIRECT"})  # the sky (and glowing signs) seen directly
    for x in lights:
        x.hide_render = False
    bpy.data.objects.remove(o)
    # points buried in a prop are black: take the light of the points around them
    level = total.mean(axis=(3, 4))
    buried = level < 0.12 * np.median(level)
    for z, y, x in zip(*np.nonzero(buried)):
        near = [(z + a, y + b, x + c) for a in (-1, 0, 1) for b in (-1, 0, 1) for c in (-1, 0, 1)
                if 0 <= z + a < nz and 0 <= y + b < ny and 0 <= x + c < nx and not buried[z + a, y + b, x + c]]
        if near:
            total[z, y, x] = np.mean([total[i] for i in near], axis=0)
    print(f"volume: {n} cards, {buried.sum()} buried points, median {np.median(level):.3f}")
    # packing (as the engine's shader reads it): x; y for the + sides, then again for the - sides; z three
    # times, one per axis
    vol = np.zeros((nz * 3, ny * 2, nx, 3), np.float32)
    for s in range(6):
        axis, plus = s // 2, s % 2
        vol[axis * nz:(axis + 1) * nz, (1 - plus) * ny:(2 - plus) * ny, :] = total[:, :, :, s]
    write_ktx2(os.path.join(OUT, f"{layout['name']}_volume.ktx2"), [vol[None]], depth=nz * 3)


# ---------------------------------------------------------------- reflections

def panorama(layout, width=512, samples=96):
    scene = bpy.context.scene
    cam = bpy.data.cameras.new("pano")
    cam.type = "PANO"
    cam.panorama_type = "EQUIRECTANGULAR"
    o = bpy.data.objects.new("pano", cam)
    lo, hi = np.array(layout["lo"]), np.array(layout["hi"])
    c = (lo + hi) / 2
    o.location = to_blender((c[0], lo[1] + min(4.5, (hi[1] - lo[1]) / 2), c[2]))
    o.rotation_euler = (math.pi / 2, 0, 0)  # looks along Blender +Y, the game's -Z
    scene.collection.objects.link(o)
    scene.camera = o
    scene.render.resolution_x, scene.render.resolution_y = width, width // 2
    scene.render.resolution_percentage = 100
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.image_settings.file_format = "OPEN_EXR"
    path = os.path.join("/tmp", f"room-pano-{os.getpid()}.exr")
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    img = bpy.data.images.load(path)
    px = np.empty(width * (width // 2) * 4, np.float32)
    img.pixels.foreach_get(px)
    os.remove(path)
    return px.reshape(width // 2, width, 4)[::-1, :, :3]  # top row first


def look_up(pano, d):
    """The panorama's light from direction d (game axes)."""
    h, w = pano.shape[:2]
    u = (np.arctan2(d[..., 0], -d[..., 2]) / (2 * math.pi) + 0.5) * w - 0.5
    v = np.arccos(np.clip(d[..., 1], -1, 1)) / math.pi * h - 0.5
    x0, y0 = np.floor(u).astype(int), np.floor(v).astype(int)
    fx, fy = (u - x0)[..., None], (v - y0)[..., None]

    def at(x, y):
        return pano[np.clip(y, 0, h - 1), x % w]
    return (at(x0, y0) * (1 - fx) + at(x0 + 1, y0) * fx) * (1 - fy) + (at(x0, y0 + 1) * (1 - fx) + at(x0 + 1, y0 + 1) * fx) * fy


def face_dirs(n):
    """Directions of a cubemap's texels (+X -X +Y -Y +Z -Z, left-handed as the engine samples it)."""
    a = (np.arange(n) + 0.5) / n * 2 - 1
    s, t = np.meshgrid(a, a)
    o = np.ones_like(s)
    faces = [(o, -t, -s), (-o, -t, s), (s, o, t), (s, -o, -t), (s, -t, o), (-s, -t, -o)]
    d = np.stack([np.stack(f, -1) for f in faces])
    d /= np.linalg.norm(d, axis=-1, keepdims=True)
    d[..., 2] *= -1  # cubemaps are left-handed
    return d


def blur(pano, n, rough, count):
    """One cubemap level: the light a surface of this roughness mirrors (rough=None: a matt one)."""
    nor = face_dirs(n).reshape(-1, 3)
    up = np.where(np.abs(nor[:, 1:2]) < 0.99, [[0.0, 1.0, 0.0]], [[1.0, 0.0, 0.0]])
    t = np.cross(up, nor)
    t /= np.linalg.norm(t, axis=1, keepdims=True)
    b = np.cross(nor, t)
    total, weight = np.zeros_like(nor), np.zeros((len(nor), 1))
    small = pano
    # wide blurs read a smaller picture, so single bright pixels don't sparkle
    for _ in range(0 if rough is not None and rough < 0.2 else 2 if rough is not None and rough < 0.5 else 3):
        h, w = small.shape[:2]
        small = small.reshape(h // 2, 2, w // 2, 2, 3).mean(axis=(1, 3))
    for i in range(count):
        u1, u2 = (i + 0.5) / count, (i * 0.6180339887) % 1.0
        if rough is None:
            c = math.sqrt(1 - u1)
            s = math.sqrt(u1)
            light_dir = t * (s * math.cos(2 * math.pi * u2)) + b * (s * math.sin(2 * math.pi * u2)) + nor * c
            w = 1.0
        else:
            a2 = rough ** 4
            c = math.sqrt((1 - u1) / (1 + (a2 - 1) * u1))
            s = math.sqrt(max(0.0, 1 - c * c))
            half = t * (s * math.cos(2 * math.pi * u2)) + b * (s * math.sin(2 * math.pi * u2)) + nor * c
            light_dir = 2 * c * half - nor
            w = 2 * c * c - 1
            if w <= 0:
                continue
        total += look_up(small, light_dir) * w
        weight += w
    return (total / weight).reshape(6, n, n, 3)


def bake_reflections(layout):
    pano = np.minimum(panorama(layout), 40.0)
    size = 128
    levels, n = [], size
    count = int(math.log2(size)) + 1
    for k in range(count):
        rough = k / (count - 1)
        levels.append(look_up(pano, face_dirs(n)) if k == 0 else blur(pano, n, rough, 96))
        n = max(1, n // 2)
    write_ktx2(os.path.join(OUT, f"{layout['name']}_specular.ktx2"), levels)
    write_ktx2(os.path.join(OUT, f"{layout['name']}_diffuse.ktx2"), [blur(pano, 16, None, 256)])


# ---------------------------------------------------------------- files

def write_ktx2(path, levels, depth=0):
    """Half-float RGBA. Each level is (faces, height, width, 3), or (1, depth, height, width, 3)."""
    first = levels[0]
    faces = 1 if depth else first.shape[0]
    h, w = first.shape[-3], first.shape[-2]
    blobs = []
    for a in levels:
        rgba = np.concatenate([a, np.ones((*a.shape[:-1], 1), a.dtype)], -1).astype("<f2")
        blobs.append(rgba.tobytes())
    # data format descriptor: linear RGBA, 16-bit signed floats
    dfd = struct.pack("<IHHBBBBIII", 0, 2, 24 + 16 * 4, 1, 1, 1, 0, 0, 8, 0)
    for c, channel in enumerate((0, 1, 2, 15)):
        dfd += struct.pack("<HBBIII", c * 16, 15, channel | 0xC0, 0, 0xBF800000, 0x3F800000)
    dfd = struct.pack("<I", len(dfd) + 4) + dfd
    head = 80 + 24 * len(levels)
    at = head + len(dfd)
    offsets = [0] * len(levels)
    body = b""
    for k in reversed(range(len(levels))):
        pad = -(at + len(body)) % 16
        body += b"\0" * pad
        offsets[k] = at + len(body)
        body += blobs[k]
    out = b"\xabKTX 20\xbb\r\n\x1a\n" + struct.pack("<9I", 97, 2, w, h, depth, 0, faces, len(levels), 0)
    out += struct.pack("<4I2Q", head, len(dfd), 0, 0, 0, 0)
    for k, blob in enumerate(blobs):
        out += struct.pack("<3Q", offsets[k], len(blob), len(blob))
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(out + dfd + body)
    print(f"{os.path.basename(path)}: {len(out + dfd + body) // 1024} KB")


def preview(layout, path):
    scene = bpy.context.scene
    cam = bpy.data.cameras.new("cam")
    cam.angle = math.radians(95)
    cam.clip_end = 1000
    o = bpy.data.objects.new("cam", cam)
    o.location = to_blender((layout["hi"][0] - 9, layout["lo"][1] + 1.7, layout["hi"][2] - 9))
    o.rotation_euler = (math.pi / 2 + 0.06, 0, 0.95)
    scene.collection.objects.link(o)
    scene.camera = o
    scene.render.resolution_x, scene.render.resolution_y = 1280, 720
    scene.cycles.samples = 24
    scene.cycles.use_denoising = True
    scene.view_settings.view_transform = "AgX"
    scene.render.image_settings.file_format = "PNG"
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def main():
    campus = json.load(open(sys.argv[1]))
    names, picture = sys.argv[2:], None
    if "--preview" in names:
        k = names.index("--preview")
        picture, names = names[k + 1], names[:k]
    for room in campus["rooms"]:
        if names and room["name"] not in names:
            continue
        layout = {**campus, **room, "lamps": campus["lamps"]}
        lights = scene_from(layout)
        if picture:
            preview(layout, picture)
            continue
        bake_volume(layout, lights)
        bake_reflections(layout)


if __name__ == "__main__":
    main()
