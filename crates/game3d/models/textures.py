"""Makes the shared texture sets the 3D models use, from CC0 scans on Poly Haven (polyhaven.com).

Each surface is a scan tinted to a colour of the clean-industrial look: the scan gives the light and dark
detail, the tint gives the colour. Writes, for every surface, `<name>_color.jpg`, `<name>_orm.jpg`
(glTF packing: R occlusion, G roughness, B metalness), and one `<scan>_normal.jpg` per scan (OpenGL, as
glTF wants), shared by the surfaces made from it.

    python crates/game3d/models/textures.py [name ...]  # into crates/game3d/assets/models/textures/

The clouds, the leaves and the fronts of the far buildings are in scenery_textures.py.

Downloads go to a cache (~/.cache/autonation-textures). Needs Pillow and numpy.
"""
import json
import math
import os
import sys
import urllib.request

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "assets", "models", "textures")
CACHE = os.path.expanduser("~/.cache/autonation-textures")
SIZE = 1024
QUALITY = 85
# outdoors, never seen from near: half the size, to save memory (phones play the web build)
HALF = {"asphalt", "paving", "bark", "stucco", "stucco_rose", "stucco_blue", "stucco_green", "stucco_dark", "cobble", "slabs", "checker",
        "roof_tiles", "marble", "planks"}

# surface: (scan, tint in sRGB or None to keep the scan's colour, how much of the scan's own hue to keep,
#           roughness = a + b * scan roughness or None for
#           no map of it, metalness)
SURFACES = {
    "cladding": ("corrugated_iron", (0.80, 0.78, 0.72), 0.0, (0.25, 0.5), 0.0),
    "teal": ("blue_metal_plate", (0.04, 0.33, 0.37), 0.0, (0.2, 0.45), 0.0),
    "dark": ("blue_metal_plate", (0.22, 0.24, 0.27), 0.0, (0.2, 0.4), 0.5),
    "yellow": ("blue_metal_plate", (0.95, 0.70, 0.08), 0.0, (0.2, 0.45), 0.0),
    "red": ("blue_metal_plate", (0.75, 0.08, 0.06), 0.0, (0.2, 0.45), 0.0),
    "white": ("blue_metal_plate", (0.85, 0.85, 0.83), 0.0, (0.15, 0.4), 0.0),
    "steel": ("blue_metal_plate", (0.62, 0.62, 0.64), 0.0, (0.15, 0.4), 1.0),
    "concrete": ("concrete_floor_worn_001", None, 1.0, (0.1, 0.9), 0.0),
    "wood": ("wood_table_001", None, 1.0, (0.05, 0.8), 0.0),
    "carpet": ("dirty_carpet", (0.22, 0.25, 0.30), 0.3, (0.3, 0.7), 0.0),
    "fabric": ("rough_linen", (0.38, 0.42, 0.48), 0.0, (0.5, 0.5), 0.0),
    "grass": ("leafy_grass", (0.17, 0.285, 0.12), 0.08, None, 0.0),
    "brick": ("red_brick_03", None, 1.0, (0.1, 0.9), 0.0),
    "chair": ("rough_linen", (0.06, 0.06, 0.07), 0.0, (0.4, 0.5), 0.0),
    "asphalt": ("asphalt_02", (0.27, 0.27, 0.28), 0.15, (0.3, 0.7), 0.0),
    "paving": ("rectangular_paving", (0.55, 0.53, 0.50), 0.25, (0.3, 0.7), 0.0),
    # walls, floors and roofs seen from the pavement (library/)
    "stucco": ("white_stucco_02", (0.84, 0.77, 0.64), 0.0, (0.4, 0.6), 0.0),
    "stucco_rose": ("white_stucco_02", (0.70, 0.42, 0.34), 0.0, (0.4, 0.6), 0.0),
    "stucco_blue": ("white_stucco_02", (0.36, 0.49, 0.56), 0.0, (0.4, 0.6), 0.0),
    "stucco_green": ("white_stucco_02", (0.45, 0.54, 0.42), 0.0, (0.4, 0.6), 0.0),
    "stucco_dark": ("white_stucco_02", (0.17, 0.18, 0.20), 0.0, (0.4, 0.6), 0.0),
    "brick_dark": ("dark_brick_wall", None, 1.0, (0.1, 0.9), 0.0),
    "brick_pale": ("white_sandstone_bricks_03", (0.78, 0.72, 0.62), 0.35, (0.2, 0.8), 0.0),
    "stone": ("large_sandstone_blocks_01", (0.74, 0.70, 0.62), 0.3, (0.2, 0.8), 0.0),
    "planks": ("dark_planks", None, 1.0, (0.1, 0.8), 0.0),
    "cobble": ("cobblestone_floor_08", (0.42, 0.41, 0.40), 0.3, (0.2, 0.8), 0.0),
    "slabs": ("large_grey_tiles", (0.60, 0.58, 0.55), 0.3, (0.2, 0.8), 0.0),
    "checker": ("checkered_pavement_tiles", None, 1.0, (0.1, 0.8), 0.0),
    "roof_tiles": ("clay_roof_tiles_02", None, 1.0, (0.2, 0.8), 0.0),
    "marble": ("marble_01", None, 1.0, (0.05, 0.6), 0.0),
    "bark": ("bark_brown_02", (0.33, 0.27, 0.22), 0.35, (0.4, 0.6), 0.0),
}


def download(url, path):
    # Poly Haven's API asks clients to name themselves and refuses Python's default name
    req = urllib.request.Request(url, headers={"User-Agent": "texture-fetcher/1.0"})
    with urllib.request.urlopen(req) as r, open(path, "wb") as f:
        f.write(r.read())


def fetch(scan, kind):
    """kind: diff, rough, nor_gl. Returns a local path."""
    os.makedirs(CACHE, exist_ok=True)
    path = os.path.join(CACHE, f"{scan}_{kind}.jpg")
    if os.path.exists(path):
        return path
    files_path = os.path.join(CACHE, f"{scan}.json")
    if not os.path.exists(files_path):
        download(f"https://api.polyhaven.com/files/{scan}", files_path)
    files = json.load(open(files_path))
    key = {"diff": "Diffuse", "rough": "Rough", "nor_gl": "nor_gl"}[kind]
    url = files[key]["2k"]["jpg"]["url"]
    download(url, path)
    return path


def to_lin(a):
    return np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)


def to_srgb(a):
    a = np.clip(a, 0, 1)
    return np.where(a <= 0.0031308, a * 12.92, 1.055 * a ** (1 / 2.4) - 0.055)


def load(path, mode="RGB", size=SIZE):
    return np.asarray(Image.open(path).convert(mode).resize((size, size), Image.LANCZOS), dtype=np.float32) / 255.0


def save(a, path):
    Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)).save(path, quality=QUALITY)


def make(name, spec):
    scan, tint, keep, roughness, metal = spec
    size = SIZE // 2 if name in HALF else SIZE
    diff = to_lin(load(fetch(scan, "diff"), size=size))
    if tint is None:
        color = diff
    else:
        lum = diff @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
        detail = np.clip(lum / lum.mean(), 0, 2.5)[..., None]
        tinted = to_lin(np.array(tint, dtype=np.float32)) * detail
        color = tinted * (1 - keep) + diff * keep
    save(to_srgb(color), os.path.join(OUT, f"{name}_color.jpg"))
    if roughness:
        ra, rb = roughness
        rough = load(fetch(scan, "rough"), "L", size)
        orm = np.stack([np.ones_like(rough), ra + rb * rough, np.full_like(rough, metal)], axis=-1)
        save(orm, os.path.join(OUT, f"{name}_orm.jpg"))
    normal = os.path.join(OUT, f"{scan}_normal.jpg")
    if not os.path.exists(normal):
        Image.open(fetch(scan, "nor_gl")).convert("RGB").resize((size, size), Image.LANCZOS).save(normal, quality=QUALITY)


def belt():
    """A belt's running surface, one cell long: drawn, no scan. The game scrolls it along the belt, fast, so
    everything in it runs lengthwise except one worn chevron pointing forward (up in the picture)."""
    w, h = 256, 1024
    rnd = np.random.default_rng(7)
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    # v grows forward; the middle of a belt is where the picture's two sides meet
    u, v = (x / w + 0.5) % 1, 1 - y / h
    across = np.interp(u[0], np.linspace(0, 1, 90), rnd.random(90))
    fine = np.interp(u[0], np.linspace(0, 1, w), rnd.random(w))
    lum = 0.030 + 0.022 * across[None, :] + 0.010 * fine[None, :] + 0.018 * np.exp(-((u - 0.5) / 0.28) ** 2)
    lum = lum * (1 + 0.10 * np.sin(math.tau * (v + 0.2)) * np.sin(math.tau * 2 * u + 1))
    # the chevron: 0.55 m long arms, soft along the way it runs, worn in streaks
    middle = 0.5 + 0.16 * (0.5 - np.abs(u - 0.5) * 2)
    arm = np.clip(1.6 - np.abs(v - middle) / 0.035, 0, 1) * np.clip((0.40 - np.abs(u - 0.5)) / 0.02, 0, 1)
    paint = arm * np.clip(0.55 + 0.6 * across[None, :] - 0.25 * fine[None, :], 0, 1)
    col = lum[..., None] * np.array([1.0, 0.98, 0.95]) * (1 - paint[..., None]) + paint[..., None] * np.array([0.62, 0.42, 0.07])
    save(to_srgb(col), os.path.join(OUT, "belt_color.jpg"))


def main():
    os.makedirs(OUT, exist_ok=True)
    only = sys.argv[1:]
    for name, spec in SURFACES.items():
        if not only or name in only:
            make(name, spec)
            print("made", name)
    belt()
    # the hazard stripes: a drawn texture, no scan
    n = 512
    y, x = np.mgrid[0:n, 0:n]
    band = ((x + y) // (n // 4)) % 2
    col = np.where(band[..., None] == 0, np.array([0.03, 0.03, 0.03]), np.array([0.92, 0.62, 0.05]))
    Image.fromarray((col * 255).astype(np.uint8)).save(os.path.join(OUT, "hazard_color.jpg"), quality=QUALITY)


if __name__ == "__main__":
    main()
