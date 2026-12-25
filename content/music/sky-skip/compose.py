"""Sky Skip. Run with Python to build the SPC, MIDI, WAV and game loop."""
from pathlib import Path
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "meadow-trail-tailwind"))
from snes import note, write_score
from render import encode, render, RATE

TITLE = "Meadow Trail - Sky Skip"
TIMER = 80  # 10 ms per tick
STEP = 10   # ticks per sixteenth

# Two bass notes and two offbeat chords, then the flute on eight sixteenths.
# A dash extends a note, a dot is a rest. Scoop into the first leap on the &.
hook = [
    ("D2 D A2 D6",      "A4 . F#5 - - D5 E5 -"),
    ("C#3 A A2 A",      "C#5 - A4 . . . . ."),
    ("B2 Bm F#2 Bm7",   "F#4 . D5 - - B4 C#5 -"),
    ("A2 A E2 A7",      "E5 - - - . . C#5 E5"),
]
run = [
    ("F#2 D A2 D",      "A4 . F#5 - - D5 E5 -"),
    ("G2 G D3 G6",      "G5 - F#5 E5 D5 - B4 ."),
    ("E2 Em A2 A7",     "G4 - B4 . C#5 - E5 ."),
    ("D2 D A2 A",       "D5 - - . . . . ."),
]
opening = hook + run + hook[:3] + [
    ("F#2 F#7 A#2 F#7", "E5 - C#5 . A#4 - C#5 ."),
    ("B2 Bm A2 D",      "D5 - - F#5 - - A5 ."),
    ("G2 G F#2 D",      "B5 - A5 G5 F#5 - D5 ."),
    ("E2 Em A2 A7",     "E5 - B4 . C#5 - A4 ."),
    ("D2 D D3 D7",      "D5 - - - . . . ."),
]
# In G, stretch out over the backbeat. The mallets finish each two-bar line.
bridge = [
    ("G2 G D3 G6",      "B4 - - D5 - - G5 -"),
    ("G2 G B2 G",       "F#5 G5 - - - . . ."),
    ("F#2 F#m C#3 F#m", "A4 - - C#5 - - F#5 -"),
    ("F#2 F#m A2 F#m",  "E5 F#5 - - - . . ."),
    ("E2 Em B2 Em7",    "G4 - - B4 - - E5 -"),
    ("F#2 F#7 A#2 F#7", "F#5 - E5 . C#5 - A#4 ."),
    ("B2 Bm F#2 Bm7",   "B4 - - - - . . ."),
    ("A2 Am D3 D7",     ". . . . . . A4 C5"),
    ("G2 G D3 G6",      "B4 - - D5 - - G5 -"),
    ("G2 G B2 G",       "A5 - - G5 - - D5 -"),
    ("C3 C G2 C",       "E5 - G5 . . . . ."),
    ("C3 C C#3 dim",    "E5 - G5 . . . . ."),
    ("D3 D F#2 D",      "F#5 - - E5 D5 - A4 ."),
    ("B2 B7 D#3 B7",    "B4 - - C#5 D#5 - F#5 ."),
    ("E2 Em B2 Em7",    "G5 - - - F#5 - E5 ."),
    ("A2 A7 E2 A",      "C#5 - - . . . . ."),
]
# A short reprise, then trade the lead for a four-bar marimba solo in B minor.
relay = [
    ("B2 Bm F#2 Bm",    ". . . . . . . ."),
    ("B2 Bm A2 Bm7",    ". . . . . . . ."),
    ("G2 G D3 G",       ". . . . . . . ."),
    ("G2 G F#2 F#7",    ". . . . . . C#5 ."),
    ("B2 Bm D3 Bm",     "D5 . F#5 - - D5 B4 ."),
    ("A2 A C#3 A7",     "C#5 . E5 - - C#5 A4 ."),
    ("G2 G B2 G6",      "B4 . D5 - - B4 G4 ."),
    ("F#2 F#7 A#2 F#7", "A#4 - C#5 - F#5 - . ."),
    ("B2 Bm A2 D",      "B5 - - A5 - - F#5 -"),
    ("G2 G F#2 D",      "G5 - - F#5 - - D5 -"),
    ("E2 Em A2 A7",     "E5 - B4 . C#5 - E5 ."),
    ("D2 D D3 D7",      "D5 - - - . . . ."),
    ("G2 G D3 G",       "B4 - D5 . G5 - - ."),
    ("G2 Gm Bb2 Gm",    "Bb4 - D5 . G5 - - ."),
    ("A2 D A2 A7",      "F#5 - E5 D5 C#5 - B4 ."),
    ("A2 A E2 A7",      "A4 - - . . . . ."),
]
finish = hook + [
    ("F#2 D A2 D7",     "A4 . F#5 - - A5 C6 -"),
    ("G2 G G#2 E7",     "B5 - A5 G5 E5 - B4 ."),
    ("A2 D A2 A7",      "D5 - F#5 . E5 - C#5 ."),
    ("D2 D A2 A7",      "D5 - - . . . . ."),
]
score = opening + bridge + hook + run + relay + finish
markers = {0: "Leap", 8: "High answer", 16: "Glide", 32: "Leap again",
           40: "Marimba solo", 44: "Chase", 52: "Major to minor",
           56: "Home stretch", 64: "Loop end"}
assert len(score) == 64

chords = {
    "D": "F#3 A3", "D6": "F#3 B3", "D7": "F#3 C4", "A": "A3 C#4",
    "A7": "G3 C#4", "Am": "A3 C4", "Bm": "B3 D4", "Bm7": "A3 D4",
    "G": "G3 B3", "G6": "B3 E4", "Gm": "G3 Bb3", "F#m": "A3 C#4",
    "F#7": "A#3 E4", "Em": "G3 B3", "Em7": "G3 D4", "C": "G3 E4",
    "dim": "Bb3 E4", "B7": "A3 D#4", "E7": "G#3 D4",
}

# The answering motif flips the flute's leap upside down.
answers = {
    1: ". . . E5 C#5 - A4 E4", 3: ". . . . A4 E5 . .",
    5: ". . . . . . . G4", 7: ". . . F#4 A4 C#5 E5 .",
    9: ". . . A4 E5 - C#5 A4", 11: ". . . F#4 . . . A#4",
    12: ". . F#4 . . A4 . .", 13: ". . . . . . B4 A4",
    15: ". . . . F#4 A4 C5 D5",
    16: ". . G4 . . B4 . .", 17: ". . . . D5 B4 G4 .",
    18: ". . F#4 . . A4 . .", 19: ". . . . C#5 A4 F#4 .",
    20: ". . E4 . . G4 . .", 21: ". . . F#4 . . . C#5",
    22: ". . . . F#4 B4 D5 -", 23: "E5 - C5 . F#4 . . .",
    24: ". . G4 . . B4 . .", 25: ". . D5 . . B4 . .",
    26: ". . . G4 C5 . E5 .", 27: ". . . G4 C#5 . E5 G5",
    28: "D5 - . . A4 - . .", 29: "F#4 - . . B4 - . .",
    30: "B4 - - . A4 - G4 .", 31: ". . . A4 C#5 E5 A5 .",
    32: ". . A4 . . F#4 G4 .", 33: ". . . E5 C#5 - A4 E4",
    34: ". . F#4 . . D4 E4 .", 35: ". . . . A4 E5 . .",
    36: ". . D5 . . A4 . .", 37: "B4 - . . G4 - . .",
    38: "E4 - G4 . A4 - C#5 .", 39: "F#4 - - . . . A4 A#4",
    40: "B4 . F#5 - D5 . B4 D5", 41: "F#5 - A5 . F#5 D5 B4 .",
    42: "G4 . D5 - B4 . G4 B4", 43: "D5 - G5 . F#5 E5 . .",
    44: ". . . . . . . D5", 45: ". . . . . . . C#5",
    46: ". . . . . . . B4", 47: ". . . . . . F#4 A#4",
    48: "D5 - . C#5 - . A4 .", 49: "B4 - . A4 - . F#4 .",
    50: ". . G4 . A4 . C#5 .", 51: ". . . . F#4 A4 C5 D5",
    52: ". . . G4 . . B4 D5", 53: ". . . G4 . . Bb4 D5",
    54: "D5 . . . A4 . . .", 55: ". . . . E4 A4 C#5 E5",
    57: ". . . E5 C#5 - A4 E4", 59: ". . . . A4 E5 . .",
    60: ". . D5 . . . F#5 .", 61: "G5 - . . B4 - . .",
    62: "F#4 - A4 . G4 - E4 .", 63: "F#4 - . . E5 C#5 A4 E4",
}

events = []
scoops = {}


def play(voice, instrument, bar, step, pitch, duration, level):
    # Slightly late weak sixteenths give the runs a skip.
    start = (8 * bar + step) * STEP + step % 2
    events.append((voice, instrument, start, note(pitch), duration, level))
    return start


def phrase(bar, row, mallet=False):
    notes = row.split()
    assert len(notes) == 8
    for j, n in enumerate(notes):
        if n in (".", "-"):
            continue
        end = j + 1
        while end < 8 and notes[end] == "-":
            end += 1
        count = end - j
        duration = STEP * count - (2 if mallet or count != 2 else 4)
        accent = .87 if count == 1 else 1.02 if j in (0, 2) else .96
        if mallet:
            play(5, "mallet", bar, j, n, duration, 1.32 if 40 <= bar <= 43 else .95)
        else:
            start = play(0, "whistle", bar, j, n, duration, accent)
            if j == 2 and notes[1] == "." and count == 3:
                scoops[start] = -1.6
            elif j == 0 and bar in (13, 25, 48, 61):
                scoops[start] = -1.15


def flute_curve(start, duration):
    t = np.arange(duration)
    attack = scoops.get(start, 0) * np.maximum(0, 1 - t / 6) ** 2
    return attack + .075 * np.sin(2 * np.pi * (t - 14) / 18) * np.clip((t - 14) / 8, 0, 1)


pickups = {1: "A#2", 3: "E2", 7: "C#3", 9: "A#2", 15: "F#2", 19: "F#2",
           23: "F#2", 27: "C#3", 31: "C#3", 33: "A#2", 39: "A#2", 43: "A#2",
           47: "A#2", 51: "F#2", 55: "C#3", 57: "A#2", 63: "C#3"}
for b, (harmony, tune) in enumerate(score):
    phrase(b, tune)
    if b in answers:
        phrase(b, answers[b], mallet=True)
    root, first, fifth, second = harmony.split()
    solo = 40 <= b < 44
    stop = b in (7, 15, 31, 39, 55, 63)
    play(1, "bass", b, 0, root, 24, 1.06)
    play(1, "bass", b, 4, fifth, 15 if b in pickups else 20, .92)
    if b in pickups:
        play(1, "bass", b, 6, pickups[b], 14, .8)
    elif b % 4 == 0 and not solo:
        play(1, "bass", b, 3, fifth, 7, .66)

    for j, chord in [(2, first), (6, second)]:
        if j == 6 and (solo or stop):
            continue
        for k, n in enumerate(chords[chord].split()):
            play(2 + k, "piano", b, j, n, 11 if j == 2 else 9, (.96 - .10 * k))
        play(7, "shaker", b, j, 42, 8, .72 if j == 2 else .58)

    play(6, "kick", b, 0, 36, 16, 1.02)
    if b % 8 == 0:
        play(7, "shaker", b, 0, 46, 17, .99)
    if stop:
        for j, n, level in [(3, 62, .68), (4, 63, .96), (6, 64, .81), (7, 62, .62)]:
            play(6, "bongo", b, j, n, 7, level)
        play(7, "rim", b, 4, 37, 10, .72)
    elif solo:
        play(6, "block", b, 4, 76 + b % 2, 8, .86)
    else:
        play(6, "rim", b, 4, 37, 12, 1.03)
        if b % 4 == 1:
            play(6, "kick", b, 6, 36, 12, .74)
        if b % 4 == 2:
            play(6, "bongo", b, 3, 63, 7, .69)
            play(7, "block", b, 7, 77, 7, .76)
        if b % 4 == 3:
            play(6, "bongo", b, 6, 64, 8, .85)

if __name__ == "__main__":
    build = HERE / "build"
    build.mkdir(exist_ok=True)
    write_score(build, TITLE, events, flute_curve, markers, bars=len(score),
                sharps=2, ticks_per_beat=4 * STEP, timer=TIMER)
    wav = build / (TITLE + ".wav")
    cycle = len(score) * 8 * STEP * TIMER * RATE // 8000
    # Match Tailwind at roughly -16 LUFS despite the denser rhythm section.
    frames = render(wav.with_suffix(".spc"), wav, cycle, peak=.7)
    encode(wav, build / "05-sky-skip.ogg", frames, TITLE)
