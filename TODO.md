# Next up

1. **Beat-synced level decorations and background elements**
   - Add a data-driven per-track beat clock in `crates/frontend/src/audio.rs` (BPM, loop duration, optional phase offset) seeded with `04-meadow-trail.ogg` (`111.11 BPM`, 2/4, `34.56s` loop) so future tracks opt in automatically.
   - Animate both foreground/terrain decorations (e.g. flowers, grass tufts, bushes) and parallax background elements (e.g. near hills, trees, clouds) in time with the beat in `meadow-1` and `meadow-2`, keeping background/decoration contrast soft per `AGENTS.md`.

2. **Crisp native 16-bit bitmap font across all UI**
   - Replace macroquad's antialiased `draw_text` calls on the `256×224` render target with a crisp nearest-neighbor pixel bitmap font rendered at integer coordinates.
   - Cover all UI surfaces: HUD timer and status messages, world map (world title, node labels, notices, control hints), pause menu, stage-clear banner, and script error text.

3. **Moonwing Cloak: require `JUMP` + `RUN` to stay in horizontal glide**
   - Update horizontal gliding (`p.gliding`) in `crates/core/src/sim.rs` so it requires both `Buttons::JUMP` and `Buttons::RUN` — releasing `JUMP` while still holding `RUN` exits the glide and falls normally instead of continuing to float.
   - Update unit tests, regenerate affected replays (such as `content/levels/moonlit-2.replay`), and verify with `scripts/ci.sh`.

4. **Overworld map level-entry input fix and buffering**
   - Fix dropped/unresponsive confirm presses on the world map: latch `confirm_edge` across display frames in `crates/frontend/src/main.rs` so presses are never lost when `acc < dt`, and audit `OverworldState`, `fade`, and gamepad edge tracking for any state that can leave confirm unresponsive after pressing mid-walk.
   - Add a ~12–15 tick (~0.2–0.25s) confirm input buffer so pressing Enter / A shortly before arriving at the next node automatically enters it on arrival.
