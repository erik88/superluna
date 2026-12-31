use crate::{TILE, WorldTheme};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use superluna_script_api::{SUB, TILE_PX, WorldQuery};

/// Linear slope shape within a single 16x16 tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlopeKind {
    /// 1:1 (45°) rising to the right (`/`): left edge at bottom (`TILE`), right edge at top (`0`).
    SteepUp,
    /// 1:1 (45°) descending to the right (`\`): left edge at top (`0`), right edge at bottom (`TILE`).
    SteepDown,
    /// 2:1 (26.6°) rising to the right, lower half: left edge `TILE`, right edge `TILE/2`.
    GentleUpLow,
    /// 2:1 (26.6°) rising to the right, upper half: left edge `TILE/2`, right edge `0`.
    GentleUpHigh,
    /// 2:1 (26.6°) descending to the right, upper half: left edge `0`, right edge `TILE/2`.
    GentleDownHigh,
    /// 2:1 (26.6°) descending to the right, lower half: left edge `TILE/2`, right edge `TILE`.
    GentleDownLow,
}

impl SlopeKind {
    /// Surface Y offset from the top of the tile (`0..=TILE`) at horizontal offset `lx` (`0..=TILE`).
    pub fn surface_offset(self, lx: i32) -> i32 {
        let lx = lx.clamp(0, TILE);
        match self {
            SlopeKind::SteepUp => TILE - lx,
            SlopeKind::SteepDown => lx,
            SlopeKind::GentleUpLow => TILE - lx / 2,
            SlopeKind::GentleUpHigh => TILE / 2 - lx / 2,
            SlopeKind::GentleDownHigh => lx / 2,
            SlopeKind::GentleDownLow => TILE / 2 + lx / 2,
        }
    }

    /// Horizontal downhill direction: `-1` (left) for right-rising slopes, `+1` (right) for right-descending.
    pub fn downhill_dir(self) -> i32 {
        match self {
            SlopeKind::SteepUp | SlopeKind::GentleUpLow | SlopeKind::GentleUpHigh => -1,
            SlopeKind::SteepDown | SlopeKind::GentleDownHigh | SlopeKind::GentleDownLow => 1,
        }
    }

    /// True for 1:1 (45°) slopes, false for 2:1 (26.6°) gentle slopes.
    pub fn is_steep(self) -> bool {
        matches!(self, SlopeKind::SteepUp | SlopeKind::SteepDown)
    }

    /// True if this slope meets the top edge (`0`) on its right side (`lx == TILE`).
    pub fn crests_right(self) -> bool {
        matches!(self, SlopeKind::SteepUp | SlopeKind::GentleUpHigh)
    }

    /// True if this slope meets the top edge (`0`) on its left side (`lx == 0`).
    pub fn crests_left(self) -> bool {
        matches!(self, SlopeKind::SteepDown | SlopeKind::GentleDownHigh)
    }
}

/// Canonical exit identifier for standard goal tiles (`G`).
pub const EXIT_NORMAL: &str = "normal";
/// Canonical exit identifier for secret goal tiles (`S`).
pub const EXIT_SECRET: &str = "secret";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tile {
    Empty,
    Solid,
    /// Can be jumped up through and stood on.
    Platform,
    /// Solid terrain tile with a sloped top surface.
    Slope(SlopeKind),
    /// Touching it completes the level via the normal exit (`"normal"`).
    Goal,
    /// Touching it completes the level via the secret exit (`"secret"`).
    SecretGoal,
}

/// How an entity kind behaves. Loaded from `content/entities.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityDef {
    /// Script id, e.g. `"walker"` for `content/scripts/walker.rhai`.
    pub script: String,
    /// Hitbox in pixels.
    pub w: i32,
    pub h: i32,
    #[serde(default = "yes")]
    pub gravity: bool,
    /// Optional gravity acceleration override (sub-pixels/frame^2); defaults to `feel.gravity`.
    #[serde(default)]
    pub gravity_accel: Option<i32>,
    /// Optional terminal fall speed override (sub-pixels/frame); defaults to `feel.max_fall`.
    #[serde(default)]
    pub max_fall: Option<i32>,
    #[serde(default = "yes")]
    pub stompable: bool,
    #[serde(default = "yes")]
    pub harmful: bool,
    /// When true, acts as a solid block that the player can stand on and enemies turn around at.
    #[serde(default)]
    pub solid: bool,
    /// When true, acts as a one-way rideable platform that carries the player and grounded entities.
    #[serde(default)]
    pub platform: bool,
    /// When false, integrates `(vx, vy)` directly without colliding against tiles or solid blocks
    /// (e.g. flying enemies moving along scripted paths).
    #[serde(default = "yes")]
    pub tile_collide: bool,
}

fn yes() -> bool {
    true
}

fn default_semisolid_style() -> String {
    "meadow".into()
}

fn default_slope_grade() -> SlopeGrade {
    SlopeGrade::Steep
}

/// Grade for a structured solid terrain [`SlopeRun`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlopeGrade {
    /// 1:1 (45°), width equals `rise`.
    Steep,
    /// 2:1 (26.6°), width equals `2 * rise`.
    Gentle,
}

/// A structured solid terrain slope ramp stamped into the tile grid at load time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlopeRun {
    /// Leftmost tile column of the ramp.
    pub x: i32,
    /// Bottom tile row of the ramp (the row sitting on ground, rising upward `rise` tiles).
    pub y: i32,
    /// Vertical height in tiles (`>= 1`). Width is `rise` for `Steep`, `2 * rise` for `Gentle`.
    pub rise: i32,
    /// `+1` rises to the right (`/`), `-1` descends to the right (`\`).
    pub dir: i32,
    #[serde(default = "default_slope_grade")]
    pub grade: SlopeGrade,
    /// Fill tiles below the ramp down to `y` with `Tile::Solid` (default true).
    #[serde(default = "yes")]
    pub fill: bool,
}

/// Optional sloped shoulder on the left or right side of a [`SemiSolid`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SemiSolidSlope {
    #[default]
    None,
    /// 1:1 (45°) ramp spanning `rise` tiles horizontally and vertically.
    Steep(i32),
    /// 2:1 (26.6°) ramp spanning `2 * rise` tiles horizontally and `rise` vertically.
    Gentle(i32),
}

impl SemiSolidSlope {
    pub fn rise(self) -> i32 {
        match self {
            SemiSolidSlope::None => 0,
            SemiSolidSlope::Steep(r) | SemiSolidSlope::Gentle(r) => r,
        }
    }

    pub fn width(self) -> i32 {
        match self {
            SemiSolidSlope::None => 0,
            SemiSolidSlope::Steep(r) => r,
            SemiSolidSlope::Gentle(r) => r * 2,
        }
    }
}

/// Cell classification inside a [`SemiSolid`] bounding box (shared by physics and rendering).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SemiSolidCell {
    Empty,
    FlatTop,
    Slope(SlopeKind),
    Body,
}

/// A layered semi-solid ledge/hill drawn behind terrain and entities.
/// Its top row and any sloped shoulders act as one-way landing surfaces for both player and entities.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemiSolid {
    /// Top-left tile column of the bounding box.
    pub x: i32,
    /// Top-left tile row of the highest surface.
    pub y: i32,
    /// Total bounding width in tiles (must be `>= left_slope.width() + right_slope.width()`).
    pub w: i32,
    /// Total bounding height in tiles (must be `>= max(left_slope.rise(), right_slope.rise())`).
    pub h: i32,
    /// Visual style name (e.g. `"meadow"`, `"moss"`, `"timber"`).
    #[serde(default = "default_semisolid_style")]
    pub style: String,
    /// Optional uphill ramp on the left shoulder.
    #[serde(default)]
    pub left_slope: SemiSolidSlope,
    /// Optional downhill ramp on the right shoulder.
    #[serde(default)]
    pub right_slope: SemiSolidSlope,
}

impl SemiSolid {
    /// Classify world tile `(col, row)` within this semi-solid.
    pub fn cell_at(&self, col: i32, row: i32) -> SemiSolidCell {
        let rel_c = col - self.x;
        let rel_r = row - self.y;
        if rel_c < 0 || rel_c >= self.w || rel_r < 0 || rel_r >= self.h {
            return SemiSolidCell::Empty;
        }
        let lw = self.left_slope.width();
        let rw = self.right_slope.width();
        if rel_c < lw {
            match self.left_slope {
                SemiSolidSlope::None => SemiSolidCell::Empty,
                SemiSolidSlope::Steep(rise) => {
                    let surf_r = (rise - 1) - rel_c;
                    if rel_r < surf_r {
                        SemiSolidCell::Empty
                    } else if rel_r == surf_r {
                        SemiSolidCell::Slope(SlopeKind::SteepUp)
                    } else {
                        SemiSolidCell::Body
                    }
                }
                SemiSolidSlope::Gentle(rise) => {
                    let k = rel_c / 2;
                    let surf_r = (rise - 1) - k;
                    if rel_r < surf_r {
                        SemiSolidCell::Empty
                    } else if rel_r == surf_r {
                        let kind = if rel_c % 2 == 0 {
                            SlopeKind::GentleUpLow
                        } else {
                            SlopeKind::GentleUpHigh
                        };
                        SemiSolidCell::Slope(kind)
                    } else {
                        SemiSolidCell::Body
                    }
                }
            }
        } else if rel_c >= self.w - rw {
            let rc = rel_c - (self.w - rw);
            match self.right_slope {
                SemiSolidSlope::None => SemiSolidCell::Empty,
                SemiSolidSlope::Steep(_) => {
                    let surf_r = rc;
                    if rel_r < surf_r {
                        SemiSolidCell::Empty
                    } else if rel_r == surf_r {
                        SemiSolidCell::Slope(SlopeKind::SteepDown)
                    } else {
                        SemiSolidCell::Body
                    }
                }
                SemiSolidSlope::Gentle(_) => {
                    let k = rc / 2;
                    let surf_r = k;
                    if rel_r < surf_r {
                        SemiSolidCell::Empty
                    } else if rel_r == surf_r {
                        let kind = if rc % 2 == 0 {
                            SlopeKind::GentleDownHigh
                        } else {
                            SlopeKind::GentleDownLow
                        };
                        SemiSolidCell::Slope(kind)
                    } else {
                        SemiSolidCell::Body
                    }
                }
            }
        } else if rel_r == 0 {
            SemiSolidCell::FlatTop
        } else {
            SemiSolidCell::Body
        }
    }
}

/// Standable floor surface inside a single tile, returned by [`Level::for_each_surface_at`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloorSurface {
    /// Horizontal top edge at `row * TILE`. `solid == true` for `Tile::Solid`, false for one-way.
    Flat { solid: bool },
    /// Linear slope top edge. `solid == true` for `Tile::Slope`, false for semi-solid slopes.
    Slope { kind: SlopeKind, solid: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoinKind {
    /// Standard collectible coin (+1 to the coin counter).
    Coin,
    /// Large special collectible coin (crescent moon medallion).
    MoonCoin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoinSpawn {
    /// Tile column.
    pub x: i32,
    /// Tile row.
    pub y: i32,
    pub kind: CoinKind,
}

/// How an entity traverses its [`EntityPath`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PathMode {
    /// Travel forward to the final waypoint, then reverse back along the path.
    #[default]
    PingPong,
    /// Closed loop: continue from the final waypoint back to the first.
    Loop,
    /// Travel from the first waypoint to the final waypoint and stop there.
    Once,
}

impl PathMode {
    pub fn as_i32(self) -> i32 {
        match self {
            PathMode::PingPong => 0,
            PathMode::Loop => 1,
            PathMode::Once => 2,
        }
    }
}

/// Per-instance movement path defined in tile coordinates.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityPath {
    /// Ordered waypoints in tile `(col, row)` coordinates (at least one point).
    pub points: Vec<(i32, i32)>,
    /// Traversal mode (`PingPong`, `Loop`, or `Once`).
    #[serde(default)]
    pub mode: PathMode,
    /// Optional speed override in sub-pixels per frame (must be `1..TILE`).
    #[serde(default)]
    pub speed: Option<i32>,
    /// Optional pause in frames at turnaround endpoints (for `PingPong`).
    #[serde(default)]
    pub pause_frames: u16,
    /// Optional starting distance offset along the path in pixels.
    #[serde(default)]
    pub phase_px: i32,
    /// Smoothly curve through waypoints with integer Catmull-Rom interpolation.
    #[serde(default)]
    pub smooth: bool,
    /// Optional visible track/rail rendered along the path (useful for moving platforms).
    #[serde(default)]
    pub track: bool,
}

/// Explicit per-instance entity spawn in a level file (supports per-instance paths and initial vars).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntitySpawn {
    pub kind: String,
    /// Tile column (defaults to `path.points[0].0` when `path` is set).
    #[serde(default)]
    pub x: Option<i32>,
    /// Tile row (defaults to `path.points[0].1` when `path` is set).
    #[serde(default)]
    pub y: Option<i32>,
    /// Optional per-instance hitbox width override in tiles (e.g. for variable-width platforms).
    #[serde(default)]
    pub width_tiles: Option<i32>,
    /// Optional per-instance movement path.
    #[serde(default)]
    pub path: Option<EntityPath>,
    /// Optional initial script vars populated before `on_spawn`.
    #[serde(default)]
    pub vars: BTreeMap<String, i64>,
}

/// Arc-length-parameterized sub-pixel path baked at level load time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BakedPath {
    pub points_sub: Vec<(i32, i32)>,
    pub cum_len: Vec<i32>,
    pub mode: PathMode,
    pub speed: Option<i32>,
    pub pause_frames: u16,
    pub phase_sub: i32,
    pub track: bool,
}

impl BakedPath {
    pub fn total_len(&self) -> i32 {
        self.cum_len.last().copied().unwrap_or(0)
    }

    pub fn sample(&self, dist_sub: i32) -> (i32, i32) {
        let Some(&first) = self.points_sub.first() else {
            return (0, 0);
        };
        let total = self.total_len();
        if self.points_sub.len() <= 1 || total <= 0 {
            return first;
        }
        let d = match self.mode {
            PathMode::Loop => dist_sub.rem_euclid(total),
            PathMode::PingPong | PathMode::Once => dist_sub.clamp(0, total),
        };
        if d <= 0 {
            return first;
        }
        if d >= total {
            return *self.points_sub.last().unwrap_or(&first);
        }
        let idx = self.cum_len.partition_point(|&c| c <= d).saturating_sub(1);
        let next = (idx + 1).min(self.points_sub.len() - 1);
        let seg = self.cum_len[next] - self.cum_len[idx];
        if seg <= 0 {
            return self.points_sub[next];
        }
        let rem = i64::from(d - self.cum_len[idx]);
        let seg = i64::from(seg);
        let (x0, y0) = self.points_sub[idx];
        let (x1, y1) = self.points_sub[next];
        let x = i64::from(x0) + (i64::from(x1 - x0) * rem) / seg;
        let y = i64::from(y0) + (i64::from(y1 - y0) * rem) / seg;
        (x as i32, y as i32)
    }
}

/// Resolved entity spawn stored in [`Level::spawns`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedSpawn {
    pub kind: String,
    pub col: i32,
    pub row: i32,
    /// Optional per-instance width override in pixels (from `width_tiles`).
    pub width_px: Option<i32>,
    pub path: Option<BakedPath>,
    pub vars: BTreeMap<String, i64>,
}

pub(crate) fn spawn_pos_sub(
    col: i32,
    row: i32,
    w_px: i32,
    h_px: i32,
    is_platform: bool,
) -> (i32, i32) {
    let x = col * TILE + (TILE - w_px * SUB) / 2;
    let y = if is_platform {
        row * TILE
    } else {
        (row + 1) * TILE - h_px * SUB
    };
    (x, y)
}

fn seg_len_sub(a: (i32, i32), b: (i32, i32)) -> i32 {
    let dx = i64::from(b.0) - i64::from(a.0);
    let dy = i64::from(b.1) - i64::from(a.1);
    let sq = (dx * dx + dy * dy) as u64;
    sq.isqrt().min(i32::MAX as u64) as i32
}

fn catmull_rom_point(
    p0: (i32, i32),
    p1: (i32, i32),
    p2: (i32, i32),
    p3: (i32, i32),
    step: i64,
    steps: i64,
) -> (i32, i32) {
    let s = steps;
    let s2 = s * s;
    let s3 = s2 * s;
    let t = step;
    let t2 = t * t;
    let t3 = t2 * t;
    let eval = |a: i32, b: i32, c: i32, d: i32| -> i32 {
        let (a, b, c, d) = (i64::from(a), i64::from(b), i64::from(c), i64::from(d));
        let num = 2 * s3 * b
            + (-a + c) * s2 * t
            + (2 * a - 5 * b + 4 * c - d) * s * t2
            + (-a + 3 * b - 3 * c + d) * t3;
        (num + s3).div_euclid(2 * s3) as i32
    };
    (eval(p0.0, p1.0, p2.0, p3.0), eval(p0.1, p1.1, p2.1, p3.1))
}

fn bake_path(ep: &EntityPath, w_px: i32, h_px: i32, is_platform: bool) -> BakedPath {
    let ctrl: Vec<(i32, i32)> = ep
        .points
        .iter()
        .map(|&(c, r)| spawn_pos_sub(c, r, w_px, h_px, is_platform))
        .collect();
    let n = ctrl.len();
    let mut points_sub = Vec::new();
    if n <= 1 {
        points_sub.extend(ctrl);
    } else if ep.smooth && n >= 3 {
        const STEPS: i64 = 8;
        points_sub.push(ctrl[0]);
        let spans = if ep.mode == PathMode::Loop { n } else { n - 1 };
        for i in 0..spans {
            let (p0, p1, p2, p3) = if ep.mode == PathMode::Loop {
                (
                    ctrl[(i + n - 1) % n],
                    ctrl[i],
                    ctrl[(i + 1) % n],
                    ctrl[(i + 2) % n],
                )
            } else {
                let p1 = ctrl[i];
                let p2 = ctrl[i + 1];
                let p0 = if i == 0 {
                    (2 * p1.0 - p2.0, 2 * p1.1 - p2.1)
                } else {
                    ctrl[i - 1]
                };
                let p3 = if i + 2 >= n {
                    (2 * p2.0 - p1.0, 2 * p2.1 - p1.1)
                } else {
                    ctrl[i + 2]
                };
                (p0, p1, p2, p3)
            };
            for step in 1..STEPS {
                points_sub.push(catmull_rom_point(p0, p1, p2, p3, step, STEPS));
            }
            points_sub.push(p2);
        }
    } else {
        points_sub.extend_from_slice(&ctrl);
        if ep.mode == PathMode::Loop {
            points_sub.push(ctrl[0]);
        }
    }

    let mut cum_len = Vec::with_capacity(points_sub.len());
    let mut acc = 0i32;
    if !points_sub.is_empty() {
        cum_len.push(0);
        for w in points_sub.windows(2) {
            acc = acc.saturating_add(seg_len_sub(w[0], w[1]));
            cum_len.push(acc);
        }
    }
    let total = acc;
    let raw_phase = ep.phase_px.saturating_mul(SUB);
    let phase_sub = if total <= 0 {
        0
    } else if ep.mode == PathMode::Loop {
        raw_phase.rem_euclid(total)
    } else {
        raw_phase.clamp(0, total)
    };

    BakedPath {
        points_sub,
        cum_len,
        mode: ep.mode,
        speed: ep.speed,
        pause_frames: ep.pause_frames,
        phase_sub,
        track: ep.track,
    }
}

/// The on-disk level format: an ASCII grid plus a legend for entities, optional solid slope runs,
/// optional layered semi-solid hills, and optional explicit coin spawns.
///
/// Grid characters: `.` empty, `#` solid, `=` platform, `G` goal, `S` secret goal, `P` player
/// start, `o` coin, `O` big moon coin (unless overridden in `legend`).
/// Any other character must appear in `legend`, which maps it to an entity kind.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LevelFile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub theme: WorldTheme,
    #[serde(default)]
    pub music: Option<String>,
    #[serde(default)]
    pub legend: BTreeMap<char, String>,
    #[serde(default)]
    pub slopes: Vec<SlopeRun>,
    #[serde(default)]
    pub semisolids: Vec<SemiSolid>,
    #[serde(default)]
    pub coins: Vec<CoinSpawn>,
    #[serde(default)]
    pub entities: Vec<EntitySpawn>,
    pub rows: Vec<String>,
}

#[derive(Debug)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ParseError {}

const SS_FLAT_TOP: u8 = 1;
const SS_SLOPE: u8 = 2;

/// Static level data. Never changes during play, so it is shared (`Arc`) rather than saved.
#[derive(Clone, Debug)]
pub struct Level {
    pub id: String,
    pub name: String,
    /// Visual theme (controls tileset and parallax background in the frontend).
    pub theme: WorldTheme,
    /// Optional music track filename under `content/music/`.
    pub music: Option<String>,
    /// Size in tiles.
    pub width: i32,
    pub height: i32,
    tiles: Vec<Tile>,
    /// Layered semi-solid rectangles/hills in back-to-front draw order.
    pub semisolids: Vec<SemiSolid>,
    /// Precomputed `width * height` bitmask (`SS_FLAT_TOP`, `SS_SLOPE`) for fast surface queries.
    semisolid_flags: Vec<u8>,
    /// Collectible coins in deterministic reading/declaration order.
    pub coins: Vec<CoinSpawn>,
    /// Tile column and row of the player start.
    pub player_start: (i32, i32),
    /// Resolved entity spawns (grid reading order followed by explicit `entities`).
    pub spawns: Vec<ResolvedSpawn>,
    pub defs: BTreeMap<String, EntityDef>,
}

impl Level {
    pub fn parse(level_ron: &str, entities_ron: &str) -> Result<Level, ParseError> {
        let file: LevelFile =
            ron::from_str(level_ron).map_err(|e| ParseError(format!("level: {e}")))?;
        let defs: BTreeMap<String, EntityDef> =
            ron::from_str(entities_ron).map_err(|e| ParseError(format!("entities.ron: {e}")))?;
        Level::from_file(file, defs)
    }

    pub fn from_file(
        file: LevelFile,
        defs: BTreeMap<String, EntityDef>,
    ) -> Result<Level, ParseError> {
        let height = file.rows.len() as i32;
        let width = file
            .rows
            .iter()
            .map(|r| r.chars().count())
            .max()
            .unwrap_or(0) as i32;
        if width == 0 || height == 0 {
            return Err(ParseError(format!("{}: empty level", file.id)));
        }
        let mut tiles = vec![Tile::Empty; (width * height) as usize];
        let mut player_start = None;
        let mut spawns = Vec::new();
        let mut coins = Vec::new();
        for (row, line) in file.rows.iter().enumerate() {
            for (col, c) in line.chars().enumerate() {
                let (col, row) = (col as i32, row as i32);
                let tile = match c {
                    '.' | ' ' => Tile::Empty,
                    '#' => Tile::Solid,
                    '=' => Tile::Platform,
                    'G' => Tile::Goal,
                    'S' => Tile::SecretGoal,
                    'P' => {
                        if player_start.replace((col, row)).is_some() {
                            return Err(ParseError(format!("{}: more than one 'P'", file.id)));
                        }
                        Tile::Empty
                    }
                    other => {
                        if let Some(kind) = file.legend.get(&other) {
                            if !defs.contains_key(kind) {
                                return Err(ParseError(format!(
                                    "{}: legend maps '{other}' to unknown entity kind '{kind}'",
                                    file.id
                                )));
                            }
                            spawns.push(ResolvedSpawn {
                                kind: kind.clone(),
                                col,
                                row,
                                width_px: None,
                                path: None,
                                vars: BTreeMap::new(),
                            });
                            Tile::Empty
                        } else if other == 'o' {
                            coins.push(CoinSpawn {
                                x: col,
                                y: row,
                                kind: CoinKind::Coin,
                            });
                            Tile::Empty
                        } else if other == 'O' {
                            coins.push(CoinSpawn {
                                x: col,
                                y: row,
                                kind: CoinKind::MoonCoin,
                            });
                            Tile::Empty
                        } else {
                            return Err(ParseError(format!(
                                "{}: unknown character '{other}' at column {col}, row {row}",
                                file.id
                            )));
                        }
                    }
                };
                tiles[(row * width + col) as usize] = tile;
            }
        }
        for (idx, sr) in file.slopes.iter().enumerate() {
            if sr.rise <= 0 {
                return Err(ParseError(format!(
                    "{}: slope #{idx} has non-positive rise ({})",
                    file.id, sr.rise
                )));
            }
            if sr.dir != 1 && sr.dir != -1 {
                return Err(ParseError(format!(
                    "{}: slope #{idx} has invalid dir ({}; expected 1 or -1)",
                    file.id, sr.dir
                )));
            }
            let mut set_tile = |c: i32, r: i32, t: Tile| {
                if c >= 0 && c < width && r >= 0 && r < height {
                    tiles[(r * width + c) as usize] = t;
                }
            };
            match (sr.grade, sr.dir) {
                (SlopeGrade::Steep, 1) => {
                    for k in 0..sr.rise {
                        let c = sr.x + k;
                        let r = sr.y - k;
                        set_tile(c, r, Tile::Slope(SlopeKind::SteepUp));
                        if sr.fill {
                            for fr in (r + 1)..=sr.y {
                                set_tile(c, fr, Tile::Solid);
                            }
                        }
                    }
                }
                (SlopeGrade::Steep, -1) => {
                    for k in 0..sr.rise {
                        let c = sr.x + k;
                        let r = sr.y - (sr.rise - 1) + k;
                        set_tile(c, r, Tile::Slope(SlopeKind::SteepDown));
                        if sr.fill {
                            for fr in (r + 1)..=sr.y {
                                set_tile(c, fr, Tile::Solid);
                            }
                        }
                    }
                }
                (SlopeGrade::Gentle, 1) => {
                    for k in 0..sr.rise {
                        let r = sr.y - k;
                        let c_lo = sr.x + k * 2;
                        let c_hi = c_lo + 1;
                        set_tile(c_lo, r, Tile::Slope(SlopeKind::GentleUpLow));
                        set_tile(c_hi, r, Tile::Slope(SlopeKind::GentleUpHigh));
                        if sr.fill {
                            for fr in (r + 1)..=sr.y {
                                set_tile(c_lo, fr, Tile::Solid);
                                set_tile(c_hi, fr, Tile::Solid);
                            }
                        }
                    }
                }
                (SlopeGrade::Gentle, -1) => {
                    for k in 0..sr.rise {
                        let r = sr.y - (sr.rise - 1) + k;
                        let c_hi = sr.x + k * 2;
                        let c_lo = c_hi + 1;
                        set_tile(c_hi, r, Tile::Slope(SlopeKind::GentleDownHigh));
                        set_tile(c_lo, r, Tile::Slope(SlopeKind::GentleDownLow));
                        if sr.fill {
                            for fr in (r + 1)..=sr.y {
                                set_tile(c_hi, fr, Tile::Solid);
                                set_tile(c_lo, fr, Tile::Solid);
                            }
                        }
                    }
                }
                _ => unreachable!(),
            }
        }
        let mut semisolid_flags = vec![0u8; (width * height) as usize];
        for (idx, ss) in file.semisolids.iter().enumerate() {
            if ss.w <= 0 || ss.h <= 0 {
                return Err(ParseError(format!(
                    "{}: semisolid #{idx} has non-positive size ({}x{})",
                    file.id, ss.w, ss.h
                )));
            }
            if ss.left_slope.rise() < 0 || ss.right_slope.rise() < 0 {
                return Err(ParseError(format!(
                    "{}: semisolid #{idx} has negative slope rise",
                    file.id
                )));
            }
            if ss.left_slope.width() + ss.right_slope.width() > ss.w {
                return Err(ParseError(format!(
                    "{}: semisolid #{idx} slope widths exceed width {}",
                    file.id, ss.w
                )));
            }
            if ss.left_slope.rise() > ss.h || ss.right_slope.rise() > ss.h {
                return Err(ParseError(format!(
                    "{}: semisolid #{idx} slope rise exceeds height {}",
                    file.id, ss.h
                )));
            }
            let c_start = ss.x.max(0);
            let c_end = (ss.x + ss.w).min(width);
            let r_start = ss.y.max(0);
            let r_end = (ss.y + ss.h).min(height);
            for r in r_start..r_end {
                for c in c_start..c_end {
                    match ss.cell_at(c, r) {
                        SemiSolidCell::FlatTop => {
                            semisolid_flags[(r * width + c) as usize] |= SS_FLAT_TOP;
                        }
                        SemiSolidCell::Slope(_) => {
                            semisolid_flags[(r * width + c) as usize] |= SS_SLOPE;
                        }
                        SemiSolidCell::Empty | SemiSolidCell::Body => {}
                    }
                }
            }
        }
        for (idx, coin) in file.coins.iter().enumerate() {
            if coin.x < 0 || coin.x >= width || coin.y < 0 || coin.y >= height {
                return Err(ParseError(format!(
                    "{}: coin #{idx} out of bounds ({}, {})",
                    file.id, coin.x, coin.y
                )));
            }
            coins.push(*coin);
        }
        for (idx, ent) in file.entities.into_iter().enumerate() {
            let Some(def) = defs.get(&ent.kind) else {
                return Err(ParseError(format!(
                    "{}: entity #{idx} has unknown kind '{}'",
                    file.id, ent.kind
                )));
            };
            let width_px = if let Some(wt) = ent.width_tiles {
                if !(1..=32).contains(&wt) {
                    return Err(ParseError(format!(
                        "{}: entity #{idx} ('{}') width_tiles {wt} out of range 1..=32",
                        file.id, ent.kind
                    )));
                }
                Some(wt * TILE_PX)
            } else {
                None
            };
            let w_px = width_px.unwrap_or(def.w);
            let (col, row, path) = if let Some(ep) = ent.path {
                if ep.points.is_empty() {
                    return Err(ParseError(format!(
                        "{}: entity #{idx} ('{}') path has no waypoints",
                        file.id, ent.kind
                    )));
                }
                if let Some(speed) = ep.speed
                    && (speed <= 0 || speed >= TILE)
                {
                    return Err(ParseError(format!(
                        "{}: entity #{idx} ('{}') path speed {speed} out of range 1..{TILE}",
                        file.id, ent.kind
                    )));
                }
                let col = ent.x.unwrap_or(ep.points[0].0);
                let row = ent.y.unwrap_or(ep.points[0].1);
                let baked = bake_path(&ep, w_px, def.h, def.platform);
                (col, row, Some(baked))
            } else {
                let (Some(col), Some(row)) = (ent.x, ent.y) else {
                    return Err(ParseError(format!(
                        "{}: entity #{idx} ('{}') without path requires both x and y",
                        file.id, ent.kind
                    )));
                };
                (col, row, None)
            };
            spawns.push(ResolvedSpawn {
                kind: ent.kind,
                col,
                row,
                width_px,
                path,
                vars: ent.vars,
            });
        }
        let player_start =
            player_start.ok_or_else(|| ParseError(format!("{}: no player start 'P'", file.id)))?;
        Ok(Level {
            id: file.id,
            name: file.name,
            theme: file.theme,
            music: file.music,
            width,
            height,
            tiles,
            semisolids: file.semisolids,
            semisolid_flags,
            coins,
            player_start,
            spawns,
            defs,
        })
    }

    /// Tile at a tile coordinate. Outside the level: solid to the left and right (walls), empty
    /// above and below (so you can jump off the top and fall into pits).
    pub fn tile(&self, col: i32, row: i32) -> Tile {
        if col < 0 || col >= self.width {
            return Tile::Solid;
        }
        if row < 0 || row >= self.height {
            return Tile::Empty;
        }
        self.tiles[(row * self.width + col) as usize]
    }

    fn semisolid_flag(&self, col: i32, row: i32) -> u8 {
        if col < 0 || col >= self.width || row < 0 || row >= self.height {
            return 0;
        }
        self.semisolid_flags[(row * self.width + col) as usize]
    }

    /// Whether tile `(col, row)` is the flat standable top surface of any semi-solid.
    pub fn has_semisolid_top(&self, col: i32, row: i32) -> bool {
        (self.semisolid_flag(col, row) & SS_FLAT_TOP) != 0
    }

    /// Whether tile `(col, row)` contains a sloped top surface from any semi-solid.
    pub fn has_semisolid_slope(&self, col: i32, row: i32) -> bool {
        (self.semisolid_flag(col, row) & SS_SLOPE) != 0
    }

    /// Whether tile `(col, row)` is a one-way landing surface (thin platform or semi-solid flat/slope top).
    pub fn is_one_way(&self, col: i32, row: i32) -> bool {
        self.tile(col, row) == Tile::Platform || self.semisolid_flag(col, row) != 0
    }

    /// Visit every standable floor surface inside tile `(col, row)` (terrain and semi-solids).
    pub fn for_each_surface_at(&self, col: i32, row: i32, mut f: impl FnMut(FloorSurface)) {
        match self.tile(col, row) {
            Tile::Solid => f(FloorSurface::Flat { solid: true }),
            Tile::Platform => f(FloorSurface::Flat { solid: false }),
            Tile::Slope(kind) => f(FloorSurface::Slope { kind, solid: true }),
            Tile::Empty | Tile::Goal | Tile::SecretGoal => {}
        }
        let flag = self.semisolid_flag(col, row);
        if (flag & SS_FLAT_TOP) != 0 {
            f(FloorSurface::Flat { solid: false });
        }
        if (flag & SS_SLOPE) != 0 {
            for ss in &self.semisolids {
                if let SemiSolidCell::Slope(kind) = ss.cell_at(col, row) {
                    f(FloorSurface::Slope { kind, solid: false });
                }
            }
        }
    }

    /// Whether tile `(col, row)` has a slope surface (solid or semi-solid) that crests on its right edge.
    pub fn has_slope_cresting_right(&self, col: i32, row: i32) -> bool {
        if let Tile::Slope(k) = self.tile(col, row)
            && k.crests_right()
        {
            return true;
        }
        if self.has_semisolid_slope(col, row) {
            for ss in &self.semisolids {
                if let SemiSolidCell::Slope(k) = ss.cell_at(col, row)
                    && k.crests_right()
                {
                    return true;
                }
            }
        }
        false
    }

    /// Whether tile `(col, row)` has a slope surface (solid or semi-solid) that crests on its left edge.
    pub fn has_slope_cresting_left(&self, col: i32, row: i32) -> bool {
        if let Tile::Slope(k) = self.tile(col, row)
            && k.crests_left()
        {
            return true;
        }
        if self.has_semisolid_slope(col, row) {
            for ss in &self.semisolids {
                if let SemiSolidCell::Slope(k) = ss.cell_at(col, row)
                    && k.crests_left()
                {
                    return true;
                }
            }
        }
        false
    }

    /// Whether tile `(col, row)` contains any slope surface (solid or semi-solid).
    pub fn has_any_slope(&self, col: i32, row: i32) -> bool {
        matches!(self.tile(col, row), Tile::Slope(_)) || self.has_semisolid_slope(col, row)
    }

    /// Highest standable surface Y (in sub-pixels) at exact sub-pixel column `px` inside tile `(col, row)`,
    /// if any exists. Used for visual/outro ground queries.
    pub fn surface_y_at(&self, col: i32, row: i32, lx: i32) -> Option<i32> {
        let mut best: Option<i32> = None;
        let top = row * TILE;
        self.for_each_surface_at(col, row, |surf| {
            let y = match surf {
                FloorSurface::Flat { .. } => top,
                FloorSurface::Slope { kind, .. } => top + kind.surface_offset(lx),
            };
            best = Some(best.map_or(y, |b| b.min(y)));
        });
        best
    }

    /// Total number of big moon coins placed in this level.
    pub fn total_moon_coins(&self) -> u32 {
        self.coins
            .iter()
            .filter(|c| c.kind == CoinKind::MoonCoin)
            .count() as u32
    }

    /// Pickup hitbox `(x, y, w, h)` in sub-pixels for a coin spawn.
    pub fn coin_box(coin: &CoinSpawn) -> (i32, i32, i32, i32) {
        match coin.kind {
            CoinKind::Coin => (
                coin.x * TILE + 2 * SUB,
                coin.y * TILE + SUB,
                12 * SUB,
                14 * SUB,
            ),
            CoinKind::MoonCoin => (
                coin.x * TILE,
                (coin.y + 1) * TILE - 26 * SUB,
                16 * SUB,
                24 * SUB,
            ),
        }
    }

    pub fn width_px(&self) -> i32 {
        self.width * TILE_PX
    }

    pub fn height_px(&self) -> i32 {
        self.height * TILE_PX
    }

    /// Whether the level contains a normal goal tile (`G`).
    pub fn has_normal_exit(&self) -> bool {
        self.tiles.contains(&Tile::Goal)
    }

    /// Whether the level contains a secret goal tile (`S`).
    pub fn has_secret_exit(&self) -> bool {
        self.tiles.contains(&Tile::SecretGoal)
    }

    /// Indices into [`Self::coins`] of every Moon Coin in deterministic level order.
    pub fn moon_coin_indices(&self) -> Vec<usize> {
        self.coins
            .iter()
            .enumerate()
            .filter_map(|(i, c)| (c.kind == CoinKind::MoonCoin).then_some(i))
            .collect()
    }

    /// Number of Moon Coins placed in this level.
    pub fn moon_coin_count(&self) -> usize {
        self.coins
            .iter()
            .filter(|c| c.kind == CoinKind::MoonCoin)
            .count()
    }
}

impl WorldQuery for Level {
    fn solid_at(&self, px: i32, py: i32) -> bool {
        let (col, row) = (px.div_euclid(TILE_PX), py.div_euclid(TILE_PX));
        match self.tile(col, row) {
            Tile::Solid => true,
            Tile::Slope(kind) => {
                let lx = px.rem_euclid(TILE_PX) * SUB + SUB / 2;
                let ly = py.rem_euclid(TILE_PX) * SUB;
                ly >= kind.surface_offset(lx)
            }
            _ => false,
        }
    }

    fn floor_at(&self, px: i32, py: i32) -> bool {
        let (col, row) = (px.div_euclid(TILE_PX), py.div_euclid(TILE_PX));
        if self.tile(col, row) == Tile::Solid {
            return true;
        }
        // Check standable surfaces in `(col, row - 1..=row + 1)` against the probe height `py`.
        // Across an enemy's half-width probe ahead of its foot center, a continuous 45-degree
        // slope (solid or semi-solid, uphill or downhill, or transitioning to/from flush flat
        // ground) shifts surface Y by at most ~10 px including sub-pixel rounding, whereas a real
        // 1-tile ledge drop or 1-tile overhead platform is a full 16 px (`TILE`) away.
        const MAX_SLOPE_STEP: i32 = 11 * SUB;
        let lx = px.rem_euclid(TILE_PX) * SUB + SUB / 2;
        let py_sub = py * SUB;
        let mut found = false;
        for r in (row - 1)..=(row + 1) {
            self.for_each_surface_at(col, r, |surf| {
                if found {
                    return;
                }
                let sy = match surf {
                    FloorSurface::Flat { .. } => r * TILE,
                    FloorSurface::Slope { kind, .. } => r * TILE + kind.surface_offset(lx),
                };
                if (sy - py_sub).abs() <= MAX_SLOPE_STEP {
                    found = true;
                }
            });
            if found {
                return true;
            }
        }
        false
    }

    fn path_len(&self, entity_id: u32) -> i32 {
        self.spawn_path(entity_id).map_or(0, BakedPath::total_len)
    }

    fn path_mode(&self, entity_id: u32) -> i32 {
        self.spawn_path(entity_id).map_or(0, |p| p.mode.as_i32())
    }

    fn path_speed(&self, entity_id: u32) -> i32 {
        self.spawn_path(entity_id)
            .and_then(|p| p.speed)
            .unwrap_or(0)
    }

    fn path_pause(&self, entity_id: u32) -> i32 {
        self.spawn_path(entity_id)
            .map_or(0, |p| i32::from(p.pause_frames))
    }

    fn path_phase(&self, entity_id: u32) -> i32 {
        self.spawn_path(entity_id).map_or(0, |p| p.phase_sub)
    }

    fn path_sample(&self, entity_id: u32, dist_sub: i32) -> Option<(i32, i32)> {
        self.spawn_path(entity_id).map(|p| p.sample(dist_sub))
    }
}

impl Level {
    /// Return the baked movement path for `entity_id` (1-based spawn index), if any.
    pub fn spawn_path(&self, entity_id: u32) -> Option<&BakedPath> {
        let idx = entity_id.checked_sub(1)? as usize;
        self.spawns.get(idx)?.path.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFS: &str = r#"{ "walker": (script: "walker", w: 14, h: 14) }"#;

    #[test]
    fn parses_grid_and_legend() {
        let lvl = Level::parse(
            "(id: \"t\", name: \"T\", legend: {'w': \"walker\"}, rows: [
                \"....G\",
                \"P.w=.\",
                \"#####\",
            ])",
            DEFS,
        )
        .unwrap();
        assert_eq!(lvl.music, None);
        assert_eq!((lvl.width, lvl.height), (5, 3));
        assert_eq!(lvl.player_start, (0, 1));
        assert_eq!(lvl.spawns.len(), 1);
        assert_eq!(
            (
                lvl.spawns[0].kind.as_str(),
                lvl.spawns[0].col,
                lvl.spawns[0].row
            ),
            ("walker", 2, 1)
        );
        assert_eq!(lvl.tile(3, 1), Tile::Platform);
        assert_eq!(lvl.tile(4, 0), Tile::Goal);
        assert_eq!(lvl.tile(-1, 0), Tile::Solid);
        assert_eq!(lvl.tile(0, 99), Tile::Empty);
        assert!(lvl.solid_at(5, 40));
        assert!(lvl.floor_at(50, 16));
    }

    #[test]
    fn rejects_unknown_characters_and_missing_start() {
        assert!(Level::parse(r#"(id: "t", name: "T", rows: ["P?"])"#, DEFS).is_err());
        assert!(Level::parse("(id: \"t\", name: \"T\", rows: [\"##\"])", DEFS).is_err());
    }

    #[test]
    fn parses_optional_music_field() {
        let lvl = Level::parse(
            "(id: \"t\", name: \"T\", music: Some(\"02-whimsical-hillside.mp3\"), rows: [\"PG\", \"##\"])",
            DEFS,
        )
        .unwrap();
        assert_eq!(lvl.music.as_deref(), Some("02-whimsical-hillside.mp3"));
    }

    #[test]
    fn parses_semisolids_and_coins_and_respects_legend_override() {
        let lvl = Level::parse(
            "(
                id: \"t\",
                name: \"T\",
                semisolids: [
                    (x: 1, y: 1, w: 3, h: 2),
                    (x: 2, y: 0, w: 2, h: 3, style: \"moss\"),
                ],
                coins: [(x: 0, y: 0, kind: Coin)],
                rows: [
                    \"..o.G\",
                    \"P.O..\",
                    \"#####\",
                ],
            )",
            DEFS,
        )
        .unwrap();
        assert_eq!(lvl.semisolids.len(), 2);
        assert_eq!(lvl.semisolids[0].style, "meadow");
        assert_eq!(lvl.semisolids[1].style, "moss");
        // Top rows of both semi-solids are standable; interior body cells are not.
        assert!(lvl.has_semisolid_top(1, 1));
        assert!(lvl.has_semisolid_top(2, 1));
        assert!(lvl.has_semisolid_top(3, 1));
        assert!(lvl.has_semisolid_top(2, 0));
        assert!(lvl.has_semisolid_top(3, 0));
        assert!(!lvl.has_semisolid_top(1, 2));
        assert!(!lvl.has_semisolid_top(0, 1));
        assert!(lvl.floor_at(16 + 4, 16 + 2));
        assert!(!lvl.solid_at(16 + 4, 16 + 2));
        // Coins from grid + explicit list.
        assert_eq!(lvl.coins.len(), 3);
        assert_eq!(lvl.total_moon_coins(), 1);
        assert_eq!(
            lvl.coins[0],
            CoinSpawn {
                x: 2,
                y: 0,
                kind: CoinKind::Coin
            }
        );
        assert_eq!(
            lvl.coins[1],
            CoinSpawn {
                x: 2,
                y: 1,
                kind: CoinKind::MoonCoin
            }
        );
        assert_eq!(
            lvl.coins[2],
            CoinSpawn {
                x: 0,
                y: 0,
                kind: CoinKind::Coin
            }
        );

        // Legend mapping `'o'` overrides built-in coin character.
        let overridden = Level::parse(
            "(id: \"t\", name: \"T\", legend: {'o': \"walker\"}, rows: [\"P.o.G\", \"#####\"])",
            DEFS,
        )
        .unwrap();
        assert!(overridden.coins.is_empty());
        assert_eq!(overridden.spawns.len(), 1);
        assert_eq!(
            (
                overridden.spawns[0].kind.as_str(),
                overridden.spawns[0].col,
                overridden.spawns[0].row
            ),
            ("walker", 2, 0)
        );

        // Invalid semi-solid size is rejected.
        assert!(
            Level::parse(
                "(id: \"t\", name: \"T\", semisolids: [(x: 0, y: 0, w: 0, h: 2)], rows: [\"PG\", \"##\"])",
                DEFS,
            )
            .is_err()
        );
    }

    #[test]
    fn parses_entity_paths_linear_smooth_and_validates() {
        let defs = r#"{
            "bird": (script: "bird", w: 14, h: 12, gravity: false, tile_collide: false),
        }"#;
        let lvl = Level::parse(
            "(
                id: \"paths\",
                name: \"Paths\",
                entities: [
                    (
                        kind: \"bird\",
                        path: Some((
                            points: [(2, 2), (6, 2)],
                            mode: PingPong,
                            speed: Some(160),
                            pause_frames: 12,
                        )),
                    ),
                    (
                        kind: \"bird\",
                        path: Some((
                            points: [(1, 1), (4, 3), (7, 1)],
                            mode: PingPong,
                            smooth: true,
                            phase_px: 16,
                        )),
                    ),
                    (
                        kind: \"bird\",
                        path: Some((
                            points: [(2, 1), (5, 1), (5, 3), (2, 3)],
                            mode: Loop,
                            smooth: true,
                        )),
                    ),
                ],
                rows: [
                    \"..........\",
                    \"..........\",
                    \"..........\",
                    \"P........G\",
                    \"##########\",
                ],
            )",
            defs,
        )
        .unwrap();

        assert_eq!(lvl.spawns.len(), 3);
        assert!(!lvl.defs["bird"].gravity);
        assert!(!lvl.defs["bird"].tile_collide);

        // Bird 1 (id 1): linear horizontal span of 4 tiles = 4 * 16 * 256 sub-pixels.
        assert_eq!(lvl.path_len(1), 4 * TILE);
        assert_eq!(lvl.path_mode(1), PathMode::PingPong.as_i32());
        assert_eq!(lvl.path_speed(1), 160);
        assert_eq!(lvl.path_pause(1), 12);
        let p_start = lvl.path_sample(1, 0).unwrap();
        let p_mid = lvl.path_sample(1, 2 * TILE).unwrap();
        let p_end = lvl.path_sample(1, 4 * TILE).unwrap();
        assert_eq!(p_mid.0, (p_start.0 + p_end.0) / 2);
        assert_eq!(p_mid.1, p_start.1);

        // Bird 2 (id 2): smooth open Catmull-Rom curve starts/ends exactly at control points.
        let b2 = lvl.spawns[1].path.as_ref().unwrap();
        assert!(b2.points_sub.len() > 3);
        assert_eq!(b2.phase_sub, 16 * SUB);
        assert_eq!(b2.sample(0), *b2.points_sub.first().unwrap());
        assert_eq!(b2.sample(b2.total_len()), *b2.points_sub.last().unwrap());

        // Bird 3 (id 3): smooth closed loop wraps cleanly back to start.
        let b3_len = lvl.path_len(3);
        assert!(b3_len > 0);
        assert_eq!(lvl.path_mode(3), PathMode::Loop.as_i32());
        assert_eq!(lvl.path_sample(3, 0), lvl.path_sample(3, b3_len));

        // Validation errors.
        assert!(
            Level::parse(
                "(id: \"e\", name: \"E\", entities: [(kind: \"bird\", path: Some((points: [])))], rows: [\"PG\", \"##\"])",
                defs,
            )
            .is_err()
        );
        assert!(
            Level::parse(
                "(id: \"e\", name: \"E\", entities: [(kind: \"bird\", path: Some((points: [(0, 0), (1, 0)], speed: Some(0))))], rows: [\"PG\", \"##\"])",
                defs,
            )
            .is_err()
        );
        assert!(
            Level::parse(
                "(id: \"e\", name: \"E\", entities: [(kind: \"bird\")], rows: [\"PG\", \"##\"])",
                defs,
            )
            .is_err()
        );
        assert!(
            Level::parse(
                "(id: \"e\", name: \"E\", entities: [(kind: \"unknown\", x: Some(0), y: Some(0))], rows: [\"PG\", \"##\"])",
                defs,
            )
            .is_err()
        );
    }

    #[test]
    fn parses_level_theme_with_meadow_default() {
        let default_lvl =
            Level::parse("(id: \"m\", name: \"M\", rows: [\"PG\", \"##\"])", DEFS).unwrap();
        assert_eq!(default_lvl.theme, WorldTheme::Meadow);

        let twilight_lvl = Level::parse(
            "(id: \"t\", name: \"T\", theme: Twilight, rows: [\"PG\", \"##\"])",
            DEFS,
        )
        .unwrap();
        assert_eq!(twilight_lvl.theme, WorldTheme::Twilight);
    }

    #[test]
    fn rejects_grid_slope_characters_and_uses_slope_runs() {
        assert!(
            Level::parse("(id: \"t\", name: \"T\", rows: [\"P/.G\", \"####\"])", DEFS).is_err()
        );
        assert!(
            Level::parse(
                "(id: \"t\", name: \"T\", rows: [\"P\\\\.G\", \"####\"])",
                DEFS
            )
            .is_err()
        );
        let lvl = Level::parse(
            "(id: \"t\", name: \"T\", slopes: [(x: 1, y: 1, rise: 1, dir: 1), (x: 2, y: 1, rise: 1, dir: -1)], rows: [\"P..G\", \"####\"])",
            DEFS,
        )
        .unwrap();
        assert_eq!(lvl.tile(1, 1), Tile::Slope(SlopeKind::SteepUp));
        assert_eq!(lvl.tile(2, 1), Tile::Slope(SlopeKind::SteepDown));
    }
}
