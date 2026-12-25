//! Playable desktop frontend (macroquad) with 16-bit storybook pixel art.
//!
//! Keys: arrows or A/D move, Z / Space / K jump / confirm, X / Shift / J run, Esc pause, R restart,
//! M mute music, F2 reload content from disk, F5 save a replay of this attempt.
//! Desktop gamepads: D-pad / Left Stick move, South/East jump / confirm, West/North/Triggers run,
//! Select restarts (double-tap for world map), Start pauses or confirms.

mod assets;
mod audio;
mod beat_art;
mod font;
mod fx;
mod input;
mod moonwing_art;
mod overworld;
mod overworld_art;
mod recorder;
mod render;
mod starlight_bow_art;

pub(crate) use assets::Art;
pub(crate) use audio::pcm_to_wav;
pub(crate) use render::{HUD_LIGHT, HUD_SHADOW, draw_hud_text};

use assets::{Loaded, load_from_disk, load_startup_content};
#[cfg(test)]
use assets::{embedded, load_embedded};
use audio::{
    BOUNCER_SFX_VOLUME, BOW_SFX_VOLUME, COIN_SFX_VOLUME, DEFEAT_SFX_VOLUME, GOAL_BELL_SFX_VOLUME,
    KNOCK_COMBO_FREQS, MOON_COIN_SFX_VOLUME, MOONWING_SFX_VOLUME, MusicPlayer, PLATFORM_SFX_VOLUME,
    PLAYER_DEATH_SFX_VOLUME, RELEASE_SFX_VOLUME, play_sfx, synthesize_bouncer_sfx_wav,
    synthesize_bow_hit_sfx_wav, synthesize_bow_pickup_sfx_wav, synthesize_bow_ready_sfx_wav,
    synthesize_bow_shoot_sfx_wav, synthesize_coin_sfx_wav, synthesize_compact_sfx_wav,
    synthesize_goal_bell_sfx_wav, synthesize_knock_sfx_wav, synthesize_moon_coin_sfx_wav,
    synthesize_moonwing_brake_sfx_wav, synthesize_moonwing_glide_sfx_wav,
    synthesize_moonwing_loss_sfx_wav, synthesize_moonwing_pickup_sfx_wav,
    synthesize_pit_fall_sfx_wav, synthesize_platform_drop_sfx_wav,
    synthesize_platform_shudder_sfx_wav, synthesize_player_hit_sfx_wav, synthesize_release_sfx_wav,
    synthesize_stomp_sfx_wav,
};
#[cfg(test)]
use audio::{decode_mp3_to_wav, embedded_music, prepare_audio_bytes};
#[cfg(test)]
use fx::player_fox_frame;
use fx::{
    BouncerFx, BouncerSfx, BowSfx, CoinFx, CoinSfx, DefeatFx, DefeatSfx, LevelClearFx, MoonwingFx,
    MoonwingSfx, PlatformFx, PlatformSfx, PlayerDeathFx, PlayerDeathSfx, SprintFx, StarlightBowFx,
};
use input::{GamepadInput, SelectAction, SelectTapTracker, confirm_key_pressed, read_buttons};
#[cfg(test)]
use input::{PadAxes, map_gamepad_buttons, pad_confirm_edge};
use macroquad::audio::load_sound_from_bytes;
use macroquad::prelude::*;
use overworld::{
    MAP_SFX_VOLUME, OverworldFx, PauseChoice, PauseMenu, SECRET_SHRINE_SFX_VOLUME,
    build_world_caches, draw_overworld, draw_pause_menu, read_map_dir,
    synthesize_map_enter_sfx_wav, synthesize_map_locked_sfx_wav, synthesize_map_reveal_sfx_wav,
    synthesize_map_step_sfx_wav, synthesize_map_warp_sfx_wav, synthesize_secret_shrine_sfx_wav,
};
use recorder::{DEFAULT_RECORDINGS_DIR, PlayRecorder};
use render::{draw_coin_hud, draw_world};
#[cfg(test)]
use std::sync::Arc;
use superluna_core::{
    Buttons, EXIT_NORMAL, EXIT_SECRET, Game, OverworldEvent, OverworldState, SCREEN_H, SCREEN_W,
    SUB, Status, WorldProgress,
};
#[cfg(test)]
use superluna_core::{Level, Powerup};

const SCALE: i32 = 3;
const MAX_SCALE: i32 = 8;
pub(crate) const DEFAULT_WORLD_ID: &str = "sunlit-meadow";

fn parse_scale_arg(val: &str) -> Option<i32> {
    let s: f32 = val.parse().ok()?;
    if !s.is_finite() || s <= 0.0 {
        return None;
    }
    Some((s.round() as i32).clamp(1, MAX_SCALE))
}

fn window_conf() -> Conf {
    let cli = parse_cli_options();
    let scale = cli.scale.unwrap_or(SCALE);
    Conf {
        window_title: "Superluna".to_string(),
        window_width: SCREEN_W * scale,
        window_height: SCREEN_H * scale,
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

/// Latches a single-frame overworld confirm press across display frames so high-refresh-rate
/// renders (where `acc < dt` and the 60 Hz sim loop runs 0 times) never drop the press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct MapConfirmLatch {
    queued: bool,
}

impl MapConfirmLatch {
    fn new() -> Self {
        Self { queued: false }
    }

    fn clear(&mut self) {
        self.queued = false;
    }

    /// Record a display-frame confirm edge while the overworld is active and not fading.
    /// Clears any stale press when outside the overworld or during a screen fade.
    fn observe_frame(&mut self, in_overworld: bool, fade_active: bool, confirm_edge: bool) {
        if !in_overworld || fade_active {
            self.queued = false;
        } else if confirm_edge {
            self.queued = true;
        }
    }

    /// Consume the latched press on a 60 Hz overworld simulation tick.
    fn take_for_tick(&mut self, fade_active: bool) -> bool {
        if fade_active {
            self.queued = false;
            false
        } else {
            std::mem::take(&mut self.queued)
        }
    }
}

#[derive(Default)]
pub(crate) struct CliOptions {
    start_level: Option<String>,
    pub(crate) level_file: Option<String>,
    unlock_all: bool,
    scale: Option<i32>,
}

fn parse_cli_args(args: impl IntoIterator<Item = String>) -> CliOptions {
    let mut opt = CliOptions::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        if let Some(val) = arg.strip_prefix("--level=") {
            opt.start_level = Some(val.to_string());
        } else if let Some(val) = arg.strip_prefix("--level-file=") {
            opt.level_file = Some(val.to_string());
        } else if let Some(val) = arg.strip_prefix("--scale=") {
            opt.scale = parse_scale_arg(val);
        } else {
            match arg.as_str() {
                "--level" => {
                    opt.start_level = it.next();
                }
                "--level-file" => {
                    opt.level_file = it.next();
                }
                "--scale" => {
                    opt.scale = it.next().as_deref().and_then(parse_scale_arg);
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

fn parse_cli_options() -> CliOptions {
    parse_cli_args(std::env::args().skip(1))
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

    let mut recorder = PlayRecorder::new(DEFAULT_RECORDINGS_DIR);
    let read_level_file_ron = |path: Option<&str>| -> Option<String> {
        path.and_then(|p| std::fs::read_to_string(p).ok())
    };
    let mut active_level_file_ron = read_level_file_ron(cli.level_file.as_deref());
    let mut active_level_file_id = match &mode {
        ScreenMode::Level { level_id } if cli.level_file.is_some() => Some(level_id.clone()),
        _ => None,
    };
    if let ScreenMode::Level { level_id } = &mode {
        let ron_snap = if active_level_file_id.as_deref() == Some(level_id.as_str()) {
            active_level_file_ron.clone()
        } else {
            None
        };
        recorder.begin_attempt(level_id, 0, ron_snap);
    }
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
    let mut map_confirm_latch = MapConfirmLatch::new();
    loop {
        let now = get_time();
        let pad = gamepad.poll();
        if let Some(notice) = pad.notice {
            message = notice;
            message_until = now + 2.5;
        }
        let confirm_edge = confirm_key_pressed(
            pad.buttons,
            prev_pad_buttons,
            pad.confirm_pressed,
            pad.start_pressed,
        );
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
            map_confirm_latch.clear();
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
                            recorder.finish_attempt("reload");
                            active_level_file_ron = read_level_file_ron(cli.level_file.as_deref());
                            if cli.level_file.is_some() {
                                active_level_file_id = Some(level_id.clone());
                            }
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
                            let ron_snap =
                                if active_level_file_id.as_deref() == Some(level_id.as_str()) {
                                    active_level_file_ron.clone()
                                } else {
                                    None
                                };
                            recorder.begin_attempt(level_id, 0, ron_snap);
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
                if is_key_pressed(KeyCode::F5) {
                    let _ = recorder.flush_now("manual_f5");
                    message = save_replay(&level_id, recorder.inputs());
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
                            recorder.finish_attempt("restart");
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
                            let ron_snap =
                                if active_level_file_id.as_deref() == Some(level_id.as_str()) {
                                    active_level_file_ron.clone()
                                } else {
                                    None
                                };
                            recorder.begin_attempt(&level_id, 0, ron_snap);
                            let _ = music.set_track(game.level.music.as_deref(), false).await;
                            message = "Select again: world map".into();
                            message_until = now
                                + SelectTapTracker::DOUBLE_TAP_WINDOW_TICKS as f64
                                    / superluna_core::FPS as f64;
                        }
                        SelectAction::ReturnToMap => {
                            recorder.finish_attempt("world_map");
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
                                recorder.finish_attempt("restart");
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
                                let ron_snap =
                                    if active_level_file_id.as_deref() == Some(level_id.as_str()) {
                                        active_level_file_ron.clone()
                                    } else {
                                        None
                                    };
                                recorder.begin_attempt(&level_id, 0, ron_snap);
                                let _ = music.set_track(game.level.music.as_deref(), false).await;
                            }
                            PauseChoice::WorldMap => {
                                recorder.finish_attempt("world_map");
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
                        recorder.finish_attempt("restart");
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
                        let ron_snap = if active_level_file_id.as_deref() == Some(level_id.as_str())
                        {
                            active_level_file_ron.clone()
                        } else {
                            None
                        };
                        recorder.begin_attempt(&level_id, 0, ron_snap);
                        let _ = music.set_track(game.level.music.as_deref(), false).await;
                    } else if game.state.status == Status::Dead && is_key_pressed(KeyCode::Escape) {
                        recorder.finish_attempt("world_map");
                        select_taps.reset();
                        fade.start(PendingTransition::ReturnToMap);
                    }
                }
            }
        }

        // Fixed 60 Hz simulation, decoupled from the display rate.
        // Latch overworld confirm presses across display frames so high-refresh-rate frames
        // (where `acc < dt` and the 60 Hz loop runs 0 times) never drop an edge.
        map_confirm_latch.observe_frame(
            matches!(mode, ScreenMode::Overworld),
            fade.is_active(),
            confirm_edge,
        );
        acc = (acc + get_frame_time() as f64).min(dt * 5.0);
        while acc >= dt {
            select_taps.tick();
            if let Some(transition) = fade.step() {
                match transition {
                    PendingTransition::EnterLevel(level_id) => {
                        recorder.finish_attempt("enter_level");
                        game = make_game(&loaded, &level_id);
                        level_clear_recorded = false;
                        pause_menu.close();
                        select_taps.reset();
                        map_confirm_latch.clear();
                        overworld_state.clear_confirm_buffer();
                        sprint_fx.reset();
                        defeat_fx.reset(&game);
                        coin_fx.reset(&game);
                        platform_fx.reset(&game);
                        bouncer_fx.reset(&game);
                        moonwing_fx.reset(&game);
                        bow_fx.reset(&game);
                        player_death_fx.reset(&game);
                        level_clear_fx.reset(&game);
                        let ron_snap = if active_level_file_id.as_deref() == Some(level_id.as_str())
                        {
                            active_level_file_ron.clone()
                        } else {
                            None
                        };
                        recorder.begin_attempt(&level_id, 0, ron_snap);
                        mode = ScreenMode::Level { level_id };
                        let _ = music.set_track(game.level.music.as_deref(), false).await;
                    }
                    PendingTransition::ReturnToMap => {
                        recorder.finish_attempt("world_map");
                        pause_menu.close();
                        select_taps.reset();
                        map_confirm_latch.clear();
                        overworld_state.clear_confirm_buffer();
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
                        map_confirm_latch.clear();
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
                        let confirm = map_confirm_latch.take_for_tick(fade.is_active());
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
                    map_confirm_latch.clear();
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
                            recorder.record_step(b, &game);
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
                    music.beat_state(now),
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
                draw_hud_text(&art.font, &format!("{secs:5.1}s"), 4.0, 5.0, 1);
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
                            let (w2, _) = art.font.measure_text(&title, 2);
                            let scale = if w2 <= box_w - 12.0 { 2 } else { 1 };
                            let (tw, _) = art.font.measure_text(&title, scale);
                            let th = (font::CAP_HEIGHT * scale) as f32;
                            let tx = (box_x + (box_w - tw) * 0.5).floor();
                            let ty = (box_y + (box_h - th) * 0.5).floor();
                            let light = Color::new(HUD_LIGHT.r, HUD_LIGHT.g, HUD_LIGHT.b, alpha);
                            let shadow =
                                Color::new(HUD_SHADOW.r, HUD_SHADOW.g, HUD_SHADOW.b, alpha);
                            art.font
                                .draw_text_shadowed(&title, tx, ty, scale, light, shadow);
                        }
                    }
                    Status::Dead | Status::Playing => {}
                }
                if pause_menu.open {
                    draw_pause_menu(&pause_menu, &game.level.name, &art.font);
                }
                if let Some(err) = game.state.script_errors.last() {
                    art.font.draw_text_shadowed(
                        err,
                        4.0,
                        20.0,
                        1,
                        Color::new(1.0, 0.36, 0.36, 1.0),
                        HUD_SHADOW,
                    );
                }
            }
        }

        if now < message_until {
            draw_hud_text(&art.font, &message, 4.0, SCREEN_H as f32 - 12.0, 1);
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

#[cfg(test)]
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
        // Walk right to grab Moonwing Cloak and step off the cliff (past coyote time).
        for _ in 0..100 {
            game.step(Buttons::RIGHT, &loaded.scripts);
            if let Some(sfx) = fx.step(&game) {
                events.push(sfx);
            }
            if !fx.particles.is_empty() {
                saw_particles = true;
            }
            if !game.state.player.on_ground
                && game.state.player.coyote == 0
                && game.state.player.powerup == Powerup::Moonwing
            {
                break;
            }
        }
        // Glide right, then brake left.
        let glide_r = Buttons::JUMP.with(Buttons::RUN).with(Buttons::RIGHT);
        let glide_l = Buttons::JUMP.with(Buttons::RUN).with(Buttons::LEFT);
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
            scale: None,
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

    #[test]
    fn map_confirm_latch_preserves_press_across_zero_tick_render_frames() {
        let loaded = load_embedded();
        let world = loaded.world("sunlit-meadow").expect("sunlit-meadow exists");
        let mut progress = WorldProgress::new(&world.id, "meadow-1");
        progress.seed_initial_reveals(&loaded.worlds);
        let mut state = OverworldState::new(&world, "meadow-1");

        let dt = 1.0 / superluna_core::FPS as f64;
        let render_dt = 1.0 / 144.0; // >60 Hz display: multiple render frames per 60 Hz sim tick
        let mut acc = 0.0;
        let mut latch = MapConfirmLatch::new();
        let mut fade = FadeTransition::new();

        // Display frame 1 (acc < dt -> 0 sim ticks): player taps confirm.
        latch.observe_frame(true, fade.is_active(), true);
        acc += render_dt;
        assert!(acc < dt);
        assert!(
            latch.queued,
            "confirm edge must remain latched across acc < dt"
        );

        // Display frame 2 (still acc < dt -> 0 sim ticks): confirm edge is now false.
        latch.observe_frame(true, fade.is_active(), false);
        acc += render_dt;
        assert!(acc < dt);
        assert!(
            latch.queued,
            "latch must survive additional zero-tick frames"
        );

        // Display frame 3 (acc >= dt -> 1 sim tick): confirm is delivered and enters meadow-1.
        latch.observe_frame(true, fade.is_active(), false);
        acc += render_dt;
        assert!(acc >= dt);
        let mut events = Vec::new();
        while acc >= dt {
            let confirm = latch.take_for_tick(fade.is_active());
            events.extend(state.step(&world, &mut progress, None, confirm));
            acc -= dt;
        }
        assert_eq!(events, vec![OverworldEvent::EnterLevel("meadow-1".into())]);
        assert!(!latch.queued, "latch must be consumed after delivery");

        // Stale presses during a screen fade or outside the overworld are discarded.
        fade.start(PendingTransition::EnterLevel("meadow-1".into()));
        latch.observe_frame(true, fade.is_active(), true);
        assert!(!latch.queued);
        latch.observe_frame(true, false, true);
        assert!(latch.queued);
        latch.observe_frame(false, false, false);
        assert!(!latch.queued);

        // Gamepad confirm edge catches both same-frame tap+release events and second-button
        // presses while JUMP is already held.
        assert!(pad_confirm_edge(Buttons::NONE, Buttons::NONE, true, false));
        assert!(pad_confirm_edge(Buttons::JUMP, Buttons::JUMP, true, false));
        assert!(!pad_confirm_edge(
            Buttons::JUMP,
            Buttons::JUMP,
            false,
            false
        ));
        assert!(pad_confirm_edge(Buttons::JUMP, Buttons::NONE, false, false));
        assert!(pad_confirm_edge(Buttons::NONE, Buttons::NONE, false, true));
    }

    #[test]
    fn cli_scale_argument_parses_and_clamps() {
        let opt = parse_cli_args(["--scale".to_string(), "4".to_string()]);
        assert_eq!(opt.scale, Some(4));
        let opt_eq = parse_cli_args(["--scale=2.5".to_string()]);
        assert_eq!(opt_eq.scale, Some(3));
        let opt_hi = parse_cli_args(["--scale=99".to_string()]);
        assert_eq!(opt_hi.scale, Some(MAX_SCALE));
        let opt_bad = parse_cli_args(["--scale=0".to_string()]);
        assert_eq!(opt_bad.scale, None);
    }
}
