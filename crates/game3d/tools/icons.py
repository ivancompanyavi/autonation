"""Makes the interface's icons in crates/game3d/assets/icons/.

Buildings, belts, lines and items are small pictures of their exported models, so run this again after
changing one (`crates/game3d/models/build.py`). The one-colour signs (cash, power, a padlock...) are drawn
here in white, and the game tints them. People take their poses from the game itself, which needs cargo
(`crates/client/examples/poses.rs`).

    pip install bpy==5.3.1 pillow numpy      # Blender as a Python module (Python 3.13)
    python crates/game3d/tools/icons.py [name ...]
"""
import json
import math
import os
import subprocess
import sys
import tempfile

import bpy  # noqa: I001 (bpy must come first: it makes mathutils importable)
from mathutils import Matrix, Vector
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
MODELS = os.path.normpath(os.path.join(HERE, "..", "assets", "models"))
OUT = os.path.normpath(os.path.join(HERE, "..", "assets", "icons"))
SIZE = 256

# ---------------------------------------------------------------- pictures of the models

BUILDINGS = ["generator", "assembler", "server", "office", "copilot_desk", "senior_desk", "label_desk", "coder",
             "reviewer", "coal_mine", "data_mine", "ship_it", "trash", "university", "product_owner", "bug_bash",
             "hackathon", "coffee_machine", "splitter", "merger", "filter_splitter",
             "ai_lab", "integration_desk", "app_studio", "eval_bench", "platform_team",
             "summarizer", "fine_tuning_rig", "boardroom",
             "overflow_splitter", "manager", "turbine_hall", "gpu_hall", "swarm", "finisher", "compliance", "simplifier",
             "belt_lift", "belt_lift_exit", "belt_bridge", "belt_bridge_exit", "power_riser", "compute_riser", "power_trunk", "compute_trunk",
             "in_tray", "card_wall", "out_tray", "power_strip", "router", "matching_desk", "screening_bot", "reference_phone",
             "shredder", "sorting_tray", "joining_tray", "reception", "design_studio", "rnd_lab", "product_studio",
             "demo_room", "support_desk", "whiteboard_room", "alignment_office", "product_pod", "design_pod", "support_chatbot"]
ITEMS = ["coal", "data", "code", "code_bad", "feature", "ai_feature", "integration", "app", "eval_report", "platform", "agent_suite", "company", "docs",
         "story", "coffee", "bug", "application", "job_card", "placement", "request", "designed_story", "paper", "reviewed_paper",
         "planned_story", "corrected_story", "accepted_feature", "ticket"]

# icon name -> its models, each turned by some quarter turns
SCENES = {name: [(name, 0)] for name in BUILDINGS}
SCENES["out_tray"] = [("out_tray", 2)]  # read from its back, where the room is
SCENES |= {f"item_{name}": [(f"item_{name}", 0)] for name in ITEMS}
# whoever works there, or is hired: person, pose, and where they are in the building (x, height, z and yaw,
# as in crates/client/src/people.rs)
PEOPLE = {"item_junior": [("junior", "stand_box", (0, 0, 0), 0)], "item_intermediate": [("intermediate", "stand_laptop", (0, 0, 0), 0)],
          "item_senior": [("senior", "stand_mug", (0, 0, 0), 0)]}
SCENES |= {name: [] for name in PEOPLE}
PEOPLE |= {desk: [(who, "type", (0, 0.04, 0.10), 0)]
           for desk, who in (("office", "junior"), ("copilot_desk", "graduate"), ("senior_desk", "senior"), ("label_desk", "barista"))}
PEOPLE |= {"bug_bash": [("intermediate", "type_stool", (0.8, 0.36, -0.05), 0), ("barista", "type_stool", (-0.8, 0.36, -0.05), 0)],
           "hackathon": [("manager", "type_stool", (0.9, 0.36, 0.05), 0), ("junior", "type_stool", (-0.9, 0.36, 0.05), 0)],
           "product_owner": [("manager", "write", (-0.95, 0.36, 2.65), math.pi)],
           "reception": [("barista", "stand_mug", (0.95, 0.36, 0.85), 0)],
           "design_studio": [("barista", "type_stool", (-1.35, 0.36, -0.35), 0)],
           "rnd_lab": [("graduate", "type_stool", (1.95, 0.36, -0.75), 0), ("intermediate", "type_stool", (-1.95, 0.36, -0.75), 0)],
           "demo_room": [("manager", "stand_mug", (1.15, 0.36, 0.3), math.pi)],
           "support_desk": [("barista", "type_stool", (1.9, 0.36, -0.35), 0), ("intermediate", "type_stool", (-1.9, 0.36, -0.35), 0)],
           "whiteboard_room": [("senior", "write", (-0.95, 0.36, 2.55), math.pi)],
           "university": [("graduate", "stand_laptop", (-2.6, 0.3, -3.2), 0)],
           "ai_lab": [("senior", "stand_mug", (1.05, 0.36, -1.6), 0)],
           "integration_desk": [("graduate", "type_stool", (1.0, 0.36, -0.05), 0), ("intermediate", "type_stool", (-1.0, 0.36, -0.05), 0)],
           "app_studio": [("barista", "type_stool", (3.0, 0.36, -1.45), 0), ("junior", "type_stool", (-3.0, 0.36, -1.45), 0)],
           "platform_team": [("manager", "type_stool", (2.9, 4.13, -1.45), 0), ("senior", "type_stool", (0.0, 4.13, -1.45), 0),
                             ("graduate", "type_stool", (-2.9, 4.13, -1.45), 0)],
           "boardroom": [("manager", "type_stool", (3.4, 0.36, 0.85), 0), ("founder", "type_stool", (-1.4, 0.36, 0.85), 0)],
           "coffee_machine": [("barista", "stand_mug", (1.0, 0.36, 1.75), 0)]}
SCENES["belt"] = [("belt_0", 0)]
SCENES |= {f"line_{kind}": [(f"line_{kind}_0_hub", 0), (f"line_{kind}_0_run", 0), (f"line_{kind}_0_run", 2)]
           for kind in ("power", "compute")}


def light(name, energy, angle, rot, color=(1, 1, 1)):
    data = bpy.data.lights.new(name, "SUN")
    data.energy, data.angle, data.color = energy, angle, color
    ob = bpy.data.objects.new(name, data)
    ob.rotation_euler = [math.radians(a) for a in rot]
    bpy.context.scene.collection.objects.link(ob)


def poses():
    """The game's own poses, by name."""
    if not hasattr(poses, "made"):
        out = subprocess.run(["cargo", "run", "-q", "-p", "autonation-client", "--example", "poses"], cwd=HERE, check=True, capture_output=True)
        poses.made = json.loads(out.stdout)
    return poses.made


def posed(who, pose, folder):
    """A copy of a person's model with their bones turned: the importer takes that as their pose."""
    gltf = json.load(open(os.path.join(MODELS, f"person_{who}.gltf")))
    for thing in gltf["buffers"] + gltf["images"]:
        link = os.path.join(folder, thing["uri"])
        os.makedirs(os.path.dirname(link), exist_ok=True)
        if not os.path.exists(link):
            os.symlink(os.path.join(MODELS, thing["uri"]), link)
    bones = [n for n in gltf["nodes"] if n["name"].startswith("bone_")]
    for bone, turn in zip(bones, pose["turns"], strict=True):
        bone["rotation"] = turn
    bones[0]["translation"] = pose["hips"]
    if not pose["carrying"]:
        for n in gltf["nodes"]:
            if n["name"].startswith("carry_"):
                n["scale"] = [0, 0, 0]
    path = os.path.join(folder, f"{who}.gltf")
    json.dump(gltf, open(path, "w"))
    return path


def picture(name):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    points = []
    for file, turns in SCENES[name]:
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=os.path.join(MODELS, f"{file}.gltf"))
        turn = Matrix.Rotation(turns * math.pi / 2, 4, "Z")
        new = set(bpy.data.objects) - before
        for ob in new:
            if ob.parent is None:
                ob.matrix_world = turn @ ob.matrix_world
        bpy.context.view_layer.update()
        points += [ob.matrix_world @ v.co for ob in new if ob.type == "MESH" for v in ob.data.vertices]
    for who, pose, (x, y, z), yaw in PEOPLE.get(name, []):
        before = set(bpy.data.objects)
        with tempfile.TemporaryDirectory() as folder:
            bpy.ops.import_scene.gltf(filepath=posed(who, poses()[pose], folder))
            for image in bpy.data.images:
                if image.filepath and not image.packed_file:
                    image.pack()
        # glTF's (x, y, z) is Blender's (x, -z, y)
        place = Matrix.Translation((x, -z, y)) @ Matrix.Rotation(yaw, 4, "Z")
        new = set(bpy.data.objects) - before
        for ob in new:
            if ob.parent is None:
                ob.matrix_world = place @ ob.matrix_world
        bpy.context.view_layer.update()
        if name.startswith("item_"):
            seen = bpy.context.evaluated_depsgraph_get()
            points += [ob.matrix_world @ v.co for ob in new if ob.type == "MESH" for v in ob.evaluated_get(seen).data.vertices]

    # From above the front right corner (the front is +Y once imported), without perspective.
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    people = name.startswith("item_") and name in PEOPLE
    pitch, yaw = (80, 160) if people else (60, 145)
    rot = Matrix.Rotation(math.radians(yaw), 4, "Z") @ Matrix.Rotation(math.radians(pitch), 4, "X")
    if people:  # head and shoulders
        top = max(p.z for p in points)
        points = [p for p in points if p.z > top * 0.62]
    seen = [rot.inverted() @ p for p in points]
    lo = Vector([min(p[i] for p in seen) for i in range(3)])
    hi = Vector([max(p[i] for p in seen) for i in range(3)])
    mid = (lo + hi) / 2
    cam.matrix_world = rot @ Matrix.Translation((mid.x, mid.y, hi.z + 10))
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = max(hi.x - lo.x, hi.y - lo.y) * 1.06
    cam.data.clip_end = 100

    light("key", 4.0, 0.15, (45, 0, 185), (1.0, 0.96, 0.9))
    light("rim", 1.6, 0.4, (60, 0, 60), (0.8, 0.9, 1.0))
    scene.world = bpy.data.worlds.new("sky")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.85, 0.92, 1.0, 1)
    scene.world.node_tree.nodes["Background"].inputs[1].default_value = 0.9

    scene.render.engine = "CYCLES"
    scene.cycles.samples = 48
    scene.cycles.use_denoising = True
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = SIZE
    scene.view_settings.view_transform = "Standard"
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.filepath = os.path.join(OUT, f"{name}.png")
    bpy.ops.render.render(write_still=True)


# ---------------------------------------------------------------- one-colour signs, on a 24 x 24 grid

def bolt(d):
    d.polygon([(13.5, 2), (5, 13.5), (11, 13.5), (9.5, 22), (19, 9.8), (12.6, 9.8)])


def chip(d):
    d.rounded((6, 6, 18, 18), 1.5, width=2)
    d.box((10, 10, 14, 14))
    for i in (8.5, 12, 15.5):
        for a, b in (((i, 2.5), (i, 6)), ((i, 18), (i, 21.5)), ((2.5, i), (6, i)), ((18, i), (21.5, i))):
            d.line([a, b], 1.7)


def cash(d):
    d.rounded((2, 6, 22, 18), 1.5, width=2)
    d.ring((12, 12), 3, 2)
    d.disc((5.8, 12), 1)
    d.disc((18.2, 12), 1)


def chart(d):
    d.line([(3, 17.5), (9, 11.5), (13, 14.5), (20, 6.5)], 2.4)
    d.polygon([(21.8, 4.2), (21.2, 11), (15.2, 5.2)])
    d.box((3, 20, 21, 21.8))


def people(d):
    d.disc((17.2, 8.6), 2.9)
    d.pie((11.6, 13, 22.8, 26.4), 180, 360)
    d.erase_disc((9, 7.5), 4.7)
    d.erase_rounded((1, 11.3, 17, 30), 8)
    d.disc((9, 7.5), 3.7)
    d.pie((2.2, 12.5, 15.8, 27), 180, 360)
    d.erase((0, 19.7, 24, 24))


def clock(d):
    d.ring((12, 12), 9.5, 2.2)
    d.line([(12, 6.5), (12, 12), (16, 14.2)], 2.2)


def flag(d):
    d.box((4.5, 2.5, 6.7, 22))
    d.polygon([(6.7, 3.5), (20.5, 3.5), (16.5, 8.5), (20.5, 13.5), (6.7, 13.5)])


def lock(d):
    d.arc((7, 2.5, 17, 14), 180, 360, 2.3)
    d.box((7, 8, 9.3, 11))
    d.box((14.7, 8, 17, 11))
    d.rounded((4.5, 10.5, 19.5, 21.5), 1.6)
    d.erase_disc((12, 15.2), 1.7)
    d.erase((11.2, 15.5, 12.8, 18.8))


def check(d):
    d.line([(4, 12.5), (9.8, 18.2), (20.2, 6.4)], 3)


def warning(d):
    d.polygon([(12, 2.5), (22.8, 21), (1.2, 21)])
    d.erase((11, 9, 13, 15.2))
    d.erase_disc((12, 17.8), 1.25)


def hand(d):
    for x, top in ((7.6, 6), (10.6, 3.6), (13.6, 3.6), (16.6, 5.6)):
        d.rounded((x - 1.25, top, x + 1.25, 15), 1.2)
    d.rounded((6.35, 11, 17.85, 21.8), 3.4)
    d.line([(4.2, 11.4), (8, 16.6)], 2.6)


def box(d):
    d.polygon([(12, 2.2), (21, 6.8), (12, 11.4), (3, 6.8)])
    d.polygon([(3, 8.6), (11.2, 12.8), (11.2, 22), (3, 17.6)])
    d.polygon([(21, 8.6), (12.8, 12.8), (12.8, 22), (21, 17.6)])


def network(d):
    d.line([(12, 6), (5, 18)], 1.8)
    d.line([(12, 6), (19, 18)], 1.8)
    d.line([(5, 18), (19, 18)], 1.8)
    for c in ((12, 5.5), (5, 18), (19, 18)):
        d.disc(c, 3.3)


def speech(d):
    d.rounded((2, 3.5, 22, 17), 2.5)
    d.polygon([(6, 16), (13, 16), (6, 22)])
    for x in (7.5, 12, 16.5):
        d.erase_disc((x, 10.2), 1.35)


SIGNS = {"power": bolt, "compute": chip, "cash": cash, "valuation": chart, "people": people, "clock": clock,
         "pitch": flag, "locked": lock, "done": check, "warning": warning, "hand": hand, "shipped": box,
         "model": network, "speech": speech}


class Pen:
    """Draws on the 24 x 24 grid, 8 times too big; the result is shrunk to 96 pixels."""
    K = 32

    def __init__(self):
        self.im = Image.new("L", (24 * self.K, 24 * self.K), 0)
        self.d = ImageDraw.Draw(self.im)

    def k(self, points):
        return [tuple(v * self.K for v in p) for p in points]

    def rect(self, r):
        return [v * self.K for v in r]

    def polygon(self, points):
        self.d.polygon(self.k(points), fill=255)

    def box(self, r):
        self.d.rectangle(self.rect(r), fill=255)

    def rounded(self, r, radius, width=None):
        if width:
            self.d.rounded_rectangle(self.rect(r), radius * self.K, outline=255, width=int(width * self.K))
        else:
            self.d.rounded_rectangle(self.rect(r), radius * self.K, fill=255)

    def line(self, points, width):
        self.d.line(self.k(points), fill=255, width=int(width * self.K), joint="curve")
        for p in (points[0], points[-1]):
            self.disc(p, width / 2)

    def round_box(self, c, r):
        return self.rect((c[0] - r, c[1] - r, c[0] + r, c[1] + r))

    def disc(self, c, r):
        self.d.ellipse(self.round_box(c, r), fill=255)

    def ring(self, c, r, width):
        self.d.ellipse(self.round_box(c, r), outline=255, width=int(width * self.K))

    def pie(self, r, a, b):
        self.d.pieslice(self.rect(r), a, b, fill=255)

    def arc(self, r, a, b, width):
        self.d.arc(self.rect(r), a, b, fill=255, width=int(width * self.K))

    def erase(self, r):
        self.d.rectangle(self.rect(r), fill=0)

    def erase_rounded(self, r, radius):
        self.d.rounded_rectangle(self.rect(r), radius * self.K, fill=0)

    def erase_disc(self, c, r):
        self.d.ellipse(self.round_box(c, r), fill=0)


def sign(name):
    pen = Pen()
    SIGNS[name](pen)
    alpha = pen.im.resize((96, 96), Image.LANCZOS)
    out = Image.new("RGBA", alpha.size, (255, 255, 255, 0))
    out.putalpha(alpha)
    out.save(os.path.join(OUT, f"sign_{name}.png"))


def main():
    os.makedirs(OUT, exist_ok=True)
    wanted = sys.argv[1:]
    for name in SCENES:
        if not wanted or name in wanted:
            picture(name)
    for name in SIGNS:
        if not wanted or f"sign_{name}" in wanted:
            sign(name)


if __name__ == "__main__":
    main()
