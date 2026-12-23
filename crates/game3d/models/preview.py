"""A quick picture of models as they are in the assets folder, without starting the game.

    python crates/game3d/models/preview.py out.jpg name [name ...] [--view=front,left,close] [--at=x,y] [--size=960x600]

All named models stand on the same spot (a building and what is in it), or side by side with --row. The views
are taken from eye height, one under the other: front (across the street), left and right (along the
pavement), close (at the window), door (closer still), top (from a roof over the road), back. --at moves what is looked at; --near=0.5
goes twice as near. The light is the game's morning sun; the game itself is a little brighter.
"""
import fcntl
import math
import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
MODELS = os.path.join(HERE, "..", "assets", "models")


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    opts = dict((a[2:].split("=") + [""])[:2] for a in sys.argv[1:] if a.startswith("--"))
    out, names = args[0], args[1:]
    w, h = (int(v) for v in opts.get("size", "960x600").split("x"))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    x = 0.0
    lo, hi = Vector((1e9,) * 3), Vector((-1e9,) * 3)
    for name in names:
        before = set(scene.objects)
        bpy.ops.import_scene.gltf(filepath=os.path.join(MODELS, f"{name}.gltf"))
        new = [o for o in scene.objects if o not in before]
        bpy.context.view_layer.update()
        pts = [o.matrix_world @ Vector(c) for o in new if o.type == "MESH" for c in o.bound_box]
        a, b = (Vector(f(p[i] for p in pts) for i in range(3)) for f in (min, max))
        if "row" in opts:
            for o in new:
                if o.parent is None:
                    o.location.x += x - a.x
            x += b.x - a.x + 0.8
            a.x, b.x = x - 0.8 - (b.x - a.x), x - 0.8
        lo, hi = Vector(map(min, lo, a)), Vector(map(max, hi, b))
    bpy.ops.mesh.primitive_plane_add(size=300, location=(0, 0, -0.02))
    ground = bpy.data.materials.new("ground")
    ground.use_nodes = True
    ground.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.2, 0.19, 0.18, 1)
    bpy.context.object.data.materials.append(ground)
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy, sun.data.angle, sun.data.color = 4.5, 0.02, (1, 0.9, 0.76)
    # the models' front is +Y once they are back from glTF; the sun comes over the viewer's shoulder
    sun.rotation_euler = Vector((-0.5, -0.62, -0.66)).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(sun)
    world = scene.world = bpy.data.worlds.new("w")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.55, 0.72, 0.95, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.7
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.sensor_width, cam.data.lens = 36, 20
    scene.collection.objects.link(cam)
    scene.camera = cam
    r = scene.render
    r.engine, r.resolution_x, r.resolution_y = "CYCLES", w, h
    scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = "CPU", int(opts.get("samples", 12)), True
    scene.cycles.max_bounces, scene.cycles.transparent_max_bounces = 4, 12
    scene.view_settings.view_transform = "AgX"
    r.image_settings.file_format = "PNG"
    mid = (lo + hi) / 2
    front = hi.y if "row" in opts or hi.y - lo.y < 8 else 0.0
    if "at" in opts:
        ax, ay = (float(v) for v in opts["at"].split(","))
        mid.x, front = -ax, -ay
    span = max(hi.x - lo.x, (hi.z - lo.z) * 1.3, 0.8)
    near = float(opts.get("near", 1)) * span
    tall = hi.z - lo.z
    eye = min(1.7, max(0.6, tall * 1.1))
    # someone looking at the front stands at +Y and has the model's left (+X) at their left
    views = {
        "front": ((0, near * 0.72, eye), (0, 0, tall * 0.45)),
        "left": ((near * 0.62, near * 0.42, eye), (0, 0, tall * 0.4)),
        "right": ((-near * 0.62, near * 0.42, eye), (0, 0, tall * 0.4)),
        "close": ((near * 0.1, near * 0.32, eye), (0, 0, min(1.7, tall * 0.5))),
        "door": ((-near * 0.06, near * 0.2, eye), (near * 0.02, 0, min(1.5, tall * 0.5))),
        "top": ((near * 0.5, near * 0.8, tall * 1.4 + 1), (0, -2, tall * 0.4)),
        "back": ((near * 0.4, lo.y - near * 0.7, eye + 1), (0, lo.y, tall * 0.4)),
    }
    shots = []
    # two pictures at a time are enough for this machine
    slots = [open(f"/tmp/preview-{k}.lock", "w") for k in range(2)]
    slot = slots[os.getpid() % 2]
    fcntl.flock(slot, fcntl.LOCK_EX)
    for view in opts.get("view", "front,left").split(","):
        at, to = (Vector((mid.x + v[0], front + v[1], v[2])) for v in views[view])
        cam.location = at
        cam.rotation_euler = (to - at).to_track_quat("-Z", "Y").to_euler()
        r.filepath = f"/tmp/preview-{os.getpid()}-{view}.png"
        bpy.ops.render.render(write_still=True)
        shots.append(r.filepath)
    from PIL import Image
    sheet = Image.new("RGB", (w, h * len(shots)))
    for k, s in enumerate(shots):
        sheet.paste(Image.open(s).convert("RGB"), (0, k * h))
        os.remove(s)
    sheet.save(out, quality=88)


if __name__ == "__main__":
    main()
