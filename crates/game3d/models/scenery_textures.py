"""Makes the textures of the world outside the windows: clouds, leaves and the fronts of the buildings.

    python crates/game3d/models/scenery_textures.py [clouds] [leaves] [fronts]

  - `clouds.png`: the clouds of a photographed sky (Poly Haven, CC0), cut out of its blue, so the game's own
    sky and sun shine behind them. Half a sphere: the width goes round, the top row is overhead. Grey and
    alpha.
  - `leaves.png`: four sprays of leaves (scanned, Poly Haven, CC0), on a clear background, for the trees.
  - `front_*_color.jpg` and `_orm.jpg`: walls with windows that repeat every 12 x 14 m (8 bays, 4 floors),
    drawn here.

Downloads go to the same cache as textures.py. Needs Pillow and numpy.
"""
import json
import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

from textures import CACHE, OUT, QUALITY, download, fetch, load, save, to_srgb

SKY = "kloofendal_48d_partly_cloudy_puresky"
LEAF_MODEL = "island_tree_01"


def cached(url, name):
    os.makedirs(CACHE, exist_ok=True)
    path = os.path.join(CACHE, name)
    if not os.path.exists(path):
        download(url, path)
    return path


def catalogue(asset):
    return json.load(open(cached(f"https://api.polyhaven.com/files/{asset}", f"{asset}.json")))


# ---------------------------------------------------------------- clouds

def read_hdr(path):
    """A Radiance picture with run-length coded rows, in linear light."""
    f = open(path, "rb")
    while f.readline().strip():
        pass
    size = f.readline().split()
    h, w = int(size[1]), int(size[3])
    data = np.frombuffer(f.read(), np.uint8)
    out = np.empty((h, w, 4), np.uint8)
    i = 0
    for y in range(h):
        i += 4
        for c in range(4):
            x = 0
            while x < w:
                n = int(data[i])
                if n > 128:
                    n -= 128
                    out[y, x:x + n, c] = data[i + 1]
                    i += 2
                else:
                    out[y, x:x + n, c] = data[i + 1:i + 1 + n]
                    i += 1 + n
                x += n
    return (out[..., :3] * np.ldexp(1.0, out[..., 3].astype(int) - 136)[..., None]).astype(np.float32)


def blurred(a, r):
    """Blurred (three box blurs), and joined up where the picture's ends meet."""
    m = 4 * r
    a = np.concatenate([a[:, -m:], a, a[:, :m]], 1).astype(np.float64)
    for axis in (0, 1):
        for _ in range(3):
            pad = [(0, 0), (0, 0)]
            pad[axis] = (r + 1, r)
            total = np.cumsum(np.pad(a, pad, mode="edge"), axis=axis)
            n = total.shape[axis]
            a = (np.take(total, range(2 * r + 1, n), axis) - np.take(total, range(n - 2 * r - 1), axis)) / (2 * r + 1)
    return a[:, m:-m].astype(np.float32)


def clouds():
    url = catalogue(SKY)["hdri"]["4k"]["hdr"]["url"]
    sky = read_hdr(cached(url, f"{SKY}_4k.hdr"))
    sky = sky[:sky.shape[0] // 2]
    h, w = sky.shape[:2]
    # how grey each spot is; the clear sky around it is the bluest it gets nearby
    grey = sky[..., 0] / np.maximum(sky[..., 2], 1e-4)
    ny, nx = 16, 32
    clear = np.array([[np.percentile(grey[i * h // ny:(i + 1) * h // ny, j * w // nx:(j + 1) * w // nx], 8) for j in range(nx)] for i in range(ny)], np.float32)
    clear = np.minimum(clear, np.percentile(clear, 30, axis=1, keepdims=True) * 1.15)
    clear = np.asarray(Image.fromarray(clear).resize((w, h), Image.BICUBIC))
    alpha = np.clip((grey - clear - 0.05) / np.maximum(0.85 - clear, 0.05), 0, 1)
    alpha = alpha * alpha * (3 - 2 * alpha)
    above = np.linspace(90, 0, h)[:, None]
    alpha = (alpha * np.clip((above - 1.0) / 4, 0, 1)).astype(np.float32)
    # their edges take the light of the cloud next to them, not of the blue they mix with
    light = sky @ np.array([0.2126, 0.7152, 0.0722], np.float32)
    light = np.minimum(light, 3.0)
    solid = alpha ** 4
    spread = blurred(light * solid, 6) / np.maximum(blurred(solid, 6), 1e-3)
    light = light * alpha + np.maximum(spread, light) * (1 - alpha)
    tone = 1 - np.exp(-1.9 * light)
    out = np.stack([to_srgb(tone), alpha], -1)
    Image.fromarray((np.clip(out, 0, 1) * 255 + 0.5).astype(np.uint8), "LA").save(os.path.join(OUT, "clouds.png"), optimize=True)


# ---------------------------------------------------------------- leaves

# colour of the leaves (linear light) and how big they are, for the upper and the lower two sprays
FOLIAGE = [((0.105, 0.165, 0.038), 74), ((0.140, 0.195, 0.050), 52)]


def leaves():
    maps = catalogue(LEAF_MODEL)["gltf"]["1k"]["gltf"]["include"]
    url = maps[f"textures/{LEAF_MODEL}_leaves_diff_1k.jpg"]["url"]
    scan = np.asarray(Image.open(cached(url, f"{LEAF_MODEL}_leaves.jpg")).convert("RGB"), np.float32) / 255
    mask = np.clip((scan.max(-1) - 0.06) / 0.08, 0, 1)
    # the leaves of the picture's upper row, each with its stalk down
    cuts = [(10, 150, 10, 400), (150, 350, 10, 390), (510, 640, 10, 400), (690, 830, 10, 410)]
    rnd = np.random.default_rng(4)
    size = 512
    sheet = Image.new("RGBA", (2 * size, 2 * size))
    for q in range(4):
        tint, length = FOLIAGE[q // 2]
        single = []
        for x0, x1, y0, y1 in cuts:
            piece, m = scan[y0:y1, x0:x1], mask[y0:y1, x0:x1]
            light = piece.mean(-1)
            detail = np.clip(light / light[m > 0.5].mean(), 0.3, 1.9)
            col = to_srgb(np.array(tint) * detail[..., None])
            single.append(Image.fromarray((np.dstack([col, m]) * 255).astype(np.uint8), "RGBA"))
        # twice as big, then down, for smooth edges
        spray = Image.new("RGBA", (2 * size, 2 * size))
        pen = ImageDraw.Draw(spray)
        foot = np.array([size, 1.6 * size])
        twigs = []
        for k in range(9):
            a = math.radians(-90 + (k - 4) * 23 + rnd.uniform(-7, 7))
            reach = size * rnd.uniform(0.95, 1.2) * (1 - 0.06 * abs(k - 4))
            tip = foot + reach * np.array([math.cos(a), math.sin(a)])
            bend = (foot + tip) / 2 + rnd.uniform(-40, 40, 2)
            points = [foot * (1 - t) ** 2 + 2 * bend * t * (1 - t) + tip * t * t for t in np.linspace(0, 1, 12)]
            pen.line([tuple(p) for p in points], fill=(62, 48, 34, 255), width=7)
            twigs.append(points)
        spots = [(t, i, side) for t in twigs for i in range(3, 12) for side in (-1, 1)] * 2
        rnd.shuffle(spots)
        for n, (t, i, side) in enumerate(spots):
            t, i, side = list(t), int(i), int(side)
            way = np.array(t[i]) - np.array(t[i - 1])
            turn = math.degrees(math.atan2(-way[1], way[0])) - 90 + side * rnd.uniform(15, 75)
            leaf = single[rnd.integers(len(single))]
            k = 2 * length * rnd.uniform(0.75, 1.2) / leaf.height
            leaf = leaf.resize((max(4, int(leaf.width * k * rnd.uniform(0.7, 1.05))), int(leaf.height * k)), Image.LANCZOS)
            # the ones laid first are deep in the shade
            shade = 0.45 + 0.65 * n / len(spots) + rnd.uniform(-0.08, 0.08)
            r, g, b, m = leaf.split()
            leaf = Image.merge("RGBA", [c.point(lambda v: min(255, int(v * shade ** 0.45))) for c in (r, g, b)] + [m])
            # turn it round its stalk
            box = Image.new("RGBA", (leaf.height * 2, leaf.height * 2))
            box.paste(leaf, (leaf.height - leaf.width // 2, 0))
            box = box.rotate(turn, Image.BICUBIC)
            at = np.array(t[i]) - leaf.height
            layer = Image.new("RGBA", spray.size)
            layer.paste(box, (int(at[0]), int(at[1])))
            spray = Image.alpha_composite(spray, layer)
        # with a clear edge, so that no spray shows in its neighbour's corner
        edge = 20
        spray = spray.resize((size - 2 * edge, size - 2 * edge), Image.LANCZOS)
        sheet.paste(spray, (q % 2 * size + edge, q // 2 * size + edge))
    # clear spots get the leaves' colour too, or edges turn dark when the picture is made smaller
    a = np.asarray(sheet, np.float32)
    col, m = a[..., :3], a[..., 3:] / 255
    fill = col[m[..., 0] > 0.9]
    top, low = (a[:size][m[:size, :, 0] > 0.9][:, :3].mean(0), a[size:][m[size:, :, 0] > 0.9][:, :3].mean(0))
    assert len(fill)
    around = np.where(np.arange(2 * size)[:, None, None] < size, top, low)
    out = np.dstack([col * m + around * (1 - m), m * 255])
    Image.fromarray(out.astype(np.uint8), "RGBA").quantize(255, method=Image.Quantize.FASTOCTREE).save(os.path.join(OUT, "leaves.png"), optimize=True)


# ---------------------------------------------------------------- fronts

FRONT = (12.0, 14.0)  # metres the picture covers
PX = 1024


class Front:
    """A picture of a wall being drawn: colour (linear), roughness and metalness, in metres from its lower left."""

    def __init__(self, base, rough):
        self.color = np.empty((PX, PX, 3), np.float32)
        self.color[:] = base
        self.rough = np.full((PX, PX), rough, np.float32)
        self.metal = np.zeros((PX, PX), np.float32)
        self.rnd = np.random.default_rng(11)

    def rect(self, x0, z0, x1, z1, color=None, rough=None, metal=None, times=None):
        a, b = round(x0 / FRONT[0] * PX), round(x1 / FRONT[0] * PX)
        c, d = PX - round(z1 / FRONT[1] * PX), PX - round(z0 / FRONT[1] * PX)
        part = (slice(max(c, 0), max(d, c + 1)), slice(max(a, 0), max(b, a + 1)))
        if times is not None:
            self.color[part] *= times
        if color is not None:
            self.color[part] = color
        if rough is not None:
            self.rough[part] = rough
        if metal is not None:
            self.metal[part] = metal

    def pane(self, x0, z0, x1, z1, tint=(0.035, 0.055, 0.07)):
        """Glass, with a room behind it: a blind half down, a lit ceiling, or just the dark."""
        r = self.rnd
        self.rect(x0, z0, x1, z1, np.array(tint) * r.uniform(0.7, 1.3), 0.07, 0.35)
        h = z1 - z0
        what = r.random()
        if what < 0.35:
            drop = h * r.choice([0.3, 0.5, 0.75, 1.0])
            self.rect(x0, z1 - drop, x1, z1, np.array([0.34, 0.33, 0.30]) * r.uniform(0.6, 1.1), 0.3, 0.0)
        elif what < 0.55:
            self.rect(x0, z1 - 0.18 * h, x1, z1 - 0.08 * h, (0.75, 0.68, 0.52), 0.3, 0.0)
        # the shade of the wall above it
        self.rect(x0, z1 - 0.12, x1, z1, times=0.35)

    def write(self, name):
        noise = np.random.default_rng(3).random((PX // 8, PX // 8)).astype(np.float32)
        stain = np.asarray(Image.fromarray(noise).resize((PX, PX), Image.BICUBIC))
        self.color *= (0.93 + 0.14 * stain)[..., None]
        save(to_srgb(self.color), os.path.join(OUT, f"front_{name}_color.jpg"))
        orm = np.stack([np.ones_like(self.rough), self.rough, self.metal], -1).reshape(PX // 2, 2, PX // 2, 2, 3).mean((1, 3))
        save(orm, os.path.join(OUT, f"front_{name}_orm.jpg"))


def front_glass():
    """A curtain wall: all glass, in thin frames, with a dark band at each floor."""
    f = Front((0.05, 0.05, 0.055), 0.4)
    for floor in range(4):
        z = floor * 3.5
        for bay in range(8):
            x = bay * 1.5
            f.pane(x + 0.03, z + 0.9, x + 1.47, z + 3.47, tint=(0.05, 0.085, 0.105))
            f.rect(x + 0.03, z + 0.03, x + 1.47, z + 0.87, np.array([0.035, 0.06, 0.075]) * f.rnd.uniform(0.85, 1.15), 0.12, 0.5)
        f.rect(0, z + 0.85, 12, z + 0.92, (0.30, 0.31, 0.32), 0.35, 0.8)
    for bay in range(9):
        f.rect(bay * 1.5 - 0.035, 0, bay * 1.5 + 0.035, 14, (0.30, 0.31, 0.32), 0.35, 0.8)
    f.write("glass")


def front_ribbon():
    """Pale concrete bands and long rows of windows."""
    wall = np.array([0.52, 0.49, 0.44])
    f = Front(wall, 0.85)
    for floor in range(4):
        z = floor * 3.5
        for bay in range(8):
            f.pane(bay * 1.5 + 0.04, z + 1.0, bay * 1.5 + 1.46, z + 2.75)
            f.rect(bay * 1.5 - 0.04, z + 1.0, bay * 1.5 + 0.04, z + 2.75, (0.10, 0.10, 0.10), 0.4, 0.5)
        f.rect(11.96, z + 1.0, 12, z + 2.75, (0.10, 0.10, 0.10), 0.4, 0.5)
        # the sill, the rain's marks under it and the joints of the panels
        f.rect(0, z + 0.92, 12, z + 1.0, wall * 1.25)
        for _ in range(26):
            x, w = f.rnd.uniform(0, 11.8), f.rnd.uniform(0.03, 0.16)
            f.rect(x, z + 0.92 - f.rnd.uniform(0.2, 0.9), x + w, z + 0.92, times=f.rnd.uniform(0.84, 0.95))
        for x in (0.0, 3.0, 6.0, 9.0):
            f.rect(x - 0.012, z + 2.75, x + 0.012, z + 3.5, times=0.55)
            f.rect(x - 0.012, z, x + 0.012, z + 0.92, times=0.55)
        f.rect(0, z + 3.48, 12, z + 3.5, times=0.55)
    f.write("ribbon")


def front_brick():
    """Red brick (the shared scan) with a tall window in every bay."""
    f = Front((0.3, 0.1, 0.07), 0.85)
    from textures import to_lin
    brick = to_lin(load(fetch("red_brick_03", "diff")))
    # the scan covers 2 m
    k = PX * 2 / FRONT[0], PX * 2 / FRONT[1]
    one = np.asarray(Image.fromarray((to_srgb(brick) * 255).astype(np.uint8)).resize((round(k[0]), round(k[1])), Image.LANCZOS), np.float32) / 255
    f.color = to_lin(np.tile(one, (8, 7, 1))[:PX, :PX]).astype(np.float32)
    stone = (0.45, 0.42, 0.36)
    for floor in range(4):
        z = floor * 3.5
        for bay in range(4):
            x = bay * 3.0 + 0.6
            f.rect(x - 0.12, z + 0.72, x + 1.92, z + 0.9, stone, 0.8)
            f.rect(x - 0.06, z + 2.95, x + 1.86, z + 3.2, stone, 0.8)
            f.rect(x, z + 0.9, x + 1.8, z + 2.95, (0.06, 0.065, 0.06), 0.5, 0.2)
            for i in range(3):
                for j in range(3):
                    f.pane(x + 0.07 + i * 0.57, z + 0.97 + j * 0.66, x + 0.59 + i * 0.57, z + 1.58 + j * 0.66)
    f.write("brick")


def front_flats():
    """Homes: painted render, a window and a balcony door by turns, curtains."""
    wall = np.array([0.66, 0.60, 0.50])
    f = Front(wall, 0.9)
    for floor in range(4):
        z = floor * 3.5
        for bay in range(4):
            x = bay * 3.0
            if bay % 2 == 0:
                f.rect(x + 0.55, z + 0.08, x + 2.45, z + 2.62, (0.75, 0.74, 0.70), 0.5)
                f.pane(x + 0.63, z + 0.16, x + 1.46, z + 2.54)
                f.pane(x + 1.54, z + 0.16, x + 2.37, z + 2.54)
            else:
                f.rect(x + 0.75, z + 0.95, x + 2.25, z + 2.62, (0.75, 0.74, 0.70), 0.5)
                f.pane(x + 0.83, z + 1.03, x + 1.46, z + 2.54)
                f.pane(x + 1.54, z + 1.03, x + 2.17, z + 2.54)
                f.rect(x + 0.68, z + 0.86, x + 2.32, z + 0.95, wall * 1.2)
        f.rect(0, z + 3.42, 12, z + 3.5, wall * 0.72)
    f.write("flats")


def fronts():
    for f in (front_glass, front_ribbon, front_brick, front_flats):
        f()


def main():
    for what in sys.argv[1:] or ["clouds", "leaves", "fronts"]:
        {"clouds": clouds, "leaves": leaves, "fronts": fronts}[what]()
        print("made", what)


if __name__ == "__main__":
    main()
