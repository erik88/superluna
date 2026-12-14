//! Playable frontend (macroquad) for desktop and web with 16-bit storybook pixel art.
//!
//! Keys: arrows or A/D move, Z / Space / K jump, X / Shift / J run, R restart, M mute music,
//! F2 reload content from disk (desktop), F5 save a replay of this attempt (desktop).
//! Desktop gamepads: D-pad / Left Stick move, South/East jump, West/North/Triggers run,
//! Select restarts anytime, Start restarts on clear/retry.

use macroquad::audio::{
    PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound,
};
use macroquad::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use superluna_core::{
    Buttons, Entity, Feel, Game, Level, SCREEN_H, SCREEN_W, SUB, Status, TILE_PX, Tile,
};
use superluna_script_rhai::RhaiBackend;

const SCALE: i32 = 3;
#[cfg(not(target_arch = "wasm32"))]
const LEVEL_ID: &str = "meadow-1";

/// Content compiled into the binary, so the web build needs no file access.
mod embedded {
    pub const FEEL: &str = include_str!("../../../content/feel.ron");
    pub const ENTITIES: &str = include_str!("../../../content/entities.ron");
    pub const LEVEL: &str = include_str!("../../../content/levels/meadow-1.ron");
    pub const SCRIPTS: [(&str, &str); 3] = [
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
    ];
    pub const MUSIC: [(&str, &[u8]); 1] = [(
        "02-whimsical-hillside.mp3",
        include_bytes!("../../../content/music/02-whimsical-hillside.mp3"),
    )];
    pub const TILES_MEADOW: &[u8] = include_bytes!("../../../content/tilesets/meadow.png");
    pub const BG_SKY: &[u8] = include_bytes!("../../../content/tilesets/meadow_sky.png");
    pub const BG_HILLS_FAR: &[u8] =
        include_bytes!("../../../content/tilesets/meadow_hills_far.png");
    pub const BG_HILLS_NEAR: &[u8] =
        include_bytes!("../../../content/tilesets/meadow_hills_near.png");
    pub const SPRITE_FOX: &[u8] = include_bytes!("../../../content/sprites/fox.png");
    pub const SPRITE_WALKER: &[u8] = include_bytes!("../../../content/sprites/walker.png");
    pub const SPRITE_HOPPER: &[u8] = include_bytes!("../../../content/sprites/hopper.png");
    pub const SPRITE_ROLLER: &[u8] = include_bytes!("../../../content/sprites/roller.png");
}

struct Art {
    tiles: Texture2D,
    sky: Texture2D,
    hills_far: Texture2D,
    hills_near: Texture2D,
    fox: Texture2D,
    walker: Texture2D,
    hopper: Texture2D,
    roller: Texture2D,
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
            tiles: load_texture_asset("tilesets/meadow.png", embedded::TILES_MEADOW),
            sky: load_texture_asset("tilesets/meadow_sky.png", embedded::BG_SKY),
            hills_far: load_texture_asset("tilesets/meadow_hills_far.png", embedded::BG_HILLS_FAR),
            hills_near: load_texture_asset(
                "tilesets/meadow_hills_near.png",
                embedded::BG_HILLS_NEAR,
            ),
            fox: load_texture_asset("sprites/fox.png", embedded::SPRITE_FOX),
            walker: load_texture_asset("sprites/walker.png", embedded::SPRITE_WALKER),
            hopper: load_texture_asset("sprites/hopper.png", embedded::SPRITE_HOPPER),
            roller: load_texture_asset("sprites/roller.png", embedded::SPRITE_ROLLER),
        }
    }
}

const MUSIC_VOLUME: f32 = 0.6;
const DEFEAT_SFX_VOLUME: f32 = 0.42;
const RELEASE_SFX_VOLUME: f32 = 0.32;
const PLAYER_DEATH_SFX_VOLUME: f32 = 0.48;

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

fn pcm_to_wav(sample_rate: u32, pcm: &[i16]) -> Vec<u8> {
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
    is_moving_shell: bool,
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

fn is_moving_shell_entity(e: &Entity) -> bool {
    if e.kind != "roller" {
        return false;
    }
    let state = e.vars.get("state").copied().unwrap_or(0);
    state == 2 || (state == 1 && (e.vx != 0 || e.vy != 0 || !e.on_ground))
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
        is_moving_shell: is_moving_shell_entity(e),
    }
}

/// Frontend-only visual & audio feedback when enemies are defeated or compacted into a shell.
struct DefeatFx {
    prev: Vec<EntitySnap>,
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
        self.prev = game
            .state
            .entities
            .iter()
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

        // Snapshot current entities to compare against previous frame.
        let curr: Vec<EntitySnap> = game
            .state
            .entities
            .iter()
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
            for cand in prev.iter().filter(|c| c.id != old.id && c.is_moving_shell) {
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

            if let Some((killer_id, kx, ky, kvx, _)) = killer {
                let knock_dir = if old.is_moving_shell {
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
        }

        // Reset combo counters for shells that stopped moving or left the level.
        self.shell_combos
            .retain(|id, _| curr.iter().any(|c| c.id == *id && c.is_moving_shell));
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
    hit_tumble: Option<PlayerHitTumble>,
    flashes: Vec<ImpactFlash>,
    particles: Vec<DefeatParticle>,
}

impl PlayerDeathFx {
    fn new(game: &Game) -> Self {
        Self {
            prev_status: game.state.status,
            hit_tumble: None,
            flashes: Vec::new(),
            particles: Vec::new(),
        }
    }

    fn reset(&mut self, game: &Game) {
        self.prev_status = game.state.status;
        self.hit_tumble = None;
        self.flashes.clear();
        self.particles.clear();
    }

    fn hides_player(&self) -> bool {
        self.hit_tumble.is_some()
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
            if p.y > game.level.height_px() * SUB {
                self.spawn_pit_fx(px + pw * 0.5, level_h);
                sfx = Some(PlayerDeathSfx::Pit);
            } else {
                self.spawn_hit_fx(px, py, pw, ph, stand_h, p.facing < 0);
                sfx = Some(PlayerDeathSfx::Hit);
            }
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
    let skidding = p.on_ground
        && p.vx.abs() > 128
        && ((p.vx > 0 && s.prev_buttons.has(Buttons::LEFT))
            || (p.vx < 0 && s.prev_buttons.has(Buttons::RIGHT)));
    match s.status {
        Status::Won => 8,
        Status::Dead => 7,
        Status::Playing => {
            if p.crouching {
                9
            } else if !p.on_ground {
                if p.vy < 0 { 5 } else { 6 }
            } else if skidding {
                7
            } else if p.vx.abs() > 16 {
                let step = if is_top_sprint(game) {
                    3
                } else if p.vx.abs() >= game.feel.run_max {
                    4
                } else {
                    7
                };
                const RUN_CYCLE: [usize; 4] = [2, 3, 4, 3];
                RUN_CYCLE[((s.frame / step) as usize) % RUN_CYCLE.len()]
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
    level: Arc<Level>,
    scripts: RhaiBackend,
}

fn build(
    feel: &str,
    entities: &str,
    level: &str,
    scripts: &[(String, String)],
) -> Result<Loaded, String> {
    let mut backend = RhaiBackend::new();
    for (id, src) in scripts {
        backend.load(id, src)?;
    }
    Ok(Loaded {
        feel: Arc::new(Feel::from_ron(feel)?),
        level: Arc::new(Level::parse(level, entities).map_err(|e| e.to_string())?),
        scripts: backend,
    })
}

fn load_embedded() -> Loaded {
    let scripts: Vec<(String, String)> = embedded::SCRIPTS
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    build(
        embedded::FEEL,
        embedded::ENTITIES,
        embedded::LEVEL,
        &scripts,
    )
    .expect("embedded content is valid")
}

/// Desktop: read the live content directory so edits show up on F2.
#[cfg(not(target_arch = "wasm32"))]
fn load_from_disk() -> Result<Loaded, String> {
    let dir = std::path::Path::new("content");
    let read = |p: std::path::PathBuf| {
        std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    let mut scripts = Vec::new();
    let mut entries: Vec<_> = std::fs::read_dir(dir.join("scripts"))
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "rhai"))
        .collect();
    entries.sort();
    for p in entries {
        scripts.push((
            p.file_stem().unwrap().to_string_lossy().to_string(),
            read(p.clone())?,
        ));
    }
    build(
        &read(dir.join("feel.ron"))?,
        &read(dir.join("entities.ron"))?,
        &read(dir.join("levels").join(format!("{LEVEL_ID}.ron")))?,
        &scripts,
    )
}

#[cfg(target_arch = "wasm32")]
fn load_from_disk() -> Result<Loaded, String> {
    Err("no file access on the web".into())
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

const HUD_LIGHT: Color = Color::new(0.99, 0.98, 0.89, 1.0);
const HUD_SHADOW: Color = Color::new(0.14, 0.19, 0.16, 1.0);

fn draw_hud_text(text: &str, x: f32, y: f32, size: f32) {
    draw_text(text, x + 1.0, y + 1.0, size, HUD_SHADOW);
    draw_text(text, x, y, size, HUD_LIGHT);
}

fn draw_tile(art: &Art, tx: i32, ty: i32, x: f32, y: f32) {
    let t = TILE_PX as f32;
    draw_texture_ex(
        &art.tiles,
        x,
        y,
        WHITE,
        DrawTextureParams {
            source: Some(Rect::new(tx as f32 * t, ty as f32 * t, t, t)),
            ..Default::default()
        },
    );
}

fn draw_parallax_layer(tex: &Texture2D, scroll_x: i32, y: f32) {
    let w = tex.width() as i32;
    let offset = -(scroll_x.rem_euclid(w));
    draw_texture(tex, offset as f32, y, WHITE);
    draw_texture(tex, (offset + w) as f32, y, WHITE);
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
        _ => {
            let def = &game.level.defs[&e.kind];
            draw_rectangle(x, y, def.w as f32, def.h as f32, MAGENTA);
        }
    }
}

fn draw_world(
    game: &Game,
    art: &Art,
    sprint_fx: &SprintFx,
    defeat_fx: &DefeatFx,
    player_death_fx: &PlayerDeathFx,
) {
    let s = &game.state;
    let (cx, cy) = (s.cam_x.div_euclid(SUB), s.cam_y.div_euclid(SUB));

    // Layered morning sky and parallax storybook hills.
    draw_parallax_layer(&art.sky, cx / 20, 0.0);
    draw_parallax_layer(&art.hills_far, (cx * 3) / 20, 88.0);
    draw_parallax_layer(&art.hills_near, (cx * 7) / 20, 116.0);

    let (c0, r0) = (cx.div_euclid(TILE_PX), cy.div_euclid(TILE_PX));
    let moon_sway = ((s.frame / 28) % 2) as i32;
    let sparkle_on = s.status == Status::Won || (s.frame / 18).is_multiple_of(3);

    for r in r0..=r0 + SCREEN_H / TILE_PX + 1 {
        for c in c0..=c0 + SCREEN_W / TILE_PX + 1 {
            let x = (c * TILE_PX - cx) as f32;
            let y = (r * TILE_PX - cy) as f32;
            match game.level.tile(c, r) {
                Tile::Solid => {
                    let top_open = game.level.tile(c, r - 1) != Tile::Solid;
                    let left_open = c > 0 && game.level.tile(c - 1, r) != Tile::Solid;
                    let right_open =
                        c + 1 < game.level.width && game.level.tile(c + 1, r) != Tile::Solid;
                    if top_open {
                        let tx = match (left_open, right_open) {
                            (true, true) => 4,
                            (true, false) => 0,
                            (false, true) => 3,
                            (false, false) => 1 + c.rem_euclid(2),
                        };
                        draw_tile(art, tx, 0, x, y);
                        // Sprinkle grass tufts & wildflowers on open turf.
                        if game.level.tile(c, r - 1) == Tile::Empty
                            && (c * 5 + r * 3).rem_euclid(3) == 0
                        {
                            let deco = 5 + (c * 7 + r).rem_euclid(3);
                            draw_tile(art, deco, 0, x, y - TILE_PX as f32);
                        }
                    } else if r >= game.level.height - 1 {
                        draw_tile(art, 4 + c.rem_euclid(2), 1, x, y);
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
                        draw_tile(art, tx, 1, x, y);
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
                    draw_tile(art, tx, 2, x, y);
                    if (c + r).rem_euclid(2) == 0 {
                        let ivy = 5 + (c * 3 + r).rem_euclid(3);
                        draw_tile(art, ivy, 2, x, y + 10.0);
                    }
                }
                Tile::Goal => {
                    let top_of_goal = game.level.tile(c, r - 1) != Tile::Goal;
                    let bottom_of_goal = game.level.tile(c, r + 1) != Tile::Goal;
                    if top_of_goal {
                        draw_tile(art, 3, 3, x, y);
                        draw_tile(art, 2, 3, x - TILE_PX as f32, y);
                        let moon_tx = if moon_sway == 0 { 4 } else { 6 };
                        draw_tile(art, moon_tx, 3, x - TILE_PX as f32, y + TILE_PX as f32);
                        if sparkle_on {
                            draw_tile(art, 5, 3, x - TILE_PX as f32 - 8.0, y + 8.0);
                        }
                    } else if bottom_of_goal {
                        draw_tile(art, 0, 3, x, y);
                    } else {
                        draw_tile(art, 1, 3, x, y);
                    }
                }
                Tile::Empty => {}
            }
        }
    }

    for e in &s.entities {
        if s.player.carrying == Some(e.id) {
            continue;
        }
        draw_entity(game, art, defeat_fx, e, cx, cy);
    }

    sprint_fx.draw_behind_player(art, cx, cy);

    // Storybook fox protagonist (24x28 sprite anchored to the player's feet).
    let p = &s.player;
    if !player_death_fx.hides_player() {
        let x = (p.x.div_euclid(SUB) - cx) as f32;
        let feet_y = ((p.y + game.player_h_sub()).div_euclid(SUB) - cy) as f32;
        let fox_frame = player_fox_frame(game);
        let fox_tint = if sprint_fx.burst_flash > 0 && sprint_fx.burst_flash % 2 == 1 {
            Color::new(1.0, 0.98, 0.80, 1.0)
        } else {
            WHITE
        };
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

        if let Some(id) = p.carrying
            && let Some(e) = s.entities.iter().find(|e| e.id == id)
        {
            draw_entity(game, art, defeat_fx, e, cx, cy);
        }
    }

    defeat_fx.draw(art, cx, cy);
    player_death_fx.draw(art, cx, cy);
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

#[macroquad::main(window_conf)]
async fn main() {
    let mut loaded = load_from_disk().unwrap_or_else(|_| load_embedded());
    let mut art = Art::load();
    let new_game = |l: &Loaded| Game::new(l.level.clone(), l.feel.clone(), 0, &l.scripts);
    let mut game = new_game(&loaded);
    let mut music = MusicPlayer::new();
    let mut gamepad = GamepadInput::new();
    let mut sprint_fx = SprintFx::new();
    let mut defeat_fx = DefeatFx::new();
    defeat_fx.sync(&game);
    let mut player_death_fx = PlayerDeathFx::new(&game);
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
    if let Err(e) = music.set_track(loaded.level.music.as_deref(), false).await {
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
        let restart_pressed = is_key_pressed(KeyCode::R)
            || pad.select_pressed
            || (pad.start_pressed && game.state.status != Status::Playing);
        if restart_pressed {
            game = new_game(&loaded);
            sprint_fx.reset();
            defeat_fx.reset(&game);
            player_death_fx.reset(&game);
            recording.clear();
        }
        if is_key_pressed(KeyCode::M) {
            message = if music.toggle_mute() {
                "music muted".into()
            } else {
                "music on".into()
            };
            message_until = now + 2.0;
        }
        if is_key_pressed(KeyCode::F2) {
            match load_from_disk() {
                Ok(l) => {
                    loaded = l;
                    art = Art::load();
                    game = new_game(&loaded);
                    sprint_fx.reset();
                    defeat_fx.reset(&game);
                    player_death_fx.reset(&game);
                    recording.clear();
                    message = match music.set_track(loaded.level.music.as_deref(), true).await {
                        Ok(()) => "content reloaded".into(),
                        Err(e) => format!("reloaded (music failed: {e})"),
                    };
                }
                Err(e) => message = format!("reload failed: {e}"),
            }
            message_until = now + 4.0;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if is_key_pressed(KeyCode::F5) {
            message = save_replay(&recording);
            message_until = now + 4.0;
        }

        // Fixed 60 Hz simulation, decoupled from the display rate.
        acc = (acc + get_frame_time() as f64).min(dt * 5.0);
        while acc >= dt {
            let b = read_buttons().with(pad.buttons);
            if game.state.status == Status::Playing {
                game.step(b, &loaded.scripts);
                sprint_fx.step(&game);
                if let Some(kind) = defeat_fx.step(&game)
                    && !music.muted
                {
                    let (sound, volume) = match kind {
                        DefeatSfx::Release => (release_sfx.as_ref(), RELEASE_SFX_VOLUME),
                        DefeatSfx::Compact => (compact_sfx.as_ref(), DEFEAT_SFX_VOLUME),
                        DefeatSfx::Stomp => (stomp_sfx.as_ref(), DEFEAT_SFX_VOLUME),
                        DefeatSfx::Knock(idx) => (
                            knock_sfx.get(idx).and_then(|s| s.as_ref()),
                            DEFEAT_SFX_VOLUME,
                        ),
                    };
                    if let Some(sfx) = sound {
                        play_sound(
                            sfx,
                            PlaySoundParams {
                                looped: false,
                                volume,
                            },
                        );
                    }
                }
                recording.push(b);
            }
            if let Some(death_sfx) = player_death_fx.step(&game)
                && !music.muted
            {
                let sound = match death_sfx {
                    PlayerDeathSfx::Hit => player_hit_sfx.as_ref(),
                    PlayerDeathSfx::Pit => pit_fall_sfx.as_ref(),
                };
                if let Some(sfx) = sound {
                    play_sound(
                        sfx,
                        PlaySoundParams {
                            looped: false,
                            volume: PLAYER_DEATH_SFX_VOLUME,
                        },
                    );
                }
            }
            acc -= dt;
        }

        set_camera(&cam);
        draw_world(&game, &art, &sprint_fx, &defeat_fx, &player_death_fx);
        let secs = game.state.frame as f32 / superluna_core::FPS as f32;
        draw_hud_text(&format!("{secs:5.1}s"), 4.0, 12.0, 16.0);
        let has_pad = gamepad.has_connected();
        let banner = match game.state.status {
            Status::Won => Some(if has_pad {
                "CLEAR!  Start / R to play again"
            } else {
                "CLEAR!  R to play again"
            }),
            Status::Dead => Some(if has_pad {
                "Ouch.  Start / R to retry"
            } else {
                "Ouch.  R to retry"
            }),
            Status::Playing => None,
        };
        if let Some(b) = banner {
            draw_hud_text(b, 40.0, 100.0, 20.0);
        }
        if now < message_until {
            draw_hud_text(&message, 4.0, SCREEN_H as f32 - 6.0, 14.0);
        }
        if let Some(err) = game.state.script_errors.last() {
            draw_text(err, 4.0, 26.0, 12.0, RED);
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
/// `superluna-cli record meadow-1 "$(cat meadow-1.local.inputs)" --out FILE`.
#[cfg(not(target_arch = "wasm32"))]
fn save_replay(inputs: &[Buttons]) -> String {
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < inputs.len() {
        let b = inputs[i];
        let n = inputs[i..].iter().take_while(|x| **x == b).count();
        tokens.push(format!("{n}*{b}"));
        i += n;
    }
    let path = format!("{LEVEL_ID}.local.inputs");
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
}
