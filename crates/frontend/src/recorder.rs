//! Automatic play-session recorder.
//!
//! Writes every played level attempt to a gitignored `recordings/` directory in the standard
//! `# replay v1` text format (directly verifiable with `superluna-cli replay`), including state
//! hash checkpoints every 60 frames, end-of-attempt player diagnostics, and (for `--level-file`
//! playtests) a sibling `.ron` snapshot of the level so unsaved editor iterations stay reproducible.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use superluna_core::{Buttons, Game, SUB, Status, TILE_PX};

/// Matches `superluna_headless::replay::CHECKPOINT_EVERY`.
const CHECKPOINT_EVERY: u64 = 60;

/// Flush once shortly after start (0.5 s) and at every checkpoint thereafter so abrupt closes
/// or editor playtest restarts never lose a play recording.
const FIRST_PERIODIC_FLUSH_FRAME: u64 = 30;

/// Default gitignored output directory relative to the working directory.
pub(crate) const DEFAULT_RECORDINGS_DIR: &str = "recordings";

#[derive(Clone, Debug)]
struct PlayerSnapshot {
    x_px: i32,
    y_px: i32,
    feet_y_px: i32,
    tile_x: i32,
    tile_y: i32,
    vx: i32,
    vy: i32,
    on_ground: bool,
    ground_slope: Option<String>,
    sliding: bool,
    crouching: bool,
}

impl PlayerSnapshot {
    fn from_game(game: &Game) -> Self {
        let p = &game.state.player;
        let x_px = p.x.div_euclid(SUB);
        let y_px = p.y.div_euclid(SUB);
        let feet_y_px = (p.y + game.player_h_sub()).div_euclid(SUB);
        Self {
            x_px,
            y_px,
            feet_y_px,
            tile_x: x_px.div_euclid(TILE_PX),
            tile_y: feet_y_px.div_euclid(TILE_PX),
            vx: p.vx,
            vy: p.vy,
            on_ground: p.on_ground,
            ground_slope: p.ground_slope.map(|s| format!("{s:?}")),
            sliding: p.sliding,
            crouching: p.crouching,
        }
    }
}

/// Records inputs and periodic state-hash checkpoints for each level play attempt.
pub(crate) struct PlayRecorder {
    dir: PathBuf,
    pid: u32,
    seq: u32,
    level_id: String,
    seed: u64,
    level_ron: Option<String>,
    started_at_utc: String,
    started_stamp: String,
    inputs: Vec<Buttons>,
    checkpoints: Vec<(u64, u64)>,
    last_frame: u64,
    last_hash: u64,
    last_status: Status,
    last_player: Option<PlayerSnapshot>,
    first_script_error: Option<String>,
    active_replay_path: Option<PathBuf>,
    saved_level_snapshot: Option<PathBuf>,
    finalized: bool,
}

impl PlayRecorder {
    pub(crate) fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            pid: std::process::id(),
            seq: 0,
            level_id: String::new(),
            seed: 0,
            level_ron: None,
            started_at_utc: String::new(),
            started_stamp: String::new(),
            inputs: Vec::new(),
            checkpoints: Vec::new(),
            last_frame: 0,
            last_hash: 0,
            last_status: Status::Playing,
            last_player: None,
            first_script_error: None,
            active_replay_path: None,
            saved_level_snapshot: None,
            finalized: true,
        }
    }

    /// Start tracking a fresh play attempt for `level_id`.
    /// Call `finish_attempt` before this if an earlier attempt may still have unflushed frames.
    pub(crate) fn begin_attempt(&mut self, level_id: &str, seed: u64, level_ron: Option<String>) {
        self.seq = self.seq.saturating_add(1);
        self.level_id = level_id.to_string();
        self.seed = seed;
        self.level_ron = level_ron;
        let (iso, stamp) = utc_now_strings();
        self.started_at_utc = iso;
        self.started_stamp = stamp;
        self.inputs.clear();
        self.checkpoints.clear();
        self.last_frame = 0;
        self.last_hash = 0;
        self.last_status = Status::Playing;
        self.last_player = None;
        self.first_script_error = None;
        self.active_replay_path = None;
        self.saved_level_snapshot = None;
        self.finalized = false;
    }

    pub(crate) fn inputs(&self) -> &[Buttons] {
        &self.inputs
    }

    /// Record one simulated 60 Hz step. Flushes periodically and immediately upon winning or dying.
    pub(crate) fn record_step(&mut self, buttons: Buttons, game: &Game) {
        if self.level_id.is_empty() {
            self.begin_attempt(&game.level.id, 0, None);
        }
        self.inputs.push(buttons);
        let frame = game.state.frame;
        let hash = game.hash();
        self.last_frame = frame;
        self.last_hash = hash;
        self.last_status = game.state.status;
        self.last_player = Some(PlayerSnapshot::from_game(game));
        if self.first_script_error.is_none() {
            self.first_script_error = game.state.script_errors.first().cloned();
        }
        if frame.is_multiple_of(CHECKPOINT_EVERY) {
            self.checkpoints.push((frame, hash));
        }

        match game.state.status {
            Status::Won => {
                let _ = self.write_to_disk("won");
                self.finalized = true;
            }
            Status::Dead => {
                let _ = self.write_to_disk("dead");
                self.finalized = true;
            }
            Status::Playing => {
                if frame == FIRST_PERIODIC_FLUSH_FRAME || frame.is_multiple_of(CHECKPOINT_EVERY) {
                    let _ = self.write_to_disk("in_progress");
                }
            }
        }
    }

    /// Flush the current attempt immediately (e.g. on manual F5 save) without closing it.
    pub(crate) fn flush_now(&mut self, trigger: &str) -> Result<Option<PathBuf>, String> {
        if self.inputs.is_empty() {
            return Ok(None);
        }
        self.write_to_disk(trigger).map(Some)
    }

    /// Finalize and flush the current attempt if it has at least one recorded frame and has not
    /// already been finalized (e.g. when restarting, reloading, or returning to the world map).
    pub(crate) fn finish_attempt(&mut self, trigger: &str) -> Option<PathBuf> {
        if self.inputs.is_empty() || self.finalized {
            self.finalized = true;
            return self.active_replay_path.clone();
        }
        let path = self.write_to_disk(trigger).ok();
        self.finalized = true;
        path
    }

    fn ensure_paths(&mut self) -> Result<(PathBuf, Option<PathBuf>), String> {
        if let Some(p) = &self.active_replay_path {
            return Ok((p.clone(), self.saved_level_snapshot.clone()));
        }
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| format!("create {}: {e}", self.dir.display()))?;
        let safe_id = sanitize_filename_component(&self.level_id);
        let stem = format!(
            "{}-p{}-{:03}-{}",
            self.started_stamp, self.pid, self.seq, safe_id
        );
        let replay_path = self.dir.join(format!("{stem}.replay"));
        let level_snapshot = if let Some(ron_src) = &self.level_ron {
            let ron_path = self.dir.join(format!("{stem}.ron"));
            std::fs::write(&ron_path, ron_src)
                .map_err(|e| format!("write {}: {e}", ron_path.display()))?;
            Some(ron_path)
        } else {
            None
        };
        self.active_replay_path = Some(replay_path.clone());
        self.saved_level_snapshot = level_snapshot.clone();
        Ok((replay_path, level_snapshot))
    }

    fn write_to_disk(&mut self, trigger: &str) -> Result<PathBuf, String> {
        let (replay_path, level_snapshot) = self.ensure_paths()?;
        let text = self.format_replay(trigger, level_snapshot.as_deref());
        let tmp_path = replay_path.with_extension("replay.tmp");
        std::fs::write(&tmp_path, text)
            .map_err(|e| format!("write {}: {e}", tmp_path.display()))?;
        std::fs::rename(&tmp_path, &replay_path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            format!("rename {}: {e}", replay_path.display())
        })?;
        Ok(replay_path)
    }

    fn format_replay(&self, trigger: &str, level_snapshot: Option<&Path>) -> String {
        let mut s = String::from("# replay v1\n");
        let _ = writeln!(s, "# recorded_at {}", self.started_at_utc);
        let _ = writeln!(s, "# trigger {trigger}");
        if let Some(ron_path) = level_snapshot {
            let _ = writeln!(s, "# level_file {}", ron_path.display());
        }
        if let Some(p) = &self.last_player {
            let slope = p.ground_slope.as_deref().unwrap_or("none");
            let _ = writeln!(
                s,
                "# player x={} y={} feet_y={} tile=({},{}) vx={} vy={} on_ground={} slope={} sliding={} crouching={}",
                p.x_px,
                p.y_px,
                p.feet_y_px,
                p.tile_x,
                p.tile_y,
                p.vx,
                p.vy,
                p.on_ground,
                slope,
                p.sliding,
                p.crouching
            );
        }
        if let Some(err) = &self.first_script_error {
            let _ = writeln!(s, "# script_error {err}");
        }
        let _ = writeln!(s, "level {}", self.level_id);
        let _ = writeln!(s, "seed {}", self.seed);
        for line in format_input_lines(&self.inputs) {
            let _ = writeln!(s, "inputs {line}");
        }
        for (f, h) in &self.checkpoints {
            let _ = writeln!(s, "check {f} {h:016x}");
        }
        if self.last_frame > 0 && self.checkpoints.last().map(|c| c.0) != Some(self.last_frame) {
            let _ = writeln!(s, "check {} {:016x}", self.last_frame, self.last_hash);
        }
        let _ = writeln!(
            s,
            "end {} {}",
            status_name(self.last_status),
            self.last_frame
        );
        s
    }
}

impl Drop for PlayRecorder {
    fn drop(&mut self) {
        if !self.inputs.is_empty() && !self.finalized {
            let _ = self.write_to_disk("exit");
            self.finalized = true;
        }
    }
}

fn format_input_lines(inputs: &[Buttons]) -> Vec<String> {
    let mut toks = Vec::new();
    let mut i = 0;
    while i < inputs.len() {
        let b = inputs[i];
        let n = inputs[i..].iter().take_while(|x| **x == b).count();
        toks.push(if n == 1 {
            b.to_string()
        } else {
            format!("{n}*{b}")
        });
        i += n;
    }
    toks.chunks(12).map(|c| c.join(" ")).collect()
}

fn status_name(s: Status) -> &'static str {
    match s {
        Status::Playing => "playing",
        Status::Won => "won",
        Status::Dead => "dead",
    }
}

fn sanitize_filename_component(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() {
        "level".to_string()
    } else {
        clean
    }
}

/// Convert a Unix timestamp in seconds to `(ISO-8601 UTC, compact filename stamp)`.
fn format_utc_timestamp(unix_secs: u64) -> (String, String) {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    let sec = rem % 60;

    // Howard Hinnant's civil-from-days algorithm (proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(month <= 2);

    (
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z"),
        format!("{year:04}{month:02}{day:02}-{hour:02}{min:02}{sec:02}"),
    )
}

fn utc_now_strings() -> (String, String) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_utc_timestamp(secs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::load_embedded;
    use std::sync::Arc;
    use superluna_core::Level;

    fn temp_recordings_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "superluna-recorder-test-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn utc_timestamp_formatting_matches_known_dates() {
        assert_eq!(
            format_utc_timestamp(0),
            ("1970-01-01T00:00:00Z".into(), "19700101-000000".into())
        );
        // 2026-12-25T10:30:45Z
        assert_eq!(
            format_utc_timestamp(1_798_194_645),
            ("2026-12-25T10:30:45Z".into(), "20261225-103045".into())
        );
    }

    #[test]
    fn records_attempt_with_checkpoints_and_level_snapshot() {
        let dir = temp_recordings_dir("basic");
        let loaded = load_embedded();
        let level_ron = "(id: \"slope-test\", name: \"Slope Test\", rows: [\"........................\", \"..P.....................\", \"########################\"])";
        let level = Arc::new(Level::parse(level_ron, crate::assets::embedded::ENTITIES).unwrap());
        let mut game = Game::new(level, loaded.feel.clone(), 0, &loaded.scripts);

        let mut rec = PlayRecorder::new(&dir);
        rec.begin_attempt("slope-test", 0, Some(level_ron.to_string()));
        for i in 0..75 {
            let b = if i < 40 {
                Buttons::RIGHT
            } else {
                Buttons::NONE
            };
            game.step(b, &loaded.scripts);
            rec.record_step(b, &game);
            if game.state.status != Status::Playing {
                break;
            }
        }
        let path = rec
            .finish_attempt("restart")
            .expect("attempt with frames writes replay");
        let body = std::fs::read_to_string(&path).expect("replay readable");
        assert!(body.starts_with("# replay v1\n"));
        assert!(body.contains("level slope-test\n"));
        assert!(body.contains("seed 0\n"));
        assert!(body.contains("inputs "));
        assert!(body.contains("check 60 "));
        assert!(body.contains("check 75 "));
        assert!(body.contains("end playing 75\n"));
        assert!(body.contains("# player "));

        // Sibling .ron snapshot should exist alongside the .replay file.
        let ron_path = path.with_extension("ron");
        assert_eq!(std::fs::read_to_string(&ron_path).unwrap(), level_ron);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flushes_immediately_on_death() {
        let dir = temp_recordings_dir("death");
        let loaded = load_embedded();
        let level_ron = "(id: \"pit-test\", name: \"Pit Test\", rows: [\"............\", \"..P.........\", \"#####.......\"])";
        let level = Arc::new(Level::parse(level_ron, crate::assets::embedded::ENTITIES).unwrap());
        let mut game = Game::new(level, loaded.feel.clone(), 0, &loaded.scripts);

        let mut rec = PlayRecorder::new(&dir);
        rec.begin_attempt("pit-test", 0, None);
        for _ in 0..120 {
            game.step(Buttons::RIGHT, &loaded.scripts);
            rec.record_step(Buttons::RIGHT, &game);
            if game.state.status != Status::Playing {
                break;
            }
        }
        assert_eq!(game.state.status, Status::Dead);
        // Should already be written to disk without calling finish_attempt.
        let entries: Vec<_> = std::fs::read_dir(&dir)
            .expect("dir exists on death")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        assert_eq!(entries.len(), 1);
        let body = std::fs::read_to_string(&entries[0]).unwrap();
        assert!(body.contains("# trigger dead\n"));
        assert!(body.contains(&format!("end dead {}\n", game.state.frame)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn skips_empty_attempts_without_creating_files() {
        let dir = temp_recordings_dir("empty");
        let mut rec = PlayRecorder::new(&dir);
        rec.begin_attempt("meadow-1", 0, None);
        assert_eq!(rec.finish_attempt("restart"), None);
        assert!(!dir.exists());
    }

    #[test]
    fn drop_flushes_in_progress_attempt() {
        let dir = temp_recordings_dir("drop");
        let loaded = load_embedded();
        let mut game = Game::new(
            loaded.level("meadow-1").unwrap(),
            loaded.feel.clone(),
            0,
            &loaded.scripts,
        );
        {
            let mut rec = PlayRecorder::new(&dir);
            rec.begin_attempt("meadow-1", 0, None);
            for _ in 0..10 {
                game.step(Buttons::RIGHT, &loaded.scripts);
                rec.record_step(Buttons::RIGHT, &game);
            }
        }
        let entries: Vec<_> = std::fs::read_dir(&dir)
            .expect("dir created on drop")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        assert_eq!(entries.len(), 1);
        let body = std::fs::read_to_string(&entries[0]).unwrap();
        assert!(body.contains("# trigger exit\n"));
        assert!(body.contains("inputs 10*R\n"));
        assert!(body.contains("end playing 10\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
