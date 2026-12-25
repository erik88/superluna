# Meadow Trail — Sky Skip

An athletic theme in D major, 150 BPM, 2/4. Choose **05-sky-skip.ogg** in the level editor. The 64 bars loop from frame 0 to frame 2,457,600 exclusive at 48 kHz, or 51.2 seconds. Beat 1 starts immediately.

The flute jumps a sixth and scoops into the offbeat. Listen for the marimba answering in the gaps. At 0:12.8 the flute stretches its phrases over a steady bass. The hook returns at 0:25.6, then the marimba takes four bars on its own over the rhythm section at 0:32. The last eight bars start at 0:44.8 and climb to a high C before the turnaround.

## Rebuild

The SPC plays on its own. The MIDI is an editable arrangement. To rebuild both and render the game audio, use FFmpeg with libgme and libvorbis. Run these commands from this directory.

```sh
python3.14 -m venv .venv
.venv/bin/python -m pip install -r ../meadow-trail-tailwind/requirements.txt
.venv/bin/python compose.py
```

The script writes SPC, MIDI, stereo WAV and Ogg files to `build/`. It shares Tailwind’s synthesized BRR instruments, SPC700 player and second-pass loop renderer. The score uses zero-based bars, with eight sixteenths per row. A dash holds a note and a dot leaves a rest. Edit the score here, then copy the rebuilt SPC and MIDI beside it and the Ogg to the parent music directory.
