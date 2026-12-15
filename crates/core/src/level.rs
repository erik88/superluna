use crate::TILE;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use superluna_script_api::{SUB, TILE_PX, WorldQuery};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tile {
    Empty,
    Solid,
    /// Can be jumped up through and stood on.
    Platform,
    /// Touching it completes the level.
    Goal,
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

/// A layered rectangular semi-solid ledge drawn behind terrain and entities.
/// Its top row acts as a one-way landing surface for both the player and entities.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemiSolid {
    /// Top-left tile column.
    pub x: i32,
    /// Top-left tile row.
    pub y: i32,
    /// Width in tiles (must be >= 1).
    pub w: i32,
    /// Height in tiles (must be >= 1).
    pub h: i32,
    /// Visual style name (e.g. `"meadow"`, `"moss"`, `"timber"`).
    #[serde(default = "default_semisolid_style")]
    pub style: String,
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

/// The on-disk level format: an ASCII grid plus a legend for entities, optional layered
/// semi-solid rectangles, and optional explicit coin spawns.
///
/// Grid characters: `.` empty, `#` solid, `=` platform, `G` goal, `P` player start,
/// `o` coin, `O` big moon coin (unless overridden in `legend`). Any other character must
/// appear in `legend`, which maps it to an entity kind.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LevelFile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub music: Option<String>,
    #[serde(default)]
    pub legend: BTreeMap<char, String>,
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
    /// Layered semi-solid rectangles in back-to-front draw order.
    pub semisolids: Vec<SemiSolid>,
    /// Precomputed `width * height` mask of tiles that form the top landing row of a semi-solid.
    semisolid_tops: Vec<bool>,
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
                    'G' => Tile::Goal,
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
        let mut semisolid_tops = vec![false; (width * height) as usize];
        for (idx, ss) in file.semisolids.iter().enumerate() {
            if ss.w <= 0 || ss.h <= 0 {
                return Err(ParseError(format!(
                    "{}: semisolid #{idx} has non-positive size ({}x{})",
                    file.id, ss.w, ss.h
                )));
            }
            if ss.y >= 0 && ss.y < height {
                let c_start = ss.x.max(0);
                let c_end = (ss.x + ss.w).min(width);
                for c in c_start..c_end {
                    semisolid_tops[(ss.y * width + c) as usize] = true;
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
            semisolid_tops,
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

    /// Whether tile `(col, row)` is the standable top surface of any semi-solid rectangle.
    pub fn has_semisolid_top(&self, col: i32, row: i32) -> bool {
        if col < 0 || col >= self.width || row < 0 || row >= self.height {
            return false;
        }
        self.semisolid_tops[(row * self.width + col) as usize]
    }

    /// Whether tile `(col, row)` is a one-way landing surface (thin platform or semi-solid top).
    pub fn is_one_way(&self, col: i32, row: i32) -> bool {
        self.tile(col, row) == Tile::Platform || self.has_semisolid_top(col, row)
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
}

impl WorldQuery for Level {
    fn solid_at(&self, px: i32, py: i32) -> bool {
        self.tile(px.div_euclid(TILE_PX), py.div_euclid(TILE_PX)) == Tile::Solid
    }

    fn floor_at(&self, px: i32, py: i32) -> bool {
        let (col, row) = (px.div_euclid(TILE_PX), py.div_euclid(TILE_PX));
        matches!(self.tile(col, row), Tile::Solid | Tile::Platform)
            || self.has_semisolid_top(col, row)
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
