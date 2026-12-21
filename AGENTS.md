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
- Verify changes with `scripts/ci.sh` (or during inner-loop iteration, scope commands with
  `-p superluna-core -p superluna-frontend` before running the full `--workspace` checks).
- `cargo run` defaults to `crates/frontend` (`default-members`), so pass `--workspace` when testing
  or linting all crates.
- Every level ships with a replay that completes it. After changing physics, scripts or levels,
  regenerate with `cargo run --release -p superluna-bot -- <level> --write`, then verify replays
  with `scripts/ci.sh`.
- `scripts/doctor.sh` reports what this machine can do (build, play, push) and how to fix what's
  missing. Run `scripts/doctor.sh build` before `scripts/ci.sh` on a new machine.
- Script errors fail checks (`superluna-cli check` / `scripts/ci.sh`). Scripts read top-level
  constants as `global::NAME`.
- **Always commit and push** completed changes when finishing a task (after verifying checks). The
  user works across multiple devices and expects the remote branch to stay up to date.
- **Persist durable notes and preferences in committed repo files** (such as this `AGENTS.md`),
  never only in local/session memory, so they automatically carry over across devices.
- Keep verification local (`scripts/ci.sh` / native cargo commands); do not add GitHub Actions
  CI/CD workflows.

## Parallel sessions

Several sessions may work on this repo at once. Each session should work in its own git worktree so
no one builds against another session's half-made edits:

- Work on a local branch in a dedicated worktree (e.g. `git worktree add`). Don't push feature
  branches or open PRs: commit only the files you changed, then
  `git fetch origin && git rebase origin/main && git push origin HEAD:main`.
- All checkouts share one Cargo build directory (`.cargo/config.toml` ->
  `{cargo-cache-home}/build/superluna`), so crates.io dependencies compile once across every
  worktree. Don't override `CARGO_TARGET_DIR` or pass `--target-dir`. Builds from different sessions
  wait briefly for Cargo's build lock; that is expected.
- Dependency features are unified by `crates/workspace-hack` (`cargo-hakari`), so `-p <crate>`,
  `--workspace`, builds, and tests all reuse the same compiled dependencies. After changing any
  crate's dependencies, run `cargo hakari generate && cargo hakari manage-deps` (install with
  `cargo install cargo-hakari --locked`); `cargo hakari verify` checks it.
- Keep physics/replay changes (`crates/core/src/sim.rs`, `content/levels/*.replay`) serialized so
  sessions don't conflict on replay files or saturate CPU running `superluna-bot` concurrently.
- When done, remove the worktree (`git worktree remove`) and its local branch.

## Art direction
- Aim for a warm, classic 16-bit SNES storybook pixel-art style.
- Use pure black / heavy dark contours sparingly — especially on sprites, props, and secondary
  visuals (such as platform guide tracks and background decorations). Prefer softer colored or
  muted tonal outlines, selective shading, and lower contrast for guide/background elements so
  playable terrain and actors stay readable without harsh ink borders.
