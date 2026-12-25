# Meadow Trail — Tailwind

A looping 48-bar game cue in B♭ major, in 2/4 at 540 ms per quarter note (about 111.11 BPM). Section C starts at 34.56 seconds after a descending bass pickup.

## Add it to the game

Use **Meadow Trail - Tailwind.ogg** for a compact asset or **Meadow Trail - Tailwind.wav** for lossless audio. Import one file and enable continuous, gapless looping of the entire clip in the engine. No extra software or instrument library is needed at runtime if the engine supports that format.

| Setting | Value |
| --- | --- |
| Duration | 51.84 seconds |
| Audio | Stereo, 48,000 Hz |
| Loop start | Frame 0 |
| Loop end, exclusive | Frame 2,488,320 |
| Last frame, inclusive | Frame 2,488,319 |

The Ogg Vorbis file has LOOPSTART, LOOPLENGTH and LOOPEND tags. If the engine ignores them, set the loop manually. Frame numbers above assume 48 kHz. If the engine resamples, loop the whole clip or use the duration in seconds. Play the end into the opening twice to check that the importer preserved the timing. Avoid adding silence, fades or another crossfade.

## Play the SPC

**Meadow Trail - Tailwind.spc** contains the SPC700 playback program, note sequence, nine BRR instrument samples and initial DSP settings. Any compatible SNES SPC player or emulator can play it. No soundfont, ROM, MIDI file or external samples are required. The MIDI is an editable General MIDI arrangement. Its timbres depend on the receiving synthesizer.

For direct SPC playback, let the program repeat internally. Disable the player's automatic timeout or fade for continuous music. Its 156-second playback tag and 3-second fade are player hints. The musical cycle is 51.84 seconds. Restarting the emulator every cycle resets the echo.

For a quick audition with FFmpeg's libgme support, run this in the extracted folder.

```sh
ffplay -nodisp -autoexit -t 51.84 "Meadow Trail - Tailwind.spc"
```

This plays the startup pass. The exported game loop uses the next pass to retain the echo from the ending.

## Reproduce the game files

Use Python 3.12 and an FFmpeg build with the **libgme** demuxer and **libvorbis** encoder. The Python dependencies are pinned in requirements.txt. FFmpeg is a separate executable on PATH. Check for libgme in `ffmpeg -hide_banner -demuxers` and libvorbis in `ffmpeg -hide_banner -encoders`.

From the extracted Tailwind directory, create a virtual environment and run the renderer.

**macOS or Linux**

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
.venv/bin/python render.py --verify
```

**Windows PowerShell**

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements.txt
.\.venv\Scripts\python.exe render.py --verify
```

The renderer reads the included SPC and writes WAV and Ogg files into `build/`. Repeated runs replace the generated files there. The originals beside this README remain untouched. Use the same virtual environment's Python for the commands below.

| Command | Purpose |
| --- | --- |
| `python render.py` | Render the supplied SPC. Only the SPC, render.py and the installed dependencies are needed. |
| `python render.py --wav-only` | Produce just the WAV. Works without libvorbis. |
| `python compose.py` | Generate SPC and MIDI from the score and instrument synthesis in Python. No FFmpeg needed. |
| `python render.py --rebuild --verify` | Regenerate all four files from source and compare with the supplied references. |

For a small source-control footprint, keep this README, requirements.txt, render.py, compose.py, snes.py and the SPC. Keep the four reference assets if you want to run all verification checks. Exclude `build/` and `.venv/` from source control.

## Edit and rebuild

Edit `compose.py` and run `python render.py --rebuild`. The default command always reads the original SPC. The rebuild flag uses the newly generated one. MIDI edits are independent of this workflow.

The Python score uses zero-based bars, with eight sixteenth-note positions per row. A dash holds the previous note and a dot means rest. The score starts in `tune` and `chart`, with overrides for the repeats and fourth pass before `flute_curve`. The `ornament` calls set pitch scoops. The `sample` calls in `snes.py` create the instrument bank shared with [Sky Skip](../sky-skip/README.md). The melody from the voice memo is written as notes, so the recording is unnecessary. The renderer defaults to this cue's tempo and 48-bar form. If changing either, update its frame count and timing checks too.

## Reference render and verification

The renderer decodes at 32 kHz through FFmpeg and Game Music Emu, takes the second cycle, blends 2 ms of matching audio across the seam, resamples with wraparound to 48 kHz, normalizes and dithers to 16-bit stereo PCM. It encodes the WAV as Vorbis at quality 8.

Tested on Linux x86-64 with Python 3.12.14, NumPy 2.3.5, SciPy 1.17.0, FFmpeg 7.1.5 (Debian 7.1.5-0+deb13u1), libgme 0.6.3 and libvorbis 1.3.7. Both render paths reproduced the reference WAV byte for byte. The full rebuild also matched the SPC and MIDI byte for byte. Ogg verification compares decoded audio because the container's stream identifier can vary between encodes. Different emulator, encoder or numerical library builds can change exact samples. Use the supplied WAV when identical output across machines matters.
