"""Render one seamless cycle of Meadow Trail - Tailwind from its SPC."""

import argparse
from pathlib import Path
import shutil
import subprocess
import sys
import wave

import numpy as np
from scipy import signal

HERE = Path(__file__).resolve().parent
TITLE = "Meadow Trail - Tailwind"
OUTPUT = HERE / "build"
RATE = 32000
FRAMES = 48 * 72 * 480  # 48 bars, 72 ticks per bar, 15 ms per tick
OUT_RATE = 48000


def ffmpeg(*args):
    return subprocess.check_output(["ffmpeg", "-v", "error", "-nostdin", *args])


def render(spc, wav, cycle_frames=FRAMES, *, peak=0.9234732):
    # Decode past the second loop so we can sample the echo on both sides.
    raw = ffmpeg("-sample_rate", str(RATE), "-i", str(spc), "-t", str(2 * cycle_frames / RATE + 1),
                 "-ac", "2", "-f", "s16le", "-")
    x = np.frombuffer(raw, "<i2").reshape(-1, 2).astype(float) / 32768
    if len(x) < 2 * cycle_frames + 32:
        raise SystemExit("Short SPC decode. Check the FFmpeg libgme demuxer.")

    # Blend matching 2 ms windows around two successive loop boundaries.
    # This leaves the length intact and lets the preceding echo ring through.
    r = 32
    a = x[cycle_frames - r:cycle_frames + r]
    b = x[2 * cycle_frames - r:2 * cycle_frames + r]
    w = 0.5 - 0.5 * np.cos(np.linspace(0, np.pi, 2 * r))[:, None]
    join = b * (1 - w) + a * w
    cycle = x[cycle_frames:2 * cycle_frames].copy()
    cycle[-r:] = join[:r]
    cycle[:r] = join[r:]
    y = signal.resample_poly(cycle, 3, 2, axis=0, padtype="wrap",
                             window=("kaiser", 9.4))
    if len(y) != cycle_frames * OUT_RATE // RATE or np.max(abs(y)) == 0:
        raise SystemExit("Unexpected loop length or empty audio.")
    y *= peak / np.max(abs(y))

    # Match the original triangular dither. The original generator had already
    # drawn this many noise samples for eight instruments before writing audio.
    rng = np.random.default_rng(7461)
    rng.normal(size=sum([2880, 6528, 5728, 3072, 2112, 3104, 1792, 3104]))
    pcm = np.rint(y * 32767 + rng.triangular(-1, 0, 1, size=y.shape)).astype("<i2")
    with wave.open(str(wav), "wb") as stream:
        stream.setparams((2, 2, OUT_RATE, 0, "NONE", "NONE"))
        stream.writeframes(pcm.tobytes())
    print(f"{wav.name}  {len(pcm):,} stereo frames at {OUT_RATE} Hz")
    return len(pcm)


def encode(wav, ogg, frames, title=TITLE):
    ffmpeg("-y", "-i", str(wav), "-c:a", "libvorbis", "-q:a", "8",
           "-metadata", "TITLE=" + title, "-metadata", "LOOPSTART=0",
           "-metadata", f"LOOPLENGTH={frames}", "-metadata", f"LOOPEND={frames}",
           str(ogg))


def check(paths):
    different = []
    for path in paths:
        reference = HERE / path.name
        if not reference.exists():
            raise SystemExit(f"Reference file missing: {reference}")
        if path.suffix == ".ogg":
            def decode(p):
                return ffmpeg("-i", str(p), "-f", "f32le", "-")
            decoded = decode(path)
            same = len(decoded) == FRAMES * OUT_RATE // RATE * 2 * 4 and decoded == decode(reference)
            kind = "decoded audio"
        else:
            same = path.read_bytes() == reference.read_bytes()
            kind = "file bytes"
        print(f"{path.name}  {kind} {'match' if same else 'differ'}")
        if not same:
            different.append(path.name)
    if different:
        raise SystemExit("Differences found. See README.md for reference versions.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rebuild", action="store_true",
                        help="Generate the SPC and MIDI from compose.py first.")
    parser.add_argument("--wav-only", action="store_true", help="Skip Ogg encoding.")
    parser.add_argument("--verify", action="store_true",
                        help="Compare new outputs with the supplied reference files.")
    args = parser.parse_args()
    if not shutil.which("ffmpeg"):
        raise SystemExit("Install FFmpeg with libgme and add ffmpeg to PATH.")
    if b"libgme" not in ffmpeg("-demuxers"):
        raise SystemExit("This FFmpeg build lacks libgme. See README.md.")
    OUTPUT.mkdir(exist_ok=True)
    outputs = []
    spc = HERE / (TITLE + ".spc")
    if args.rebuild:
        subprocess.run([sys.executable, str(HERE / "compose.py")], check=True)
        spc = OUTPUT / spc.name
        outputs.extend([spc, spc.with_suffix(".mid")])
    if not spc.is_file():
        raise SystemExit(f"Missing {spc}. Use --rebuild to generate the SPC.")
    wav = OUTPUT / (TITLE + ".wav")
    frames = render(spc, wav)
    outputs.append(wav)
    if not args.wav_only:
        if b"libvorbis" not in ffmpeg("-encoders"):
            raise SystemExit("WAV ready. For Ogg install FFmpeg with libvorbis.")
        ogg = wav.with_suffix(".ogg")
        encode(wav, ogg, frames)
        outputs.append(ogg)
    if args.verify:
        check(outputs)
    print(f"Output directory: {OUTPUT}")


if __name__ == "__main__":
    main()
