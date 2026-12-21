//! Overworld (world map) renderer, visual effects, synthesized SFX, and in-level pause menu.

use macroquad::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use superluna_core::{
    EXIT_NORMAL, EXIT_SECRET, Level, MapDir, MapEdge, NodeKind, OverworldState, OverworldTile,
    PathStyle, SCREEN_H, SCREEN_W, SUB, TILE_PX, UnlockCondition, WorldMap, WorldProgress,
    WorldTheme, sample_polyline_sub,
};

use crate::font::PixelFont;
use crate::overworld_art::{BakedWorldCanvas, bake_world_canvas, sample_smooth_spline};
use crate::{Art, HUD_LIGHT, HUD_SHADOW, draw_hud_text, pcm_to_wav};

/// Cached GPU texture and live-animation anchor points baked once per loaded `WorldMap`.
pub struct CachedWorldMap {
    pub texture: Texture2D,
    pub baked: BakedWorldCanvas,
}

impl CachedWorldMap {
    pub fn build(world: &WorldMap) -> Self {
        let baked = bake_world_canvas(world);
        let texture = Texture2D::from_rgba8(baked.width as u16, baked.height as u16, &baked.rgba);
        texture.set_filter(FilterMode::Nearest);
        Self { texture, baked }
    }
}

pub fn build_world_caches(
    worlds: &BTreeMap<String, Arc<WorldMap>>,
) -> BTreeMap<String, CachedWorldMap> {
    worlds
        .iter()
        .map(|(id, w)| (id.clone(), CachedWorldMap::build(w)))
        .collect()
}

pub const MAP_SFX_VOLUME: f32 = 0.36;
pub const SECRET_SHRINE_SFX_VOLUME: f32 = 0.56;

/// Synthesize a soft percussive wood-block step pip when starting a map walk.
pub fn synthesize_map_step_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.075;
    let total = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(total);
    for i in 0..total {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * 48.0).exp();
        let freq = 420.0 + 180.0 * (1.0 - (t / DURATION_SECS).min(1.0));
        let s = (std::f32::consts::TAU * freq * t).sin() * env * 0.45;
        pcm.push((s.clamp(-1.0, 1.0) * 32_767.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a cheerful 2-note chime when entering a level from the map.
pub fn synthesize_map_enter_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.28;
    let total = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(total);
    let notes = [(0.00_f32, 587.33_f32), (0.075, 880.00)];
    for i in 0..total {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut mix = 0.0_f32;
        for &(start, freq) in &notes {
            if t >= start {
                let nt = t - start;
                let env = (nt / 0.006).min(1.0) * (-nt * 12.0).exp();
                let p1 = (std::f32::consts::TAU * freq * nt).sin();
                let p2 = (std::f32::consts::TAU * freq * 2.0 * nt).sin() * 0.24;
                mix += (p1 + p2) * env * 0.36;
            }
        }
        pcm.push((mix.clamp(-1.0, 1.0) * 32_767.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a rising golden arpeggio when a new overworld path reveals itself.
pub fn synthesize_map_reveal_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.56;
    let total = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(total);
    let notes = [
        (0.00_f32, 523.25_f32),
        (0.08, 659.25),
        (0.16, 783.99),
        (0.24, 1046.50),
    ];
    for i in 0..total {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut mix = 0.0_f32;
        for &(start, freq) in &notes {
            if t >= start {
                let nt = t - start;
                let env = (nt / 0.008).min(1.0) * (-nt * 8.5).exp();
                let s = (std::f32::consts::TAU * freq * nt).sin()
                    + 0.28 * (std::f32::consts::TAU * freq * 2.0 * nt).sin();
                mix += s * env * 0.28;
            }
        }
        pcm.push((mix.clamp(-1.0, 1.0) * 32_767.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a gentle muted double-bump when touching a locked Moon Coin gate.
pub fn synthesize_map_locked_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.22;
    let total = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(total);
    for i in 0..total {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut mix = 0.0_f32;
        for &(start, freq) in &[(0.0_f32, 220.0_f32), (0.09, 174.61)] {
            if t >= start {
                let nt = t - start;
                let env = (nt / 0.004).min(1.0) * (-nt * 28.0).exp();
                let tri = ((nt * freq).fract() * 4.0 - 2.0).abs() - 1.0;
                mix += tri * env * 0.38;
            }
        }
        pcm.push((mix.clamp(-1.0, 1.0) * 32_767.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a shimmering lunar warp sound when travelling between worlds.
pub fn synthesize_map_warp_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.48;
    let total = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(total);
    for i in 0..total {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = (t / DURATION_SECS).min(1.0);
        let env = (u / 0.12).min(1.0) * (1.0 - u).powf(0.75);
        let f1 = 330.0 + 380.0 * u;
        let f2 = 495.0 + 570.0 * u;
        let s = (std::f32::consts::TAU * f1 * t).sin() * 0.34
            + (std::f32::consts::TAU * f2 * t).sin() * 0.24
            + (std::f32::consts::TAU * (f2 * 1.5) * t).sin() * 0.12;
        pcm.push(((s * env).clamp(-1.0, 1.0) * 32_767.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a luminous crystalline crescent-shrine fanfare for clearing a Secret Exit (`S`).
pub fn synthesize_secret_shrine_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 1.65;
    let total = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(total);
    // Mystical E-major / Lydian lunar arpeggio
    let notes = [
        (0.00_f32, 0.55_f32, 523.25_f32, 0.32_f32), // C5
        (0.11, 0.55, 659.25, 0.30),                 // E5
        (0.22, 0.55, 783.99, 0.30),                 // G5
        (0.33, 0.65, 987.77, 0.32),                 // B5
        (0.46, 0.90, 1174.66, 0.34),                // D6
        (0.62, 1.00, 1567.98, 0.36),                // G6 shimmer
    ];
    for i in 0..total {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut mix = 0.0_f32;
        for &(start, dur, freq, gain) in &notes {
            if t >= start && t <= start + dur {
                let nt = t - start;
                let attack = (nt / 0.01).min(1.0);
                let decay = (-nt * 3.8).exp();
                let s1 = (std::f32::consts::TAU * freq * nt).sin();
                let s2 = (std::f32::consts::TAU * freq * 2.0 * nt).sin() * 0.28;
                let s3 = (std::f32::consts::TAU * freq * 3.01 * nt).sin() * 0.10;
                mix += (s1 + s2 + s3) * attack * decay * gain;
            }
        }
        pcm.push((mix.clamp(-1.0, 1.0) * 32_767.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

#[derive(Clone, Debug)]
struct MapSparkle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: u8,
    max_life: u8,
    color: Color,
}

#[derive(Default)]
pub struct OverworldFx {
    sparkles: Vec<MapSparkle>,
    pub notice: String,
    pub notice_ticks: u16,
    pub world_banner_ticks: u16,
}

impl OverworldFx {
    pub fn new() -> Self {
        Self {
            sparkles: Vec::new(),
            notice: String::new(),
            notice_ticks: 0,
            world_banner_ticks: 110,
        }
    }

    pub fn show_notice(&mut self, msg: impl Into<String>, ticks: u16) {
        self.notice = msg.into();
        self.notice_ticks = ticks;
    }

    pub fn show_world_banner(&mut self) {
        self.world_banner_ticks = 110;
    }

    pub fn step(&mut self, state: &OverworldState) {
        if self.notice_ticks > 0 {
            self.notice_ticks -= 1;
        }
        if self.world_banner_ticks > 0 {
            self.world_banner_ticks -= 1;
        }
        // Subtle footstep dust while walking
        if state.walking.is_some() && state.frame.is_multiple_of(8) {
            let fx = state.pos_x as f32 / SUB as f32;
            let fy = state.pos_y as f32 / SUB as f32;
            self.sparkles.push(MapSparkle {
                x: fx,
                y: fy + 3.0,
                vx: -state.facing as f32 * 0.25,
                vy: -0.25,
                life: 16,
                max_life: 16,
                color: Color::new(0.96, 0.93, 0.80, 0.85),
            });
        }
        // Sparkles at the growing tip of a revealing path
        if let Some(rev) = &state.revealing
            && rev.pause_frames == 0
            && state.frame.is_multiple_of(3)
            && let Some((rx, ry)) = sample_polyline_sub(&rev.points_px, rev.dist_sub)
        {
            let x = rx as f32 / SUB as f32;
            let y = ry as f32 / SUB as f32;
            let side = if state.frame.is_multiple_of(6) {
                1.0
            } else {
                -1.0
            };
            self.sparkles.push(MapSparkle {
                x,
                y,
                vx: side * 0.45,
                vy: -0.7,
                life: 24,
                max_life: 24,
                color: if side > 0.0 {
                    Color::new(1.0, 0.92, 0.45, 1.0)
                } else {
                    Color::new(0.84, 0.88, 1.0, 1.0)
                },
            });
        }
        for s in &mut self.sparkles {
            s.x += s.vx;
            s.y += s.vy;
            s.vy += 0.025;
            s.life = s.life.saturating_sub(1);
        }
        self.sparkles.retain(|s| s.life > 0);
    }

    pub fn spawn_burst(&mut self, x: f32, y: f32, lunar: bool) {
        const DIRS: [(f32, f32); 8] = [
            (-1.2, -1.0),
            (1.2, -1.0),
            (-1.5, 0.0),
            (1.5, 0.0),
            (-0.9, 0.9),
            (0.9, 0.9),
            (0.0, -1.4),
            (0.0, 1.1),
        ];
        for (i, &(vx, vy)) in DIRS.iter().enumerate() {
            let color = if lunar {
                if i % 2 == 0 {
                    Color::new(0.76, 0.86, 1.0, 1.0)
                } else {
                    Color::new(0.84, 0.72, 1.0, 1.0)
                }
            } else if i % 2 == 0 {
                Color::new(1.0, 0.92, 0.46, 1.0)
            } else {
                Color::new(1.0, 0.98, 0.88, 1.0)
            };
            self.sparkles.push(MapSparkle {
                x,
                y,
                vx,
                vy,
                life: 22,
                max_life: 22,
                color,
            });
        }
    }
}

/// In-level pause menu (`Esc` or gamepad `Start` while playing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseChoice {
    Resume,
    Restart,
    WorldMap,
}

#[derive(Clone, Debug)]
pub struct PauseMenu {
    pub open: bool,
    pub selected: usize,
}

impl Default for PauseMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl PauseMenu {
    pub const ITEMS: [(PauseChoice, &'static str); 3] = [
        (PauseChoice::Resume, "Resume"),
        (PauseChoice::Restart, "Restart Level"),
        (PauseChoice::WorldMap, "World Map"),
    ];

    pub fn new() -> Self {
        Self {
            open: false,
            selected: 0,
        }
    }

    pub fn open_menu(&mut self) {
        self.open = true;
        self.selected = 0;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn move_cursor(&mut self, delta: i32) {
        let len = Self::ITEMS.len() as i32;
        self.selected = (self.selected as i32 + delta).rem_euclid(len) as usize;
    }

    pub fn current_choice(&self) -> PauseChoice {
        Self::ITEMS[self.selected].0
    }
}

pub fn draw_pause_menu(menu: &PauseMenu, level_name: &str, font: &PixelFont) {
    if !menu.open {
        return;
    }
    draw_rectangle(
        0.0,
        0.0,
        SCREEN_W as f32,
        SCREEN_H as f32,
        Color::new(0.06, 0.08, 0.14, 0.56),
    );
    let bw = 152.0;
    let bh = 90.0;
    let bx = ((SCREEN_W as f32 - bw) * 0.5).floor();
    let by = ((SCREEN_H as f32 - bh) * 0.5).floor();
    draw_rectangle(bx, by, bw, bh, Color::new(0.11, 0.15, 0.23, 0.94));
    draw_rectangle_lines(bx, by, bw, bh, 1.0, Color::new(0.96, 0.86, 0.52, 0.95));

    let (title_w, _) = font.measure_text("PAUSED", 2);
    let title_x = (bx + (bw - title_w) * 0.5).floor();
    draw_hud_text(font, "PAUSED", title_x, by + 8.0, 2);

    let (name_w, _) = font.measure_text(level_name, 1);
    let name_x = (bx + (bw - name_w) * 0.5).floor();
    font.draw_text_shadowed(
        level_name,
        name_x,
        by + 26.0,
        1,
        Color::new(0.78, 0.86, 0.96, 0.95),
        HUD_SHADOW,
    );
    draw_rectangle(
        bx + 12.0,
        by + 36.0,
        bw - 24.0,
        1.0,
        Color::new(0.96, 0.86, 0.52, 0.35),
    );

    for (i, &(_, label)) in PauseMenu::ITEMS.iter().enumerate() {
        let row_y = by + 40.0 + i as f32 * 15.0;
        let text_y = row_y + 3.0;
        let selected = i == menu.selected;
        if selected {
            draw_rectangle(
                bx + 10.0,
                row_y,
                bw - 20.0,
                13.0,
                Color::new(0.28, 0.38, 0.54, 0.85),
            );
            draw_hud_text(font, ">", bx + 15.0, text_y, 1);
        }
        draw_hud_text(font, label, bx + 25.0, text_y, 1);
    }
}

fn draw_ow_tile(art: &Art, tx: i32, ty: i32, x: f32, y: f32) {
    let t = TILE_PX as f32;
    draw_texture_ex(
        &art.overworld,
        x,
        y,
        WHITE,
        DrawTextureParams {
            source: Some(Rect::new(tx as f32 * t, ty as f32 * t, t, t)),
            ..Default::default()
        },
    );
}

fn draw_edge_path(
    world: &WorldMap,
    edge: &MapEdge,
    permille: u32,
    locked_preview: bool,
    cx: f32,
    cy: f32,
    frame: u64,
) {
    let raw_pts = world.edge_points_px(edge);
    let spline = sample_smooth_spline(&raw_pts, 14);
    if spline.len() < 2 {
        return;
    }
    let max_idx = if locked_preview {
        spline.len()
    } else {
        ((spline.len() as u64 * u64::from(permille)) / 1000).max(1) as usize
    };
    let slice = &spline[..max_idx.min(spline.len())];

    let (verge, outline, fill, pebble) = if locked_preview {
        (
            Color::new(0.10, 0.12, 0.24, 0.28),
            Color::new(0.22, 0.24, 0.40, 0.42),
            Color::new(0.46, 0.50, 0.72, 0.36),
            Color::new(0.76, 0.82, 0.96, 0.42),
        )
    } else {
        match edge.style {
            PathStyle::Dirt => (
                Color::new(0.16, 0.30, 0.16, 0.42),
                Color::new(0.36, 0.23, 0.14, 1.0),
                Color::new(0.87, 0.75, 0.53, 1.0),
                Color::new(0.97, 0.91, 0.73, 1.0),
            ),
            PathStyle::Secret => (
                Color::new(0.24, 0.14, 0.26, 0.45),
                Color::new(0.42, 0.18, 0.26, 1.0),
                Color::new(0.96, 0.78, 0.54, 1.0),
                Color::new(1.0, 0.94, 0.76, 1.0),
            ),
            PathStyle::MoonBridge => (
                Color::new(0.08, 0.12, 0.26, 0.48),
                Color::new(0.18, 0.22, 0.40, 1.0),
                Color::new(0.60, 0.76, 0.96, 1.0),
                Color::new(0.90, 0.96, 1.0, 1.0),
            ),
        }
    };

    // Pass 1: Soft grass-verge ambient shadow beneath road
    for &(px, py) in slice {
        let x = (px - cx).round();
        let y = (py - cy).round();
        draw_circle(x, y + 1.0, 4.3, verge);
    }
    // Pass 2: Warm earthy / stone curb outline
    for &(px, py) in slice {
        let x = (px - cx).round();
        let y = (py - cy).round();
        draw_circle(x, y, 3.3, outline);
    }
    // Pass 3: Sunlit smooth road surface
    for &(px, py) in slice {
        let x = (px - cx).round();
        let y = (py - cy).round();
        draw_circle(x, y, 2.2, fill);
    }
    // Pass 4: Organic highlight pebbles / lunar stone glints spaced along the curve
    for (i, &(px, py)) in slice.iter().enumerate() {
        if i % 3 != 0 {
            continue;
        }
        let x = (px - cx).round();
        let y = (py - cy).round();
        if edge.style == PathStyle::MoonBridge && !locked_preview {
            let twinkle = (frame / 16 + i as u64).is_multiple_of(4);
            let col = if twinkle { WHITE } else { pebble };
            draw_rectangle(x - 1.0, y - 1.0, 2.0, 1.0, col);
        } else {
            let oy = if i % 6 == 0 { -1.0 } else { 0.0 };
            draw_rectangle(x - 1.0, y + oy, 2.0, 1.0, pebble);
        }
    }
}

/// Draw the complete high-fidelity organic overworld map, curved roads, gates, nodes, mini fox,
/// living atmosphere, and HUD.
#[allow(clippy::too_many_arguments)]
pub fn draw_overworld(
    world: &WorldMap,
    cached: Option<&CachedWorldMap>,
    state: &OverworldState,
    progress: &WorldProgress,
    levels: &BTreeMap<String, Arc<Level>>,
    art: &Art,
    fx: &OverworldFx,
    has_pad: bool,
) {
    let bg = match world.theme {
        WorldTheme::Meadow => Color::new(0.15, 0.42, 0.70, 1.0),
        WorldTheme::Twilight => Color::new(0.07, 0.11, 0.26, 1.0),
    };
    clear_background(bg);

    let cx = state.cam_x.div_euclid(SUB) as f32;
    let cy = state.cam_y.div_euclid(SUB) as f32;

    // 1. Baked organic 16-bit pixel-art world canvas (zero visible tile seams!)
    if let Some(cache) = cached {
        draw_texture(&cache.texture, -cx, -cy, WHITE);

        // Live animated coastal foam ripples & gentle water glints
        let foam_phase = (state.frame / 18) as i32;
        let foam_col = match world.theme {
            WorldTheme::Meadow => Color::new(0.86, 0.97, 1.0, 0.85),
            WorldTheme::Twilight => Color::new(0.68, 0.84, 1.0, 0.75),
        };
        for &(sx, sy) in &cache.baked.shore_foam {
            let wave = (i32::from(sx) / 4 + i32::from(sy) / 4 + foam_phase).rem_euclid(6);
            if wave < 2 {
                let x = f32::from(sx) - cx;
                let y = f32::from(sy) - cy;
                if x >= -2.0 && y >= -2.0 && x < SCREEN_W as f32 + 2.0 && y < SCREEN_H as f32 + 2.0
                {
                    draw_rectangle(x, y, 2.0, 1.0, foam_col);
                }
            }
        }
        let glint_col = match world.theme {
            WorldTheme::Meadow => Color::new(0.76, 0.94, 1.0, 0.72),
            WorldTheme::Twilight => Color::new(0.58, 0.76, 1.0, 0.65),
        };
        for (i, &(gx, gy)) in cache.baked.water_glints.iter().enumerate() {
            let phase = (state.frame / 14 + i as u64) % 9;
            if phase < 2 {
                let x = f32::from(gx) - cx + (phase as f32);
                let y = f32::from(gy) - cy;
                if x >= -4.0 && y >= -2.0 && x < SCREEN_W as f32 + 4.0 && y < SCREEN_H as f32 + 2.0
                {
                    draw_rectangle(x, y, 3.0, 1.0, glint_col);
                }
            }
        }
        // Subtle wildflower breeze shimmer
        for (i, &(fx_px, fy_px, _var)) in cache.baked.flowers.iter().enumerate() {
            if (state.frame / 22 + i as u64).is_multiple_of(11) {
                let x = f32::from(fx_px) - cx;
                let y = f32::from(fy_px) - cy;
                if x >= 0.0 && y >= 0.0 && x < SCREEN_W as f32 && y < SCREEN_H as f32 {
                    draw_rectangle(x, y - 1.0, 1.0, 1.0, Color::new(1.0, 1.0, 0.92, 0.78));
                }
            }
        }
    }

    // 2. Smooth spline-curved roads & Moon Coin gates
    for edge in &world.edges {
        let permille = state.edge_reveal_permille(world, edge, progress);
        if permille > 0 {
            draw_edge_path(world, edge, permille, false, cx, cy, state.frame);
        } else if edge.unlock.is_visible_when_locked() {
            draw_edge_path(world, edge, 0, true, cx, cy, state.frame);
        }

        // Draw Moon Coin gate emblem at midpoint of any MoonCoins-gated edge
        if let UnlockCondition::MoonCoins(required) = edge.unlock {
            let (mx, my) = world.edge_midpoint_px(edge);
            let unlocked = edge.unlock.is_satisfied(progress)
                && progress.is_edge_revealed(&world.id, &edge.id);
            let shake = if state.gate_bump_timer > 0
                && state.gate_bump_edge.as_deref() == Some(edge.id.as_str())
            {
                if state.gate_bump_timer % 4 < 2 {
                    -1.5
                } else {
                    1.5
                }
            } else {
                0.0
            };
            let gx = mx as f32 - 8.0 - cx + shake;
            let gy = my as f32 - 8.0 - cy;
            draw_circle(gx + 8.0, gy + 12.0, 7.0, Color::new(0.06, 0.08, 0.16, 0.35));
            draw_ow_tile(art, if unlocked { 11 } else { 10 }, 2, gx, gy);
            if !unlocked {
                let have = progress.total_moon_coins();
                let tag = format!("{have}/{required}");
                let (tag_w, _) = art.font.measure_text(&tag, 1);
                let pw = (tag_w + 8.0).max(22.0);
                let ph = 12.0;
                let bx = (gx + 8.0 - pw * 0.5).floor();
                let by = (gy - ph).floor();
                draw_rectangle(bx, by, pw, ph, Color::new(0.10, 0.11, 0.22, 0.90));
                draw_rectangle_lines(bx, by, pw, ph, 1.0, Color::new(0.96, 0.84, 0.42, 0.92));
                let tx = (bx + (pw - tag_w) * 0.5).floor();
                art.font.draw_text_shadowed(
                    &tag,
                    tx,
                    by + 2.0,
                    1,
                    Color::new(1.0, 0.94, 0.66, 1.0),
                    HUD_SHADOW,
                );
            }
        }
    }

    // 3. Elevated 16-bit Node Medallions, Pennant Flags & Warp Shrines
    let warp_frame = ((state.frame / 18) % 2) as i32;
    for node in &world.nodes {
        let (nx, ny) = node.center_px();
        let x = nx as f32 - 8.0 - cx;
        let y = ny as f32 - 8.0 - cy;
        let is_current = node.id == state.current_node && state.walking.is_none();

        match &node.kind {
            NodeKind::Marker => {
                if world.tile(node.x, node.y) != OverworldTile::Camp {
                    draw_circle(x + 8.0, y + 10.5, 6.2, Color::new(0.08, 0.12, 0.16, 0.34));
                    draw_ow_tile(art, 2, 2, x, y);
                }
            }
            NodeKind::Level {
                level_id,
                has_secret_exit,
            } => {
                // Grounded stone collar + drop shadow under every level pad
                draw_circle(x + 8.0, y + 10.5, 6.8, Color::new(0.08, 0.12, 0.16, 0.38));
                let normal_cleared = progress.has_cleared_exit(level_id, EXIT_NORMAL);
                let secret_cleared = progress.has_cleared_exit(level_id, EXIT_SECRET);
                let tx = if *has_secret_exit {
                    if normal_cleared && secret_cleared {
                        7
                    } else if normal_cleared || secret_cleared {
                        6
                    } else {
                        5
                    }
                } else if normal_cleared || secret_cleared {
                    4
                } else {
                    3
                };
                draw_ow_tile(art, tx, 2, x, y);

                // Cute animated miniature pennant flag beside cleared stages!
                if normal_cleared || secret_cleared {
                    let fx_p = x + 13.0;
                    let fy_p = y - 3.0;
                    let flutter = if (state.frame / 12).is_multiple_of(2) {
                        0.0
                    } else {
                        1.0
                    };
                    draw_rectangle(fx_p, fy_p, 1.0, 9.0, Color::new(0.95, 0.90, 0.72, 1.0));
                    let flag_col = if secret_cleared {
                        Color::new(0.84, 0.64, 1.0, 1.0)
                    } else {
                        Color::new(0.98, 0.80, 0.30, 1.0)
                    };
                    draw_rectangle(fx_p + 1.0, fy_p, 4.0, 3.0, flag_col);
                    draw_rectangle(fx_p + 5.0, fy_p + flutter, 2.0, 2.0, flag_col);
                }

                // Floating golden star pip above nodes where every Moon Coin has been collected.
                if let Some(lvl) = levels.get(level_id) {
                    let total_mc = lvl.moon_coin_count();
                    if total_mc > 0
                        && progress
                            .level_moon_coins(level_id, total_mc)
                            .iter()
                            .all(|&b| b)
                    {
                        let bob = ((state.frame as f32 * 0.08).sin() * 1.2).round();
                        draw_rectangle(
                            x + 6.0,
                            y - 2.0 + bob,
                            4.0,
                            4.0,
                            Color::new(1.0, 0.92, 0.44, 1.0),
                        );
                        draw_rectangle(
                            x + 7.0,
                            y - 1.0 + bob,
                            2.0,
                            2.0,
                            Color::new(1.0, 1.0, 0.94, 1.0),
                        );
                    }
                }
            }
            NodeKind::Warp { .. } => {
                // Soft lunar aura beneath warp shrine
                let pulse = 7.5 + (state.frame as f32 * 0.08).sin() * 1.5;
                draw_circle(x + 8.0, y + 7.0, pulse, Color::new(0.54, 0.80, 1.0, 0.22));
                draw_ow_tile(art, 8 + warp_frame, 2, x, y - 2.0);
            }
        }

        // Crisp glowing target ring under the currently selected node
        if is_current {
            let pulse_a = 0.55 + 0.35 * (state.frame as f32 * 0.14).sin().abs();
            draw_circle_lines(
                x + 8.0,
                y + 8.0,
                8.2,
                1.0,
                Color::new(1.0, 0.96, 0.72, pulse_a),
            );
        }
    }

    // 4. Mini fox on the map
    let fox_x = (state.pos_x as f32 / SUB as f32 - cx).round();
    let fox_y = (state.pos_y as f32 / SUB as f32 - cy).round();
    draw_ellipse(
        fox_x,
        fox_y + 2.0,
        5.0,
        2.2,
        0.0,
        Color::new(0.08, 0.12, 0.16, 0.42),
    );
    let fox_frame = if state.walking.is_some() {
        2.0 + ((state.frame / 7) % 2) as f32
    } else {
        ((state.frame / 24) % 2) as f32
    };
    draw_texture_ex(
        &art.fox_map,
        fox_x - 8.0,
        fox_y - 12.0,
        WHITE,
        DrawTextureParams {
            source: Some(Rect::new(fox_frame * 16.0, 0.0, 16.0, 16.0)),
            flip_x: state.facing < 0,
            ..Default::default()
        },
    );

    // 5. Living Atmosphere: Chimney smoke, drifting cloud shadows, fireflies & reveal sparkles!
    if let Some(cache) = cached {
        for &(ch_x, ch_y) in &cache.baked.chimneys {
            for puff in 0..3 {
                let cycle = ((state.frame as f32 * 0.015) + puff as f32 * 0.333) % 1.0;
                let px = ch_x - cx + (cycle * 5.5) + (cycle * 6.0).sin() * 1.4;
                let py = ch_y - cy - cycle * 11.0;
                let alpha = (1.0 - cycle) * 0.65;
                let rad = 1.4 + cycle * 1.8;
                draw_circle(px, py, rad, Color::new(0.98, 0.96, 0.90, alpha));
            }
        }
    }

    if world.theme == WorldTheme::Meadow {
        // Gentle translucent drifting cloud shadows sweeping lazily across the sunlit island
        let span_w = SCREEN_W as f32 + 140.0;
        for i in 0..3 {
            let drift = (state.frame as f32 * 0.16 + i as f32 * 138.0) % span_w - 70.0;
            let cy_c = 42.0 + i as f32 * 56.0 + (state.frame as f32 * 0.008 + i as f32).sin() * 8.0;
            let col = Color::new(0.08, 0.18, 0.24, 0.10);
            draw_ellipse(drift, cy_c, 34.0, 14.0, 0.0, col);
            draw_ellipse(drift + 18.0, cy_c + 4.0, 22.0, 10.0, 0.0, col);
        }
    } else {
        // Moonlit Ridge: gentle fireflies / starlight motes floating over the twilight plateau
        for i in 0..12 {
            let t = state.frame as f32 * 0.02 + i as f32 * 1.7;
            let mx = ((i as f32 * 47.0 + t * 7.5) % SCREEN_W as f32).floor();
            let my = ((i as f32 * 31.0 + (t * 1.3).sin() * 14.0 + 22.0) % (SCREEN_H as f32 - 36.0))
                .floor();
            let pulse = 0.35 + 0.50 * (t * 2.2).sin().abs();
            draw_rectangle(mx, my, 2.0, 2.0, Color::new(0.76, 0.90, 1.0, pulse));
        }
    }

    for s in &fx.sparkles {
        let a = (s.life as f32 / s.max_life as f32).clamp(0.0, 1.0);
        let c = Color::new(s.color.r, s.color.g, s.color.b, s.color.a * a);
        draw_rectangle((s.x - cx).round(), (s.y - cy).round(), 2.0, 2.0, c);
    }

    // 6. Top HUD: World name pill + total Moon Coins counter
    let panel_bg = match world.theme {
        WorldTheme::Meadow => Color::new(0.11, 0.17, 0.20, 0.84),
        WorldTheme::Twilight => Color::new(0.09, 0.10, 0.22, 0.88),
    };
    let panel_border = match world.theme {
        WorldTheme::Meadow => Color::new(0.95, 0.86, 0.54, 0.88),
        WorldTheme::Twilight => Color::new(0.74, 0.82, 1.0, 0.88),
    };

    // World title pill (top-left)
    let (world_w, _) = art.font.measure_text(&world.name, 1);
    let title_w = (world_w + 14.0).clamp(64.0, 160.0);
    draw_rectangle(4.0, 4.0, title_w, 16.0, panel_bg);
    draw_rectangle_lines(4.0, 4.0, title_w, 16.0, 1.0, panel_border);
    let title_x = (4.0 + (title_w - world_w) * 0.5).floor();
    draw_hud_text(&art.font, &world.name, title_x, 8.0, 1);

    // Total Moon Coins counter (top-right)
    let total_mc = progress.total_moon_coins();
    let mc_text = format!("x{total_mc}");
    let (mc_w, _) = art.font.measure_text(&mc_text, 1);
    let mc_box_w = (20.0 + mc_w + 6.0).max(38.0);
    let mc_box_x = (SCREEN_W as f32 - mc_box_w - 4.0).floor();
    draw_rectangle(mc_box_x, 4.0, mc_box_w, 16.0, panel_bg);
    draw_rectangle_lines(mc_box_x, 4.0, mc_box_w, 16.0, 1.0, panel_border);
    draw_texture_ex(
        &art.coins,
        mc_box_x + 2.0,
        4.0,
        WHITE,
        DrawTextureParams {
            source: Some(Rect::new(16.0, 48.0, 16.0, 16.0)),
            ..Default::default()
        },
    );
    draw_hud_text(&art.font, &mc_text, mc_box_x + 19.0, 8.0, 1);

    // 7. Bottom node info bar
    if let Some(node) = world.node(&state.current_node) {
        let bar_h = 28.0;
        let bar_y = SCREEN_H as f32 - bar_h - 4.0;
        draw_rectangle(4.0, bar_y, SCREEN_W as f32 - 8.0, bar_h, panel_bg);
        draw_rectangle_lines(4.0, bar_y, SCREEN_W as f32 - 8.0, bar_h, 1.0, panel_border);

        let label = match &node.kind {
            NodeKind::Level { level_id, .. } => node
                .name
                .as_deref()
                .or_else(|| levels.get(level_id).map(|l| l.name.as_str()))
                .unwrap_or(level_id.as_str()),
            NodeKind::Warp { label, .. } => label
                .as_deref()
                .or(node.name.as_deref())
                .unwrap_or(&node.id),
            NodeKind::Marker => node.name.as_deref().unwrap_or(&node.id),
        };
        draw_hud_text(&art.font, label, 10.0, bar_y + 5.0, 1);

        let action_hint = match &node.kind {
            NodeKind::Level {
                level_id,
                has_secret_exit,
            } => {
                let norm = progress.has_cleared_exit(level_id, EXIT_NORMAL);
                let sec = progress.has_cleared_exit(level_id, EXIT_SECRET);
                if *has_secret_exit {
                    if norm && sec {
                        "CLEARED (ALL EXITS)"
                    } else if norm || sec {
                        "CLEARED - SECRET EXIT!"
                    } else {
                        "2 EXITS"
                    }
                } else if norm || sec {
                    "CLEARED"
                } else if has_pad {
                    "A / Start: Enter"
                } else {
                    "Z / Enter: Play"
                }
            }
            NodeKind::Warp { .. } => {
                if has_pad {
                    "A / Start: Warp"
                } else {
                    "Z / Enter: Warp"
                }
            }
            NodeKind::Marker => "Move with Arrows / D-Pad",
        };
        art.font.draw_text_shadowed(
            action_hint,
            10.0,
            bar_y + 16.0,
            1,
            Color::new(0.84, 0.90, 0.96, 0.95),
            HUD_SHADOW,
        );

        // Per-level Moon Coin slots on right side of bottom bar
        if let NodeKind::Level { level_id, .. } = &node.kind
            && let Some(lvl) = levels.get(level_id)
        {
            let mc_count = lvl.moon_coin_count();
            if mc_count > 0 {
                let slots = progress.level_moon_coins(level_id, mc_count);
                let spacing = 14.0;
                let start_x = SCREEN_W as f32 - 10.0 - (mc_count as f32) * spacing;
                for (i, &collected) in slots.iter().enumerate() {
                    let src_x = if collected { 16.0 } else { 32.0 };
                    draw_texture_ex(
                        &art.coins,
                        start_x + i as f32 * spacing,
                        bar_y + 6.0,
                        WHITE,
                        DrawTextureParams {
                            source: Some(Rect::new(src_x, 48.0, 16.0, 16.0)),
                            ..Default::default()
                        },
                    );
                }
            }
        }
    }

    // Floating notice toast (e.g. locked Moon Coin gate reminder)
    if fx.notice_ticks > 0 && !fx.notice.is_empty() {
        let alpha = (fx.notice_ticks as f32 / 20.0).clamp(0.0, 1.0);
        let (notice_w, _) = art.font.measure_text(&fx.notice, 1);
        let tw = (notice_w + 16.0).clamp(80.0, SCREEN_W as f32 - 16.0);
        let tx = ((SCREEN_W as f32 - tw) * 0.5).floor();
        let ty = 26.0;
        draw_rectangle(tx, ty, tw, 16.0, Color::new(0.11, 0.12, 0.22, 0.88 * alpha));
        draw_rectangle_lines(
            tx,
            ty,
            tw,
            16.0,
            1.0,
            Color::new(1.0, 0.86, 0.44, 0.90 * alpha),
        );
        let light = Color::new(HUD_LIGHT.r, HUD_LIGHT.g, HUD_LIGHT.b, alpha);
        let shadow = Color::new(HUD_SHADOW.r, HUD_SHADOW.g, HUD_SHADOW.b, alpha);
        let text_x = (tx + (tw - notice_w) * 0.5).floor();
        art.font
            .draw_text_shadowed(&fx.notice, text_x, ty + 4.0, 1, light, shadow);
    }
}

/// Convert currently pressed directional keys/pad into a cardinal [`MapDir`].
pub fn read_map_dir(pad_buttons: superluna_core::Buttons) -> Option<MapDir> {
    if is_key_down(KeyCode::Right)
        || is_key_down(KeyCode::D)
        || pad_buttons.has(superluna_core::Buttons::RIGHT)
    {
        Some(MapDir::Right)
    } else if is_key_down(KeyCode::Left)
        || is_key_down(KeyCode::A)
        || pad_buttons.has(superluna_core::Buttons::LEFT)
    {
        Some(MapDir::Left)
    } else if is_key_down(KeyCode::Up)
        || is_key_down(KeyCode::W)
        || pad_buttons.has(superluna_core::Buttons::UP)
    {
        Some(MapDir::Up)
    } else if is_key_down(KeyCode::Down)
        || is_key_down(KeyCode::S)
        || pad_buttons.has(superluna_core::Buttons::DOWN)
    {
        Some(MapDir::Down)
    } else {
        None
    }
}
