"""Kite Parade, a swung brass tune in E-flat. Build the SPC, MIDI, WAV and Ogg."""
from pathlib import Path
import sys

import numpy as np
from numpy import exp, sin

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "meadow-trail-tailwind"))
from snes import bank, make_sample, note, write_score
from render import RATE, encode, render

TITLE = "Meadow Trail - Kite Parade"
TIMER = 100  # 12.5 ms per tick
STEP = 12    # three triplet eighths per 450 ms beat


# BRR samples at 16 kHz. Let the lip attack settle before looping the cornet.
def cornet(t, phase):
    p = phase - 1.24 * (1 - exp(-80 * t))
    core = sin(p) + .62 * sin(2*p - .34) + .39 * sin(3*p - .85)
    edge = .27 * sin(4*p - 1.5) + .17 * sin(5*p - 1.9) + .09 * sin(6*p - 2.2)
    buzz = .14 * sin(7*p) + .11 * sin(8*p) + .07 * sin(10*p)
    return (core + edge + exp(-29*t) * buzz) * (1 - exp(-165*t)) * (1 + .21 * exp(-16*t))


def guitar(t, p):
    string = sin(p) + .58*sin(2*p + .54) + .26*sin(3*p + .81)
    pick = .33*sin(5*p) + .27*sin(6*p + .74) + .17*sin(9*p)
    return (string + pick * exp(-23*t)) * exp(-11*t) * (1 - exp(-1250*t))


def electric_bass(t, p):
    q = p + .73 * (1 - exp(-64*t))
    body = sin(q) + .42*sin(2*q + .5) + .17*sin(3*q + 1.1)
    pick = .24*sin(4*q) + .19*sin(6*q + .3) + .14*sin(9*q)
    return (body + pick * exp(-32*t)) * (1 - exp(-580*t)) * (.44 + .56*exp(-6*t))


def bell(t, p):
    return (sin(p)*exp(-5*t) + .33*sin(2.73*p)*exp(-14*t)
            + .17*sin(5.19*p)*exp(-30*t)) * (1 - exp(-780*t))


def snare(t, p):
    wires = np.random.default_rng(312).normal(size=len(t))
    shell = sin(2*np.pi*(192*t + .52*(1 - exp(-112*t))))
    return .82*shell*exp(-34*t) + .48*wires*exp(-23*t)


def band():
    # The slot names select the hardware envelope and stereo placement.
    return {
        "whistle": make_sample(500, 3584, 3072, cornet),
        "bass": make_sample(125, 5376, 4864, electric_bass),
        "piano": make_sample(250, 4096, None, guitar),
        "mallet": make_sample(625, 5888, None, bell),
        "rim": make_sample(0, 3328, None, snare),
        "kick": bank["kick"], "shaker": bank["shaker"], "bongo": bank["bongo"],
    }


# Channel, name, GM program, pan, level. The second horn shares the first sample.
parts = [
    (0, "Cornet", 56, 63, 106), (1, "Finger bass", 33, 64, 95),
    (2, "Guitar low", 24, 35, 75), (3, "Guitar high", 24, 79, 73),
    (4, "Second cornet", 56, 60, 74), (5, "Glockenspiel", 9, 91, 72),
    (9, "Parade drums", 0, 64, 86),
]

# Each row gives two bass notes and guitar grips, then six triplet eighths.
# A dash ties across any beat or bar line. A dot leaves the slot empty.
call = [
    ("Eb2 Eb Bb2 Eb",   "Bb4 - Bb4 G5 - -"),
    ("G2 Eb Bb2 Eb6",   "- - F5 Eb5 - Bb4"),
    ("Ab2 Ab Eb3 Ab",   "C5 - - - - G4"),
    ("Bb2 Bb7 F2 Bb",   "Ab4 - Bb4 F4 - ."),
]
refrain = call + [
    ("Eb2 Eb G2 Eb",    "Bb4 - Bb4 G5 - -"),
    ("C3 Cm G2 Cm7",    "- - Eb5 Bb5 - G5"),
    ("F2 Fm Bb2 Bb7",   "F5 - - Eb5 - D5"),
    ("Eb2 Eb Bb2 Bb",   "Eb5 - - - . ."),
]
answer = call[:2] + [
    ("Ab2 Ab Eb3 Ab",   "C5 - Eb5 Ab5 - G5"),
    ("Bb2 Bb7 F2 Bb",   "F5 - - . . Bb4"),
    ("G2 G7 B2 G7",     "D5 - D5 F5 - -"),
    ("C3 Cm Bb2 Eb7",   "Eb5 - D5 C5 - Bb4"),
    ("Ab2 Ab Bb2 Bb7",  "Ab4 - C5 D5 - F5"),
    ("Eb2 Eb Db3 Eb7",  "Eb5 - - - . ."),
]
# In A-flat, stretch the melody over arpeggiated guitar and let the bells reply.
bridge = [
    ("Ab2 Ab Eb3 Ab",   "C5 - Eb5 Ab5 - G5"),
    ("Ab2 Ab G2 Eb",    "F5 - - Eb5 - -"),
    ("F2 Fm C3 Fm7",    "C5 - - - - ."),
    ("F2 Fm G2 G7",     ". . . . . G4"),
    ("C3 Cm G2 Cm",     "Eb5 - D5 C5 - Bb4"),
    ("Ab2 Ab Eb3 Ab",   "C5 - - Ab4 - -"),
    ("F2 F7 C3 F7",     "A4 - - - - C5"),
    ("Bb2 Bb F2 Bb7",   "Bb4 - - . . Bb4"),
    ("Ab2 Ab Eb3 Ab",   "C5 - Eb5 Ab5 - G5"),
    ("Ab2 Ab G2 Eb",    "F5 - - Eb5 - Bb4"),
    ("F2 Fm E2 C7",     "Ab4 - C5 G5 - E5"),
    ("F2 Fm C3 Fm7",    "F5 - - - - ."),
    ("Bb2 Eb Bb2 Eb",   "G5 - - - F5 Eb5"),
    ("A2 F7 F2 F7",     "C5 - - - Bb4 A4"),
    ("Bb2 Bbs F2 Bbs",  "Bb4 - - C5 - Eb5"),
    ("Bb2 Bb F2 Bb7",   "D5 - - . . ."),
]
# Compress the leap to a fourth in minor. The two horns climb out together.
middle = [
    ("C3 Cm G2 Cm",     "G4 - G4 C5 - -"),
    ("B2 G7 G2 G7",     "- - D5 B4 - G4"),
    ("Bb2 Cm7 G2 Cm7",  "Eb5 - - D5 - C5"),
    ("A2 F7 F2 F7",     "A4 - - - . ."),
    ("Ab2 Ab Eb3 Ab",   "Eb4 - Eb4 Ab4 - -"),
    ("G2 Eb Bb2 Eb",    "- - Bb4 G4 - Eb4"),
    ("F2 Fm C3 Fm7",    "C5 - - Bb4 - Ab4"),
    ("G2 G7 B2 G7",     "G4 - - - . ."),
    ("C3 Cm Bb2 Cm7",   "Eb4 - G4 C5 - -"),
    ("Ab2 Ab C3 Ab",    "Eb5 - - - - ."),
    ("D3 Dm C3 Dm",     "F4 - A4 D5 - -"),
    ("Bb2 Bb D3 Bb",    "F5 - - - - ."),
    ("Eb3 Eb D3 Eb",    "G4 - Bb4 Eb5 - -"),
    ("C3 Cm Bb2 Cm7",   "G5 - - - - Eb5"),
    ("F2 Fm C3 Fm7",    "Ab5 - G5 F5 - Eb5"),
    ("Bb2 Bb7 F2 Bb",   "D5 - - . . ."),
]
finish = call + [
    ("Eb2 Eb G2 Eb7",   "Bb4 - Bb4 G5 - -"),
    ("Ab2 Ab C3 Ab",   "- - Eb5 C6 - Ab5"),
    ("Bb2 Eb Bb2 Bb7",  "G5 - F5 Eb5 - D5"),
    ("Eb2 Eb Bb2 Bb7",  "Eb5 - - - . ."),
]
score = refrain + answer + bridge + refrain + middle + finish
markers = {0: "Kite Parade", 8: "Answer", 16: "Updraft", 32: "Refrain",
           40: "Minor echo", 48: "Climb", 56: "Full band", 64: "Loop end"}
assert len(score) == 64

chords = {
    "Eb": "G3 Bb3", "Eb6": "G3 C4", "Eb7": "G3 Db4", "Ab": "Ab3 C4",
    "Bb": "Bb3 D4", "Bb7": "Ab3 D4", "Bbs": "Bb3 Eb4", "G7": "B3 F4",
    "Cm": "G3 Eb4", "Cm7": "Bb3 Eb4", "C7": "Bb3 E4", "Dm": "A3 F4",
    "Fm": "Ab3 C4", "Fm7": "Ab3 Eb4", "F7": "A3 Eb4",
}

# The bell borrows the two repeated notes and leap, especially in the bridge.
bells = {
    2: ". . . Eb5 Ab5 .", 3: ". . . . D5 F5",
    7: ". . . Bb4 D5 F5", 10: ". . . C5 Eb5 .",
    11: ". . . D5 F5 .", 15: ". . . Bb4 Db5 Eb5",
    18: ". . . C5 . C5", 19: "Ab5 - - G5 . .",
    22: ". . . A5 G5 .", 23: ". . . F5 D5 .",
    27: ". . . Ab5 G5 F5", 31: ". . . F5 D5 Bb4",
    34: ". . . Eb5 Ab5 .", 35: ". . . . D5 F5",
    39: ". . . Bb4 C5 Eb5",
    41: ". . D5 . . B4", 43: ". . . F5 Eb5 C5",
    45: ". . Bb4 . . G4", 47: ". . . G4 B4 D5",
    49: ". . . C5 Eb5 Ab5", 51: ". . . D5 F5 Bb5",
    55: ". . . F5 D5 Bb4", 58: ". . . C5 Eb5 Ab5", 59: ". . . . D5 F5",
    63: ". . . F5 D5 Bb4",
}
harmony = {
    12: "B4 - B4 D5 - -", 13: "C5 - Bb4 Ab4 - G4",
    14: "F4 - Ab4 Bb4 - D5", 15: "Bb4 - - - . .",
    24: "Ab4 - C5 Eb5 - Eb5", 25: "C5 - - Bb4 - G4",
    26: "F4 - Ab4 E5 - C5", 27: "C5 - - - - .",
    30: "F4 - - Ab4 - C5", 31: "Bb4 - - . . .",
    36: "G4 - G4 Eb5 - -", 37: "- - C5 G5 - Eb5",
    38: "C5 - - Bb4 - Ab4", 39: "G4 - - - . .",
    48: ". . Eb4 G4 - -", 49: "C5 - - - - .",
    50: ". . F4 A4 - -", 51: "D5 - - - - .",
    52: ". . G4 Bb4 - -", 53: "Eb5 - - - - C5",
    54: "F5 - Eb5 C5 - Ab4", 55: "Bb4 - - . . .",
    56: "G4 - G4 Eb5 - -", 57: "- - D5 Bb4 - G4",
    58: "Ab4 - - - - Eb4", 59: "F4 - G4 D4 - .",
    60: "G4 - G4 Eb5 - -", 61: "- - C5 Ab5 - Eb5",
    62: "Eb5 - D5 C5 - Ab4", 63: "G4 - - - . .",
}

events = []
bends = {}


def play(channel, slot, bar, pos, pitch, ticks, level, delay=0):
    start = (6 * bar + pos) * STEP + delay
    events.append((channel, slot, start, note(pitch), ticks, level))
    return start


def melody(rows, channel, slot, volume):
    line = " ".join(rows).split()
    assert len(line) == 6 * len(score)
    for i, pitch in enumerate(line):
        if pitch in (".", "-"):
            continue
        end = i + 1
        while end < len(line) and line[end] == "-":
            end += 1
        count = end - i
        b, j = divmod(i, 6)
        # Separate the two pickup notes, then let the top note ring.
        leap = j == 3 and count == 5
        gap = 2 if count == 1 or 16 <= b < 32 else 6 if count == 2 else 4
        accent = .87 if count == 1 else 1.08 if leap else 1
        start = play(channel, slot, b, j, pitch, count * STEP - gap, volume * accent)
        if channel == 0:
            if leap:
                bends[start] = -1.32
            elif count >= 4:
                bends[start] = -.45


def pitch_curve(start, ticks):
    t = np.arange(ticks)
    scoop = bends.get(start, 0) * np.maximum(0, 1 - t / 5) ** 2
    return scoop + .105 * sin(2*np.pi*(t - 13)/14) * np.clip((t - 13)/10, 0, 1)


rests = ". . . . . ."
melody([tune for _, tune in score], 0, "whistle", 1.04)
melody([harmony.get(b, rests) for b in range(len(score))], 4, "whistle", .54)
melody([bells.get(b, rests) for b in range(len(score))], 5, "mallet", .92)

walk = {3: "D3", 7: "D3", 11: "F#2", 15: "G2", 19: "B2", 23: "G2",
        27: "A2", 31: "D3", 35: "D3", 39: "B2", 43: "G2", 47: "B2",
        49: "C#3", 51: "D3", 55: "D3", 59: "D3", 63: "D3"}
for b, (chart, _) in enumerate(score):
    low, left, high, right = chart.split()
    quiet = 40 <= b < 48
    lift = 16 <= b < 24 or 48 <= b < 54
    fill = b in (7, 15, 23, 31, 39, 47, 55, 63)
    play(1, "bass", b, 0, low, 29 if lift else 22, 1.02)
    play(1, "bass", b, 3, high, 17 if b in walk else 25, .91)
    if b in walk:
        play(1, "bass", b, 5, walk[b], 10, .81)
    elif b % 4 == 2 and not (quiet or lift):
        play(1, "bass", b, 2, note(low) + 12, 9, .74)

    for beat, grip in [(0, left), (3, right)]:
        if (fill and beat) or b == 59:
            continue
        for k, n in enumerate(chords[grip].split()):
            if lift or quiet:
                play(2+k, "piano", b, beat+1+k, n, 21, .94)
            else:
                play(2+k, "piano", b, beat+2, n, 10, .98 - .06*k, delay=k)

    play(6, "kick", b, 0, 36, 16, .79 if quiet else 1.13)
    if b % 8 == 0:
        play(7, "shaker", b, 0, 46, 20, .92)
    if b == 59:
        # Leave just the held brass and a two-note bell pickup before the last leap.
        continue
    if quiet and not fill:
        play(7, "shaker", b, 3, 42, 9, .8)
        continue
    play(7, "shaker", b, 2, 42, 9, .66)
    play(6, "rim", b, 3, 38, 17, .95 if lift else 1.24)
    if fill:
        play(7, "bongo", b, 4, 63, 10, .86)
        play(7, "bongo", b, 5, 64, 10, 1.0)
        play(6, "rim", b, 5, 38, 10, .71)
    else:
        play(7, "shaker", b, 5, 42, 9, .57)
        if b % 4 == 1:
            play(6, "kick", b, 5, 36, 10, .8)
        if b % 4 == 2:
            play(6, "rim", b, 2, 38, 9, .49)


if __name__ == "__main__":
    build = HERE / "build"
    build.mkdir(exist_ok=True)
    write_score(build, TITLE, events, pitch_curve, markers, bars=len(score),
                sharps=-3, ticks_per_beat=3 * STEP, timer=TIMER,
                samples=band(), midi_parts=parts)
    wav = build / (TITLE + ".wav")
    cycle = len(score) * 6 * STEP * TIMER * RATE // 8000
    frames = render(wav.with_suffix(".spc"), wav, cycle, peak=.70)
    encode(wav, build / "06-kite-parade.ogg", frames, TITLE)
