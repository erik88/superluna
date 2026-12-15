use crate::TILE;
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

/// The on-disk level format: an ASCII grid plus a legend for entities, optional solid slope runs,
/// optional layered semi-solid hills, and optional explicit coin spawns.
///
/// Grid characters: `.` empty, `#` solid, `=` platform, `/` 45° up-right slope, `\` 45° down-right
/// slope, `G` goal, `P` player start, `o` coin, `O` big moon coin (unless overridden in `legend`).
/// Any other character must appear in `legend`, which maps it to an entity kind.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LevelFile {
    pub id: String,
    pub name: String,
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
    /// Entity kind and tile position, in grid reading order.
    pub spawns: Vec<(String, i32, i32)>,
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
                    '/' => Tile::Slope(SlopeKind::SteepUp),
                    '\\' => Tile::Slope(SlopeKind::SteepDown),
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
                            spawns.push((kind.clone(), col, row));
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
        let player_start =
            player_start.ok_or_else(|| ParseError(format!("{}: no player start 'P'", file.id)))?;
        Ok(Level {
            id: file.id,
            name: file.name,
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
        if matches!(
            self.tile(col, row),
            Tile::Solid | Tile::Platform | Tile::Slope(_)
        ) || self.semisolid_flag(col, row) != 0
        {
            return true;
        }
        // When walking downhill on a slope, a foot-ahead probe sits slightly above the next slope
        // tile (1 row down); treat a continuing slope directly below as continuous floor, while
        // keeping flat ledge drops false.
        self.has_any_slope(col, row + 1)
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
        assert_eq!(lvl.spawns, vec![("walker".to_string(), 2, 1)]);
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
        assert_eq!(overridden.spawns, vec![("walker".to_string(), 2, 0)]);

        // Invalid semi-solid size is rejected.
        assert!(
            Level::parse(
                "(id: \"t\", name: \"T\", semisolids: [(x: 0, y: 0, w: 0, h: 2)], rows: [\"PG\", \"##\"])",
                DEFS,
            )
            .is_err()
        );
    }
}
