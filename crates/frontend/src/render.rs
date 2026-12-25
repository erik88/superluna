//! Level world, terrain, parallax background, entity, player, and HUD rendering.

use crate::assets::{Art, ThemeArt};
use crate::audio::{BeatState, track_beat_info};
use crate::beat_art::meadow_ground_deco_at;
use crate::font::PixelFont;
use crate::fx::{
    BouncerFx, CoinFx, DefeatFx, LevelClearFx, MoonwingFx, PlayerDeathFx, SprintFx, StarlightBowFx,
    bird_anim, player_fox_frame,
};
use macroquad::prelude::*;
use superluna_core::{
    CoinKind, EXIT_SECRET, Entity, Game, PathMode, Player, Powerup, SCREEN_H, SCREEN_W, SUB,
    SemiSolidCell, SemiSolidSlope, SlopeKind, Status, TILE_PX, Tile, WorldTheme,
};

pub(crate) const HUD_LIGHT: Color = Color::new(0.99, 0.98, 0.89, 1.0);
pub(crate) const HUD_SHADOW: Color = Color::new(0.14, 0.19, 0.16, 1.0);

pub(crate) fn draw_hud_text(font: &PixelFont, text: &str, x: f32, y: f32, scale: u32) {
    font.draw_text_shadowed(text, x, y, scale, HUD_LIGHT, HUD_SHADOW);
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

pub(crate) fn slope_tile_col(kind: SlopeKind) -> i32 {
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

pub(crate) fn draw_coin_hud(game: &Game, art: &Art) {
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
    let (count_w, _) = art.font.measure_text(&count_text, 1);
    let text_x = (SCREEN_W as f32 - 5.0 - count_w).floor();
    let icon_x = text_x - 16.0;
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
    draw_hud_text(&art.font, &count_text, text_x, 5.0, 1);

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

pub(crate) const HILLS_FAR_Y: i32 = 88;
pub(crate) const HILLS_NEAR_Y: i32 = 116;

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
fn draw_twilight_twinkles(scroll_x: i32, frame: u64, beat: BeatState) {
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
    for (idx, &(sx, sy, phase, warm)) in TWINKLES.iter().enumerate() {
        let beat_hit = beat.active
            && (idx as u32).is_multiple_of(2) == beat.bar_beat.is_multiple_of(2)
            && beat.pulse > 0.35;
        let cycle = (frame + phase) % 96;
        if !beat_hit && cycle >= 28 {
            continue;
        }
        let x = (sx - scroll_x).rem_euclid(SCREEN_W) as f32;
        let y = sy as f32;
        let bright = beat_hit || (8..20).contains(&cycle);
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
pub(crate) const BOW_SHOOT_POSE_FRAMES: u8 = 14;

pub(crate) fn bow_shoot_pose_frame(p: &Player, max_cooldown: u8) -> Option<usize> {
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
pub(crate) fn draw_world(
    game: &Game,
    art: &Art,
    beat: BeatState,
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
    let meadow_beat_props = game.level.theme == WorldTheme::Meadow
        && (beat.active
            || game
                .level
                .music
                .as_deref()
                .is_some_and(|t| track_beat_info(t).is_some()));

    // Layered sky and parallax storybook hills matched to the level's world theme.
    draw_parallax_layer(&theme.sky, cx / 20, 0.0);
    if meadow_beat_props {
        art.beat.draw_sky_props(cx / 16, beat);
    }
    if game.level.theme == WorldTheme::Twilight {
        draw_twilight_twinkles(cx / 20, s.frame, beat);
    }
    draw_parallax_layer(&theme.hills_far, (cx * 3) / 20, HILLS_FAR_Y as f32);
    if meadow_beat_props {
        art.beat.draw_far_hill_props((cx * 3) / 20, beat);
    }
    draw_parallax_layer(&theme.hills_near, (cx * 7) / 20, HILLS_NEAR_Y as f32);
    if meadow_beat_props {
        art.beat.draw_near_hill_props((cx * 7) / 20, beat);
    }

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
                        if meadow_beat_props {
                            if let Some(kind) = meadow_ground_deco_at(game, c, r) {
                                art.beat.draw_ground_deco(kind, x, y, beat);
                            }
                        } else if game.level.tile(c, r - 1) == Tile::Empty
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
