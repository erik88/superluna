//! Deterministic world map (overworld) model, progression tracking, and traversal state machine.
//!
//! No IO, no floating point in simulation state: positions use integer sub-pixels ([`SUB`] per
//! pixel) so desktop, web, and headless tests behave identically.

use crate::{EXIT_NORMAL, Level, ParseError, SCREEN_H, SCREEN_W, SUB, TILE_PX};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Visual theme for a world map (controls palette and ambient styling in the frontend).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorldTheme {
    #[default]
    Meadow,
    Twilight,
}

/// Terrain tile in an overworld tilemap (`rows` in `content/worlds/*.ron`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverworldTile {
    /// `.` — open meadow / twilight grass.
    Grass,
    /// `,` — grass dotted with wildflowers / clover.
    Flowers,
    /// `T` — dense forest cluster.
    Forest,
    /// `t` — single tree / bush accent.
    Tree,
    /// `^` — rolling hill / bluff.
    Hill,
    /// `~` — animated water (river, pond, lake).
    Water,
    /// `=` — wooden bridge spanning water.
    Bridge,
    /// `r` — rocky ridge / cliff.
    Ridge,
    /// `s` — stone path / shrine plaza tile.
    Stone,
    /// `m` — ancient moonlit standing stone / ruin.
    Ruins,
    /// `H` — cozy camp / cottage landmark.
    Camp,
}

impl OverworldTile {
    pub fn from_char(c: char) -> Option<Self> {
        match c {
            '.' | ' ' => Some(Self::Grass),
            ',' => Some(Self::Flowers),
            'T' => Some(Self::Forest),
            't' => Some(Self::Tree),
            '^' => Some(Self::Hill),
            '~' => Some(Self::Water),
            '=' => Some(Self::Bridge),
            'r' => Some(Self::Ridge),
            's' => Some(Self::Stone),
            'm' => Some(Self::Ruins),
            'H' => Some(Self::Camp),
            _ => None,
        }
    }
}

/// Cardinal input direction on the world map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MapDir {
    Up,
    Down,
    Left,
    Right,
}

impl MapDir {
    pub fn infer(dx: i32, dy: i32) -> Self {
        if dx.abs() >= dy.abs() {
            if dx >= 0 { Self::Right } else { Self::Left }
        } else if dy >= 0 {
            Self::Down
        } else {
            Self::Up
        }
    }
}

/// What a node on the world map represents.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    /// Scenic camp or junction landmark (cannot be entered as a level).
    Marker,
    /// A playable level.
    Level {
        level_id: String,
        /// Telegraphs on the map that this level contains a secret exit.
        #[serde(default)]
        has_secret_exit: bool,
    },
    /// A shrine/portal that warps the player to another world map and node.
    Warp {
        target_world: String,
        target_node: String,
        #[serde(default)]
        label: Option<String>,
    },
}

/// A stoppable location on a world map.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapNode {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    /// Tile column (`0..width`).
    pub x: i32,
    /// Tile row (`0..height`).
    pub y: i32,
    pub kind: NodeKind,
}

impl MapNode {
    /// Pixel center of this node on the world map.
    pub fn center_px(&self) -> (i32, i32) {
        (
            self.x * TILE_PX + TILE_PX / 2,
            self.y * TILE_PX + TILE_PX / 2,
        )
    }

    /// Sub-pixel center of this node on the world map.
    pub fn center_sub(&self) -> (i32, i32) {
        let (px, py) = self.center_px();
        (px * SUB, py * SUB)
    }
}

fn default_normal_exit() -> String {
    EXIT_NORMAL.to_string()
}

fn default_unlock() -> UnlockCondition {
    UnlockCondition::Always
}

/// Condition required for a world map path to become traversable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnlockCondition {
    /// Open from the beginning.
    Always,
    /// Opens once `level` has been cleared via `exit` (e.g. `"normal"` or `"secret"`).
    /// Hidden on the map until cleared, then animates open.
    ClearedExit {
        level: String,
        #[serde(default = "default_normal_exit")]
        exit: String,
    },
    /// Opens once the player has banked at least `count` total Moon Coins.
    /// Always visible as a Moon Coin Gate showing the required count.
    MoonCoins(u32),
}

impl UnlockCondition {
    pub fn is_satisfied(&self, progress: &WorldProgress) -> bool {
        if progress.unlock_all {
            return true;
        }
        match self {
            UnlockCondition::Always => true,
            UnlockCondition::ClearedExit { level, exit } => progress.has_cleared_exit(level, exit),
            UnlockCondition::MoonCoins(required) => progress.total_moon_coins() >= *required,
        }
    }

    /// Whether a locked path with this condition should still be drawn as a visible gate.
    pub fn is_visible_when_locked(&self) -> bool {
        matches!(self, UnlockCondition::MoonCoins(_))
    }
}

/// Visual rendering style for a world map path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PathStyle {
    #[default]
    Dirt,
    Secret,
    MoonBridge,
}

/// A bidirectional winding path connecting two nodes on a world map.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapEdge {
    pub id: String,
    pub from: String,
    pub to: String,
    /// Intermediate bend points in tile coordinates `(col, row)`.
    #[serde(default)]
    pub waypoints: Vec<(i32, i32)>,
    /// Optional explicit direction pressed at `from` to enter this edge.
    #[serde(default)]
    pub from_dir: Option<MapDir>,
    /// Optional explicit direction pressed at `to` to enter this edge.
    #[serde(default)]
    pub to_dir: Option<MapDir>,
    #[serde(default = "default_unlock")]
    pub unlock: UnlockCondition,
    #[serde(default)]
    pub style: PathStyle,
}

/// RON file representation for `content/worlds/<id>.ron`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldFile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub theme: WorldTheme,
    #[serde(default)]
    pub music: Option<String>,
    pub start_node: String,
    pub nodes: Vec<MapNode>,
    #[serde(default)]
    pub edges: Vec<MapEdge>,
    pub rows: Vec<String>,
}

/// Parsed, immutable world map definition.
#[derive(Clone, Debug)]
pub struct WorldMap {
    pub id: String,
    pub name: String,
    pub theme: WorldTheme,
    pub music: Option<String>,
    pub start_node: String,
    pub width: i32,
    pub height: i32,
    tiles: Vec<OverworldTile>,
    pub nodes: Vec<MapNode>,
    pub edges: Vec<MapEdge>,
    node_index: BTreeMap<String, usize>,
}

impl WorldMap {
    pub fn parse(world_ron: &str) -> Result<Self, ParseError> {
        let file: WorldFile =
            ron::from_str(world_ron).map_err(|e| ParseError(format!("world: {e}")))?;
        Self::from_file(file)
    }

    pub fn from_file(file: WorldFile) -> Result<Self, ParseError> {
        let height = file.rows.len() as i32;
        let width = file
            .rows
            .iter()
            .map(|r| r.chars().count())
            .max()
            .unwrap_or(0) as i32;
        if width == 0 || height == 0 {
            return Err(ParseError(format!("{}: empty world tilemap", file.id)));
        }

        let mut tiles = vec![OverworldTile::Grass; (width * height) as usize];
        for (row, line) in file.rows.iter().enumerate() {
            for (col, ch) in line.chars().enumerate() {
                let tile = OverworldTile::from_char(ch).ok_or_else(|| {
                    ParseError(format!(
                        "{}: unknown overworld tile '{ch}' at column {col}, row {row}",
                        file.id
                    ))
                })?;
                tiles[row * width as usize + col] = tile;
            }
        }

        let mut node_index = BTreeMap::new();
        for (idx, node) in file.nodes.iter().enumerate() {
            if node.x < 0 || node.x >= width || node.y < 0 || node.y >= height {
                return Err(ParseError(format!(
                    "{}: node '{}' out of bounds ({}, {}) in {}x{}",
                    file.id, node.id, node.x, node.y, width, height
                )));
            }
            if node_index.insert(node.id.clone(), idx).is_some() {
                return Err(ParseError(format!(
                    "{}: duplicate node id '{}'",
                    file.id, node.id
                )));
            }
        }

        if !node_index.contains_key(&file.start_node) {
            return Err(ParseError(format!(
                "{}: start_node '{}' not found in nodes",
                file.id, file.start_node
            )));
        }

        let mut edge_ids = BTreeSet::new();
        for edge in &file.edges {
            if !edge_ids.insert(edge.id.clone()) {
                return Err(ParseError(format!(
                    "{}: duplicate edge id '{}'",
                    file.id, edge.id
                )));
            }
            if !node_index.contains_key(&edge.from) {
                return Err(ParseError(format!(
                    "{}: edge '{}' references unknown 'from' node '{}'",
                    file.id, edge.id, edge.from
                )));
            }
            if !node_index.contains_key(&edge.to) {
                return Err(ParseError(format!(
                    "{}: edge '{}' references unknown 'to' node '{}'",
                    file.id, edge.id, edge.to
                )));
            }
            if edge.from == edge.to {
                return Err(ParseError(format!(
                    "{}: edge '{}' connects node '{}' to itself",
                    file.id, edge.id, edge.from
                )));
            }
            for &(wx, wy) in &edge.waypoints {
                if wx < 0 || wx >= width || wy < 0 || wy >= height {
                    return Err(ParseError(format!(
                        "{}: edge '{}' waypoint ({wx}, {wy}) out of bounds",
                        file.id, edge.id
                    )));
                }
            }
        }

        Ok(Self {
            id: file.id,
            name: file.name,
            theme: file.theme,
            music: file.music,
            start_node: file.start_node,
            width,
            height,
            tiles,
            nodes: file.nodes,
            edges: file.edges,
            node_index,
        })
    }

    pub fn tile(&self, col: i32, row: i32) -> OverworldTile {
        if col < 0 || col >= self.width || row < 0 || row >= self.height {
            return OverworldTile::Water;
        }
        self.tiles[(row * self.width + col) as usize]
    }

    pub fn width_px(&self) -> i32 {
        self.width * TILE_PX
    }

    pub fn height_px(&self) -> i32 {
        self.height * TILE_PX
    }

    pub fn node(&self, id: &str) -> Option<&MapNode> {
        self.node_index.get(id).map(|&i| &self.nodes[i])
    }

    pub fn node_idx(&self, id: &str) -> Option<usize> {
        self.node_index.get(id).copied()
    }

    /// Full polyline in pixel centers from `edge.from` through `waypoints` to `edge.to`.
    pub fn edge_points_px(&self, edge: &MapEdge) -> Vec<(i32, i32)> {
        let from = self.node(&edge.from).expect("validated edge.from");
        let to = self.node(&edge.to).expect("validated edge.to");
        let mut pts = Vec::with_capacity(edge.waypoints.len() + 2);
        pts.push(from.center_px());
        for &(wx, wy) in &edge.waypoints {
            pts.push((wx * TILE_PX + TILE_PX / 2, wy * TILE_PX + TILE_PX / 2));
        }
        pts.push(to.center_px());
        pts
    }

    /// Midpoint pixel position along an edge's polyline (used for placing Moon Coin gate emblems).
    pub fn edge_midpoint_px(&self, edge: &MapEdge) -> (i32, i32) {
        let pts = self.edge_points_px(edge);
        let total = polyline_length_sub(&pts);
        sample_polyline_sub(&pts, total / 2)
            .map(|(x, y)| (x.div_euclid(SUB), y.div_euclid(SUB)))
            .unwrap_or(pts[0])
    }

    /// Cardinal direction required to step onto `edge` starting from `node_id`.
    pub fn edge_direction_from(&self, edge: &MapEdge, node_id: &str) -> Option<MapDir> {
        let pts = self.edge_points_px(edge);
        if edge.from == node_id {
            if let Some(d) = edge.from_dir {
                return Some(d);
            }
            let (x0, y0) = pts[0];
            let (x1, y1) = pts[1];
            Some(MapDir::infer(x1 - x0, y1 - y0))
        } else if edge.to == node_id {
            if let Some(d) = edge.to_dir {
                return Some(d);
            }
            let n = pts.len();
            let (x0, y0) = pts[n - 1];
            let (x1, y1) = pts[n - 2];
            Some(MapDir::infer(x1 - x0, y1 - y0))
        } else {
            None
        }
    }

    /// Destination node id when traversing `edge` starting at `node_id`.
    pub fn edge_other_end<'a>(&self, edge: &'a MapEdge, node_id: &str) -> Option<&'a str> {
        if edge.from == node_id {
            Some(&edge.to)
        } else if edge.to == node_id {
            Some(&edge.from)
        } else {
            None
        }
    }
}

/// Validate cross-references across all loaded worlds and levels.
pub fn validate_worlds(
    worlds: &BTreeMap<String, Arc<WorldMap>>,
    levels: &BTreeMap<String, Arc<Level>>,
) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    for (world_id, world) in worlds {
        if world.id != *world_id {
            errors.push(format!(
                "world key '{world_id}' does not match world.id '{}'",
                world.id
            ));
        }
        for node in &world.nodes {
            match &node.kind {
                NodeKind::Marker => {}
                NodeKind::Level { level_id, .. } => {
                    if !levels.contains_key(level_id) {
                        errors.push(format!(
                            "world '{}': node '{}' references missing level '{level_id}'",
                            world.id, node.id
                        ));
                    }
                }
                NodeKind::Warp {
                    target_world,
                    target_node,
                    ..
                } => match worlds.get(target_world) {
                    None => errors.push(format!(
                        "world '{}': warp node '{}' references missing world '{target_world}'",
                        world.id, node.id
                    )),
                    Some(tw) => {
                        if tw.node(target_node).is_none() {
                            errors.push(format!(
                                "world '{}': warp node '{}' references missing node '{target_node}' in world '{target_world}'",
                                world.id, node.id
                            ));
                        }
                    }
                },
            }
        }
        // Check edge unlock references and directional uniqueness per node.
        let mut dir_map: BTreeMap<(&str, MapDir), &str> = BTreeMap::new();
        for edge in &world.edges {
            if let UnlockCondition::ClearedExit { level, .. } = &edge.unlock
                && !levels.contains_key(level)
            {
                errors.push(format!(
                    "world '{}': edge '{}' unlock references missing level '{level}'",
                    world.id, edge.id
                ));
            }
            for endpoint in [edge.from.as_str(), edge.to.as_str()] {
                if let Some(dir) = world.edge_direction_from(edge, endpoint)
                    && let Some(prev) = dir_map.insert((endpoint, dir), edge.id.as_str())
                {
                    errors.push(format!(
                        "world '{}': node '{endpoint}' has two edges ('{prev}' and '{}') mapped to direction {dir:?}",
                        world.id, edge.id
                    ));
                }
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Per-level persistent/session progress.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelProgress {
    /// Cleared exit names (e.g. `"normal"`, `"secret"`).
    #[serde(default)]
    pub cleared_exits: BTreeSet<String>,
    /// Individual Moon Coin slots collected (length matches level's Moon Coin count).
    #[serde(default)]
    pub moon_coins: Vec<bool>,
}

/// World-wide session/save progression (serializable for future save-file / localStorage support).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldProgress {
    pub current_world: String,
    pub current_node: String,
    #[serde(default)]
    pub levels: BTreeMap<String, LevelProgress>,
    /// `(world_id, edge_id)` pairs that have already finished their unlock reveal animation.
    #[serde(default)]
    pub revealed_edges: BTreeSet<(String, String)>,
    /// Dev override: treat every path as unlocked and revealed.
    #[serde(default)]
    pub unlock_all: bool,
}

impl WorldProgress {
    pub fn new(start_world: impl Into<String>, start_node: impl Into<String>) -> Self {
        Self {
            current_world: start_world.into(),
            current_node: start_node.into(),
            levels: BTreeMap::new(),
            revealed_edges: BTreeSet::new(),
            unlock_all: false,
        }
    }

    /// Mark all `Always` edges across `worlds` as already revealed so they don't animate on boot.
    pub fn seed_initial_reveals(&mut self, worlds: &BTreeMap<String, Arc<WorldMap>>) {
        for world in worlds.values() {
            for edge in &world.edges {
                if self.unlock_all || matches!(edge.unlock, UnlockCondition::Always) {
                    self.revealed_edges
                        .insert((world.id.clone(), edge.id.clone()));
                }
            }
        }
    }

    pub fn has_cleared_exit(&self, level_id: &str, exit: &str) -> bool {
        self.levels
            .get(level_id)
            .is_some_and(|lp| lp.cleared_exits.contains(exit))
    }

    pub fn is_level_cleared(&self, level_id: &str) -> bool {
        self.levels
            .get(level_id)
            .is_some_and(|lp| !lp.cleared_exits.is_empty())
    }

    pub fn level_moon_coins(&self, level_id: &str, expected_slots: usize) -> Vec<bool> {
        let mut slots = vec![false; expected_slots];
        if let Some(lp) = self.levels.get(level_id) {
            for (dst, &src) in slots.iter_mut().zip(lp.moon_coins.iter()) {
                *dst = src;
            }
        }
        slots
    }

    pub fn total_moon_coins(&self) -> u32 {
        self.levels
            .values()
            .flat_map(|lp| lp.moon_coins.iter())
            .filter(|&&collected| collected)
            .count() as u32
    }

    /// Record clearing `level_id` via `exit` and bank any newly collected Moon Coin slots.
    /// Returns `(is_new_exit, newly_banked_moon_coins)`.
    pub fn record_level_clear(
        &mut self,
        level_id: &str,
        exit: &str,
        collected_slots: &[bool],
    ) -> (bool, u32) {
        let entry = self.levels.entry(level_id.to_string()).or_default();
        let is_new_exit = entry.cleared_exits.insert(exit.to_string());
        if entry.moon_coins.len() < collected_slots.len() {
            entry.moon_coins.resize(collected_slots.len(), false);
        }
        let mut newly_banked = 0;
        for (dst, &got) in entry.moon_coins.iter_mut().zip(collected_slots.iter()) {
            if got && !*dst {
                *dst = true;
                newly_banked += 1;
            }
        }
        (is_new_exit, newly_banked)
    }

    pub fn is_edge_revealed(&self, world_id: &str, edge_id: &str) -> bool {
        self.unlock_all
            || self
                .revealed_edges
                .contains(&(world_id.to_string(), edge_id.to_string()))
    }
}

/// Active walking movement along an edge polyline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapWalk {
    pub edge_id: String,
    pub target_node: String,
    pub points_px: Vec<(i32, i32)>,
    pub dist_sub: i32,
    pub total_sub: i32,
}

/// Active path-unlock reveal animation on the world map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathReveal {
    pub edge_id: String,
    pub points_px: Vec<(i32, i32)>,
    pub dist_sub: i32,
    pub total_sub: i32,
    pub pause_frames: u8,
}

/// Events emitted by [`OverworldState::step`] for frontend SFX, transitions, and UI feedback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverworldEvent {
    StartedWalk,
    ArrivedNode(String),
    GateLocked {
        edge_id: String,
        required: u32,
        have: u32,
    },
    RevealStarted(String),
    RevealFinished(String),
    EnterLevel(String),
    Warp {
        target_world: String,
        target_node: String,
    },
}

/// Walking speed on the world map in sub-pixels per 60 Hz frame (`1.5 px/frame`).
pub const MAP_WALK_SPEED_SUB: i32 = 384;
/// Path-reveal draw speed in sub-pixels per 60 Hz frame (`1.25 px/frame`).
pub const MAP_REVEAL_SPEED_SUB: i32 = 320;
/// Confirm input buffer window on the world map in 60 Hz ticks (~0.25 s).
pub const MAP_CONFIRM_BUFFER_TICKS: u8 = 15;
/// Smooth camera catch-up step in sub-pixels per frame (`2.0 px/frame`).
const MAP_CAM_SPEED_SUB: i32 = 512;

/// Deterministic runtime state for navigating a [`WorldMap`] at 60 Hz.
#[derive(Clone, Debug)]
pub struct OverworldState {
    pub world_id: String,
    pub current_node: String,
    /// Mini fox position on the map in sub-pixels (center of tile).
    pub pos_x: i32,
    pub pos_y: i32,
    /// Horizontal facing (`-1` left, `1` right).
    pub facing: i32,
    /// Camera top-left in sub-pixels.
    pub cam_x: i32,
    pub cam_y: i32,
    pub frame: u64,
    pub walking: Option<MapWalk>,
    pub revealing: Option<PathReveal>,
    pub pending_reveals: Vec<String>,
    /// Remaining frames to highlight a bumped Moon Coin gate.
    pub gate_bump_timer: u8,
    pub gate_bump_edge: Option<String>,
    /// Remaining 60 Hz ticks of a buffered confirm press (triggers on arrival at a level/warp).
    pub confirm_buffer: u8,
}

impl OverworldState {
    pub fn new(world: &WorldMap, node_id: &str) -> Self {
        let start = world
            .node(node_id)
            .or_else(|| world.node(&world.start_node))
            .expect("world has valid start_node");
        let (pos_x, pos_y) = start.center_sub();
        let (cam_x, cam_y) = clamp_camera(world, pos_x, pos_y);
        Self {
            world_id: world.id.clone(),
            current_node: start.id.clone(),
            pos_x,
            pos_y,
            facing: 1,
            cam_x,
            cam_y,
            frame: 0,
            walking: None,
            revealing: None,
            pending_reveals: Vec::new(),
            gate_bump_timer: 0,
            gate_bump_edge: None,
            confirm_buffer: 0,
        }
    }

    pub fn is_busy(&self) -> bool {
        self.walking.is_some() || self.revealing.is_some() || !self.pending_reveals.is_empty()
    }

    /// Clear any buffered confirm press (e.g. when returning to the map or switching modes).
    pub fn clear_confirm_buffer(&mut self) {
        self.confirm_buffer = 0;
    }

    fn try_confirm_current_node(
        &mut self,
        world: &WorldMap,
        events: &mut Vec<OverworldEvent>,
    ) -> bool {
        if self.confirm_buffer == 0 {
            return false;
        }
        let Some(node) = world.node(&self.current_node) else {
            self.confirm_buffer = 0;
            return false;
        };
        match &node.kind {
            NodeKind::Level { level_id, .. } => {
                self.confirm_buffer = 0;
                events.push(OverworldEvent::EnterLevel(level_id.clone()));
                true
            }
            NodeKind::Warp {
                target_world,
                target_node,
                ..
            } => {
                self.confirm_buffer = 0;
                events.push(OverworldEvent::Warp {
                    target_world: target_world.clone(),
                    target_node: target_node.clone(),
                });
                true
            }
            NodeKind::Marker => false,
        }
    }

    /// Queue unlock reveal animations for any edges in `world` whose condition is now satisfied
    /// in `progress` but has not yet been revealed.
    pub fn queue_new_reveals(&mut self, world: &WorldMap, progress: &mut WorldProgress) {
        if progress.unlock_all {
            for edge in &world.edges {
                progress
                    .revealed_edges
                    .insert((world.id.clone(), edge.id.clone()));
            }
            return;
        }
        for edge in &world.edges {
            if edge.unlock.is_satisfied(progress)
                && !progress.is_edge_revealed(&world.id, &edge.id)
                && !self.pending_reveals.contains(&edge.id)
                && self.revealing.as_ref().is_none_or(|r| r.edge_id != edge.id)
            {
                if matches!(edge.unlock, UnlockCondition::Always) {
                    progress
                        .revealed_edges
                        .insert((world.id.clone(), edge.id.clone()));
                } else {
                    self.pending_reveals.push(edge.id.clone());
                }
            }
        }
    }

    /// Advance the overworld simulation by one 60 Hz frame.
    pub fn step(
        &mut self,
        world: &WorldMap,
        progress: &mut WorldProgress,
        dir_input: Option<MapDir>,
        confirm_pressed: bool,
    ) -> Vec<OverworldEvent> {
        self.frame += 1;
        let mut events = Vec::new();
        if self.gate_bump_timer > 0 {
            self.gate_bump_timer -= 1;
            if self.gate_bump_timer == 0 {
                self.gate_bump_edge = None;
            }
        }

        // 1. Path reveal animation takes priority so the player watches new roads open.
        //    Ignore and clear confirm inputs during path reveals so the player does not
        //    accidentally enter a level before seeing the newly revealed path.
        if let Some(rev) = &mut self.revealing {
            self.confirm_buffer = 0;
            if rev.pause_frames > 0 {
                rev.pause_frames -= 1;
            } else {
                rev.dist_sub = (rev.dist_sub + MAP_REVEAL_SPEED_SUB).min(rev.total_sub);
                if rev.dist_sub >= rev.total_sub {
                    let edge_id = rev.edge_id.clone();
                    progress
                        .revealed_edges
                        .insert((world.id.clone(), edge_id.clone()));
                    self.revealing = None;
                    events.push(OverworldEvent::RevealFinished(edge_id));
                }
            }
            self.step_camera(world);
            return events;
        }
        if !self.pending_reveals.is_empty() {
            self.confirm_buffer = 0;
            let next_id = self.pending_reveals.remove(0);
            if let Some(edge) = world.edges.iter().find(|e| e.id == next_id) {
                let mut pts = world.edge_points_px(edge);
                // Draw outward from the node the player is standing on if possible.
                if edge.to == self.current_node {
                    pts.reverse();
                }
                let total_sub = polyline_length_sub(&pts).max(SUB);
                self.revealing = Some(PathReveal {
                    edge_id: next_id.clone(),
                    points_px: pts,
                    dist_sub: 0,
                    total_sub,
                    pause_frames: 14,
                });
                events.push(OverworldEvent::RevealStarted(next_id));
                self.step_camera(world);
                return events;
            }
        }

        // Buffer confirm presses (+1 because non-consuming ticks also count down by 1,
        // leaving `MAP_CONFIRM_BUFFER_TICKS` future ticks).
        if confirm_pressed {
            self.confirm_buffer = MAP_CONFIRM_BUFFER_TICKS.saturating_add(1);
        }

        // 2. Continue active walk along an edge polyline.
        if let Some(walk) = &mut self.walking {
            let prev_x = self.pos_x;
            walk.dist_sub = (walk.dist_sub + MAP_WALK_SPEED_SUB).min(walk.total_sub);
            if let Some((nx, ny)) = sample_polyline_sub(&walk.points_px, walk.dist_sub) {
                self.pos_x = nx;
                self.pos_y = ny;
                if nx > prev_x + 4 {
                    self.facing = 1;
                } else if nx < prev_x - 4 {
                    self.facing = -1;
                }
            }
            if walk.dist_sub >= walk.total_sub {
                let arrived = walk.target_node.clone();
                if let Some(node) = world.node(&arrived) {
                    let (nx, ny) = node.center_sub();
                    self.pos_x = nx;
                    self.pos_y = ny;
                }
                self.current_node = arrived.clone();
                progress.current_world = world.id.clone();
                progress.current_node = arrived.clone();
                self.walking = None;
                events.push(OverworldEvent::ArrivedNode(arrived));
                if !self.try_confirm_current_node(world, &mut events) {
                    // Arrived on a non-enterable Marker: clear any buffered confirm so it
                    // cannot carry over into a subsequent walk.
                    self.confirm_buffer = 0;
                }
            } else {
                self.confirm_buffer = self.confirm_buffer.saturating_sub(1);
            }
            self.step_camera(world);
            return events;
        }

        // 3. Idle at current_node: handle confirm (enter level / warp) or directional walk.
        if self.try_confirm_current_node(world, &mut events) {
            self.step_camera(world);
            return events;
        }

        if let Some(dir) = dir_input {
            if dir == MapDir::Left {
                self.facing = -1;
            } else if dir == MapDir::Right {
                self.facing = 1;
            }
            for edge in &world.edges {
                if world.edge_direction_from(edge, &self.current_node) != Some(dir) {
                    continue;
                }
                let unlocked = edge.unlock.is_satisfied(progress)
                    && progress.is_edge_revealed(&world.id, &edge.id);
                if unlocked {
                    if let Some(target_node) = world.edge_other_end(edge, &self.current_node) {
                        let mut pts = world.edge_points_px(edge);
                        if edge.to == self.current_node {
                            pts.reverse();
                        }
                        let total_sub = polyline_length_sub(&pts).max(SUB);
                        self.walking = Some(MapWalk {
                            edge_id: edge.id.clone(),
                            target_node: target_node.to_string(),
                            points_px: pts,
                            dist_sub: 0,
                            total_sub,
                        });
                        // Clear any stale confirm from a Marker/junction before walking away.
                        self.confirm_buffer = 0;
                        events.push(OverworldEvent::StartedWalk);
                    }
                    break;
                } else if let UnlockCondition::MoonCoins(required) = edge.unlock {
                    self.gate_bump_timer = 26;
                    self.gate_bump_edge = Some(edge.id.clone());
                    events.push(OverworldEvent::GateLocked {
                        edge_id: edge.id.clone(),
                        required,
                        have: progress.total_moon_coins(),
                    });
                    break;
                }
            }
        }

        self.confirm_buffer = self.confirm_buffer.saturating_sub(1);
        self.step_camera(world);
        events
    }

    fn step_camera(&mut self, world: &WorldMap) {
        let (focus_x, focus_y) = if let Some(rev) = &self.revealing
            && let Some((rx, ry)) = sample_polyline_sub(&rev.points_px, rev.dist_sub)
        {
            (rx, ry)
        } else {
            (self.pos_x, self.pos_y)
        };
        let (tx, ty) = clamp_camera(world, focus_x, focus_y);
        self.cam_x = approach(self.cam_x, tx, MAP_CAM_SPEED_SUB);
        self.cam_y = approach(self.cam_y, ty, MAP_CAM_SPEED_SUB);
    }

    /// Fraction `(0..=1000)` of an edge currently revealed (for rendering).
    pub fn edge_reveal_permille(
        &self,
        world: &WorldMap,
        edge: &MapEdge,
        progress: &WorldProgress,
    ) -> u32 {
        if progress.is_edge_revealed(&world.id, &edge.id) {
            return 1000;
        }
        if let Some(rev) = &self.revealing
            && rev.edge_id == edge.id
        {
            return ((i64::from(rev.dist_sub) * 1000) / i64::from(rev.total_sub.max(1))) as u32;
        }
        0
    }
}

fn clamp_camera(world: &WorldMap, focus_x_sub: i32, focus_y_sub: i32) -> (i32, i32) {
    let max_x = ((world.width_px() - SCREEN_W) * SUB).max(0);
    let max_y = ((world.height_px() - SCREEN_H) * SUB).max(0);
    let tx = (focus_x_sub - SCREEN_W * SUB / 2).clamp(0, max_x);
    let ty = (focus_y_sub - SCREEN_H * SUB / 2).clamp(0, max_y);
    (tx, ty)
}

fn approach(v: i32, target: i32, step: i32) -> i32 {
    if v < target {
        (v + step).min(target)
    } else {
        (v - step).max(target)
    }
}

/// Deterministic integer Euclidean length of a pixel segment in sub-pixel units.
fn segment_len_sub(a: (i32, i32), b: (i32, i32)) -> i32 {
    let dx = i64::from(b.0 - a.0) * i64::from(SUB);
    let dy = i64::from(b.1 - a.1) * i64::from(SUB);
    isqrt_u64((dx * dx + dy * dy) as u64) as i32
}

fn isqrt_u64(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = 1u64 << ((64 - n.leading_zeros()).div_ceil(2));
    loop {
        let y = (x + n / x) / 2;
        if y >= x {
            return x;
        }
        x = y;
    }
}

/// Total polyline length in sub-pixels.
pub fn polyline_length_sub(points_px: &[(i32, i32)]) -> i32 {
    points_px
        .windows(2)
        .map(|w| segment_len_sub(w[0], w[1]))
        .sum()
}

/// Sample a pixel polyline at `dist_sub` sub-pixels along its length, returning `(x_sub, y_sub)`.
pub fn sample_polyline_sub(points_px: &[(i32, i32)], dist_sub: i32) -> Option<(i32, i32)> {
    let first = *points_px.first()?;
    if points_px.len() == 1 || dist_sub <= 0 {
        return Some((first.0 * SUB, first.1 * SUB));
    }
    let mut rem = dist_sub;
    for w in points_px.windows(2) {
        let len = segment_len_sub(w[0], w[1]);
        if len <= 0 {
            continue;
        }
        if rem <= len {
            let x0 = i64::from(w[0].0) * i64::from(SUB);
            let y0 = i64::from(w[0].1) * i64::from(SUB);
            let x1 = i64::from(w[1].0) * i64::from(SUB);
            let y1 = i64::from(w[1].1) * i64::from(SUB);
            let x = x0 + (x1 - x0) * i64::from(rem) / i64::from(len);
            let y = y0 + (y1 - y0) * i64::from(rem) / i64::from(len);
            return Some((x as i32, y as i32));
        }
        rem -= len;
    }
    let last = *points_px.last()?;
    Some((last.0 * SUB, last.1 * SUB))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_world_ron() -> &'static str {
        r#"
        (
            id: "test-world",
            name: "Test Meadow",
            theme: Meadow,
            music: Some("01-sunny-meadow.mp3"),
            start_node: "start",
            nodes: [
                (id: "start", name: Some("Camp"), x: 2, y: 4, kind: Marker),
                (id: "m1", name: Some("Meadow 1"), x: 6, y: 4, kind: Level(level_id: "m1", has_secret_exit: true)),
                (id: "m2", name: Some("Meadow 2"), x: 11, y: 4, kind: Level(level_id: "m2")),
                (id: "sec", name: Some("Secret Grove"), x: 6, y: 1, kind: Level(level_id: "sec")),
                (id: "gate", name: Some("Moon Challenge"), x: 11, y: 7, kind: Level(level_id: "gate")),
                (id: "warp", name: Some("Ridge Warp"), x: 14, y: 4, kind: Warp(target_world: "sub", target_node: "entry")),
            ],
            edges: [
                (id: "e0", from: "start", to: "m1", unlock: Always),
                (id: "e1", from: "m1", to: "m2", waypoints: [(8, 3), (10, 3)], unlock: ClearedExit(level: "m1", exit: "normal")),
                (id: "e_sec", from: "m1", to: "sec", unlock: ClearedExit(level: "m1", exit: "secret"), style: Secret),
                (id: "e_gate", from: "m2", to: "gate", unlock: MoonCoins(2), style: MoonBridge),
                (id: "e_warp", from: "m2", to: "warp", unlock: ClearedExit(level: "m2", exit: "normal")),
            ],
            rows: [
                "................",
                "................",
                "................",
                "................",
                "................",
                "................",
                "................",
                "................",
                "................",
            ],
        )
        "#
    }

    #[test]
    fn parses_walks_unlocks_and_gates_deterministically() {
        let world = Arc::new(WorldMap::parse(sample_world_ron()).expect("valid world"));
        let mut worlds = BTreeMap::new();
        worlds.insert(world.id.clone(), world.clone());

        let mut progress = WorldProgress::new(&world.id, &world.start_node);
        progress.seed_initial_reveals(&worlds);
        let mut state = OverworldState::new(&world, &world.start_node);

        // Walk right from start -> m1 along Always edge.
        let evs = state.step(&world, &mut progress, Some(MapDir::Right), false);
        assert_eq!(evs, vec![OverworldEvent::StartedWalk]);
        for _ in 0..120 {
            let e = state.step(&world, &mut progress, None, false);
            if e.contains(&OverworldEvent::ArrivedNode("m1".into())) {
                break;
            }
        }
        assert_eq!(state.current_node, "m1");

        // Going right toward m2 is blocked until m1 normal exit is cleared.
        let evs = state.step(&world, &mut progress, Some(MapDir::Right), false);
        assert!(evs.is_empty());
        assert!(state.walking.is_none());

        // Confirm on m1 triggers EnterLevel.
        let evs = state.step(&world, &mut progress, None, true);
        assert_eq!(evs, vec![OverworldEvent::EnterLevel("m1".into())]);

        // Clear m1 normal exit with 1 Moon Coin -> edge e1 queues reveal animation.
        let (is_new, banked) = progress.record_level_clear("m1", "normal", &[true, false, false]);
        assert!(is_new);
        assert_eq!(banked, 1);
        assert_eq!(progress.total_moon_coins(), 1);
        state.queue_new_reveals(&world, &mut progress);

        let mut revealed = false;
        for _ in 0..200 {
            let e = state.step(&world, &mut progress, None, false);
            if e.contains(&OverworldEvent::RevealFinished("e1".into())) {
                revealed = true;
                break;
            }
        }
        assert!(revealed, "e1 should finish reveal animation");

        // Now walking right follows winding waypoints to m2.
        let evs = state.step(&world, &mut progress, Some(MapDir::Right), false);
        assert_eq!(evs, vec![OverworldEvent::StartedWalk]);
        for _ in 0..200 {
            let e = state.step(&world, &mut progress, None, false);
            if e.contains(&OverworldEvent::ArrivedNode("m2".into())) {
                break;
            }
        }
        assert_eq!(state.current_node, "m2");

        // Going down into MoonCoins(2) gate with 1 coin emits GateLocked.
        let evs = state.step(&world, &mut progress, Some(MapDir::Down), false);
        assert_eq!(
            evs,
            vec![OverworldEvent::GateLocked {
                edge_id: "e_gate".into(),
                required: 2,
                have: 1
            }]
        );

        // Banking a second distinct Moon Coin unlocks the gate.
        let (is_new_again, banked2) =
            progress.record_level_clear("m1", "normal", &[true, true, false]);
        assert!(!is_new_again);
        assert_eq!(banked2, 1);
        assert_eq!(progress.total_moon_coins(), 2);
        state.queue_new_reveals(&world, &mut progress);
        for _ in 0..200 {
            state.step(&world, &mut progress, None, false);
            if !state.is_busy() {
                break;
            }
        }
        let evs = state.step(&world, &mut progress, Some(MapDir::Down), false);
        assert_eq!(evs, vec![OverworldEvent::StartedWalk]);
    }

    #[test]
    fn secret_exit_unlocks_only_secret_branch() {
        let world = Arc::new(WorldMap::parse(sample_world_ron()).expect("valid world"));
        let mut worlds = BTreeMap::new();
        worlds.insert(world.id.clone(), world.clone());
        let mut progress = WorldProgress::new(&world.id, "m1");
        progress.seed_initial_reveals(&worlds);
        let mut state = OverworldState::new(&world, "m1");

        progress.record_level_clear("m1", "secret", &[false, false, true]);
        state.queue_new_reveals(&world, &mut progress);
        assert_eq!(state.pending_reveals, vec!["e_sec".to_string()]);
        assert!(!progress.has_cleared_exit("m1", "normal"));
        assert!(progress.has_cleared_exit("m1", "secret"));
    }

    fn walk_duration_ticks(world: &WorldMap, start_node: &str, dir: MapDir) -> usize {
        let mut worlds = BTreeMap::new();
        worlds.insert(world.id.clone(), Arc::new(world.clone()));
        let mut progress = WorldProgress::new(&world.id, start_node);
        progress.unlock_all = true;
        progress.seed_initial_reveals(&worlds);
        let mut state = OverworldState::new(world, start_node);
        let evs = state.step(world, &mut progress, Some(dir), false);
        assert_eq!(evs, vec![OverworldEvent::StartedWalk]);
        for tick in 1..=300 {
            let evs = state.step(world, &mut progress, None, false);
            if evs
                .iter()
                .any(|e| matches!(e, OverworldEvent::ArrivedNode(_)))
            {
                return tick;
            }
        }
        panic!("walk from {start_node} ({dir:?}) did not arrive");
    }

    #[test]
    fn confirm_pressed_within_buffer_enters_level_or_warp_on_arrival() {
        let world = Arc::new(WorldMap::parse(sample_world_ron()).expect("valid world"));
        let mut worlds = BTreeMap::new();
        worlds.insert(world.id.clone(), world.clone());

        // 1. Level arrival: pressing confirm at exact buffer boundary (`MAP_CONFIRM_BUFFER_TICKS`
        //    ticks before arrival) and on the arrival tick both enter the level automatically.
        let total_ticks = walk_duration_ticks(&world, "start", MapDir::Right);
        assert!(
            total_ticks > usize::from(MAP_CONFIRM_BUFFER_TICKS) + 2,
            "test walk must be longer than buffer ({total_ticks} ticks)"
        );

        for lead in [0usize, 5, usize::from(MAP_CONFIRM_BUFFER_TICKS)] {
            let mut progress = WorldProgress::new(&world.id, "start");
            progress.seed_initial_reveals(&worlds);
            let mut state = OverworldState::new(&world, "start");
            assert_eq!(
                state.step(&world, &mut progress, Some(MapDir::Right), false),
                vec![OverworldEvent::StartedWalk]
            );

            let press_tick = total_ticks - lead;
            let mut arrival_events = Vec::new();
            for tick in 1..=total_ticks {
                let confirm = tick == press_tick;
                let evs = state.step(&world, &mut progress, None, confirm);
                if tick == total_ticks {
                    arrival_events = evs;
                } else {
                    assert!(
                        evs.is_empty(),
                        "unexpected mid-walk events on tick {tick}: {evs:?}"
                    );
                }
            }
            assert_eq!(
                arrival_events,
                vec![
                    OverworldEvent::ArrivedNode("m1".into()),
                    OverworldEvent::EnterLevel("m1".into()),
                ],
                "lead={lead} ticks before arrival should auto-enter m1"
            );
            assert_eq!(state.confirm_buffer, 0);
        }

        // 2. Warp arrival: pressing confirm within buffer while walking to a Warp node warps on arrival.
        let warp_ticks = walk_duration_ticks(&world, "m2", MapDir::Right);
        let mut progress = WorldProgress::new(&world.id, "m2");
        progress.unlock_all = true;
        progress.seed_initial_reveals(&worlds);
        let mut state = OverworldState::new(&world, "m2");
        assert_eq!(
            state.step(&world, &mut progress, Some(MapDir::Right), false),
            vec![OverworldEvent::StartedWalk]
        );
        let press_tick = warp_ticks.saturating_sub(4);
        let mut arrival_events = Vec::new();
        for tick in 1..=warp_ticks {
            let evs = state.step(&world, &mut progress, None, tick == press_tick);
            if tick == warp_ticks {
                arrival_events = evs;
            }
        }
        assert_eq!(
            arrival_events,
            vec![
                OverworldEvent::ArrivedNode("warp".into()),
                OverworldEvent::Warp {
                    target_world: "sub".into(),
                    target_node: "entry".into(),
                },
            ]
        );
        assert_eq!(state.confirm_buffer, 0);
    }

    #[test]
    fn early_mid_walk_confirm_expires_and_later_confirm_on_arrival_still_enters() {
        let world = Arc::new(WorldMap::parse(sample_world_ron()).expect("valid world"));
        let mut worlds = BTreeMap::new();
        worlds.insert(world.id.clone(), world.clone());

        let total_ticks = walk_duration_ticks(&world, "start", MapDir::Right);
        let early_press_tick = total_ticks - usize::from(MAP_CONFIRM_BUFFER_TICKS) - 1;
        assert!(early_press_tick >= 1);

        let mut progress = WorldProgress::new(&world.id, "start");
        progress.seed_initial_reveals(&worlds);
        let mut state = OverworldState::new(&world, "start");
        assert_eq!(
            state.step(&world, &mut progress, Some(MapDir::Right), false),
            vec![OverworldEvent::StartedWalk]
        );

        let mut arrival_events = Vec::new();
        for tick in 1..=total_ticks {
            let evs = state.step(&world, &mut progress, None, tick == early_press_tick);
            if tick == total_ticks {
                arrival_events = evs;
            }
        }
        // Buffer expired before arrival -> arrives without entering.
        assert_eq!(
            arrival_events,
            vec![OverworldEvent::ArrivedNode("m1".into())]
        );
        assert_eq!(state.current_node, "m1");
        assert_eq!(state.confirm_buffer, 0);

        // Pressing confirm again upon arrival enters cleanly (regression test).
        let evs = state.step(&world, &mut progress, None, true);
        assert_eq!(evs, vec![OverworldEvent::EnterLevel("m1".into())]);
        assert_eq!(state.confirm_buffer, 0);
    }

    #[test]
    fn confirm_on_junction_marker_clears_and_does_not_fire_after_starting_short_walk() {
        // 1-tile edge takes only ceil(16*256 / 384) = 11 ticks (< MAP_CONFIRM_BUFFER_TICKS = 15),
        // so a stale buffer from the Marker would wrongly fire on arrival unless cleared.
        let short_ron = r#"
        (
            id: "short-world",
            name: "Short",
            start_node: "junction",
            nodes: [
                (id: "junction", x: 1, y: 1, kind: Marker),
                (id: "lvl", x: 2, y: 1, kind: Level(level_id: "lvl")),
            ],
            edges: [
                (id: "e0", from: "junction", to: "lvl", unlock: Always),
            ],
            rows: [
                "....",
                "....",
                "....",
            ],
        )
        "#;
        let world = Arc::new(WorldMap::parse(short_ron).expect("valid short world"));
        let mut worlds = BTreeMap::new();
        worlds.insert(world.id.clone(), world.clone());

        let walk_ticks = walk_duration_ticks(&world, "junction", MapDir::Right);
        assert!(
            walk_ticks < usize::from(MAP_CONFIRM_BUFFER_TICKS),
            "walk ({walk_ticks} ticks) must be shorter than buffer to prove junction clearing"
        );

        let mut progress = WorldProgress::new(&world.id, "junction");
        progress.seed_initial_reveals(&worlds);
        let mut state = OverworldState::new(&world, "junction");

        // Press confirm while idle on the Marker junction.
        assert!(state.step(&world, &mut progress, None, true).is_empty());

        // Start walking to the adjacent level on the next tick -> clears stale buffer.
        assert_eq!(
            state.step(&world, &mut progress, Some(MapDir::Right), false),
            vec![OverworldEvent::StartedWalk]
        );
        assert_eq!(state.confirm_buffer, 0);

        let mut arrival_events = Vec::new();
        for tick in 1..=walk_ticks {
            let evs = state.step(&world, &mut progress, None, false);
            if tick == walk_ticks {
                arrival_events = evs;
            }
        }
        assert_eq!(
            arrival_events,
            vec![OverworldEvent::ArrivedNode("lvl".into())]
        );
    }

    #[test]
    fn confirm_pressed_during_path_reveal_does_not_trigger_prematurely() {
        let world = Arc::new(WorldMap::parse(sample_world_ron()).expect("valid world"));
        let mut worlds = BTreeMap::new();
        worlds.insert(world.id.clone(), world.clone());

        let mut progress = WorldProgress::new(&world.id, "m1");
        progress.seed_initial_reveals(&worlds);
        progress.record_level_clear("m1", "normal", &[false, false, false]);
        let mut state = OverworldState::new(&world, "m1");
        state.queue_new_reveals(&world, &mut progress);
        assert_eq!(state.pending_reveals, vec!["e1".to_string()]);

        // Spam confirm on every tick of the pending and active reveal cutscene.
        let mut finished = false;
        for _ in 0..240 {
            let evs = state.step(&world, &mut progress, None, true);
            assert!(
                !evs.iter()
                    .any(|e| matches!(e, OverworldEvent::EnterLevel(_))),
                "confirm during path reveal must never enter level: {evs:?}"
            );
            if evs.contains(&OverworldEvent::RevealFinished("e1".into())) {
                finished = true;
                break;
            }
        }
        assert!(finished, "reveal should finish");
        assert_eq!(state.confirm_buffer, 0);

        // Next idle tick with no confirm pressed must NOT auto-enter from buffered cutscene spam.
        assert!(state.step(&world, &mut progress, None, false).is_empty());

        // Explicit confirm after reveal finishes enters cleanly.
        assert_eq!(
            state.step(&world, &mut progress, None, true),
            vec![OverworldEvent::EnterLevel("m1".into())]
        );
    }
}
