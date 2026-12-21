//! Gameplay visual effects, animation helpers, and SFX triggers.

use crate::assets::Art;
use crate::audio::KNOCK_COMBO_FREQS;
use macroquad::prelude::*;
use std::collections::BTreeMap;
use superluna_core::{
    ARROW_H_PX, ARROW_W_PX, Buttons, CoinKind, EXIT_SECRET, Entity, Game, Level, Powerup, SUB,
    Status, TILE_PX, Tile,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BouncerSfx {
    Bounce,
    RevealBounce,
}

pub(crate) struct BouncerRing {
    cx: f32,
    cy: f32,
    life: u8,
    max_life: u8,
    reveal: bool,
}

pub(crate) struct BouncerSpark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: u8,
    gold: bool,
}

/// Frontend-only visual & audio feedback when bouncers reveal or spring the player.
pub(crate) struct BouncerFx {
    prev: BTreeMap<u32, (i64, i64)>, // id -> (revealed, anim)
    pub(crate) rings: Vec<BouncerRing>,
    pub(crate) sparks: Vec<BouncerSpark>,
}

impl BouncerFx {
    pub(crate) fn new(game: &Game) -> Self {
        let mut fx = Self {
            prev: BTreeMap::new(),
            rings: Vec::new(),
            sparks: Vec::new(),
        };
        fx.reset(game);
        fx
    }

    pub(crate) fn reset(&mut self, game: &Game) {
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

    pub(crate) fn step(&mut self, game: &Game) -> Option<BouncerSfx> {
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

    pub(crate) fn draw(&self, cx: i32, cy: i32) {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MoonwingSfx {
    Pickup,
    GlideStart,
    BrakeStart,
    PowerLoss,
}

pub(crate) struct MoonwingParticle {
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
pub(crate) struct MoonwingFx {
    prev_powerup: Powerup,
    prev_gliding: bool,
    prev_braking: bool,
    pub(crate) particles: Vec<MoonwingParticle>,
}

impl MoonwingFx {
    pub(crate) fn new(game: &Game) -> Self {
        let mut fx = Self {
            prev_powerup: Powerup::None,
            prev_gliding: false,
            prev_braking: false,
            particles: Vec::new(),
        };
        fx.reset(game);
        fx
    }

    pub(crate) fn reset(&mut self, game: &Game) {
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

    pub(crate) fn step(&mut self, game: &Game) -> Option<MoonwingSfx> {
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

    pub(crate) fn draw(&self, cx: i32, cy: i32) {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BowSfx {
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

pub(crate) struct BowParticle {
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
pub(crate) struct StarlightBowFx {
    prev_powerup: Powerup,
    prev_cooldown: u8,
    prev_next_arrow_id: u32,
    prev_arrows: Vec<ArrowSnap>,
    ready_flash: u8,
    pub(crate) particles: Vec<BowParticle>,
}

impl StarlightBowFx {
    pub(crate) fn new(game: &Game) -> Self {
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

    pub(crate) fn reset(&mut self, game: &Game) {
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

    pub(crate) fn step(&mut self, game: &Game) -> Option<BowSfx> {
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

    pub(crate) fn draw(&self, cx: i32, cy: i32) {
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

#[derive(Clone, Copy)]
pub(crate) enum PlatformSfx {
    Drop,
    Shudder,
}

/// Watches falling & shuddering platforms for state transitions to play tactile SFX.
pub(crate) struct PlatformFx {
    prev_states: BTreeMap<u32, i64>,
}

impl PlatformFx {
    pub(crate) fn new(game: &Game) -> Self {
        let mut fx = Self {
            prev_states: BTreeMap::new(),
        };
        fx.reset(game);
        fx
    }

    pub(crate) fn reset(&mut self, game: &Game) {
        self.prev_states.clear();
        for e in &game.state.entities {
            if matches!(e.kind.as_str(), "falling_platform" | "shudder_platform") {
                self.prev_states
                    .insert(e.id, e.vars.get("state").copied().unwrap_or(0));
            }
        }
    }

    pub(crate) fn step(&mut self, game: &Game) -> Option<PlatformSfx> {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CoinSfx {
    Coin,
    MoonCoin,
}

#[derive(Clone, Copy)]
pub(crate) struct CoinSparkle {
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
pub(crate) struct CoinFx {
    prev_collected: Vec<u64>,
    pub(crate) sparkles: Vec<CoinSparkle>,
    pub(crate) rings: Vec<ChimeRing>,
}

impl CoinFx {
    pub(crate) fn new(game: &Game) -> Self {
        Self {
            prev_collected: game.state.collected_coins.clone(),
            sparkles: Vec::new(),
            rings: Vec::new(),
        }
    }

    pub(crate) fn reset(&mut self, game: &Game) {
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

    pub(crate) fn step(&mut self, game: &Game) -> Option<CoinSfx> {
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

    pub(crate) fn draw(&self, cx: i32, cy: i32) {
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
pub(crate) struct SprintGhost {
    x: f32,
    y: f32,
    fox_frame: usize,
    flip_x: bool,
    life: u8,
    max_life: u8,
}

#[derive(Clone, Copy)]
pub(crate) struct SprintParticle {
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
pub(crate) struct SprintFx {
    pub(crate) active: bool,
    pub(crate) burst_flash: u8,
    pub(crate) ghosts: Vec<SprintGhost>,
    pub(crate) particles: Vec<SprintParticle>,
    rng: u32,
}

impl SprintFx {
    pub(crate) fn new() -> Self {
        Self {
            active: false,
            burst_flash: 0,
            ghosts: Vec::new(),
            particles: Vec::new(),
            rng: 0x1234_5678,
        }
    }

    pub(crate) fn reset(&mut self) {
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
    pub(crate) fn step(&mut self, game: &Game) {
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

    pub(crate) fn draw_behind_player(&self, art: &Art, cx: i32, cy: i32) {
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
pub(crate) enum EnemySprite {
    Walker,
    Hopper,
    Roller,
    Bird,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DefeatSfx {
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
pub(crate) struct TumbleCorpse {
    sprite: Option<EnemySprite>,
    x: f32,
    y: f32,
    pub(crate) vx: f32,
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
pub(crate) struct SquishCorpse {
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
pub(crate) struct ImpactFlash {
    x: f32,
    y: f32,
    radius: f32,
    life: u8,
    max_life: u8,
    gold: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct DefeatParticle {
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

pub(crate) fn bird_anim(frame: u64, e: &Entity) -> (f32, bool) {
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
pub(crate) struct DefeatFx {
    prev: Vec<EntitySnap>,
    prev_arrows: Vec<ArrowSnap>,
    prev_next_arrow_id: u32,
    pub(crate) tumbles: Vec<TumbleCorpse>,
    pub(crate) squishes: Vec<SquishCorpse>,
    pub(crate) flashes: Vec<ImpactFlash>,
    pub(crate) particles: Vec<DefeatParticle>,
    shell_combos: BTreeMap<u32, u8>,
    compact_pulses: BTreeMap<u32, u8>,
}

impl DefeatFx {
    pub(crate) fn new() -> Self {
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

    pub(crate) fn reset(&mut self, game: &Game) {
        self.tumbles.clear();
        self.squishes.clear();
        self.flashes.clear();
        self.particles.clear();
        self.shell_combos.clear();
        self.compact_pulses.clear();
        self.sync(game);
    }

    pub(crate) fn compact_pulse(&self, id: u32) -> u8 {
        self.compact_pulses.get(&id).copied().unwrap_or(0)
    }

    pub(crate) fn sync(&mut self, game: &Game) {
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

    pub(crate) fn step(&mut self, game: &Game) -> Option<DefeatSfx> {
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

    pub(crate) fn draw(&self, art: &Art, cx: i32, cy: i32) {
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
pub(crate) enum PlayerDeathSfx {
    Hit,
    Pit,
}

#[derive(Clone, Copy)]
pub(crate) struct PlayerHitTumble {
    x: f32,
    pub(crate) y: f32,
    vy: f32,
    flip_x: bool,
    freeze: u8,
    life: u8,
}

/// Frontend-only visual & audio feedback when the player is hit by an enemy or falls into a pit.
pub(crate) struct PlayerDeathFx {
    prev_status: Status,
    pub(crate) active: bool,
    pub(crate) ticks: u16,
    restart_delay: u16,
    pub(crate) hit_tumble: Option<PlayerHitTumble>,
    pub(crate) flashes: Vec<ImpactFlash>,
    pub(crate) particles: Vec<DefeatParticle>,
}

impl PlayerDeathFx {
    /// Max 60 Hz ticks after an enemy hit before automatically fading into a level restart.
    pub(crate) const HIT_RESTART_DELAY_TICKS: u16 = 66;
    /// Earliest 60 Hz tick an enemy-hit death may restart once the tumbling sprite leaves view.
    const HIT_MIN_RESTART_TICKS: u16 = 45;
    /// 60 Hz ticks after falling into a pit before automatically fading into a level restart.
    pub(crate) const PIT_RESTART_DELAY_TICKS: u16 = 38;

    pub(crate) fn new(game: &Game) -> Self {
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

    pub(crate) fn reset(&mut self, game: &Game) {
        self.prev_status = game.state.status;
        self.active = false;
        self.ticks = 0;
        self.restart_delay = 0;
        self.hit_tumble = None;
        self.flashes.clear();
        self.particles.clear();
    }

    pub(crate) fn hides_player(&self) -> bool {
        self.hit_tumble.is_some()
    }

    pub(crate) fn is_done(&self) -> bool {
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

    pub(crate) fn step(&mut self, game: &Game) -> Option<PlayerDeathSfx> {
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

    pub(crate) fn draw(&self, art: &Art, cx: i32, cy: i32) {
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
pub(crate) struct ChimeRing {
    x: f32,
    y: f32,
    radius: f32,
    life: u8,
    max_life: u8,
}

/// Frontend-only celebratory bell & victory outro when the player completes a level.
pub(crate) struct LevelClearFx {
    prev_status: Status,
    pub(crate) active: bool,
    pub(crate) ticks: u16,
    bell_x: f32,
    bell_y: f32,
    pub(crate) fox_x: f32,
    fox_feet_y: f32,
    fox_vy: f32,
    fox_ground_y: f32,
    fox_facing_left: bool,
    hopped: bool,
    trot_start_x: f32,
    pub(crate) rings: Vec<ChimeRing>,
    pub(crate) flashes: Vec<ImpactFlash>,
    pub(crate) particles: Vec<DefeatParticle>,
}

impl LevelClearFx {
    /// Total 60 Hz ticks for the celebratory outro before fading straight back to the overworld map.
    pub(crate) const OUTRO_DURATION_TICKS: u16 = 150;

    pub(crate) fn new(game: &Game) -> Self {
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

    pub(crate) fn reset(&mut self, game: &Game) {
        self.prev_status = game.state.status;
        self.active = false;
        self.ticks = 0;
        self.hopped = false;
        self.rings.clear();
        self.flashes.clear();
        self.particles.clear();
    }

    pub(crate) fn hides_player(&self) -> bool {
        self.active
    }

    pub(crate) fn is_done(&self) -> bool {
        self.active && self.ticks >= Self::OUTRO_DURATION_TICKS
    }

    pub(crate) fn banner_alpha(&self) -> f32 {
        if !self.active || self.ticks < 45 {
            0.0
        } else {
            ((self.ticks - 45) as f32 / 22.0).clamp(0.0, 1.0)
        }
    }

    pub(crate) fn bell_sway_x(&self) -> f32 {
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
    pub(crate) fn step(&mut self, game: &Game) -> bool {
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

    pub(crate) fn draw(&self, art: &Art, cx: i32, cy: i32) {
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

pub(crate) fn is_top_sprint(game: &Game) -> bool {
    let s = &game.state;
    let p = &s.player;
    s.status == Status::Playing
        && p.sprint_charge >= game.feel.sprint_charge_frames
        && p.vx.abs() >= game.feel.sprint_max - 16
}

pub(crate) fn player_fox_frame(game: &Game) -> usize {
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
