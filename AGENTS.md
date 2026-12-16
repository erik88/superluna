# Notes for agents

Read `README.md` first. It covers the layout, commands and the originality rules.

## Hard rules (public repo)
- Original content only. Never add code, assets, level layouts, names or data taken from another
  game. Genre mechanics and control feel are fine; specific designs are not.
- Never add ROMs, emulator code, emulator cores, save states, captured frames or raw measurement
  curves. Feel targets arrive from a separate private tool as **ranges only**, and go into
  `content/feel_targets.ron`.
- Never add features that read, import or patch ROMs or ROM hacks.
- Don't use other games' names in code, content, filenames or commit messages. The README's
  positioning paragraph and disclaimer are the only exception.

## Working rules
- The simulation (`crates/core`) must stay deterministic: integers only, no clock, no IO, no
  unordered iteration that affects state.
- **Skip `--profile web` (LTO WebAssembly) builds during normal iteration.** Reserve `--profile web`
  and the WebAssembly steps of `scripts/ci.sh` for releases or explicit web checks. For day-to-day
  changes, verify with native desktop commands (`cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and
  `cargo run --release -p superluna-headless --bin superluna-cli -- check` when simulation or
  content changes).
- `cargo run` defaults to `crates/frontend` (`default-members`), so pass `--workspace` when testing
  or linting all crates.
- Every level ships with a replay that completes it. After changing physics, scripts or levels,
  regenerate with `cargo run --release -p superluna-bot -- <level> --write`, then verify replays
  (and run full `scripts/ci.sh` before a release).
- `scripts/doctor.sh` reports what this machine can do (build, play, web, push) and how to fix
  what's missing. Run `scripts/doctor.sh build web` before `scripts/ci.sh` on a new machine.
- Script errors fail checks (`superluna-cli check` / `scripts/ci.sh`). Scripts read top-level
  constants as `global::NAME`.
- **Always commit and push** completed changes when finishing a task (after verifying checks). The
  user works across multiple devices and expects the remote branch to stay up to date.
- **Persist durable notes and preferences in committed repo files** (such as this `AGENTS.md`),
  never only in local/session memory, so they automatically carry over across devices.
- Keep verification local (`scripts/ci.sh` / native cargo commands); do not add GitHub Actions
  CI/CD workflows.

## Art direction
- Aim for a warm, classic 16-bit SNES storybook pixel-art style.
- Use pure black / heavy dark contours sparingly — especially on sprites, props, and secondary
  visuals (such as platform guide tracks and background decorations). Prefer softer colored or
  muted tonal outlines, selective shading, and lower contrast for guide/background elements so
  playable terrain and actors stay readable without harsh ink borders.
