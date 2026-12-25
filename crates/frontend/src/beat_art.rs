//! Hand-authored 16-bit SNES storybook pixel-art sprites and deterministic placement
//! for beat-synced meadow parallax elements and foreground ground decorations.
//!
//! Follows the project art direction: soft colored / muted tonal outlines (no pure black
//! contours) and lower atmospheric contrast on parallax props so playable terrain, Luna,
//! coins, and enemies remain 100% readable.

use crate::audio::BeatState;
use macroquad::prelude::*;
use superluna_core::{Game, SCREEN_W, SemiSolidCell, Tile, WorldTheme};

/// Deterministic meadow foreground decoration varieties spawned atop open solid turf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MeadowDecoKind {
    Daisy,
    Tulip,
    Bluebell,
    GrassTuft,
    CloverBush,
    Mushroom,
}

/// Nearest-neighbor procedural pixel-art sprite set for beat-synced world props.
pub(crate) struct BeatArt {
    // Parallax sky layer (256px wrap)
    mini_cloud: [Texture2D; 2],
    sun_sparkle: [Texture2D; 2],
    // Parallax far-hills layer (256px wrap, sage atmospheric palette)
    far_tree: [Texture2D; 3],
    far_shrub: [Texture2D; 2],
    // Parallax near-hills layer (256px wrap, emerald ridge palette)
    near_tree: [Texture2D; 3],
    near_bush: [Texture2D; 2],
    // Foreground solid meadow turf decorations (16px wide, anchored cleanly to grass top)
    daisy: [Texture2D; 3],
    tulip: [Texture2D; 3],
    bluebell: [Texture2D; 3],
    grass_tuft: [Texture2D; 3],
    clover_bush: [Texture2D; 2],
    mushroom: [Texture2D; 3],
}

impl BeatArt {
    pub(crate) fn build() -> Self {
        Self {
            mini_cloud: [build_tex(&MINI_CLOUD_0), build_tex(&MINI_CLOUD_1)],
            sun_sparkle: [build_tex(&SUN_SPARKLE_0), build_tex(&SUN_SPARKLE_1)],
            far_tree: [
                build_tex(&FAR_TREE_L),
                build_tex(&FAR_TREE_C),
                build_tex(&FAR_TREE_R),
            ],
            far_shrub: [build_tex(&FAR_SHRUB_0), build_tex(&FAR_SHRUB_1)],
            near_tree: [
                build_tex(&NEAR_TREE_L),
                build_tex(&NEAR_TREE_C),
                build_tex(&NEAR_TREE_R),
            ],
            near_bush: [build_tex(&NEAR_BUSH_0), build_tex(&NEAR_BUSH_1)],
            daisy: [
                build_tex(&DAISY_L),
                build_tex(&DAISY_C),
                build_tex(&DAISY_R),
            ],
            tulip: [
                build_tex(&TULIP_L),
                build_tex(&TULIP_C),
                build_tex(&TULIP_R),
            ],
            bluebell: [
                build_tex(&BLUEBELL_L),
                build_tex(&BLUEBELL_C),
                build_tex(&BLUEBELL_R),
            ],
            grass_tuft: [
                build_tex(&GRASS_TUFT_L),
                build_tex(&GRASS_TUFT_C),
                build_tex(&GRASS_TUFT_R),
            ],
            clover_bush: [build_tex(&CLOVER_BUSH_0), build_tex(&CLOVER_BUSH_1)],
            mushroom: [
                build_tex(&MUSHROOM_L),
                build_tex(&MUSHROOM_C),
                build_tex(&MUSHROOM_R),
            ],
        }
    }

    /// Draw beat-synced puffy mini-clouds and subtle golden sun-sparkles in the meadow sky.
    pub(crate) fn draw_sky_props(&self, scroll_x: i32, beat: BeatState) {
        // Fluffy secondary mini-clouds spaced neatly between the static sky clouds.
        const CLOUDS: [(i32, i32, u32); 3] = [(92, 40, 0), (196, 18, 1), (16, 60, 0)];
        let puff_all = beat.active && beat.pulse > 0.42;
        for &(base_x, base_y, accent_beat) in &CLOUDS {
            let accented = beat.active && beat.bar_beat % 2 == accent_beat && beat.pulse > 0.34;
            let frame = usize::from(accented || puff_all);
            let dy = if accented { -1.0 } else { 0.0 };
            draw_wrapped_prop(
                &self.mini_cloud[frame],
                base_x,
                base_y as f32 + dy,
                scroll_x,
            );
        }

        // Soft sunlit sparkles twinkling on alternating beats 1 & 2.
        const SPARKLES: [(i32, i32, u32); 6] = [
            (64, 16, 0),
            (118, 22, 1),
            (172, 46, 0),
            (234, 34, 1),
            (74, 70, 1),
            (156, 68, 0),
        ];
        if beat.active {
            for &(base_x, base_y, accent_beat) in &SPARKLES {
                if beat.bar_beat % 2 != accent_beat || beat.pulse <= 0.24 {
                    continue;
                }
                let frame = usize::from(beat.pulse > 0.56);
                draw_wrapped_prop(&self.sun_sparkle[frame], base_x, base_y as f32, scroll_x);
            }
        }
    }

    /// Draw subtle beat-swaying sage trees and hill shrubs tucked along `meadow_hills_far.png`.
    pub(crate) fn draw_far_hill_props(&self, scroll_x: i32, beat: BeatState) {
        // Placed in open grassy valleys/crests clear of the three distant windmills
        // (windmills occupy x = 29..43, 53..63, and 191..201).
        const FAR_TREES: [(i32, i32); 4] = [(8, 121), (74, 116), (146, 108), (222, 98)];
        const FAR_SHRUBS: [(i32, i32, u32); 3] = [(104, 125, 0), (164, 109, 1), (240, 117, 0)];

        let sway_idx = beat_sway_frame(beat);
        let pop = beat_pop_y(beat);
        for &(base_x, base_y) in &FAR_TREES {
            draw_wrapped_prop(
                &self.far_tree[sway_idx],
                base_x,
                base_y as f32 + pop,
                scroll_x,
            );
        }

        for &(base_x, base_y, accent_beat) in &FAR_SHRUBS {
            let active_pop = beat.active && beat.pulse > 0.36;
            let frame = usize::from(active_pop);
            let dy = if beat.active && beat.bar_beat % 2 == accent_beat && beat.pulse > 0.45 {
                -1.0
            } else {
                0.0
            };
            draw_wrapped_prop(&self.far_shrub[frame], base_x, base_y as f32 + dy, scroll_x);
        }
    }

    /// Draw rhythmic swaying storybook trees and blossom shrubs tucked along `meadow_hills_near.png`.
    pub(crate) fn draw_near_hill_props(&self, scroll_x: i32, beat: BeatState) {
        // Seated cleanly into the scalloped emerald hillcrest (hill top y = 136..163).
        const NEAR_TREES: [(i32, i32); 4] = [(18, 146), (86, 132), (144, 121), (212, 135)];
        const NEAR_BUSHES: [(i32, i32, u32); 4] =
            [(52, 152, 0), (116, 135, 1), (178, 132, 0), (238, 150, 1)];

        let sway_idx = beat_sway_frame(beat);
        let pop = beat_pop_y(beat);
        for &(base_x, base_y) in &NEAR_TREES {
            draw_wrapped_prop(
                &self.near_tree[sway_idx],
                base_x,
                base_y as f32 + pop,
                scroll_x,
            );
        }

        for &(base_x, base_y, accent_beat) in &NEAR_BUSHES {
            let puffed = beat.active && beat.pulse > 0.36;
            let frame = usize::from(puffed);
            let dy = if beat.active && beat.bar_beat % 2 == accent_beat && beat.pulse > 0.46 {
                -1.0
            } else {
                0.0
            };
            draw_wrapped_prop(&self.near_bush[frame], base_x, base_y as f32 + dy, scroll_x);
        }
    }

    /// Draw a foreground beat-synced meadow ground decoration anchored to solid turf top `(x, y)`.
    pub(crate) fn draw_ground_deco(&self, kind: MeadowDecoKind, x: f32, y: f32, beat: BeatState) {
        let sway_idx = beat_sway_frame(beat);
        let pop = beat_pop_y(beat);
        let tex = match kind {
            MeadowDecoKind::Daisy => &self.daisy[sway_idx],
            MeadowDecoKind::Tulip => &self.tulip[sway_idx],
            MeadowDecoKind::Bluebell => &self.bluebell[sway_idx],
            MeadowDecoKind::GrassTuft => &self.grass_tuft[sway_idx],
            MeadowDecoKind::CloverBush => {
                let idx = usize::from(beat.active && beat.pulse > 0.36);
                &self.clover_bush[idx]
            }
            MeadowDecoKind::Mushroom => &self.mushroom[sway_idx],
        };
        // Tuck the base row 1 px into the sunlit grass edge so a -1 px beat pop
        // stays firmly planted on the turf with zero floating gap.
        let draw_y = (y - tex.height() + 1.0 + pop).floor();
        draw_texture(tex, x.floor(), draw_y, WHITE);
    }
}

/// Map a [`BeatState`] to a crisp 3-frame sway index (`0` = lean left, `1` = upright, `2` = lean right).
///
/// Snaps cleanly right on beat 1 (lean right) and beat 2 (lean left), relaxing briefly upright
/// late in the beat so every musical downbeat reads unmistakably.
pub(crate) fn beat_sway_frame(beat: BeatState) -> usize {
    if !beat.active {
        return 1;
    }
    if beat.beat_phase < 0.70 {
        if beat.bar_beat.is_multiple_of(2) {
            2
        } else {
            0
        }
    } else {
        1
    }
}

/// Crisp integer 1 px rhythmic upward bounce right on each beat downbeat.
pub(crate) fn beat_pop_y(beat: BeatState) -> f32 {
    if beat.active && beat.pulse > 0.42 {
        -1.0
    } else {
        0.0
    }
}

fn draw_wrapped_prop(tex: &Texture2D, base_x: i32, y: f32, scroll_x: i32) {
    let wrap = SCREEN_W;
    let x = (base_x - scroll_x).rem_euclid(wrap);
    let fy = y.floor();
    draw_texture(tex, x as f32, fy, WHITE);
    // Seamlessly wrap sprites straddling the right viewport edge onto the left edge.
    if x + tex.width() as i32 > wrap {
        draw_texture(tex, (x - wrap) as f32, fy, WHITE);
    }
}

/// Deterministic FNV-1a seed from level id + tile coordinates.
fn tile_seed(level_id: &str, c: i32, r: i32) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for &b in level_id.as_bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(16_777_619);
    }
    for v in [c as u32, r as u32] {
        h ^= v;
        h = h.wrapping_mul(16_777_619);
    }
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h
}

/// Deterministically choose a meadow ground decoration for solid tile `(c, r)`, if appropriate.
///
/// Only spawns on open solid meadow grass surfaces (never on Twilight themes, never inside
/// ceilings, walls, slopes, goals, semi-solid tops, coins, or entity spawn tiles).
pub(crate) fn meadow_ground_deco_at(game: &Game, c: i32, r: i32) -> Option<MeadowDecoKind> {
    let level = &game.level;
    if level.theme != WorldTheme::Meadow || r <= 0 {
        return None;
    }
    if level.tile(c, r) != Tile::Solid || level.tile(c, r - 1) != Tile::Empty {
        return None;
    }
    let above_r = r - 1;
    // Avoid spawning directly on top of a semi-solid ledge/slope top edge.
    if level.semisolids.iter().any(|ss| {
        matches!(
            ss.cell_at(c, above_r),
            SemiSolidCell::FlatTop | SemiSolidCell::Slope(_)
        )
    }) {
        return None;
    }
    // Keep coins and entity spawn tiles completely clear and readable.
    if level
        .coins
        .iter()
        .any(|coin| coin.x == c && coin.y == above_r)
    {
        return None;
    }
    if level
        .spawns
        .iter()
        .any(|sp| sp.col == c && sp.row == above_r)
    {
        return None;
    }
    // Keep Luna's starting tile clean.
    if (c, above_r) == level.player_start {
        return None;
    }

    match tile_seed(&level.id, c, r) % 16 {
        0 => Some(MeadowDecoKind::Daisy),
        1 => Some(MeadowDecoKind::Tulip),
        2 => Some(MeadowDecoKind::Bluebell),
        3 => Some(MeadowDecoKind::CloverBush),
        4 => Some(MeadowDecoKind::Mushroom),
        5 | 6 => Some(MeadowDecoKind::GrassTuft),
        _ => None,
    }
}

/// Soft-contour 16-bit SNES storybook palette (no pure black outlines).
fn palette(ch: u8) -> [u8; 4] {
    match ch {
        b'.' => [0, 0, 0, 0],

        // Sky clouds & sun sparkles (harmonized with meadow_sky.png)
        b'W' => [0xff, 0xfe, 0xf0, 255], // sunlit warm cream cloud highlight
        b'w' => [0xfc, 0xf7, 0xca, 255], // buttercream cloud midtone
        b'u' => [0xd0, 0xea, 0xf4, 235], // soft pastel sky cloud underside
        b'Y' => [0xff, 0xfc, 0xd4, 240], // bright sun-sparkle core
        b'y' => [0xf9, 0xef, 0xa2, 165], // translucent warm sparkle ray

        // Far-hills atmospheric sage palette (harmonized with meadow_hills_far.png)
        b'1' => [0x60, 0xa4, 0x6b, 255], // soft distant sage shadow
        b'2' => [0x77, 0xba, 0x7b, 255], // distant hill green
        b'3' => [0x95, 0xd2, 0x88, 255], // sunlit far foliage
        b'4' => [0xbf, 0xe3, 0x93, 255], // horizon lime crest
        b'5' => [0x8c, 0x73, 0x56, 255], // distant warm wood trunk
        b'6' => [0xf7, 0xef, 0xbe, 225], // soft distant buttercream speck

        // Near-hills atmospheric emerald palette (harmonized with meadow_hills_near.png)
        b'7' => [0x26, 0x57, 0x45, 255], // deep forest-teal contour
        b'8' => [0x30, 0x69, 0x54, 255], // near-hill base emerald
        b'9' => [0x43, 0x87, 0x68, 255], // near-hill sunlit mid emerald
        b'0' => [0x5a, 0xa1, 0x78, 255], // near-hill crest highlight
        b'a' => [0x7c, 0xc2, 0x8b, 255], // warm mint treetop crown
        b'k' => [0x46, 0x63, 0x53, 255], // muted atmospheric bark
        b'q' => [0xe8, 0xee, 0xc0, 235], // muted hillside cream blossom
        b'v' => [0xe6, 0xb4, 0xa6, 230], // muted hillside dusty-rose blossom

        // Foreground meadow foliage (harmonized with meadow.png turf)
        b'd' => [0x2d, 0x63, 0x4f, 255], // muted deep moss base/underside
        b'e' => [0x3b, 0x76, 0x54, 255], // soft sage leaf outline
        b'g' => [0x4c, 0x8f, 0x62, 255], // mid meadow green
        b'G' => [0x7a, 0xb3, 0x56, 255], // sunlit grass green
        b'L' => [0xb0, 0xd6, 0x65, 255], // warm lime blade tip

        // Daisy petals & golden center
        b'c' => [0xff, 0xfe, 0xf0, 255], // warm ivory petal highlight
        b'C' => [0xf2, 0xe4, 0xb0, 255], // soft buttercream petal shade
        b'o' => [0xf2, 0xb8, 0x38, 255], // golden pollen center
        b'O' => [0xcc, 0x7d, 0x2e, 255], // soft amber pollen rim

        // Tulip / berry coral-rose ramp
        b'r' => [0xb5, 0x58, 0x58, 255], // soft berry-rose contour
        b'R' => [0xe0, 0x7b, 0x6e, 255], // warm coral-rose petal
        b'p' => [0xf7, 0xb8, 0xa2, 255], // sunlit peach-rose highlight

        // Sky-bluebell ramp
        b'b' => [0x58, 0x80, 0xab, 255], // soft slate-blue contour
        b'B' => [0x8e, 0xba, 0xe3, 255], // meadow bluebell midtone
        b'i' => [0xd4, 0xec, 0xfa, 255], // sunlit sky-blue highlight

        // Storybook mushroom terracotta & cream ramp
        b'm' => [0x8f, 0x4a, 0x3a, 255], // warm cinnamon cap contour
        b'M' => [0xd9, 0x75, 0x55, 255], // terracotta cap midtone
        b't' => [0xf2, 0xa4, 0x7e, 255], // sunlit peach cap highlight
        b's' => [0xdf, 0xc4, 0x9e, 255], // warm cream-beige stem shadow

        other => panic!("unknown beat_art palette symbol: {}", other as char),
    }
}

fn build_rgba(rows: &[&str]) -> (u16, u16, Vec<u8>) {
    let h = rows.len();
    let w = rows[0].len();
    let mut bytes = Vec::with_capacity(w * h * 4);
    for row in rows {
        debug_assert_eq!(row.len(), w, "beat_art sprite row width mismatch");
        for &b in row.as_bytes() {
            bytes.extend_from_slice(&palette(b));
        }
    }
    (w as u16, h as u16, bytes)
}

fn build_tex(rows: &[&str]) -> Texture2D {
    let (w, h, bytes) = build_rgba(rows);
    let img = Image {
        bytes,
        width: w,
        height: h,
    };
    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Nearest);
    tex
}

// ============================================================================
// Parallax Sky Props
// ============================================================================

const MINI_CLOUD_0: [&str; 10] = [
    "....................",
    "......WWWW..........",
    ".....WWWWWW..WWW....",
    "....WWWWWWWWWWWWW...",
    "..WWWWWWWWWWWWWWWW..",
    ".WWWWWWWWWWWWWWWWWW.",
    ".wwwwwwwwwwwwwwwwww.",
    "..uuuuuuuuuuuuuuuu..",
    "....................",
    "....................",
];

const MINI_CLOUD_1: [&str; 10] = [
    "......WWWW..........",
    ".....WWWWWW..WWW....",
    "....WWWWWWWWWWWWW...",
    "..WWWWWWWWWWWWWWWW..",
    ".WWWWWWWWWWWWWWWWWW.",
    ".WWWWwwwwwwwwwwWWWW.",
    "..uuuuuuuuuuuuuuuu..",
    "....................",
    "....................",
    "....................",
];

#[rustfmt::skip]
const SUN_SPARKLE_0: [&str; 7] = [
    ".......",
    ".......",
    "...y...",
    "..yYy..",
    "...y...",
    ".......",
    ".......",
];

#[rustfmt::skip]
const SUN_SPARKLE_1: [&str; 7] = [
    "...y...",
    "...Y...",
    "..yYy..",
    "yYYWYYy",
    "..yYy..",
    "...Y...",
    "...y...",
];

// ============================================================================
// Parallax Far-Hills Props (sage atmospheric palette)
// ============================================================================

const FAR_TREE_L: [&str; 16] = [
    "....44......",
    "...4433.....",
    "..433322....",
    "..4332221...",
    "...33222....",
    "..4333221...",
    ".433322221..",
    ".433222211..",
    "..3322221...",
    "..3222211...",
    "...22211....",
    "....111.....",
    ".....55.....",
    ".....55.....",
    "....1551....",
    "....1111....",
];

const FAR_TREE_C: [&str; 16] = [
    ".....44.....",
    "....4433....",
    "...433322...",
    "...4332221..",
    "....33222...",
    "...4333221..",
    "..433322221.",
    "..433222211.",
    "...3322221..",
    "...3222211..",
    "....22211...",
    ".....111....",
    ".....55.....",
    ".....55.....",
    "....1551....",
    "....1111....",
];

const FAR_TREE_R: [&str; 16] = [
    "......44....",
    ".....4433...",
    "....433322..",
    "...4332221..",
    "....33222...",
    "...4333221..",
    "...43332221.",
    "...43322211.",
    "....332221..",
    "....322211..",
    "....22211...",
    ".....111....",
    ".....55.....",
    ".....55.....",
    "....1551....",
    "....1111....",
];

const FAR_SHRUB_0: [&str; 8] = [
    "............",
    "....444.....",
    "..4433322...",
    ".436332621..",
    ".333222221..",
    "..2222211...",
    "..1111111...",
    "............",
];

const FAR_SHRUB_1: [&str; 8] = [
    "....444.....",
    "..4433322...",
    ".436332621..",
    ".433322221..",
    ".332222211..",
    "..2222211...",
    "..1111111...",
    "............",
];

// ============================================================================
// Parallax Near-Hills Props (emerald ridge palette)
// ============================================================================

const NEAR_TREE_L: [&str; 20] = [
    ".....aaa00........",
    "...aa000099.......",
    "..a0009q9988......",
    ".a00999998887.....",
    ".00999v988887.....",
    "a000999888877.....",
    "00999988888777....",
    "09999888888777....",
    ".99q988888777.....",
    ".999888888777.....",
    "..8888888777......",
    "...88887777.......",
    ".....77777........",
    ".......kk7........",
    ".......kk7........",
    ".......kk7........",
    "......8kk8........",
    ".....78kk87.......",
    ".....788887.......",
    ".....777777.......",
];

const NEAR_TREE_C: [&str; 20] = [
    "......aaa00.......",
    "....aa000099......",
    "...a0009q9988.....",
    "..a00999998887....",
    "..00999v988887....",
    ".a000999888877....",
    ".00999988888777...",
    ".09999888888777...",
    "..99q988888777....",
    "..999888888777....",
    "...8888888777.....",
    "....88887777......",
    "......77777.......",
    ".......kk7........",
    ".......kk7........",
    ".......kk7........",
    "......8kk8........",
    ".....78kk87.......",
    ".....788887.......",
    ".....777777.......",
];

const NEAR_TREE_R: [&str; 20] = [
    ".......aaa00......",
    ".....aa000099.....",
    "....a0009q9988....",
    "...a00999998887...",
    "...00999v988887...",
    "..a000999888877...",
    "..00999988888777..",
    "..09999888888777..",
    "...99q988888777...",
    "...999888888777...",
    "....8888888777....",
    ".....88887777.....",
    "......77777.......",
    ".......kk7........",
    ".......kk7........",
    ".......kk7........",
    "......8kk8........",
    ".....78kk87.......",
    ".....788887.......",
    ".....777777.......",
];

const NEAR_BUSH_0: [&str; 10] = [
    "................",
    ".....aa000......",
    "...a00999888....",
    "..009q998v887...",
    ".0999988888877..",
    ".9988888q88777..",
    ".8888888887777..",
    "..78888888777...",
    "..77777777777...",
    "................",
];

const NEAR_BUSH_1: [&str; 10] = [
    ".....aa000......",
    "...a00999888....",
    "..009q998v887...",
    ".0999988888877..",
    ".9998888q88777..",
    ".9888888888777..",
    ".8888888887777..",
    "..78888888777...",
    "..77777777777...",
    "................",
];

// ============================================================================
// Foreground Solid Meadow Turf Decorations (16px wide, soft moss/tinted contours)
// ============================================================================

const DAISY_L: [&str; 12] = [
    ".....cc.........",
    "....cCOc........",
    "...cCooCc.......",
    "....cCOc........",
    ".....CC....cc...",
    "......e...cOc...",
    "...LG..e...e....",
    "...eGL.ge.g.....",
    "....egGgeG......",
    "....dgegge......",
    "...dggddggd.....",
    "....dddddd......",
];

const DAISY_C: [&str; 12] = [
    "......cc........",
    ".....cCOc.......",
    "....cCooCc......",
    ".....cCOc.......",
    "......CC....cc..",
    ".......e...cOc..",
    "....LG.e....e...",
    "....eGLeg..g....",
    ".....egGgeG.....",
    ".....dgegge.....",
    "...dggddggd.....",
    "....dddddd......",
];

const DAISY_R: [&str; 12] = [
    ".......cc.......",
    "......cCOc......",
    ".....cCooCc.....",
    "......cCOc......",
    ".......CC....cc.",
    ".......e....cOc.",
    ".....LG.e....e..",
    ".....eGLeg..g...",
    ".....egGgeG.....",
    ".....dgegge.....",
    "...dggddggd.....",
    "....dddddd......",
];

const TULIP_L: [&str; 12] = [
    "....r.r.........",
    "...rpRpr........",
    "...rpRpr...r.r..",
    "....rRr...rpRpr.",
    ".....e.....rRr..",
    "......e.....e...",
    "...L..ge...ge...",
    "..eGL..ge.gG....",
    "...egG.geGge....",
    "....dgeggegd....",
    "...dggddggdd....",
    "....ddddddd.....",
];

const TULIP_C: [&str; 12] = [
    ".....r.r........",
    "....rpRpr.......",
    "....rpRpr...r.r.",
    ".....rRr...rpRpr",
    "......e.....rRr.",
    "......e......e..",
    "...L..ge....ge..",
    "...eGL.ge..gG...",
    "....egGge.Gge...",
    "....dgeggegd....",
    "...dggddggdd....",
    "....ddddddd.....",
];

const TULIP_R: [&str; 12] = [
    "......r.r.......",
    ".....rpRpr......",
    ".....rpRpr..r.r.",
    "......rRr..rpRpr",
    ".......e....rRr.",
    ".......e.....e..",
    "....L..ge...ge..",
    "....eGLge..gG...",
    "....egGge.Gge...",
    "....dgeggegd....",
    "...dggddggdd....",
    "....ddddddd.....",
];

const BLUEBELL_L: [&str; 12] = [
    ".....ee.........",
    "...be..e........",
    "..biBb..e.......",
    "..bBBb..ge..be..",
    "...bb....e.biBb.",
    ".........e.bBBb.",
    "....LG...ge.bb..",
    "....eGL..ge.....",
    ".....egG.geG....",
    ".....dgegge.....",
    "....dggddggd....",
    ".....dddddd.....",
];

const BLUEBELL_C: [&str; 12] = [
    "......ee........",
    "....be..e.......",
    "...biBb..e......",
    "...bBBb..ge..be.",
    "....bb....e.biBb",
    "..........e.bBBb",
    "....LG...ge..bb.",
    "....eGL..ge.....",
    ".....egG.geG....",
    ".....dgegge.....",
    "....dggddggd....",
    ".....dddddd.....",
];

const BLUEBELL_R: [&str; 12] = [
    ".......ee.......",
    ".....be..e......",
    "....biBb..e.....",
    "....bBBb..ge.be.",
    ".....bb...e.biBb",
    "..........e.bBBb",
    ".....LG..ge..bb.",
    ".....eGL.ge.....",
    ".....egG.geG....",
    ".....dgegge.....",
    "....dggddggd....",
    ".....dddddd.....",
];

const GRASS_TUFT_L: [&str; 10] = [
    "................",
    "................",
    "..L....L........",
    "..GL..LG...L....",
    "..eG..GGe.GL....",
    "...Gg.gGe.Ge....",
    "...gGggGggG.....",
    "..egggggggge....",
    "..dggggggggd....",
    "...dddddddd.....",
];

const GRASS_TUFT_C: [&str; 10] = [
    "................",
    ".......L........",
    "...L...GL...L...",
    "...GL..GGe..GL..",
    "...eG..gGe..Ge..",
    "....Gg.gGg.gG...",
    "...gGggggGggG...",
    "..egggggggge....",
    "..dggggggggd....",
    "...dddddddd.....",
];

const GRASS_TUFT_R: [&str; 10] = [
    "................",
    "................",
    "........L....L..",
    "....L...GL..LG..",
    "....LG..GGe.Ge..",
    "....eG..gGg.g...",
    "....gGggGgggG...",
    "...egggggggge...",
    "..dggggggggd....",
    "...dddddddd.....",
];

const CLOVER_BUSH_0: [&str; 11] = [
    "................",
    "................",
    "................",
    ".....eLLGe......",
    "...eGLGGLGGe....",
    "..eGLRGGGoGge...",
    ".eGGLGGGGGGgge..",
    ".egGGGoGGGRgge..",
    ".dgggggggggggd..",
    "..dggddggddgd...",
    "..ddddddddddd...",
];

const CLOVER_BUSH_1: [&str; 11] = [
    "................",
    "................",
    ".....eLLGe......",
    "...eGLGGLGGe....",
    "..eGLRGGGoGge...",
    ".eGGLGGGGGGgge..",
    ".egGGGoGGGRgge..",
    ".eggggggggggge..",
    ".dgggggggggggd..",
    "..dggddggddgd...",
    "..ddddddddddd...",
];

const MUSHROOM_L: [&str; 11] = [
    "....mmmm........",
    "...mttMcm.......",
    "..mtcMMcMm......",
    "..mMMMMMMm......",
    "...mmmmmm.......",
    ".....ccs........",
    ".....ccs........",
    "...L.ccs..L.....",
    "...GgccsgGG.....",
    "...dgddgggd.....",
    "....dddddd......",
];

const MUSHROOM_C: [&str; 11] = [
    ".....mmmm.......",
    "....mttMcm......",
    "...mtcMMcMm.....",
    "...mMMMMMMm.....",
    "....mmmmmm......",
    "......ccs.......",
    "......ccs.......",
    "...L..ccs..L....",
    "...Gg.ccsgGG....",
    "...dgddgggd.....",
    "....dddddd......",
];

const MUSHROOM_R: [&str; 11] = [
    "......mmmm......",
    ".....mttMcm.....",
    "....mtcMMcMm....",
    "....mMMMMMMm....",
    ".....mmmmmm.....",
    "......ccs.......",
    "......ccs.......",
    "....L.ccs..L....",
    "...Gg.ccsgGG....",
    "...dgddgggd.....",
    "....dddddd......",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::load_embedded;
    use std::collections::BTreeSet;

    #[test]
    fn all_beat_art_sprites_have_valid_dimensions_and_soft_contours() {
        let all_sprites: &[(&str, &[&str])] = &[
            ("MINI_CLOUD_0", &MINI_CLOUD_0),
            ("MINI_CLOUD_1", &MINI_CLOUD_1),
            ("SUN_SPARKLE_0", &SUN_SPARKLE_0),
            ("SUN_SPARKLE_1", &SUN_SPARKLE_1),
            ("FAR_TREE_L", &FAR_TREE_L),
            ("FAR_TREE_C", &FAR_TREE_C),
            ("FAR_TREE_R", &FAR_TREE_R),
            ("FAR_SHRUB_0", &FAR_SHRUB_0),
            ("FAR_SHRUB_1", &FAR_SHRUB_1),
            ("NEAR_TREE_L", &NEAR_TREE_L),
            ("NEAR_TREE_C", &NEAR_TREE_C),
            ("NEAR_TREE_R", &NEAR_TREE_R),
            ("NEAR_BUSH_0", &NEAR_BUSH_0),
            ("NEAR_BUSH_1", &NEAR_BUSH_1),
            ("DAISY_L", &DAISY_L),
            ("DAISY_C", &DAISY_C),
            ("DAISY_R", &DAISY_R),
            ("TULIP_L", &TULIP_L),
            ("TULIP_C", &TULIP_C),
            ("TULIP_R", &TULIP_R),
            ("BLUEBELL_L", &BLUEBELL_L),
            ("BLUEBELL_C", &BLUEBELL_C),
            ("BLUEBELL_R", &BLUEBELL_R),
            ("GRASS_TUFT_L", &GRASS_TUFT_L),
            ("GRASS_TUFT_C", &GRASS_TUFT_C),
            ("GRASS_TUFT_R", &GRASS_TUFT_R),
            ("CLOVER_BUSH_0", &CLOVER_BUSH_0),
            ("CLOVER_BUSH_1", &CLOVER_BUSH_1),
            ("MUSHROOM_L", &MUSHROOM_L),
            ("MUSHROOM_C", &MUSHROOM_C),
            ("MUSHROOM_R", &MUSHROOM_R),
        ];
        for &(name, rows) in all_sprites {
            let (w, h, bytes) = build_rgba(rows);
            assert!(w > 0 && h > 0, "{name} non-empty");
            assert_eq!(bytes.len(), usize::from(w) * usize::from(h) * 4);
            // Enforce soft tonal contours: no opaque pure-black pixels.
            for px in bytes.as_chunks::<4>().0 {
                assert!(
                    !(px[3] > 0 && px[0] == 0 && px[1] == 0 && px[2] == 0),
                    "{name} should not contain pure black pixels"
                );
            }
        }
    }

    #[test]
    fn sway_and_pop_curves_align_with_beat_downbeats() {
        let inactive = BeatState::default();
        assert_eq!(beat_sway_frame(inactive), 1);
        assert_eq!(beat_pop_y(inactive), 0.0);

        let beat1_hit = BeatState {
            active: true,
            beat_phase: 0.05,
            beat_index: 0,
            bar_beat: 0,
            pulse: 0.95_f32.powi(3),
            bar_pulse: 0.95_f32.powi(3),
            sway: 0.98,
        };
        assert_eq!(beat_sway_frame(beat1_hit), 2);
        assert_eq!(beat_pop_y(beat1_hit), -1.0);

        let late_beat = BeatState {
            active: true,
            beat_phase: 0.80,
            beat_index: 0,
            bar_beat: 0,
            pulse: 0.20_f32.powi(3),
            bar_pulse: 0.20_f32.powi(3),
            sway: -0.80,
        };
        assert_eq!(beat_sway_frame(late_beat), 1);
        assert_eq!(beat_pop_y(late_beat), 0.0);

        let beat2_hit = BeatState {
            active: true,
            beat_phase: 0.05,
            beat_index: 1,
            bar_beat: 1,
            pulse: 0.95_f32.powi(3),
            bar_pulse: 0.0,
            sway: -0.98,
        };
        assert_eq!(beat_sway_frame(beat2_hit), 0);
        assert_eq!(beat_pop_y(beat2_hit), -1.0);
    }

    #[test]
    fn meadow_ground_decorations_spawn_only_on_clear_solid_meadow_turf() {
        let loaded = load_embedded();
        let entities = include_str!("../../../content/entities.ron");
        let w = 96;
        let mut row_above = ".".repeat(w);
        row_above.replace_range(2..3, "P");
        row_above.replace_range(12..15, "ooo");
        row_above.replace_range(24..25, "w");
        let solid = "#".repeat(w);

        let meadow_ron = format!(
            "(id: \"synth-meadow\", name: \"Synth Meadow\", theme: Meadow, legend: {{ 'w': \"walker\" }}, rows: [\"{}\", \"{row_above}\", \"{solid}\", \"{solid}\"])",
            ".".repeat(w)
        );
        let meadow =
            std::sync::Arc::new(superluna_core::Level::parse(&meadow_ron, entities).unwrap());
        let game = Game::new(meadow.clone(), loaded.feel.clone(), 0, &loaded.scripts);
        let mut kinds = BTreeSet::new();
        let mut count = 0;
        for r in 0..meadow.height {
            for c in 0..meadow.width {
                if let Some(kind) = meadow_ground_deco_at(&game, c, r) {
                    count += 1;
                    kinds.insert(format!("{kind:?}"));
                    assert_eq!(meadow.tile(c, r), Tile::Solid);
                    assert_eq!(meadow.tile(c, r - 1), Tile::Empty);
                    assert!(
                        !meadow
                            .coins
                            .iter()
                            .any(|coin| coin.x == c && coin.y == r - 1)
                    );
                    assert!(
                        !meadow
                            .spawns
                            .iter()
                            .any(|sp| sp.col == c && sp.row == r - 1)
                    );
                }
            }
        }
        assert!(count >= 15, "synthetic meadow should spawn lively props");
        assert!(
            kinds.len() >= 4,
            "synthetic meadow should display varied props (got {kinds:?})"
        );

        // Twilight levels must never spawn meadow wildflowers.
        let twilight_ron = format!(
            "(id: \"synth-twilight\", name: \"Synth Twilight\", theme: Twilight, legend: {{ 'w': \"walker\" }}, rows: [\"{}\", \"{row_above}\", \"{solid}\", \"{solid}\"])",
            ".".repeat(w)
        );
        let twilight =
            std::sync::Arc::new(superluna_core::Level::parse(&twilight_ron, entities).unwrap());
        let game = Game::new(twilight.clone(), loaded.feel.clone(), 0, &loaded.scripts);
        for r in 0..twilight.height {
            for c in 0..twilight.width {
                assert_eq!(meadow_ground_deco_at(&game, c, r), None);
            }
        }
    }
}
