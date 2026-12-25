# Meadow Trail — Kite Parade

Choose **06-kite-parade.ogg** in the level editor. This 64-bar loop in E♭ major uses swung 2/4 at 133⅓ BPM. The first downbeat is at frame 0, and the loop ends just before stereo frame 2,764,800 at 48 kHz (57.6 seconds).

The cornet taps B♭ twice, leaps up to G and holds it over the bar line. The glockenspiel answers between breaths. At 0:14.4, the guitar breaks its chords into single notes under a longer melody. The opening returns at 0:28.8. At 0:36 the cornet narrows the leap to a fourth in C minor. Listen for both horns playing the refrain together at 0:50.4.

## Rebuild

Play the SPC directly in an SPC player or edit the General MIDI arrangement. To regenerate all the files, run these commands from this directory with FFmpeg (libgme and libvorbis) on the path.

```sh
python3.14 -m venv .venv
.venv/bin/python -m pip install -r ../meadow-trail-tailwind/requirements.txt
.venv/bin/python compose.py
```

The Python score uses six triplet eighths per bar. A dash holds the previous note across beats and bar lines. A dot leaves a rest. The score synthesizes its own cornet, guitar, electric bass, bell and snare samples. It uses Tailwind’s kick, shaker, bongo, BRR encoder, SPC700 player and second-pass loop renderer.

The build writes SPC, MIDI, stereo WAV and Ogg files under `build/`. To update the checked-in assets, copy the SPC and MIDI beside the score and the Ogg to the parent music directory.
