"""Makes every sound of the 3D game, from nothing but maths (no recordings, so no licence to track).

    pip install numpy scipy soundfile
    python crates/game3d/sounds/build.py [out dir] [name ...]

Writes Ogg Vorbis files to crates/game3d/assets/sounds/ (commit them). Change a sound here and run it
again, never by editing the .ogg. Which sound plays when, and how loud, is in crates/client/src/sound.rs.

How it works: things that are hit are banks of decaying partials (`struck`), machines and air are shaped
noise (`noise`), voices are pulse trains through formants (`murmur`), and rooms are a short burst of
decaying noise to convolve with (`room`). Loops are built on a circle: noise is made in the frequency
domain, tones fit a whole number of cycles and events wrap around the end, so there is no seam.
"""

import sys
import zlib
from pathlib import Path

import numpy as np
import soundfile as sf
from scipy.signal import fftconvolve

SR = 44100
OUT = Path(__file__).resolve().parent.parent / "assets" / "sounds"
rng = np.random.default_rng(0)

CUES, LOOPS = {}, {}


def cue(peak=0.7):
    """A sound heard once, brought to this peak."""
    return lambda f: CUES.setdefault(f.__name__, (f, peak))


def loop(level=0.09):
    """A sound that repeats, brought to this loudness (RMS as the ear weighs it)."""
    return lambda f: LOOPS.setdefault(f.__name__, (f, level))


# ------------------------------------------------------------------ building blocks


def n(seconds):
    return int(round(seconds * SR))


def t(seconds):
    return np.arange(n(seconds)) / SR


def db(x):
    return 10 ** (x / 20)


def noise(seconds, lo, hi, tilt=0.0, soft=0.35):
    """Noise between `lo` and `hi` Hz with soft edges, `tilt` dB per octave. It loops without a seam."""
    size = n(seconds)
    f = np.fft.rfftfreq(size, 1 / SR)
    f[0] = 1.0
    octaves = np.log2(f)
    gain = 1 / (1 + np.exp(-(octaves - np.log2(lo)) / soft * 4)) / (1 + np.exp((octaves - np.log2(hi)) / soft * 4))
    gain *= db(tilt * (octaves - np.log2(np.sqrt(lo * hi))))
    gain[0] = 0
    x = np.fft.irfft(gain * np.exp(2j * np.pi * rng.random(f.size)), size)
    return x / np.sqrt(np.mean(x**2))


def drift(seconds, rate, lo=0.0, hi=1.0):
    """A slow random curve between `lo` and `hi` that changes about `rate` times a second and loops."""
    k = max(int(round(seconds * rate)), 2)
    pts = rng.random(k)
    pos = np.arange(n(seconds)) / n(seconds) * k
    i = pos.astype(int)
    u = pos - i
    u = u * u * (3 - 2 * u)
    return lo + (hi - lo) * (pts[i % k] * (1 - u) + pts[(i + 1) % k] * u)


def tone(seconds, freq, harmonics=(1.0,), wobble=0.0):
    """A steady tone that fits the loop, with the given harmonics and a little slow pitch wobble."""
    f = round(freq * seconds) / seconds
    phase = 2 * np.pi * f * t(seconds)
    if wobble:
        phase = phase + wobble * np.sin(2 * np.pi * np.arange(n(seconds)) / n(seconds) * max(round(seconds * 0.7), 1))
    return sum(a * np.sin(phase * (k + 1) + k * 1.7) for k, a in enumerate(harmonics))


def sweep(seconds, f0, f1, harmonics=(1.0,), curve=1.0):
    """A tone that slides from f0 to f1."""
    u = np.linspace(0, 1, n(seconds)) ** curve
    phase = 2 * np.pi * np.cumsum(f0 * (f1 / f0) ** u) / SR
    return sum(a * np.sin(phase * (k + 1)) for k, a in enumerate(harmonics))


def env(seconds, attack, decay, hold=0.0):
    """Rises in `attack` s, holds, then falls by 60 dB in `decay` s."""
    x = t(seconds)
    up = np.clip(x / max(attack, 1e-4), 0, 1)
    return up * np.exp(-6.9 * np.maximum(x - attack - hold, 0) / decay)


def swell(seconds, power=1.0):
    """Up and down again."""
    return np.sin(np.pi * np.linspace(0, 1, n(seconds))) ** power


PLATE = (1.0, 1.51, 2.09, 2.63, 3.42, 4.17, 5.31, 6.72)
BAR = (1.0, 2.756, 5.404, 8.933)
BELL = (0.5, 1.0, 1.19, 1.5, 2.0, 2.51, 3.01, 4.07)
BOX = (1.0, 1.34, 1.83, 2.21, 2.9)


def struck(seconds, freq, ratios=PLATE, decay=0.3, bright=0.7, attack=0.0008):
    """Something hit once: a bank of partials, the high ones weaker and shorter."""
    x = t(seconds)
    out = np.zeros(x.size)
    for k, r in enumerate(ratios):
        f = freq * r * (1 + 0.006 * (rng.random() - 0.5))
        if f < SR * 0.45:
            out += bright**k * np.exp(-6.9 * x / (decay / (1 + 0.35 * k))) * np.sin(2 * np.pi * f * x + rng.random() * 6.28)
    return out * np.clip(x / attack, 0, 1)


def thump(seconds=0.3, freq=60, drop=2.2, decay=0.2):
    """A heavy thing landing: a sine that falls to `freq`."""
    x = t(seconds)
    f = freq * (1 + (drop - 1) * np.exp(-x * 45))
    return np.sin(2 * np.pi * np.cumsum(f) / SR) * env(seconds, 0.002, decay)


def tick(seconds=0.03, lo=1500, hi=7000, decay=0.02):
    return noise(max(seconds, 0.02), lo, hi) * env(max(seconds, 0.02), 0.0004, decay) * 0.4


class Track:
    """Where sounds are put together. A loop's track is a circle."""

    def __init__(self, seconds, circle=False):
        self.x = np.zeros(n(seconds))
        self.circle = circle

    def add(self, sound, at=0.0, gain=1.0):
        i = n(at)
        if self.circle:
            np.add.at(self.x, np.arange(i, i + sound.size) % self.x.size, sound * gain)
        else:
            sound = sound[: max(self.x.size - i, 0)]
            self.x[i : i + sound.size] += sound * gain
        return self

    def room(self, size=0.5, wet=0.2, dark=4500):
        self.x = room(self.x, size, wet, dark, self.circle)
        return self


def room(x, size=0.5, wet=0.2, dark=4500, circle=False):
    """The sound of a hall: `size` is how long it rings (seconds)."""
    ir = noise(size * 1.2, 150, dark, tilt=-2) * env(size * 1.2, 0.012, size)
    ir /= np.sqrt(np.sum(ir**2))
    if circle:
        tail = fftconvolve(np.concatenate([x, x]), ir)[x.size : 2 * x.size]
    else:
        tail = fftconvolve(x, ir)[: x.size]
    return x + wet * tail


def shape(x, lo, hi, circle=False):
    """Keep only `lo`..`hi` Hz, with gentle slopes."""
    pad = 0 if circle else n(0.05)
    y = np.pad(x, (0, pad))
    f = np.maximum(np.fft.rfftfreq(y.size, 1 / SR), 1e-3)
    gain = 1 / np.sqrt(1 + (lo / f) ** 4) / np.sqrt(1 + (f / hi) ** 4)
    return np.fft.irfft(np.fft.rfft(y) * gain, y.size)[: x.size]


def drive(x, amount):
    """Overload it a little, as a tired loudspeaker or motor would."""
    return np.tanh(x * amount) / np.tanh(amount)


def hiss(seconds, lo=1800, hi=9000, attack=0.02):
    """Compressed air let go."""
    return noise(seconds, lo, hi, tilt=-1.5) * env(seconds, attack, seconds * 0.95) * 0.35


def servo(seconds, f0, f1, gain=0.25):
    """A small electric motor turning something."""
    whirr = sweep(seconds, f0, f1, (1, 0.5, 0.35, 0.2, 0.15)) * 0.5 + noise(seconds, 900, 5000) * 0.12
    return whirr * swell(seconds, 0.4) * gain


def scatter(track, make, count, seconds, gain=(0.4, 1.0), evenness=0.0):
    """`count` sounds spread over the track, at random or (evenness 1) regularly."""
    for k in range(count):
        at = (k + (1 - evenness) * rng.random()) * seconds / count
        track.add(make(), at, rng.uniform(*gain))


# ------------------------------------------------------------------ building


@cue(0.8)
def place_building():
    s = Track(1.2)
    s.add(thump(0.5, 46, 2.6, 0.32), 0, 1.0)
    s.add(struck(0.6, 172, PLATE, 0.34, 0.82), 0.004, 0.42)
    s.add(noise(0.25, 200, 2600, tilt=-3) * env(0.25, 0.001, 0.14), 0, 0.28)  # dust and concrete
    s.add(struck(0.25, 640, PLATE, 0.09, 0.8), 0.13, 0.32)  # the bolts catch
    s.add(tick(0.03, 1200, 6000), 0.13, 0.8)
    s.add(hiss(0.45), 0.17, 0.4)
    return s.room(0.7, 0.3).x


def belt_clack(freq):
    s = Track(0.45)
    s.add(thump(0.15, 95, 1.8, 0.08), 0, 0.6)
    s.add(struck(0.2, freq, PLATE, 0.09, 0.78), 0, 0.35)
    s.add(tick(0.03, 900, 6500), 0, 1.0)
    s.add(struck(0.2, freq * 1.37, PLATE, 0.06, 0.78), 0.052, 0.28)
    s.add(tick(0.02, 1800, 8000), 0.052, 0.7)
    return s.room(0.35, 0.18).x


@cue()
def place_belt_1():
    return belt_clack(410)


@cue()
def place_belt_2():
    return belt_clack(455)


def cable_snap(freq):
    s = Track(0.35)
    s.add(noise(0.06, 700, 3500) * swell(0.06, 2), 0, 0.12)  # the sleeve slides on
    s.add(struck(0.08, freq, BOX, 0.035, 0.8), 0.055, 0.6)
    s.add(tick(0.02, 2200, 9000), 0.055, 1.4)
    s.add(tick(0.02, 1400, 6000), 0.092, 0.7)
    return s.room(0.3, 0.12).x


@cue()
def place_cable_1():
    return cable_snap(980)


@cue()
def place_cable_2():
    return cable_snap(1120)


@cue(0.6)
def invalid():
    # knuckles on a hollow steel door, twice: no
    s = Track(0.42)
    for at, f, g in ((0, 176, 1.0), (0.115, 148, 0.9)):
        s.add(struck(0.2, f, BOX, 0.11, 0.55), at, g)
        s.add(noise(0.04, 250, 1400) * env(0.04, 0.001, 0.03), at, 0.35)
    return s.room(0.25, 0.12, 2000).x


@cue(0.6)
def shutter():
    # a chain motor starts, slats roll up one after another, and the door knocks home
    L = 4.0
    s = Track(L + 0.8)
    s.add(thump(0.25, 80, 1.6, 0.12), 0, 0.7)
    s.add(servo(L, 95, 120), 0.05, 0.5)
    at, gap = 0.2, 0.16
    while at < L - 0.1:
        s.add(struck(0.14, rng.uniform(380, 620), PLATE, 0.06, 0.8), at, 0.22)
        s.add(tick(0.03, 900, 5000), at, 0.35)
        gap = 0.10 + 0.08 * abs(at / L - 0.5)
        at += gap * rng.uniform(0.9, 1.1)
    s.add(thump(0.4, 62, 2.0, 0.2), L, 1.0)
    s.add(struck(0.6, 210, PLATE, 0.3, 0.7), L, 0.4)
    return s.room(1.2, 0.35, 5000).x


@cue()
def dismantle():
    s = Track(1.1)
    s.add(sweep(0.26, 95, 210, (1, 0.7, 0.5, 0.4, 0.3, 0.2)) * swell(0.26, 0.5), 0, 0.2)  # power driver
    s.add(noise(0.26, 1200, 6000) * swell(0.26, 0.6), 0, 0.09)
    s.add(tick(0.03, 900, 5000), 0.27, 1.2)
    s.add(struck(0.5, 232, PLATE, 0.26, 0.75), 0.28, 0.4)
    s.add(thump(0.3, 58, 2.0, 0.16), 0.28, 0.7)
    for k in range(6):  # loose parts
        s.add(struck(0.15, rng.uniform(700, 1700), PLATE, 0.07, 0.75), 0.36 + 0.05 * k + 0.02 * rng.random(), 0.16 * 0.8**k)
    return s.room(0.6, 0.25).x


@cue()
def dismantle_small():
    s = Track(0.45)
    s.add(noise(0.05, 900, 5000) * swell(0.05), 0, 0.16)
    s.add(struck(0.15, 560, PLATE, 0.07, 0.8), 0.045, 0.4)
    s.add(tick(0.03, 1200, 7000), 0.045, 1.1)
    s.add(struck(0.12, 890, PLATE, 0.05, 0.75), 0.125, 0.2)
    s.add(struck(0.12, 760, PLATE, 0.05, 0.75), 0.175, 0.11)
    return s.room(0.35, 0.18).x


@cue(0.6)
def rotate():
    s = Track(0.34)
    s.add(servo(0.13, 190, 260), 0, 0.9)
    s.add(struck(0.1, 720, BOX, 0.045, 0.7), 0.125, 0.4)
    s.add(tick(0.02, 1500, 7000), 0.125, 0.9)
    return s.room(0.25, 0.1).x


@cue(0.55)
def pick():
    s = Track(0.16)
    s.add(struck(0.06, 1240, BOX, 0.03, 0.65), 0, 0.5)
    s.add(tick(0.02, 2000, 8000, 0.012), 0, 0.8)
    s.add(tick(0.02, 1200, 4000, 0.012), 0.038, 0.35)
    return s.x


@cue(0.55)
def menu_open():
    # a tablet comes up: air, a slide, a soft two-note glass touch
    s = Track(0.5)
    u = np.linspace(0, 1, n(0.2))
    s.add((noise(0.2, 400, 1800) * (1 - u) + noise(0.2, 1500, 5500) * u) * swell(0.2, 1.3), 0, 0.2)
    s.add(struck(0.3, 587, BAR, 0.22, 0.3, 0.003), 0.09, 0.35)
    s.add(struck(0.3, 880, BAR, 0.24, 0.25, 0.003), 0.145, 0.3)
    s.add(tick(0.02, 1500, 5000), 0.15, 0.25)
    return s.room(0.3, 0.12).x


@cue(0.5)
def menu_close():
    s = Track(0.42)
    u = np.linspace(0, 1, n(0.16))
    s.add((noise(0.16, 1500, 5500) * (1 - u) + noise(0.16, 400, 1800) * u) * swell(0.16, 1.3), 0, 0.18)
    s.add(struck(0.25, 659, BAR, 0.16, 0.25, 0.003), 0.05, 0.28)
    s.add(struck(0.2, 440, BAR, 0.16, 0.25, 0.003), 0.1, 0.32)
    s.add(tick(0.02, 900, 3500), 0.13, 0.4)
    return s.room(0.3, 0.1).x


# ------------------------------------------------------------------ progress


@cue(0.65)
def improve():
    # relays click over, a motor finds a higher gear
    s = Track(1.1)
    s.add(tick(0.02, 1500, 6000), 0, 0.9)
    s.add(tick(0.02, 1800, 7000), 0.06, 0.7)
    s.add(sweep(0.6, 110, 330, (1, 0.5, 0.33, 0.25, 0.15), 0.6) * swell(0.6, 0.7), 0.04, 0.16)
    s.add(noise(0.6, 600, 4000) * swell(0.6, 1.2), 0.04, 0.05)
    for k, f in enumerate((440, 660, 880)):
        s.add(struck(0.6, f, BAR, 0.45, 0.28, 0.004), 0.36 + 0.055 * k, 0.24)
    return s.room(0.6, 0.25).x


@cue(0.75)
def clear_jam():
    # a crowbar, a crunch, and the pressure comes off
    s = Track(1.15)
    grind = noise(0.24, 180, 2400, tilt=-2) * (0.4 + 0.6 * (rng.random(n(0.24) // 420 + 1).repeat(420)[: n(0.24)]))
    s.add(drive(grind * swell(0.24, 0.6), 1.6), 0, 0.3)
    s.add(struck(0.5, 208, PLATE, 0.24, 0.78), 0.22, 0.45)
    s.add(thump(0.3, 62, 2.2, 0.18), 0.22, 0.8)
    s.add(hiss(0.7, 1500, 8000), 0.26, 0.9)
    s.add(struck(0.2, 720, PLATE, 0.08), 0.42, 0.13)
    return s.room(0.6, 0.25).x


@cue(0.65)
def buy():
    # a till: keys, bell, drawer, coins
    s = Track(1.5)
    s.add(tick(0.03, 900, 4500), 0, 1.0)
    s.add(struck(0.1, 340, BOX, 0.06, 0.7), 0, 0.35)
    for f, g in ((2093, 0.3), (2637, 0.2)):
        s.add(struck(1.2, f, BELL, 0.95, 0.5), 0.085, g)
    s.add(noise(0.16, 250, 2200) * swell(0.16), 0.1, 0.14)
    s.add(thump(0.2, 105, 1.6, 0.1), 0.25, 0.5)
    for k in range(9):
        s.add(struck(0.12, rng.uniform(3200, 6400), BAR, 0.08, 0.55), 0.27 + 0.028 * k + 0.012 * rng.random(), 0.09)
    return s.room(0.5, 0.18).x


def mallet(freq, seconds=0.9, decay=0.7):
    return struck(seconds, freq, (1.0, 3.93, 9.2), decay, 0.3, 0.002)


@cue(0.6)
def step_done():
    s = Track(1.2)
    s.add(tick(0.02, 1000, 4000), 0, 0.25)
    for at, f in ((0, 523.25), (0.11, 783.99)):
        s.add(mallet(f), at, 0.5)
    return s.room(0.8, 0.3).x


@cue(0.7)
def ship():
    # the box shoots off down the line, and the bell on the wall rings for it
    s = Track(1.9)
    s.add(thump(0.25, 72, 2.4, 0.16), 0, 0.9)
    s.add(tick(0.03, 700, 4000), 0, 0.8)
    u = np.linspace(0, 1, n(0.5))
    rush = noise(0.5, 300, 1500) * (1 - u) + noise(0.5, 1500, 7000) * u
    s.add(rush * np.sin(np.pi * u**0.6) ** 2, 0.02, 0.17)
    for at, f, g in ((0.12, 783.99, 0.34), (0.21, 1046.5, 0.34), (0.3, 1567.98, 0.3)):
        s.add(struck(1.4, f, BELL, 1.1, 0.42), at, g)
        s.add(mallet(f / 2, 1.0), at, 0.3)
    return s.room(0.9, 0.3).x


@cue(0.7)
def model_ready():
    # a machine choir wakes up and is very pleased with itself
    s = Track(3.4)
    for k, f in enumerate((146.83, 220.0, 293.66, 369.99, 440.0, 554.37)):
        length = 3.0 - 0.12 * k
        x = t(length)
        voice = sum(np.sin(2 * np.pi * f * (1 + d) * h * x + rng.random() * 6) / h**1.4 for d in (-0.003, 0.0, 0.0035) for h in (1, 2, 3, 4, 5))
        s.add(voice * np.clip(x / 0.5, 0, 1) * np.clip((length - x) / 1.4, 0, 1), 0.12 * k, 0.05)
    for k, f in enumerate((587.33, 739.99, 880.0, 1108.73, 1479.98, 1760.0)):
        s.add(struck(1.4, f, BELL, 1.0, 0.35), 0.1 + 0.115 * k, 0.12)
    s.add(sweep(0.9, 70, 210, (1, 0.4, 0.2)) * swell(0.9), 0, 0.15)
    return s.room(1.6, 0.45, 6000).x


def brass(freq, seconds, bright=1.0):
    x = t(seconds)
    vib = 1 + 0.004 * np.sin(2 * np.pi * 5.2 * x) * np.clip((x - 0.25) * 4, 0, 1)
    phase = 2 * np.pi * freq * np.cumsum(vib) / SR
    level = np.clip(x / 0.045, 0, 1) * (0.72 + 0.28 * np.exp(-x * 7)) * np.clip((seconds - x) / 0.09, 0, 1)
    out = np.zeros(x.size)
    for h in range(1, 15):
        if freq * h < 9000:
            # the louder it blows, the brighter it gets
            out += np.sin(phase * h) / h**0.9 * level ** (1 + h * 0.22 / bright)
    return out


def clap():
    f = rng.uniform(750, 2100)
    return noise(0.05, f * 0.6, f * 1.8) * env(0.05, 0.0008, rng.uniform(0.02, 0.045))


@cue(0.8)
def pitch_closed():
    # a cork, a fanfare that thinks it is a much bigger company, and the board's applause
    s = Track(5.2)
    s.add(thump(0.12, 210, 2.5, 0.06), 0, 1.0)
    s.add(tick(0.03, 500, 3500), 0, 1.4)
    s.add(hiss(1.0, 3000, 11000, 0.05), 0.03, 0.45)
    chords = [
        (0.34, 0.15, (196.0, 392.0, 493.88, 587.33)),
        (0.51, 0.15, (196.0, 392.0, 493.88, 587.33)),
        (0.68, 0.36, (196.0, 392.0, 493.88, 783.99)),
        (1.07, 0.36, (174.61, 440.0, 523.25, 698.46)),
        (1.46, 1.5, (130.81, 261.63, 392.0, 523.25, 659.26, 1046.5)),
    ]
    for at, length, notes in chords:
        for f in notes:
            for detune in (0.9985, 1.0018):
                s.add(brass(f * detune, length), at, 0.05)
    for at in (0.34, 0.51, 0.68, 1.07, 1.46):
        s.add(thump(0.5, 65, 1.5, 0.3), at, 0.45)
    s.add(noise(1.8, 3000, 13000, tilt=-1) * env(1.8, 0.004, 1.7), 1.46, 0.07)  # cymbal
    for _ in range(420):
        at = 1.6 + 3.2 * rng.beta(1.6, 2.4)
        s.add(clap(), at, rng.uniform(0.02, 0.07))
    x = s.room(1.3, 0.35, 6500).x
    x[-n(0.4) :] *= np.linspace(1, 0, n(0.4))
    return x


def horn(seconds, freq):
    x = sum(tone(seconds, freq * d, [1 / (h + 1) ** 0.8 for h in range(10)]) for d in (1.0, 1.262))
    return shape(drive(x * 0.5, 1.8), 200, 2300) * np.clip(t(seconds) / 0.02, 0, 1) * np.clip((seconds - t(seconds)) / 0.05, 0, 1)


def crunch(seconds=0.35):
    grit = rng.random(n(seconds) // 330 + 1).repeat(330)[: n(seconds)] ** 2
    return drive(noise(seconds, 140, 3200, tilt=-2.5) * grit * env(seconds, 0.003, seconds), 1.8)


@cue(0.7)
def jam():
    # metal bites metal, then the floor horn, twice
    s = Track(1.5)
    s.add(crunch(0.35), 0, 0.5)
    s.add(struck(0.4, 191, PLATE, 0.2, 0.8), 0.06, 0.4)
    s.add(thump(0.25, 70, 2, 0.15), 0.06, 0.6)
    s.add(horn(0.2, 233), 0.36, 0.3)
    s.add(horn(0.3, 233), 0.64, 0.3)
    return s.room(0.8, 0.3).x


# ------------------------------------------------------------------ the player's feet


def footstep(heel, seconds=0.3):
    s = Track(seconds)
    s.add(thump(0.12, heel, 1.7, 0.055), 0, 0.8)
    s.add(noise(0.03, 450, 3200, tilt=-2) * env(0.03, 0.0008, 0.026), 0, 0.75)
    s.add(noise(0.07, 700, 4500, tilt=-3) * swell(0.07, 1.4), 0.045 + 0.015 * rng.random(), 0.2)  # the sole rolls
    s.add(noise(0.03, 600, 3500, tilt=-3) * env(0.03, 0.001, 0.02), 0.085 + 0.02 * rng.random(), 0.36)
    return s.room(0.45, 0.22, 3500).x


def gravel(heel, seconds=0.32):
    s = Track(seconds)
    s.add(thump(0.1, heel, 1.5, 0.05), 0, 0.45)
    for _ in range(34):
        at = 0.16 * rng.beta(1.3, 2.2)
        f = rng.uniform(900, 4200)
        s.add(noise(0.02, f * 0.7, f * 1.5) * env(0.02, 0.0006, rng.uniform(0.005, 0.016)), at, rng.uniform(0.05, 0.24))
    return s.x


for i in range(4):
    CUES[f"step_{i + 1}"] = (lambda i=i: footstep((88, 97, 83, 93)[i]), 0.6)
    CUES[f"step_out_{i + 1}"] = (lambda i=i: gravel((74, 80, 70, 77)[i]), 0.6)


@cue(0.5)
def jump():
    s = Track(0.3)
    s.add(noise(0.09, 500, 3800, tilt=-2) * swell(0.09, 1.2), 0, 0.3)
    s.add(thump(0.1, 90, 1.4, 0.05), 0.02, 0.35)
    s.add(noise(0.16, 250, 1300, tilt=-3) * swell(0.16, 2), 0.06, 0.12)  # clothes
    return s.x


@cue(0.7)
def land():
    s = Track(0.5)
    for at, g in ((0, 1.0), (0.028, 0.7)):
        s.add(thump(0.2, 64, 1.9, 0.1), at, 0.8 * g)
        s.add(noise(0.05, 400, 3000, tilt=-3) * env(0.05, 0.0008, 0.035), at, 0.4 * g)
    s.add(noise(0.14, 300, 1800, tilt=-3) * swell(0.14, 2), 0.05, 0.1)
    return s.room(0.5, 0.25, 3000).x


# ------------------------------------------------------------------ machines


def circle(seconds):
    return Track(seconds, circle=True)


def pulses(seconds, rate, sharp):
    """A row of bumps `rate` times a second, 0..1, that fits the loop."""
    k = round(rate * seconds)
    return ((1 + np.cos(2 * np.pi * k * np.arange(n(seconds)) / n(seconds))) / 2) ** sharp


@loop(0.1)
def loop_mine():
    L = 8.0
    s = circle(L)
    s.add(noise(L, 28, 140, tilt=-2) * drift(L, 1.5, 0.7, 1.0), 0, 0.5)
    s.add(tone(L, 49, (1, 0.7, 0.5, 0.3, 0.25, 0.15), 0.6), 0, 0.22)
    hammer = pulses(L, 9, 5) * drift(L, 0.8, 0.35, 1.0)
    s.add(noise(L, 180, 1700, tilt=-3) * hammer, 0, 0.5)
    s.add(noise(L, 1500, 5000, tilt=-2) * hammer, 0, 0.08)
    scatter(s, lambda: struck(0.2, rng.uniform(220, 640), BOX, 0.07, 0.7) + 0.4 * thump(0.2, 80, 1.6, 0.06), 26, L, (0.05, 0.22))  # rocks
    return s.room(0.5, 0.2, 3000).x


@loop(0.1)
def loop_generator():
    L = 6.0
    s = circle(L)
    s.add(tone(L, 50, (1, 0.9, 0.35, 0.5, 0.18, 0.25, 0.1, 0.14), 0.25), 0, 0.3)
    s.add(tone(L, 74.5, (0.6, 0.3, 0.2), 0.8), 0, 0.16)
    s.add(noise(L, 60, 600, tilt=-3) * drift(L, 3, 0.65, 1.0), 0, 0.4)  # the fire
    s.add(noise(L, 700, 4500, tilt=-4), 0, 0.08)
    s.add(tone(L, 1190, (1, 0.3), 1.2) * drift(L, 1, 0.5, 1.0), 0, 0.018)  # the turbine
    return s.room(0.4, 0.15).x


@loop(0.085)
def loop_datamine():
    L = 8.0
    s = circle(L)
    turn = 0.45 + 0.55 * pulses(L, 3.0, 1.5)
    s.add(noise(L, 300, 2200, tilt=-3) * turn, 0, 0.35)
    s.add(tone(L, 98, (1, 0.5, 0.6, 0.2, 0.3, 0.1), 0.7), 0, 0.2)
    s.add(tone(L, 392, (1, 0.2, 0.3), 2.5) * turn, 0, 0.05)
    for k in range(4):
        s.add(servo(0.5, 240, 330 + 40 * (k % 2)), 2 * k + 1.1, 0.55)
        s.add(hiss(0.35, 2000, 8000), 2 * k + 1.62, 0.5)
    # the bits it digs up
    scatter(s, lambda: struck(0.06, rng.choice([1174, 1318, 1568, 1760, 2349]), BAR, 0.035, 0.3), 56, L, (0.03, 0.1), 0.4)
    return s.room(0.4, 0.18).x


@loop(0.08)
def loop_server():
    L = 8.0
    s = circle(L)
    s.add(noise(L, 160, 5200, tilt=-3.5) * drift(L, 0.6, 0.9, 1.0), 0, 0.5)
    for f, g in ((233, 0.07), (237.5, 0.06), (466, 0.035), (702, 0.015)):  # fans almost in step
        s.add(tone(L, f, (1, 0.25), 0.4), 0, g)
    s.add(tone(L, 100, (0.7, 0.5, 0.2, 0.25)), 0, 0.05)
    s.add(tone(L, 5230) * pulses(L, 0.5, 1) * drift(L, 6, 0, 1), 0, 0.004)  # coils under load
    scatter(s, lambda: tick(0.02, 1500, 5200, 0.008), 38, L, (0.05, 0.3))  # disks
    return s.room(0.3, 0.1).x


def key(low=False):
    """One key of a keyboard: down, bottom, up."""
    s = Track(0.13)
    f = rng.uniform(260, 380) if low else rng.uniform(420, 680)
    s.add(struck(0.05, f, BOX, 0.022, 0.75), 0, 0.5)
    s.add(tick(0.02, 1500, 6500, 0.009), 0, 0.9)
    s.add(tick(0.02, 2200, 7500, 0.007), rng.uniform(0.055, 0.085), 0.35)
    return s.x


def typist(s, L, speed, gain, at=0.0):
    """Someone types: bursts of words, with pauses to think."""
    x = at
    while x < at + L - 0.4:
        for _ in range(rng.integers(3, 11)):
            s.add(key(), x % L, gain * rng.uniform(0.5, 1.0))
            x += rng.lognormal(np.log(1 / speed), 0.3)
        s.add(key(low=True), x % L, gain * 1.1)  # space bar
        x += rng.uniform(0.12, 0.2) if rng.random() < 0.65 else rng.uniform(0.5, 1.3)


def murmur(L, voices=4):
    """People talking a few desks away: you hear that they talk, not what they say."""
    total = np.zeros(n(L))
    vowels = [(730, 1090), (270, 2290), (530, 1840), (570, 840), (300, 870), (660, 1720), (490, 1350)]
    for v in range(voices):
        pitch = rng.choice([105, 122, 176, 208]) * rng.uniform(0.95, 1.05)
        line = Track(L, circle=True)
        x = rng.random() * 2
        end = x + L - 0.8
        while x < end:
            for _ in range(rng.integers(4, 11)):  # a phrase
                d = rng.uniform(0.09, 0.22)
                f0 = pitch * rng.uniform(0.88, 1.18)
                buzz = sweep(d, f0 * 1.04, f0 * 0.95, [1 / h for h in range(1, 22)])
                a, b = vowels[rng.integers(len(vowels))]
                syllable = shape(buzz, a * 0.75, a * 1.3) + 0.5 * shape(buzz, b * 0.85, b * 1.15)
                line.add(syllable * swell(d, 0.7), x % L, rng.uniform(0.5, 1.0))
                if rng.random() < 0.35:
                    line.add(noise(0.06, 2500, 6000) * swell(0.06), x % L, 0.05)
                x += d * rng.uniform(0.95, 1.15)
            x += rng.uniform(0.5, 2.2)
        total += line.x * rng.uniform(0.5, 1.0)
    return shape(total, 140, 1900, circle=True)


def mouse_click():
    s = Track(0.12)
    s.add(tick(0.02, 2200, 7000, 0.006), 0, 1.0)
    s.add(tick(0.02, 1800, 6000, 0.006), rng.uniform(0.06, 0.09), 0.7)
    return s.x


def paper():
    d = rng.uniform(0.25, 0.5)
    return noise(d, 1500, 8000, tilt=-1) * swell(d, 1.5) * (0.3 + 0.7 * rng.random(n(d) // 500 + 1).repeat(500)[: n(d)]) * 0.2


@loop(0.07)
def loop_office():
    L = 12.0
    s = circle(L)
    s.add(murmur(L, 3), 0, 0.12)
    typist(s, L, 6.5, 0.5)
    typist(s, L, 8.0, 0.32, 1.3)
    typist(s, L, 5.0, 0.24, 2.1)
    scatter(s, mouse_click, 7, L, (0.15, 0.35))
    scatter(s, paper, 2, L, (0.3, 0.6))
    s.add(noise(L, 120, 1400, tilt=-4), 0, 0.012)
    return s.room(0.5, 0.25, 3500).x


@loop(0.065)
def loop_people():
    L = 12.0
    s = circle(L)
    s.add(murmur(L, 6), 0, 0.3)
    scatter(s, paper, 5, L, (0.3, 0.7))
    scatter(s, lambda: struck(0.25, rng.uniform(150, 230), BOX, 0.1, 0.5), 3, L, (0.1, 0.25))  # chairs
    return s.room(0.7, 0.4, 3000).x


@loop(0.06)
def loop_desk():
    L = 12.0
    s = circle(L)
    typist(s, L, 4.0, 0.45)
    scatter(s, mouse_click, 8, L, (0.3, 0.6))
    scatter(s, paper, 3, L, (0.4, 0.8))
    # a pencil makes a note
    d = 0.9
    s.add(noise(d, 1800, 6000) * pulses(d, 9, 1.5) * swell(d, 0.5), 7.3, 0.05)
    s.add(noise(L, 120, 1400, tilt=-4), 0, 0.012)
    return s.room(0.4, 0.2, 3500).x


@loop(0.07)
def loop_robot():
    # types like nobody can: evenly, and without ever stopping to think
    L = 8.0
    s = circle(L)
    beats = 112
    for k in range(beats):
        if k % 16 != 15:
            s.add(key(low=k % 8 == 0), k * L / beats, 0.42 if k % 4 else 0.6)
    for k in range(8):
        s.add(servo(0.09, 420, 560, 0.2), (k * 16 + 14.6) * L / beats % L, 0.7)
    s.add(tone(L, 120, (1, 0.5, 0.3, 0.2)), 0, 0.02)
    s.add(noise(L, 250, 3500, tilt=-4), 0, 0.035)
    return s.room(0.35, 0.15, 5000).x


@loop(0.075)
def loop_scanner():
    L = 8.0
    s = circle(L)
    where = (1 - np.cos(2 * np.pi * 2 * np.arange(n(L)) / n(L))) / 2  # there and back, twice
    s.add(noise(L, 300, 1300, tilt=-2) * (1 - where) + noise(L, 1200, 4200, tilt=-2) * where, 0, 0.12)
    phase = 2 * np.pi * np.cumsum(180 + 90 * where) / SR
    s.add(sum(np.sin(phase * h) / h**1.3 for h in range(1, 7)) * np.clip(np.abs(np.gradient(where)) * SR * 1.3, 0, 1), 0, 0.09)
    s.add(tone(L, 100, (1, 0.6, 0.3, 0.3)), 0, 0.05)
    for at in (0.0, 4.0):  # the stamp: approved
        s.add(thump(0.2, 92, 1.8, 0.1), at + 0.05, 0.55)
        s.add(struck(0.2, 330, BOX, 0.08, 0.7), at + 0.05, 0.3)
        s.add(tick(0.03, 900, 4000), at + 0.05, 0.6)
    for at in (2.0, 6.0):
        s.add(tick(0.03, 1200, 5000), at, 0.4)
    return s.room(0.4, 0.2).x


@loop(0.095)
def loop_press():
    L = 8.0
    s = circle(L)
    s.add(tone(L, 60, (1, 0.6, 0.4, 0.25, 0.12), 0.4), 0, 0.07)
    s.add(noise(L, 200, 2600, tilt=-4), 0, 0.035)
    for k in range(4):
        at = 2.0 * k
        s.add(servo(0.55, 130, 215), at + 0.05, 0.75)
        s.add(thump(0.4, 44, 2.3, 0.28), at + 0.66, 0.95)
        s.add(struck(0.45, 186 + 4 * (k % 2), PLATE, 0.22, 0.74), at + 0.66, 0.26)
        s.add(noise(0.1, 300, 3000, tilt=-3) * env(0.1, 0.001, 0.07), at + 0.66, 0.2)
        s.add(hiss(0.55), at + 0.86, 0.55)
        s.add(servo(0.35, 200, 150), at + 1.18, 0.5)
        s.add(struck(0.12, 610, PLATE, 0.06, 0.75), at + 1.56, 0.14)
        s.add(tick(0.03, 1300, 6000), at + 1.56, 0.4)
    return s.room(0.6, 0.25).x


@loop(0.07)
def loop_lab():
    # a clean room: soft air, a glowing thing that hums a chord, and a chip pressed on every few seconds
    L = 8.0
    s = circle(L)
    s.add(noise(L, 250, 2400, tilt=-4) * drift(L, 0.4, 0.8, 1.0), 0, 0.22)
    for k, f in enumerate((110, 164.8, 220, 277.2, 415.3)):
        s.add(tone(L, f, (1, 0.3, 0.12), 0.5) * drift(L, 0.35 + 0.1 * k, 0.15, 1.0), 0, 0.055)
    scatter(s, lambda: tone(0.09, rng.choice([1108, 1318, 1661, 2217]), (1, 0.15)) * swell(0.09), 26, L, (0.02, 0.07), 0.5)
    for at in (0.4, 4.4):
        s.add(servo(0.5, 300, 420), at, 0.5)
        s.add(tick(0.03, 1200, 5000), at + 0.55, 0.45)
        s.add(thump(0.15, 120, 1.6, 0.08), at + 0.55, 0.3)
        s.add(servo(0.4, 410, 310), at + 0.8, 0.4)
    return s.room(0.5, 0.25, 6000).x


@loop(0.07)
def loop_patch():
    # a telephone exchange with opinions: relays, plugs going in, a mains hum behind the board
    L = 8.0
    s = circle(L)
    s.add(tone(L, 100, (1, 0.5, 0.35, 0.2, 0.1), 0.4), 0, 0.06)
    s.add(noise(L, 200, 1800, tilt=-4), 0, 0.06)
    scatter(s, lambda: tick(0.02, rng.uniform(900, 2200), 6000), 70, L, (0.02, 0.09), 0.7)
    scatter(s, lambda: tone(0.07, rng.choice([660, 880, 990, 1320]), (1, 0.2)) * swell(0.07), 14, L, (0.02, 0.05), 0.6)
    for at in (1.1, 3.4, 5.2, 7.1):
        s.add(tick(0.04, 500, 3500), at, 0.6)
        s.add(thump(0.12, 150, 1.6, 0.05), at + 0.03, 0.35)
    return s.room(0.4, 0.2, 6000).x


@loop(0.07)
def loop_studio():
    # a print head that runs down the glass and back, over the quiet of people choosing a blue
    L = 8.0
    s = circle(L)
    s.add(noise(L, 200, 1600, tilt=-4) * drift(L, 0.4, 0.8, 1.0), 0, 0.12)
    for k, f in enumerate((174.6, 220, 261.6, 349.2)):
        s.add(tone(L, f, (1, 0.2, 0.1), 0.4) * drift(L, 0.3 + 0.1 * k, 0.2, 1.0), 0, 0.035)
    for at, a, b in ((0.3, 280, 360), (2.3, 360, 290), (4.3, 280, 360), (6.3, 360, 290)):
        s.add(servo(1.5, a, b), at, 0.42)
        s.add(tick(0.03, 1000, 4500), at + 1.55, 0.4)
        s.add(tone(0.25, 1046.5, (1, 0.3)) * swell(0.25), at + 1.6, 0.05)
    scatter(s, lambda: tick(0.02, rng.uniform(1500, 2600), 6000), 34, L, (0.02, 0.05), 0.6)
    return s.room(0.6, 0.3, 6000).x


@loop(0.075)
def loop_tests():
    # tape reels, a sweep over every block, and a verdict: two notes up, or one down
    L = 8.0
    s = circle(L)
    s.add(noise(L, 300, 2200, tilt=-4) * (0.6 + 0.4 * pulses(L, 3, 1)), 0, 0.14)
    s.add(tone(L, 75, (1, 0.6, 0.4, 0.2), 0.5), 0, 0.07)
    for k in range(8):
        at = float(k)
        s.add(servo(0.45, 420, 640), at + 0.05, 0.35)
        s.add(tick(0.03, 1200, 5000), at + 0.52, 0.35)
        if k == 5:
            s.add(tone(0.22, 233, (1, 0.5, 0.3)) * swell(0.22), at + 0.6, 0.14)
        else:
            s.add(tone(0.08, 784, (1, 0.2)) * swell(0.08), at + 0.6, 0.09)
            s.add(tone(0.1, 1174.7, (1, 0.2)) * swell(0.1), at + 0.7, 0.09)
    return s.room(0.4, 0.2, 6000).x


@loop(0.08)
def loop_platform():
    # steel that carries a lot: a low hum with a slow pulse, keys above, a dish that turns
    L = 8.0
    s = circle(L)
    for k, f in enumerate((55, 82.4, 110, 164.8)):
        s.add(tone(L, f, (1, 0.4, 0.2, 0.1), 0.5) * drift(L, 0.3 + 0.1 * k, 0.4, 1.0), 0, 0.09)
    s.add(noise(L, 120, 1400, tilt=-4) * (0.6 + 0.4 * pulses(L, 0.75, 2)), 0, 0.16)
    scatter(s, lambda: tick(0.02, rng.uniform(1300, 2400), 5500), 60, L, (0.02, 0.05), 0.7)
    for at in (1.0, 5.0):
        s.add(servo(1.2, 150, 175), at, 0.3)
        s.add(struck(0.4, 196, PLATE, 0.2, 0.7), at + 1.25, 0.1)
    return s.room(0.7, 0.3, 4000).x


@loop(0.08)
def loop_weights():
    # a gym with one member: the plates go up, hang, and come down, over a hum that never gets tired
    L = 8.0
    s = circle(L)
    for k, f in enumerate((65.4, 98, 130.8, 196)):
        s.add(tone(L, f, (1, 0.5, 0.25, 0.12), 0.6) * drift(L, 0.4 + 0.1 * k, 0.4, 1.0), 0, 0.08)
    s.add(noise(L, 200, 2600, tilt=-4) * (0.7 + 0.3 * pulses(L, 1.5, 2)), 0, 0.13)
    for k in range(3):
        at = 0.2 + k * 8 / 3
        s.add(servo(1.1, 95, 150), at, 0.5)
        s.add(servo(0.8, 150, 100), at + 1.25, 0.35)
        s.add(thump(0.35, 50, 2.0, 0.2), at + 2.1, 0.7)
        s.add(struck(0.5, 240 + 9 * k, PLATE, 0.25, 0.75), at + 2.1, 0.22)
        s.add(struck(0.3, 330, PLATE, 0.12, 0.7), at + 2.2, 0.1)
    return s.room(0.7, 0.3, 5000).x


@loop(0.07)
def loop_board():
    # a quiet, expensive room: a clock, a pen, somebody agreeing
    L = 8.0
    s = circle(L)
    s.add(noise(L, 100, 900, tilt=-4), 0, 0.12)
    for k, f in enumerate((130.8, 164.8, 196)):
        s.add(tone(L, f, (1, 0.25, 0.1), 0.3) * drift(L, 0.25 + 0.1 * k, 0.1, 0.9), 0, 0.04)
    for k in range(8):
        s.add(tick(0.03, 1500 if k % 2 else 1150, 4500), float(k) + 0.1, 0.55)
        s.add(struck(0.08, 520 if k % 2 else 430, PLATE, 0.03, 0.6), float(k) + 0.1, 0.07)
    for at in (1.4, 4.7):
        s.add(noise(0.5, 1800, 6000, tilt=-3) * swell(0.5), at, 0.05)  # the pen
    scatter(s, lambda: tick(0.02, rng.uniform(1300, 2300), 5000), 26, L, (0.02, 0.05), 0.5)
    s.add(thump(0.14, 170, 1.4, 0.06), 6.35, 0.4)  # the gavel
    s.add(thump(0.14, 170, 1.4, 0.06), 6.62, 0.3)
    return s.room(0.8, 0.35, 5000).x


@loop(0.075)
def loop_dock():
    # rollers waiting for boxes, a van that never turns its engine off
    L = 8.0
    s = circle(L)
    s.add(noise(L, 40, 260, tilt=-3) * (0.6 + 0.4 * pulses(L, 11, 1)), 0, 0.3)
    s.add(tone(L, 27.5, (0.5, 1, 0.6, 0.7, 0.3, 0.3, 0.15), 0.5), 0, 0.12)
    s.add(noise(L, 400, 2600, tilt=-4) * (0.5 + 0.5 * pulses(L, 5.5, 2)), 0, 0.07)
    scatter(s, lambda: struck(0.1, rng.uniform(480, 620), PLATE, 0.04, 0.7), 44, L, (0.02, 0.07), 0.8)
    return s.room(0.5, 0.2, 3500).x


@loop(0.075)
def loop_shredder():
    L = 6.0
    s = circle(L)
    s.add(tone(L, 87, (1, 0.6, 0.7, 0.3, 0.4, 0.2, 0.2), 0.9), 0, 0.17)
    s.add(noise(L, 400, 3800, tilt=-2.5) * (0.5 + 0.5 * pulses(L, 14, 1)) * drift(L, 2, 0.45, 1.0), 0, 0.2)
    s.add(noise(L, 50, 200, tilt=-2), 0, 0.1)
    return s.room(0.35, 0.15, 4000).x


@loop(0.065)
def loop_belt():
    L = 6.0
    s = circle(L)
    s.add(noise(L, 70, 500, tilt=-3) * (0.7 + 0.3 * pulses(L, 7, 1)), 0, 0.3)
    s.add(tone(L, 75, (1, 0.5, 0.35, 0.2), 0.5), 0, 0.08)
    s.add(noise(L, 900, 4500, tilt=-3), 0, 0.045)
    for k in range(42):
        s.add(struck(0.06, 520 + 60 * (k % 3), PLATE, 0.03, 0.65), k * L / 42, 0.05 if k % 7 else 0.1)
    return s.room(0.3, 0.12, 4000).x


@loop(0.065)
def loop_lift():
    # trays on two chains: a geared motor, the chain over its wheels, a tray coming past
    L = 6.0
    s = circle(L)
    s.add(tone(L, 98, (1, 0.6, 0.4, 0.3, 0.15), 0.5) * drift(L, 3, 0.85, 1.0), 0, 0.09)
    s.add(tone(L, 392, (1, 0.4, 0.2), 0.4), 0, 0.02)
    s.add(noise(L, 80, 700, tilt=-3) * (0.7 + 0.3 * pulses(L, 4, 1)), 0, 0.22)
    for k in range(48):
        s.add(struck(0.05, 900 + 90 * (k % 2), PLATE, 0.02, 0.65), k * L / 48, 0.045)
    for k in range(4):
        s.add(struck(0.25, 210, PLATE, 0.09, 0.7), k * L / 4 + 0.2, 0.16)
        s.add(tick(0.03, 900, 3500), k * L / 4 + 0.24, 0.2)
    return s.room(0.4, 0.16, 4500).x


@loop(0.045)
def loop_riser():
    # a lot of current in a small cabinet, and a fan that keeps it from thinking about it
    L = 8.0
    s = circle(L)
    s.add(tone(L, 100, (0.6, 1, 0.3, 0.7, 0.2, 0.45, 0.1, 0.25)) * drift(L, 2, 0.8, 1.0), 0, 0.11)
    s.add(noise(L, 200, 2600, tilt=-3.5), 0, 0.2)
    s.add(tone(L, 187, (1, 0.3), 0.4), 0, 0.03)
    scatter(s, lambda: tick(0.02, 2500, 7000, 0.006), 14, L, (0.03, 0.12))
    return s.room(0.3, 0.12).x


@loop(0.055)
def loop_fault():
    # a motor that tries, stalls and gives up, and the relay that cuts it off
    L = 6.0
    s = circle(L)
    for at, strength in ((0.0, 1.0), (3.0, 0.8)):
        d = 0.75
        groan = drive(sweep(d, 46, 74, (1, 0.8, 0.7, 0.5, 0.4, 0.3, 0.2), 0.5) * 0.6, 1.6) * swell(d, 0.6)
        s.add(groan, at + 0.1, 0.28 * strength)
        for k in range(3):
            s.add(tick(0.02, 1200, 5000), at + 0.92 + 0.07 * k, 0.5 * strength)
            s.add(struck(0.05, 460, BOX, 0.025, 0.7), at + 0.92 + 0.07 * k, 0.18 * strength)
        s.add(struck(0.3, 150, PLATE, 0.14, 0.7), at + 1.14, 0.2 * strength)
    s.add(tone(L, 100, (0.6, 1, 0.3, 0.6, 0.2, 0.4)) * drift(L, 5, 0.3, 1.0), 0, 0.018)
    return s.room(0.5, 0.2).x


@loop(0.075)
def loop_manager():
    # keys struck with authority, a phone nobody picks up, a room that nods
    L = 8.0
    s = circle(L)
    s.add(murmur(L, 3) * drift(L, 0.4, 0.05, 0.9), 0, 0.07)
    s.add(noise(L, 100, 1200, tilt=-4), 0, 0.09)
    for at in (0.2, 0.42, 0.61, 0.95, 2.3, 2.48, 2.8, 5.1, 5.27, 5.6, 5.74, 6.9):
        s.add(key(low=True), at, 0.7)
    for k in range(2):  # another meeting begins
        s.add(tone(0.5, (659.3, 523.3)[k], (1, 0.3, 0.1)) * env(0.5, 0.004, 0.18), 3.6 + 0.22 * k, 0.09)
    s.add(thump(0.14, 150, 1.4, 0.06), 7.3, 0.35)  # a stamp
    s.add(tick(0.03, 900, 4000), 7.3, 0.4)
    return s.room(0.7, 0.3, 5000).x


@loop(0.09)
def loop_swarm():
    # four keyboards out of step, and a hum they all agree on
    L = 8.0
    s = circle(L)
    for beats, late in ((96, 0.0), (104, 0.031), (112, 0.057), (120, 0.013)):
        for k in range(beats):
            if (k + beats) % 14 != 13:
                s.add(key(low=k % 9 == 0), (k * L / beats + late) % L, 0.24)
    for f, g in ((98, 0.05), (98.5, 0.05), (147, 0.03), (196.25, 0.02)):
        s.add(tone(L, f, (1, 0.4, 0.3, 0.1), 0.3) * drift(L, 0.5, 0.6, 1.0), 0, g)
    s.add(noise(L, 250, 4000, tilt=-4), 0, 0.05)
    for k in range(4):
        s.add(servo(0.12, 380 + 40 * k, 520 + 40 * k, 0.2), 1.7 + 1.9 * k, 0.5)
    return s.room(0.4, 0.18, 5000).x


@loop(0.1)
def loop_turbine():
    # the generator's big sister: a deeper hum, more fire, and a whistle that never drops
    L = 8.0
    s = circle(L)
    s.add(tone(L, 50, (1, 1.0, 0.5, 0.6, 0.25, 0.3, 0.12, 0.15), 0.2), 0, 0.3)
    s.add(tone(L, 37.5, (1, 0.5, 0.2), 0.5), 0, 0.22)
    s.add(noise(L, 40, 500, tilt=-3) * drift(L, 2.5, 0.7, 1.0), 0, 0.5)
    s.add(noise(L, 900, 5500, tilt=-3.5) * drift(L, 0.5, 0.8, 1.0), 0, 0.1)
    s.add(tone(L, 1480, (1, 0.35, 0.1), 0.8) * drift(L, 0.6, 0.6, 1.0), 0, 0.02)
    s.add(tone(L, 985, (1, 0.2), 0.8), 0, 0.015)
    scatter(s, lambda: thump(0.18, rng.uniform(70, 110), 1.6, 0.06) + 0.3 * struck(0.18, rng.uniform(220, 500), BOX, 0.06, 0.7), 14, L, (0.05, 0.16))  # coal
    return s.room(0.7, 0.25).x


@loop(0.09)
def loop_gpus():
    # chillers over a wall of fans: the sound of money turning into heat
    L = 8.0
    s = circle(L)
    s.add(noise(L, 120, 4200, tilt=-3.2) * drift(L, 0.5, 0.92, 1.0), 0, 0.5)
    chop = 0.7 + 0.3 * pulses(L, 11, 1)
    s.add(noise(L, 60, 500, tilt=-3) * chop, 0, 0.4)  # the big blades on the roof
    for f, g in ((174, 0.07), (177, 0.06), (261, 0.04), (524, 0.02), (786, 0.01)):
        s.add(tone(L, f, (1, 0.3, 0.1), 0.4), 0, g)
    s.add(tone(L, 60, (1, 0.6, 0.3, 0.2)), 0, 0.09)
    scatter(s, lambda: tick(0.02, 1500, 5200, 0.008), 30, L, (0.03, 0.15))
    return s.room(0.5, 0.18).x


@loop(0.055)
def loop_match():
    # two sheets, one press: thump, you're hired
    L = 8.0
    s = circle(L)
    for k in range(4):
        at = 2.0 * k
        s.add(paper(), at + 0.1, 0.8)
        s.add(paper(), at + 0.7, 0.6)
        s.add(servo(0.2, 260, 200), at + 1.2, 0.2)
        s.add(thump(0.2, 95, 1.8, 0.09), at + 1.45, 0.6)
        s.add(tick(0.03, 900, 4200), at + 1.45, 0.5)
        s.add(tone(0.6, 1980, (1, 0.4)) * env(0.6, 0.002, 0.16), at + 1.6, 0.03)
    return s.room(0.35, 0.18, 5000).x


@loop(0.055)
def loop_screening():
    # it reads a page in one breath and has an opinion: two notes up, or two notes down
    L = 9.0
    s = circle(L)
    s.add(tone(L, 140, (1, 0.5, 0.3)), 0, 0.02)
    for k in range(6):
        at = 1.5 * k
        s.add(paper(), at, 0.7)
        s.add(servo(0.5, 380, 520, 0.2), at + 0.35, 0.25)
        for j, f in enumerate((660, 880) if k % 2 == 0 else (560, 420)):
            s.add(tone(0.12, f, (1, 0.3, 0.1)) * swell(0.12, 0.5), at + 1.0 + 0.13 * j, 0.09)
    return s.room(0.3, 0.15, 5500).x


@loop(0.055)
def loop_references():
    # it dials, it rings, somebody far away has all the time in the world
    L = 18.0
    s = circle(L)
    x = 0.2
    for digit in (4, 7, 3, 9, 5):
        s.add(noise(0.25, 900, 3500, tilt=-1) * swell(0.25), x, 0.05)
        for k in range(digit):
            s.add(tick(0.02, 1800, 5200, 0.007), x + 0.3 + 0.07 * k, 0.4)
        x += 0.55 + 0.07 * digit
    for k in range(2):
        ring = tone(1.2, 425, (1, 0.2)) * swell(1.2, 0.15)
        s.add(ring, x + 0.4 + 2.4 * k, 0.05)
    talk = murmur(L, 1) * np.clip((t(L) - 10.5) * 2, 0, 1) * np.clip((17.4 - t(L)) * 2, 0, 1)
    s.add(shape(talk, 350, 2600), 0, 0.3)  # through the receiver
    s.add(struck(0.3, 900, PLATE, 0.12, 0.6), 17.5, 0.25)  # it hangs up
    return s.room(0.35, 0.18, 4500).x


# ------------------------------------------------------------------ backgrounds (stereo)


@loop(0.05)
def room_():
    L = 20.0
    sides = []
    creaks = [(rng.random() * L, rng.uniform(240, 520), rng.uniform(0.2, 0.8)) for _ in range(5)]
    thuds = [(rng.random() * L, rng.uniform(45, 70), rng.uniform(0.2, 0.8)) for _ in range(4)]
    for side in (0, 1):
        s = circle(L)
        s.add(noise(L, 40, 420, tilt=-4) * drift(L, 0.3, 0.85, 1.0), 0, 0.5)  # ventilation
        s.add(noise(L, 400, 3000, tilt=-5), 0, 0.05)
        s.add(tone(L, 100 + 0.05 * side, (0.5, 1, 0.1, 0.35)), 0, 0.03)  # lamps
        for at, f, pan in creaks:  # the roof cools down
            s.add(struck(0.5, f, PLATE, 0.3, 0.6, 0.02), at, 0.05 * (pan if side else 1 - pan))
        for at, f, pan in thuds:  # somebody else's machine
            s.add(thump(0.6, f, 1.3, 0.4), at, 0.25 * (pan if side else 1 - pan))
        sides.append(s.room(2.2, 0.8, 1800).x)
    return np.stack(sides, 1)


@loop(0.04)
def yard():
    L = 24.0
    gust = drift(L, 0.35, 0.25, 1.0)

    def bird():
        song = Track(1.2)
        base = rng.uniform(2600, 4300)
        for k in range(rng.integers(2, 6)):
            d = rng.uniform(0.05, 0.12)
            song.add(sweep(d, base * rng.uniform(0.9, 1.25), base * rng.uniform(0.8, 1.2), (1, 0.08)) * swell(d), 0.15 * k + 0.02 * rng.random(), 0.8)
        return song.x

    birds = [(rng.random() * L, bird(), rng.random(), rng.uniform(0.02, 0.07)) for _ in range(9)]
    sides = []
    for side in (0, 1):
        s = circle(L)
        s.add(noise(L, 90, 700, tilt=-3) * gust * drift(L, 0.8, 0.7, 1.0), 0, 0.4)
        s.add(noise(L, 700, 3500, tilt=-3) * gust**2, 0, 0.07)
        s.add(noise(L, 35, 160, tilt=-3) * drift(L, 0.2, 0.6, 1.0), 0, 0.25)  # a road far away
        for at, song, pan, g in birds:
            s.add(song, at, g * (0.25 + 0.75 * (pan if side else 1 - pan)))
        sides.append(s.room(0.8, 0.25, 6000).x)
    return np.stack(sides, 1)


@loop(0.045)
def office_air():
    # soft air, the odd phone two desks away, and people who agree about something
    L = 21.0
    rings = [(rng.random() * L, rng.uniform(0.3, 0.7)) for _ in range(2)]
    sides = []
    for side in (0, 1):
        s = circle(L)
        s.add(noise(L, 60, 700, tilt=-4) * drift(L, 0.25, 0.85, 1.0), 0, 0.4)
        s.add(noise(L, 700, 4000, tilt=-5), 0, 0.06)
        s.add(murmur(L, 5) * drift(L, 0.3, 0.1, 1.0), 0, 0.05)
        for at, pan in rings:
            for k in range(2):
                s.add(tone(0.35, 880, (1, 0.4)) * swell(0.35, 0.5), at + 0.5 * k, 0.012 * (pan if side else 1 - pan))
        sides.append(s.room(1.4, 0.6, 2600).x)
    return np.stack(sides, 1)


@loop(0.04)
def annex_air():
    # clean air pushed through filters, a freezer that starts and stops, glassware
    L = 23.0
    clinks = [(rng.random() * L, rng.uniform(2200, 3900), rng.uniform(0.2, 0.8)) for _ in range(5)]
    freezer = np.clip(drift(L, 0.12, -0.6, 1.0), 0, 1)
    sides = []
    for side in (0, 1):
        s = circle(L)
        s.add(noise(L, 120, 1400, tilt=-3) * drift(L, 0.2, 0.9, 1.0), 0, 0.35)
        s.add(tone(L, 58 + 0.05 * side, (1, 0.5, 0.25)) * freezer, 0, 0.05)
        for at, f, pan in clinks:
            s.add(struck(0.4, f, PLATE, 0.25, 0.5), at, 0.012 * (pan if side else 1 - pan))
        sides.append(s.room(1.6, 0.6, 4500).x)
    return np.stack(sides, 1)


@loop(0.06)
def data_air():
    # hundreds of fans: a wall of air with a few pitches in it that beat against each other
    L = 20.0
    fans = [(rng.uniform(170, 420), rng.uniform(0.2, 0.8)) for _ in range(7)]
    sides = []
    for side in (0, 1):
        s = circle(L)
        s.add(noise(L, 80, 2600, tilt=-2.5) * drift(L, 0.2, 0.92, 1.0), 0, 0.5)
        s.add(noise(L, 30, 120, tilt=-2), 0, 0.2)
        for f, pan in fans:
            s.add(tone(L, round(f * L) / L, (1, 0.3, 0.1)), 0, 0.012 * (pan if side else 1 - pan))
        s.add(tone(L, 100, (1, 0.6, 0.2)), 0, 0.03)  # mains
        sides.append(s.room(1.0, 0.4, 5000).x)
    return np.stack(sides, 1)


LOOPS["room"] = LOOPS.pop("room_")

# ------------------------------------------------------------------ writing them


# ------------------------------------------------------------------ the opening (crates/client/src/cinema.rs)


def on_the_phone(x):
    """Through the small speaker of a desk phone."""
    return drive(shape(x, 420, 3000), 2.5)


@cue(0.35)
def opening_beep():
    s = np.zeros(n(0.9))
    s[: n(0.5)] += tone(0.5, 1000, (1.0, 0.12)) * env(0.5, 0.004, 0.02, 0.44)
    return room(on_the_phone(s), 0.4, 0.12)


@cue(0.5)
def opening_voice():
    """A man of few words on a machine that has heard it all: no word can be made out, the text says it."""
    L = 3.6
    talk = murmur(L * 2, 1)[: n(L)]
    # sentences: he stops for breath twice
    gate = np.interp(t(L), [0, 0.08, 1.05, 1.2, 1.45, 1.55, 2.55, 2.7, 2.9, 3.0, 3.45, 3.6], [0, 1, 1, 0.02, 0.02, 1, 1, 0.02, 0.02, 1, 0.8, 0])
    line = noise(L, 500, 2800) * 0.05 * np.interp(t(L), [0, 0.05, L - 0.1, L], [0, 1, 1, 0])
    s = on_the_phone(talk / np.max(np.abs(talk)) * gate) + line
    s[n(L - 0.06) :] += tick(0.06, 800, 3000)[: len(s) - n(L - 0.06)] * 0.4
    return room(s, 0.4, 0.12)


@cue(0.6)
def opening_box():
    """Wood and glass among folders, and the cardboard gives."""
    s = np.zeros(n(1.2))
    s[: n(0.3)] += thump(0.3, 110, 1.6, 0.09) * 0.9
    s[: n(0.35)] += noise(0.35, 300, 2600) * env(0.35, 0.004, 0.09) * 0.5
    glass = struck(0.6, 1900, decay=0.10, bright=0.6)
    s[n(0.03) : n(0.03) + len(glass)] += glass * 0.16
    slide = noise(0.4, 900, 5000) * env(0.4, 0.12, 0.12)
    s[n(0.28) : n(0.28) + len(slide)] += slide * 0.2
    return room(s, 0.5, 0.2)


@cue(0.5)
def opening_lid():
    """The hinge, and the machine wakes up."""
    s = np.zeros(n(2.2))
    creak = noise(0.45, 500, 2400) * env(0.45, 0.15, 0.12) * 0.35
    s[: len(creak)] += creak
    click = tick(0.04, 900, 5000, 0.015)
    s[n(0.42) : n(0.42) + len(click)] += click * 0.8
    for k, f in enumerate((392.0, 587.3)):
        chime = tone(1.2, f, (1.0, 0.3, 0.08)) * env(1.2, 0.02, 0.4)
        at = n(0.7 + 0.16 * k)
        s[at : at + len(chime)] += chime * 0.3
    return room(s, 0.45, 0.2)


@cue(0.4)
def opening_click():
    s = np.zeros(n(0.2))
    for at, gain in ((0.0, 1.0), (0.07, 0.6)):
        c = tick(0.03, 1800, 7000, 0.008)
        s[n(at) : n(at) + len(c)] += c * gain
    return room(s, 0.3, 0.1)


@cue(0.55)
def opening_storm():
    """More and more letters a second, over a hum that climbs; then it stops at once."""
    L = 4.1
    s = np.zeros(n(L))
    at = 0.0
    while at < L - 0.05:
        c = tick(0.02, 2200, 9000, 0.005) * rng.uniform(0.3, 1.0)
        s[n(at) : n(at) + len(c)] += c[: len(s) - n(at)] * 0.5
        if rng.random() < 0.25:
            b = tone(0.035, 440 * 2 ** (rng.integers(0, 24) / 12), (1.0, 0.4)) * env(0.035, 0.002, 0.012)
            s[n(at) : n(at) + len(b)] += b[: len(s) - n(at)] * 0.35
        at += rng.uniform(0.5, 1.5) * (0.075 - 0.055 * at / L)
    rise = sweep(L, 70, 280, (1.0, 0.5, 0.35, 0.2)) * np.linspace(0.05, 0.5, n(L)) ** 1.3
    s = s + rise + noise(L, 1200, 7000) * np.linspace(0, 0.10, n(L))
    s[-n(0.012) :] *= np.linspace(1, 0, n(0.012))
    return np.concatenate([room(s, 0.35, 0.12), np.zeros(n(0.05))])


@cue(0.45)
def opening_hello():
    """One small note for each word of it, the way a toy would say it."""
    s = np.zeros(n(4.4))
    # typed at 14 letters a second: HELLO USER. / I AM AURORA / :) / I HELP.
    for at, note in ((0.0, 0), (0.43, 4), (0.86, 7), (1.0, 9), (1.21, 12), (1.72, 16), (1.93, 12), (2.07, 19)):
        f = 523.25 * 2 ** (note / 12)
        b = tone(0.5, f, (1.0, 0.0, 0.25, 0.0, 0.08)) * env(0.5, 0.004, 0.14)
        s[n(at) : n(at) + len(b)] += b * 0.5
    return room(s, 0.6, 0.25)


@cue(0.5)
def opening_morning():
    """A warm chord that opens slowly, and birds."""
    L = 5.6
    s = np.zeros(n(L))
    for k, note in enumerate((-12, -5, 0, 4, 7, 14)):
        f = 220 * 2 ** (note / 12)
        voice = tone(L, f, (1.0, 0.45, 0.22, 0.1), 0.0) * np.interp(t(L), [0, 0.7 + 0.22 * k, 3.0, L], [0, 1, 0.75, 0])
        s += voice * 0.16
    for at, f in ((1.1, 3300), (1.28, 3900), (1.44, 3500), (2.9, 4200), (3.05, 3700), (3.9, 3400), (4.06, 4000)):
        c = sweep(0.11, f, f * 1.18) * env(0.11, 0.01, 0.035)
        s[n(at) : n(at) + len(c)] += c * 0.07
    return room(s, 0.8, 0.3)


@loop(0.05)
def opening_office():
    """Three small fans that don't quite agree, and the town going home far below."""
    L = 12.0
    s = noise(L, 60, 420, -4) * drift(L, 0.25, 0.5, 1.0) * 0.8
    for f, g in ((183, 0.05), (187, 0.045), (366, 0.02)):
        s = s + tone(L, f, (1.0, 0.4, 0.2)) * g
    s = s + noise(L, 900, 5200, -5) * 0.30
    return s



def loudness(x):
    """RMS as the ear weighs it: less for the lows and the very highs (roughly the A curve)."""
    f = np.fft.rfftfreq(x.shape[0], 1 / SR)
    f2 = f**2
    a = 12194**2 * f2**2 / ((f2 + 20.6**2) * np.sqrt((f2 + 107.7**2) * (f2 + 737.9**2)) * (f2 + 12194**2)) * 1.2589
    spec = np.abs(np.fft.rfft(x, axis=0)) * (a if x.ndim == 1 else a[:, None])
    return np.sqrt(2 * np.mean(np.sum(spec**2, axis=0)) / x.shape[0] ** 2)


def make(name):
    global rng
    # every sound has its own dice, so changing one never changes another
    rng = np.random.default_rng(zlib.crc32(name.encode()))
    if name in CUES:
        f, peak = CUES[name]
        x = f()
        x = x - np.mean(x)
        fade = n(0.012)
        x[-fade:] *= np.linspace(1, 0, fade)
        return x / np.max(np.abs(x)) * peak
    f, level = LOOPS[name]
    x = f()
    x = x - np.mean(x, axis=0)
    x = x * (level / loudness(x))
    peak = np.max(np.abs(x))
    if peak > 0.9:  # round off the few loudest hits instead of turning everything down
        x = np.where(np.abs(x) > 0.5, np.sign(x) * (0.5 + 0.4 * np.tanh((np.abs(x) - 0.5) / 0.4)), x)
    return x


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[2:] or [*CUES, *LOOPS]:
        x = make(name).astype(np.float32)
        if x.ndim == 1:
            # Two equal channels, never one: the engine flips left and right at every odd-sized packet of a
            # file with one channel, so a machine on the right jumps from ear to ear.
            x = np.column_stack([x, x])
        with sf.SoundFile(out / f"{name}.ogg", "w", SR, 2, format="OGG", subtype="VORBIS", compression_level=0.55) as f:
            for i in range(0, len(x), SR):  # libsndfile can't take a long file in one go
                f.write(x[i : i + SR])
        print(f"{name:16} {len(x) / SR:5.2f} s  peak {np.max(np.abs(x)):.2f}  loudness {20 * np.log10(loudness(x)):6.1f} dB")


if __name__ == "__main__":
    main()
