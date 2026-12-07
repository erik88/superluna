//! Playable frontend (macroquad) for desktop and web with 16-bit storybook pixel art.
//!
//! Keys: arrows or A/D move, Z / Space / K jump, X / Shift / J run, R restart, M mute music,
//! F2 reload content from disk (desktop), F5 save a replay of this attempt (desktop).

use macroquad::audio::{
    PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound,
};
use macroquad::prelude::*;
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
const SPRINT_SFX_VOLUME: f32 = 0.35;

/// Synthesize a short, cozy 16-bit sprint chime + soft breeze whoosh as an in-memory WAV.
fn synthesize_sprint_sfx_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SECS: f32 = 0.24;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let mut pcm = Vec::with_capacity(num_samples);

    // Deterministic LCG noise + 1-pole low-pass for a soft airy whoosh.
    let mut rng: u32 = 0x5EED_CAFE;
    let mut lp = 0.0f32;
    let mut hp_prev = 0.0f32;

    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;

        // Two-note ascending chime (A5 -> E6, with gentle shimmer overtone).
        let (freq, local_t, decay) = if t < 0.065 {
            (880.0f32, t, 22.0f32)
        } else {
            (1318.51f32, t - 0.065, 16.0f32)
        };
        let attack = (local_t / 0.004).min(1.0);
        let env = attack * (-local_t * decay).exp();
        let phase = std::f32::consts::TAU * freq * t;
        let tone = (phase.sin() * 0.72 + (phase * 2.0).sin() * 0.20 + (phase * 3.0).sin() * 0.08)
            * env
            * 0.55;

        // Brief breezy whoosh in the first 120 ms.
        rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let white = ((rng >> 16) as f32 / 32768.0) - 1.0;
        lp += 0.14 * (white - lp);
        let band = lp - hp_prev * 0.85;
        hp_prev = lp;
        let whoosh_env = if t < 0.12 {
            let u = t / 0.12;
            (u * std::f32::consts::PI).sin()
        } else {
            0.0
        };
        let whoosh = band * whoosh_env * 0.30;

        let sample = (tone + whoosh).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }

    let data_bytes = (pcm.len() * 2) as u32;
    let byte_rate = SAMPLE_RATE * 2;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in pcm {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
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

/// Frontend-only visual & audio feedback when reaching top sprint speed.
struct SprintFx {
    active: bool,
    burst_flash: u8,
    sfx_cooldown: u8,
    ghosts: Vec<SprintGhost>,
    particles: Vec<SprintParticle>,
    rng: u32,
}

impl SprintFx {
    fn new() -> Self {
        Self {
            active: false,
            burst_flash: 0,
            sfx_cooldown: 0,
            ghosts: Vec::new(),
            particles: Vec::new(),
            rng: 0x1234_5678,
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.burst_flash = 0;
        self.sfx_cooldown = 0;
        self.ghosts.clear();
        self.particles.clear();
    }

    fn next_unit(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.rng >> 8) & 0xFFFF) as f32 / 65536.0
    }

    /// Advance one 60 Hz tick. Returns `true` when the sprint chime should play.
    fn step(&mut self, game: &Game) -> bool {
        let s = &game.state;
        let p = &s.player;
        self.burst_flash = self.burst_flash.saturating_sub(1);
        self.sfx_cooldown = self.sfx_cooldown.saturating_sub(1);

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
        let mut play_chime = false;

        if at_top_sprint {
            let px = p.x as f32 / SUB as f32;
            let py = p.y as f32 / SUB as f32;
            let dir = if p.vx >= 0 { 1.0 } else { -1.0 };
            let back_x = if dir > 0.0 { px - 1.0 } else { px + 13.0 };

            // Activation burst on crossing into top sprint speed.
            if !self.active {
                self.burst_flash = 8;
                if self.sfx_cooldown == 0 {
                    play_chime = true;
                    self.sfx_cooldown = 28;
                }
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
            if s.frame.is_multiple_of(3) {
                self.ghosts.push(SprintGhost {
                    x: px,
                    y: py,
                    fox_frame: player_fox_frame(game),
                    flip_x: p.facing < 0,
                    life: 9,
                    max_life: 9,
                });
            }

            // Ongoing breeze streaks and heel/scarf sparkles.
            if s.frame.is_multiple_of(3) {
                let jitter_y = self.next_unit() * 14.0;
                let streak_w = 4.0 + (self.next_unit() * 4.0).floor();
                let streak_spd = 0.6 + self.next_unit() * 0.5;
                self.particles.push(SprintParticle {
                    x: back_x - dir * 2.0,
                    y: py + 5.0 + jitter_y,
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
                    py + 21.0 + self.next_unit() * 2.0
                } else {
                    py + 10.0 + self.next_unit() * 6.0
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
        play_chime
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
            if !p.on_ground {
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

fn draw_entity(game: &Game, art: &Art, e: &Entity, cx: i32, cy: i32) {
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
            draw_texture_ex(
                &art.roller,
                x - 2.0 + shake_x,
                y - 1.0,
                WHITE,
                DrawTextureParams {
                    source: Some(Rect::new(frame * 18.0, 0.0, 18.0, 16.0)),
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

fn draw_world(game: &Game, art: &Art, sprint_fx: &SprintFx) {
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
        draw_entity(game, art, e, cx, cy);
    }

    sprint_fx.draw_behind_player(art, cx, cy);

    // Storybook fox protagonist (24x28 sprite anchored to the 12x24 hitbox).
    let p = &s.player;
    let (x, y) = (
        (p.x.div_euclid(SUB) - cx) as f32,
        (p.y.div_euclid(SUB) - cy) as f32,
    );
    let fox_frame = player_fox_frame(game);
    let fox_tint = if sprint_fx.burst_flash > 0 && sprint_fx.burst_flash % 2 == 1 {
        Color::new(1.0, 0.98, 0.80, 1.0)
    } else {
        WHITE
    };
    draw_texture_ex(
        &art.fox,
        x - 6.0,
        y - 3.0,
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
        draw_entity(game, art, e, cx, cy);
    }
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
    let mut sprint_fx = SprintFx::new();
    let sprint_sfx = load_sound_from_bytes(&synthesize_sprint_sfx_wav())
        .await
        .ok();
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
        if is_key_pressed(KeyCode::R) {
            game = new_game(&loaded);
            sprint_fx.reset();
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
            let b = read_buttons();
            if game.state.status == Status::Playing {
                game.step(b, &loaded.scripts);
                if sprint_fx.step(&game)
                    && !music.muted
                    && let Some(sfx) = &sprint_sfx
                {
                    play_sound(
                        sfx,
                        PlaySoundParams {
                            looped: false,
                            volume: SPRINT_SFX_VOLUME,
                        },
                    );
                }
                recording.push(b);
            }
            acc -= dt;
        }

        set_camera(&cam);
        draw_world(&game, &art, &sprint_fx);
        let secs = game.state.frame as f32 / superluna_core::FPS as f32;
        draw_hud_text(&format!("{secs:5.1}s"), 4.0, 12.0, 16.0);
        let banner = match game.state.status {
            Status::Won => Some("CLEAR!  R to play again"),
            Status::Dead => Some("Ouch.  R to retry"),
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
    fn synthesizes_valid_sprint_sfx_wav() {
        let wav = synthesize_sprint_sfx_wav();
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        let channels = u16::from_le_bytes([wav[22], wav[23]]);
        let sample_rate = u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]);
        assert_eq!(channels, 1);
        assert_eq!(sample_rate, 44_100);
        let peak = wav[44..]
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs())
            .max()
            .unwrap_or(0);
        assert!(peak > 5_000, "synthesized sprint sfx should be audible");
    }

    #[test]
    fn sprint_fx_triggers_once_at_top_sprint_and_spawns_trail() {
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
        let mut chimes = 0;
        let rx = Buttons::RIGHT.with(Buttons::RUN);
        for _ in 0..130 {
            game.step(rx, &loaded.scripts);
            if fx.step(&game) {
                chimes += 1;
            }
        }
        assert_eq!(
            chimes, 1,
            "sprint chime should fire once upon reaching top speed"
        );
        assert!(fx.active);
        assert!(!fx.ghosts.is_empty(), "should spawn afterimage ghosts");
        assert!(!fx.particles.is_empty(), "should spawn sprint particles");
    }
}
