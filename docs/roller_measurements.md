# Roller & Carry Feel Measurements

Measured target ranges (inclusive `(min, max)` ranges in pixels, sub-pixels/frame, or 60 Hz frames)
used to tune the `roller` enemy and carry/release mechanics to match target 16-bit platformer feel,
pinned in `content/feel_targets.ron` and verified by `cargo test -p superluna-headless --test roller`.

Implementation lives in `content/scripts/roller.rhai` (speeds, slide friction, timers),
`content/entities.ron` (hitbox and airborne gravity/terminal fall), and `crates/core/src/sim.rs`
(carry anchor, turnaround crossover, and release positioning).

## 1. Stomp, Curl & Wake-Up Timing

- **Idle wake-up duration (frames)** — total frames a curled roller stays still before returning to
  walking.
  - Design choice: `300` frames (`5.0 s`) on ground (reference empty shells do not self-wake, so
    wake-up timing is kept as an intentional Superluna mechanic).
- **Pre-wake warning duration (frames)** — how many frames before waking up the wobble/peek
  telegraph starts (and whether the frequency speeds up near the end).
  - Current setting: `90` frames (`1.5 s`), doubling speed in the final `30` frames.
- **Wake-up timer while carried** — paused while held so carrying never hurts or force-drops the
  player (matching reference carry safety over 600+ frames); resets to `300` frames on gentle
  put-down or upward toss.
- **Stomp bounce on walking / curled / rolling roller** — stomping a rolling roller matches a
  walking enemy stomp (`stomp_bounce` / `stomp_bounce_held`: `(9, 17)` px released, `(76, 92)` px
  full held). Jumping onto a still-standing curled roller kicks it (or picks it up if holding Run)
  without bouncing the player.
- **Carrying into an enemy** — colliding with a harmful enemy while carrying a roller destroys both
  the enemy and the carried roller while leaving the player unharmed.

## 2. Horizontal Kick & Rolling Speed

- **Standing kick speed (sub-px/frame)** — horizontal speed when walking into a curled roller or
  releasing Run while standing still.
  - Target range: `(649, 808)` sub-px/frame standing release, `(668, 831)` walk-into kick.
  - Tuned value: `ROLL_SPEED = 736` sub-px/frame (`2.875 px/frame`).
- **Running / sprinting kick speed (sub-px/frame)** — kick-releasing while moving forward adds
  half the player's horizontal velocity (`ROLL_SPEED + max(0, dir * player_vx / 2)`), while ground
  walk-in kicks use fixed `ROLL_SPEED`.
  - Target range: `(953, 1165)` running release, `(995, 1216)` sprinting release.
  - Tuned values: `1032` sub-px/frame (`4.03 px/frame`) running, `1114` (`4.35 px/frame`) sprinting.
- **Wall rebound behavior** — reverses immediately on the next frame with zero hit-stop and
  **preserves** the roller's momentum-scaled `roll_speed`.
- **Post-kick grace period (frames)** — frames right after kicking during which the rolling ball
  cannot hurt the player (even on close wall rebounds).
  - Target range: `(10, 19)` frames.
  - Tuned value: `KICK_GRACE = 15` frames.

## 3. Carrying

- **Carry anchor offset (`dx`, `dy` in px)** — horizontal center offset and vertical lift above the
  player's feet while facing left/right.
  - Target range: center `dx` in `(10, 13)` px, `dy` above feet in `(0, 3)` px.
  - Tuned value: `2 px` inset from the player's front edge (`dx = 11 px` center-to-center) and
    `1 px` above the player's feet (`p.y + ph - eh - 1 px`).
- **Player movement while carrying** — zero movement penalty (identical walk/run/sprint top speed,
  acceleration, sprint charge, and jump height).
- **Turnaround lag (frames)** — flipping direction transitions the carried roller smoothly across
  the player over `8` frames (`4` frames half-old-side, `4` frames half-new-side, then full new
  side).
  - Target range: `(6, 10)` frames (`CARRY_TURN_FRAMES = 8`).

## 4. Gentle Put-Down (Down + Release Run)

- **Drop placement offset (px)** — flush in front of the player (`p.x + pw` / `p.x - ew`), at
  ground level when grounded and `2 px` above feet when airborne (clamped away from solid walls),
  starting with `vy = 0`.
- **Initial horizontal velocity & ground friction** — inherits `e.player_vx` and decelerates on the
  ground at `SLIDE_DECEL = 34` sub-px/frame².
  - Target ranges: standing `(0, 4)` px; running `(17, 31)` px in `(14, 24)` frames; sprinting
    `(23, 41)` px in `(13, 25)` frames.
- **Re-kick protection** — `drop_lock` latches while overlapping on release (including flush
  against solid walls) without auto-kicking, while still allowing immediate re-pickup by holding
  Run.

## 5. Upward Toss (Up + Release Run)

- **Standing upward toss peak height (px) & ascent frames** — peak vertical rise above release
  point and time to apex when tossed upward from rest.
  - Target range: `(119, 151)` px peak in `(32, 44)` ascent frames.
  - Tuned value: `TOSS_VY = 1840` sub-px/frame (`7.19 px/frame`), peaking at `~134 px` (`~8.4`
    tiles) in `38` frames.
- **Toss gravity & terminal fall speed (sub-px/frame², sub-px/frame)** — light airborne arc
  configured on the `roller` entity in `content/entities.ron`.
  - Target range: gravity `(40, 56)` sub-px/frame², terminal fall `(944, 1104)` sub-px/frame.
  - Tuned value: `gravity_accel: Some(48)` (`0.1875 px/frame²`), `max_fall: Some(1024)`
    (`4.0 px/frame`).
- **Inherited horizontal velocity when moving** — `e.player_vx / 2` (`296` sub-px/f running, `378`
  sub-px/f sprinting).
  - Target ranges: running `vx` `(218, 328)` / air distance `(70, 110)` px; sprinting `vx`
    `(311, 441)` / air distance `(80, 129)` px.
- **Landing deceleration** — after an upward toss lands, slides briefly with the same
  `SLIDE_DECEL = 34` sub-px/frame² ground friction.
  - Target ranges: running `(2, 10)` px; sprinting `(4, 14)` px.
- **Midair catch & post-toss grace (frames)** — prevents immediate snagging on release while
  allowing clean catches on low-ceiling rebounds or full-arc descent.
  - Target range: `(10, 18)` frames.
  - Tuned value: `TOSS_GRACE = 14` frames.
