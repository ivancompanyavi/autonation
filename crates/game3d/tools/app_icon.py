"""Draws the game's own icon: a robot coming off the line, one eye not quite right.

    pip install pillow
    python crates/game3d/tools/app_icon.py     # into crates/game3d/icon/

autonation.png is for the window and Linux menus, autonation.ico for the Windows program. The small sizes
leave out what would be a smudge.
"""
import os

from PIL import Image, ImageDraw

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "icon")
# the colours of the interface (src/theme.rs)
GRAPHITE, EDGE = (26, 31, 37), (60, 68, 78)
YELLOW, LIGHT, SHADE = (251, 190, 46), (240, 242, 243), (196, 203, 209)
FACE, TEAL, RED = (20, 24, 29), (97, 204, 207), (255, 120, 102)
SCALE = 4


def draw(size):
    n = size * SCALE
    small = size < 40
    im = Image.new("RGBA", (n, n))
    d = ImageDraw.Draw(im)

    def box(x0, y0, x1, y1, r, **how):
        d.rounded_rectangle([x0 * n, y0 * n, x1 * n - 1, y1 * n - 1], r * n, **how)

    box(0.02, 0.02, 0.98, 0.98, 0.20, fill=GRAPHITE, outline=None if small else EDGE, width=round(0.012 * n))
    # the belt it stands on, striped like every edge in the factory
    belt = Image.new("RGBA", (n, n))
    b = ImageDraw.Draw(belt)
    b.rectangle([0, 0.80 * n, n, n], fill=YELLOW)
    step = 0.32 if small else 0.2
    for i in range(-2, 8):
        x = i * step
        b.polygon([(x * n, n), ((x + step / 2) * n, n), ((x + step / 2 + 0.2) * n, 0.80 * n), ((x + 0.2) * n, 0.80 * n)], fill=GRAPHITE)
    plate = Image.new("L", (n, n))
    ImageDraw.Draw(plate).rounded_rectangle([0.02 * n, 0.02 * n, 0.98 * n - 1, 0.98 * n - 1], 0.20 * n, fill=255)
    im.paste(belt, (0, 0), Image.composite(belt.getchannel("A"), Image.new("L", (n, n)), plate))
    # antenna, ears, head
    d.line([(0.5 * n, 0.14 * n), (0.5 * n, 0.3 * n)], fill=SHADE, width=round(0.045 * n))
    d.ellipse([0.435 * n, 0.07 * n, 0.565 * n, 0.20 * n], fill=YELLOW)
    box(0.12, 0.42, 0.88, 0.62, 0.05, fill=SHADE)
    box(0.18, 0.25, 0.82, 0.80, 0.13, fill=LIGHT)
    box(0.25, 0.36, 0.75, 0.66, 0.07, fill=FACE)
    box(0.32, 0.43, 0.45, 0.59, 0.03, fill=TEAL)
    # the other one is hallucinating
    box(0.55, 0.49 if not small else 0.47, 0.68, 0.55 if not small else 0.57, 0.02, fill=RED)
    return im.resize((size, size), Image.LANCZOS)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    draw(256).save(os.path.join(OUT, "autonation.png"))
    sizes = [16, 24, 32, 48, 64, 128, 256]
    draw(256).save(os.path.join(OUT, "autonation.ico"), sizes=[(s, s) for s in sizes], append_images=[draw(s) for s in sizes[:-1]])
