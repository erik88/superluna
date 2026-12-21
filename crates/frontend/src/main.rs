//! Playable frontend (macroquad) for desktop and web with 16-bit storybook pixel art.
//!
//! Keys: arrows or A/D move, Z / Space / K jump / confirm, X / Shift / J run, Esc pause, R restart,
//! M mute music, F2 reload content from disk (desktop), F5 save a replay of this attempt (desktop).
//! Desktop gamepads: D-pad / Left Stick move, South/East jump / confirm, West/North/Triggers run,
//! Select restarts (double-tap for world map), Start pauses or confirms.

mod moonwing_art;
mod overworld;
mod overworld_art;
mod starlight_bow_art;

use macroquad::audio::{
    PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound,
};
use macroquad::prelude::*;
use moonwing_art::MoonwingArt;
use overworld::{
    MAP_SFX_VOLUME, OverworldFx, PauseChoice, PauseMenu, SECRET_SHRINE_SFX_VOLUME,
    build_world_caches, draw_overworld, draw_pause_menu, read_map_dir,
    synthesize_map_enter_sfx_wav, synthesize_map_locked_sfx_wav, synthesize_map_reveal_sfx_wav,
    synthesize_map_step_sfx_wav, synthesize_map_warp_sfx_wav, synthesize_secret_shrine_sfx_wav,
};
use starlight_bow_art::StarlightBowArt;
use std::collections::BTreeMap;
use std::sync::Arc;
use superluna_core::{
    ARROW_H_PX, ARROW_W_PX, Buttons, CoinKind, EXIT_NORMAL, EXIT_SECRET, Entity, Feel, Game, Level,
    OverworldEvent, OverworldState, PathMode, Player, Powerup, SCREEN_H, SCREEN_W, SUB,
    SemiSolidCell, SemiSolidSlope, SlopeKind, Status, TILE_PX, Tile, WorldMap, WorldProgress,
    WorldTheme, validate_worlds,
};
use superluna_script_rhai::RhaiBackend;

const SCALE: i32 = 3;
const DEFAULT_WORLD_ID: &str = "sunlit-meadow";

/// Content compiled into the binary, so the web build needs no file access.
mod embedded {
    pub const FEEL: &str = include_str!("../../../content/feel.ron");
    pub const ENTITIES: &str = include_str!("../../../content/entities.ron");
    pub const LEVELS: [&str; 6] = [
        include_str!("../../../content/levels/meadow-1.ron"),
        include_str!("../../../content/levels/meadow-2.ron"),
        include_str!("../../../content/levels/meadow-secret.ron"),
        include_str!("../../../content/levels/moonlit-1.ron"),
        include_str!("../../../content/levels/moonlit-2.ron"),
        include_str!("../../../content/levels/starlight-range.ron"),
    ];
    pub const WORLDS: [&str; 2] = [
        include_str!("../../../content/worlds/sunlit-meadow.ron"),
        include_str!("../../../content/worlds/moonlit-ridge.ron"),
    ];
    pub const SCRIPTS: [(&str, &str); 11] = [
        (
            "walker",
            include_str!("../../../content/scripts/walker.rhai"),
        ),
        (
            "hopper",
            include_str!("../../../content/scripts/hopper.rhai"),
        ),
        (
            "roller",
            include_str!("../../../content/scripts/roller.rhai"),
        ),
        ("stone", include_str!("../../../content/scripts/stone.rhai")),
        ("bird", include_str!("../../../content/scripts/bird.rhai")),
        (
            "falling_platform",
            include_str!("../../../content/scripts/falling_platform.rhai"),
        ),
        (
            "shudder_platform",
            include_str!("../../../content/scripts/shudder_platform.rhai"),
        ),
        (
            "moving_platform",
            include_str!("../../../content/scripts/moving_platform.rhai"),
        ),
        (
            "bouncer",
            include_str!("../../../content/scripts/bouncer.rhai"),
        ),
        (
            "moonwing_cloak",
            include_str!("../../../content/scripts/moonwing_cloak.rhai"),
        ),
        (
            "starlight_bow",
            include_str!("../../../content/scripts/starlight_bow.rhai"),
        ),
    ];
    pub const MUSIC: [(&str, &[u8]); 4] = [
        (
            "01-sunny-meadow.mp3",
            include_bytes!("../../../content/music/01-sunny-meadow.mp3"),
        ),
        (
            "02-whimsical-hillside.mp3",
            include_bytes!("../../../content/music/02-whimsical-hillside.mp3"),
        ),
        (
            "03-athletic-groove.mp3",
            include_bytes!("../../../content/music/03-athletic-groove.mp3"),
        ),
        (
            "04-meadow-trail.ogg",
            include_bytes!("../../../content/music/04-meadow-trail.ogg"),
        ),
    ];
    pub const TILES_MEADOW: &[u8] = include_bytes!("../../../content/tilesets/meadow.png");
    pub const TILES_SEMISOLIDS: &[u8] = include_bytes!("../../../content/tilesets/semisolids.png");
    pub const TILES_SLOPES: &[u8] = include_bytes!("../../../content/tilesets/slopes.png");
    pub const TILES_MOONLIT: &[u8] = include_bytes!("../../../content/tilesets/moonlit.png");
    pub const TILES_MOONLIT_SEMISOLIDS: &[u8] =
        include_bytes!("../../../content/tilesets/moonlit_semisolids.png");
    pub const TILES_MOONLIT_SLOPES: &[u8] =
        include_bytes!("../../../content/tilesets/moonlit_slopes.png");
    pub const TILES_OVERWORLD: &[u8] = include_bytes!("../../../content/tilesets/overworld.png");
    pub const BG_SKY: &[u8] = include_bytes!("../../../content/tilesets/meadow_sky.png");
    pub const BG_HILLS_FAR: &[u8] =
        include_bytes!("../../../content/tilesets/meadow_hills_far.png");
    pub const BG_HILLS_NEAR: &[u8] =
        include_bytes!("../../../content/tilesets/meadow_hills_near.png");
    pub const BG_MOONLIT_SKY: &[u8] = include_bytes!("../../../content/tilesets/moonlit_sky.png");
    pub const BG_MOONLIT_HILLS_FAR: &[u8] =
        include_bytes!("../../../content/tilesets/moonlit_hills_far.png");
    pub const BG_MOONLIT_HILLS_NEAR: &[u8] =
        include_bytes!("../../../content/tilesets/moonlit_hills_near.png");
    pub const SPRITE_FOX: &[u8] = include_bytes!("../../../content/sprites/fox.png");
    pub const SPRITE_FOX_MAP: &[u8] = include_bytes!("../../../content/sprites/fox_map.png");
    pub const SPRITE_WALKER: &[u8] = include_bytes!("../../../content/sprites/walker.png");
    pub const SPRITE_HOPPER: &[u8] = include_bytes!("../../../content/sprites/hopper.png");
    pub const SPRITE_ROLLER: &[u8] = include_bytes!("../../../content/sprites/roller.png");
    pub const SPRITE_STONE: &[u8] = include_bytes!("../../../content/sprites/stone.png");
    pub const SPRITE_BIRD: &[u8] = include_bytes!("../../../content/sprites/bird.png");
    pub const SPRITE_COINS: &[u8] = include_bytes!("../../../content/sprites/coins.png");
}

pub(crate) struct ThemeArt {
    tiles: Texture2D,
    semisolids: Texture2D,
    slopes: Texture2D,
    sky: Texture2D,
    hills_far: Texture2D,
    hills_near: Texture2D,
}

pub(crate) struct Art {
    meadow: ThemeArt,
    twilight: ThemeArt,
    pub(crate) overworld: Texture2D,
    fox: Texture2D,
    pub(crate) fox_map: Texture2D,
    walker: Texture2D,
    hopper: Texture2D,
    roller: Texture2D,
    stone: Texture2D,
    bird: Texture2D,
    pub(crate) coins: Texture2D,
    moonwing: MoonwingArt,
    starlight_bow: StarlightBowArt,
}

fn texture_from_png(bytes: &[u8]) -> Texture2D {
    let tex = Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png));
    tex.set_filter(FilterMode::Nearest);
    tex
}

#[cfg(not(target_arch = "wasm32"))]
fn load_texture_asset(rel_path: &str, fallback: &[u8]) -> Texture2D {
    let path = std::path::Path::new("content").join(rel_path);
    match std::fs::read(&path) {
        Ok(bytes) => texture_from_png(&bytes),
        Err(_) => texture_from_png(fallback),
    }
}

#[cfg(target_arch = "wasm32")]
fn load_texture_asset(_rel_path: &str, fallback: &[u8]) -> Texture2D {
    texture_from_png(fallback)
}

impl Art {
    fn load() -> Self {
        Self {
            meadow: ThemeArt {
                tiles: load_texture_asset("tilesets/meadow.png", embedded::TILES_MEADOW),
                semisolids: load_texture_asset(
                    "tilesets/semisolids.png",
                    embedded::TILES_SEMISOLIDS,
                ),
                slopes: load_texture_asset("tilesets/slopes.png", embedded::TILES_SLOPES),
                sky: load_texture_asset("tilesets/meadow_sky.png", embedded::BG_SKY),
                hills_far: load_texture_asset(
                    "tilesets/meadow_hills_far.png",
                    embedded::BG_HILLS_FAR,
                ),
                hills_near: load_texture_asset(
                    "tilesets/meadow_hills_near.png",
                    embedded::BG_HILLS_NEAR,
                ),
            },
            twilight: ThemeArt {
                tiles: load_texture_asset("tilesets/moonlit.png", embedded::TILES_MOONLIT),
                semisolids: load_texture_asset(
                    "tilesets/moonlit_semisolids.png",
                    embedded::TILES_MOONLIT_SEMISOLIDS,
                ),
                slopes: load_texture_asset(
                    "tilesets/moonlit_slopes.png",
                    embedded::TILES_MOONLIT_SLOPES,
                ),
                sky: load_texture_asset("tilesets/moonlit_sky.png", embedded::BG_MOONLIT_SKY),
                hills_far: load_texture_asset(
                    "tilesets/moonlit_hills_far.png",
                    embedded::BG_MOONLIT_HILLS_FAR,
                ),
                hills_near: load_texture_asset(
                    "tilesets/moonlit_hills_near.png",
                    embedded::BG_MOONLIT_HILLS_NEAR,
                ),
            },
            overworld: load_texture_asset("tilesets/overworld.png", embedded::TILES_OVERWORLD),
            fox: load_texture_asset("sprites/fox.png", embedded::SPRITE_FOX),
            fox_map: load_texture_asset("sprites/fox_map.png", embedded::SPRITE_FOX_MAP),
            walker: load_texture_asset("sprites/walker.png", embedded::SPRITE_WALKER),
            hopper: load_texture_asset("sprites/hopper.png", embedded::SPRITE_HOPPER),
            roller: load_texture_asset("sprites/roller.png", embedded::SPRITE_ROLLER),
            stone: load_texture_asset("sprites/stone.png", embedded::SPRITE_STONE),
            bird: load_texture_asset("sprites/bird.png", embedded::SPRITE_BIRD),
            coins: load_texture_asset("sprites/coins.png", embedded::SPRITE_COINS),
            moonwing: MoonwingArt::build(),
            starlight_bow: StarlightBowArt::build(),
        }
    }

    fn theme(&self, theme: WorldTheme) -> &ThemeArt {
        match theme {
            WorldTheme::Meadow => &self.meadow,
            WorldTheme::Twilight => &self.twilight,
        }
    }
}

const MUSIC_VOLUME: f32 = 0.36;
const DEFEAT_SFX_VOLUME: f32 = 0.42;
const RELEASE_SFX_VOLUME: f32 = 0.32;
const PLAYER_DEATH_SFX_VOLUME: f32 = 0.48;
const GOAL_BELL_SFX_VOLUME: f32 = 0.56;
const COIN_SFX_VOLUME: f32 = 0.34;
const MOON_COIN_SFX_VOLUME: f32 = 0.48;
const PLATFORM_SFX_VOLUME: f32 = 0.34;
const BOUNCER_SFX_VOLUME: f32 = 0.42;

/// Ascending major-pentatonic frequencies (Hz) for consecutive rolling-shell combo kills.
const KNOCK_COMBO_FREQS: [f32; 8] = [
    523.25,  // C5
    587.33,  // D5
    659.25,  // E5
    783.99,  // G5
    880.00,  // A5
    1046.50, // C6
    1174.66, // D6
    1318.51, // E6
];

pub(crate) fn pcm_to_wav(sample_rate: u32, pcm: &[i16]) -> Vec<u8> {
    let data_bytes = (pcm.len() * 2) as u32;
    let byte_rate = sample_rate * 2;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in pcm {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

/// Synthesize a snappy, rubbery 16-bit boing SFX for bouncers (with an extra reveal chime when `reveal` is true).
fn synthesize_bouncer_sfx_wav(reveal: bool) -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    let duration = if reveal { 0.22 } else { 0.17 };
    let num_samples = (SAMPLE_RATE as f32 * duration) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;
    let mut chime_phase = 0.0f32;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / duration;
        // Upward elastic pitch bend with lively rubber wobble.
        let wobble = (t * 42.0 * std::f32::consts::TAU).sin() * 48.0 * (1.0 - u);
        let base_freq = 220.0 + 460.0 * (1.0 - (-t * 24.0).exp()) + wobble;
        phase += std::f32::consts::TAU * base_freq / SAMPLE_RATE as f32;
        let attack = (t / 0.003).min(1.0);
        let env = attack * (1.0 - u).powf(1.5);
        let boing = (phase.sin() * 0.72 + (phase * 2.0).sin() * 0.22 + (phase * 3.0).sin() * 0.06)
            * env
            * 0.65;
        let reveal_chime = if reveal {
            let cf = if t < 0.06 { 880.0 } else { 1174.66 };
            chime_phase += std::f32::consts::TAU * cf / SAMPLE_RATE as f32;
            let cenv = (t / 0.004).min(1.0) * (-t * 14.0).exp();
            chime_phase.sin() * cenv * 0.34
        } else {
            0.0
        };
        let sample = (boing + reveal_chime).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BouncerSfx {
    Bounce,
    RevealBounce,
}

struct BouncerRing {
    cx: f32,
    cy: f32,
    life: u8,
    max_life: u8,
    reveal: bool,
}

struct BouncerSpark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: u8,
    gold: bool,
}

/// Frontend-only visual & audio feedback when bouncers reveal or spring the player.
struct BouncerFx {
    prev: BTreeMap<u32, (i64, i64)>, // id -> (revealed, anim)
    rings: Vec<BouncerRing>,
    sparks: Vec<BouncerSpark>,
}

impl BouncerFx {
    fn new(game: &Game) -> Self {
        let mut fx = Self {
            prev: BTreeMap::new(),
            rings: Vec::new(),
            sparks: Vec::new(),
        };
        fx.reset(game);
        fx
    }

    fn reset(&mut self, game: &Game) {
        self.prev.clear();
        self.rings.clear();
        self.sparks.clear();
        for e in &game.state.entities {
            if matches!(e.kind.as_str(), "bouncer" | "hidden_bouncer") {
                let rev = e.vars.get("revealed").copied().unwrap_or(1);
                let anim = e.vars.get("anim").copied().unwrap_or(0);
                self.prev.insert(e.id, (rev, anim));
            }
        }
    }

    fn spawn_burst(&mut self, cx: f32, cy: f32, reveal: bool) {
        self.rings.push(BouncerRing {
            cx,
            cy,
            life: if reveal { 14 } else { 10 },
            max_life: if reveal { 14 } else { 10 },
            reveal,
        });
        const DIRS: [(f32, f32); 8] = [
            (1.5, 0.0),
            (-1.5, 0.0),
            (0.0, 1.5),
            (0.0, -1.5),
            (1.1, 1.1),
            (-1.1, 1.1),
            (1.1, -1.1),
            (-1.1, -1.1),
        ];
        let count = if reveal { 8 } else { 6 };
        for (i, &(vx, vy)) in DIRS.iter().take(count).enumerate() {
            self.sparks.push(BouncerSpark {
                x: cx,
                y: cy,
                vx: vx * if reveal { 1.15 } else { 0.95 },
                vy: vy * if reveal { 1.15 } else { 0.95 },
                life: if reveal { 14 } else { 10 },
                gold: reveal || i % 2 == 0,
            });
        }
    }

    fn step(&mut self, game: &Game) -> Option<BouncerSfx> {
        for r in &mut self.rings {
            r.life = r.life.saturating_sub(1);
        }
        self.rings.retain(|r| r.life > 0);
        for sp in &mut self.sparks {
            sp.x += sp.vx;
            sp.y += sp.vy;
            sp.vx *= 0.90;
            sp.vy *= 0.90;
            sp.life = sp.life.saturating_sub(1);
        }
        self.sparks.retain(|sp| sp.life > 0);

        let mut sfx = None;
        let mut next = BTreeMap::new();
        for e in &game.state.entities {
            if !matches!(e.kind.as_str(), "bouncer" | "hidden_bouncer") {
                continue;
            }
            let rev = e.vars.get("revealed").copied().unwrap_or(1);
            let anim = e.vars.get("anim").copied().unwrap_or(0);
            let (prev_rev, prev_anim) = self.prev.get(&e.id).copied().unwrap_or((rev, 0));
            let cx = e.x as f32 / SUB as f32 + game.entity_w_px(e) as f32 * 0.5;
            let cy = e.y as f32 / SUB as f32 + game.level.defs[&e.kind].h as f32 * 0.5;
            if prev_rev == 0 && rev == 1 {
                self.spawn_burst(cx, cy, true);
                sfx = Some(BouncerSfx::RevealBounce);
            } else if anim > prev_anim {
                self.spawn_burst(cx, cy, false);
                if sfx.is_none() {
                    sfx = Some(BouncerSfx::Bounce);
                }
            }
            next.insert(e.id, (rev, anim));
        }
        self.prev = next;
        sfx
    }

    fn draw(&self, cx: i32, cy: i32) {
        let (cxf, cyf) = (cx as f32, cy as f32);
        for r in &self.rings {
            let t = 1.0 - (r.life as f32 / r.max_life as f32);
            let rad = 7.0 + t * if r.reveal { 11.0 } else { 7.0 };
            let alpha = (1.0 - t) * 0.78;
            let col = if r.reveal {
                Color::new(0.99, 0.89, 0.55, alpha)
            } else {
                Color::new(0.96, 0.62, 0.72, alpha)
            };
            let (sx, sy) = ((r.cx - cxf).floor(), (r.cy - cyf).floor());
            // Pixel-crisp octagonal burst ring (1 px dots around the perimeter).
            let rr = rad.round();
            let diag = (rad * 0.71).round();
            for (ox, oy) in [
                (rr, 0.0),
                (-rr, 0.0),
                (0.0, rr),
                (0.0, -rr),
                (diag, diag),
                (-diag, diag),
                (diag, -diag),
                (-diag, -diag),
            ] {
                draw_rectangle(sx + ox, sy + oy, 2.0, 2.0, col);
            }
        }
        for sp in &self.sparks {
            let alpha = (sp.life as f32 / 14.0).clamp(0.0, 1.0);
            let col = if sp.gold {
                Color::new(1.0, 0.93, 0.64, alpha)
            } else {
                Color::new(0.97, 0.68, 0.78, alpha)
            };
            let size = if sp.life > 6 { 2.0 } else { 1.0 };
            draw_rectangle((sp.x - cxf).floor(), (sp.y - cyf).floor(), size, size, col);
        }
    }
}

const MOONWING_SFX_VOLUME: f32 = 0.44;

/// Synthesize a shimmering celestial arpeggio when picking up the Moonwing Cloak.
fn synthesize_moonwing_pickup_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.34;
    const NOTES: [f32; 4] = [523.25, 659.25, 783.99, 1046.50];
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let idx = ((t / 0.068) as usize).min(NOTES.len() - 1);
        let note_t = t - idx as f32 * 0.068;
        let freq = NOTES[idx];
        let env =
            (note_t / 0.005).min(1.0) * (-note_t * 14.0).exp() * (1.0 - t / DURATION_SECS).max(0.0);
        let s = (2.0 * std::f32::consts::PI * freq * t).sin() * 0.62
            + (2.0 * std::f32::consts::PI * freq * 2.0 * t).sin() * 0.28
            + (2.0 * std::f32::consts::PI * freq * 3.0 * t).sin() * 0.10;
        pcm.push(((s * env * 0.85).clamp(-1.0, 1.0) * 28_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a soft airy cloak-unfurl whoosh when entering a horizontal Moonwing glide.
fn synthesize_moonwing_glide_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.16;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0_f32;
    let mut lp = 0.0_f32;
    let mut rng: u32 = 0x4D4F_4F4E;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        let env = (t / 0.012).min(1.0) * (1.0 - u).powf(1.5);
        rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((rng >> 16) as f32 / 32768.0) - 1.0;
        lp += (noise - lp) * (0.14 + 0.18 * (1.0 - u));
        let freq = 220.0 + 360.0 * u;
        phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
        let sample = (lp * 0.65 + phase.sin() * 0.30) * env * 0.72;
        pcm.push((sample.clamp(-1.0, 1.0) * 28_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a crisp cloth-flare / wind-brake swoop when reversing direction mid-glide.
fn synthesize_moonwing_brake_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.14;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0_f32;
    let mut lp = 0.0_f32;
    let mut rng: u32 = 0x4252_414B;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        let env = (t / 0.008).min(1.0) * (1.0 - u).powf(1.3);
        rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((rng >> 16) as f32 / 32768.0) - 1.0;
        lp += (noise - lp) * 0.24;
        let freq = 480.0 - 200.0 * u;
        phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
        let sample = (lp * 0.72 + phase.sin() * 0.25) * env * 0.70;
        pcm.push((sample.clamp(-1.0, 1.0) * 28_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a warm descending shimmer when the Moonwing Cloak absorbs an enemy hit.
fn synthesize_moonwing_loss_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.28;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0_f32;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        let env = (t / 0.006).min(1.0) * (1.0 - u).powf(1.2);
        let freq = 520.0 * (1.0 - 0.62 * u);
        phase += 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32;
        let sample = (phase.sin() * 0.65 + (phase * 1.5).sin() * 0.25) * env * 0.80;
        pcm.push((sample.clamp(-1.0, 1.0) * 28_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MoonwingSfx {
    Pickup,
    GlideStart,
    BrakeStart,
    PowerLoss,
}

struct MoonwingParticle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    w: f32,
    h: f32,
    life: u8,
    max_life: u8,
    gold: bool,
    indigo: bool,
}

/// Frontend-only visual & audio feedback for the Moonwing Cloak (pickup, glide trails, air-brake
/// puffs, slow-fall motes, and powerup-loss scatter).
struct MoonwingFx {
    prev_powerup: Powerup,
    prev_gliding: bool,
    prev_braking: bool,
    particles: Vec<MoonwingParticle>,
}

impl MoonwingFx {
    fn new(game: &Game) -> Self {
        let mut fx = Self {
            prev_powerup: Powerup::None,
            prev_gliding: false,
            prev_braking: false,
            particles: Vec::new(),
        };
        fx.reset(game);
        fx
    }

    fn reset(&mut self, game: &Game) {
        self.prev_powerup = game.state.player.powerup;
        self.prev_gliding = game.state.player.gliding;
        self.prev_braking = game.state.player.glide_braking;
        self.particles.clear();
    }

    fn spawn_burst(&mut self, cx: f32, cy: f32, loss: bool) {
        const DIRS: [(f32, f32); 10] = [
            (1.7, -0.3),
            (-1.7, -0.3),
            (0.0, -1.8),
            (0.0, 1.3),
            (1.2, -1.2),
            (-1.2, -1.2),
            (1.2, 1.0),
            (-1.2, 1.0),
            (0.6, -1.6),
            (-0.6, -1.6),
        ];
        for (i, &(vx, vy)) in DIRS.iter().enumerate() {
            self.particles.push(MoonwingParticle {
                x: cx,
                y: cy,
                vx: vx * if loss { 1.15 } else { 0.95 },
                vy: vy * if loss { 1.15 } else { 0.95 },
                w: if i % 2 == 0 { 2.0 } else { 3.0 },
                h: 2.0,
                life: if loss { 22 } else { 18 },
                max_life: if loss { 22 } else { 18 },
                gold: i % 2 == 0,
                indigo: i % 2 == 1,
            });
        }
    }

    fn step(&mut self, game: &Game) -> Option<MoonwingSfx> {
        for pt in &mut self.particles {
            pt.x += pt.vx;
            pt.y += pt.vy;
            pt.vx *= 0.93;
            pt.vy *= 0.93;
            pt.life = pt.life.saturating_sub(1);
        }
        self.particles.retain(|pt| pt.life > 0);

        let p = &game.state.player;
        let cx = p.x as f32 / SUB as f32 + game.feel.player_w as f32 * 0.5;
        let cy = p.y as f32 / SUB as f32 + game.player_h_px() as f32 * 0.5;
        let mut sfx = None;

        if self.prev_powerup != Powerup::Moonwing && p.powerup == Powerup::Moonwing {
            self.spawn_burst(cx, cy, false);
            sfx = Some(MoonwingSfx::Pickup);
        } else if self.prev_powerup == Powerup::Moonwing
            && p.powerup == Powerup::None
            && p.invuln > 0
        {
            self.spawn_burst(cx, cy, true);
            sfx = Some(MoonwingSfx::PowerLoss);
        } else if p.gliding && !self.prev_gliding {
            sfx = Some(MoonwingSfx::GlideStart);
            // Soft unfurl wind motes behind wingtips
            let dir = if p.facing >= 0 { 1.0 } else { -1.0 };
            for dy in [-3.0_f32, 2.0] {
                self.particles.push(MoonwingParticle {
                    x: cx - dir * 8.0,
                    y: cy + dy,
                    vx: -dir * 0.9,
                    vy: dy * 0.12,
                    w: 3.0,
                    h: 1.0,
                    life: 12,
                    max_life: 12,
                    gold: true,
                    indigo: false,
                });
            }
        } else if p.glide_braking && !self.prev_braking {
            sfx = Some(MoonwingSfx::BrakeStart);
        }

        // Ongoing subtle wind streaks / air-brake puffs / slow-fall motes
        if game.state.status == Status::Playing {
            let dir = if p.facing >= 0 { 1.0 } else { -1.0 };
            if p.glide_braking && game.state.frame.is_multiple_of(3) {
                let jitter = ((game.state.frame / 3) % 3) as f32 - 1.0;
                self.particles.push(MoonwingParticle {
                    x: cx + dir * 9.0,
                    y: cy - 2.0 + jitter * 3.0,
                    vx: dir * 0.85,
                    vy: -0.35 + jitter * 0.15,
                    w: 2.0,
                    h: 2.0,
                    life: 13,
                    max_life: 13,
                    gold: true,
                    indigo: false,
                });
            } else if p.gliding && p.vx.abs() >= 540 && game.state.frame.is_multiple_of(4) {
                let jitter = ((game.state.frame / 4) % 3) as f32 - 1.0;
                self.particles.push(MoonwingParticle {
                    x: cx - dir * 10.0,
                    y: cy + jitter * 3.0,
                    vx: -dir * 0.6,
                    vy: 0.0,
                    w: if p.vx.abs() >= 780 { 4.0 } else { 3.0 },
                    h: 1.0,
                    life: 11,
                    max_life: 11,
                    gold: p.vx.abs() >= 780 && game.state.frame.is_multiple_of(8),
                    indigo: false,
                });
            } else if p.slow_falling && game.state.frame.is_multiple_of(7) {
                let jitter = ((game.state.frame / 7) % 3) as f32 - 1.0;
                self.particles.push(MoonwingParticle {
                    x: cx - dir * 16.0,
                    y: cy - 3.0 + jitter * 3.0,
                    vx: -dir * 0.25,
                    vy: -0.45,
                    w: 2.0,
                    h: 2.0,
                    life: 14,
                    max_life: 14,
                    gold: true,
                    indigo: false,
                });
            }
        }

        self.prev_powerup = p.powerup;
        self.prev_gliding = p.gliding;
        self.prev_braking = p.glide_braking;
        sfx
    }

    fn draw(&self, cx: i32, cy: i32) {
        let (cxf, cyf) = (cx as f32, cy as f32);
        for pt in &self.particles {
            let alpha = (pt.life as f32 / pt.max_life.max(1) as f32).clamp(0.0, 1.0) * 0.85;
            let col = if pt.gold {
                Color::new(0.99, 0.91, 0.56, alpha)
            } else if pt.indigo {
                Color::new(0.47, 0.44, 0.84, alpha)
            } else {
                Color::new(0.88, 0.95, 1.0, alpha * 0.85)
            };
            draw_rectangle((pt.x - cxf).floor(), (pt.y - cyf).floor(), pt.w, pt.h, col);
        }
    }
}

const BOW_SFX_VOLUME: f32 = 0.44;

/// Synthesize a crisp woodland-celestial harp arpeggio when picking up the Starlight Bow.
fn synthesize_bow_pickup_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.34;
    const NOTES: [f32; 4] = [440.0, 554.37, 659.25, 880.0];
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let idx = ((t / 0.068) as usize).min(NOTES.len() - 1);
        let note_t = t - idx as f32 * 0.068;
        let freq = NOTES[idx];
        let env =
            (note_t / 0.004).min(1.0) * (-note_t * 13.0).exp() * (1.0 - t / DURATION_SECS).max(0.0);
        let s = (std::f32::consts::TAU * freq * t).sin() * 0.58
            + (std::f32::consts::TAU * freq * 2.0 * t).sin() * 0.28
            + (std::f32::consts::TAU * freq * 3.0 * t).sin() * 0.14;
        pcm.push(((s * env * 0.85).clamp(-1.0, 1.0) * 28_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a taut bowstring twang paired with a bright starlight zing when firing an arrow.
fn synthesize_bow_shoot_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.16;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut twang_phase = 0.0_f32;
    let mut zing_phase = 0.0_f32;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        // Plucky low-mid bowstring release dropping gently in pitch.
        let twang_freq = 280.0 * (-t * 10.0).exp() + 145.0;
        twang_phase += std::f32::consts::TAU * twang_freq / SAMPLE_RATE as f32;
        let twang_env = (t / 0.002).min(1.0) * (-t * 24.0).exp();
        let twang = (twang_phase.sin() * 0.7 + (twang_phase * 2.0).sin() * 0.3) * twang_env;
        // High crystalline starlight chime sweeping upward.
        let zing_freq = 920.0 + 780.0 * (1.0 - (-t * 28.0).exp());
        zing_phase += std::f32::consts::TAU * zing_freq / SAMPLE_RATE as f32;
        let zing_env = (t / 0.003).min(1.0) * (-t * 18.0).exp() * (1.0 - u);
        let zing = (zing_phase.sin() * 0.65 + (zing_phase * 1.5).sin() * 0.35) * zing_env;
        let s = twang * 0.58 + zing * 0.52;
        pcm.push(((s * 0.90).clamp(-1.0, 1.0) * 28_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a crisp crystalline starlight spark pop when an arrow impacts a wall or target.
fn synthesize_bow_hit_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.11;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0_f32;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        let freq = 1320.0 - 520.0 * u;
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let env = (t / 0.002).min(1.0) * (-t * 32.0).exp();
        let s = phase.sin() * 0.6 + (phase * 2.0).sin() * 0.4;
        pcm.push(((s * env * 0.72).clamp(-1.0, 1.0) * 26_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a subtle high star-glint chime when the 1-second Starlight Bow cooldown finishes.
fn synthesize_bow_ready_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.085;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (t / 0.003).min(1.0) * (-t * 36.0).exp();
        let s = (std::f32::consts::TAU * 1567.98 * t).sin() * 0.65
            + (std::f32::consts::TAU * 2093.00 * t).sin() * 0.35;
        pcm.push(((s * env * 0.42).clamp(-1.0, 1.0) * 22_000.0) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BowSfx {
    Pickup,
    Shoot,
    Hit,
    Ready,
    PowerLoss,
}

#[derive(Clone, Copy)]
struct ArrowSnap {
    id: u32,
    cx: f32,
    cy: f32,
    facing: i32,
    life: u16,
}

struct BowParticle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    w: f32,
    h: f32,
    life: u8,
    max_life: u8,
    tint: u8, // 0 = gold, 1 = aqua, 2 = emerald, 3 = white
}

/// Frontend-only visual & audio feedback for the Starlight Bow (pickup sparkles, muzzle sparks,
/// arrow comet trails, impact bursts, cooldown-ready glint, and powerup-loss scatter).
struct StarlightBowFx {
    prev_powerup: Powerup,
    prev_cooldown: u8,
    prev_next_arrow_id: u32,
    prev_arrows: Vec<ArrowSnap>,
    ready_flash: u8,
    particles: Vec<BowParticle>,
}

impl StarlightBowFx {
    fn new(game: &Game) -> Self {
        let mut fx = Self {
            prev_powerup: Powerup::None,
            prev_cooldown: 0,
            prev_next_arrow_id: 0,
            prev_arrows: Vec::new(),
            ready_flash: 0,
            particles: Vec::new(),
        };
        fx.reset(game);
        fx
    }

    fn reset(&mut self, game: &Game) {
        self.prev_powerup = game.state.player.powerup;
        self.prev_cooldown = game.state.player.bow_cooldown;
        self.prev_next_arrow_id = game.state.next_arrow_id;
        self.prev_arrows = snapshot_arrows(game);
        self.ready_flash = 0;
        self.particles.clear();
    }

    fn spawn_pickup_burst(&mut self, cx: f32, cy: f32, loss: bool) {
        const DIRS: [(f32, f32); 10] = [
            (1.6, -0.3),
            (-1.6, -0.3),
            (0.0, -1.7),
            (0.0, 1.2),
            (1.15, -1.15),
            (-1.15, -1.15),
            (1.15, 0.95),
            (-1.15, 0.95),
            (0.55, -1.55),
            (-0.55, -1.55),
        ];
        for (i, &(vx, vy)) in DIRS.iter().enumerate() {
            self.particles.push(BowParticle {
                x: cx,
                y: cy,
                vx: vx * if loss { 1.15 } else { 0.95 },
                vy: vy * if loss { 1.15 } else { 0.95 },
                w: if i % 2 == 0 { 2.0 } else { 3.0 },
                h: 2.0,
                life: if loss { 20 } else { 17 },
                max_life: if loss { 20 } else { 17 },
                tint: (i % 3) as u8,
            });
        }
    }

    fn spawn_muzzle_sparks(&mut self, mx: f32, my: f32, dir: f32) {
        const BURST: [(f32, f32, u8); 5] = [
            (1.4, -0.8, 0),
            (1.4, 0.8, 1),
            (0.8, -1.2, 3),
            (0.8, 1.2, 0),
            (1.9, 0.0, 3),
        ];
        for &(vx, vy, tint) in &BURST {
            self.particles.push(BowParticle {
                x: mx,
                y: my,
                vx: vx * dir,
                vy,
                w: 2.0,
                h: 2.0,
                life: 10,
                max_life: 10,
                tint,
            });
        }
    }

    fn spawn_impact_burst(&mut self, ix: f32, iy: f32, dir: f32) {
        const BURST: [(f32, f32, u8); 6] = [
            (-1.3, -1.1, 0),
            (-1.3, 1.1, 1),
            (-0.6, -1.5, 3),
            (-0.6, 1.5, 0),
            (0.5, -0.8, 1),
            (0.5, 0.8, 3),
        ];
        for &(vx, vy, tint) in &BURST {
            self.particles.push(BowParticle {
                x: ix,
                y: iy,
                vx: vx * dir,
                vy,
                w: 2.0,
                h: 2.0,
                life: 12,
                max_life: 12,
                tint,
            });
        }
    }

    fn step(&mut self, game: &Game) -> Option<BowSfx> {
        for pt in &mut self.particles {
            pt.x += pt.vx;
            pt.y += pt.vy;
            pt.vx *= 0.90;
            pt.vy *= 0.90;
            pt.life = pt.life.saturating_sub(1);
        }
        self.particles.retain(|pt| pt.life > 0);
        self.ready_flash = self.ready_flash.saturating_sub(1);

        let p = &game.state.player;
        let pcx = p.x as f32 / SUB as f32 + game.feel.player_w as f32 * 0.5;
        let pcy = p.y as f32 / SUB as f32 + game.player_h_px() as f32 * 0.5;
        let curr_arrows = snapshot_arrows(game);
        let mut sfx = None;

        // 1. Powerup pickup / loss.
        if self.prev_powerup != Powerup::StarlightBow && p.powerup == Powerup::StarlightBow {
            self.spawn_pickup_burst(pcx, pcy, false);
            sfx = Some(BowSfx::Pickup);
        } else if self.prev_powerup == Powerup::StarlightBow
            && p.powerup == Powerup::None
            && p.invuln > 0
        {
            self.spawn_pickup_burst(pcx, pcy, true);
            sfx = Some(BowSfx::PowerLoss);
        }

        // 2. Shot fired (detect via monotonic next_arrow_id so even point-blank same-frame hits fire VFX/SFX).
        if game.state.next_arrow_id > self.prev_next_arrow_id {
            let dir = if p.facing < 0 { -1.0 } else { 1.0 };
            let my = if p.crouching {
                p.y as f32 / SUB as f32 + 8.0
            } else {
                p.y as f32 / SUB as f32 + 15.0
            };
            let mx = pcx + dir * 10.0;
            self.spawn_muzzle_sparks(mx, my, dir);
            // If the newly spawned arrow already impacted on frame 0 (point-blank wall/enemy), spark too.
            if !curr_arrows.iter().any(|a| a.id == game.state.next_arrow_id) {
                self.spawn_impact_burst(mx + dir * 4.0, my, dir);
            }
            if sfx.is_none() {
                sfx = Some(BowSfx::Shoot);
            }
        }

        // 3. Detect arrows that impacted a wall/stone/enemy since last frame.
        let level_w = game.level.width_px() as f32;
        let prev_arrows = std::mem::take(&mut self.prev_arrows);
        for old in &prev_arrows {
            if curr_arrows.iter().any(|c| c.id == old.id) {
                continue;
            }
            // Skip natural range expiration or off-level-edge despawn.
            if old.life > 1 && old.cx > 4.0 && old.cx < level_w - 4.0 {
                let dir = if old.facing < 0 { -1.0 } else { 1.0 };
                self.spawn_impact_burst(old.cx + dir * 4.0, old.cy, dir);
                if sfx.is_none() {
                    sfx = Some(BowSfx::Hit);
                }
            }
        }

        // 4. Subtle starlight comet trail behind in-flight arrows.
        if game.state.status == Status::Playing && game.state.frame.is_multiple_of(2) {
            for a in &curr_arrows {
                let dir = if a.facing < 0 { -1.0 } else { 1.0 };
                let jitter = (((game.state.frame / 2) + u64::from(a.id)) % 3) as f32 - 1.0;
                self.particles.push(BowParticle {
                    x: a.cx - dir * 5.0,
                    y: a.cy + jitter * 1.5,
                    vx: -dir * 0.45,
                    vy: jitter * 0.12,
                    w: 2.0,
                    h: 1.0,
                    life: 9,
                    max_life: 9,
                    tint: if (game.state.frame / 2).is_multiple_of(2) {
                        0
                    } else {
                        1
                    },
                });
            }
        }

        // 5. Cooldown finished glint.
        if self.prev_cooldown > 0
            && p.bow_cooldown == 0
            && p.powerup == Powerup::StarlightBow
            && game.state.status == Status::Playing
        {
            self.ready_flash = 10;
            self.particles.push(BowParticle {
                x: pcx,
                y: p.y as f32 / SUB as f32 - 4.0,
                vx: 0.0,
                vy: -0.55,
                w: 2.0,
                h: 2.0,
                life: 10,
                max_life: 10,
                tint: 0,
            });
            if sfx.is_none() {
                sfx = Some(BowSfx::Ready);
            }
        }

        self.prev_powerup = p.powerup;
        self.prev_cooldown = p.bow_cooldown;
        self.prev_next_arrow_id = game.state.next_arrow_id;
        self.prev_arrows = curr_arrows;
        sfx
    }

    fn draw(&self, cx: i32, cy: i32) {
        let (cxf, cyf) = (cx as f32, cy as f32);
        for pt in &self.particles {
            let alpha = (pt.life as f32 / pt.max_life.max(1) as f32).clamp(0.0, 1.0) * 0.90;
            let col = match pt.tint {
                0 => Color::new(0.99, 0.91, 0.50, alpha), // starlight gold
                1 => Color::new(0.68, 0.92, 1.0, alpha),  // celestial aqua
                2 => Color::new(0.41, 0.78, 0.48, alpha), // woodland emerald
                _ => Color::new(1.0, 1.0, 0.98, alpha),   // pure starlight white
            };
            draw_rectangle((pt.x - cxf).floor(), (pt.y - cyf).floor(), pt.w, pt.h, col);
        }
    }
}

fn snapshot_arrows(game: &Game) -> Vec<ArrowSnap> {
    game.state
        .arrows
        .iter()
        .map(|a| ArrowSnap {
            id: a.id,
            cx: (a.x + ARROW_W_PX * SUB / 2) as f32 / SUB as f32,
            cy: (a.y + ARROW_H_PX * SUB / 2) as f32 / SUB as f32,
            facing: a.facing,
            life: a.life,
        })
        .collect()
}

/// Synthesize a crisp, light stone click-drop when an immediate-drop platform releases.
fn synthesize_platform_drop_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.12;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        let freq = 230.0 * (-t * 14.0).exp() + 88.0;
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let attack = (t / 0.002).min(1.0);
        let env = attack * (1.0 - u).powf(1.9);
        let body = phase.sin() * 0.72 + (phase * 2.0).sin() * 0.28;
        let click = if t < 0.012 {
            (std::f32::consts::TAU * 620.0 * t).sin() * (1.0 - t / 0.012) * 0.30
        } else {
            0.0
        };
        let sample = (body * env * 0.58 + click).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a wooden creak/rattle when a shudder platform starts shaking.
fn synthesize_platform_shudder_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.16;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        // Three quick hollow wooden taps.
        let pulse = ((t * 28.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5).powf(1.4);
        let freq = 340.0 - 95.0 * u;
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let attack = (t / 0.003).min(1.0);
        let env = attack * (1.0 - u).powf(1.3) * (0.45 + 0.55 * pulse);
        let body = phase.sin() * 0.64 + (phase * 2.5).sin() * 0.26 + (phase * 4.0).sin() * 0.10;
        let sample = (body * env * 0.56).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }
    pcm_to_wav(SAMPLE_RATE, &pcm)
}

#[derive(Clone, Copy)]
enum PlatformSfx {
    Drop,
    Shudder,
}

/// Watches falling & shuddering platforms for state transitions to play tactile SFX.
struct PlatformFx {
    prev_states: BTreeMap<u32, i64>,
}

impl PlatformFx {
    fn new(game: &Game) -> Self {
        let mut fx = Self {
            prev_states: BTreeMap::new(),
        };
        fx.reset(game);
        fx
    }

    fn reset(&mut self, game: &Game) {
        self.prev_states.clear();
        for e in &game.state.entities {
            if matches!(e.kind.as_str(), "falling_platform" | "shudder_platform") {
                self.prev_states
                    .insert(e.id, e.vars.get("state").copied().unwrap_or(0));
            }
        }
    }

    fn step(&mut self, game: &Game) -> Option<PlatformSfx> {
        let mut sfx = None;
        let mut next = BTreeMap::new();
        for e in &game.state.entities {
            match e.kind.as_str() {
                "falling_platform" => {
                    let st = e.vars.get("state").copied().unwrap_or(0);
                    let prev = self.prev_states.get(&e.id).copied().unwrap_or(0);
                    if prev == 0 && st == 1 {
                        sfx = Some(PlatformSfx::Drop);
                    }
                    next.insert(e.id, st);
                }
                "shudder_platform" => {
                    let st = e.vars.get("state").copied().unwrap_or(0);
                    let prev = self.prev_states.get(&e.id).copied().unwrap_or(0);
                    if prev == 0 && st == 1 {
                        sfx = Some(PlatformSfx::Shudder);
                    } else if prev == 1 && st == 2 && sfx.is_none() {
                        sfx = Some(PlatformSfx::Drop);
                    }
                    next.insert(e.id, st);
                }
                _ => {}
            }
        }
        self.prev_states = next;
        sfx
    }
}

/// Synthesize a short, light 16-bit flick/pop when releasing or kicking a shell.
fn synthesize_release_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.085;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;

        // Quick soft upward flick (250 Hz -> 520 Hz) with a light tap at onset.
        let freq = 250.0 + 270.0 * (1.0 - (-t * 28.0).exp());
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let attack = (t / 0.003).min(1.0);
        let env = attack * (1.0 - u).powf(1.9);
        let body = phase.sin() * 0.76 + (phase * 2.0).sin() * 0.24;
        let tap = if t < 0.010 {
            (std::f32::consts::TAU * 780.0 * t).sin() * (1.0 - t / 0.010) * 0.24
        } else {
            0.0
        };
        let sample = (body * env * 0.62 + tap).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a crisp, armored 16-bit shell-tuck clack when compacting a roller.
fn synthesize_compact_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.11;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;

        // Snappy hollow-shell clack followed by a quick rising tuck chirp.
        let freq = if t < 0.025 {
            240.0 + (t / 0.025) * 320.0
        } else {
            560.0 * (-(t - 0.025) * 10.0).exp() + 260.0
        };
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let attack = (t / 0.002).min(1.0);
        let env = attack * (1.0 - u).powf(1.8);
        let body = phase.sin() * 0.68 + (phase * 2.0).sin() * 0.22 + (phase * 3.0).sin() * 0.10;
        let click = if t < 0.012 {
            let p = std::f32::consts::TAU * 1180.0 * t;
            (p.sin() * 0.7 + (p * 1.5).sin() * 0.3) * (1.0 - t / 0.012) * 0.38
        } else {
            0.0
        };
        let sample = (body * env * 0.68 + click).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a crisp, bouncy 16-bit stomp pop as an in-memory WAV.
fn synthesize_stomp_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.12;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;
        // Quick bouncy drop followed by a warm pop overtone.
        let freq = 460.0 * (-t * 14.0).exp() + 145.0;
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let attack = (t / 0.003).min(1.0);
        let env = attack * (1.0 - u).powf(1.6);
        let body = phase.sin() * 0.78 + (phase * 2.0).sin() * 0.22;
        let snap = if t < 0.018 {
            (std::f32::consts::TAU * 920.0 * t).sin() * (1.0 - t / 0.018) * 0.30
        } else {
            0.0
        };
        let sample = ((body * env * 0.72) + snap).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a punchy 16-bit impact bonk + ascending chime note for shell knock-off kills.
fn synthesize_knock_sfx_wav(combo: usize) -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.18;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let base_freq = KNOCK_COMBO_FREQS[combo.min(KNOCK_COMBO_FREQS.len() - 1)];
    let is_peak = combo >= KNOCK_COMBO_FREQS.len() - 1;
    let mut bonk_phase = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;

        // Short tactile thwack transient at contact.
        let bonk_freq = 320.0 * (-t * 42.0).exp() + 110.0;
        bonk_phase += std::f32::consts::TAU * bonk_freq / SAMPLE_RATE as f32;
        let bonk_env = if t < 0.035 {
            (1.0 - t / 0.035).powf(2.0)
        } else {
            0.0
        };
        let bonk = bonk_phase.sin() * bonk_env * 0.45;

        // Bright 16-bit ascending note (slight grace step at top combo).
        let note_freq = if is_peak && t >= 0.055 {
            base_freq * 1.5
        } else {
            base_freq
        };
        let attack = (t / 0.004).min(1.0);
        let chime_env = attack * (-t * 15.0).exp();
        let p = std::f32::consts::TAU * note_freq * t;
        let chime =
            (p.sin() * 0.68 + (p * 2.0).sin() * 0.24 + (p * 3.0).sin() * 0.08) * chime_env * 0.62;

        let sample = (bonk + chime).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a punchy 16-bit hit thud + short descending stumble jingle when hit by an enemy.
fn synthesize_player_hit_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.42;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut thud_phase = 0.0f32;
    let mut note_phase = 0.0f32;

    // Short 4-note descending stumble (E5 -> D5 -> C5 -> G4).
    const NOTES: [(f32, f32, f32); 4] = [
        (0.00, 0.08, 659.25),
        (0.08, 0.16, 587.33),
        (0.16, 0.24, 523.25),
        (0.24, 0.42, 392.00),
    ];

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;

        // Low tactile hit thud at impact.
        let thud_freq = 210.0 * (-t * 28.0).exp() + 72.0;
        thud_phase += std::f32::consts::TAU * thud_freq / SAMPLE_RATE as f32;
        let thud_env = if t < 0.06 {
            (1.0 - t / 0.06).powf(2.0)
        } else {
            0.0
        };
        let thud = thud_phase.sin() * thud_env * 0.55;

        let mut note = 0.0f32;
        for &(start, end, freq) in &NOTES {
            if t >= start && t < end {
                let lt = t - start;
                let dur = end - start;
                let slide = if end >= 0.40 {
                    freq * (1.0 - 0.14 * (lt / dur))
                } else {
                    freq
                };
                note_phase += std::f32::consts::TAU * slide / SAMPLE_RATE as f32;
                let attack = (lt / 0.005).min(1.0);
                let env = attack * (1.0 - lt / dur).powf(1.3);
                // Warm retro triangle/square blend.
                let wave = note_phase.sin() * 0.65
                    + (note_phase * 2.0).sin() * 0.20
                    + (note_phase * 3.0).sin() * 0.15;
                note = wave * env * 0.58;
                break;
            }
        }

        let sample = (thud + note).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a playful falling slide-whistle + soft airy whoosh when falling into a pit.
fn synthesize_pit_fall_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.48;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;
    let mut rng: u32 = 0xB17E_F00D;
    let mut lp = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / DURATION_SECS;

        // Smooth downward pitch whistle (760 Hz -> 145 Hz) with subtle vibrato.
        let base_freq = 145.0 + 615.0 * (-t * 4.4).exp();
        let vibrato = 1.0 + 0.015 * (std::f32::consts::TAU * 11.0 * t).sin();
        phase += std::f32::consts::TAU * base_freq * vibrato / SAMPLE_RATE as f32;

        let attack = (t / 0.015).min(1.0);
        let env = attack * (1.0 - u).powf(1.25);
        let whistle =
            (phase.sin() * 0.80 + (phase * 2.0).sin() * 0.15 + (phase * 3.0).sin() * 0.05)
                * env
                * 0.60;

        // Soft breeze whoosh layered beneath the fall.
        rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let white = ((rng >> 16) as f32 / 32768.0) - 1.0;
        lp += 0.08 * (white - lp);
        let breeze = lp * (u * std::f32::consts::PI).sin() * 0.24;

        // Quiet muted thump near the bottom of the fall.
        let plop = if t >= 0.36 {
            let lt = t - 0.36;
            let penv = (1.0 - lt / 0.12).max(0.0).powf(2.2);
            (std::f32::consts::TAU * 105.0 * lt).sin() * penv * 0.28
        } else {
            0.0
        };

        let sample = (whistle + breeze + plop).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a bright 16-bit golden meadow bell strike followed by a short celebratory chime fanfare.
fn synthesize_goal_bell_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 1.60;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);

    // Cheerful ascending D-major bell chime fanfare (start, duration, freq Hz, gain).
    const CHIMES: [(f32, f32, f32, f32); 9] = [
        (0.00, 0.72, 587.33, 0.48),  // D5 bell strike
        (0.14, 0.36, 739.99, 0.32),  // F#5
        (0.27, 0.36, 880.00, 0.34),  // A5
        (0.40, 0.42, 1174.66, 0.38), // D6
        (0.55, 0.30, 987.77, 0.30),  // B5
        (0.67, 0.30, 1108.73, 0.32), // C#6
        (0.80, 0.80, 1174.66, 0.42), // D6 final bell chord root
        (0.80, 0.78, 880.00, 0.24),  // A5 chord fifth
        (0.80, 0.75, 739.99, 0.20),  // F#5 chord third
    ];

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut mix = 0.0f32;

        // Initial metallic golden bell ring with inharmonic chime overtones + crisp clapper tap.
        if t < 0.95 {
            let attack = (t / 0.0025).min(1.0);
            let p1 = std::f32::consts::TAU * 587.33 * t;
            let p2 = std::f32::consts::TAU * 1174.66 * t;
            let p3 = std::f32::consts::TAU * 1409.6 * t; // classic bell minor-third/shimmer partial
            let p4 = std::f32::consts::TAU * 1762.0 * t;
            let bell = p1.sin() * (-t * 4.2).exp() * 0.44
                + p2.sin() * (-t * 6.5).exp() * 0.28
                + p3.sin() * (-t * 9.5).exp() * 0.16
                + p4.sin() * (-t * 14.0).exp() * 0.10;
            let clapper = if t < 0.014 {
                (std::f32::consts::TAU * 2640.0 * t).sin() * (1.0 - t / 0.014).powf(2.0) * 0.28
            } else {
                0.0
            };
            mix += attack * (bell * 0.56 + clapper);
        }

        for &(start, dur, freq, gain) in &CHIMES {
            if t >= start && t < start + dur {
                let lt = t - start;
                let attack = (lt / 0.004).min(1.0);
                let decay = (-lt * (4.8 / dur.max(0.25))).exp();
                let fade_out = ((dur - lt) / 0.03).clamp(0.0, 1.0);
                let p = std::f32::consts::TAU * freq * lt;
                let tone = p.sin() * 0.70
                    + (p * 2.0).sin() * 0.20 * (-lt * 6.0).exp()
                    + (p * 3.0).sin() * 0.10 * (-lt * 11.0).exp();
                mix += tone * attack * decay * fade_out * gain;
            }
        }

        let sample = mix.clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a crisp 16-bit two-note coin pickup chime (B5 -> E6).
fn synthesize_coin_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.25;
    const SPLIT_SECS: f32 = 0.055;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);
    let mut phase = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let (freq, lt, decay_rate) = if t < SPLIT_SECS {
            (987.77f32, t, 8.0f32) // B5
        } else {
            (1318.51f32, t - SPLIT_SECS, 14.0f32) // E6
        };
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let attack = (lt / 0.002).min(1.0);
        let env = attack * (-lt * decay_rate).exp();
        let fade = ((DURATION_SECS - t) / 0.02).clamp(0.0, 1.0);
        let wave = phase.sin() * 0.65
            + (phase * 2.0).sin() * 0.22 * (-lt * 10.0).exp()
            + (phase * 3.0).sin() * 0.10 * (-lt * 18.0).exp();
        let sample = (wave * env * fade * 0.85).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

/// Synthesize a sparkling 16-bit ascending lunar chime when collecting a big Moon Coin.
fn synthesize_moon_coin_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.62;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);

    const NOTES: [(f32, f32, f32, f32); 5] = [
        (0.00, 0.22, 659.25, 0.36),  // E5
        (0.06, 0.24, 830.61, 0.36),  // G#5
        (0.12, 0.28, 987.77, 0.38),  // B5
        (0.18, 0.44, 1318.51, 0.44), // E6
        (0.18, 0.42, 1661.22, 0.24), // G#6 shimmer
    ];

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut mix = 0.0f32;
        for &(start, dur, freq, gain) in &NOTES {
            if t >= start && t < start + dur {
                let lt = t - start;
                let attack = (lt / 0.003).min(1.0);
                let decay = (-lt * (5.2 / dur.max(0.2))).exp();
                let fade = ((dur - lt) / 0.03).clamp(0.0, 1.0);
                let p = std::f32::consts::TAU * freq * lt;
                let tone = p.sin() * 0.68
                    + (p * 2.0).sin() * 0.22 * (-lt * 7.0).exp()
                    + (p * 3.0).sin() * 0.10 * (-lt * 12.0).exp();
                mix += tone * attack * decay * fade * gain;
            }
        }
        let sample = mix.clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    pcm_to_wav(SAMPLE_RATE, &pcm)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CoinSfx {
    Coin,
    MoonCoin,
}

#[derive(Clone, Copy)]
struct CoinSparkle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    color: Color,
    life: u8,
    max_life: u8,
}

/// Visual sparkles and chime rings for collected coins and big Moon Coins.
struct CoinFx {
    prev_collected: Vec<u64>,
    sparkles: Vec<CoinSparkle>,
    rings: Vec<ChimeRing>,
}

impl CoinFx {
    fn new(game: &Game) -> Self {
        Self {
            prev_collected: game.state.collected_coins.clone(),
            sparkles: Vec::new(),
            rings: Vec::new(),
        }
    }

    fn reset(&mut self, game: &Game) {
        self.prev_collected = game.state.collected_coins.clone();
        self.sparkles.clear();
        self.rings.clear();
    }

    fn spawn_coin_burst(&mut self, cx: f32, cy: f32, moon: bool) {
        let count = if moon { 12 } else { 6 };
        let speed = if moon { 1.35 } else { 0.85 };
        for i in 0..count {
            let angle = (i as f32 / count as f32) * std::f32::consts::TAU + 0.3;
            let color = match i % 3 {
                0 => Color::new(1.0, 0.99, 0.88, 1.0),
                1 => Color::new(0.99, 0.95, 0.66, 1.0),
                _ => Color::new(0.95, 0.77, 0.31, 1.0),
            };
            let max_life = if moon { 24 } else { 15 };
            self.sparkles.push(CoinSparkle {
                x: cx,
                y: cy,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed - if moon { 0.55 } else { 0.45 },
                size: if moon && i % 2 == 0 { 3.0 } else { 2.0 },
                color,
                life: max_life,
                max_life,
            });
        }
        if moon {
            self.rings.push(ChimeRing {
                x: cx,
                y: cy,
                radius: 5.0,
                life: 22,
                max_life: 22,
            });
        }
    }

    fn step(&mut self, game: &Game) -> Option<CoinSfx> {
        for sp in &mut self.sparkles {
            sp.x += sp.vx;
            sp.y += sp.vy;
            sp.vx *= 0.93;
            sp.vy *= 0.93;
            sp.life = sp.life.saturating_sub(1);
        }
        self.sparkles.retain(|sp| sp.life > 0);

        for ring in &mut self.rings {
            ring.radius += 1.35;
            ring.life = ring.life.saturating_sub(1);
        }
        self.rings.retain(|r| r.life > 0);

        let mut sfx = None;
        for (idx, coin) in game.level.coins.iter().enumerate() {
            let now = game.state.is_coin_collected(idx);
            let word = idx / 64;
            let bit = idx % 64;
            let prev = self
                .prev_collected
                .get(word)
                .is_some_and(|w| (w & (1u64 << bit)) != 0);
            if now && !prev {
                let (bx, by, bw, bh) = Level::coin_box(coin);
                let cx = (bx + bw / 2) as f32 / SUB as f32;
                let cy = (by + bh / 2) as f32 / SUB as f32;
                match coin.kind {
                    CoinKind::Coin => {
                        self.spawn_coin_burst(cx, cy, false);
                        if sfx.is_none() {
                            sfx = Some(CoinSfx::Coin);
                        }
                    }
                    CoinKind::MoonCoin => {
                        self.spawn_coin_burst(cx, cy, true);
                        sfx = Some(CoinSfx::MoonCoin);
                    }
                }
            }
        }
        self.prev_collected.clone_from(&game.state.collected_coins);
        sfx
    }

    fn draw(&self, cx: i32, cy: i32) {
        for ring in &self.rings {
            let alpha = (ring.life as f32 / ring.max_life as f32).clamp(0.0, 1.0);
            draw_circle_lines(
                (ring.x - cx as f32).round(),
                (ring.y - cy as f32).round(),
                ring.radius,
                1.0,
                Color::new(1.0, 0.96, 0.72, alpha * 0.85),
            );
        }
        for sp in &self.sparkles {
            let alpha = (sp.life as f32 / sp.max_life as f32).clamp(0.0, 1.0);
            let mut col = sp.color;
            col.a = alpha;
            let sx = (sp.x - cx as f32).round();
            let sy = (sp.y - cy as f32).round();
            draw_rectangle(sx, sy, sp.size, sp.size, col);
        }
    }
}

#[derive(Clone, Copy)]
struct SprintGhost {
    x: f32,
    y: f32,
    fox_frame: usize,
    flip_x: bool,
    life: u8,
    max_life: u8,
}

#[derive(Clone, Copy)]
struct SprintParticle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    w: f32,
    h: f32,
    color: Color,
    life: u8,
    max_life: u8,
}

/// Frontend-only visual feedback when reaching top sprint speed.
struct SprintFx {
    active: bool,
    burst_flash: u8,
    ghosts: Vec<SprintGhost>,
    particles: Vec<SprintParticle>,
    rng: u32,
}

impl SprintFx {
    fn new() -> Self {
        Self {
            active: false,
            burst_flash: 0,
            ghosts: Vec::new(),
            particles: Vec::new(),
            rng: 0x1234_5678,
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.burst_flash = 0;
        self.ghosts.clear();
        self.particles.clear();
    }

    fn next_unit(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.rng >> 8) & 0xFFFF) as f32 / 65536.0
    }

    /// Advance one 60 Hz tick.
    fn step(&mut self, game: &Game) {
        let s = &game.state;
        let p = &s.player;
        self.burst_flash = self.burst_flash.saturating_sub(1);

        for g in &mut self.ghosts {
            g.life = g.life.saturating_sub(1);
        }
        self.ghosts.retain(|g| g.life > 0);

        for pt in &mut self.particles {
            pt.x += pt.vx;
            pt.y += pt.vy;
            pt.vx *= 0.92;
            pt.life = pt.life.saturating_sub(1);
        }
        self.particles.retain(|pt| pt.life > 0);

        let at_top_sprint = is_top_sprint(game);

        if at_top_sprint {
            let px = p.x as f32 / SUB as f32;
            let py = p.y as f32 / SUB as f32;
            let dir = if p.vx >= 0 { 1.0 } else { -1.0 };
            let back_x = if dir > 0.0 { px - 1.0 } else { px + 13.0 };

            // Activation burst on crossing into top sprint speed.
            if !self.active {
                self.burst_flash = 8;
                for i in 0..8 {
                    let spread = (i as f32 - 3.5) * 0.22;
                    let spd = 0.7 + self.next_unit() * 0.9;
                    let gold = i % 2 == 0;
                    self.particles.push(SprintParticle {
                        x: back_x,
                        y: py + 8.0 + (i as f32 - 3.5) * 2.2,
                        vx: -dir * spd,
                        vy: spread - 0.15,
                        w: if gold { 2.0 } else { 3.0 },
                        h: if gold { 2.0 } else { 1.0 },
                        color: if gold {
                            Color::new(1.0, 0.90, 0.45, 1.0)
                        } else {
                            Color::new(0.84, 0.93, 1.0, 1.0)
                        },
                        life: 14 + (i as u8 % 5),
                        max_life: 18,
                    });
                }
            }

            // Subtle moonlight-gold afterimage trail behind the fox.
            let ph = game.player_h_px() as f32;
            let stand_h = game.feel.player_h as f32;
            if s.frame.is_multiple_of(3) {
                self.ghosts.push(SprintGhost {
                    x: px,
                    y: py + ph - stand_h,
                    fox_frame: player_fox_frame(game),
                    flip_x: p.facing < 0,
                    life: 9,
                    max_life: 9,
                });
            }

            // Ongoing breeze streaks and heel/scarf sparkles.
            if s.frame.is_multiple_of(3) {
                let jitter_y = self.next_unit() * (ph - 4.0).max(4.0);
                let streak_w = 4.0 + (self.next_unit() * 4.0).floor();
                let streak_spd = 0.6 + self.next_unit() * 0.5;
                self.particles.push(SprintParticle {
                    x: back_x - dir * 2.0,
                    y: py + 2.0 + jitter_y,
                    vx: -dir * streak_spd,
                    vy: 0.0,
                    w: streak_w,
                    h: 1.0,
                    color: Color::new(0.95, 0.98, 1.0, 0.9),
                    life: 10,
                    max_life: 10,
                });
            }
            if s.frame.is_multiple_of(4) {
                let y_spawn = if p.on_ground {
                    py + ph - 3.0 + self.next_unit() * 2.0
                } else {
                    py + ph * 0.4 + self.next_unit() * 6.0
                };
                let spark_spd = 0.4 + self.next_unit() * 0.5;
                self.particles.push(SprintParticle {
                    x: back_x,
                    y: y_spawn,
                    vx: -dir * spark_spd,
                    vy: if p.on_ground { -0.25 } else { 0.1 },
                    w: 2.0,
                    h: 2.0,
                    color: Color::new(1.0, 0.92, 0.52, 1.0),
                    life: 12,
                    max_life: 12,
                });
            }
        } else if s.status == Status::Playing && p.sliding && p.on_ground && p.vx.abs() > 140 {
            // Cozy sunlit dust puffs kicked up behind the sliding fox's boots.
            if s.frame.is_multiple_of(4) {
                let px = p.x as f32 / SUB as f32;
                let py = p.y as f32 / SUB as f32;
                let pw = game.feel.player_w as f32;
                let ph = game.player_h_px() as f32;
                let dir = if p.vx < 0 { -1.0 } else { 1.0 };
                let tail_x = if dir > 0.0 { px } else { px + pw - 2.0 };
                let jitter = self.next_unit() * 0.35;
                self.particles.push(SprintParticle {
                    x: tail_x,
                    y: py + ph - 3.0,
                    vx: -dir * (0.35 + jitter),
                    vy: -0.35 - jitter * 0.4,
                    w: 3.0,
                    h: 3.0,
                    color: Color::new(0.99, 0.96, 0.85, 0.92),
                    life: 13,
                    max_life: 13,
                });
            }
        }

        self.active = at_top_sprint;
    }

    fn draw_behind_player(&self, art: &Art, cx: i32, cy: i32) {
        for g in &self.ghosts {
            let t = g.life as f32 / g.max_life as f32;
            let tint = Color::new(1.0, 0.94, 0.68, 0.34 * t);
            draw_texture_ex(
                &art.fox,
                g.x.floor() - cx as f32 - 6.0,
                g.y.floor() - cy as f32 - 3.0,
                tint,
                DrawTextureParams {
                    source: Some(Rect::new((g.fox_frame as f32) * 24.0, 0.0, 24.0, 28.0)),
                    flip_x: g.flip_x,
                    ..Default::default()
                },
            );
        }
        for pt in &self.particles {
            let t = pt.life as f32 / pt.max_life as f32;
            let c = Color::new(pt.color.r, pt.color.g, pt.color.b, pt.color.a * t);
            draw_rectangle(
                pt.x.floor() - cx as f32,
                pt.y.floor() - cy as f32,
                pt.w,
                pt.h,
                c,
            );
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EnemySprite {
    Walker,
    Hopper,
    Roller,
    Bird,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DefeatSfx {
    Release,
    Compact,
    Stomp,
    Knock(usize),
}

#[derive(Clone, Copy)]
struct EntitySnap {
    id: u32,
    sprite: Option<EnemySprite>,
    x: f32,
    y: f32,
    cx: f32,
    cy: f32,
    vx: f32,
    w: f32,
    h: f32,
    sprite_ox: f32,
    sprite_oy: f32,
    frame: f32,
    flip_x: bool,
    roller_state: Option<i64>,
    stone_state: Option<i64>,
    is_moving_shell: bool,
    is_carried_roller: bool,
}

#[derive(Clone, Copy)]
struct TumbleCorpse {
    sprite: Option<EnemySprite>,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    w: f32,
    h: f32,
    sprite_ox: f32,
    sprite_oy: f32,
    frame: f32,
    flip_x: bool,
    life: u8,
}

#[derive(Clone, Copy)]
struct SquishCorpse {
    sprite: Option<EnemySprite>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    sprite_ox: f32,
    sprite_oy: f32,
    frame: f32,
    flip_x: bool,
    life: u8,
}

#[derive(Clone, Copy)]
struct ImpactFlash {
    x: f32,
    y: f32,
    radius: f32,
    life: u8,
    max_life: u8,
    gold: bool,
}

#[derive(Clone, Copy)]
struct DefeatParticle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    gravity: f32,
    w: f32,
    h: f32,
    color: Color,
    life: u8,
    max_life: u8,
}

fn is_moving_knock_entity(e: &Entity) -> bool {
    match e.kind.as_str() {
        "roller" => {
            let state = e.vars.get("state").copied().unwrap_or(0);
            state == 2 || (state == 1 && (e.vx != 0 || e.vy != 0 || !e.on_ground))
        }
        "stone" => {
            let state = e.vars.get("state").copied().unwrap_or(0);
            state == 1 || (state != 2 && !e.on_ground)
        }
        _ => false,
    }
}

fn is_carried_roller_entity(e: &Entity) -> bool {
    e.kind == "roller" && e.vars.get("state").copied().unwrap_or(0) == 3
}

fn bird_anim(frame: u64, e: &Entity) -> (f32, bool) {
    let facing_left = if e.vx != 0 {
        e.vx < 0
    } else {
        e.vars.get("facing").copied().unwrap_or(-1) < 0
    };
    let f = if e.vy > 64 {
        // Sleek swept-back swoop/dive pose while descending briskly.
        3.0
    } else {
        // Buoyant 4-step wingbeat cycle; beats slightly faster when climbing or hovering.
        const FLAP: [f32; 4] = [0.0, 1.0, 2.0, 1.0];
        let period = if e.vy < -48 || (e.vx == 0 && e.vy == 0) {
            5
        } else {
            7
        };
        let phase = (frame + u64::from(e.id) * 5) / period;
        FLAP[(phase as usize) % FLAP.len()]
    };
    (f, facing_left)
}

fn snapshot_entity(game: &Game, e: &Entity) -> EntitySnap {
    let s = &game.state;
    let def = &game.level.defs[&e.kind];
    let x = e.x as f32 / SUB as f32;
    let y = e.y as f32 / SUB as f32;
    let w = def.w as f32;
    let h = def.h as f32;
    let (sprite, sprite_ox, sprite_oy, frame, flip_x) = match e.kind.as_str() {
        "walker" => {
            let f = if e.vx != 0 {
                ((s.frame / 10) % 2) as f32
            } else {
                0.0
            };
            let left = if e.vx != 0 {
                e.vx < 0
            } else {
                e.vars.get("dir").copied().unwrap_or(-1) < 0
            };
            (Some(EnemySprite::Walker), -2.0, -1.0, f, left)
        }
        "hopper" => {
            let f = if e.on_ground { 0.0 } else { 1.0 };
            let left = if e.vx != 0 {
                e.vx < 0
            } else {
                s.player.x < e.x
            };
            (Some(EnemySprite::Hopper), -2.0, -3.0, f, left)
        }
        "roller" => {
            let state = e.vars.get("state").copied().unwrap_or(0);
            let dir = e.vars.get("dir").copied().unwrap_or(-1);
            let left = if state == 3 {
                s.player.facing < 0
            } else if e.vx != 0 {
                e.vx < 0
            } else {
                dir < 0
            };
            let f = match state {
                0 => {
                    if e.vx != 0 {
                        ((s.frame / 10) % 2) as f32
                    } else {
                        0.0
                    }
                }
                1 | 3 => 2.0,
                _ => {
                    const SPIN: [f32; 3] = [2.0, 4.0, 5.0];
                    SPIN[((s.frame / 3) as usize) % SPIN.len()]
                }
            };
            (Some(EnemySprite::Roller), -2.0, -1.0, f, left)
        }
        "bird" => {
            let (f, left) = bird_anim(s.frame, e);
            (Some(EnemySprite::Bird), -2.0, -2.0, f, left)
        }
        _ => (None, 0.0, 0.0, 0.0, false),
    };
    EntitySnap {
        id: e.id,
        sprite,
        x,
        y,
        cx: x + w * 0.5,
        cy: y + h * 0.5,
        vx: e.vx as f32 / SUB as f32,
        w,
        h,
        sprite_ox,
        sprite_oy,
        frame,
        flip_x,
        roller_state: (e.kind == "roller").then(|| e.vars.get("state").copied().unwrap_or(0)),
        stone_state: (e.kind == "stone").then(|| e.vars.get("state").copied().unwrap_or(0)),
        is_moving_shell: is_moving_knock_entity(e),
        is_carried_roller: is_carried_roller_entity(e),
    }
}

/// Frontend-only visual & audio feedback when enemies are defeated or compacted into a shell.
struct DefeatFx {
    prev: Vec<EntitySnap>,
    prev_arrows: Vec<ArrowSnap>,
    prev_next_arrow_id: u32,
    tumbles: Vec<TumbleCorpse>,
    squishes: Vec<SquishCorpse>,
    flashes: Vec<ImpactFlash>,
    particles: Vec<DefeatParticle>,
    shell_combos: BTreeMap<u32, u8>,
    compact_pulses: BTreeMap<u32, u8>,
}

impl DefeatFx {
    fn new() -> Self {
        Self {
            prev: Vec::new(),
            prev_arrows: Vec::new(),
            prev_next_arrow_id: 0,
            tumbles: Vec::new(),
            squishes: Vec::new(),
            flashes: Vec::new(),
            particles: Vec::new(),
            shell_combos: BTreeMap::new(),
            compact_pulses: BTreeMap::new(),
        }
    }

    fn reset(&mut self, game: &Game) {
        self.tumbles.clear();
        self.squishes.clear();
        self.flashes.clear();
        self.particles.clear();
        self.shell_combos.clear();
        self.compact_pulses.clear();
        self.sync(game);
    }

    fn compact_pulse(&self, id: u32) -> u8 {
        self.compact_pulses.get(&id).copied().unwrap_or(0)
    }

    fn sync(&mut self, game: &Game) {
        self.prev_arrows = snapshot_arrows(game);
        self.prev_next_arrow_id = game.state.next_arrow_id;
        self.prev = game
            .state
            .entities
            .iter()
            .filter(|e| {
                !game.level.defs[&e.kind].platform
                    && !matches!(
                        e.kind.as_str(),
                        "bouncer" | "hidden_bouncer" | "moonwing_cloak" | "starlight_bow"
                    )
            })
            .map(|e| snapshot_entity(game, e))
            .collect();
    }

    fn spawn_knock_burst(&mut self, x: f32, y: f32) {
        self.flashes.push(ImpactFlash {
            x,
            y,
            radius: 10.0,
            life: 8,
            max_life: 8,
            gold: true,
        });
        const DIRS: [(f32, f32); 8] = [
            (-1.5, -1.6),
            (1.5, -1.6),
            (-1.9, -0.4),
            (1.9, -0.4),
            (-1.1, -2.2),
            (1.1, -2.2),
            (-0.8, 0.9),
            (0.8, 0.9),
        ];
        for (i, &(vx, vy)) in DIRS.iter().enumerate() {
            let gold = i % 2 == 0;
            self.particles.push(DefeatParticle {
                x,
                y,
                vx,
                vy,
                gravity: 0.08,
                w: if gold { 2.0 } else { 3.0 },
                h: 2.0,
                color: if gold {
                    Color::new(1.0, 0.90, 0.45, 1.0)
                } else {
                    Color::new(1.0, 0.99, 0.92, 1.0)
                },
                life: 14 + (i as u8 % 5),
                max_life: 18,
            });
        }
    }

    fn spawn_stomp_puff(&mut self, x: f32, y: f32) {
        self.flashes.push(ImpactFlash {
            x,
            y,
            radius: 6.0,
            life: 5,
            max_life: 5,
            gold: false,
        });
        const PUFFS: [(f32, f32); 5] = [
            (-1.2, -0.5),
            (1.2, -0.5),
            (-0.7, -1.0),
            (0.7, -1.0),
            (0.0, -1.2),
        ];
        for (i, &(vx, vy)) in PUFFS.iter().enumerate() {
            self.particles.push(DefeatParticle {
                x,
                y,
                vx,
                vy,
                gravity: 0.03,
                w: if i % 2 == 0 { 3.0 } else { 2.0 },
                h: 2.0,
                color: Color::new(0.98, 0.97, 0.90, 0.95),
                life: 11 + (i as u8 % 4),
                max_life: 14,
            });
        }
    }

    fn spawn_compact_burst(&mut self, x: f32, y: f32) {
        self.flashes.push(ImpactFlash {
            x,
            y,
            radius: 7.0,
            life: 6,
            max_life: 6,
            gold: true,
        });
        const SNAPS: [(f32, f32); 6] = [
            (-1.6, -0.35),
            (1.6, -0.35),
            (-1.2, -1.0),
            (1.2, -1.0),
            (-0.7, 0.2),
            (0.7, 0.2),
        ];
        for (i, &(vx, vy)) in SNAPS.iter().enumerate() {
            let gold = i < 4 && i % 2 == 0;
            self.particles.push(DefeatParticle {
                x,
                y,
                vx,
                vy,
                gravity: 0.04,
                w: if gold { 2.0 } else { 3.0 },
                h: 2.0,
                color: if gold {
                    Color::new(1.0, 0.91, 0.48, 1.0)
                } else {
                    Color::new(0.98, 0.97, 0.90, 0.95)
                },
                life: 10 + (i as u8 % 4),
                max_life: 13,
            });
        }
    }

    fn step(&mut self, game: &Game) -> Option<DefeatSfx> {
        let level_h = game.level.height_px() as f32;

        for life in self.compact_pulses.values_mut() {
            *life = life.saturating_sub(1);
        }
        self.compact_pulses.retain(|_, life| *life > 0);

        for t in &mut self.tumbles {
            t.x += t.vx;
            t.y += t.vy;
            t.vy = (t.vy + 0.19).min(4.6);
            t.life = t.life.saturating_sub(1);
        }
        self.tumbles.retain(|t| t.life > 0 && t.y < level_h + 28.0);

        let mut finished_squishes = Vec::new();
        for sq in &mut self.squishes {
            sq.life = sq.life.saturating_sub(1);
            if sq.life == 0 {
                finished_squishes.push((sq.x + sq.w * 0.5, sq.y + sq.h - 2.0));
            }
        }
        self.squishes.retain(|sq| sq.life > 0);
        for (px, py) in finished_squishes {
            for (vx, vy) in [(-0.7, -0.6), (0.7, -0.6), (-0.3, -1.0), (0.3, -1.0)] {
                self.particles.push(DefeatParticle {
                    x: px,
                    y: py,
                    vx,
                    vy,
                    gravity: 0.02,
                    w: 2.0,
                    h: 2.0,
                    color: Color::new(0.99, 0.98, 0.90, 0.9),
                    life: 10,
                    max_life: 10,
                });
            }
        }

        for fl in &mut self.flashes {
            fl.life = fl.life.saturating_sub(1);
        }
        self.flashes.retain(|fl| fl.life > 0);

        for pt in &mut self.particles {
            pt.x += pt.vx;
            pt.y += pt.vy;
            pt.vx *= 0.93;
            pt.vy += pt.gravity;
            pt.life = pt.life.saturating_sub(1);
        }
        self.particles.retain(|pt| pt.life > 0);

        // Snapshot current entities to compare against previous frame (skipping platforms and pickups).
        let curr_arrows = snapshot_arrows(game);
        let prev_arrows = std::mem::replace(&mut self.prev_arrows, curr_arrows.clone());
        let arrow_fired_this_frame = game.state.next_arrow_id > self.prev_next_arrow_id;
        self.prev_next_arrow_id = game.state.next_arrow_id;
        let curr: Vec<EntitySnap> = game
            .state
            .entities
            .iter()
            .filter(|e| {
                !game.level.defs[&e.kind].platform
                    && !matches!(
                        e.kind.as_str(),
                        "bouncer" | "hidden_bouncer" | "moonwing_cloak" | "starlight_bow"
                    )
            })
            .map(|e| snapshot_entity(game, e))
            .collect();

        let prev = std::mem::take(&mut self.prev);
        let mut sfx: Option<DefeatSfx> = None;

        for old in &prev {
            if curr.iter().any(|c| c.id == old.id) {
                continue;
            }
            // Ignore enemies that simply fell into a pit.
            if old.y >= level_h - 8.0 {
                continue;
            }

            // Look for a moving shell that could have hit this enemy (either still alive now, or
            // also destroyed this frame in a mutual shell collision).
            let mut killer: Option<(u32, f32, f32, f32, f32)> = None;
            for cand in curr.iter().filter(|c| c.id != old.id && c.is_moving_shell) {
                let dx = cand.cx - old.cx;
                let dy = cand.cy - old.cy;
                if dx.abs() <= 26.0 && dy.abs() <= 28.0 {
                    let dist2 = dx * dx + dy * dy;
                    if killer.is_none_or(|k| dist2 < k.4) {
                        killer = Some((cand.id, cand.cx, cand.cy, cand.vx, dist2));
                    }
                }
            }
            for cand in prev
                .iter()
                .filter(|c| c.id != old.id && (c.is_moving_shell || c.is_carried_roller))
            {
                if curr.iter().any(|live| live.id == cand.id) {
                    continue;
                }
                let dx = cand.cx - old.cx;
                let dy = cand.cy - old.cy;
                if dx.abs() <= 26.0 && dy.abs() <= 28.0 {
                    let dist2 = dx * dx + dy * dy;
                    if killer.is_none_or(|k| dist2 < k.4) {
                        killer = Some((cand.id, cand.cx, cand.cy, cand.vx, dist2));
                    }
                }
            }
            // If this removed entity was struck by a Starlight Arrow (either an in-flight arrow
            // that disappeared this frame, or a point-blank arrow fired this frame), give it a
            // crisp knock-burst and tumble along the arrow's trajectory.
            if killer.is_none() {
                for a in &prev_arrows {
                    if curr_arrows.iter().any(|live| live.id == a.id) {
                        continue;
                    }
                    let dir = if a.facing < 0 { -1.0 } else { 1.0 };
                    let pred_x = a.cx + dir * 5.5;
                    let dx = pred_x - old.cx;
                    let dy = a.cy - old.cy;
                    if dx.abs() <= 24.0 && dy.abs() <= 20.0 {
                        let dist2 = dx * dx + dy * dy;
                        if killer.is_none_or(|k| dist2 < k.4) {
                            killer = Some((0, pred_x, a.cy, dir * 5.5, dist2));
                        }
                    }
                }
                if killer.is_none() && arrow_fired_this_frame {
                    let p = &game.state.player;
                    let dir = if p.facing < 0 { -1.0 } else { 1.0 };
                    let pcx = (p.x + game.feel.player_w * SUB / 2) as f32 / SUB as f32;
                    let ay = (p.y as f32 / SUB as f32) + if p.crouching { 8.5 } else { 15.5 };
                    let dx = (old.cx - pcx) * dir;
                    let dy = ay - old.cy;
                    if (-4.0..=30.0).contains(&dx) && dy.abs() <= 20.0 {
                        killer = Some((0, pcx + dir * 10.0, ay, dir * 5.5, dx * dx + dy * dy));
                    }
                }
            }
            // If this removed entity was defeated by the butt-sliding player, treat it as a
            // knock-kill with tumbling corpse and ascending combo chime.
            if killer.is_none() && game.state.player.sliding {
                let p = &game.state.player;
                let pcx = (p.x + game.feel.player_w * SUB / 2) as f32 / SUB as f32;
                let pcy = (p.y + game.player_h_sub() / 2) as f32 / SUB as f32;
                let dx = pcx - old.cx;
                let dy = pcy - old.cy;
                if dx.abs() <= 28.0 && dy.abs() <= 28.0 {
                    let pvx = p.vx as f32 / SUB as f32;
                    killer = Some((0, pcx, pcy, pvx, dx * dx + dy * dy));
                }
            }
            // If this removed entity was itself a carried roller destroyed on impact with a
            // removed enemy, tumble it away from that enemy as well.
            if killer.is_none() && old.is_carried_roller {
                for cand in prev.iter().filter(|c| c.id != old.id) {
                    if curr.iter().any(|live| live.id == cand.id) {
                        continue;
                    }
                    let dx = cand.cx - old.cx;
                    let dy = cand.cy - old.cy;
                    if dx.abs() <= 26.0 && dy.abs() <= 28.0 {
                        let dist2 = dx * dx + dy * dy;
                        if killer.is_none_or(|k| dist2 < k.4) {
                            killer = Some((cand.id, cand.cx, cand.cy, cand.vx, dist2));
                        }
                    }
                }
            }

            if let Some((killer_id, kx, ky, kvx, _)) = killer {
                let knock_dir = if old.is_moving_shell || old.is_carried_roller {
                    if old.cx < kx { -1.0 } else { 1.0 }
                } else if kvx.abs() > 0.1 {
                    kvx.signum()
                } else if old.cx >= kx {
                    1.0
                } else {
                    -1.0
                };
                self.tumbles.push(TumbleCorpse {
                    sprite: old.sprite,
                    x: old.x,
                    y: old.y,
                    vx: knock_dir * 0.95,
                    vy: -2.8,
                    w: old.w,
                    h: old.h,
                    sprite_ox: old.sprite_ox,
                    sprite_oy: old.sprite_oy,
                    frame: old.frame,
                    flip_x: old.flip_x,
                    life: 120,
                });
                self.spawn_knock_burst((old.cx + kx) * 0.5, (old.cy + ky) * 0.5);

                let combo_entry = self.shell_combos.entry(killer_id).or_insert(0);
                let step_idx = (*combo_entry as usize).min(KNOCK_COMBO_FREQS.len() - 1);
                *combo_entry = combo_entry.saturating_add(1);
                sfx = match sfx {
                    Some(DefeatSfx::Knock(prev)) if prev >= step_idx => {
                        Some(DefeatSfx::Knock(prev))
                    }
                    _ => Some(DefeatSfx::Knock(step_idx)),
                };
            } else {
                // Stomped by the player.
                self.squishes.push(SquishCorpse {
                    sprite: old.sprite,
                    x: old.x,
                    y: old.y,
                    w: old.w,
                    h: old.h,
                    sprite_ox: old.sprite_ox,
                    sprite_oy: old.sprite_oy,
                    frame: old.frame,
                    flip_x: old.flip_x,
                    life: 16,
                });
                self.spawn_stomp_puff(old.cx, old.y + old.h * 0.5);
                if sfx.is_none() {
                    sfx = Some(DefeatSfx::Stomp);
                }
            }
        }

        // Detect rollers compacted into a curled shell (walking 0 -> 1 or rolling 2 -> 1)
        // or released/kicked (carried 3 -> 1/2, or curled 1 -> rolling 2).
        for cur in &curr {
            let Some(old) = prev.iter().find(|p| p.id == cur.id) else {
                continue;
            };
            match (old.roller_state, cur.roller_state) {
                (Some(0) | Some(2), Some(1)) => {
                    self.compact_pulses.insert(cur.id, 6);
                    self.spawn_compact_burst(cur.cx, cur.y + cur.h * 0.4);
                    if sfx.is_none() {
                        sfx = Some(DefeatSfx::Compact);
                    }
                }
                (Some(3), Some(1) | Some(2)) | (Some(1), Some(2)) if sfx.is_none() => {
                    sfx = Some(DefeatSfx::Release);
                }
                _ => {}
            }
            if matches!(
                (old.stone_state, cur.stone_state),
                (Some(2), Some(0) | Some(1))
            ) && sfx.is_none()
            {
                sfx = Some(DefeatSfx::Release);
            }
        }

        // Reset combo counters for shells that stopped moving or left the level, and for the
        // sliding player (id 0) once the slide ends.
        let player_sliding = game.state.player.sliding;
        self.shell_combos.retain(|id, _| {
            (*id == 0 && player_sliding) || curr.iter().any(|c| c.id == *id && c.is_moving_shell)
        });
        self.compact_pulses
            .retain(|id, _| curr.iter().any(|c| c.id == *id));
        self.prev = curr;
        sfx
    }

    fn sprite_tex(art: &Art, sprite: EnemySprite) -> &Texture2D {
        match sprite {
            EnemySprite::Walker => &art.walker,
            EnemySprite::Hopper => &art.hopper,
            EnemySprite::Roller => &art.roller,
            EnemySprite::Bird => &art.bird,
        }
    }

    fn draw(&self, art: &Art, cx: i32, cy: i32) {
        for sq in &self.squishes {
            let alpha = if sq.life <= 5 {
                sq.life as f32 / 5.0
            } else {
                1.0
            };
            let tint = Color::new(1.0, 1.0, 1.0, alpha);
            let sx = sq.x.floor() - cx as f32;
            let sy = sq.y.floor() - cy as f32;
            if let Some(sprite) = sq.sprite {
                let squish_h = 7.0;
                draw_texture_ex(
                    Self::sprite_tex(art, sprite),
                    sx + sq.sprite_ox,
                    sy + sq.sprite_oy + (16.0 - squish_h),
                    tint,
                    DrawTextureParams {
                        source: Some(Rect::new(sq.frame * 18.0, 0.0, 18.0, 16.0)),
                        dest_size: Some(vec2(18.0, squish_h)),
                        flip_x: sq.flip_x,
                        ..Default::default()
                    },
                );
            } else {
                draw_rectangle(
                    sx,
                    sy + sq.h * 0.5,
                    sq.w,
                    sq.h * 0.5,
                    Color::new(1.0, 0.0, 1.0, alpha),
                );
            }
        }

        for t in &self.tumbles {
            let sx = t.x.floor() - cx as f32;
            let sy = t.y.floor() - cy as f32;
            if let Some(sprite) = t.sprite {
                draw_texture_ex(
                    Self::sprite_tex(art, sprite),
                    sx + t.sprite_ox,
                    sy + t.sprite_oy,
                    WHITE,
                    DrawTextureParams {
                        source: Some(Rect::new(t.frame * 18.0, 0.0, 18.0, 16.0)),
                        flip_x: t.flip_x,
                        flip_y: true,
                        ..Default::default()
                    },
                );
            } else {
                draw_rectangle(sx, sy, t.w, t.h, MAGENTA);
            }
        }

        for fl in &self.flashes {
            let progress = 1.0 - fl.life as f32 / fl.max_life as f32;
            let r = (fl.radius * (0.45 + progress * 0.85)).round();
            let sx = fl.x.floor() - cx as f32;
            let sy = fl.y.floor() - cy as f32;
            let alpha = (fl.life as f32 / fl.max_life as f32).min(1.0);
            let outer = if fl.gold {
                Color::new(1.0, 0.89, 0.42, alpha)
            } else {
                Color::new(0.98, 0.97, 0.88, alpha)
            };
            let core = Color::new(1.0, 1.0, 0.96, alpha);
            // Crisp 16-bit 4-point starburst cross + bright center pixel cluster.
            draw_rectangle(sx - r, sy - 1.0, r * 2.0 + 1.0, 3.0, outer);
            draw_rectangle(sx - 1.0, sy - r, 3.0, r * 2.0 + 1.0, outer);
            let inner = (r * 0.5).max(1.0).floor();
            draw_rectangle(sx - inner, sy, inner * 2.0 + 1.0, 1.0, core);
            draw_rectangle(sx, sy - inner, 1.0, inner * 2.0 + 1.0, core);
        }

        for pt in &self.particles {
            let t = pt.life as f32 / pt.max_life as f32;
            let c = Color::new(pt.color.r, pt.color.g, pt.color.b, pt.color.a * t);
            draw_rectangle(
                pt.x.floor() - cx as f32,
                pt.y.floor() - cy as f32,
                pt.w,
                pt.h,
                c,
            );
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlayerDeathSfx {
    Hit,
    Pit,
}

#[derive(Clone, Copy)]
struct PlayerHitTumble {
    x: f32,
    y: f32,
    vy: f32,
    flip_x: bool,
    freeze: u8,
    life: u8,
}

/// Frontend-only visual & audio feedback when the player is hit by an enemy or falls into a pit.
struct PlayerDeathFx {
    prev_status: Status,
    active: bool,
    ticks: u16,
    restart_delay: u16,
    hit_tumble: Option<PlayerHitTumble>,
    flashes: Vec<ImpactFlash>,
    particles: Vec<DefeatParticle>,
}

impl PlayerDeathFx {
    /// Max 60 Hz ticks after an enemy hit before automatically fading into a level restart.
    const HIT_RESTART_DELAY_TICKS: u16 = 66;
    /// Earliest 60 Hz tick an enemy-hit death may restart once the tumbling sprite leaves view.
    const HIT_MIN_RESTART_TICKS: u16 = 45;
    /// 60 Hz ticks after falling into a pit before automatically fading into a level restart.
    const PIT_RESTART_DELAY_TICKS: u16 = 38;

    fn new(game: &Game) -> Self {
        Self {
            prev_status: game.state.status,
            active: false,
            ticks: 0,
            restart_delay: 0,
            hit_tumble: None,
            flashes: Vec::new(),
            particles: Vec::new(),
        }
    }

    fn reset(&mut self, game: &Game) {
        self.prev_status = game.state.status;
        self.active = false;
        self.ticks = 0;
        self.restart_delay = 0;
        self.hit_tumble = None;
        self.flashes.clear();
        self.particles.clear();
    }

    fn hides_player(&self) -> bool {
        self.hit_tumble.is_some()
    }

    fn is_done(&self) -> bool {
        self.active
            && (self.ticks >= self.restart_delay
                || (self.hit_tumble.is_none()
                    && self.restart_delay == Self::HIT_RESTART_DELAY_TICKS
                    && self.ticks >= Self::HIT_MIN_RESTART_TICKS))
    }

    fn spawn_hit_fx(&mut self, px: f32, py: f32, pw: f32, ph: f32, stand_h: f32, flip_x: bool) {
        self.hit_tumble = Some(PlayerHitTumble {
            x: px,
            y: py + ph - stand_h,
            vy: -4.2,
            flip_x,
            freeze: 10,
            life: 140,
        });
        let cx = px + pw * 0.5;
        let cy = py + ph * 0.5;
        self.flashes.push(ImpactFlash {
            x: cx,
            y: cy,
            radius: 13.0,
            life: 10,
            max_life: 10,
            gold: true,
        });
        const SPARKS: [(f32, f32); 8] = [
            (-2.1, -1.8),
            (2.1, -1.8),
            (-2.4, -0.3),
            (2.4, -0.3),
            (-1.5, -2.5),
            (1.5, -2.5),
            (-1.2, 1.2),
            (1.2, 1.2),
        ];
        for (i, &(vx, vy)) in SPARKS.iter().enumerate() {
            let warm = i % 2 == 0;
            self.particles.push(DefeatParticle {
                x: cx,
                y: cy,
                vx,
                vy,
                gravity: 0.09,
                w: if warm { 3.0 } else { 2.0 },
                h: 2.0,
                color: if warm {
                    Color::new(1.0, 0.48, 0.36, 1.0)
                } else {
                    Color::new(1.0, 0.94, 0.58, 1.0)
                },
                life: 18 + (i as u8 % 5),
                max_life: 22,
            });
        }
    }

    fn spawn_pit_fx(&mut self, cx: f32, bottom_y: f32) {
        self.flashes.push(ImpactFlash {
            x: cx,
            y: bottom_y - 3.0,
            radius: 9.0,
            life: 9,
            max_life: 9,
            gold: false,
        });
        const PLUME: [(f32, f32); 10] = [
            (-1.6, -2.4),
            (1.6, -2.4),
            (-1.1, -3.3),
            (1.1, -3.3),
            (-0.5, -4.1),
            (0.5, -4.1),
            (-2.0, -1.8),
            (2.0, -1.8),
            (-0.2, -3.6),
            (0.2, -3.6),
        ];
        for (i, &(vx, vy)) in PLUME.iter().enumerate() {
            let color = match i % 3 {
                0 => Color::new(0.84, 0.94, 1.0, 0.95),
                1 => Color::new(0.99, 0.98, 0.90, 0.95),
                _ => Color::new(1.0, 0.90, 0.52, 0.95),
            };
            self.particles.push(DefeatParticle {
                x: cx + vx * 2.5,
                y: bottom_y - 2.0,
                vx: vx * 0.75,
                vy,
                gravity: 0.11,
                w: if i % 2 == 0 { 3.0 } else { 2.0 },
                h: if i % 3 == 0 { 3.0 } else { 2.0 },
                color,
                life: 26 + (i as u8 % 8),
                max_life: 33,
            });
        }
    }

    fn step(&mut self, game: &Game) -> Option<PlayerDeathSfx> {
        let level_h = game.level.height_px() as f32;

        if let Some(t) = &mut self.hit_tumble {
            if t.freeze > 0 {
                t.freeze -= 1;
            } else {
                t.y += t.vy;
                t.vy = (t.vy + 0.18).min(5.2);
                t.life = t.life.saturating_sub(1);
            }
            if t.life == 0 || t.y > level_h + 40.0 {
                self.hit_tumble = None;
            }
        }

        for fl in &mut self.flashes {
            fl.life = fl.life.saturating_sub(1);
        }
        self.flashes.retain(|fl| fl.life > 0);

        for pt in &mut self.particles {
            pt.x += pt.vx;
            pt.y += pt.vy;
            pt.vx *= 0.95;
            pt.vy += pt.gravity;
            pt.life = pt.life.saturating_sub(1);
        }
        self.particles.retain(|pt| pt.life > 0);

        let mut sfx = None;
        if self.prev_status == Status::Playing && game.state.status == Status::Dead {
            let p = &game.state.player;
            let px = p.x as f32 / SUB as f32;
            let py = p.y as f32 / SUB as f32;
            let pw = game.feel.player_w as f32;
            let ph = game.player_h_px() as f32;
            let stand_h = game.feel.player_h as f32;
            self.active = true;
            self.ticks = 0;
            if p.y > game.level.height_px() * SUB {
                self.restart_delay = Self::PIT_RESTART_DELAY_TICKS;
                self.spawn_pit_fx(px + pw * 0.5, level_h);
                sfx = Some(PlayerDeathSfx::Pit);
            } else {
                self.restart_delay = Self::HIT_RESTART_DELAY_TICKS;
                self.spawn_hit_fx(px, py, pw, ph, stand_h, p.facing < 0);
                sfx = Some(PlayerDeathSfx::Hit);
            }
        } else if self.active {
            self.ticks = self.ticks.saturating_add(1);
        }
        self.prev_status = game.state.status;
        sfx
    }

    fn draw(&self, art: &Art, cx: i32, cy: i32) {
        if let Some(t) = self.hit_tumble {
            let shudder = if t.freeze > 0 {
                if t.freeze % 2 == 0 { -1.0 } else { 1.0 }
            } else {
                0.0
            };
            let tint = if t.freeze > 0 && t.freeze % 2 == 1 {
                Color::new(1.0, 0.72, 0.62, 1.0)
            } else {
                WHITE
            };
            draw_texture_ex(
                &art.fox,
                t.x.floor() - cx as f32 - 6.0 + shudder,
                t.y.floor() - cy as f32 - 3.0,
                tint,
                DrawTextureParams {
                    source: Some(Rect::new(7.0 * 24.0, 0.0, 24.0, 28.0)),
                    flip_x: t.flip_x,
                    ..Default::default()
                },
            );
        }

        for fl in &self.flashes {
            let progress = 1.0 - fl.life as f32 / fl.max_life as f32;
            let r = (fl.radius * (0.45 + progress * 0.85)).round();
            let sx = fl.x.floor() - cx as f32;
            let sy = fl.y.floor() - cy as f32;
            let alpha = (fl.life as f32 / fl.max_life as f32).min(1.0);
            let outer = if fl.gold {
                Color::new(1.0, 0.52, 0.36, alpha)
            } else {
                Color::new(0.84, 0.94, 1.0, alpha)
            };
            let core = Color::new(1.0, 0.98, 0.90, alpha);
            draw_rectangle(sx - r, sy - 1.0, r * 2.0 + 1.0, 3.0, outer);
            draw_rectangle(sx - 1.0, sy - r, 3.0, r * 2.0 + 1.0, outer);
            let inner = (r * 0.5).max(1.0).floor();
            draw_rectangle(sx - inner, sy, inner * 2.0 + 1.0, 1.0, core);
            draw_rectangle(sx, sy - inner, 1.0, inner * 2.0 + 1.0, core);
        }

        for pt in &self.particles {
            let t = pt.life as f32 / pt.max_life as f32;
            let c = Color::new(pt.color.r, pt.color.g, pt.color.b, pt.color.a * t);
            draw_rectangle(
                pt.x.floor() - cx as f32,
                pt.y.floor() - cy as f32,
                pt.w,
                pt.h,
                c,
            );
        }
    }
}

#[derive(Clone, Copy)]
struct ChimeRing {
    x: f32,
    y: f32,
    radius: f32,
    life: u8,
    max_life: u8,
}

/// Frontend-only celebratory bell & victory outro when the player completes a level.
struct LevelClearFx {
    prev_status: Status,
    active: bool,
    ticks: u16,
    bell_x: f32,
    bell_y: f32,
    fox_x: f32,
    fox_feet_y: f32,
    fox_vy: f32,
    fox_ground_y: f32,
    fox_facing_left: bool,
    hopped: bool,
    trot_start_x: f32,
    rings: Vec<ChimeRing>,
    flashes: Vec<ImpactFlash>,
    particles: Vec<DefeatParticle>,
}

impl LevelClearFx {
    /// Total 60 Hz ticks for the celebratory outro before fading straight back to the overworld map.
    const OUTRO_DURATION_TICKS: u16 = 150;

    fn new(game: &Game) -> Self {
        Self {
            prev_status: game.state.status,
            active: false,
            ticks: 0,
            bell_x: 0.0,
            bell_y: 0.0,
            fox_x: 0.0,
            fox_feet_y: 0.0,
            fox_vy: 0.0,
            fox_ground_y: 0.0,
            fox_facing_left: false,
            hopped: false,
            trot_start_x: 0.0,
            rings: Vec::new(),
            flashes: Vec::new(),
            particles: Vec::new(),
        }
    }

    fn reset(&mut self, game: &Game) {
        self.prev_status = game.state.status;
        self.active = false;
        self.ticks = 0;
        self.hopped = false;
        self.rings.clear();
        self.flashes.clear();
        self.particles.clear();
    }

    fn hides_player(&self) -> bool {
        self.active
    }

    fn is_done(&self) -> bool {
        self.active && self.ticks >= Self::OUTRO_DURATION_TICKS
    }

    fn banner_alpha(&self) -> f32 {
        if !self.active || self.ticks < 45 {
            0.0
        } else {
            ((self.ticks - 45) as f32 / 22.0).clamp(0.0, 1.0)
        }
    }

    fn bell_sway_x(&self) -> f32 {
        if !self.active || self.ticks > 75 {
            0.0
        } else {
            let decay = 1.0 - self.ticks as f32 / 75.0;
            ((self.ticks as f32 * 0.55).sin() * 2.2 * decay).round()
        }
    }

    fn find_bell_pos(game: &Game) -> (f32, f32) {
        let lvl = &game.level;
        let secret = game.state.won_exit.as_deref() == Some(EXIT_SECRET);
        for r in 0..lvl.height {
            for c in 0..lvl.width {
                if secret && lvl.tile(c, r) == Tile::SecretGoal {
                    return ((c * TILE_PX + 8) as f32, (r * TILE_PX + 6) as f32);
                }
                if !secret && lvl.tile(c, r) == Tile::Goal {
                    // Bell hangs on the arm one tile left of the top goal post tile.
                    return ((c * TILE_PX - 11) as f32, (r * TILE_PX + 10) as f32);
                }
            }
        }
        let p = &game.state.player;
        (p.x as f32 / SUB as f32, p.y as f32 / SUB as f32)
    }

    fn find_ground_y(game: &Game, px: f32, feet_y: f32) -> f32 {
        let lvl = &game.level;
        let center_sub = ((px + game.feel.player_w as f32 * 0.5) * SUB as f32) as i32;
        let col = center_sub.div_euclid(superluna_core::TILE);
        let lx = center_sub.rem_euclid(superluna_core::TILE);
        let start_row = (feet_y.floor() as i32).div_euclid(TILE_PX).max(0);
        for r in start_row..lvl.height {
            if let Some(sy) = lvl.surface_y_at(col, r, lx) {
                return sy as f32 / SUB as f32;
            }
        }
        feet_y
    }

    fn spawn_bell_burst(&mut self) {
        self.rings.push(ChimeRing {
            x: self.bell_x,
            y: self.bell_y,
            radius: 4.0,
            life: 28,
            max_life: 28,
        });
        self.flashes.push(ImpactFlash {
            x: self.bell_x,
            y: self.bell_y,
            radius: 12.0,
            life: 12,
            max_life: 12,
            gold: true,
        });
        const DIRS: [(f32, f32); 10] = [
            (-1.8, -1.6),
            (1.8, -1.6),
            (-2.2, -0.3),
            (2.2, -0.3),
            (-1.3, -2.2),
            (1.3, -2.2),
            (-1.2, 1.0),
            (1.2, 1.0),
            (0.0, -2.4),
            (0.0, 1.3),
        ];
        for (i, &(vx, vy)) in DIRS.iter().enumerate() {
            let color = match i % 3 {
                0 => Color::new(1.0, 0.90, 0.42, 1.0),
                1 => Color::new(1.0, 0.99, 0.90, 1.0),
                _ => Color::new(0.84, 0.94, 1.0, 1.0),
            };
            self.particles.push(DefeatParticle {
                x: self.bell_x,
                y: self.bell_y,
                vx,
                vy,
                gravity: 0.055,
                w: if i % 2 == 0 { 2.0 } else { 3.0 },
                h: 2.0,
                color,
                life: 24 + (i as u8 % 10),
                max_life: 34,
            });
        }
    }

    /// Advance one 60 Hz tick. Returns `true` on the frame the level-clear outro begins.
    fn step(&mut self, game: &Game) -> bool {
        let mut triggered = false;
        if self.prev_status == Status::Playing && game.state.status == Status::Won {
            let p = &game.state.player;
            let (bx, by) = Self::find_bell_pos(game);
            let px = p.x as f32 / SUB as f32;
            let feet_y = (p.y + game.player_h_sub()) as f32 / SUB as f32;
            self.active = true;
            self.ticks = 0;
            self.bell_x = bx;
            self.bell_y = by;
            self.fox_x = px;
            self.fox_feet_y = feet_y;
            self.fox_vy = 0.0;
            self.fox_ground_y = Self::find_ground_y(game, px, feet_y);
            self.fox_facing_left = false;
            self.hopped = false;
            self.trot_start_x = px;
            self.rings.clear();
            self.flashes.clear();
            self.particles.clear();
            self.spawn_bell_burst();
            triggered = true;
        }
        self.prev_status = game.state.status;

        if !self.active {
            return false;
        }

        self.ticks = self.ticks.saturating_add(1);

        // Secondary resonant bell chime ring & gentle celebration sparkles.
        if self.ticks == 14 {
            self.rings.push(ChimeRing {
                x: self.bell_x,
                y: self.bell_y,
                radius: 4.0,
                life: 26,
                max_life: 26,
            });
        }
        if self.ticks <= 95 && self.ticks.is_multiple_of(8) {
            let side = if (self.ticks / 8).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            self.particles.push(DefeatParticle {
                x: self.bell_x + side * 4.0,
                y: self.bell_y + 2.0,
                vx: side * 0.55,
                vy: -0.75,
                gravity: 0.03,
                w: 2.0,
                h: 2.0,
                color: Color::new(1.0, 0.93, 0.52, 1.0),
                life: 24,
                max_life: 24,
            });
        }

        // Animate fox: descend to ground if airborne, do a happy victory hop, then trot past the
        // goal post and strike a celebratory pose.
        if self.fox_feet_y < self.fox_ground_y || self.fox_vy < 0.0 {
            self.fox_vy = (self.fox_vy + 0.22).min(4.2);
            self.fox_feet_y += self.fox_vy;
            if self.fox_feet_y >= self.fox_ground_y {
                self.fox_feet_y = self.fox_ground_y;
                self.fox_vy = 0.0;
            }
        } else if !self.hopped && self.ticks >= 8 {
            self.fox_vy = -2.35;
            self.hopped = true;
        } else if self.hopped && self.ticks >= 32 && self.fox_x < self.trot_start_x + 36.0 {
            let max_x = (game.level.width_px() - game.feel.player_w - 4) as f32;
            let next_x = (self.fox_x + 1.15).min(max_x);
            self.fox_x = next_x;
            self.fox_ground_y = Self::find_ground_y(game, self.fox_x, self.fox_feet_y);
            if self.ticks.is_multiple_of(7) {
                self.particles.push(DefeatParticle {
                    x: self.fox_x + 2.0,
                    y: self.fox_feet_y - 3.0,
                    vx: -0.35,
                    vy: -0.35,
                    gravity: 0.02,
                    w: 2.0,
                    h: 2.0,
                    color: Color::new(1.0, 0.92, 0.55, 0.95),
                    life: 16,
                    max_life: 16,
                });
            }
        }

        for ring in &mut self.rings {
            ring.radius += 1.05;
            ring.life = ring.life.saturating_sub(1);
        }
        self.rings.retain(|r| r.life > 0);

        for fl in &mut self.flashes {
            fl.life = fl.life.saturating_sub(1);
        }
        self.flashes.retain(|fl| fl.life > 0);

        for pt in &mut self.particles {
            pt.x += pt.vx;
            pt.y += pt.vy;
            pt.vx *= 0.96;
            pt.vy += pt.gravity;
            pt.life = pt.life.saturating_sub(1);
        }
        self.particles.retain(|pt| pt.life > 0);

        triggered
    }

    fn draw(&self, art: &Art, cx: i32, cy: i32) {
        if !self.active {
            return;
        }

        // Expanding golden chime rings around the ringing bell.
        for ring in &self.rings {
            let t = ring.life as f32 / ring.max_life as f32;
            let c = Color::new(1.0, 0.93, 0.52, t * 0.85);
            draw_circle_lines(ring.x - cx as f32, ring.y - cy as f32, ring.radius, 1.0, c);
        }

        // Celebratory fox animation (victory hop -> happy trot -> smiling paw-raise pose).
        let trotting = self.hopped
            && self.fox_vy == 0.0
            && self.fox_feet_y >= self.fox_ground_y
            && self.ticks >= 32
            && self.fox_x < self.trot_start_x + 35.5;
        let fox_frame: usize = if trotting {
            const TROT: [usize; 4] = [2, 3, 4, 3];
            TROT[((self.ticks / 6) as usize) % TROT.len()]
        } else {
            8
        };
        draw_texture_ex(
            &art.fox,
            self.fox_x.floor() - cx as f32 - 6.0,
            self.fox_feet_y.floor() - cy as f32 - 27.0,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new((fox_frame as f32) * 24.0, 0.0, 24.0, 28.0)),
                flip_x: self.fox_facing_left,
                ..Default::default()
            },
        );

        for fl in &self.flashes {
            let progress = 1.0 - fl.life as f32 / fl.max_life as f32;
            let r = (fl.radius * (0.45 + progress * 0.9)).round();
            let sx = fl.x.floor() - cx as f32;
            let sy = fl.y.floor() - cy as f32;
            let alpha = (fl.life as f32 / fl.max_life as f32).min(1.0);
            let outer = Color::new(1.0, 0.90, 0.44, alpha);
            let core = Color::new(1.0, 1.0, 0.95, alpha);
            draw_rectangle(sx - r, sy - 1.0, r * 2.0 + 1.0, 3.0, outer);
            draw_rectangle(sx - 1.0, sy - r, 3.0, r * 2.0 + 1.0, outer);
            let inner = (r * 0.5).max(1.0).floor();
            draw_rectangle(sx - inner, sy, inner * 2.0 + 1.0, 1.0, core);
            draw_rectangle(sx, sy - inner, 1.0, inner * 2.0 + 1.0, core);
        }

        for pt in &self.particles {
            let t = pt.life as f32 / pt.max_life as f32;
            let c = Color::new(pt.color.r, pt.color.g, pt.color.b, pt.color.a * t);
            draw_rectangle(
                pt.x.floor() - cx as f32,
                pt.y.floor() - cy as f32,
                pt.w,
                pt.h,
                c,
            );
        }
    }
}

fn is_top_sprint(game: &Game) -> bool {
    let s = &game.state;
    let p = &s.player;
    s.status == Status::Playing
        && p.sprint_charge >= game.feel.sprint_charge_frames
        && p.vx.abs() >= game.feel.sprint_max - 16
}

fn player_fox_frame(game: &Game) -> usize {
    let s = &game.state;
    let p = &s.player;
    let carrying = p.carrying.is_some();
    let skidding = p.on_ground
        && p.vx.abs() > 128
        && ((p.vx > 0 && s.prev_buttons.has(Buttons::LEFT))
            || (p.vx < 0 && s.prev_buttons.has(Buttons::RIGHT)));
    match s.status {
        Status::Won => 8,
        Status::Dead => 7,
        Status::Playing => {
            if p.sliding {
                17
            } else if p.crouching {
                9
            } else if !p.on_ground {
                if carrying {
                    if p.vy < 0 { 14 } else { 15 }
                } else if p.vy < 0 {
                    5
                } else {
                    6
                }
            } else if skidding {
                if carrying { 16 } else { 7 }
            } else if p.vx.abs() > 16 {
                let step = if is_top_sprint(game) {
                    3
                } else if p.vx.abs() >= game.feel.run_max {
                    4
                } else {
                    7
                };
                if carrying {
                    const CARRY_RUN_CYCLE: [usize; 4] = [11, 12, 13, 12];
                    CARRY_RUN_CYCLE[((s.frame / step) as usize) % CARRY_RUN_CYCLE.len()]
                } else {
                    const RUN_CYCLE: [usize; 4] = [2, 3, 4, 3];
                    RUN_CYCLE[((s.frame / step) as usize) % RUN_CYCLE.len()]
                }
            } else if carrying {
                10
            } else {
                ((s.frame / 30) % 2) as usize
            }
        }
    }
}

fn embedded_music(name: &str) -> Option<&'static [u8]> {
    embedded::MUSIC
        .iter()
        .find(|(id, _)| *id == name)
        .map(|(_, bytes)| *bytes)
}

#[cfg(not(target_arch = "wasm32"))]
fn load_music_bytes(name: &str) -> Result<Vec<u8>, String> {
    let path = std::path::Path::new("content").join("music").join(name);
    match std::fs::read(&path) {
        Ok(bytes) => Ok(bytes),
        Err(err) => embedded_music(name)
            .map(|b| b.to_vec())
            .ok_or_else(|| format!("{}: {err}", path.display())),
    }
}

#[cfg(target_arch = "wasm32")]
fn load_music_bytes(name: &str) -> Result<Vec<u8>, String> {
    embedded_music(name)
        .map(|b| b.to_vec())
        .ok_or_else(|| format!("embedded music not found: {name}"))
}

#[cfg(not(target_arch = "wasm32"))]
fn decode_mp3_to_wav(mp3: &[u8]) -> Result<Vec<u8>, String> {
    let mut decoder = rmp3::Decoder::new(mp3);
    let mut sample_rate = 0u32;
    let mut channels = 0u16;
    let mut pcm: Vec<i16> = Vec::new();
    while let Some(frame) = decoder.next() {
        if let rmp3::Frame::Audio(audio) = frame {
            if sample_rate == 0 {
                sample_rate = audio.sample_rate();
                channels = audio.channels();
            }
            pcm.extend_from_slice(audio.samples());
        }
    }
    if sample_rate == 0 || channels == 0 || pcm.is_empty() {
        return Err("empty or invalid MP3 stream".into());
    }
    let data_bytes = u32::try_from(pcm.len() * 2).map_err(|_| "MP3 too large".to_string())?;
    let byte_rate = sample_rate * u32::from(channels) * 2;
    let block_align = channels * 2;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in pcm {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    Ok(wav)
}

#[cfg(not(target_arch = "wasm32"))]
fn prepare_audio_bytes(name: &str, bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let is_mp3 = std::path::Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp3"));
    if is_mp3 {
        decode_mp3_to_wav(&bytes)
    } else {
        Ok(bytes)
    }
}

#[cfg(target_arch = "wasm32")]
fn prepare_audio_bytes(_name: &str, bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    Ok(bytes)
}

struct MusicPlayer {
    track: Option<String>,
    sound: Option<Sound>,
    muted: bool,
}

impl MusicPlayer {
    fn new() -> Self {
        Self {
            track: None,
            sound: None,
            muted: false,
        }
    }

    async fn set_track(&mut self, track: Option<&str>, force_reload: bool) -> Result<(), String> {
        if !force_reload && self.track.as_deref() == track {
            return Ok(());
        }
        if let Some(s) = self.sound.take() {
            stop_sound(&s);
        }
        self.track = None;
        let Some(name) = track else {
            return Ok(());
        };
        let raw = load_music_bytes(name)?;
        let bytes = prepare_audio_bytes(name, raw)?;
        let sound = load_sound_from_bytes(&bytes)
            .await
            .map_err(|e| format!("{name}: {e}"))?;
        let volume = if self.muted { 0.0 } else { MUSIC_VOLUME };
        play_sound(
            &sound,
            PlaySoundParams {
                looped: true,
                volume,
            },
        );
        self.track = Some(name.to_string());
        self.sound = Some(sound);
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(s) = self.sound.take() {
            stop_sound(&s);
        }
        self.track = None;
    }

    fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        if let Some(s) = &self.sound {
            let volume = if self.muted { 0.0 } else { MUSIC_VOLUME };
            set_sound_volume(s, volume);
        }
        self.muted
    }
}

struct Loaded {
    feel: Arc<Feel>,
    levels: BTreeMap<String, Arc<Level>>,
    worlds: BTreeMap<String, Arc<WorldMap>>,
    scripts: RhaiBackend,
}

impl Loaded {
    fn level(&self, id: &str) -> Option<Arc<Level>> {
        self.levels.get(id).cloned()
    }

    fn world(&self, id: &str) -> Option<Arc<WorldMap>> {
        self.worlds.get(id).cloned()
    }

    fn default_world_id(&self) -> String {
        if self.worlds.contains_key(DEFAULT_WORLD_ID) {
            DEFAULT_WORLD_ID.to_string()
        } else {
            self.worlds
                .keys()
                .next()
                .cloned()
                .unwrap_or_else(|| DEFAULT_WORLD_ID.to_string())
        }
    }
}

fn build(
    feel: &str,
    entities: &str,
    levels: &[String],
    worlds: &[String],
    scripts: &[(String, String)],
) -> Result<Loaded, String> {
    let mut backend = RhaiBackend::new();
    for (id, src) in scripts {
        backend.load(id, src)?;
    }
    let mut level_map = BTreeMap::new();
    for src in levels {
        let lvl = Level::parse(src, entities).map_err(|e| e.to_string())?;
        level_map.insert(lvl.id.clone(), Arc::new(lvl));
    }
    let mut world_map = BTreeMap::new();
    for src in worlds {
        let world = WorldMap::parse(src).map_err(|e| e.to_string())?;
        world_map.insert(world.id.clone(), Arc::new(world));
    }
    if !world_map.is_empty() {
        validate_worlds(&world_map, &level_map).map_err(|errs| errs.join("; "))?;
    }
    Ok(Loaded {
        feel: Arc::new(Feel::from_ron(feel)?),
        levels: level_map,
        worlds: world_map,
        scripts: backend,
    })
}

fn load_embedded() -> Loaded {
    let scripts: Vec<(String, String)> = embedded::SCRIPTS
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    let levels: Vec<String> = embedded::LEVELS.iter().map(|s| (*s).to_string()).collect();
    let worlds: Vec<String> = embedded::WORLDS.iter().map(|s| (*s).to_string()).collect();
    build(
        embedded::FEEL,
        embedded::ENTITIES,
        &levels,
        &worlds,
        &scripts,
    )
    .expect("embedded content is valid")
}

/// Desktop: read the live content directory so edits show up on F2.
/// When `extra_level_file` is set (`--level-file`), also load that level (overriding any
/// level with the same `id`) and return its parsed `id`.
#[cfg(not(target_arch = "wasm32"))]
fn load_from_disk(extra_level_file: Option<&str>) -> Result<(Loaded, Option<String>), String> {
    load_from_dir(std::path::Path::new("content"), extra_level_file)
}

#[cfg(not(target_arch = "wasm32"))]
fn load_from_dir(
    dir: &std::path::Path,
    extra_level_file: Option<&str>,
) -> Result<(Loaded, Option<String>), String> {
    let read = |p: std::path::PathBuf| {
        std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    let read_dir_ext = |sub: &str, ext: &str| -> Result<Vec<std::path::PathBuf>, String> {
        let mut entries: Vec<_> = std::fs::read_dir(dir.join(sub))
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == ext))
            .collect();
        entries.sort();
        Ok(entries)
    };
    let mut scripts = Vec::new();
    for p in read_dir_ext("scripts", "rhai")? {
        scripts.push((
            p.file_stem().unwrap().to_string_lossy().to_string(),
            read(p.clone())?,
        ));
    }
    let entities_ron = read(dir.join("entities.ron"))?;
    let feel_ron = read(dir.join("feel.ron"))?;
    let mut worlds = Vec::new();
    if dir.join("worlds").is_dir() {
        for p in read_dir_ext("worlds", "ron")? {
            worlds.push(read(p)?);
        }
    }

    if let Some(extra_path) = extra_level_file {
        // Playtest mode: validate the target level strictly, but tolerate unrelated WIP/broken
        // files in `content/levels/` or world cross-reference mismatches so F5 never silently
        // drops back to the world map.
        let extra_ron = read(std::path::PathBuf::from(extra_path))?;
        let extra_level = Level::parse(&extra_ron, &entities_ron).map_err(|e| e.to_string())?;
        let extra_id = extra_level.id.clone();

        let mut backend = RhaiBackend::new();
        for (id, src) in &scripts {
            backend.load(id, src)?;
        }
        let mut level_map = BTreeMap::new();
        for p in read_dir_ext("levels", "ron")? {
            match read(p.clone()).and_then(|src| {
                Level::parse(&src, &entities_ron).map_err(|e| format!("{}: {e}", p.display()))
            }) {
                Ok(lvl) => {
                    level_map.insert(lvl.id.clone(), Arc::new(lvl));
                }
                Err(err) => {
                    eprintln!("superluna: skipping invalid level during playtest ({err})");
                }
            }
        }
        level_map.insert(extra_id.clone(), Arc::new(extra_level));

        let mut world_map = BTreeMap::new();
        for src in &worlds {
            let world = WorldMap::parse(src).map_err(|e| e.to_string())?;
            world_map.insert(world.id.clone(), Arc::new(world));
        }
        if !world_map.is_empty()
            && let Err(errs) = validate_worlds(&world_map, &level_map)
        {
            eprintln!(
                "superluna: ignoring world validation warning during playtest: {}",
                errs.join("; ")
            );
        }
        let loaded = Loaded {
            feel: Arc::new(Feel::from_ron(&feel_ron)?),
            levels: level_map,
            worlds: world_map,
            scripts: backend,
        };
        return Ok((loaded, Some(extra_id)));
    }

    let mut levels = Vec::new();
    for p in read_dir_ext("levels", "ron")? {
        levels.push(read(p)?);
    }
    let loaded = build(&feel_ron, &entities_ron, &levels, &worlds, &scripts)?;
    Ok((loaded, None))
}

#[cfg(not(target_arch = "wasm32"))]
fn load_startup_content(dir: &std::path::Path, cli: &CliOptions) -> (Loaded, Option<String>) {
    match load_from_dir(dir, cli.level_file.as_deref()) {
        Ok(res) => res,
        Err(err) => {
            eprintln!(
                "superluna: failed to load content from disk ({err}); falling back to embedded content"
            );
            let mut loaded = load_embedded();
            let extra_id = cli.level_file.as_deref().and_then(|extra_path| {
                match std::fs::read_to_string(extra_path)
                    .map_err(|e| e.to_string())
                    .and_then(|src| {
                        Level::parse(&src, embedded::ENTITIES).map_err(|e| e.to_string())
                    }) {
                    Ok(lvl) => {
                        let id = lvl.id.clone();
                        loaded.levels.insert(id.clone(), Arc::new(lvl));
                        Some(id)
                    }
                    Err(e) => {
                        eprintln!("superluna: failed to load --level-file '{extra_path}': {e}");
                        None
                    }
                }
            });
            (loaded, extra_id)
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn load_from_disk(_extra_level_file: Option<&str>) -> Result<(Loaded, Option<String>), String> {
    Err("no file access on the web".into())
}

#[cfg(target_arch = "wasm32")]
fn load_startup_content(_dir: &std::path::Path, _cli: &CliOptions) -> (Loaded, Option<String>) {
    (load_embedded(), None)
}

fn read_buttons() -> Buttons {
    let any = |ks: &[KeyCode]| ks.iter().any(|k| is_key_down(*k));
    let mut b = Buttons::NONE;
    if any(&[KeyCode::Left, KeyCode::A]) {
        b = b.with(Buttons::LEFT);
    }
    if any(&[KeyCode::Right, KeyCode::D]) {
        b = b.with(Buttons::RIGHT);
    }
    if any(&[KeyCode::Up, KeyCode::W]) {
        b = b.with(Buttons::UP);
    }
    if any(&[KeyCode::Down, KeyCode::S]) {
        b = b.with(Buttons::DOWN);
    }
    if any(&[KeyCode::Z, KeyCode::Space, KeyCode::K]) {
        b = b.with(Buttons::JUMP);
    }
    if any(&[
        KeyCode::X,
        KeyCode::LeftShift,
        KeyCode::RightShift,
        KeyCode::J,
    ]) {
        b = b.with(Buttons::RUN);
    }
    b
}

const STICK_DEADZONE: f32 = 0.35;
#[cfg(not(target_arch = "wasm32"))]
const TRIGGER_THRESHOLD: f32 = 0.35;

#[derive(Default)]
struct PadAxes {
    dpad_left: bool,
    dpad_right: bool,
    dpad_up: bool,
    dpad_down: bool,
    stick_x: f32,
    stick_y: f32,
    south: bool,
    east: bool,
    west: bool,
    north: bool,
    shoulder_run: bool,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn map_gamepad_buttons(p: &PadAxes) -> Buttons {
    let mut b = Buttons::NONE;
    if p.dpad_left || p.stick_x <= -STICK_DEADZONE {
        b = b.with(Buttons::LEFT);
    }
    if p.dpad_right || p.stick_x >= STICK_DEADZONE {
        b = b.with(Buttons::RIGHT);
    }
    if p.dpad_up || p.stick_y >= STICK_DEADZONE {
        b = b.with(Buttons::UP);
    }
    if p.dpad_down || p.stick_y <= -STICK_DEADZONE {
        b = b.with(Buttons::DOWN);
    }
    if p.south || p.east {
        b = b.with(Buttons::JUMP);
    }
    if p.west || p.north || p.shoulder_run {
        b = b.with(Buttons::RUN);
    }
    b
}

#[derive(Default)]
struct GamepadFrame {
    buttons: Buttons,
    select_pressed: bool,
    start_pressed: bool,
    notice: Option<String>,
}

#[cfg(not(target_arch = "wasm32"))]
struct GamepadInput {
    gilrs: Option<gilrs::Gilrs>,
}

#[cfg(not(target_arch = "wasm32"))]
impl GamepadInput {
    fn new() -> Self {
        Self {
            gilrs: gilrs::Gilrs::new().ok(),
        }
    }

    fn has_connected(&self) -> bool {
        self.gilrs
            .as_ref()
            .is_some_and(|g| g.gamepads().any(|(_, pad)| pad.is_connected()))
    }

    fn poll(&mut self) -> GamepadFrame {
        use gilrs::{Axis, Button, EventType};

        let Some(gilrs) = &mut self.gilrs else {
            return GamepadFrame::default();
        };
        let mut frame = GamepadFrame::default();
        while let Some(ev) = gilrs.next_event() {
            match ev.event {
                EventType::Connected => {
                    let name = gilrs.gamepad(ev.id).name().to_string();
                    frame.notice = Some(format!("gamepad: {name}"));
                }
                EventType::Disconnected => {
                    frame.notice = Some("gamepad disconnected".into());
                }
                EventType::ButtonPressed(Button::Select, _) => {
                    frame.select_pressed = true;
                }
                EventType::ButtonPressed(Button::Start, _) => {
                    frame.start_pressed = true;
                }
                _ => {}
            }
        }
        for (_, pad) in gilrs.gamepads() {
            if !pad.is_connected() {
                continue;
            }
            let axis = |a: Axis| pad.axis_data(a).map(|d| d.value()).unwrap_or(0.0);
            let trig = |btn: Button| {
                pad.is_pressed(btn)
                    || pad
                        .button_data(btn)
                        .is_some_and(|d| d.value() >= TRIGGER_THRESHOLD)
            };
            let axes = PadAxes {
                dpad_left: pad.is_pressed(Button::DPadLeft) || axis(Axis::DPadX) <= -0.5,
                dpad_right: pad.is_pressed(Button::DPadRight) || axis(Axis::DPadX) >= 0.5,
                dpad_up: pad.is_pressed(Button::DPadUp) || axis(Axis::DPadY) >= 0.5,
                dpad_down: pad.is_pressed(Button::DPadDown) || axis(Axis::DPadY) <= -0.5,
                stick_x: axis(Axis::LeftStickX),
                stick_y: axis(Axis::LeftStickY),
                south: pad.is_pressed(Button::South),
                east: pad.is_pressed(Button::East),
                west: pad.is_pressed(Button::West),
                north: pad.is_pressed(Button::North),
                shoulder_run: trig(Button::LeftTrigger)
                    || trig(Button::RightTrigger)
                    || trig(Button::LeftTrigger2)
                    || trig(Button::RightTrigger2),
            };
            frame.buttons = frame.buttons.with(map_gamepad_buttons(&axes));
        }
        frame
    }
}

#[cfg(target_arch = "wasm32")]
struct GamepadInput;

#[cfg(target_arch = "wasm32")]
impl GamepadInput {
    fn new() -> Self {
        Self
    }
    fn has_connected(&self) -> bool {
        false
    }
    fn poll(&mut self) -> GamepadFrame {
        GamepadFrame::default()
    }
}

pub(crate) const HUD_LIGHT: Color = Color::new(0.99, 0.98, 0.89, 1.0);
pub(crate) const HUD_SHADOW: Color = Color::new(0.14, 0.19, 0.16, 1.0);

pub(crate) fn draw_hud_text(text: &str, x: f32, y: f32, size: f32) {
    draw_text(text, x + 1.0, y + 1.0, size, HUD_SHADOW);
    draw_text(text, x, y, size, HUD_LIGHT);
}

fn draw_tile(theme: &ThemeArt, tx: i32, ty: i32, x: f32, y: f32) {
    let t = TILE_PX as f32;
    draw_texture_ex(
        &theme.tiles,
        x,
        y,
        WHITE,
        DrawTextureParams {
            source: Some(Rect::new(tx as f32 * t, ty as f32 * t, t, t)),
            ..Default::default()
        },
    );
}

fn draw_semisolid_tile(theme: &ThemeArt, tx: i32, ty: i32, x: f32, y: f32) {
    let t = TILE_PX as f32;
    draw_texture_ex(
        &theme.semisolids,
        x,
        y,
        WHITE,
        DrawTextureParams {
            source: Some(Rect::new(tx as f32 * t, ty as f32 * t, t, t)),
            ..Default::default()
        },
    );
}

fn slope_tile_col(kind: SlopeKind) -> i32 {
    match kind {
        SlopeKind::SteepUp => 0,
        SlopeKind::SteepDown => 1,
        SlopeKind::GentleUpLow => 2,
        SlopeKind::GentleUpHigh => 3,
        SlopeKind::GentleDownHigh => 4,
        SlopeKind::GentleDownLow => 5,
    }
}

fn draw_slope_tile(theme: &ThemeArt, kind: SlopeKind, style_row: i32, x: f32, y: f32) {
    let t = TILE_PX as f32;
    draw_texture_ex(
        &theme.slopes,
        x,
        y,
        WHITE,
        DrawTextureParams {
            source: Some(Rect::new(
                slope_tile_col(kind) as f32 * t,
                style_row as f32 * t,
                t,
                t,
            )),
            ..Default::default()
        },
    );
}

fn draw_semisolids(game: &Game, theme: &ThemeArt, cx: i32, cy: i32, c0: i32, r0: i32) {
    let c1 = c0 + SCREEN_W / TILE_PX + 1;
    let r1 = r0 + SCREEN_H / TILE_PX + 1;
    for ss in &game.level.semisolids {
        let (row_base, slope_row) = match ss.style.as_str() {
            "moss" => (2, 4),
            "timber" => (4, 6),
            _ => (0, 2),
        };
        let min_c = ss.x.max(c0);
        let max_c = (ss.x + ss.w - 1).min(c1);
        let min_r = ss.y.max(r0);
        let max_r = (ss.y + ss.h - 1).min(r1);
        if min_c > max_c || min_r > max_r {
            continue;
        }
        let left_sloped = ss.left_slope != SemiSolidSlope::None;
        let right_sloped = ss.right_slope != SemiSolidSlope::None;
        for r in min_r..=max_r {
            let y = (r * TILE_PX - cy) as f32;
            for c in min_c..=max_c {
                let x = (c * TILE_PX - cx) as f32;
                match ss.cell_at(c, r) {
                    SemiSolidCell::Empty => {}
                    SemiSolidCell::Slope(kind) => {
                        draw_slope_tile(theme, kind, slope_row, x, y);
                    }
                    SemiSolidCell::FlatTop => {
                        let left_edge = c == ss.x && !left_sloped;
                        let right_edge = c == ss.x + ss.w - 1 && !right_sloped;
                        let tx = match (left_edge, right_edge) {
                            (true, true) => 4,
                            (true, false) => 0,
                            (false, true) => 3,
                            (false, false) => 1 + (c - ss.x).rem_euclid(2),
                        };
                        draw_semisolid_tile(theme, tx, row_base, x, y);
                    }
                    SemiSolidCell::Body => {
                        let tx = if ss.w == 1 {
                            4
                        } else if c == ss.x {
                            0
                        } else if c == ss.x + ss.w - 1 {
                            3
                        } else {
                            1 + (c - ss.x).rem_euclid(2)
                        };
                        draw_semisolid_tile(theme, tx, row_base + 1, x, y);
                        // Seamlessly continue the diagonal grass/deck lip from a slope tile above.
                        if let SemiSolidCell::Slope(kind) = ss.cell_at(c, r - 1) {
                            draw_slope_tile(theme, kind, slope_row + 1, x, y);
                        }
                    }
                }
            }
        }
    }
}

fn draw_coins(game: &Game, art: &Art, cx: i32, cy: i32) {
    let s = &game.state;
    let spin_regular = ((s.frame / 8) % 4) as f32;
    let spin_moon = ((s.frame / 10) % 4) as f32;
    for (idx, coin) in game.level.coins.iter().enumerate() {
        if s.is_coin_collected(idx) {
            continue;
        }
        match coin.kind {
            CoinKind::Coin => {
                let x = (coin.x * TILE_PX - cx) as f32;
                let y = (coin.y * TILE_PX - cy) as f32;
                if x < -16.0 || x > SCREEN_W as f32 || y < -16.0 || y > SCREEN_H as f32 {
                    continue;
                }
                draw_texture_ex(
                    &art.coins,
                    x,
                    y,
                    WHITE,
                    DrawTextureParams {
                        source: Some(Rect::new(spin_regular * 16.0, 0.0, 16.0, 16.0)),
                        ..Default::default()
                    },
                );
            }
            CoinKind::MoonCoin => {
                let bob = ((s.frame as f32 * 0.075 + coin.x as f32 * 0.7).sin() * 1.6).round();
                let x = (coin.x * TILE_PX - 4 - cx) as f32;
                let y = ((coin.y + 1) * TILE_PX - 28 - cy) as f32 + bob;
                if x < -24.0 || x > SCREEN_W as f32 || y < -28.0 || y > SCREEN_H as f32 {
                    continue;
                }
                draw_texture_ex(
                    &art.coins,
                    x,
                    y,
                    WHITE,
                    DrawTextureParams {
                        source: Some(Rect::new(spin_moon * 24.0, 16.0, 24.0, 28.0)),
                        ..Default::default()
                    },
                );
            }
        }
    }
}

fn draw_coin_hud(game: &Game, art: &Art) {
    // Top-center: Moon Coin slots (only shown if the level contains any Moon Coins).
    let moon_indices: Vec<usize> = game
        .level
        .coins
        .iter()
        .enumerate()
        .filter_map(|(i, c)| (c.kind == CoinKind::MoonCoin).then_some(i))
        .collect();
    if !moon_indices.is_empty() {
        let spacing = 14.0;
        let total_w = (moon_indices.len() as f32 - 1.0) * spacing + 16.0;
        let start_x = ((SCREEN_W as f32 - total_w) * 0.5).floor();
        for (slot, &coin_idx) in moon_indices.iter().enumerate() {
            let src_x = if game.state.is_coin_collected(coin_idx) {
                16.0
            } else {
                32.0
            };
            draw_texture_ex(
                &art.coins,
                start_x + slot as f32 * spacing,
                1.0,
                WHITE,
                DrawTextureParams {
                    source: Some(Rect::new(src_x, 48.0, 16.0, 16.0)),
                    ..Default::default()
                },
            );
        }
    }

    // Top-right: regular coin counter.
    let count_text = format!("{:02}", game.state.coins);
    let extra_digits = count_text.len().saturating_sub(2) as f32 * 8.0;
    let icon_x = SCREEN_W as f32 - 36.0 - extra_digits;
    draw_texture_ex(
        &art.coins,
        icon_x,
        1.0,
        WHITE,
        DrawTextureParams {
            source: Some(Rect::new(0.0, 48.0, 16.0, 16.0)),
            ..Default::default()
        },
    );
    draw_hud_text(&count_text, icon_x + 15.0, 12.0, 16.0);

    // Top-left (next to timer): miniature powerup icon when equipped.
    if game.state.player.powerup == Powerup::Moonwing {
        let bx = 48.0;
        let by = 3.0;
        let active_glow = game.state.player.gliding || game.state.player.slow_falling;
        let rim = Color::new(0.18, 0.16, 0.38, 0.95);
        let indigo = Color::new(0.32, 0.28, 0.66, 1.0);
        let hi = Color::new(0.50, 0.45, 0.84, 1.0);
        let gold = if active_glow && (game.state.frame / 4).is_multiple_of(2) {
            Color::new(1.0, 0.96, 0.72, 1.0)
        } else {
            Color::new(0.96, 0.84, 0.42, 1.0)
        };
        draw_rectangle(bx + 1.0, by + 2.0, 10.0, 7.0, rim);
        draw_rectangle(bx + 2.0, by + 1.0, 8.0, 2.0, rim);
        draw_rectangle(bx + 2.0, by + 2.0, 8.0, 6.0, indigo);
        draw_rectangle(bx + 3.0, by + 2.0, 6.0, 2.0, hi);
        draw_rectangle(bx + 2.0, by + 7.0, 8.0, 1.0, gold);
        draw_rectangle(bx + 5.0, by + 3.0, 2.0, 2.0, gold);
    } else if game.state.player.powerup == Powerup::StarlightBow {
        let bx = 47.0;
        let by = 2.0;
        draw_texture(&art.starlight_bow.hud_icon, bx, by, WHITE);
        // Compact 1-second cooldown recharge bar beneath the bow icon.
        let max_cd = game.feel.bow_cooldown_frames.max(1) as f32;
        let ready_frac = 1.0 - (game.state.player.bow_cooldown as f32 / max_cd).clamp(0.0, 1.0);
        let bar_w = 14.0;
        let fill_w = (bar_w * ready_frac).round();
        draw_rectangle(
            bx,
            by + 13.0,
            bar_w,
            2.0,
            Color::new(0.12, 0.24, 0.18, 0.85),
        );
        if fill_w > 0.0 {
            let fill_col = if game.state.player.bow_cooldown == 0 {
                if (game.state.frame / 16).is_multiple_of(2) {
                    Color::new(1.0, 0.96, 0.72, 1.0)
                } else {
                    Color::new(0.97, 0.80, 0.30, 1.0)
                }
            } else {
                Color::new(0.42, 0.78, 0.50, 0.95)
            };
            draw_rectangle(bx, by + 13.0, fill_w, 2.0, fill_col);
        }
    }
}

fn draw_parallax_layer(tex: &Texture2D, scroll_x: i32, y: f32) {
    let w = tex.width() as i32;
    let offset = -(scroll_x.rem_euclid(w));
    draw_texture(tex, offset as f32, y, WHITE);
    draw_texture(tex, (offset + w) as f32, y, WHITE);
}

fn plot_pixel_line(x0: i32, y0: i32, x1: i32, y1: i32, mut plot: impl FnMut(i32, i32, i32)) {
    let mut x = x0;
    let mut y = y0;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let mut step = 0;
    loop {
        plot(x, y, step);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
        step += 1;
    }
}

/// Draw subtle 16-bit pixel-art rails/tracks (without harsh dark contours) for any path with `track: true`.
fn draw_twilight_twinkles(scroll_x: i32, frame: u64) {
    // Subtle animated starlight twinkles aligned to the 256px twilight sky wrap.
    const TWINKLES: [(i32, i32, u64, bool); 8] = [
        (36, 18, 0, true),
        (94, 34, 24, false),
        (148, 16, 48, true),
        (238, 22, 16, false),
        (68, 62, 36, false),
        (132, 54, 60, true),
        (18, 56, 72, false),
        (222, 12, 12, false),
    ];
    for &(sx, sy, phase, warm) in &TWINKLES {
        let cycle = (frame + phase) % 96;
        if cycle >= 28 {
            continue;
        }
        let x = (sx - scroll_x).rem_euclid(SCREEN_W) as f32;
        let y = sy as f32;
        let bright = (8..20).contains(&cycle);
        let core = if warm {
            Color::new(1.0, 0.98, 0.84, if bright { 0.92 } else { 0.55 })
        } else {
            Color::new(0.92, 0.96, 1.0, if bright { 0.92 } else { 0.55 })
        };
        draw_rectangle(x, y, 1.0, 1.0, core);
        if bright {
            let arm = if warm {
                Color::new(1.0, 0.92, 0.62, 0.45)
            } else {
                Color::new(0.70, 0.82, 1.0, 0.45)
            };
            draw_rectangle(x - 1.0, y, 1.0, 1.0, arm);
            draw_rectangle(x + 1.0, y, 1.0, 1.0, arm);
            draw_rectangle(x, y - 1.0, 1.0, 1.0, arm);
            draw_rectangle(x, y + 1.0, 1.0, 1.0, arm);
        }
    }
}

fn draw_platform_tracks(game: &Game, cx: i32, cy: i32) {
    let (soft_shadow, rail_mid, rail_hi, peg_mid, peg_hi) = match game.level.theme {
        WorldTheme::Meadow => (
            Color::new(0.24, 0.30, 0.39, 0.34), // gentle tonal underside depth
            Color::new(0.44, 0.51, 0.60, 0.78), // muted slate rail
            Color::new(0.73, 0.80, 0.88, 0.82), // soft metallic glint
            Color::new(0.55, 0.48, 0.34, 0.85), // understated warm brass/iron peg
            Color::new(0.86, 0.77, 0.54, 0.88),
        ),
        WorldTheme::Twilight => (
            Color::new(0.10, 0.12, 0.24, 0.45), // soft midnight drop shadow
            Color::new(0.54, 0.60, 0.78, 0.82), // cool moon-silver rail
            Color::new(0.84, 0.89, 0.98, 0.88), // bright starlit glint
            Color::new(0.68, 0.60, 0.40, 0.88), // muted moon-gold peg
            Color::new(0.97, 0.89, 0.62, 0.92),
        ),
    };

    for spawn in &game.level.spawns {
        let Some(baked) = &spawn.path else {
            continue;
        };
        if !baked.track || baked.points_sub.len() < 2 {
            continue;
        }
        let def = &game.level.defs[&spawn.kind];
        let w_sub = spawn.width_px.unwrap_or(def.w) * SUB;
        let h_sub = def.h * SUB;

        let pts: Vec<(i32, i32)> = baked
            .points_sub
            .iter()
            .map(|&(px, py)| {
                (
                    (px + w_sub / 2).div_euclid(SUB) - cx,
                    (py + h_sub / 2).div_euclid(SUB) - cy,
                )
            })
            .collect();

        // Quick viewport cull against track bounding box.
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for &(px, py) in &pts {
            min_x = min_x.min(px);
            max_x = max_x.max(px);
            min_y = min_y.min(py);
            max_y = max_y.max(py);
        }
        if max_x < -8 || min_x > SCREEN_W + 8 || max_y < -8 || min_y > SCREEN_H + 8 {
            continue;
        }

        // Pass 1: subtle 1 px soft drop shadow for legibility against bright sky without black contours.
        for seg in pts.windows(2) {
            plot_pixel_line(seg[0].0, seg[0].1, seg[1].0, seg[1].1, |px, py, _| {
                if (-2..=SCREEN_W + 2).contains(&px) && (-2..=SCREEN_H + 2).contains(&py) {
                    draw_rectangle(px as f32, (py + 1) as f32, 1.0, 1.0, soft_shadow);
                }
            });
        }
        // Pass 2: slender muted rail line with gentle spaced glints.
        for seg in pts.windows(2) {
            plot_pixel_line(seg[0].0, seg[0].1, seg[1].0, seg[1].1, |px, py, step| {
                if (-2..=SCREEN_W + 2).contains(&px) && (-2..=SCREEN_H + 2).contains(&py) {
                    let col = if step % 8 == 0 { rail_hi } else { rail_mid };
                    draw_rectangle(px as f32, py as f32, 1.0, 1.0, col);
                }
            });
        }

        // Understated end-cap pegs for open paths (PingPong / Once).
        if baked.mode != PathMode::Loop {
            for &(ex, ey) in [&pts[0], pts.last().unwrap()] {
                if (-4..=SCREEN_W + 4).contains(&ex) && (-4..=SCREEN_H + 4).contains(&ey) {
                    let (fx, fy) = (ex as f32, ey as f32);
                    draw_rectangle(fx - 1.0, fy, 3.0, 3.0, soft_shadow);
                    draw_rectangle(fx - 1.0, fy - 1.0, 3.0, 3.0, peg_mid);
                    draw_rectangle(fx - 1.0, fy - 1.0, 1.0, 1.0, peg_hi);
                }
            }
        }
    }
}

/// Immediate-drop slate/stone platform (variable width, 8 px tall).
fn draw_falling_platform(x: f32, y: f32, w: i32, state: i64, frame: u64) {
    let wf = w as f32;
    let outline = Color::new(0.14, 0.17, 0.23, 1.0); // #242c3b
    let rim_hi = Color::new(0.76, 0.82, 0.89, 1.0); // #c2d1e3
    let rim_mid = Color::new(0.60, 0.67, 0.77, 1.0); // #99abc4
    let body = Color::new(0.45, 0.52, 0.62, 1.0); // #73859e
    let shadow = Color::new(0.28, 0.34, 0.44, 1.0); // #475770
    let crack = Color::new(0.20, 0.25, 0.34, 1.0); // #334057

    // Outer beveled stone frame.
    draw_rectangle(x, y, wf, 8.0, outline);
    draw_rectangle(x + 1.0, y + 1.0, (wf - 2.0).max(1.0), 6.0, body);
    // Crisp moonlit top standable surface.
    draw_rectangle(x + 1.0, y + 1.0, (wf - 2.0).max(1.0), 1.0, rim_hi);
    draw_rectangle(x + 1.0, y + 2.0, (wf - 2.0).max(1.0), 1.0, rim_mid);
    // Underside shadow bevel.
    draw_rectangle(x + 1.0, y + 6.0, (wf - 2.0).max(1.0), 1.0, shadow);

    // Carved stone block seams every 16 px.
    let mut sx = 16;
    while sx < w {
        let fx = x + sx as f32;
        draw_rectangle(fx - 1.0, y + 1.0, 1.0, 6.0, shadow);
        draw_rectangle(fx, y + 2.0, 1.0, 4.0, rim_mid);
        sx += 16;
    }

    // Center downward-drop chevron carving so players immediately read "drops when stepped on".
    let mid = x + (wf * 0.5).floor();
    draw_rectangle(mid - 3.0, y + 3.0, 2.0, 1.0, crack);
    draw_rectangle(mid + 1.0, y + 3.0, 2.0, 1.0, crack);
    draw_rectangle(mid - 2.0, y + 4.0, 4.0, 1.0, crack);
    draw_rectangle(mid - 1.0, y + 5.0, 2.0, 1.0, crack);

    // Subtle falling pebble motes trailing above when dropping.
    if state == 1 {
        let p0 = ((frame * 3) % 7) as f32;
        let p1 = ((frame * 5 + 3) % 9) as f32;
        draw_rectangle(x + 4.0, y - 2.0 - p0 * 0.6, 2.0, 2.0, rim_mid);
        draw_rectangle(x + wf - 7.0, y - 3.0 - p1 * 0.5, 2.0, 1.0, rim_hi);
    }
}

/// Shudder-then-drop wooden/timber platform (variable width, 8 px tall).
fn draw_shudder_platform(x: f32, y: f32, w: i32, state: i64, timer: i64, frame: u64) {
    let wf = w as f32;
    let shake_x = if state == 1 {
        let step = if timer <= 8 { 1 } else { 2 };
        if (frame / step).is_multiple_of(2) {
            -1.0
        } else {
            1.0
        }
    } else {
        0.0
    };
    let bx = x + shake_x;

    let outline = Color::new(0.22, 0.13, 0.08, 1.0); // #382114
    let top_hi = Color::new(0.90, 0.69, 0.41, 1.0); // #e6b069
    let wood_mid = Color::new(0.75, 0.50, 0.24, 1.0); // #bf803d
    let wood_grain = Color::new(0.62, 0.39, 0.18, 1.0); // #9e632e
    let shadow = Color::new(0.45, 0.26, 0.12, 1.0); // #73421f
    let nail = Color::new(0.28, 0.32, 0.38, 1.0); // #475261
    let nail_hi = Color::new(0.66, 0.72, 0.80, 1.0); // #a8b8cc

    // Timber plank frame.
    draw_rectangle(bx, y, wf, 8.0, outline);
    draw_rectangle(bx + 1.0, y + 1.0, (wf - 2.0).max(1.0), 6.0, wood_mid);
    // Warm sunlit top grain.
    draw_rectangle(bx + 1.0, y + 1.0, (wf - 2.0).max(1.0), 2.0, top_hi);
    // Plank underside shadow & horizontal wood grain accent.
    draw_rectangle(bx + 1.0, y + 6.0, (wf - 2.0).max(1.0), 1.0, shadow);
    draw_rectangle(bx + 3.0, y + 4.0, (wf - 6.0).max(1.0), 1.0, wood_grain);

    // Individual timber board seams and iron nails every 16 px.
    let mut sx = 0;
    while sx < w {
        let fx = bx + sx as f32;
        if sx > 0 {
            draw_rectangle(fx, y + 1.0, 1.0, 6.0, outline);
        }
        // Iron nail rivets near left/right of each board.
        if sx + 3 < w {
            draw_rectangle(fx + 2.0, y + 3.0, 2.0, 2.0, nail);
            draw_rectangle(fx + 2.0, y + 3.0, 1.0, 1.0, nail_hi);
        }
        if sx + 13 < w {
            draw_rectangle(fx + 12.0, y + 3.0, 2.0, 2.0, nail);
            draw_rectangle(fx + 12.0, y + 3.0, 1.0, 1.0, nail_hi);
        }
        sx += 16;
    }

    // Tiny splinter chips fluttering below while shuddering.
    if state == 1 {
        let d0 = ((frame * 2) % 8) as f32;
        let d1 = ((frame * 2 + 4) % 8) as f32;
        draw_rectangle(bx + 6.0, y + 8.0 + d0, 2.0, 1.0, top_hi);
        draw_rectangle(bx + wf - 9.0, y + 8.0 + d1, 2.0, 1.0, wood_mid);
    }
}

/// Guided moving platform with brass-and-oak carriage deck and central rail-clamp hub.
fn draw_moving_platform(x: f32, y: f32, w: i32, vx: i32, vy: i32, frame: u64) {
    let wf = w as f32;
    let outline = Color::new(0.12, 0.16, 0.24, 1.0); // #1f293d
    let deck_hi = Color::new(0.95, 0.82, 0.52, 1.0); // #f2d185
    let deck_mid = Color::new(0.79, 0.57, 0.28, 1.0); // #c99147
    let deck_dark = Color::new(0.50, 0.33, 0.16, 1.0); // #805429
    let steel = Color::new(0.42, 0.50, 0.60, 1.0); // #6b8099
    let steel_hi = Color::new(0.72, 0.80, 0.88, 1.0); // #b8cce0
    let brass = Color::new(0.92, 0.72, 0.29, 1.0); // #ebb84a

    // Main carriage deck.
    draw_rectangle(x, y, wf, 8.0, outline);
    draw_rectangle(x + 1.0, y + 1.0, (wf - 2.0).max(1.0), 6.0, deck_mid);
    draw_rectangle(x + 1.0, y + 1.0, (wf - 2.0).max(1.0), 2.0, deck_hi);
    draw_rectangle(x + 1.0, y + 6.0, (wf - 2.0).max(1.0), 1.0, deck_dark);

    // Riveted steel end-caps on left and right.
    let cap_w = 4.0f32.min(wf * 0.25);
    draw_rectangle(x + 1.0, y + 1.0, cap_w, 6.0, steel);
    draw_rectangle(x + 1.0, y + 1.0, cap_w, 1.0, steel_hi);
    draw_rectangle(x + 2.0, y + 3.0, 2.0, 2.0, brass);

    draw_rectangle(x + wf - 1.0 - cap_w, y + 1.0, cap_w, 6.0, steel);
    draw_rectangle(x + wf - 1.0 - cap_w, y + 1.0, cap_w, 1.0, steel_hi);
    draw_rectangle(x + wf - 4.0, y + 3.0, 2.0, 2.0, brass);

    // Central axle / rail-clamp hub (spins subtly while in motion).
    let hub_x = x + (wf * 0.5).floor() - 3.0;
    let hub_y = y + 2.0;
    draw_rectangle(hub_x, hub_y, 6.0, 5.0, outline);
    draw_rectangle(hub_x + 1.0, hub_y + 1.0, 4.0, 3.0, steel);
    let moving = vx != 0 || vy != 0;
    let pin_ox = if moving {
        ((frame / 5) % 2) as f32
    } else {
        0.0
    };
    draw_rectangle(hub_x + 2.0 + pin_ox, hub_y + 2.0, 1.0, 1.0, brass);
    draw_rectangle(hub_x + 2.0, hub_y + 1.0, 2.0, 1.0, steel_hi);
}

/// 16-bit storybook spring bumper orb with colored plum rim (no black contours) and elastic pop.
fn draw_bouncer(x: f32, y: f32, revealed: i64, anim: i64, frame: u64) {
    if revealed == 0 {
        return;
    }
    // Elastic squash-and-stretch offsets when bouncing or newly revealed.
    let (ox, oy, w, h, flash) = match anim {
        11..=14 => (-1.0, -1.0, 18.0, 18.0, true),
        7..=10 => (1.0, -1.0, 14.0, 18.0, false),
        4..=6 => (-1.0, 1.0, 18.0, 14.0, false),
        1..=3 => (0.0, 0.0, 16.0, 16.0, false),
        _ => (0.0, 0.0, 16.0, 16.0, false),
    };
    let bx = x + ox;
    let by = y + oy;

    let rim = Color::new(0.31, 0.16, 0.30, 1.0); // warm deep plum contour (not pure black)
    let shadow = Color::new(0.61, 0.21, 0.36, 1.0); // rich berry underside
    let body = if flash {
        Color::new(0.95, 0.56, 0.67, 1.0)
    } else {
        Color::new(0.84, 0.35, 0.48, 1.0)
    };
    let dome_hi = if flash {
        Color::new(1.0, 0.88, 0.82, 1.0)
    } else {
        Color::new(0.96, 0.57, 0.64, 1.0)
    };
    let spec = Color::new(1.0, 0.85, 0.88, 1.0);
    let gold = Color::new(0.97, 0.84, 0.49, 1.0);
    let cream = Color::new(1.0, 0.98, 0.89, 1.0);

    // Rounded cushion silhouette (cut 2x2 corners for a plump orb feel).
    draw_rectangle(bx + 2.0, by, w - 4.0, h, rim);
    draw_rectangle(bx, by + 2.0, w, h - 4.0, rim);
    draw_rectangle(bx + 1.0, by + 1.0, w - 2.0, h - 2.0, rim);

    // Inner cushion body & shading.
    draw_rectangle(bx + 2.0, by + 1.0, w - 4.0, h - 2.0, shadow);
    draw_rectangle(bx + 1.0, by + 2.0, w - 2.0, h - 4.0, shadow);
    draw_rectangle(bx + 2.0, by + 1.0, w - 4.0, h - 4.0, body);
    draw_rectangle(bx + 1.0, by + 2.0, w - 2.0, h - 5.0, body);

    // Sunlit upper dome highlight.
    draw_rectangle(bx + 3.0, by + 2.0, w - 6.0, 3.0, dome_hi);
    draw_rectangle(bx + 4.0, by + 2.0, (w - 9.0).max(2.0), 1.0, spec);

    // Subtle golden corner studs.
    draw_rectangle(bx + 3.0, by + 3.0, 1.0, 1.0, gold);
    draw_rectangle(bx + w - 4.0, by + 3.0, 1.0, 1.0, gold);
    draw_rectangle(bx + 3.0, by + h - 4.0, 1.0, 1.0, gold);
    draw_rectangle(bx + w - 4.0, by + h - 4.0, 1.0, 1.0, gold);

    // Center 4-point starburst emblem (gently glints every ~40 frames).
    let mx = bx + (w * 0.5).floor();
    let my = by + (h * 0.5).floor();
    let glint = flash || (frame / 10).is_multiple_of(4);
    let star_col = if glint { cream } else { gold };
    draw_rectangle(mx - 3.0, my - 1.0, 6.0, 2.0, gold);
    draw_rectangle(mx - 1.0, my - 3.0, 2.0, 6.0, gold);
    draw_rectangle(mx - 2.0, my - 1.0, 4.0, 2.0, star_col);
    draw_rectangle(mx - 1.0, my - 2.0, 2.0, 4.0, star_col);
    draw_rectangle(mx - 1.0, my - 1.0, 2.0, 2.0, cream);
}

/// Draw the shimmering Moonwing Cloak pickup item (16x16 soft-contour pixel art).
fn draw_moonwing_pickup(art: &Art, x: f32, y: f32, frame: u64) {
    let bob = ((frame as f32) * 0.09).sin() * 2.0;
    let bx = x.floor() - 1.0;
    let by = (y + bob).floor() - 1.0;

    // Subtle starlight aura behind the cloak.
    let pulse = 0.20 + 0.08 * ((frame as f32) * 0.12).sin();
    draw_rectangle(
        bx + 1.0,
        by + 2.0,
        14.0,
        11.0,
        Color::new(0.60, 0.56, 0.96, pulse * 0.45),
    );
    let idx = ((frame / 12) as usize) % art.moonwing.pickup.len();
    draw_texture(&art.moonwing.pickup[idx], bx, by, WHITE);
}

/// Draw the Moonwing Cloak flowing behind upright Luna:
/// - During neutral slow-fall (`p.slow_falling`), the cape billows wide & high behind her outside
///   the hitbox catching the updraft.
/// - While standing, walking, running, or jumping, it drapes and streams softly behind her shoulders.
fn draw_worn_moonwing_cloak(art: &Art, x: f32, feet_y: f32, p: &Player, frame: u64, tint: Color) {
    let facing_left = p.facing < 0;
    if p.slow_falling {
        let idx = ((frame / 5) as usize) % art.moonwing.slow_fall_cape.len();
        let tex = &art.moonwing.slow_fall_cape[idx];
        // Right-facing offset dx = -18.0 (width 22) attaches snugly behind Luna's shoulders;
        // mirrored across player center (x + 6) gives x + 8.0 when facing left.
        let draw_x = if facing_left { x + 8.0 } else { x - 18.0 };
        let draw_y = feet_y - 23.0;
        draw_texture_ex(
            tex,
            draw_x,
            draw_y,
            tint,
            DrawTextureParams {
                flip_x: facing_left,
                ..Default::default()
            },
        );
        return;
    }

    let idx = if p.vx.abs() > 80 || !p.on_ground {
        1 + (((frame / 5) as usize) % 2)
    } else {
        0
    };
    let tex = &art.moonwing.drape_cape[idx];
    let draw_x = if facing_left { x + 6.0 } else { x - 12.0 };
    let draw_y = if p.crouching || p.sliding {
        feet_y - 14.0
    } else {
        feet_y - 20.0
    };
    draw_texture_ex(
        tex,
        draw_x,
        draw_y,
        tint,
        DrawTextureParams {
            flip_x: facing_left,
            ..Default::default()
        },
    );
}

/// Draw Luna in horizontal Moonwing glide or nose-up air-brake pose using hand-authored
/// soft-contour 16-bit pixel art matching `fox.png`.
fn draw_gliding_fox(art: &Art, x: f32, feet_y: f32, p: &Player, frame: u64, tint: Color) {
    let facing_left = p.facing < 0;
    let draw_x = x - 10.0;
    if p.glide_braking {
        let idx = ((frame / 4) as usize) % art.moonwing.brake.len();
        draw_texture_ex(
            &art.moonwing.brake[idx],
            draw_x,
            feet_y - 22.0,
            tint,
            DrawTextureParams {
                flip_x: facing_left,
                ..Default::default()
            },
        );
    } else {
        let idx = ((frame / 5) as usize) % art.moonwing.glide.len();
        let speed_lift = if p.vx.abs() >= 680 { -1.0 } else { 0.0 };
        draw_texture_ex(
            &art.moonwing.glide[idx],
            draw_x,
            feet_y - 18.0 + speed_lift,
            tint,
            DrawTextureParams {
                flip_x: facing_left,
                ..Default::default()
            },
        );
    }
}

/// Draw the shimmering Starlight Bow pickup item (16x16 soft-contour pixel art).
fn draw_starlight_bow_pickup(art: &Art, x: f32, y: f32, frame: u64) {
    let bob = ((frame as f32) * 0.09).sin() * 2.0;
    let bx = x.floor() - 1.0;
    let by = (y + bob).floor() - 1.0;

    // Subtle warm starlight-emerald aura behind the bow.
    let pulse = 0.22 + 0.08 * ((frame as f32) * 0.12).sin();
    draw_rectangle(
        bx + 1.0,
        by + 2.0,
        14.0,
        12.0,
        Color::new(0.52, 0.88, 0.66, pulse * 0.36),
    );
    let idx = ((frame / 12) as usize) % art.starlight_bow.pickup.len();
    draw_texture(&art.starlight_bow.pickup[idx], bx, by, WHITE);
}

/// Frames after firing during which Luna displays her extended Starlight Bow draw/release pose.
const BOW_SHOOT_POSE_FRAMES: u8 = 14;

fn bow_shoot_pose_frame(p: &Player, max_cooldown: u8) -> Option<usize> {
    if p.powerup != Powerup::StarlightBow || p.bow_cooldown == 0 {
        return None;
    }
    let elapsed = max_cooldown.saturating_sub(p.bow_cooldown);
    if elapsed >= BOW_SHOOT_POSE_FRAMES {
        return None;
    }
    Some(match elapsed {
        0..=2 => 0,
        3..=8 => 1,
        _ => 2,
    })
}

/// Draw the slung quiver & crescent bow tip peeking behind Luna when Starlight Bow is equipped
/// and she is not actively firing or crouching.
fn draw_worn_starlight_bow_back(
    art: &Art,
    x: f32,
    feet_y: f32,
    p: &Player,
    max_cooldown: u8,
    tint: Color,
) {
    if p.crouching || p.sliding || bow_shoot_pose_frame(p, max_cooldown).is_some() {
        return;
    }
    let facing_left = p.facing < 0;
    let draw_x = if facing_left { x + 8.0 } else { x - 6.0 };
    let draw_y = feet_y - 20.0;
    draw_texture_ex(
        &art.starlight_bow.back_quiver,
        draw_x,
        draw_y,
        tint,
        DrawTextureParams {
            flip_x: facing_left,
            ..Default::default()
        },
    );
}

/// Draw Luna's feathered forest-emerald ranger cap and (while firing) the Starlight Bow release
/// overlay on top of her fox sprite.
#[allow(clippy::too_many_arguments)]
fn draw_worn_starlight_bow_front(
    art: &Art,
    x: f32,
    feet_y: f32,
    p: &Player,
    fox_frame: usize,
    max_cooldown: u8,
    frame: u64,
    tint: Color,
) {
    let facing_left = p.facing < 0;
    let feather_flutter = if p.vx.abs() > 80 || !p.on_ground {
        ((frame / 6) as usize) % art.starlight_bow.cap.len()
    } else {
        ((frame / 28) as usize) % art.starlight_bow.cap.len()
    };
    let (cap_x, cap_y) = if p.crouching {
        (if facing_left { x - 1.0 } else { x - 7.0 }, feet_y - 22.0)
    } else if p.sliding {
        (if facing_left { x - 1.0 } else { x - 7.0 }, feet_y - 25.0)
    } else {
        let head_bob = match fox_frame {
            1 | 3 | 12 => 1.0,
            5 | 14 => -1.0,
            _ => 0.0,
        };
        (
            if facing_left { x - 2.0 } else { x - 6.0 },
            feet_y - 31.0 + head_bob,
        )
    };
    draw_texture_ex(
        &art.starlight_bow.cap[feather_flutter],
        cap_x,
        cap_y,
        tint,
        DrawTextureParams {
            flip_x: facing_left,
            ..Default::default()
        },
    );

    if let Some(shoot_idx) = bow_shoot_pose_frame(p, max_cooldown)
        && p.carrying.is_none()
        && !p.sliding
    {
        let (bow_x, bow_y) = if p.crouching {
            (if facing_left { x - 15.0 } else { x + 9.0 }, feet_y - 15.0)
        } else {
            (if facing_left { x - 16.0 } else { x + 10.0 }, feet_y - 19.0)
        };
        draw_texture_ex(
            &art.starlight_bow.bow_shoot[shoot_idx],
            bow_x,
            bow_y,
            tint,
            DrawTextureParams {
                flip_x: facing_left,
                ..Default::default()
            },
        );
    }
}

/// Draw all straight-flying Starlight Arrows currently in flight.
fn draw_starlight_arrows(game: &Game, art: &Art, cx: i32, cy: i32) {
    let idx = ((game.state.frame / 4) as usize) % art.starlight_bow.arrow.len();
    let tex = &art.starlight_bow.arrow[idx];
    for arrow in &game.state.arrows {
        let ax = (arrow.x.div_euclid(SUB) - cx) as f32;
        let ay = (arrow.y.div_euclid(SUB) - cy) as f32;
        let flip_x = arrow.facing < 0;
        // Center the 16x9 sprite over the 10x5 hitbox (extending the glowing fletching slightly behind).
        let draw_x = if flip_x { ax - 1.0 } else { ax - 5.0 };
        let draw_y = ay - 2.0;
        draw_texture_ex(
            tex,
            draw_x,
            draw_y,
            WHITE,
            DrawTextureParams {
                flip_x,
                ..Default::default()
            },
        );
    }
}

fn draw_entity(game: &Game, art: &Art, defeat_fx: &DefeatFx, e: &Entity, cx: i32, cy: i32) {
    let s = &game.state;
    let (x, y) = (
        (e.x.div_euclid(SUB) - cx) as f32,
        (e.y.div_euclid(SUB) - cy) as f32,
    );
    match e.kind.as_str() {
        "walker" => {
            let frame = if e.vx != 0 {
                ((s.frame / 10) % 2) as f32
            } else {
                0.0
            };
            let facing_left = if e.vx != 0 {
                e.vx < 0
            } else {
                e.vars.get("dir").copied().unwrap_or(-1) < 0
            };
            draw_texture_ex(
                &art.walker,
                x - 2.0,
                y - 1.0,
                WHITE,
                DrawTextureParams {
                    source: Some(Rect::new(frame * 18.0, 0.0, 18.0, 16.0)),
                    flip_x: facing_left,
                    ..Default::default()
                },
            );
        }
        "hopper" => {
            let frame = if e.on_ground { 0.0 } else { 1.0 };
            let facing_left = if e.vx != 0 {
                e.vx < 0
            } else {
                s.player.x < e.x
            };
            draw_texture_ex(
                &art.hopper,
                x - 2.0,
                y - 3.0,
                WHITE,
                DrawTextureParams {
                    source: Some(Rect::new(frame * 18.0, 0.0, 18.0, 16.0)),
                    flip_x: facing_left,
                    ..Default::default()
                },
            );
        }
        "roller" => {
            let state = e.vars.get("state").copied().unwrap_or(0);
            let dir = e.vars.get("dir").copied().unwrap_or(-1);
            let timer = e.vars.get("timer").copied().unwrap_or(0);
            let facing_left = if state == 3 {
                s.player.facing < 0
            } else if e.vx != 0 {
                e.vx < 0
            } else {
                dir < 0
            };
            let (frame, shake_x) = match state {
                0 => {
                    let f = if e.vx != 0 {
                        ((s.frame / 10) % 2) as f32
                    } else {
                        0.0
                    };
                    (f, 0.0)
                }
                1 => {
                    if timer > 0 && timer <= 90 {
                        let step = if timer <= 30 { 4 } else { 8 };
                        let phase = (s.frame / step) % 2;
                        let f = if phase == 0 { 2.0 } else { 3.0 };
                        let shake = if phase == 0 { -1.0 } else { 0.0 };
                        (f, shake)
                    } else {
                        (2.0, 0.0)
                    }
                }
                3 => (2.0, 0.0),
                _ => {
                    const SPIN: [f32; 3] = [2.0, 4.0, 5.0];
                    (SPIN[((s.frame / 3) as usize) % SPIN.len()], 0.0)
                }
            };
            let pulse = defeat_fx.compact_pulse(e.id);
            let (dest_w, dest_h) = match pulse {
                5..=6 => (20.0, 12.0),
                3..=4 => (19.0, 14.0),
                1..=2 => (17.0, 17.0),
                _ => (18.0, 16.0),
            };
            let ox = (18.0 - dest_w) * 0.5;
            let oy = 16.0 - dest_h;
            draw_texture_ex(
                &art.roller,
                x - 2.0 + shake_x + ox,
                y - 1.0 + oy,
                WHITE,
                DrawTextureParams {
                    source: Some(Rect::new(frame * 18.0, 0.0, 18.0, 16.0)),
                    dest_size: (pulse > 0).then(|| vec2(dest_w, dest_h)),
                    flip_x: facing_left,
                    ..Default::default()
                },
            );
        }
        "bird" => {
            let (frame, facing_left) = bird_anim(s.frame, e);
            draw_texture_ex(
                &art.bird,
                x - 2.0,
                y - 2.0,
                WHITE,
                DrawTextureParams {
                    source: Some(Rect::new(frame * 18.0, 0.0, 18.0, 16.0)),
                    flip_x: facing_left,
                    ..Default::default()
                },
            );
        }
        "stone" => {
            draw_texture(&art.stone, x, y, WHITE);
        }
        "falling_platform" => {
            let state = e.vars.get("state").copied().unwrap_or(0);
            draw_falling_platform(x, y, game.entity_w_px(e), state, s.frame);
        }
        "shudder_platform" => {
            let state = e.vars.get("state").copied().unwrap_or(0);
            let timer = e.vars.get("timer").copied().unwrap_or(0);
            draw_shudder_platform(x, y, game.entity_w_px(e), state, timer, s.frame);
        }
        "moving_platform" => {
            draw_moving_platform(x, y, game.entity_w_px(e), e.vx, e.vy, s.frame);
        }
        "bouncer" | "hidden_bouncer" => {
            let revealed = e.vars.get("revealed").copied().unwrap_or(1);
            let anim = e.vars.get("anim").copied().unwrap_or(0);
            draw_bouncer(x, y, revealed, anim, s.frame);
        }
        "moonwing_cloak" => {
            draw_moonwing_pickup(art, x, y, s.frame);
        }
        "starlight_bow" => {
            draw_starlight_bow_pickup(art, x, y, s.frame);
        }
        _ => {
            let def = &game.level.defs[&e.kind];
            draw_rectangle(x, y, game.entity_w_px(e) as f32, def.h as f32, MAGENTA);
        }
    }
}

/// Draw a tiny foreground fox paw gripping the near side of a carried item so the hold reads clearly.
fn draw_carry_grip_paw(x: f32, feet_y: f32, facing_left: bool) {
    let outline = Color::new(0.15, 0.22, 0.38, 1.0); // #263761
    let fur = Color::new(0.64, 0.80, 0.96, 1.0); // #a3cbf5
    let paw = Color::new(1.0, 0.99, 0.96, 1.0); // #fffcf5
    let py = feet_y - 12.0;
    if facing_left {
        let px = x - 4.0;
        draw_rectangle(px - 1.0, py, 5.0, 4.0, outline);
        draw_rectangle(px, py + 1.0, 2.0, 2.0, paw);
        draw_rectangle(px + 2.0, py + 1.0, 2.0, 2.0, fur);
    } else {
        let px = x + 12.0;
        draw_rectangle(px, py, 5.0, 4.0, outline);
        draw_rectangle(px, py + 1.0, 2.0, 2.0, fur);
        draw_rectangle(px + 2.0, py + 1.0, 2.0, 2.0, paw);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_world(
    game: &Game,
    art: &Art,
    sprint_fx: &SprintFx,
    defeat_fx: &DefeatFx,
    coin_fx: &CoinFx,
    bouncer_fx: &BouncerFx,
    moonwing_fx: &MoonwingFx,
    bow_fx: &StarlightBowFx,
    player_death_fx: &PlayerDeathFx,
    level_clear_fx: &LevelClearFx,
) {
    let s = &game.state;
    let (cx, cy) = (s.cam_x.div_euclid(SUB), s.cam_y.div_euclid(SUB));
    let theme = art.theme(game.level.theme);

    // Layered sky and parallax storybook hills matched to the level's world theme.
    draw_parallax_layer(&theme.sky, cx / 20, 0.0);
    if game.level.theme == WorldTheme::Twilight {
        draw_twilight_twinkles(cx / 20, s.frame);
    }
    draw_parallax_layer(&theme.hills_far, (cx * 3) / 20, 88.0);
    draw_parallax_layer(&theme.hills_near, (cx * 7) / 20, 116.0);

    let (c0, r0) = (cx.div_euclid(TILE_PX), cy.div_euclid(TILE_PX));
    draw_semisolids(game, theme, cx, cy, c0, r0);
    let moon_sway = ((s.frame / 28) % 2) as i32;
    let sparkle_on = s.status == Status::Won || (s.frame / 18).is_multiple_of(3);

    for r in r0..=r0 + SCREEN_H / TILE_PX + 1 {
        for c in c0..=c0 + SCREEN_W / TILE_PX + 1 {
            let x = (c * TILE_PX - cx) as f32;
            let y = (r * TILE_PX - cy) as f32;
            match game.level.tile(c, r) {
                Tile::Solid => {
                    let above = game.level.tile(c, r - 1);
                    let top_open = !matches!(above, Tile::Solid | Tile::Slope(_));
                    let left_tile = game.level.tile(c - 1, r);
                    let right_tile = game.level.tile(c + 1, r);
                    let left_open = c > 0
                        && !matches!(left_tile, Tile::Solid)
                        && !matches!(left_tile, Tile::Slope(k) if k.crests_right());
                    let right_open = c + 1 < game.level.width
                        && !matches!(right_tile, Tile::Solid)
                        && !matches!(right_tile, Tile::Slope(k) if k.crests_left());
                    if top_open {
                        let tx = match (left_open, right_open) {
                            (true, true) => 4,
                            (true, false) => 0,
                            (false, true) => 3,
                            (false, false) => 1 + c.rem_euclid(2),
                        };
                        draw_tile(theme, tx, 0, x, y);
                        // Sprinkle grass tufts & wildflowers on open turf.
                        if game.level.tile(c, r - 1) == Tile::Empty
                            && (c * 5 + r * 3).rem_euclid(3) == 0
                        {
                            let deco = 5 + (c * 7 + r).rem_euclid(3);
                            draw_tile(theme, deco, 0, x, y - TILE_PX as f32);
                        }
                    } else if r >= game.level.height - 1 {
                        draw_tile(theme, 4 + c.rem_euclid(2), 1, x, y);
                    } else {
                        let parity = (c + r).rem_euclid(2) == 0;
                        let tx = if left_open {
                            if parity { 0 } else { 6 }
                        } else if right_open {
                            if parity { 3 } else { 7 }
                        } else if parity {
                            1
                        } else {
                            2
                        };
                        draw_tile(theme, tx, 1, x, y);
                    }
                    // Seamlessly continue the diagonal turf lip from a solid slope tile above.
                    if let Tile::Slope(kind) = above {
                        draw_slope_tile(theme, kind, 1, x, y);
                    }
                }
                Tile::Platform => {
                    let left_open = game.level.tile(c - 1, r) != Tile::Platform;
                    let right_open = game.level.tile(c + 1, r) != Tile::Platform;
                    let tx = match (left_open, right_open) {
                        (true, true) => 4,
                        (true, false) => 0,
                        (false, true) => 3,
                        (false, false) => 1 + c.rem_euclid(2),
                    };
                    draw_tile(theme, tx, 2, x, y);
                    if (c + r).rem_euclid(2) == 0 {
                        let ivy = 5 + (c * 3 + r).rem_euclid(3);
                        draw_tile(theme, ivy, 2, x, y + 10.0);
                    }
                }
                Tile::Slope(kind) => {
                    draw_slope_tile(theme, kind, 0, x, y);
                }
                Tile::Goal => {
                    let top_of_goal = game.level.tile(c, r - 1) != Tile::Goal;
                    let bottom_of_goal = game.level.tile(c, r + 1) != Tile::Goal;
                    if top_of_goal {
                        let bell_sway = level_clear_fx.bell_sway_x();
                        draw_tile(theme, 3, 3, x, y);
                        draw_tile(theme, 2, 3, x - TILE_PX as f32 + bell_sway, y);
                        let moon_tx = if moon_sway == 0 { 4 } else { 6 };
                        draw_tile(
                            theme,
                            moon_tx,
                            3,
                            x - TILE_PX as f32 + bell_sway,
                            y + TILE_PX as f32,
                        );
                        if sparkle_on {
                            draw_tile(theme, 5, 3, x - TILE_PX as f32 - 8.0, y + 8.0);
                        }
                    } else if bottom_of_goal {
                        draw_tile(theme, 0, 3, x, y);
                    } else {
                        draw_tile(theme, 1, 3, x, y);
                    }
                }
                Tile::SecretGoal => {
                    let top_of_shrine = game.level.tile(c, r - 1) != Tile::SecretGoal;
                    let bottom_of_shrine = game.level.tile(c, r + 1) != Tile::SecretGoal;
                    let tx = if top_of_shrine {
                        2
                    } else if bottom_of_shrine {
                        0
                    } else {
                        1
                    };
                    let sway =
                        if top_of_shrine && game.state.won_exit.as_deref() == Some(EXIT_SECRET) {
                            level_clear_fx.bell_sway_x()
                        } else {
                            0.0
                        };
                    draw_texture_ex(
                        &art.overworld,
                        x + sway,
                        y,
                        WHITE,
                        DrawTextureParams {
                            source: Some(Rect::new(
                                tx as f32 * TILE_PX as f32,
                                3.0 * TILE_PX as f32,
                                TILE_PX as f32,
                                TILE_PX as f32,
                            )),
                            ..Default::default()
                        },
                    );
                    if top_of_shrine && sparkle_on {
                        draw_texture_ex(
                            &art.overworld,
                            x,
                            y - 4.0,
                            WHITE,
                            DrawTextureParams {
                                source: Some(Rect::new(
                                    3.0 * TILE_PX as f32,
                                    3.0 * TILE_PX as f32,
                                    TILE_PX as f32,
                                    TILE_PX as f32,
                                )),
                                ..Default::default()
                            },
                        );
                    }
                }
                Tile::Empty => {}
            }
        }
    }

    draw_coins(game, art, cx, cy);
    draw_platform_tracks(game, cx, cy);

    // Draw platforms first so entities standing on them render crisply on top.
    for e in &s.entities {
        if !game.level.defs[&e.kind].platform {
            continue;
        }
        draw_entity(game, art, defeat_fx, e, cx, cy);
    }

    for e in &s.entities {
        if s.player.carrying == Some(e.id) || game.level.defs[&e.kind].platform {
            continue;
        }
        draw_entity(game, art, defeat_fx, e, cx, cy);
    }

    sprint_fx.draw_behind_player(art, cx, cy);

    // Storybook fox protagonist (24x28 sprite anchored to the player's feet, or horizontal
    // Moonwing Cloak glide / air-brake pose while gliding).
    let p = &s.player;
    let invuln_blink_hide = p.invuln > 0 && (p.invuln / 3) % 2 == 1;
    if !player_death_fx.hides_player() && !level_clear_fx.hides_player() && !invuln_blink_hide {
        let x = (p.x.div_euclid(SUB) - cx) as f32;
        let feet_y = ((p.y + game.player_h_sub()).div_euclid(SUB) - cy) as f32;
        let fox_tint = if sprint_fx.burst_flash > 0 && sprint_fx.burst_flash % 2 == 1 {
            Color::new(1.0, 0.98, 0.80, 1.0)
        } else if p.invuln > 74 {
            Color::new(1.0, 0.95, 0.95, 0.92)
        } else {
            WHITE
        };

        if p.gliding {
            draw_gliding_fox(art, x, feet_y, p, s.frame, fox_tint);
        } else {
            if p.powerup == Powerup::Moonwing {
                draw_worn_moonwing_cloak(art, x, feet_y, p, s.frame, fox_tint);
            } else if p.powerup == Powerup::StarlightBow {
                draw_worn_starlight_bow_back(
                    art,
                    x,
                    feet_y,
                    p,
                    game.feel.bow_cooldown_frames,
                    fox_tint,
                );
            }
            let fox_frame = player_fox_frame(game);
            draw_texture_ex(
                &art.fox,
                x - 6.0,
                feet_y - 27.0,
                fox_tint,
                DrawTextureParams {
                    source: Some(Rect::new((fox_frame as f32) * 24.0, 0.0, 24.0, 28.0)),
                    flip_x: p.facing < 0,
                    ..Default::default()
                },
            );
            if p.powerup == Powerup::StarlightBow {
                draw_worn_starlight_bow_front(
                    art,
                    x,
                    feet_y,
                    p,
                    fox_frame,
                    game.feel.bow_cooldown_frames,
                    s.frame,
                    fox_tint,
                );
            }
        }

        if let Some(id) = p.carrying
            && let Some(e) = s.entities.iter().find(|e| e.id == id)
        {
            draw_entity(game, art, defeat_fx, e, cx, cy);
            if !p.crouching && p.carry_turn == 0 {
                draw_carry_grip_paw(x, feet_y, p.facing < 0);
            }
        }
    }

    draw_starlight_arrows(game, art, cx, cy);
    defeat_fx.draw(art, cx, cy);
    coin_fx.draw(cx, cy);
    bouncer_fx.draw(cx, cy);
    moonwing_fx.draw(cx, cy);
    bow_fx.draw(cx, cy);
    player_death_fx.draw(art, cx, cy);
    level_clear_fx.draw(art, cx, cy);
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Superluna".to_string(),
        window_width: SCREEN_W * SCALE,
        window_height: SCREEN_H * SCALE,
        high_dpi: false,
        ..Default::default()
    }
}

enum ScreenMode {
    Overworld,
    Level { level_id: String },
}

enum PendingTransition {
    EnterLevel(String),
    ReturnToMap,
    WarpWorld {
        target_world: String,
        target_node: String,
    },
}

struct FadeTransition {
    phase_out: bool,
    ticks: u8,
    duration: u8,
    pending: Option<PendingTransition>,
}

impl FadeTransition {
    fn new() -> Self {
        Self {
            phase_out: false,
            ticks: 0,
            duration: 14,
            pending: None,
        }
    }

    fn is_active(&self) -> bool {
        self.pending.is_some() || self.ticks > 0
    }

    fn is_fading_out(&self) -> bool {
        self.pending.is_some() && self.phase_out
    }

    fn is_returning_to_map(&self) -> bool {
        matches!(self.pending, Some(PendingTransition::ReturnToMap))
    }

    fn clear(&mut self) {
        self.phase_out = false;
        self.ticks = 0;
        self.pending = None;
    }

    fn start(&mut self, action: PendingTransition) {
        if self.pending.is_some() {
            return;
        }
        self.phase_out = true;
        self.pending = Some(action);
    }

    fn force_return_to_map(&mut self) {
        if self.is_returning_to_map() {
            return;
        }
        self.phase_out = true;
        self.pending = Some(PendingTransition::ReturnToMap);
    }

    /// Advance one 60 Hz frame. Returns the pending transition at the midpoint peak of black.
    fn step(&mut self) -> Option<PendingTransition> {
        if self.pending.is_some() && self.phase_out {
            self.ticks = self.ticks.saturating_add(1);
            if self.ticks >= self.duration {
                self.ticks = self.duration;
                self.phase_out = false;
                return self.pending.take();
            }
        } else if self.ticks > 0 {
            self.ticks = self.ticks.saturating_sub(1);
        }
        None
    }

    fn alpha(&self) -> f32 {
        (self.ticks as f32 / self.duration as f32).clamp(0.0, 1.0)
    }
}

/// Outcome of pressing gamepad `Select` inside a level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SelectAction {
    RestartLevel,
    ReturnToMap,
}

/// Tracks gamepad `Select` taps inside a level: a single press restarts the level immediately,
/// and a second press within [`Self::DOUBLE_TAP_WINDOW_TICKS`] returns to the world map.
struct SelectTapTracker {
    window_ticks: u8,
}

impl SelectTapTracker {
    /// 60 Hz ticks allowed between two `Select` presses to return to the world map (0.75 s).
    const DOUBLE_TAP_WINDOW_TICKS: u8 = 45;

    fn new() -> Self {
        Self { window_ticks: 0 }
    }

    fn reset(&mut self) {
        self.window_ticks = 0;
    }

    fn tick(&mut self) {
        self.window_ticks = self.window_ticks.saturating_sub(1);
    }

    fn on_press(&mut self) -> SelectAction {
        if self.window_ticks > 0 {
            self.window_ticks = 0;
            SelectAction::ReturnToMap
        } else {
            self.window_ticks = Self::DOUBLE_TAP_WINDOW_TICKS;
            SelectAction::RestartLevel
        }
    }
}

#[derive(Default)]
struct CliOptions {
    start_level: Option<String>,
    level_file: Option<String>,
    unlock_all: bool,
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_cli_args(args: impl IntoIterator<Item = String>) -> CliOptions {
    let mut opt = CliOptions::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        if let Some(val) = arg.strip_prefix("--level=") {
            opt.start_level = Some(val.to_string());
        } else if let Some(val) = arg.strip_prefix("--level-file=") {
            opt.level_file = Some(val.to_string());
        } else {
            match arg.as_str() {
                "--level" => {
                    opt.start_level = it.next();
                }
                "--level-file" => {
                    opt.level_file = it.next();
                }
                "--unlock-all" => {
                    opt.unlock_all = true;
                }
                _ => {}
            }
        }
    }
    opt
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_cli_options() -> CliOptions {
    parse_cli_args(std::env::args().skip(1))
}

#[cfg(target_arch = "wasm32")]
fn parse_cli_options() -> CliOptions {
    CliOptions::default()
}

fn confirm_key_pressed(pad_buttons: Buttons, prev_pad_buttons: Buttons, pad_start: bool) -> bool {
    let kb = is_key_pressed(KeyCode::Z)
        || is_key_pressed(KeyCode::Space)
        || is_key_pressed(KeyCode::Enter)
        || is_key_pressed(KeyCode::K);
    let pad_jump_edge = pad_buttons.has(Buttons::JUMP) && !prev_pad_buttons.has(Buttons::JUMP);
    kb || pad_jump_edge || pad_start
}

fn play_sfx(sfx: Option<&Sound>, muted: bool, volume: f32) {
    if !muted && let Some(sound) = sfx {
        play_sound(
            sound,
            PlaySoundParams {
                looped: false,
                volume,
            },
        );
    }
}

fn select_initial_mode(
    loaded: &Loaded,
    extra_level_id: Option<String>,
    start_level: Option<String>,
) -> (ScreenMode, String) {
    let requested_level = extra_level_id.or(start_level);
    if let Some(lvl_id) = requested_level
        && loaded.levels.contains_key(&lvl_id)
    {
        (
            ScreenMode::Level {
                level_id: lvl_id.clone(),
            },
            lvl_id,
        )
    } else {
        let fallback = loaded
            .levels
            .keys()
            .next()
            .cloned()
            .unwrap_or_else(|| "meadow-1".to_string());
        (ScreenMode::Overworld, fallback)
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let cli = parse_cli_options();
    let (mut loaded, extra_level_id) = load_startup_content(std::path::Path::new("content"), &cli);
    let mut art = Art::load();
    let mut world_caches = build_world_caches(&loaded.worlds);

    let start_world_id = loaded.default_world_id();
    let start_world = loaded
        .world(&start_world_id)
        .expect("at least one world map exists");
    let mut progress = WorldProgress::new(&start_world.id, &start_world.start_node);
    progress.unlock_all = cli.unlock_all;
    progress.seed_initial_reveals(&loaded.worlds);

    let mut overworld_state = OverworldState::new(&start_world, &start_world.start_node);
    let mut overworld_fx = OverworldFx::new();
    let mut pause_menu = PauseMenu::new();
    let mut fade = FadeTransition::new();
    let mut select_taps = SelectTapTracker::new();

    let make_game = |l: &Loaded, level_id: &str| {
        let level = l
            .level(level_id)
            .or_else(|| l.levels.values().next().cloned())
            .expect("at least one level exists");
        Game::new(level, l.feel.clone(), 0, &l.scripts)
    };

    let (mut mode, initial_level_id) =
        select_initial_mode(&loaded, extra_level_id, cli.start_level);

    let mut game = make_game(&loaded, &initial_level_id);
    let mut level_clear_recorded = false;
    let mut music = MusicPlayer::new();
    let mut gamepad = GamepadInput::new();
    let mut prev_pad_buttons = Buttons::NONE;
    let mut sprint_fx = SprintFx::new();
    let mut defeat_fx = DefeatFx::new();
    defeat_fx.sync(&game);
    let mut coin_fx = CoinFx::new(&game);
    let mut platform_fx = PlatformFx::new(&game);
    let mut bouncer_fx = BouncerFx::new(&game);
    let mut moonwing_fx = MoonwingFx::new(&game);
    let mut bow_fx = StarlightBowFx::new(&game);
    let mut player_death_fx = PlayerDeathFx::new(&game);
    let mut level_clear_fx = LevelClearFx::new(&game);

    let release_sfx = load_sound_from_bytes(&synthesize_release_sfx_wav())
        .await
        .ok();
    let compact_sfx = load_sound_from_bytes(&synthesize_compact_sfx_wav())
        .await
        .ok();
    let stomp_sfx = load_sound_from_bytes(&synthesize_stomp_sfx_wav())
        .await
        .ok();
    let player_hit_sfx = load_sound_from_bytes(&synthesize_player_hit_sfx_wav())
        .await
        .ok();
    let pit_fall_sfx = load_sound_from_bytes(&synthesize_pit_fall_sfx_wav())
        .await
        .ok();
    let goal_bell_sfx = load_sound_from_bytes(&synthesize_goal_bell_sfx_wav())
        .await
        .ok();
    let secret_shrine_sfx = load_sound_from_bytes(&synthesize_secret_shrine_sfx_wav())
        .await
        .ok();
    let coin_sfx = load_sound_from_bytes(&synthesize_coin_sfx_wav()).await.ok();
    let moon_coin_sfx = load_sound_from_bytes(&synthesize_moon_coin_sfx_wav())
        .await
        .ok();
    let platform_drop_sfx = load_sound_from_bytes(&synthesize_platform_drop_sfx_wav())
        .await
        .ok();
    let platform_shudder_sfx = load_sound_from_bytes(&synthesize_platform_shudder_sfx_wav())
        .await
        .ok();
    let bouncer_sfx = load_sound_from_bytes(&synthesize_bouncer_sfx_wav(false))
        .await
        .ok();
    let bouncer_reveal_sfx = load_sound_from_bytes(&synthesize_bouncer_sfx_wav(true))
        .await
        .ok();
    let moonwing_pickup_sfx = load_sound_from_bytes(&synthesize_moonwing_pickup_sfx_wav())
        .await
        .ok();
    let moonwing_glide_sfx = load_sound_from_bytes(&synthesize_moonwing_glide_sfx_wav())
        .await
        .ok();
    let moonwing_brake_sfx = load_sound_from_bytes(&synthesize_moonwing_brake_sfx_wav())
        .await
        .ok();
    let moonwing_loss_sfx = load_sound_from_bytes(&synthesize_moonwing_loss_sfx_wav())
        .await
        .ok();
    let bow_pickup_sfx = load_sound_from_bytes(&synthesize_bow_pickup_sfx_wav())
        .await
        .ok();
    let bow_shoot_sfx = load_sound_from_bytes(&synthesize_bow_shoot_sfx_wav())
        .await
        .ok();
    let bow_hit_sfx = load_sound_from_bytes(&synthesize_bow_hit_sfx_wav())
        .await
        .ok();
    let bow_ready_sfx = load_sound_from_bytes(&synthesize_bow_ready_sfx_wav())
        .await
        .ok();
    let map_step_sfx = load_sound_from_bytes(&synthesize_map_step_sfx_wav())
        .await
        .ok();
    let map_enter_sfx = load_sound_from_bytes(&synthesize_map_enter_sfx_wav())
        .await
        .ok();
    let map_reveal_sfx = load_sound_from_bytes(&synthesize_map_reveal_sfx_wav())
        .await
        .ok();
    let map_locked_sfx = load_sound_from_bytes(&synthesize_map_locked_sfx_wav())
        .await
        .ok();
    let map_warp_sfx = load_sound_from_bytes(&synthesize_map_warp_sfx_wav())
        .await
        .ok();
    let mut knock_sfx = Vec::with_capacity(KNOCK_COMBO_FREQS.len());
    for combo in 0..KNOCK_COMBO_FREQS.len() {
        knock_sfx.push(
            load_sound_from_bytes(&synthesize_knock_sfx_wav(combo))
                .await
                .ok(),
        );
    }

    let mut recording: Vec<Buttons> = Vec::new();
    let mut message = String::new();
    let mut message_until = 0.0;

    let initial_track: Option<String> = match &mode {
        ScreenMode::Overworld => start_world.music.clone(),
        ScreenMode::Level { .. } => game.level.music.clone(),
    };
    if let Err(e) = music.set_track(initial_track.as_deref(), false).await {
        message = format!("music failed: {e}");
        message_until = get_time() + 4.0;
    }

    let target = render_target(SCREEN_W as u32, SCREEN_H as u32);
    target.texture.set_filter(FilterMode::Nearest);
    let mut cam =
        Camera2D::from_display_rect(Rect::new(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32));
    cam.render_target = Some(target.clone());
    // Render targets are flipped vertically in macroquad.
    cam.zoom.y = -cam.zoom.y;

    let dt = 1.0 / superluna_core::FPS as f64;
    let mut acc = 0.0;
    loop {
        let now = get_time();
        let pad = gamepad.poll();
        if let Some(notice) = pad.notice {
            message = notice;
            message_until = now + 2.5;
        }
        let confirm_edge = confirm_key_pressed(pad.buttons, prev_pad_buttons, pad.start_pressed);
        let pad_up_edge = pad.buttons.has(Buttons::UP) && !prev_pad_buttons.has(Buttons::UP);
        let pad_down_edge = pad.buttons.has(Buttons::DOWN) && !prev_pad_buttons.has(Buttons::DOWN);
        prev_pad_buttons = pad.buttons;

        if is_key_pressed(KeyCode::M) {
            message = if music.toggle_mute() {
                "music muted".into()
            } else {
                "music on".into()
            };
            message_until = now + 2.0;
        }

        if is_key_pressed(KeyCode::F2) {
            match load_from_disk(cli.level_file.as_deref()) {
                Ok((l, extra_id)) => {
                    loaded = l;
                    art = Art::load();
                    world_caches = build_world_caches(&loaded.worlds);
                    progress.seed_initial_reveals(&loaded.worlds);
                    if let Some(new_id) = extra_id
                        && matches!(mode, ScreenMode::Level { .. })
                    {
                        mode = ScreenMode::Level { level_id: new_id };
                    }
                    match &mode {
                        ScreenMode::Overworld => {
                            let wid = if loaded.worlds.contains_key(&overworld_state.world_id) {
                                overworld_state.world_id.clone()
                            } else {
                                loaded.default_world_id()
                            };
                            if let Some(w) = loaded.world(&wid) {
                                let node = if w.node(&overworld_state.current_node).is_some() {
                                    overworld_state.current_node.clone()
                                } else {
                                    w.start_node.clone()
                                };
                                overworld_state = OverworldState::new(&w, &node);
                                overworld_state.queue_new_reveals(&w, &mut progress);
                                message = match music.set_track(w.music.as_deref(), true).await {
                                    Ok(()) => "content reloaded".into(),
                                    Err(e) => format!("reloaded (music failed: {e})"),
                                };
                            }
                        }
                        ScreenMode::Level { level_id } => {
                            game = make_game(&loaded, level_id);
                            level_clear_recorded = false;
                            pause_menu.close();
                            select_taps.reset();
                            sprint_fx.reset();
                            defeat_fx.reset(&game);
                            coin_fx.reset(&game);
                            platform_fx.reset(&game);
                            bouncer_fx.reset(&game);
                            moonwing_fx.reset(&game);
                            bow_fx.reset(&game);
                            player_death_fx.reset(&game);
                            level_clear_fx.reset(&game);
                            recording.clear();
                            message = match music.set_track(game.level.music.as_deref(), true).await
                            {
                                Ok(()) => "content reloaded".into(),
                                Err(e) => format!("reloaded (music failed: {e})"),
                            };
                        }
                    }
                }
                Err(e) => message = format!("reload failed: {e}"),
            }
            message_until = now + 4.0;
        }

        // Per-mode immediate actions (pause, restart, level-clear return, F5 replay save)
        match &mode {
            ScreenMode::Overworld => {}
            ScreenMode::Level { level_id } => {
                let level_id = level_id.clone();
                #[cfg(not(target_arch = "wasm32"))]
                if is_key_pressed(KeyCode::F5) {
                    message = save_replay(&level_id, &recording);
                    message_until = now + 4.0;
                }

                // Gamepad Select: first tap restarts immediately; second tap within the
                // double-tap window returns to the world map.
                if pad.select_pressed
                    && game.state.status != Status::Won
                    && !fade.is_returning_to_map()
                {
                    match select_taps.on_press() {
                        SelectAction::RestartLevel => {
                            pause_menu.close();
                            fade.clear();
                            game = make_game(&loaded, &level_id);
                            level_clear_recorded = false;
                            sprint_fx.reset();
                            defeat_fx.reset(&game);
                            coin_fx.reset(&game);
                            platform_fx.reset(&game);
                            bouncer_fx.reset(&game);
                            moonwing_fx.reset(&game);
                            bow_fx.reset(&game);
                            player_death_fx.reset(&game);
                            level_clear_fx.reset(&game);
                            recording.clear();
                            let _ = music.set_track(game.level.music.as_deref(), false).await;
                            message = "Select again: world map".into();
                            message_until = now
                                + SelectTapTracker::DOUBLE_TAP_WINDOW_TICKS as f64
                                    / superluna_core::FPS as f64;
                        }
                        SelectAction::ReturnToMap => {
                            pause_menu.close();
                            message_until = 0.0;
                            play_sfx(map_step_sfx.as_ref(), music.muted, MAP_SFX_VOLUME);
                            fade.force_return_to_map();
                        }
                    }
                } else if !fade.is_active()
                    && game.state.status == Status::Playing
                    && (is_key_pressed(KeyCode::Escape) || pad.start_pressed)
                {
                    if pause_menu.open {
                        pause_menu.close();
                    } else {
                        pause_menu.open_menu();
                    }
                } else if pause_menu.open && !fade.is_active() {
                    if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) || pad_up_edge {
                        pause_menu.move_cursor(-1);
                        play_sfx(map_step_sfx.as_ref(), music.muted, MAP_SFX_VOLUME * 0.7);
                    } else if is_key_pressed(KeyCode::Down)
                        || is_key_pressed(KeyCode::S)
                        || pad_down_edge
                    {
                        pause_menu.move_cursor(1);
                        play_sfx(map_step_sfx.as_ref(), music.muted, MAP_SFX_VOLUME * 0.7);
                    } else if confirm_edge {
                        match pause_menu.current_choice() {
                            PauseChoice::Resume => pause_menu.close(),
                            PauseChoice::Restart => {
                                pause_menu.close();
                                select_taps.reset();
                                game = make_game(&loaded, &level_id);
                                level_clear_recorded = false;
                                sprint_fx.reset();
                                defeat_fx.reset(&game);
                                coin_fx.reset(&game);
                                platform_fx.reset(&game);
                                bouncer_fx.reset(&game);
                                moonwing_fx.reset(&game);
                                bow_fx.reset(&game);
                                player_death_fx.reset(&game);
                                level_clear_fx.reset(&game);
                                recording.clear();
                                let _ = music.set_track(game.level.music.as_deref(), false).await;
                            }
                            PauseChoice::WorldMap => {
                                pause_menu.close();
                                select_taps.reset();
                                play_sfx(map_step_sfx.as_ref(), music.muted, MAP_SFX_VOLUME);
                                fade.start(PendingTransition::ReturnToMap);
                            }
                        }
                    }
                } else if !fade.is_active() && game.state.status != Status::Won {
                    // Instant retry on R (or Start while dead).
                    let restart_pressed = is_key_pressed(KeyCode::R)
                        || (pad.start_pressed && game.state.status == Status::Dead);
                    if restart_pressed {
                        select_taps.reset();
                        game = make_game(&loaded, &level_id);
                        level_clear_recorded = false;
                        sprint_fx.reset();
                        defeat_fx.reset(&game);
                        coin_fx.reset(&game);
                        platform_fx.reset(&game);
                        bouncer_fx.reset(&game);
                        moonwing_fx.reset(&game);
                        bow_fx.reset(&game);
                        player_death_fx.reset(&game);
                        level_clear_fx.reset(&game);
                        recording.clear();
                        let _ = music.set_track(game.level.music.as_deref(), false).await;
                    } else if game.state.status == Status::Dead && is_key_pressed(KeyCode::Escape) {
                        select_taps.reset();
                        fade.start(PendingTransition::ReturnToMap);
                    }
                }
            }
        }

        // Fixed 60 Hz simulation, decoupled from the display rate.
        let mut pending_map_confirm = matches!(mode, ScreenMode::Overworld) && confirm_edge;
        acc = (acc + get_frame_time() as f64).min(dt * 5.0);
        while acc >= dt {
            select_taps.tick();
            if let Some(transition) = fade.step() {
                match transition {
                    PendingTransition::EnterLevel(level_id) => {
                        game = make_game(&loaded, &level_id);
                        level_clear_recorded = false;
                        pause_menu.close();
                        select_taps.reset();
                        sprint_fx.reset();
                        defeat_fx.reset(&game);
                        coin_fx.reset(&game);
                        platform_fx.reset(&game);
                        bouncer_fx.reset(&game);
                        moonwing_fx.reset(&game);
                        bow_fx.reset(&game);
                        player_death_fx.reset(&game);
                        level_clear_fx.reset(&game);
                        recording.clear();
                        mode = ScreenMode::Level { level_id };
                        let _ = music.set_track(game.level.music.as_deref(), false).await;
                    }
                    PendingTransition::ReturnToMap => {
                        pause_menu.close();
                        select_taps.reset();
                        mode = ScreenMode::Overworld;
                        let wid = if loaded.worlds.contains_key(&overworld_state.world_id) {
                            overworld_state.world_id.clone()
                        } else {
                            loaded.default_world_id()
                        };
                        if let Some(w) = loaded.world(&wid) {
                            overworld_state.queue_new_reveals(&w, &mut progress);
                            let _ = music.set_track(w.music.as_deref(), false).await;
                        }
                    }
                    PendingTransition::WarpWorld {
                        target_world,
                        target_node,
                    } => {
                        if let Some(w) = loaded.world(&target_world) {
                            progress.current_world = target_world.clone();
                            progress.current_node = target_node.clone();
                            overworld_state = OverworldState::new(&w, &target_node);
                            overworld_state.queue_new_reveals(&w, &mut progress);
                            overworld_fx.show_world_banner();
                            overworld_fx.show_notice(w.name.clone(), 95);
                            let _ = music.set_track(w.music.as_deref(), false).await;
                        }
                    }
                }
            }

            match &mode {
                ScreenMode::Overworld => {
                    if let Some(w) = loaded.world(&overworld_state.world_id) {
                        let dir = if fade.is_active() {
                            None
                        } else {
                            read_map_dir(pad.buttons)
                        };
                        let confirm = if fade.is_active() {
                            false
                        } else {
                            std::mem::take(&mut pending_map_confirm)
                        };
                        let events = overworld_state.step(&w, &mut progress, dir, confirm);
                        for ev in events {
                            match ev {
                                OverworldEvent::StartedWalk => {
                                    play_sfx(map_step_sfx.as_ref(), music.muted, MAP_SFX_VOLUME);
                                }
                                OverworldEvent::ArrivedNode(_) => {}
                                OverworldEvent::GateLocked { required, have, .. } => {
                                    play_sfx(map_locked_sfx.as_ref(), music.muted, MAP_SFX_VOLUME);
                                    overworld_fx.show_notice(
                                        format!("Need {required} Moon Coins ({have}/{required})"),
                                        120,
                                    );
                                }
                                OverworldEvent::RevealStarted(_) => {
                                    play_sfx(
                                        map_reveal_sfx.as_ref(),
                                        music.muted,
                                        MAP_SFX_VOLUME * 1.15,
                                    );
                                }
                                OverworldEvent::RevealFinished(edge_id) => {
                                    if let Some(edge) = w.edges.iter().find(|e| e.id == edge_id) {
                                        let dest = if edge.from == overworld_state.current_node {
                                            &edge.to
                                        } else {
                                            &edge.from
                                        };
                                        if let Some(n) = w.node(dest) {
                                            let (px, py) = n.center_px();
                                            let lunar = matches!(
                                                edge.unlock,
                                                superluna_core::UnlockCondition::MoonCoins(_)
                                            );
                                            overworld_fx.spawn_burst(px as f32, py as f32, lunar);
                                        }
                                    }
                                }
                                OverworldEvent::EnterLevel(level_id) => {
                                    play_sfx(
                                        map_enter_sfx.as_ref(),
                                        music.muted,
                                        MAP_SFX_VOLUME * 1.15,
                                    );
                                    fade.start(PendingTransition::EnterLevel(level_id));
                                }
                                OverworldEvent::Warp {
                                    target_world,
                                    target_node,
                                } => {
                                    play_sfx(
                                        map_warp_sfx.as_ref(),
                                        music.muted,
                                        MAP_SFX_VOLUME * 1.2,
                                    );
                                    let (px, py) = (
                                        overworld_state.pos_x as f32 / SUB as f32,
                                        overworld_state.pos_y as f32 / SUB as f32,
                                    );
                                    overworld_fx.spawn_burst(px, py, true);
                                    fade.start(PendingTransition::WarpWorld {
                                        target_world,
                                        target_node,
                                    });
                                }
                            }
                        }
                        overworld_fx.step(&overworld_state);
                    }
                }
                ScreenMode::Level { level_id } => {
                    if !pause_menu.open && !fade.is_active() {
                        let b = read_buttons().with(pad.buttons);
                        if game.state.status == Status::Playing {
                            game.step(b, &loaded.scripts);
                            sprint_fx.step(&game);
                            if let Some(kind) = defeat_fx.step(&game) {
                                let (sound, volume) = match kind {
                                    DefeatSfx::Release => {
                                        (release_sfx.as_ref(), RELEASE_SFX_VOLUME)
                                    }
                                    DefeatSfx::Compact => (compact_sfx.as_ref(), DEFEAT_SFX_VOLUME),
                                    DefeatSfx::Stomp => (stomp_sfx.as_ref(), DEFEAT_SFX_VOLUME),
                                    DefeatSfx::Knock(idx) => (
                                        knock_sfx.get(idx).and_then(|s| s.as_ref()),
                                        DEFEAT_SFX_VOLUME,
                                    ),
                                };
                                play_sfx(sound, music.muted, volume);
                            }
                            recording.push(b);
                        }
                        if let Some(csfx) = coin_fx.step(&game) {
                            let (sound, volume) = match csfx {
                                CoinSfx::Coin => (coin_sfx.as_ref(), COIN_SFX_VOLUME),
                                CoinSfx::MoonCoin => (moon_coin_sfx.as_ref(), MOON_COIN_SFX_VOLUME),
                            };
                            play_sfx(sound, music.muted, volume);
                        }
                        if let Some(psfx) = platform_fx.step(&game) {
                            let sound = match psfx {
                                PlatformSfx::Drop => platform_drop_sfx.as_ref(),
                                PlatformSfx::Shudder => platform_shudder_sfx.as_ref(),
                            };
                            play_sfx(sound, music.muted, PLATFORM_SFX_VOLUME);
                        }
                        if let Some(bsfx) = bouncer_fx.step(&game) {
                            let sound = match bsfx {
                                BouncerSfx::Bounce => bouncer_sfx.as_ref(),
                                BouncerSfx::RevealBounce => bouncer_reveal_sfx.as_ref(),
                            };
                            play_sfx(sound, music.muted, BOUNCER_SFX_VOLUME);
                        }
                        if let Some(msfx) = moonwing_fx.step(&game) {
                            let sound = match msfx {
                                MoonwingSfx::Pickup => moonwing_pickup_sfx.as_ref(),
                                MoonwingSfx::GlideStart => moonwing_glide_sfx.as_ref(),
                                MoonwingSfx::BrakeStart => moonwing_brake_sfx.as_ref(),
                                MoonwingSfx::PowerLoss => moonwing_loss_sfx.as_ref(),
                            };
                            play_sfx(sound, music.muted, MOONWING_SFX_VOLUME);
                        }
                        if let Some(bsfx) = bow_fx.step(&game) {
                            let (sound, vol) = match bsfx {
                                BowSfx::Pickup => (bow_pickup_sfx.as_ref(), BOW_SFX_VOLUME),
                                BowSfx::Shoot => (bow_shoot_sfx.as_ref(), BOW_SFX_VOLUME),
                                BowSfx::Hit => (bow_hit_sfx.as_ref(), BOW_SFX_VOLUME * 0.85),
                                BowSfx::Ready => (bow_ready_sfx.as_ref(), BOW_SFX_VOLUME * 0.45),
                                BowSfx::PowerLoss => (moonwing_loss_sfx.as_ref(), BOW_SFX_VOLUME),
                            };
                            play_sfx(sound, music.muted, vol);
                        }
                        if let Some(death_sfx) = player_death_fx.step(&game) {
                            let sound = match death_sfx {
                                PlayerDeathSfx::Hit => player_hit_sfx.as_ref(),
                                PlayerDeathSfx::Pit => pit_fall_sfx.as_ref(),
                            };
                            play_sfx(sound, music.muted, PLAYER_DEATH_SFX_VOLUME);
                        }
                        if player_death_fx.is_done() {
                            fade.start(PendingTransition::EnterLevel(level_id.clone()));
                        }
                        if level_clear_fx.step(&game) {
                            music.stop();
                            let is_secret = game.state.won_exit.as_deref() == Some(EXIT_SECRET);
                            if is_secret {
                                play_sfx(
                                    secret_shrine_sfx.as_ref(),
                                    music.muted,
                                    SECRET_SHRINE_SFX_VOLUME,
                                );
                            } else {
                                play_sfx(goal_bell_sfx.as_ref(), music.muted, GOAL_BELL_SFX_VOLUME);
                            }
                            if !level_clear_recorded {
                                let exit = game.state.won_exit.as_deref().unwrap_or(EXIT_NORMAL);
                                let slots = game.collected_moon_coin_slots();
                                progress.record_level_clear(level_id, exit, &slots);
                                level_clear_recorded = true;
                            }
                        }
                        if level_clear_fx.is_done() {
                            fade.start(PendingTransition::ReturnToMap);
                        }
                    } else if !pause_menu.open
                        && fade.is_fading_out()
                        && game.state.status == Status::Dead
                    {
                        let _ = player_death_fx.step(&game);
                    }
                }
            }
            acc -= dt;
        }

        set_camera(&cam);
        let has_pad = gamepad.has_connected();
        match &mode {
            ScreenMode::Overworld => {
                if let Some(w) = loaded.world(&overworld_state.world_id) {
                    draw_overworld(
                        &w,
                        world_caches.get(&overworld_state.world_id),
                        &overworld_state,
                        &progress,
                        &loaded.levels,
                        &art,
                        &overworld_fx,
                        has_pad,
                    );
                }
            }
            ScreenMode::Level { .. } => {
                draw_world(
                    &game,
                    &art,
                    &sprint_fx,
                    &defeat_fx,
                    &coin_fx,
                    &bouncer_fx,
                    &moonwing_fx,
                    &bow_fx,
                    &player_death_fx,
                    &level_clear_fx,
                );
                let secs = game.state.frame as f32 / superluna_core::FPS as f32;
                draw_hud_text(&format!("{secs:5.1}s"), 4.0, 12.0, 16.0);
                draw_coin_hud(&game, &art);
                match game.state.status {
                    Status::Won => {
                        let alpha = level_clear_fx.banner_alpha();
                        if alpha > 0.01 {
                            let is_secret = game.state.won_exit.as_deref() == Some(EXIT_SECRET);
                            let border = if is_secret {
                                Color::new(0.80, 0.72, 1.0, 0.90 * alpha)
                            } else {
                                Color::new(1.0, 0.90, 0.48, 0.85 * alpha)
                            };
                            let box_x = 14.0;
                            let box_y = 74.0;
                            let box_w = SCREEN_W as f32 - 28.0;
                            let box_h = 34.0;
                            draw_rectangle(
                                box_x,
                                box_y,
                                box_w,
                                box_h,
                                Color::new(0.11, 0.15, 0.22, 0.78 * alpha),
                            );
                            draw_rectangle_lines(box_x, box_y, box_w, box_h, 1.0, border);
                            let title = if is_secret {
                                format!("SECRET EXIT!  {secs:.1}s")
                            } else {
                                format!("STAGE CLEAR!  {secs:.1}s")
                            };
                            let dims = measure_text(&title, None, 18, 1.0);
                            let tx = (box_x + (box_w - dims.width) * 0.5).floor();
                            let ty = (box_y + (box_h - dims.height) * 0.5 + dims.offset_y).floor();
                            let light = Color::new(HUD_LIGHT.r, HUD_LIGHT.g, HUD_LIGHT.b, alpha);
                            let shadow =
                                Color::new(HUD_SHADOW.r, HUD_SHADOW.g, HUD_SHADOW.b, alpha);
                            draw_text(&title, tx + 1.0, ty + 1.0, 18.0, shadow);
                            draw_text(&title, tx, ty, 18.0, light);
                        }
                    }
                    Status::Dead | Status::Playing => {}
                }
                if pause_menu.open {
                    draw_pause_menu(&pause_menu, &game.level.name);
                }
                if let Some(err) = game.state.script_errors.last() {
                    draw_text(err, 4.0, 26.0, 12.0, RED);
                }
            }
        }

        if now < message_until {
            draw_hud_text(&message, 4.0, SCREEN_H as f32 - 6.0, 14.0);
        }

        let fade_a = fade.alpha();
        if fade_a > 0.01 {
            draw_rectangle(
                0.0,
                0.0,
                SCREEN_W as f32,
                SCREEN_H as f32,
                Color::new(0.05, 0.06, 0.11, fade_a),
            );
        }

        // Scale the low-resolution image up by the largest whole number that fits.
        set_default_camera();
        clear_background(BLACK);
        let k = ((screen_width() / SCREEN_W as f32).min(screen_height() / SCREEN_H as f32))
            .floor()
            .max(1.0);
        let (w, h) = (SCREEN_W as f32 * k, SCREEN_H as f32 * k);
        draw_texture_ex(
            &target.texture,
            ((screen_width() - w) / 2.0).floor(),
            ((screen_height() - h) / 2.0).floor(),
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(w, h)),
                ..Default::default()
            },
        );
        next_frame().await;
    }
}

/// Save this attempt's inputs. Turn them into a checked replay with
/// `superluna-cli record <level> "$(cat <level>.local.inputs)" --out FILE`.
#[cfg(not(target_arch = "wasm32"))]
fn save_replay(level_id: &str, inputs: &[Buttons]) -> String {
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < inputs.len() {
        let b = inputs[i];
        let n = inputs[i..].iter().take_while(|x| **x == b).count();
        tokens.push(format!("{n}*{b}"));
        i += n;
    }
    let path = format!("{level_id}.local.inputs");
    let body = format!("{}\n", tokens.join(" "));
    match std::fs::write(&path, body) {
        Ok(()) => format!("saved inputs to {path}"),
        Err(e) => format!("could not save: {e}"),
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn decodes_embedded_level_music_to_wav() {
        let mp3 = embedded_music("02-whimsical-hillside.mp3").expect("embedded track exists");
        let wav = decode_mp3_to_wav(mp3).expect("decodes to wav");
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        let channels = u16::from_le_bytes([wav[22], wav[23]]);
        let sample_rate = u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]);
        assert_eq!(channels, 2);
        assert_eq!(sample_rate, 44_100);
        assert!(wav.len() > 1_000_000);
    }

    #[test]
    fn embedded_levels_and_worlds_reference_valid_music_tracks() {
        let loaded = load_embedded();
        assert_eq!(
            loaded.levels["meadow-1"].music.as_deref(),
            Some("04-meadow-trail.ogg")
        );
        assert_eq!(
            loaded.levels["meadow-2"].music.as_deref(),
            Some("04-meadow-trail.ogg")
        );

        let ogg = embedded_music("04-meadow-trail.ogg").expect("embedded ogg track exists");
        let prepared_ogg =
            prepare_audio_bytes("04-meadow-trail.ogg", ogg.to_vec()).expect("prepares ogg");
        assert_eq!(&prepared_ogg[0..4], b"OggS");

        for (id, level) in &loaded.levels {
            if let Some(track) = level.music.as_deref() {
                let bytes = embedded_music(track)
                    .unwrap_or_else(|| panic!("level {id} references missing track {track}"));
                prepare_audio_bytes(track, bytes.to_vec())
                    .unwrap_or_else(|e| panic!("level {id} track {track} failed to prepare: {e}"));
            }
        }
        for (id, world) in &loaded.worlds {
            if let Some(track) = world.music.as_deref() {
                let bytes = embedded_music(track)
                    .unwrap_or_else(|| panic!("world {id} references missing track {track}"));
                prepare_audio_bytes(track, bytes.to_vec())
                    .unwrap_or_else(|e| panic!("world {id} track {track} failed to prepare: {e}"));
            }
        }
    }

    #[test]
    fn sprint_fx_spawns_trail_at_top_sprint() {
        let loaded = load_embedded();
        let flat_ron = format!(
            "(id: \"flat\", name: \"Flat\", rows: [\"{}\", \"..P{}\", \"{}\"])",
            ".".repeat(80),
            ".".repeat(77),
            "#".repeat(80),
        );
        let level = Arc::new(Level::parse(&flat_ron, "{}").unwrap());
        let mut game = Game::new(level, loaded.feel.clone(), 0, &loaded.scripts);
        let mut fx = SprintFx::new();
        let rx = Buttons::RIGHT.with(Buttons::RUN);
        for _ in 0..130 {
            game.step(rx, &loaded.scripts);
            fx.step(&game);
        }
        assert!(fx.active);
        assert!(!fx.ghosts.is_empty(), "should spawn afterimage ghosts");
        assert!(!fx.particles.is_empty(), "should spawn sprint particles");
    }

    #[test]
    fn synthesizes_valid_defeat_sfx_wavs() {
        let check_wav = |name: &str, wav: Vec<u8>| {
            assert_eq!(&wav[0..4], b"RIFF", "{name} RIFF header");
            assert_eq!(&wav[8..12], b"WAVE", "{name} WAVE header");
            let channels = u16::from_le_bytes([wav[22], wav[23]]);
            let sample_rate = u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]);
            assert_eq!(channels, 1, "{name} mono");
            assert_eq!(sample_rate, 44_100, "{name} 44.1 kHz");
            let peak = wav[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| i16::from_le_bytes(*c).unsigned_abs())
                .max()
                .unwrap_or(0);
            assert!(peak > 5_000, "{name} should be audible (peak={peak})");
        };
        check_wav("release", synthesize_release_sfx_wav());
        check_wav("compact", synthesize_compact_sfx_wav());
        check_wav("stomp", synthesize_stomp_sfx_wav());
        check_wav("player_hit", synthesize_player_hit_sfx_wav());
        check_wav("pit_fall", synthesize_pit_fall_sfx_wav());
        check_wav("goal_bell", synthesize_goal_bell_sfx_wav());
        check_wav("coin", synthesize_coin_sfx_wav());
        check_wav("moon_coin", synthesize_moon_coin_sfx_wav());
        for combo in 0..KNOCK_COMBO_FREQS.len() {
            check_wav(&format!("knock[{combo}]"), synthesize_knock_sfx_wav(combo));
        }
    }

    #[test]
    fn defeat_fx_handles_shell_combo_mutual_stomp_and_pit() {
        let loaded = load_embedded();
        let make_game = |rows: &[&str]| {
            let ron = format!(
                "(id: \"t\", name: \"T\", legend: {{ 'r': \"roller\", 'w': \"walker\", 'h': \"hopper\" }}, rows: [{}])",
                rows.iter()
                    .map(|r| format!("{r:?}"))
                    .collect::<Vec<_>>()
                    .join(",")
            );
            let level = Arc::new(Level::parse(&ron, embedded::ENTITIES).unwrap());
            Game::new(level, loaded.feel.clone(), 0, &loaded.scripts)
        };

        // 1. Rolling shell plowing through walker + hopper triggers ascending combo knocks & tumbles.
        {
            let mut game = make_game(&[
                "................................",
                ".P..............................",
                "................................",
                "....r........w........h.........",
                "################################",
            ]);
            game.state.entities[0].vars.insert("state".into(), 2);
            game.state.entities[0].vars.insert("dir".into(), 1);
            game.state.entities[0].vars.insert("roll_speed".into(), 736);
            game.state.entities[0].vx = 736;

            let mut fx = DefeatFx::new();
            fx.sync(&game);
            let mut sfx_log = Vec::new();
            let mut max_tumbles = 0;
            for _ in 0..120 {
                game.step(Buttons::NONE, &loaded.scripts);
                if let Some(s) = fx.step(&game) {
                    sfx_log.push(s);
                }
                max_tumbles = max_tumbles.max(fx.tumbles.len());
            }
            assert_eq!(sfx_log, vec![DefeatSfx::Knock(0), DefeatSfx::Knock(1)]);
            assert!(max_tumbles >= 1, "should spawn upside-down tumble corpses");
        }

        // 2. Mutual collision between two rolling shells spawns two opposing tumbles.
        {
            let mut game = make_game(&[
                "................................",
                ".P..............................",
                "................................",
                ".....r............r.............",
                "################################",
            ]);
            game.state.entities[0].vars.insert("state".into(), 2);
            game.state.entities[0].vars.insert("dir".into(), 1);
            game.state.entities[0].vars.insert("roll_speed".into(), 736);
            game.state.entities[0].vx = 736;
            game.state.entities[1].vars.insert("state".into(), 2);
            game.state.entities[1].vars.insert("dir".into(), -1);
            game.state.entities[1].vars.insert("roll_speed".into(), 736);
            game.state.entities[1].vx = -736;

            let mut fx = DefeatFx::new();
            fx.sync(&game);
            let mut hit_tumbles = Vec::new();
            for _ in 0..60 {
                game.step(Buttons::NONE, &loaded.scripts);
                if fx.step(&game).is_some() {
                    hit_tumbles = fx.tumbles.clone();
                    break;
                }
            }
            assert_eq!(hit_tumbles.len(), 2, "both shells should tumble off-screen");
            assert!(
                hit_tumbles[0].vx * hit_tumbles[1].vx < 0.0,
                "colliding shells should tumble in opposite horizontal directions"
            );
        }

        // 3. Stomping a walker spawns a squish corpse and stomp pop SFX.
        {
            let mut game = make_game(&[
                "................",
                "......P.........",
                "................",
                "......w.........",
                "################",
            ]);
            let mut fx = DefeatFx::new();
            fx.sync(&game);
            let mut got_stomp = false;
            for _ in 0..60 {
                game.step(Buttons::NONE, &loaded.scripts);
                if fx.step(&game) == Some(DefeatSfx::Stomp) {
                    got_stomp = true;
                    assert_eq!(fx.squishes.len(), 1);
                    break;
                }
            }
            assert!(got_stomp, "stomping a walker should trigger stomp FX");
        }

        // 4. Falling into a pit triggers no defeat FX or SFX.
        {
            let mut game = make_game(&[
                "................",
                ".P..............",
                "........w.......",
                "###.............",
            ]);
            let mut fx = DefeatFx::new();
            fx.sync(&game);
            for _ in 0..40 {
                game.step(Buttons::NONE, &loaded.scripts);
                assert_eq!(fx.step(&game), None, "pit fall should not emit defeat SFX");
            }
            assert!(fx.tumbles.is_empty());
            assert!(fx.squishes.is_empty());
        }

        // 5. Stomping a walking roller compacts it with pulse, burst, and Compact SFX.
        {
            let mut game = make_game(&[
                "................",
                "......P.........",
                "................",
                "......r.........",
                "################",
            ]);
            let roller_id = game.state.entities[0].id;
            let mut fx = DefeatFx::new();
            fx.sync(&game);
            let mut compacted = false;
            for _ in 0..60 {
                game.step(Buttons::JUMP, &loaded.scripts);
                if fx.step(&game) == Some(DefeatSfx::Compact) {
                    compacted = true;
                    assert_eq!(fx.compact_pulse(roller_id), 6);
                    assert!(!fx.flashes.is_empty());
                    assert!(!fx.particles.is_empty());
                    break;
                }
            }
            assert!(compacted, "stomping a roller should trigger compact FX");

            // Pick up the compacted roller and release it: should trigger Release SFX.
            let left = Buttons::LEFT;
            let rx = Buttons::RIGHT.with(Buttons::RUN);
            for _ in 0..30 {
                game.step(left, &loaded.scripts);
                fx.step(&game);
            }
            for _ in 0..25 {
                game.step(Buttons::NONE, &loaded.scripts);
                fx.step(&game);
            }
            for _ in 0..80 {
                game.step(rx, &loaded.scripts);
                fx.step(&game);
                if game.state.player.carrying.is_some() {
                    break;
                }
            }
            assert!(game.state.player.carrying.is_some());
            game.step(Buttons::NONE, &loaded.scripts);
            assert_eq!(
                fx.step(&game),
                Some(DefeatSfx::Release),
                "releasing a carried roller should trigger Release SFX"
            );
        }
    }

    #[test]
    fn player_death_fx_distinguishes_enemy_hit_and_pit_fall() {
        let loaded = load_embedded();
        let make_game = |rows: &[&str]| {
            let ron = format!(
                "(id: \"t\", name: \"T\", legend: {{ 'w': \"walker\" }}, rows: [{}])",
                rows.iter()
                    .map(|r| format!("{r:?}"))
                    .collect::<Vec<_>>()
                    .join(",")
            );
            let level = Arc::new(Level::parse(&ron, embedded::ENTITIES).unwrap());
            Game::new(level, loaded.feel.clone(), 0, &loaded.scripts)
        };

        // 1. Enemy hit triggers Hit SFX, starburst/sparks, freeze recoil, then upward hop & fall.
        {
            let mut game = make_game(&["................", "..P...w.........", "################"]);
            let mut fx = PlayerDeathFx::new(&game);
            let mut got_hit = false;
            for _ in 0..90 {
                game.step(Buttons::RIGHT, &loaded.scripts);
                if fx.step(&game) == Some(PlayerDeathSfx::Hit) {
                    got_hit = true;
                    break;
                }
            }
            assert!(got_hit, "walking into a walker should trigger Hit death FX");
            assert!(fx.hides_player());
            assert!(!fx.flashes.is_empty());
            assert!(!fx.particles.is_empty());
            let start_y = fx.hit_tumble.unwrap().y;
            // After the 10-frame hit-stop freeze, the fox should hop upward before falling.
            for _ in 0..16 {
                assert_eq!(fx.step(&game), None);
            }
            assert!(
                fx.hit_tumble.unwrap().y < start_y,
                "hit tumble should hop upward after recoil freeze"
            );
            assert!(
                !fx.is_done(),
                "enemy-hit death FX should still be playing right after the recoil hop"
            );
            for _ in 0..(PlayerDeathFx::HIT_RESTART_DELAY_TICKS - 16) {
                assert_eq!(fx.step(&game), None);
            }
            assert!(
                fx.is_done(),
                "enemy-hit death FX should finish automatically to trigger level restart"
            );
        }

        // 2. Falling into a pit triggers Pit SFX and bottom-edge plume without a hit tumble.
        {
            let mut game = make_game(&[
                "................",
                ".P..............",
                "###.............",
                "................",
            ]);
            let mut fx = PlayerDeathFx::new(&game);
            let mut got_pit = false;
            for _ in 0..90 {
                game.step(Buttons::RIGHT, &loaded.scripts);
                if fx.step(&game) == Some(PlayerDeathSfx::Pit) {
                    got_pit = true;
                    break;
                }
            }
            assert!(got_pit, "falling into a pit should trigger Pit death FX");
            assert!(!fx.hides_player(), "pit fall should not spawn a hit tumble");
            assert!(!fx.flashes.is_empty());
            assert!(!fx.particles.is_empty());
            assert!(!fx.is_done());
            for _ in 0..(PlayerDeathFx::PIT_RESTART_DELAY_TICKS - 1) {
                assert_eq!(fx.step(&game), None);
            }
            assert!(
                !fx.is_done(),
                "pit death FX should finish right after the plume and SFX settle"
            );
            assert_eq!(fx.step(&game), None);
            assert!(
                fx.is_done(),
                "pit death FX should finish automatically to trigger level restart"
            );
        }
    }

    #[test]
    fn gamepad_mapping_handles_dpad_stick_deadzone_and_face_buttons() {
        // Small stick drift inside deadzone produces no input.
        let drift = PadAxes {
            stick_x: 0.20,
            stick_y: -0.25,
            ..Default::default()
        };
        assert_eq!(map_gamepad_buttons(&drift), Buttons::NONE);

        // Classic SNES-style run (West) + jump (South) + stick right/up.
        let run_jump = PadAxes {
            stick_x: 0.85,
            stick_y: 0.70,
            south: true,
            west: true,
            ..Default::default()
        };
        let b = map_gamepad_buttons(&run_jump);
        assert!(b.has(Buttons::RIGHT));
        assert!(b.has(Buttons::UP));
        assert!(b.has(Buttons::JUMP));
        assert!(b.has(Buttons::RUN));
        assert!(!b.has(Buttons::LEFT));
        assert!(!b.has(Buttons::DOWN));

        // D-pad left/down + East jump + shoulder run.
        let alt = PadAxes {
            dpad_left: true,
            stick_y: -0.90,
            east: true,
            shoulder_run: true,
            ..Default::default()
        };
        let b2 = map_gamepad_buttons(&alt);
        assert!(b2.has(Buttons::LEFT));
        assert!(b2.has(Buttons::DOWN));
        assert!(b2.has(Buttons::JUMP));
        assert!(b2.has(Buttons::RUN));
    }

    #[test]
    fn carrying_uses_grab_fox_frames_including_jumping() {
        let loaded = load_embedded();
        let ron = "(id: \"t\", name: \"T\", legend: { 's': \"stone\" }, rows: [\"................\", \"....P.s.........\", \"################\"])";
        let level = Arc::new(Level::parse(ron, embedded::ENTITIES).unwrap());
        let mut game = Game::new(level, loaded.feel.clone(), 0, &loaded.scripts);

        // Settle onto ground, then jump without carrying -> raised-arm frame 5.
        game.step(Buttons::NONE, &loaded.scripts);
        game.step(Buttons::JUMP, &loaded.scripts);
        assert_eq!(player_fox_frame(&game), 5);

        // Reset, pick up stone block, and check carrying idle & jumping frames.
        let mut game = Game::new(game.level.clone(), loaded.feel.clone(), 0, &loaded.scripts);
        let rx = Buttons::RIGHT.with(Buttons::RUN);
        for _ in 0..60 {
            game.step(rx, &loaded.scripts);
            if game.state.player.carrying.is_some() {
                break;
            }
        }
        assert!(game.state.player.carrying.is_some());
        for _ in 0..35 {
            game.step(Buttons::RUN, &loaded.scripts);
        }
        assert_eq!(
            player_fox_frame(&game),
            10,
            "carrying idle should use frame 10"
        );
        game.step(Buttons::RUN.with(Buttons::JUMP), &loaded.scripts);
        assert_eq!(
            player_fox_frame(&game),
            14,
            "carrying jump-up should use grabbing frame 14 instead of raised-hand frame 5"
        );
    }

    #[test]
    fn level_clear_fx_triggers_bell_and_outro_animation() {
        let loaded = load_embedded();
        let ron = "(id: \"t\", name: \"T\", rows: [\"......G.....\", \"..P...G.....\", \"############\"])";
        let level = Arc::new(Level::parse(ron, embedded::ENTITIES).unwrap());
        let mut game = Game::new(level, loaded.feel.clone(), 0, &loaded.scripts);
        let mut clear_fx = LevelClearFx::new(&game);

        let mut triggered = false;
        for _ in 0..80 {
            game.step(Buttons::RIGHT, &loaded.scripts);
            if clear_fx.step(&game) {
                triggered = true;
                break;
            }
        }
        assert!(
            triggered,
            "touching goal should trigger level-clear bell outro"
        );
        assert!(clear_fx.hides_player());
        assert!(!clear_fx.rings.is_empty());
        assert!(!clear_fx.particles.is_empty());
        assert_eq!(clear_fx.banner_alpha(), 0.0);

        let start_x = clear_fx.fox_x;
        for _ in 0..75 {
            assert!(!clear_fx.step(&game));
        }
        assert!(
            clear_fx.fox_x > start_x + 20.0,
            "outro should animate the fox trotting past the goal"
        );
        assert!(
            clear_fx.banner_alpha() > 0.9,
            "stage clear banner should fade in smoothly after the celebration beat"
        );
        assert!(
            !clear_fx.is_done(),
            "outro should still be playing while the banner and fanfare finish"
        );
        for _ in 0..(LevelClearFx::OUTRO_DURATION_TICKS - 75) {
            assert!(!clear_fx.step(&game));
        }
        assert!(
            clear_fx.is_done(),
            "outro should finish automatically and trigger return to the overworld map"
        );
    }

    #[test]
    fn coin_fx_triggers_sparkles_rings_and_distinct_sfx() {
        let loaded = load_embedded();
        let ron = "(id: \"t\", name: \"T\", rows: [\"............\", \"..P.o..O....\", \"############\"])";
        let level = Arc::new(Level::parse(ron, embedded::ENTITIES).unwrap());
        let mut game = Game::new(level, loaded.feel.clone(), 0, &loaded.scripts);
        let mut fx = CoinFx::new(&game);

        let mut events = Vec::new();
        let mut saw_ring = false;
        for _ in 0..100 {
            game.step(Buttons::RIGHT, &loaded.scripts);
            if let Some(sfx) = fx.step(&game) {
                events.push(sfx);
            }
            if !fx.rings.is_empty() {
                saw_ring = true;
            }
        }
        assert_eq!(events, vec![CoinSfx::Coin, CoinSfx::MoonCoin]);
        assert!(
            saw_ring,
            "big Moon Coin should spawn an expanding chime ring"
        );
        assert_eq!(game.state.coins, 1);
        assert_eq!(game.state.moon_coins, 1);
    }

    #[test]
    fn slope_slide_uses_slide_pose_spawns_dust_and_combo_knocks_enemies() {
        let loaded = load_embedded();
        let rows = [
            "........................",
            "........................",
            "........................",
            "..P.....................",
            "####....................",
            "####....................",
            "####....................",
            "####.......w...r........",
            "########################",
        ];
        let ron = format!(
            "(id: \"slide-fx\", name: \"Slide FX\", legend: {{ 'w': \"walker\", 'r': \"roller\" }}, slopes: [(x: 4, y: 7, rise: 4, dir: -1, grade: Steep)], rows: [{}])",
            rows.iter()
                .map(|r| format!("{r:?}"))
                .collect::<Vec<_>>()
                .join(",")
        );
        let level = Arc::new(Level::parse(&ron, embedded::ENTITIES).unwrap());
        let mut game = Game::new(level, loaded.feel.clone(), 0, &loaded.scripts);
        let mut sprint_fx = SprintFx::new();
        let mut defeat_fx = DefeatFx::new();
        defeat_fx.sync(&game);

        let mut saw_slide_frame = false;
        let mut saw_dust = false;
        let mut sfx_log = Vec::new();
        let mut slid = false;
        for _ in 0..100 {
            let inp = if game.state.player.ground_slope.is_some() || slid {
                slid = true;
                Buttons::DOWN
            } else {
                Buttons::RIGHT
            };
            game.step(inp, &loaded.scripts);
            sprint_fx.step(&game);
            if let Some(sfx) = defeat_fx.step(&game) {
                sfx_log.push(sfx);
            }
            if game.state.player.sliding {
                assert_eq!(player_fox_frame(&game), 17);
                saw_slide_frame = true;
            }
            if !sprint_fx.particles.is_empty() {
                saw_dust = true;
            }
        }
        assert!(saw_slide_frame, "butt-slide should use fox frame 17");
        assert!(saw_dust, "butt-slide should kick up dust puffs");
        assert_eq!(
            sfx_log,
            vec![DefeatSfx::Knock(0), DefeatSfx::Knock(1)],
            "butt-sliding through two enemies should trigger ascending knock combo chimes"
        );
    }

    #[test]
    fn embedded_worlds_levels_pause_menu_and_map_sfx_are_valid() {
        let loaded = load_embedded();
        assert_eq!(loaded.worlds.len(), 2);
        assert_eq!(loaded.levels.len(), 6);
        assert!(loaded.world("sunlit-meadow").is_some());
        assert!(loaded.world("moonlit-ridge").is_some());
        assert!(loaded.levels.contains_key("starlight-range"));

        let mut menu = PauseMenu::new();
        assert!(!menu.open);
        menu.open_menu();
        assert_eq!(menu.current_choice(), PauseChoice::Resume);
        menu.move_cursor(1);
        assert_eq!(menu.current_choice(), PauseChoice::Restart);
        menu.move_cursor(1);
        assert_eq!(menu.current_choice(), PauseChoice::WorldMap);
        menu.move_cursor(1);
        assert_eq!(menu.current_choice(), PauseChoice::Resume);
        menu.move_cursor(-1);
        assert_eq!(menu.current_choice(), PauseChoice::WorldMap);

        for wav in [
            synthesize_map_step_sfx_wav(),
            synthesize_map_enter_sfx_wav(),
            synthesize_map_reveal_sfx_wav(),
            synthesize_map_locked_sfx_wav(),
            synthesize_map_warp_sfx_wav(),
            synthesize_secret_shrine_sfx_wav(),
            synthesize_platform_drop_sfx_wav(),
            synthesize_platform_shudder_sfx_wav(),
            synthesize_bouncer_sfx_wav(false),
            synthesize_bouncer_sfx_wav(true),
            synthesize_moonwing_pickup_sfx_wav(),
            synthesize_moonwing_glide_sfx_wav(),
            synthesize_moonwing_brake_sfx_wav(),
            synthesize_moonwing_loss_sfx_wav(),
            synthesize_bow_pickup_sfx_wav(),
            synthesize_bow_shoot_sfx_wav(),
            synthesize_bow_hit_sfx_wav(),
            synthesize_bow_ready_sfx_wav(),
        ] {
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
            assert!(wav.len() > 200);
        }
    }

    #[test]
    fn bouncer_fx_triggers_reveal_and_bounce_sfx_and_particles() {
        let loaded = load_embedded();
        let ron = "(id: \"t\", name: \"T\", entities: [(kind: \"hidden_bouncer\", x: Some(2), y: Some(2))], rows: [\"............\", \"............\", \"............\", \"............\", \"..P........G\", \"############\"])";
        let level = Arc::new(Level::parse(ron, embedded::ENTITIES).unwrap());
        let mut game = Game::new(level, loaded.feel.clone(), 0, &loaded.scripts);
        let mut fx = BouncerFx::new(&game);

        // Settle, then jump up into the hidden bouncer to reveal & bounce off it.
        game.step(Buttons::NONE, &loaded.scripts);
        fx.step(&game);
        let mut events = Vec::new();
        let mut saw_particles = false;
        for _ in 0..35 {
            game.step(Buttons::JUMP, &loaded.scripts);
            if let Some(sfx) = fx.step(&game) {
                events.push(sfx);
            }
            if !fx.rings.is_empty() && !fx.sparks.is_empty() {
                saw_particles = true;
            }
        }
        assert!(
            events.contains(&BouncerSfx::RevealBounce),
            "first contact with hidden_bouncer should emit RevealBounce SFX (saw {events:?})"
        );
        assert!(
            saw_particles,
            "bouncer reveal should spawn burst ring and sparkle particles"
        );
    }

    #[test]
    fn platform_fx_triggers_distinct_sfx() {
        let loaded = load_embedded();
        let ron = "(id: \"t\", name: \"T\", entities: [(kind: \"shudder_platform\", x: Some(2), y: Some(3))], rows: [\"............\", \"..P.........\", \"............\", \"............\", \"...........G\", \"############\"])";
        let level = Arc::new(Level::parse(ron, embedded::ENTITIES).unwrap());
        let mut game = Game::new(level, loaded.feel.clone(), 0, &loaded.scripts);
        let mut fx = PlatformFx::new(&game);

        let mut saw_shudder = false;
        let mut saw_drop = false;
        for _ in 0..80 {
            game.step(Buttons::NONE, &loaded.scripts);
            if let Some(sfx) = fx.step(&game) {
                match sfx {
                    PlatformSfx::Shudder => saw_shudder = true,
                    PlatformSfx::Drop => saw_drop = true,
                }
            }
        }
        assert!(
            saw_shudder,
            "stepping on shudder_platform should trigger shudder SFX"
        );
        assert!(
            saw_drop,
            "shudder_platform dropping should trigger drop SFX"
        );
    }

    #[test]
    fn moonwing_fx_triggers_pickup_glide_brake_and_loss_sfx() {
        let loaded = load_embedded();
        let ron = "(id: \"t\", name: \"T\", legend: { 'w': \"walker\" }, entities: [(kind: \"moonwing_cloak\", x: Some(4), y: Some(2))], rows: [\"........................................\", \"........................................\", \"..P.....................................\", \"########................................\", \"........................................\", \"........................................\", \"........................................\", \"........................................\", \"........................................\", \"........................................\", \"............................w..........G\", \"########################################\"])";
        let level = Arc::new(Level::parse(ron, embedded::ENTITIES).unwrap());
        let mut game = Game::new(level, loaded.feel.clone(), 0, &loaded.scripts);
        let mut fx = MoonwingFx::new(&game);

        let mut events = Vec::new();
        let mut saw_particles = false;
        // Walk right to grab Moonwing Cloak and step off the cliff.
        for _ in 0..75 {
            game.step(Buttons::RIGHT, &loaded.scripts);
            if let Some(sfx) = fx.step(&game) {
                events.push(sfx);
            }
            if !fx.particles.is_empty() {
                saw_particles = true;
            }
            if !game.state.player.on_ground && game.state.player.powerup == Powerup::Moonwing {
                break;
            }
        }
        // Glide right, then brake left.
        let glide_r = Buttons::RUN.with(Buttons::RIGHT);
        let glide_l = Buttons::RUN.with(Buttons::LEFT);
        for _ in 0..25 {
            game.step(glide_r, &loaded.scripts);
            if let Some(sfx) = fx.step(&game) {
                events.push(sfx);
            }
        }
        for _ in 0..12 {
            game.step(glide_l, &loaded.scripts);
            if let Some(sfx) = fx.step(&game) {
                events.push(sfx);
            }
        }
        assert!(events.contains(&MoonwingSfx::Pickup), "saw {events:?}");
        assert!(events.contains(&MoonwingSfx::GlideStart), "saw {events:?}");
        assert!(events.contains(&MoonwingSfx::BrakeStart), "saw {events:?}");
        assert!(saw_particles);
    }

    #[test]
    fn starlight_bow_fx_triggers_pickup_shoot_hit_and_ready_sfx() {
        let loaded = load_embedded();
        let ron = "(id: \"t\", name: \"T\", legend: { 'w': \"walker\" }, entities: [(kind: \"starlight_bow\", x: Some(4), y: Some(2))], rows: [\"........................................\", \"........................................\", \"..P...........w........................G\", \"########################################\"])";
        let level = Arc::new(Level::parse(ron, embedded::ENTITIES).unwrap());
        let mut game = Game::new(level, loaded.feel.clone(), 0, &loaded.scripts);
        let mut fx = StarlightBowFx::new(&game);

        let mut events = Vec::new();
        let mut saw_particles = false;
        for _ in 0..40 {
            game.step(Buttons::RIGHT, &loaded.scripts);
            if let Some(sfx) = fx.step(&game) {
                events.push(sfx);
            }
            if !fx.particles.is_empty() {
                saw_particles = true;
            }
            if game.state.player.powerup == Powerup::StarlightBow {
                break;
            }
        }
        // Tap Run to fire, then let the arrow hit the walker and let the 1s cooldown finish.
        game.step(Buttons::RUN, &loaded.scripts);
        if let Some(sfx) = fx.step(&game) {
            events.push(sfx);
        }
        for _ in 0..65 {
            game.step(Buttons::NONE, &loaded.scripts);
            if let Some(sfx) = fx.step(&game) {
                events.push(sfx);
            }
            if !fx.particles.is_empty() {
                saw_particles = true;
            }
        }
        assert!(events.contains(&BowSfx::Pickup), "saw {events:?}");
        assert!(events.contains(&BowSfx::Shoot), "saw {events:?}");
        assert!(events.contains(&BowSfx::Hit), "saw {events:?}");
        assert!(events.contains(&BowSfx::Ready), "saw {events:?}");
        assert!(saw_particles);
    }

    #[test]
    fn select_tap_tracker_restarts_once_and_returns_to_map_on_double_tap() {
        let mut tracker = SelectTapTracker::new();

        // First tap restarts immediately and opens the double-tap window.
        assert_eq!(tracker.on_press(), SelectAction::RestartLevel);

        // Second tap within the window returns to the world map and closes the window.
        for _ in 0..10 {
            tracker.tick();
        }
        assert_eq!(tracker.on_press(), SelectAction::ReturnToMap);

        // A subsequent tap starts a fresh cycle.
        assert_eq!(tracker.on_press(), SelectAction::RestartLevel);

        // Letting the window expire resets back to RestartLevel on the next tap.
        for _ in 0..SelectTapTracker::DOUBLE_TAP_WINDOW_TICKS {
            tracker.tick();
        }
        assert_eq!(tracker.on_press(), SelectAction::RestartLevel);

        // Explicit reset clears any armed window.
        tracker.reset();
        assert_eq!(tracker.on_press(), SelectAction::RestartLevel);
    }

    #[test]
    fn fade_force_return_to_map_overrides_restart_and_reverses_fade_in() {
        // 1. Overriding a pending EnterLevel fade switches cleanly to ReturnToMap.
        let mut fade = FadeTransition::new();
        fade.start(PendingTransition::EnterLevel("meadow-1".into()));
        for _ in 0..5 {
            assert!(fade.step().is_none());
        }
        assert!(fade.is_fading_out());
        fade.force_return_to_map();
        assert!(fade.is_returning_to_map());
        let mut fired = None;
        for _ in 0..fade.duration {
            if let Some(t) = fade.step() {
                fired = Some(t);
                break;
            }
        }
        assert!(matches!(fired, Some(PendingTransition::ReturnToMap)));

        // 2. Reversing mid fade-in preserves current darkness instead of flashing to 0.
        for _ in 0..4 {
            assert!(fade.step().is_none());
        }
        let alpha_before = fade.alpha();
        assert!(alpha_before > 0.5);
        fade.force_return_to_map();
        assert!(fade.alpha() >= alpha_before);
        assert!(fade.is_fading_out());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn parse_cli_args_supports_space_and_equals_forms() {
        let opt = parse_cli_args([
            "--level-file".to_string(),
            "/tmp/playtest.ron".to_string(),
            "--unlock-all".to_string(),
        ]);
        assert_eq!(opt.level_file.as_deref(), Some("/tmp/playtest.ron"));
        assert!(opt.unlock_all);

        let opt_eq = parse_cli_args([
            "--level=meadow-1".to_string(),
            "--level-file=/tmp/other.ron".to_string(),
        ]);
        assert_eq!(opt_eq.start_level.as_deref(), Some("meadow-1"));
        assert_eq!(opt_eq.level_file.as_deref(), Some("/tmp/other.ron"));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn level_file_enters_level_even_when_content_dir_is_missing_or_has_broken_wip_level() {
        let base = std::env::temp_dir().join(format!(
            "superluna-frontend-playtest-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let playtest_ron = concat!(
            "(\n",
            "    id: \"custom-playtest\",\n",
            "    name: \"Custom Playtest\",\n",
            "    rows: [\n",
            "        \"................\",\n",
            "        \"................\",\n",
            "        \"..P..........G..\",\n",
            "        \"################\",\n",
            "    ],\n",
            ")\n",
        );
        let playtest_path = base.join("playtest.ron");
        std::fs::write(&playtest_path, playtest_ron).unwrap();

        // 1. Missing content dir: falls back to embedded content but STILL loads --level-file
        //    and starts directly in ScreenMode::Level instead of the world map.
        let cli = CliOptions {
            start_level: None,
            level_file: Some(playtest_path.to_string_lossy().to_string()),
            unlock_all: false,
        };
        let (loaded, extra_id) = load_startup_content(&base.join("nonexistent-content"), &cli);
        assert_eq!(extra_id.as_deref(), Some("custom-playtest"));
        let (mode, level_id) = select_initial_mode(&loaded, extra_id, cli.start_level.clone());
        assert_eq!(level_id, "custom-playtest");
        assert!(
            matches!(mode, ScreenMode::Level { ref level_id } if level_id == "custom-playtest")
        );

        // 2. Content dir with an unrelated broken WIP level file in content/levels/ and a
        //    world referencing a missing level: --level-file still loads and enters the level.
        let content_dir = base.join("content");
        std::fs::create_dir_all(content_dir.join("levels")).unwrap();
        std::fs::create_dir_all(content_dir.join("scripts")).unwrap();
        std::fs::create_dir_all(content_dir.join("worlds")).unwrap();
        std::fs::write(content_dir.join("entities.ron"), embedded::ENTITIES).unwrap();
        std::fs::write(content_dir.join("feel.ron"), embedded::FEEL).unwrap();
        for (id, src) in embedded::SCRIPTS {
            std::fs::write(content_dir.join("scripts").join(format!("{id}.rhai")), src).unwrap();
        }
        std::fs::write(
            content_dir.join("levels/broken-wip.ron"),
            "this is not valid ron",
        )
        .unwrap();
        std::fs::write(
            content_dir.join("worlds/01-sunlit-meadow.ron"),
            embedded::WORLDS[0],
        )
        .unwrap();

        let (loaded2, extra_id2) = load_startup_content(&content_dir, &cli);
        assert_eq!(extra_id2.as_deref(), Some("custom-playtest"));
        let (mode2, level_id2) = select_initial_mode(&loaded2, extra_id2, cli.start_level);
        assert_eq!(level_id2, "custom-playtest");
        assert!(
            matches!(mode2, ScreenMode::Level { ref level_id } if level_id == "custom-playtest")
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
