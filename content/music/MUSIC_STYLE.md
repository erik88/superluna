# Meadow Trail · Game music style guide

**Reference cue — Tailwind**  ·  B♭ major  ·  2/4  ·  111.11 BPM  ·  48 bars  ·  51.84 seconds

Aim for the feeling of setting out across a sunny field. The bass keeps a walking pace while the flute skips ahead of it. The ragtime bounce comes from that contrast. Keep enough space between phrases to hear footsteps and jumps.

## The band

| Instrument | How to write for it |
| --- | --- |
| Flute | Keep the tune front and center. Use a round whistle tone with a breathy attack and a little delayed vibrato. Tailwind spans F4–B♭5. |
| Marimba | Place the woody attack a little to the right. Answer the flute in the gaps, then tuck a lower harmony under it for a cadence. Leave the lead with the flute. |
| Upright bass | Play short, warm plucks on beats 1 and 2. Alternate root and fifth, with an occasional passing note into a new chord. |
| Piano | Play clipped two-note chords on the “ands.” Spread the two notes slightly across the stereo field and let the bass supply the root. |
| Percussion | Use a soft kick on 1, a rim tap on 2 and a light offbeat shaker. Save woodblock and bongo flurries for phrase endings. |

Tailwind uses seven of the SNES’s eight voices. Two carry the piano and two share the percussion. Reuse the short instrument samples and subtle echo in [snes.py](meadow-trail-tailwind/snes.py). Leave out sustained strings so the little attacks and rests stay audible.

## Give the tune a signature

Sing a four-bar hook. Pick one note to scoop into from below. Repeat the scoop in the same place whenever the hook returns. Keep separate attacks between notes.

Tailwind’s opening bar fits on this sixteenth-note grid. A dash holds a note and a dot leaves space.

```text
Count    1    e    &    a    2    e    &    a
Flute    D5   -    .    F5   -    -    D5   Bb4
Bass     Bb2  .    .    .    F2   .    .    .
Piano    .    .    D+F  .    .    .    D+G  .
```

The flute scoops up 1.2 semitones into F5 in 75 ms. The two late B phrases use the same gesture over 1.4 semitones in 90 ms. For a gentle lilt, delay the “e” and “a” by about 15 ms.

## Listen through one loop

| Time | Arrangement move to borrow |
| --- | --- |
| 0:00 | State the hook over B♭ → Gm → Cm → F7, one bar each. Give the second pass a higher answer and repeat the original on the third. |
| 0:12.96 | Keep the opening gesture. Play two beats per bar, **B♭ B♭ / G G / Cm F / B♭ B♭7**. The B natural in G major leads to C. Add one marimba attack per bar, growing from one to four. |
| 0:17.28 | Open B in E♭ with four two-bar phrases. Let the marimba fill the early rests. As it gets busier, shorten the flute notes too. |
| 0:25.92 | Bring the hook back with active marimba fills. Walk the bass down through B♭, A and A♭ into G. |
| 0:34.56 | C alternates rising flute arpeggios with short turns over G7–Cm and F7–B♭. Repeat with a higher A♭ and resolve G7 to Cm again. |
| 0:47.52 | Play C–E–G and B♭–A–G in 3+3+2 groups over C7. Straighten out to A–B♭–C over F7. The marimba picks up F–A–C into the opening D. |

**For the next level**, keep the band and write a new hook. Try moving the scoop to a different beat or trading a rising answer for a falling one. Play two loops with game sounds on. If the tune gets buried, thin the piano or marimba first.
