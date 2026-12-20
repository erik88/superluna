use std::collections::BTreeMap;
use std::fmt::Write as _;
use superluna_core::{
    CoinKind, CoinSpawn, EntityDef, EntityPath, EntitySpawn, Level, LevelFile, PathMode, SemiSolid,
    SemiSolidSlope, SlopeGrade, SlopeRun, WorldTheme,
};

/// Tile-grid cell editable directly with the terrain/tile brushes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridCell {
    Empty,
    Solid,
    Platform,
    SlopeUp,
    SlopeDown,
    Goal,
    SecretGoal,
    PlayerStart,
    Coin,
    MoonCoin,
}

impl GridCell {
    pub fn to_char(self) -> char {
        match self {
            GridCell::Empty => '.',
            GridCell::Solid => '#',
            GridCell::Platform => '=',
            GridCell::SlopeUp => '/',
            GridCell::SlopeDown => '\\',
            GridCell::Goal => 'G',
            GridCell::SecretGoal => 'S',
            GridCell::PlayerStart => 'P',
            GridCell::Coin => 'o',
            GridCell::MoonCoin => 'O',
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GridCell::Empty => "Empty",
            GridCell::Solid => "Solid Terrain (#)",
            GridCell::Platform => "Jump-Through (=)",
            GridCell::SlopeUp => "45° Slope Up (/)",
            GridCell::SlopeDown => "45° Slope Down (\\)",
            GridCell::Goal => "Goal (G)",
            GridCell::SecretGoal => "Secret Goal (S)",
            GridCell::PlayerStart => "Player Start (P)",
            GridCell::Coin => "Coin (o)",
            GridCell::MoonCoin => "Moon Coin (O)",
        }
    }
}

/// An entity entry in [`EditorLevel`], remembering whether it should serialize back into the
/// ASCII `rows` grid (via `legend`) or stay in the explicit `entities` list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorEntity {
    pub spawn: EntitySpawn,
    pub in_grid: bool,
}

impl std::ops::Deref for EditorEntity {
    type Target = EntitySpawn;

    fn deref(&self) -> &Self::Target {
        &self.spawn
    }
}

impl std::ops::DerefMut for EditorEntity {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.spawn
    }
}

/// Editable in-memory representation of a Superluna level.
///
/// Preserves every field of [`LevelFile`] (slopes, semisolids, entity paths, vars, legend,
/// theme, music) while exposing a uniform grid + entity list for tactile editing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorLevel {
    pub id: String,
    pub name: String,
    pub theme: WorldTheme,
    pub music: Option<String>,
    pub width: usize,
    pub height: usize,
    pub grid: Vec<GridCell>,
    pub legend: BTreeMap<char, String>,
    pub slopes: Vec<SlopeRun>,
    pub semisolids: Vec<SemiSolid>,
    /// Explicit coins that overlapped another grid cell when loaded.
    pub extra_coins: Vec<CoinSpawn>,
    /// All entities in the level (both grid-legend spawns and explicit `entities`).
    pub entities: Vec<EditorEntity>,
}

impl EditorLevel {
    /// Create a fresh, immediately playable starter level.
    pub fn new_blank(id: impl Into<String>, name: impl Into<String>) -> Self {
        let width = 64usize;
        let height = 18usize;
        let mut grid = vec![GridCell::Empty; width * height];
        // Solid ground on bottom 3 rows.
        for r in (height - 3)..height {
            for c in 0..width {
                grid[r * width + c] = GridCell::Solid;
            }
        }
        // Player start near the left.
        grid[14 * width + 3] = GridCell::PlayerStart;
        // A welcoming little coin arc.
        for &(c, r) in &[(10, 13), (11, 12), (12, 12), (13, 13)] {
            grid[r * width + c] = GridCell::Coin;
        }
        // A jump-through platform ledge.
        for c in 18..23 {
            grid[12 * width + c] = GridCell::Platform;
        }
        // Normal goal column near the right.
        for r in 10..15 {
            grid[r * width + (width - 6)] = GridCell::Goal;
        }

        let mut legend = BTreeMap::new();
        legend.insert('w', "walker".to_string());
        legend.insert('h', "hopper".to_string());
        legend.insert('r', "roller".to_string());

        Self {
            id: id.into(),
            name: name.into(),
            theme: WorldTheme::Meadow,
            music: Some("01-sunny-meadow.mp3".to_string()),
            width,
            height,
            grid,
            legend,
            slopes: Vec::new(),
            semisolids: Vec::new(),
            extra_coins: Vec::new(),
            entities: Vec::new(),
        }
    }

    /// Load an [`EditorLevel`] from a parsed [`LevelFile`].
    pub fn from_level_file(file: &LevelFile) -> Result<Self, String> {
        let height = file.rows.len();
        let width = file
            .rows
            .iter()
            .map(|r| r.chars().count())
            .max()
            .unwrap_or(0);
        if width == 0 || height == 0 {
            return Err(format!("{}: empty level grid", file.id));
        }

        let mut grid = vec![GridCell::Empty; width * height];
        let mut entities = Vec::new();
        for (row, line) in file.rows.iter().enumerate() {
            for (col, ch) in line.chars().enumerate() {
                let cell = match ch {
                    '.' | ' ' => GridCell::Empty,
                    '#' => GridCell::Solid,
                    '=' => GridCell::Platform,
                    '/' => GridCell::SlopeUp,
                    '\\' => GridCell::SlopeDown,
                    'G' => GridCell::Goal,
                    'S' => GridCell::SecretGoal,
                    'P' => GridCell::PlayerStart,
                    other => {
                        if let Some(kind) = file.legend.get(&other) {
                            entities.push(EditorEntity {
                                spawn: EntitySpawn {
                                    kind: kind.clone(),
                                    x: Some(col as i32),
                                    y: Some(row as i32),
                                    width_tiles: None,
                                    path: None,
                                    vars: BTreeMap::new(),
                                },
                                in_grid: true,
                            });
                            GridCell::Empty
                        } else if other == 'o' {
                            GridCell::Coin
                        } else if other == 'O' {
                            GridCell::MoonCoin
                        } else {
                            return Err(format!(
                                "{}: unknown grid character '{other}' at ({col}, {row})",
                                file.id
                            ));
                        }
                    }
                };
                grid[row * width + col] = cell;
            }
        }

        let mut extra_coins = Vec::new();
        for &coin in &file.coins {
            if coin.x >= 0 && (coin.x as usize) < width && coin.y >= 0 && (coin.y as usize) < height
            {
                let idx = coin.y as usize * width + coin.x as usize;
                if grid[idx] == GridCell::Empty {
                    grid[idx] = match coin.kind {
                        CoinKind::Coin => GridCell::Coin,
                        CoinKind::MoonCoin => GridCell::MoonCoin,
                    };
                    continue;
                }
            }
            extra_coins.push(coin);
        }

        entities.extend(file.entities.iter().cloned().map(|spawn| EditorEntity {
            spawn,
            in_grid: false,
        }));

        Ok(Self {
            id: file.id.clone(),
            name: file.name.clone(),
            theme: file.theme,
            music: file.music.clone(),
            width,
            height,
            grid,
            legend: file.legend.clone(),
            slopes: file.slopes.clone(),
            semisolids: file.semisolids.clone(),
            extra_coins,
            entities,
        })
    }

    pub fn from_ron_str(src: &str) -> Result<Self, String> {
        let file: LevelFile = ron::from_str(src).map_err(|e| format!("RON parse error: {e}"))?;
        Self::from_level_file(&file)
    }

    pub fn in_bounds(&self, col: i32, row: i32) -> bool {
        col >= 0 && row >= 0 && (col as usize) < self.width && (row as usize) < self.height
    }

    pub fn get(&self, col: i32, row: i32) -> GridCell {
        if !self.in_bounds(col, row) {
            return GridCell::Empty;
        }
        self.grid[row as usize * self.width + col as usize]
    }

    /// Set a grid cell, maintaining the invariant that only one `PlayerStart` exists.
    pub fn set(&mut self, col: i32, row: i32, cell: GridCell) -> bool {
        if !self.in_bounds(col, row) {
            return false;
        }
        let idx = row as usize * self.width + col as usize;
        if self.grid[idx] == cell {
            return false;
        }
        if cell == GridCell::PlayerStart {
            for existing in &mut self.grid {
                if *existing == GridCell::PlayerStart {
                    *existing = GridCell::Empty;
                }
            }
        }
        self.grid[idx] = cell;
        true
    }

    /// Resize the grid. When `anchor_bottom` is true, rows are added/removed at the top
    /// so ground-based terrain stays anchored and coordinates shift cleanly.
    pub fn resize(&mut self, new_w: usize, new_h: usize, anchor_bottom: bool) {
        let new_w = new_w.clamp(16, 512);
        let new_h = new_h.clamp(14, 128);
        if new_w == self.width && new_h == self.height {
            return;
        }
        let row_shift: i32 = if anchor_bottom {
            new_h as i32 - self.height as i32
        } else {
            0
        };

        let mut new_grid = vec![GridCell::Empty; new_w * new_h];
        for r in 0..self.height {
            let nr = r as i32 + row_shift;
            if nr < 0 || nr as usize >= new_h {
                continue;
            }
            for c in 0..self.width.min(new_w) {
                new_grid[nr as usize * new_w + c] = self.grid[r * self.width + c];
            }
        }
        self.grid = new_grid;
        self.width = new_w;
        self.height = new_h;

        if row_shift != 0 {
            for sr in &mut self.slopes {
                sr.y += row_shift;
            }
            for ss in &mut self.semisolids {
                ss.y += row_shift;
            }
            for coin in &mut self.extra_coins {
                coin.y += row_shift;
            }
            for ent in &mut self.entities {
                if let Some(y) = &mut ent.y {
                    *y += row_shift;
                }
                if let Some(path) = &mut ent.path {
                    for (_, py) in &mut path.points {
                        *py += row_shift;
                    }
                }
            }
        }
    }

    /// Resolve an entity's anchor tile coordinate `(col, row)`.
    pub fn entity_pos(ent: &EntitySpawn) -> (i32, i32) {
        let fallback = ent
            .path
            .as_ref()
            .and_then(|p| p.points.first().copied())
            .unwrap_or((0, 0));
        (ent.x.unwrap_or(fallback.0), ent.y.unwrap_or(fallback.1))
    }

    /// Convert to [`LevelFile`], writing simple legend-mapped entities back into `rows`
    /// where possible and placing all configured/overlapping entities in `entities`.
    pub fn to_level_file(&self) -> LevelFile {
        let mut char_grid: Vec<Vec<char>> = (0..self.height)
            .map(|r| {
                (0..self.width)
                    .map(|c| self.grid[r * self.width + c].to_char())
                    .collect()
            })
            .collect();

        // Reverse lookup: entity kind -> legend char (skipping reserved grid characters).
        let mut kind_to_char: BTreeMap<&str, char> = BTreeMap::new();
        for (&ch, kind) in &self.legend {
            if !matches!(ch, '.' | ' ' | '#' | '=' | '/' | '\\' | 'G' | 'S' | 'P') {
                kind_to_char.entry(kind.as_str()).or_insert(ch);
            }
        }

        let mut explicit_entities = Vec::new();
        for ent in &self.entities {
            let is_plain = ent.in_grid
                && ent.width_tiles.is_none()
                && ent.path.is_none()
                && ent.vars.is_empty();
            if is_plain
                && let (Some(col), Some(row)) = (ent.x, ent.y)
                && self.in_bounds(col, row)
                && char_grid[row as usize][col as usize] == '.'
                && let Some(&ch) = kind_to_char.get(ent.kind.as_str())
            {
                char_grid[row as usize][col as usize] = ch;
                continue;
            }
            explicit_entities.push(ent.spawn.clone());
        }

        let rows = char_grid
            .into_iter()
            .map(|r| r.into_iter().collect::<String>())
            .collect();

        LevelFile {
            id: self.id.clone(),
            name: self.name.clone(),
            theme: self.theme,
            music: self.music.clone(),
            legend: self.legend.clone(),
            slopes: self.slopes.clone(),
            semisolids: self.semisolids.clone(),
            coins: self.extra_coins.clone(),
            entities: explicit_entities,
            rows,
        }
    }

    /// Compile and validate this level against `content/entities.ron`.
    pub fn compile(&self, defs: &BTreeMap<String, EntityDef>) -> Result<Level, String> {
        Level::from_file(self.to_level_file(), defs.clone()).map_err(|e| e.to_string())
    }

    /// Serialize to a clean, human-readable `.ron` string matching `content/levels/*.ron`.
    pub fn to_ron_string(&self) -> String {
        format_level_file_ron(&self.to_level_file())
    }
}

/// Format a [`LevelFile`] as clean, idiomatic RON with readable `rows` and omitted empty sections.
pub fn format_level_file_ron(file: &LevelFile) -> String {
    let mut out = String::with_capacity(4096);
    out.push_str("(\n");
    let _ = writeln!(out, "    id: {},", ron_quote(&file.id));
    let _ = writeln!(out, "    name: {},", ron_quote(&file.name));
    if file.theme != WorldTheme::default() {
        let _ = writeln!(out, "    theme: {:?},", file.theme);
    }
    if let Some(music) = &file.music {
        let _ = writeln!(out, "    music: Some({}),", ron_quote(music));
    }
    if !file.legend.is_empty() {
        out.push_str("    legend: { ");
        for (i, (ch, kind)) in file.legend.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let _ = write!(out, "{}: {}", ron_char(*ch), ron_quote(kind));
        }
        out.push_str(" },\n");
    }
    if !file.slopes.is_empty() {
        out.push_str("    slopes: [\n");
        for sr in &file.slopes {
            let _ = write!(
                out,
                "        (x: {}, y: {}, rise: {}, dir: {}",
                sr.x, sr.y, sr.rise, sr.dir
            );
            if sr.grade != SlopeGrade::Steep {
                let _ = write!(out, ", grade: {:?}", sr.grade);
            }
            if !sr.fill {
                out.push_str(", fill: false");
            }
            out.push_str("),\n");
        }
        out.push_str("    ],\n");
    }
    if !file.semisolids.is_empty() {
        out.push_str("    semisolids: [\n");
        for ss in &file.semisolids {
            let _ = write!(
                out,
                "        (x: {}, y: {}, w: {}, h: {}, style: {}",
                ss.x,
                ss.y,
                ss.w,
                ss.h,
                ron_quote(&ss.style)
            );
            if ss.left_slope != SemiSolidSlope::None {
                let _ = write!(out, ", left_slope: {}", format_ss_slope(ss.left_slope));
            }
            if ss.right_slope != SemiSolidSlope::None {
                let _ = write!(out, ", right_slope: {}", format_ss_slope(ss.right_slope));
            }
            out.push_str("),\n");
        }
        out.push_str("    ],\n");
    }
    if !file.coins.is_empty() {
        out.push_str("    coins: [\n");
        for c in &file.coins {
            let _ = writeln!(out, "        (x: {}, y: {}, kind: {:?}),", c.x, c.y, c.kind);
        }
        out.push_str("    ],\n");
    }
    if !file.entities.is_empty() {
        out.push_str("    entities: [\n");
        for ent in &file.entities {
            format_entity_spawn(&mut out, ent);
        }
        out.push_str("    ],\n");
    }
    out.push_str("    rows: [\n");
    for row in &file.rows {
        let _ = writeln!(out, "        {},", ron_quote(row));
    }
    out.push_str("    ],\n");
    out.push_str(")\n");
    out
}

fn format_ss_slope(s: SemiSolidSlope) -> String {
    match s {
        SemiSolidSlope::None => "None".to_string(),
        SemiSolidSlope::Steep(r) => format!("Steep({r})"),
        SemiSolidSlope::Gentle(r) => format!("Gentle({r})"),
    }
}

fn format_entity_spawn(out: &mut String, ent: &EntitySpawn) {
    if ent.path.is_none() && ent.vars.is_empty() {
        let _ = write!(out, "        (kind: {}", ron_quote(&ent.kind));
        if let Some(x) = ent.x {
            let _ = write!(out, ", x: Some({x})");
        }
        if let Some(y) = ent.y {
            let _ = write!(out, ", y: Some({y})");
        }
        if let Some(w) = ent.width_tiles {
            let _ = write!(out, ", width_tiles: Some({w})");
        }
        out.push_str("),\n");
        return;
    }

    out.push_str("        (\n");
    let _ = writeln!(out, "            kind: {},", ron_quote(&ent.kind));
    if let Some(x) = ent.x {
        let _ = writeln!(out, "            x: Some({x}),");
    }
    if let Some(y) = ent.y {
        let _ = writeln!(out, "            y: Some({y}),");
    }
    if let Some(w) = ent.width_tiles {
        let _ = writeln!(out, "            width_tiles: Some({w}),");
    }
    if let Some(path) = &ent.path {
        format_entity_path(out, path);
    }
    if !ent.vars.is_empty() {
        out.push_str("            vars: { ");
        for (i, (k, v)) in ent.vars.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let _ = write!(out, "{}: {v}", ron_quote(k));
        }
        out.push_str(" },\n");
    }
    out.push_str("        ),\n");
}

fn format_entity_path(out: &mut String, path: &EntityPath) {
    out.push_str("            path: Some((\n");
    out.push_str("                points: [");
    for (i, (x, y)) in path.points.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "({x}, {y})");
    }
    out.push_str("],\n");
    if path.mode != PathMode::default() {
        let _ = writeln!(out, "                mode: {:?},", path.mode);
    }
    if let Some(speed) = path.speed {
        let _ = writeln!(out, "                speed: Some({speed}),");
    }
    if path.pause_frames != 0 {
        let _ = writeln!(out, "                pause_frames: {},", path.pause_frames);
    }
    if path.phase_px != 0 {
        let _ = writeln!(out, "                phase_px: {},", path.phase_px);
    }
    if path.smooth {
        out.push_str("                smooth: true,\n");
    }
    if path.track {
        out.push_str("                track: true,\n");
    }
    out.push_str("            )),\n");
}

fn ron_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn ron_char(ch: char) -> String {
    match ch {
        '\\' => "'\\\\'".to_string(),
        '\'' => "'\\''".to_string(),
        c => format!("'{c}'"),
    }
}

/// Snapshot-based undo/redo history for [`EditorLevel`].
#[derive(Clone, Debug, Default)]
pub struct UndoHistory {
    undo_stack: Vec<EditorLevel>,
    redo_stack: Vec<EditorLevel>,
}

impl UndoHistory {
    const MAX_ENTRIES: usize = 200;

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn push(&mut self, snapshot: EditorLevel) {
        if self.undo_stack.last() == Some(&snapshot) {
            return;
        }
        self.undo_stack.push(snapshot);
        if self.undo_stack.len() > Self::MAX_ENTRIES {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, current: &mut EditorLevel) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            let old = std::mem::replace(current, prev);
            self.redo_stack.push(old);
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self, current: &mut EditorLevel) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            let old = std::mem::replace(current, next);
            self.undo_stack.push(old);
            true
        } else {
            false
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_content_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")
    }

    #[test]
    fn blank_level_compiles_cleanly() {
        let defs_ron = std::fs::read_to_string(repo_content_dir().join("entities.ron")).unwrap();
        let defs: BTreeMap<String, EntityDef> = ron::from_str(&defs_ron).unwrap();
        let blank = EditorLevel::new_blank("sandbox", "Sandbox");
        let level = blank.compile(&defs).expect("blank level should be valid");
        assert_eq!(level.width, 64);
        assert_eq!(level.height, 18);
        assert_eq!(level.player_start, (3, 14));

        // Round-trip through RON text.
        let text = blank.to_ron_string();
        let reloaded = EditorLevel::from_ron_str(&text).expect("reparse RON");
        assert_eq!(blank, reloaded);
    }

    #[test]
    fn all_shipped_levels_round_trip_identically() {
        let content = repo_content_dir();
        let defs_ron = std::fs::read_to_string(content.join("entities.ron")).unwrap();
        let defs: BTreeMap<String, EntityDef> = ron::from_str(&defs_ron).unwrap();
        let levels_dir = content.join("levels");
        let mut count = 0;

        for entry in std::fs::read_dir(&levels_dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("ron") {
                continue;
            }
            count += 1;
            let raw = std::fs::read_to_string(&path).unwrap();
            let orig_level = Level::parse(&raw, &defs_ron).unwrap();

            let editor = EditorLevel::from_ron_str(&raw).unwrap();
            let ron_out = editor.to_ron_string();
            let round_tripped = Level::parse(&ron_out, &defs_ron).unwrap_or_else(|e| {
                panic!("{}: failed to parse serialized RON: {e}", path.display())
            });

            assert_eq!(orig_level.id, round_tripped.id);
            assert_eq!(orig_level.name, round_tripped.name);
            assert_eq!(orig_level.theme, round_tripped.theme);
            assert_eq!(orig_level.music, round_tripped.music);
            assert_eq!(orig_level.width, round_tripped.width);
            assert_eq!(orig_level.height, round_tripped.height);
            assert_eq!(orig_level.player_start, round_tripped.player_start);
            assert_eq!(orig_level.semisolids, round_tripped.semisolids);
            assert_eq!(orig_level.coins, round_tripped.coins);
            assert_eq!(orig_level.spawns, round_tripped.spawns);
            for r in 0..orig_level.height {
                for c in 0..orig_level.width {
                    assert_eq!(
                        orig_level.tile(c, r),
                        round_tripped.tile(c, r),
                        "{}: tile mismatch at ({c}, {r})",
                        path.display()
                    );
                }
            }
            // Verify EditorLevel::compile matches as well.
            assert!(editor.compile(&defs).is_ok());
        }
        assert!(count >= 6, "expected shipped levels in content/levels");
    }

    #[test]
    fn undo_redo_and_resize_behave_cleanly() {
        let mut lvl = EditorLevel::new_blank("t", "Test");
        let mut history = UndoHistory::default();

        history.push(lvl.clone());
        assert!(lvl.set(5, 10, GridCell::Solid));
        assert_eq!(lvl.get(5, 10), GridCell::Solid);

        assert!(history.undo(&mut lvl));
        assert_eq!(lvl.get(5, 10), GridCell::Empty);
        assert!(history.redo(&mut lvl));
        assert_eq!(lvl.get(5, 10), GridCell::Solid);

        // Anchor-bottom height increase shifts existing rows downward.
        lvl.resize(64, 22, true);
        assert_eq!(lvl.height, 22);
        assert_eq!(lvl.get(5, 14), GridCell::Solid);
        assert_eq!(lvl.get(3, 18), GridCell::PlayerStart);
    }
}
