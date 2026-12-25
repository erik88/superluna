use crate::level::spawn_pos_sub;
use crate::{
    Buttons, CoinKind, EXIT_NORMAL, EXIT_SECRET, Feel, FloorSurface, Level, SCREEN_H, SCREEN_W,
    SlopeKind, TILE, Tile, fnv1a,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use superluna_script_api::{
    Command, EntityView, Hook, HookInput, PlayerView, SUB, ScriptBackend, WorldQuery,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Playing,
    Won,
    Dead,
}

/// Active player powerup for the current level run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Powerup {
    #[default]
    None,
    /// Moonwing Cloak: Jump-hold slow-fall, Jump+Run+L/R progressive horizontal gliding, and 1-hit buffer.
    Moonwing,
    /// Starlight Bow: tap Run to fire a straight-shooting Starlight Arrow (1s cooldown) + 1-hit buffer.
    StarlightBow,
}

impl Powerup {
    pub fn is_none(&self) -> bool {
        *self == Powerup::None
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Powerup::None => "",
            Powerup::Moonwing => "moonwing",
            Powerup::StarlightBow => "starlight_bow",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "" | "none" => Some(Powerup::None),
            "moonwing" => Some(Powerup::Moonwing),
            "starlight_bow" => Some(Powerup::StarlightBow),
            _ => None,
        }
    }
}

/// Starlight Arrow projectile hitbox size in pixels.
pub const ARROW_W_PX: i32 = 10;
pub const ARROW_H_PX: i32 = 5;

/// Straight-flying Starlight Arrow projectile fired by the Starlight Bow powerup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StarlightArrow {
    pub id: u32,
    /// Top-left of the hitbox, sub-pixels.
    pub x: i32,
    pub y: i32,
    /// Straight horizontal velocity, sub-pixels per frame.
    pub vx: i32,
    /// -1 left, 1 right.
    pub facing: i32,
    /// Remaining lifetime in frames before dissipating.
    pub life: u16,
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    /// Top-left of the hitbox, sub-pixels.
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub on_ground: bool,
    /// -1 left, 1 right.
    pub facing: i32,
    pub coyote: u8,
    pub buffer: u8,
    /// Momentum buildup while holding run at full speed (reaches `sprint_charge_frames` to sprint).
    pub sprint_charge: u8,
    /// Entity id currently carried by the player, if any.
    #[serde(default)]
    pub carrying: Option<u32>,
    /// Remaining frames of the 8-frame carry turnaround crossover after flipping direction.
    #[serde(default)]
    pub carry_turn: u8,
    /// Whether the player is currently crouched (compact hitbox for 1-tile gaps).
    #[serde(default)]
    pub crouching: bool,
    /// Whether the player is currently butt-sliding (initiated by pressing Down on a slope,
    /// carrying momentum onto flat ground until stopping, jumping, or steering uphill).
    #[serde(default)]
    pub sliding: bool,
    /// Slope tile currently beneath the player's feet while grounded, if any.
    #[serde(default)]
    pub ground_slope: Option<SlopeKind>,
    /// Platform entity id the player is currently standing on, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub riding_platform: Option<u32>,
    /// Active powerup granted in this level (per-level, stripped on enemy hit).
    #[serde(default, skip_serializing_if = "Powerup::is_none")]
    pub powerup: Powerup,
    /// Whether the player is currently in a horizontal Moonwing glide.
    #[serde(default, skip_serializing_if = "is_false")]
    pub gliding: bool,
    /// Whether the player is actively air-braking against their horizontal glide direction.
    #[serde(default, skip_serializing_if = "is_false")]
    pub glide_braking: bool,
    /// Whether the player is currently upright slow-falling (Jump held while falling with Moonwing).
    #[serde(default, skip_serializing_if = "is_false")]
    pub slow_falling: bool,
    /// True once Run or Jump has been released while airborne with Moonwing, allowing immediate
    /// midair glide initiation even while rising (whereas a continuous running jump arcs upright
    /// to apex).
    #[serde(default, skip_serializing_if = "is_false")]
    pub air_run_released: bool,
    /// Remaining invulnerability frames after losing a powerup to enemy damage.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub invuln: u8,
    /// Remaining cooldown frames before the Starlight Bow can fire again (60 = 1.0s).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub bow_cooldown: u8,
}

impl Player {
    /// Whether the player currently uses the compact hitbox height (crouching, slope-sliding, or gliding).
    pub fn is_compact(&self) -> bool {
        self.crouching || self.sliding || self.gliding
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entity {
    pub id: u32,
    pub kind: String,
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub on_ground: bool,
    pub hit_wall_left: bool,
    pub hit_wall_right: bool,
    /// Script state, owned by the engine so it can be saved, replayed and shared across languages.
    pub vars: BTreeMap<String, i64>,
    /// Whether this entity currently collects coins for the player (e.g. a thrown block or kicked shell).
    #[serde(default)]
    pub collects_coins: bool,
    /// Optional per-instance hitbox width override in pixels (defaults to `def.w`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w_override: Option<i32>,
    /// Platform entity id this entity is currently standing on, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub riding_platform: Option<u32>,
}

/// Everything that changes during play. Serializable: this *is* a save state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub frame: u64,
    pub seed: u64,
    pub status: Status,
    pub player: Player,
    /// Alive entities in id order.
    pub entities: Vec<Entity>,
    /// Events emitted last frame, delivered this frame.
    pub pending_events: Vec<String>,
    /// Camera top-left, sub-pixels.
    pub cam_x: i32,
    pub cam_y: i32,
    /// Camera horizontal follow direction (-1 left, 1 right), latched with hysteresis.
    pub cam_dir: i32,
    /// Latched smooth upward vertical camera catch-up after landing above the resting band.
    #[serde(default)]
    pub cam_v_catchup: bool,
    pub prev_buttons: Buttons,
    /// Script errors (most recent last, capped), so agents and CI can see them.
    pub script_errors: Vec<String>,
    /// Regular coins collected so far in this run.
    #[serde(default)]
    pub coins: u32,
    /// Big special moon coins collected so far in this run.
    #[serde(default)]
    pub moon_coins: u32,
    /// Compact bitset (one bit per `Level::coins` entry) marking collected coins.
    #[serde(default)]
    pub collected_coins: Vec<u64>,
    /// Exit identifier reached when `status == Status::Won` (e.g. `"normal"` or `"secret"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub won_exit: Option<String>,
    /// Active Starlight Arrows currently in flight.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arrows: Vec<StarlightArrow>,
    /// Monotonic id counter for spawned Starlight Arrows.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub next_arrow_id: u32,
}

impl State {
    /// Whether the coin at `idx` in `Level::coins` has been collected.
    pub fn is_coin_collected(&self, idx: usize) -> bool {
        let word = idx / 64;
        let bit = idx % 64;
        self.collected_coins
            .get(word)
            .is_some_and(|w| (w & (1u64 << bit)) != 0)
    }

    fn mark_coin_collected(&mut self, idx: usize) {
        let word = idx / 64;
        let bit = idx % 64;
        if self.collected_coins.len() <= word {
            self.collected_coins.resize(word + 1, 0);
        }
        self.collected_coins[word] |= 1u64 << bit;
    }
}

pub struct Game {
    pub level: Arc<Level>,
    pub feel: Arc<Feel>,
    pub state: State,
}

#[derive(Clone, Copy, Debug)]
struct PlatformBox {
    id: u32,
    x: i32,
    y: i32,
    prev_y: i32,
    w: i32,
    h: i32,
}

/// World query wrapper that includes dynamic one-way platforms in `floor_at`, so walking enemies
/// can patrol across moving and falling platforms and turn around cleanly at their edges.
struct SimWorldQuery {
    level: Arc<Level>,
    platforms: Arc<[(i32, i32, i32, i32)]>,
}

impl WorldQuery for SimWorldQuery {
    fn solid_at(&self, px: i32, py: i32) -> bool {
        self.level.solid_at(px, py)
    }

    fn floor_at(&self, px: i32, py: i32) -> bool {
        if self.level.floor_at(px, py) {
            return true;
        }
        self.platforms.iter().any(|&(x, y, w, h)| {
            let left = x.div_euclid(SUB);
            let right = (x + w - 1).div_euclid(SUB);
            let top = y.div_euclid(SUB);
            let bottom = (y + h - 1).div_euclid(SUB);
            px >= left && px <= right && py >= top && py <= bottom
        })
    }

    fn path_len(&self, entity_id: u32) -> i32 {
        self.level.path_len(entity_id)
    }

    fn path_mode(&self, entity_id: u32) -> i32 {
        self.level.path_mode(entity_id)
    }

    fn path_speed(&self, entity_id: u32) -> i32 {
        self.level.path_speed(entity_id)
    }

    fn path_pause(&self, entity_id: u32) -> i32 {
        self.level.path_pause(entity_id)
    }

    fn path_phase(&self, entity_id: u32) -> i32 {
        self.level.path_phase(entity_id)
    }

    fn path_sample(&self, entity_id: u32, dist_sub: i32) -> Option<(i32, i32)> {
        self.level.path_sample(entity_id, dist_sub)
    }
}

#[derive(Default)]
struct Contacts {
    ground: bool,
    left: bool,
    right: bool,
    slope: Option<SlopeKind>,
    platform: Option<u32>,
}

/// Unclamped slope surface Y (sub-pixels) at world sub-pixel X, for one-way plane side checks.
fn slope_plane_y(col: i32, row: i32, kind: SlopeKind, world_x: i32) -> i32 {
    let lx = world_x - col * TILE;
    let top = row * TILE;
    match kind {
        SlopeKind::SteepUp => top + TILE - lx,
        SlopeKind::SteepDown => top + lx,
        SlopeKind::GentleUpLow => top + TILE - lx.div_euclid(2),
        SlopeKind::GentleUpHigh => top + TILE / 2 - lx.div_euclid(2),
        SlopeKind::GentleDownHigh => top + lx.div_euclid(2),
        SlopeKind::GentleDownLow => top + TILE / 2 + lx.div_euclid(2),
    }
}

/// Move a box through the level one axis at a time, supporting solid and semi-solid slopes
/// and dynamic one-way platforms. Speeds must stay below one tile per frame.
#[allow(clippy::too_many_arguments)]
fn move_body(
    level: &Level,
    solids: &[(i32, i32, i32, i32)],
    platforms: &[PlatformBox],
    x: &mut i32,
    y: &mut i32,
    w: i32,
    h: i32,
    vx: &mut i32,
    vy: &mut i32,
    was_on_ground: bool,
    prev_slope: Option<SlopeKind>,
    prev_riding: Option<u32>,
) -> Contacts {
    let mut c = Contacts::default();
    let rows = |y: i32| y.div_euclid(TILE)..=(y + h - 1).div_euclid(TILE);
    let cols = |x: i32| x.div_euclid(TILE)..=(x + w - 1).div_euclid(TILE);

    // Horizontal.
    let orig_x = *x;
    let orig_y = *y;
    let bottom_row = (orig_y + h - 1).div_euclid(TILE);
    let mut nx = orig_x + *vx;
    if *vx > 0 {
        let col = (nx + w - 1).div_euclid(TILE);
        let blocked = rows(orig_y).any(|r| match level.tile(col, r) {
            Tile::Solid => {
                // Allow ascending cleanly off the crest of a right-rising slope onto flat solid
                // ground or into the next ramp tile above solid fill.
                let crest_pass = r == bottom_row
                    && level.has_slope_cresting_right(col - 1, r)
                    && level.tile(col, r - 1) != Tile::Solid;
                !crest_pass
            }
            Tile::Slope(kind) => {
                // Block on the vertical tall back-wall of a left-cresting solid slope only when
                // entering it from outside its left edge below its top without a connecting slope.
                kind.crests_left()
                    && orig_x + w <= col * TILE
                    && orig_y + h > r * TILE
                    && !level.has_slope_cresting_right(col - 1, r)
            }
            _ => false,
        });
        if blocked {
            nx = col * TILE - w;
            *vx = 0;
            c.right = true;
        }
        for &(bx, by, _bw, bh) in solids {
            if orig_y < by + bh && by < orig_y + h && orig_x + w <= bx && nx + w > bx {
                nx = bx - w;
                *vx = 0;
                c.right = true;
            }
        }
        *x = nx;
    } else if *vx < 0 {
        let col = nx.div_euclid(TILE);
        let blocked = rows(orig_y).any(|r| match level.tile(col, r) {
            Tile::Solid => {
                let crest_pass = r == bottom_row
                    && level.has_slope_cresting_left(col + 1, r)
                    && level.tile(col, r - 1) != Tile::Solid;
                !crest_pass
            }
            Tile::Slope(kind) => {
                kind.crests_right()
                    && orig_x >= (col + 1) * TILE
                    && orig_y + h > r * TILE
                    && !level.has_slope_cresting_left(col + 1, r)
            }
            _ => false,
        });
        if blocked {
            nx = (col + 1) * TILE;
            *vx = 0;
            c.left = true;
        }
        for &(bx, by, bw, bh) in solids {
            if orig_y < by + bh && by < orig_y + h && orig_x >= bx + bw && nx < bx + bw {
                nx = bx + bw;
                *vx = 0;
                c.left = true;
            }
        }
        *x = nx;
    }

    // Vertical + slope surface resolution.
    let mut ny = orig_y + *vy;
    if *vy >= 0 {
        let old_bottom = orig_y + h;
        let new_bottom = ny + h;
        let foot_x = *x + w / 2;
        let old_foot_x = orig_x + w / 2;
        let foot_col = foot_x.div_euclid(TILE);
        let foot_lx = foot_x.rem_euclid(TILE);
        let vx_abs = (*x - orig_x).abs();
        let snap_down = if was_on_ground {
            (vx_abs + 8 * SUB).min(TILE)
        } else {
            0
        };
        let snap_up = if was_on_ground { TILE } else { 0 };

        // 1. Check slope surfaces (solid & semi-solid) at foot center.
        let r_min = (old_bottom - snap_up).div_euclid(TILE);
        let r_max = (new_bottom + snap_down).div_euclid(TILE);
        let mut best_slope: Option<(i32, SlopeKind)> = None;
        for r in r_min..=r_max {
            level.for_each_surface_at(foot_col, r, |surf| {
                let FloorSurface::Slope { kind, solid } = surf else {
                    return;
                };
                let sy = r * TILE + kind.surface_offset(foot_lx);
                if was_on_ground {
                    if sy < old_bottom - snap_up || sy > new_bottom + snap_down {
                        return;
                    }
                    // For one-way semi-solid slopes, avoid snapping up onto a slope strictly above
                    // us unless our previous feet were already at/above its plane (or we are
                    // continuing along an adjacent slope).
                    if !solid && prev_slope.is_none() {
                        let prev_sy = slope_plane_y(foot_col, r, kind, old_foot_x);
                        if old_bottom > prev_sy + 6 * SUB {
                            return;
                        }
                    }
                } else {
                    // Airborne falling onto a slope.
                    if new_bottom < sy {
                        return;
                    }
                    if solid {
                        if old_bottom > sy + TILE / 2 + vx_abs {
                            return;
                        }
                    } else {
                        let prev_sy = slope_plane_y(foot_col, r, kind, old_foot_x);
                        if old_bottom > prev_sy + 2 * SUB {
                            return;
                        }
                    }
                }
                if best_slope.is_none_or(|(by, _)| sy < by) {
                    best_slope = Some((sy, kind));
                }
            });
        }

        if let Some((sy, kind)) = best_slope {
            // If descending onto a flat surface (such as a one-way `=` bar or overlapping
            // semi-solid top) that intersects this slope strictly above `sy` at our foot column,
            // transition onto the flat surface instead of running through it down the slope.
            let mut flat_catch: Option<i32> = None;
            let flat_r_min = old_bottom.div_euclid(TILE);
            let flat_r_max = sy.div_euclid(TILE);
            for r in flat_r_min..=flat_r_max {
                let top = r * TILE;
                if old_bottom <= top && top < sy {
                    let has_flat = matches!(level.tile(foot_col, r), Tile::Solid | Tile::Platform)
                        || level.has_semisolid_top(foot_col, r);
                    if has_flat && flat_catch.is_none_or(|b| top < b) {
                        flat_catch = Some(top);
                    }
                }
            }

            if let Some(flat_y) = flat_catch {
                ny = flat_y - h;
                *vy = 0;
                c.ground = true;
                c.slope = None;
            } else {
                let cand_y = sy - h;
                if cand_y < orig_y && box_hits_solid(level, *x, cand_y, w, orig_y - cand_y) {
                    // Pushing up the slope would clip into an overhead solid ceiling: block X move.
                    if *x > orig_x {
                        c.right = true;
                    } else if *x < orig_x {
                        c.left = true;
                    }
                    *x = orig_x;
                    *vx = 0;
                    ny = orig_y;
                    *vy = 0;
                    c.ground = was_on_ground;
                    c.slope = prev_slope;
                } else {
                    ny = cand_y;
                    *vy = 0;
                    c.ground = true;
                    c.slope = Some(kind);
                }
            }
        } else {
            // 2. Standard flat tile & one-way flat landing.
            let old_bottom_in = orig_y + h - 1;
            let row = (ny + h - 1).div_euclid(TILE);
            let top = row * TILE;
            let lands = if *vy > 0 {
                cols(*x).any(|col| match level.tile(col, row) {
                    Tile::Solid => true,
                    Tile::Platform => old_bottom_in < top,
                    _ => level.has_semisolid_top(col, row) && old_bottom_in < top,
                })
            } else {
                false
            };
            if lands {
                ny = top - h;
                *vy = 0;
                c.ground = true;
            } else if was_on_ground && prev_slope.is_some() {
                // Smoothly snap down onto flat ground/semi-solid when exiting the bottom of a slope.
                let flat_r_min = (old_bottom - 2 * SUB).div_euclid(TILE);
                let flat_r_max = (new_bottom + snap_down).div_euclid(TILE);
                let mut best_flat: Option<i32> = None;
                for r in flat_r_min..=flat_r_max {
                    let t = r * TILE;
                    if t < old_bottom - 2 * SUB || t > new_bottom + snap_down {
                        continue;
                    }
                    let has_flat = cols(*x).any(|col| {
                        matches!(level.tile(col, r), Tile::Solid | Tile::Platform)
                            || level.has_semisolid_top(col, r)
                    });
                    if has_flat && best_flat.is_none_or(|b| t < b) {
                        best_flat = Some(t);
                    }
                }
                if let Some(t) = best_flat {
                    ny = t - h;
                    *vy = 0;
                    c.ground = true;
                }
            }
        }

        // Solid entities (e.g. resting stone blocks) can always be landed on, including on slopes.
        for &(bx, by, bw, _bh) in solids {
            if *x < bx + bw && bx < *x + w && orig_y + h <= by && ny + h >= by {
                ny = by - h;
                *vy = 0;
                c.ground = true;
                c.slope = None;
                c.platform = None;
            }
        }
        // Dynamic one-way platforms (moving and falling platforms).
        for plat in platforms {
            if *x >= plat.x + plat.w || plat.x >= *x + w {
                continue;
            }
            let ref_top = if prev_riding == Some(plat.id) {
                plat.y
            } else {
                plat.prev_y
            };
            if orig_y + h <= ref_top && ny + h >= plat.y {
                let cand_y = plat.y - h;
                // Avoid pushing a body up into a solid ceiling when caught by a rising platform.
                if cand_y < orig_y
                    && box_hits_solid_any(level, solids, *x, cand_y, w, orig_y - cand_y)
                {
                    continue;
                }
                ny = cand_y;
                *vy = 0;
                c.ground = true;
                c.slope = None;
                c.platform = Some(plat.id);
            }
        }
        *y = ny;
    } else {
        let row = ny.div_euclid(TILE);
        if cols(*x).any(|col| level.tile(col, row) == Tile::Solid) {
            ny = (row + 1) * TILE;
            *vy = 0;
        }
        for &(bx, by, bw, bh) in solids {
            if *x < bx + bw && bx < *x + w && orig_y >= by + bh && ny < by + bh {
                ny = by + bh;
                *vy = 0;
            }
        }
        *y = ny;
    }
    c
}

/// Translate a rider standing on a moving/falling platform by `(dx, dy)`, clamping against solid
/// walls, solid ceilings, and floors so a platform never embeds a rider into geometry.
#[allow(clippy::too_many_arguments)]
fn carry_rider(
    level: &Level,
    solids: &[(i32, i32, i32, i32)],
    x: &mut i32,
    y: &mut i32,
    w: i32,
    h: i32,
    dx: i32,
    dy: i32,
) {
    if dx != 0 {
        let orig_x = *x;
        let orig_y = *y;
        let rows = orig_y.div_euclid(TILE)..=(orig_y + h - 1).div_euclid(TILE);
        let mut nx = orig_x + dx;
        if dx > 0 {
            let col = (nx + w - 1).div_euclid(TILE);
            let blocked = rows.clone().any(|r| match level.tile(col, r) {
                Tile::Solid => true,
                Tile::Slope(kind) => {
                    kind.crests_left()
                        && orig_x + w <= col * TILE
                        && orig_y + h > r * TILE
                        && !level.has_slope_cresting_right(col - 1, r)
                }
                _ => false,
            });
            if blocked {
                nx = col * TILE - w;
            }
            for &(bx, by, _bw, bh) in solids {
                if orig_y < by + bh && by < orig_y + h && orig_x + w <= bx && nx + w > bx {
                    nx = bx - w;
                }
            }
        } else {
            let col = nx.div_euclid(TILE);
            let blocked = rows.clone().any(|r| match level.tile(col, r) {
                Tile::Solid => true,
                Tile::Slope(kind) => {
                    kind.crests_right()
                        && orig_x >= (col + 1) * TILE
                        && orig_y + h > r * TILE
                        && !level.has_slope_cresting_left(col + 1, r)
                }
                _ => false,
            });
            if blocked {
                nx = (col + 1) * TILE;
            }
            for &(bx, by, bw, bh) in solids {
                if orig_y < by + bh && by < orig_y + h && orig_x >= bx + bw && nx < bx + bw {
                    nx = bx + bw;
                }
            }
        }
        *x = nx;
    }

    if dy < 0 {
        let orig_y = *y;
        let mut ny = orig_y + dy;
        let cols = (*x).div_euclid(TILE)..=(*x + w - 1).div_euclid(TILE);
        let row = ny.div_euclid(TILE);
        if cols.clone().any(|col| level.tile(col, row) == Tile::Solid) {
            ny = (row + 1) * TILE;
        }
        for &(bx, by, bw, bh) in solids {
            if *x < bx + bw && bx < *x + w && orig_y >= by + bh && ny < by + bh {
                ny = by + bh;
            }
        }
        *y = ny;
    } else if dy > 0 {
        let orig_y = *y;
        let mut ny = orig_y + dy;
        let cols = (*x).div_euclid(TILE)..=(*x + w - 1).div_euclid(TILE);
        let old_bottom = orig_y + h;
        let new_bottom = ny + h;
        let r_min = old_bottom.div_euclid(TILE);
        let r_max = (new_bottom - 1).div_euclid(TILE);
        for r in r_min..=r_max {
            let top = r * TILE;
            if old_bottom <= top && new_bottom >= top {
                let has_floor = cols.clone().any(|col| {
                    matches!(level.tile(col, r), Tile::Solid | Tile::Platform)
                        || level.has_semisolid_top(col, r)
                });
                if has_floor && top - h < ny {
                    ny = top - h;
                }
            }
        }
        let foot_x = *x + w / 2;
        let foot_col = foot_x.div_euclid(TILE);
        let foot_lx = foot_x.rem_euclid(TILE);
        let sr_min = old_bottom.div_euclid(TILE);
        let sr_max = new_bottom.div_euclid(TILE);
        for r in sr_min..=sr_max {
            level.for_each_surface_at(foot_col, r, |surf| {
                if let FloorSurface::Slope { kind, .. } = surf {
                    let sy = r * TILE + kind.surface_offset(foot_lx);
                    if old_bottom <= sy + 2 * SUB && new_bottom >= sy && sy - h < ny {
                        ny = sy - h;
                    }
                }
            });
        }
        for &(bx, by, bw, _bh) in solids {
            if *x < bx + bw && bx < *x + w && old_bottom <= by && ny + h >= by {
                ny = by - h;
            }
        }
        *y = ny;
    }
}

fn approach(v: i32, target: i32, step: i32) -> i32 {
    if v < target {
        (v + step).min(target)
    } else {
        (v - step).max(target)
    }
}

fn overlaps(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

fn box_hits_solid(level: &Level, x: i32, y: i32, w: i32, h: i32) -> bool {
    let cols = x.div_euclid(TILE)..=(x + w - 1).div_euclid(TILE);
    let rows = y.div_euclid(TILE)..=(y + h - 1).div_euclid(TILE);
    for r in rows {
        for c in cols.clone() {
            if level.tile(c, r) == Tile::Solid {
                return true;
            }
        }
    }
    false
}

fn box_hits_solid_any(
    level: &Level,
    solids: &[(i32, i32, i32, i32)],
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> bool {
    box_hits_solid(level, x, y, w, h) || solids.iter().any(|&b| overlaps((x, y, w, h), b))
}

fn arrow_hits_solid_slope(level: &Level, x: i32, y: i32, w: i32, h: i32, facing: i32) -> bool {
    let tip_x = if facing >= 0 { x + w - 1 } else { x };
    let col = tip_x.div_euclid(TILE);
    let mid_y = y + h / 2;
    let row = mid_y.div_euclid(TILE);
    if let Tile::Slope(kind) = level.tile(col, row) {
        let lx = tip_x.rem_euclid(TILE);
        let surface_y = row * TILE + kind.surface_offset(lx);
        return mid_y >= surface_y;
    }
    false
}

/// Duration (frames) for a carried entity to cross over when the player flips direction.
const CARRY_TURN_FRAMES: u8 = 8;

/// Target position of an entity while carried in front of the player.
fn carry_pos(p: &Player, pw: i32, ph: i32, ew: i32, eh: i32, use_turn: bool) -> (i32, i32) {
    let dir = if p.facing >= 0 { 1 } else { -1 };
    let full_offset = (pw + ew) / 2 - 2 * SUB;
    let offset = if use_turn && p.carry_turn > 0 {
        // First 4 frames stay halfway on the previous side, next 4 frames halfway on the new side.
        let half = full_offset / 2;
        if p.carry_turn > CARRY_TURN_FRAMES / 2 {
            -dir * half
        } else {
            dir * half
        }
    } else {
        dir * full_offset
    };
    let x = p.x + (pw - ew) / 2 + offset;
    let y = p.y + ph - eh - SUB;
    (x, y)
}

/// Safe release position for a carried entity, clamping away from solid walls so it never embeds.
#[allow(clippy::too_many_arguments)]
fn resolve_release_pos(
    level: &Level,
    solids: &[(i32, i32, i32, i32)],
    p: &Player,
    pw: i32,
    ph: i32,
    ew: i32,
    eh: i32,
    gentle: bool,
    solid_entity: bool,
) -> (i32, i32) {
    let (tx, ty) = if gentle {
        let x = if p.facing >= 0 { p.x + pw } else { p.x - ew };
        let y = if p.on_ground {
            p.y + ph - eh
        } else {
            p.y + ph - eh - 2 * SUB
        };
        (x, y)
    } else if solid_entity {
        let x = if p.facing >= 0 { p.x + pw } else { p.x - ew };
        let y = p.y + ph - eh - SUB;
        (x, y)
    } else {
        carry_pos(p, pw, ph, ew, eh, false)
    };
    if !box_hits_solid_any(level, solids, tx, ty, ew, eh) {
        return (tx, ty);
    }
    let clamped = if p.facing >= 0 {
        let col = (tx + ew - 1).div_euclid(TILE);
        col * TILE - ew
    } else {
        let col = tx.div_euclid(TILE);
        (col + 1) * TILE
    };
    if !box_hits_solid_any(level, solids, clamped, ty, ew, eh) {
        return (clamped, ty);
    }
    (p.x + (pw - ew) / 2, p.y + ph - eh)
}

const MAX_SCRIPT_ERRORS: usize = 16;

impl Game {
    pub fn new(level: Arc<Level>, feel: Arc<Feel>, seed: u64, scripts: &dyn ScriptBackend) -> Game {
        let (sc, sr) = level.player_start;
        let player = Player {
            x: sc * TILE + (TILE - feel.player_w * SUB) / 2,
            y: (sr + 1) * TILE - feel.player_h * SUB,
            vx: 0,
            vy: 0,
            on_ground: false,
            facing: 1,
            coyote: 0,
            buffer: 0,
            sprint_charge: 0,
            carrying: None,
            carry_turn: 0,
            crouching: false,
            sliding: false,
            ground_slope: None,
            riding_platform: None,
            powerup: Powerup::None,
            gliding: false,
            glide_braking: false,
            slow_falling: false,
            air_run_released: false,
            invuln: 0,
            bow_cooldown: 0,
        };
        let entities = level
            .spawns
            .iter()
            .enumerate()
            .map(|(i, spawn)| {
                let def = &level.defs[&spawn.kind];
                let w_px = spawn.width_px.unwrap_or(def.w);
                let (x, y) = if let Some(path) = &spawn.path {
                    path.sample(path.phase_sub)
                } else {
                    spawn_pos_sub(spawn.col, spawn.row, w_px, def.h, def.platform)
                };
                Entity {
                    id: i as u32 + 1,
                    kind: spawn.kind.clone(),
                    x,
                    y,
                    vx: 0,
                    vy: 0,
                    on_ground: false,
                    hit_wall_left: false,
                    hit_wall_right: false,
                    vars: spawn.vars.clone(),
                    collects_coins: false,
                    w_override: spawn.width_px,
                    riding_platform: None,
                }
            })
            .collect();
        let collected_coins = vec![0u64; level.coins.len().div_ceil(64)];
        let mut game = Game {
            level,
            feel,
            state: State {
                frame: 0,
                seed,
                status: Status::Playing,
                player,
                entities,
                pending_events: Vec::new(),
                cam_x: 0,
                cam_y: 0,
                cam_dir: 1,
                cam_v_catchup: false,
                prev_buttons: Buttons::NONE,
                script_errors: Vec::new(),
                coins: 0,
                moon_coins: 0,
                collected_coins,
                won_exit: None,
                arrows: Vec::new(),
                next_arrow_id: 0,
            },
        };
        let (cx, cy) = game.initial_camera();
        game.state.cam_x = cx;
        game.state.cam_y = cy;
        let mut events = Vec::new();
        let world: Arc<dyn WorldQuery> = game.level.clone();
        for i in 0..game.state.entities.len() {
            game.run_hook(i, &Hook::Spawn, &world, scripts, &mut events);
        }
        game.state
            .entities
            .retain(|e| !e.vars.contains_key(REMOVED));
        game.state.pending_events = events;
        game
    }

    /// Restore a saved [`State`] for this level.
    pub fn with_state(level: Arc<Level>, feel: Arc<Feel>, state: State) -> Game {
        Game { level, feel, state }
    }

    /// Stable hash of the full state, for replay checkpoints.
    pub fn hash(&self) -> u64 {
        fnv1a(&serde_json::to_vec(&self.state).expect("state serializes"))
    }

    /// Current player hitbox height in pixels (accounts for crouching and slope-sliding).
    pub fn player_h_px(&self) -> i32 {
        self.feel.current_player_h(self.state.player.is_compact())
    }

    /// Current player hitbox height in sub-pixels (accounts for crouching).
    pub fn player_h_sub(&self) -> i32 {
        self.player_h_px() * SUB
    }

    /// Effective hitbox width in pixels for an entity (accounting for per-instance width overrides).
    pub fn entity_w_px(&self, e: &Entity) -> i32 {
        e.w_override.unwrap_or_else(|| self.level.defs[&e.kind].w)
    }

    /// Effective hitbox width in sub-pixels for an entity.
    pub fn entity_w_sub(&self, e: &Entity) -> i32 {
        self.entity_w_px(e) * SUB
    }

    /// Which Moon Coin slots in `self.level` were collected in this run (ordered by slot index).
    pub fn collected_moon_coin_slots(&self) -> Vec<bool> {
        self.level
            .moon_coin_indices()
            .into_iter()
            .map(|idx| self.state.is_coin_collected(idx))
            .collect()
    }

    /// Advance one frame.
    pub fn step(&mut self, buttons: Buttons, scripts: &dyn ScriptBackend) {
        if self.state.status != Status::Playing {
            return;
        }
        let incoming = std::mem::take(&mut self.state.pending_events);
        let mut emitted = Vec::new();
        let platforms = self.step_platforms(&incoming, scripts, &mut emitted);
        let world: Arc<dyn WorldQuery> = if platforms.is_empty() {
            self.level.clone()
        } else {
            let rects: Arc<[(i32, i32, i32, i32)]> = platforms
                .iter()
                .map(|p| (p.x, p.y, p.w, p.h))
                .collect::<Vec<_>>()
                .into();
            Arc::new(SimWorldQuery {
                level: self.level.clone(),
                platforms: rects,
            })
        };
        let prev_pbox = (
            self.state.player.x,
            self.state.player.y,
            self.feel.player_w * SUB,
            self.player_h_sub(),
        );
        let prev_buttons = self.state.prev_buttons;
        self.step_player(buttons, &platforms);
        self.state.prev_buttons = buttons;
        let carry_events = self.step_carry(buttons, &world, scripts);
        self.step_bow(buttons, prev_buttons);
        self.step_entities(&incoming, &platforms, &world, scripts, &mut emitted);
        if !carry_events.is_empty() {
            emitted.extend(carry_events);
        }
        self.state.pending_events = emitted;
        self.interact_entities(&world, scripts);
        self.step_arrows();
        if self.state.status == Status::Playing {
            self.interact(buttons, prev_pbox, &world, scripts);
            self.collect_coins();
        }
        self.check_status();
        self.step_camera();
        self.state.frame += 1;
    }

    /// Step all dynamic one-way platforms first, then carry riders (the player and grounded
    /// non-platform entities, plus anyone riding a carried solid block) smoothly by each
    /// platform's frame displacement.
    fn step_platforms(
        &mut self,
        incoming: &[String],
        scripts: &dyn ScriptBackend,
        emitted: &mut Vec<String>,
    ) -> Vec<PlatformBox> {
        let has_platforms = self
            .state
            .entities
            .iter()
            .any(|e| self.level.defs[&e.kind].platform);
        if !has_platforms {
            return Vec::new();
        }

        let level_world: Arc<dyn WorldQuery> = self.level.clone();
        let mut platforms = Vec::new();
        let is_spawn_frame = self.state.frame == 0;
        let player_w = self.feel.player_w * SUB;
        let player_h = self.player_h_sub();

        for i in 0..self.state.entities.len() {
            if !self.level.defs[&self.state.entities[i].kind].platform {
                continue;
            }
            for ev in incoming {
                self.run_hook(i, &Hook::Event(ev.clone()), &level_world, scripts, emitted);
            }
            self.run_hook(i, &Hook::Tick, &level_world, scripts, emitted);
            if self.state.entities[i].vars.contains_key(REMOVED) {
                continue;
            }

            let (plat_id, old_x, old_y, pw, ph, new_x, new_y, removed) = {
                let e = &mut self.state.entities[i];
                let def = &self.level.defs[&e.kind];
                let pw = e.w_override.unwrap_or(def.w) * SUB;
                let ph = def.h * SUB;
                let ox = e.x;
                let oy = e.y;
                e.x += e.vx;
                e.y += e.vy;
                e.on_ground = false;
                e.hit_wall_left = false;
                e.hit_wall_right = false;
                let off_bottom = e.y > self.level.height_px() * SUB;
                if off_bottom {
                    e.vars.insert(REMOVED.into(), 1);
                }
                (e.id, ox, oy, pw, ph, e.x, e.y, off_bottom)
            };

            let dx = new_x - old_x;
            let dy = new_y - old_y;

            if dx != 0 || dy != 0 {
                // 1. Carry solid entities riding this platform first (e.g. resting stone blocks),
                //    recording their actual displacements for transitive riders standing on them.
                let mut carried_solids: Vec<(u32, i32, i32, i32, i32, i32)> = Vec::new();
                for j in 0..self.state.entities.len() {
                    let e = &self.state.entities[j];
                    if e.id == plat_id
                        || self.state.player.carrying == Some(e.id)
                        || e.vars.contains_key(REMOVED)
                    {
                        continue;
                    }
                    let def = &self.level.defs[&e.kind];
                    if def.platform || !def.solid || !def.tile_collide {
                        continue;
                    }
                    let ew = e.w_override.unwrap_or(def.w) * SUB;
                    let eh = def.h * SUB;
                    let spawn_flush = is_spawn_frame
                        && e.vy == 0
                        && e.y + eh == old_y
                        && e.x < old_x + pw
                        && old_x < e.x + ew;
                    if e.riding_platform != Some(plat_id) && !spawn_flush {
                        continue;
                    }
                    let solids = self.solid_entity_boxes(Some(e.id), false);
                    let e = &mut self.state.entities[j];
                    let sx0 = e.x;
                    let sy0 = e.y;
                    carry_rider(&self.level, &solids, &mut e.x, &mut e.y, ew, eh, dx, dy);
                    if spawn_flush {
                        e.riding_platform = Some(plat_id);
                    }
                    let sdx = e.x - sx0;
                    let sdy = e.y - sy0;
                    if sdx != 0 || sdy != 0 {
                        carried_solids.push((e.id, sx0, sy0, ew, sdx, sdy));
                    }
                }

                // 2. Carry the player if standing directly on this platform, or transitively on a
                //    carried solid block.
                let p_spawn_flush = is_spawn_frame
                    && self.state.player.vy == 0
                    && self.state.player.y + player_h == old_y
                    && self.state.player.x < old_x + pw
                    && old_x < self.state.player.x + player_w;
                if self.state.player.riding_platform == Some(plat_id) || p_spawn_flush {
                    let solids = self.solid_entity_boxes(None, false);
                    let p = &mut self.state.player;
                    carry_rider(
                        &self.level,
                        &solids,
                        &mut p.x,
                        &mut p.y,
                        player_w,
                        player_h,
                        dx,
                        dy,
                    );
                    if p_spawn_flush {
                        p.riding_platform = Some(plat_id);
                    }
                } else if self.state.player.on_ground && self.state.player.riding_platform.is_none()
                {
                    let px = self.state.player.x;
                    let pb = self.state.player.y + player_h;
                    if let Some(&(sid, _, _, _, sdx, sdy)) =
                        carried_solids.iter().find(|&&(_, sx0, sy0, sw, _, _)| {
                            pb == sy0 && px < sx0 + sw && sx0 < px + player_w
                        })
                    {
                        let solids = self.solid_entity_boxes(Some(sid), false);
                        let p = &mut self.state.player;
                        carry_rider(
                            &self.level,
                            &solids,
                            &mut p.x,
                            &mut p.y,
                            player_w,
                            player_h,
                            sdx,
                            sdy,
                        );
                    }
                }

                // 3. Carry non-solid grounded entities (walkers, rollers, hoppers, etc.) riding
                //    this platform (or transitively on a carried solid block).
                for j in 0..self.state.entities.len() {
                    let e = &self.state.entities[j];
                    if e.id == plat_id
                        || self.state.player.carrying == Some(e.id)
                        || e.vars.contains_key(REMOVED)
                    {
                        continue;
                    }
                    let def = &self.level.defs[&e.kind];
                    if def.platform || def.solid || !def.tile_collide {
                        continue;
                    }
                    let ew = e.w_override.unwrap_or(def.w) * SUB;
                    let eh = def.h * SUB;
                    let harmful = def.harmful;
                    let spawn_flush = is_spawn_frame
                        && e.vy == 0
                        && e.y + eh == old_y
                        && e.x < old_x + pw
                        && old_x < e.x + ew;
                    if e.riding_platform == Some(plat_id) || spawn_flush {
                        let solids = self.solid_entity_boxes(Some(e.id), harmful);
                        let e = &mut self.state.entities[j];
                        carry_rider(&self.level, &solids, &mut e.x, &mut e.y, ew, eh, dx, dy);
                        if spawn_flush {
                            e.riding_platform = Some(plat_id);
                        }
                    } else if e.on_ground && e.riding_platform.is_none() {
                        let ex = e.x;
                        let eb = e.y + eh;
                        if let Some(&(sid, _, _, _, sdx, sdy)) =
                            carried_solids.iter().find(|&&(_, sx0, sy0, sw, _, _)| {
                                eb == sy0 && ex < sx0 + sw && sx0 < ex + ew
                            })
                        {
                            let solids = self.solid_entity_boxes(Some(sid), harmful);
                            let e = &mut self.state.entities[j];
                            carry_rider(&self.level, &solids, &mut e.x, &mut e.y, ew, eh, sdx, sdy);
                        }
                    }
                }
            }

            if !removed {
                platforms.push(PlatformBox {
                    id: plat_id,
                    x: new_x,
                    y: new_y,
                    prev_y: old_y,
                    w: pw,
                    h: ph,
                });
            }
        }

        self.retain_entities();
        platforms
    }

    /// Solid entity hitboxes currently active in the world (excluding carried/removed entities).
    fn solid_entity_boxes(
        &self,
        exclude_id: Option<u32>,
        only_at_rest: bool,
    ) -> Vec<(i32, i32, i32, i32)> {
        let carrying = self.state.player.carrying;
        self.state
            .entities
            .iter()
            .filter_map(|e| {
                if carrying == Some(e.id)
                    || exclude_id == Some(e.id)
                    || e.vars.contains_key(REMOVED)
                {
                    return None;
                }
                let def = &self.level.defs[&e.kind];
                if !def.solid {
                    return None;
                }
                if only_at_rest && (e.vx != 0 || e.vy != 0 || !e.on_ground) {
                    return None;
                }
                Some((e.x, e.y, self.entity_w_sub(e), def.h * SUB))
            })
            .collect()
    }

    fn step_player(&mut self, b: Buttons, platforms: &[PlatformBox]) {
        let solids = self.solid_entity_boxes(None, false);
        let f = &*self.feel;
        let p = &mut self.state.player;
        let dir = b.dir_x();
        let running = b.has(Buttons::RUN);
        let jump_held = b.has(Buttons::JUMP);
        p.invuln = p.invuln.saturating_sub(1);

        // Crouch and slope-slide state transitions on the ground, keeping the player's feet anchored.
        // Airborne crouch/slide stays latched until landing (or jumping out of a slide).
        let dh = (f.player_h - f.player_crouch_h) * SUB;
        let can_stand = !box_hits_solid_any(
            &self.level,
            &solids,
            p.x,
            p.y - dh,
            f.player_w * SUB,
            f.player_h * SUB,
        );
        if p.on_ground {
            p.gliding = false;
            p.glide_braking = false;
            p.slow_falling = false;
            p.air_run_released = false;
            if let Some(slope) = p.ground_slope {
                let down_dir = slope.downhill_dir();
                if b.has(Buttons::DOWN) && p.carrying.is_none() {
                    if !p.is_compact() {
                        p.y += dh;
                    }
                    p.crouching = false;
                    p.sliding = true;
                } else if p.sliding && dir == -down_dir {
                    // Holding uphill cancels slope-sliding and transitions into braking/walking.
                    p.sliding = false;
                    if can_stand {
                        p.y -= dh;
                    } else {
                        p.crouching = true;
                    }
                } else if p.crouching && !b.has(Buttons::DOWN) && can_stand {
                    p.y -= dh;
                    p.crouching = false;
                }
            } else if p.sliding {
                // Carry-out slide on flat ground: stays latched even if Down is released until
                // velocity reaches zero or player steers against the slide.
                let cancel = dir != 0 && dir * p.vx < 0 && !b.has(Buttons::DOWN);
                if p.vx == 0 || cancel {
                    p.sliding = false;
                    if b.has(Buttons::DOWN) || !can_stand {
                        p.crouching = true;
                    } else {
                        p.y -= dh;
                    }
                }
            } else if b.has(Buttons::DOWN) {
                if !p.crouching {
                    p.y += dh;
                    p.crouching = true;
                }
            } else if p.crouching && can_stand {
                p.y -= dh;
                p.crouching = false;
            }
        } else {
            // Moonwing Cloak airborne glide state transitions.
            let has_moonwing = p.powerup == Powerup::Moonwing;
            if has_moonwing && (!running || !jump_held) {
                p.air_run_released = true;
            }
            let can_glide_now = has_moonwing && p.carrying.is_none() && running && jump_held;
            if p.gliding {
                if !can_glide_now {
                    p.gliding = false;
                    p.glide_braking = false;
                    if !p.crouching && !p.sliding {
                        if can_stand {
                            p.y -= dh;
                        } else {
                            p.crouching = true;
                        }
                    }
                }
            } else if can_glide_now && dir != 0 && (p.vy >= 0 || p.air_run_released) {
                if !p.is_compact() {
                    p.y += dh;
                }
                p.gliding = true;
                p.glide_braking = false;
                p.slow_falling = false;
                p.crouching = false;
                p.sliding = false;
                p.facing = if p.vx > 0 {
                    1
                } else if p.vx < 0 {
                    -1
                } else {
                    dir
                };
            }
        }

        let forced_crawl =
            p.crouching && !p.sliding && p.on_ground && !b.has(Buttons::DOWN) && !can_stand;
        let allow_turn =
            !p.gliding && !p.sliding && (!p.crouching || !p.on_ground || p.vx == 0 || forced_crawl);
        if dir != 0 && allow_turn {
            if p.carrying.is_some() && dir != p.facing {
                p.carry_turn = CARRY_TURN_FRAMES;
            }
            p.facing = dir;
        }

        // Sprint momentum charges on the ground while holding run at full run speed,
        // carries through jumps, and resets when skidding.
        if p.on_ground {
            let skidding = !p.crouching && !p.sliding && dir != 0 && p.vx * dir < 0;
            if !p.crouching
                && !p.sliding
                && running
                && !skidding
                && dir != 0
                && p.vx.abs() >= f.run_max
            {
                p.sprint_charge = p
                    .sprint_charge
                    .saturating_add(1)
                    .min(f.sprint_charge_frames);
            } else if skidding || p.sliding {
                p.sprint_charge = 0;
            } else {
                p.sprint_charge = p.sprint_charge.saturating_sub(1);
            }
        }
        let sprinting = running && p.sprint_charge >= f.sprint_charge_frames;
        let flat_max = if sprinting {
            f.sprint_max
        } else if running {
            f.run_max
        } else {
            f.walk_max
        };
        let max = if p.on_ground
            && !p.sliding
            && !p.crouching
            && dir != 0
            && let Some(slope) = p.ground_slope
        {
            let down_dir = slope.downhill_dir();
            if dir == -down_dir {
                // Uphill: scale flat speed cap by slope grade percentage.
                let pct = if slope.is_steep() {
                    f.slope45_uphill_pct
                } else {
                    f.slope21_uphill_pct
                };
                flat_max * pct / 100
            } else if slope.is_steep() {
                // Downhill on 1:1 slope: gravity-assisted walking/running speeds.
                if sprinting {
                    f.sprint_max
                } else if running {
                    f.slope45_downhill_run_max
                } else {
                    f.slope45_downhill_walk_max
                }
            } else {
                flat_max
            }
        } else {
            flat_max
        };

        // Horizontal speed.
        if p.on_ground {
            if p.sliding {
                if let Some(slope) = p.ground_slope {
                    let down_dir = slope.downhill_dir();
                    p.facing = down_dir;
                    let accel = if slope.is_steep() {
                        f.slope45_slide_accel
                    } else {
                        f.slope21_slide_accel
                    };
                    p.vx = approach(p.vx, down_dir * f.slope_slide_max, accel);
                } else {
                    p.vx = approach(p.vx, 0, f.slope_slide_flat_decel);
                }
            } else if p.crouching {
                if forced_crawl && dir != 0 {
                    // Forced under a low ceiling with DOWN released: allow gentle escape crawl
                    // without abruptly killing faster crouch-slide momentum.
                    const CRAWL_MAX: i32 = 128; // 0.5 px/frame
                    const CRAWL_ACCEL: i32 = 16;
                    if p.vx * dir > CRAWL_MAX {
                        p.vx = approach(p.vx, dir * CRAWL_MAX, f.crouch_decel);
                    } else {
                        p.vx = approach(p.vx, dir * CRAWL_MAX, CRAWL_ACCEL);
                    }
                } else {
                    // Voluntary crouch-slide (or neutral under a low ceiling): coast smoothly to a stop.
                    p.vx = approach(p.vx, 0, f.crouch_decel);
                }
            } else if dir != 0 && p.vx * dir < 0 {
                p.vx += dir * f.skid_decel;
            } else if dir != 0 && p.vx * dir <= max {
                let accel = if sprinting && p.vx.abs() >= f.run_max {
                    f.sprint_accel
                } else if running
                    || p.ground_slope
                        .is_some_and(|s| s.is_steep() && dir == s.downhill_dir())
                {
                    f.run_accel
                } else {
                    f.walk_accel
                };
                p.vx = (p.vx + dir * accel).clamp(-max, max);
            } else if dir != 0 {
                p.vx = approach(p.vx, dir * max, f.release_decel);
            } else if let Some(slope) = p.ground_slope
                && slope.is_steep()
            {
                // On 1:1 steep slopes with neutral input, brake uphill speed quickly then gently
                // slip downhill at `slope45_neutral_slip_max`.
                let target = slope.downhill_dir() * f.slope45_neutral_slip_max;
                let step = if p.vx * slope.downhill_dir() < 0 {
                    f.release_decel
                } else {
                    f.slope45_neutral_accel
                };
                p.vx = approach(p.vx, target, step);
            } else {
                p.vx = approach(p.vx, 0, f.release_decel);
            }
        } else if p.gliding {
            // Moonwing Cloak horizontal glide (Progressive Lift):
            // builds successively faster in the steered direction; reversing direction brakes
            // smoothly in an air-brake stance until crossing zero and turning around; neutral
            // input while holding Jump+Run coasts with light drag.
            let abs_vx = p.vx.abs();
            if dir != 0 && p.vx * dir < 0 {
                p.glide_braking = true;
                p.vx = approach(p.vx, 0, f.glide_brake_decel);
                p.facing = if p.vx > 0 {
                    1
                } else if p.vx < 0 {
                    -1
                } else {
                    dir
                };
            } else if dir != 0 {
                p.glide_braking = false;
                p.facing = dir;
                let accel = f.glide_accel_min
                    + (f.glide_accel_max - f.glide_accel_min) * abs_vx.min(f.glide_max)
                        / f.glide_max.max(1);
                if p.vx * dir <= f.glide_max {
                    p.vx = approach(p.vx, dir * f.glide_max, accel);
                } else {
                    p.vx = approach(p.vx, dir * f.glide_max, f.glide_neutral_decel);
                }
            } else {
                p.glide_braking = false;
                p.vx = approach(p.vx, 0, f.glide_neutral_decel);
                if p.vx > 0 {
                    p.facing = 1;
                } else if p.vx < 0 {
                    p.facing = -1;
                }
            }
        } else if dir != 0 {
            if p.vx * dir < 0 {
                // Crisp midair braking when steering against current horizontal velocity.
                p.vx += dir * f.air_decel;
            } else if p.vx * dir < max {
                // In the air you can steer but never lose momentum above your top speed.
                p.vx = (p.vx + dir * f.air_accel).clamp(-max, max);
            }
        }

        // Jump, with a short input buffer and coyote time.
        if b.has(Buttons::JUMP) && !self.state.prev_buttons.has(Buttons::JUMP) {
            // +1 because the buffer also counts down on the frame of the press.
            p.buffer = f.buffer_frames.saturating_add(1);
        }
        if p.buffer > 0 && (p.on_ground || p.coyote > 0) {
            if p.sliding || p.gliding {
                let jump_can_stand = !box_hits_solid_any(
                    &self.level,
                    &solids,
                    p.x,
                    p.y - dh,
                    f.player_w * SUB,
                    f.player_h * SUB,
                );
                p.sliding = false;
                p.gliding = false;
                p.glide_braking = false;
                if jump_can_stand {
                    p.y -= dh;
                } else {
                    p.crouching = true;
                }
            }
            let speed_bonus = f.jump_run_bonus * p.vx.abs().min(f.sprint_max) / f.sprint_max.max(1);
            p.vy = -(f.jump_velocity + speed_bonus);
            p.buffer = 0;
            p.coyote = 0;
            p.on_ground = false;
            p.ground_slope = None;
            p.riding_platform = None;
            p.slow_falling = false;
            p.air_run_released = false;
        }

        // Gravity, Moonwing glide lift, or Moonwing slow-fall.
        let held = jump_held;
        if p.gliding {
            let speed = p.vx.abs().min(f.glide_max);
            let mut target_vy = f.glide_fall_slow
                - (f.glide_fall_slow - f.glide_fall_fast) * speed / f.glide_max.max(1);
            if p.glide_braking && p.vx.abs() > 200 {
                target_vy = target_vy * f.glide_brake_lift_pct / 100;
            }
            if p.vy < 0 {
                // While still rising after a midair trigger, use normal gravity so gliding never
                // grants extra jump height above a regular jump.
                let g = if held { f.gravity_held } else { f.gravity };
                p.vy = (p.vy + g).min(target_vy);
            } else {
                let v_step = if p.vy < target_vy {
                    f.glide_vy_down_accel
                } else {
                    f.glide_vy_up_accel
                };
                p.vy = approach(p.vy, target_vy, v_step);
            }
            p.slow_falling = false;
        } else if !p.on_ground && p.powerup == Powerup::Moonwing && held && p.vy > 0 {
            // Jump-hold while falling: upright Moonwing slow-fall parachute descent.
            p.slow_falling = true;
            if p.vy > f.slow_fall_max {
                p.vy = approach(p.vy, f.slow_fall_max, f.slow_fall_brake);
            } else {
                p.vy = (p.vy + f.gravity_held).min(f.slow_fall_max);
            }
        } else {
            p.slow_falling = false;
            let g = if held { f.gravity_held } else { f.gravity };
            let cap = if held { f.max_fall_held } else { f.max_fall };
            p.vy = (p.vy + g).min(cap);
        }

        let was_on_ground = p.on_ground;
        let prev_slope = p.ground_slope;
        let prev_riding = p.riding_platform;
        let (w, h) = (f.player_w * SUB, f.current_player_h(p.is_compact()) * SUB);
        let c = move_body(
            &self.level,
            &solids,
            platforms,
            &mut p.x,
            &mut p.y,
            w,
            h,
            &mut p.vx,
            &mut p.vy,
            was_on_ground,
            prev_slope,
            prev_riding,
        );
        p.on_ground = c.ground;
        p.ground_slope = if c.ground { c.slope } else { None };
        p.riding_platform = if c.ground { c.platform } else { None };
        if p.gliding && (c.left || c.right) && !p.on_ground {
            // Wall contact cleanly exits horizontal glide (keeping compact crouch if under a low ceiling).
            p.gliding = false;
            p.glide_braking = false;
            let wall_can_stand = !box_hits_solid_any(
                &self.level,
                &solids,
                p.x,
                p.y - dh,
                f.player_w * SUB,
                f.player_h * SUB,
            );
            if wall_can_stand {
                p.y -= dh;
            } else {
                p.crouching = true;
            }
        }
        if p.on_ground && !was_on_ground {
            // Immediate 0-frame crouch/slide/glide-exit transition on landing, keeping feet anchored.
            p.slow_falling = false;
            p.air_run_released = false;
            let was_gliding = p.gliding;
            p.gliding = false;
            p.glide_braking = false;
            if p.sliding {
                // Landing while sliding continues sliding smoothly onto slope or flat ground.
            } else if b.has(Buttons::DOWN) {
                if !p.crouching && !was_gliding {
                    p.y += dh;
                }
                p.crouching = true;
                if p.ground_slope.is_some() && p.carrying.is_none() {
                    p.crouching = false;
                    p.sliding = true;
                }
            } else if p.crouching || was_gliding {
                let landing_can_stand = !box_hits_solid_any(
                    &self.level,
                    &solids,
                    p.x,
                    p.y - dh,
                    f.player_w * SUB,
                    f.player_h * SUB,
                );
                if landing_can_stand {
                    p.y -= dh;
                    p.crouching = false;
                } else {
                    p.crouching = true;
                }
            }
        }
        p.coyote = if p.on_ground {
            f.coyote_frames
        } else {
            p.coyote.saturating_sub(1)
        };
        p.buffer = p.buffer.saturating_sub(1);
    }

    fn sync_carried(&mut self) {
        let Some(id) = self.state.player.carrying else {
            return;
        };
        let ph = self.player_h_sub();
        let Some(e) = self.state.entities.iter_mut().find(|e| e.id == id) else {
            self.state.player.carrying = None;
            return;
        };
        let def = &self.level.defs[&e.kind];
        let ew = e.w_override.unwrap_or(def.w) * SUB;
        let (x, y) = carry_pos(
            &self.state.player,
            self.feel.player_w * SUB,
            ph,
            ew,
            def.h * SUB,
            true,
        );
        e.x = x;
        e.y = y;
        e.vx = 0;
        e.vy = 0;
        e.on_ground = false;
        e.hit_wall_left = false;
        e.hit_wall_right = false;
        e.riding_platform = None;
    }

    fn step_carry(
        &mut self,
        buttons: Buttons,
        world: &Arc<dyn WorldQuery>,
        scripts: &dyn ScriptBackend,
    ) -> Vec<String> {
        let Some(id) = self.state.player.carrying else {
            return Vec::new();
        };
        let Some(idx) = self.state.entities.iter().position(|e| e.id == id) else {
            self.state.player.carrying = None;
            return Vec::new();
        };
        if buttons.has(Buttons::RUN) {
            self.sync_carried();
            self.state.player.carry_turn = self.state.player.carry_turn.saturating_sub(1);
            return Vec::new();
        }
        // Run button released: drop or kick the carried entity.
        let gentle = buttons.has(Buttons::DOWN);
        let (ew, eh, solid_entity) = {
            let e = &self.state.entities[idx];
            let def = &self.level.defs[&e.kind];
            (e.w_override.unwrap_or(def.w) * SUB, def.h * SUB, def.solid)
        };
        let solids = self.solid_entity_boxes(Some(id), false);
        let (rx, ry) = resolve_release_pos(
            &self.level,
            &solids,
            &self.state.player,
            self.feel.player_w * SUB,
            self.player_h_sub(),
            ew,
            eh,
            gentle,
            solid_entity,
        );
        self.state.player.carrying = None;
        self.state.player.carry_turn = 0;
        {
            let e = &mut self.state.entities[idx];
            e.x = rx;
            e.y = ry;
            e.vx = 0;
            e.vy = 0;
            e.on_ground = false;
            e.hit_wall_left = false;
            e.hit_wall_right = false;
            e.riding_platform = None;
            e.collects_coins = !gentle;
        }
        let mut emitted = Vec::new();
        self.run_hook(idx, &Hook::Release, world, scripts, &mut emitted);
        emitted
    }

    fn retain_entities(&mut self) {
        self.state
            .entities
            .retain(|e| !e.vars.contains_key(REMOVED));
        if let Some(id) = self.state.player.carrying
            && !self.state.entities.iter().any(|e| e.id == id)
        {
            self.state.player.carrying = None;
            self.state.player.carry_turn = 0;
        }
        if let Some(pid) = self.state.player.riding_platform
            && !self.state.entities.iter().any(|e| e.id == pid)
        {
            self.state.player.riding_platform = None;
        }
        let alive_platforms: Vec<u32> = self
            .state
            .entities
            .iter()
            .filter(|e| self.level.defs[&e.kind].platform)
            .map(|e| e.id)
            .collect();
        for e in &mut self.state.entities {
            if let Some(pid) = e.riding_platform
                && !alive_platforms.contains(&pid)
            {
                e.riding_platform = None;
            }
        }
    }

    fn step_entities(
        &mut self,
        incoming: &[String],
        platforms: &[PlatformBox],
        world: &Arc<dyn WorldQuery>,
        scripts: &dyn ScriptBackend,
        emitted: &mut Vec<String>,
    ) {
        for i in 0..self.state.entities.len() {
            if self.level.defs[&self.state.entities[i].kind].platform {
                continue;
            }
            for ev in incoming {
                self.run_hook(i, &Hook::Event(ev.clone()), world, scripts, emitted);
            }
            self.run_hook(i, &Hook::Tick, world, scripts, emitted);
            if self.state.entities[i].vars.contains_key(REMOVED) {
                continue;
            }
            if self.state.player.carrying == Some(self.state.entities[i].id) {
                self.sync_carried();
                continue;
            }
            let (id, w, h, gravity, g_accel, max_fall, harmful, tile_collide) = {
                let e = &self.state.entities[i];
                let def = &self.level.defs[&e.kind];
                (
                    e.id,
                    e.w_override.unwrap_or(def.w) * SUB,
                    def.h * SUB,
                    def.gravity,
                    def.gravity_accel.unwrap_or(self.feel.gravity),
                    def.max_fall.unwrap_or(self.feel.max_fall),
                    def.harmful,
                    def.tile_collide,
                )
            };
            if !tile_collide {
                let e = &mut self.state.entities[i];
                if gravity {
                    e.vy = (e.vy + g_accel).min(max_fall);
                }
                e.x += e.vx;
                e.y += e.vy;
                e.on_ground = false;
                e.hit_wall_left = false;
                e.hit_wall_right = false;
                e.riding_platform = None;
                if e.y > self.level.height_px() * SUB {
                    e.vars.insert(REMOVED.into(), 1);
                }
                continue;
            }
            // Harmful enemies stop/turn at resting solid blocks, while moving/thrown solid blocks
            // remain pass-through for enemies so they overlap and trigger `on_collide`.
            let solids = self.solid_entity_boxes(Some(id), harmful);
            let e = &mut self.state.entities[i];
            if gravity {
                e.vy = (e.vy + g_accel).min(max_fall);
            }
            let was_on_ground = e.on_ground;
            let prev_riding = e.riding_platform;
            let foot_x = e.x + w / 2;
            let foot_col = foot_x.div_euclid(TILE);
            let foot_row = (e.y + h - 1).div_euclid(TILE);
            let prev_slope = if was_on_ground && prev_riding.is_none() {
                let mut found = None;
                for r in (foot_row - 1)..=(foot_row + 1) {
                    self.level.for_each_surface_at(foot_col, r, |surf| {
                        if let FloorSurface::Slope { kind, .. } = surf {
                            found = Some(kind);
                        }
                    });
                }
                found
            } else {
                None
            };
            let c = move_body(
                &self.level,
                &solids,
                platforms,
                &mut e.x,
                &mut e.y,
                w,
                h,
                &mut e.vx,
                &mut e.vy,
                was_on_ground,
                prev_slope,
                prev_riding,
            );
            e.on_ground = c.ground;
            e.hit_wall_left = c.left;
            e.hit_wall_right = c.right;
            e.riding_platform = if c.ground { c.platform } else { None };
            if e.y > self.level.height_px() * SUB {
                e.vars.insert(REMOVED.into(), 1);
            }
        }
        self.retain_entities();
    }

    fn entity_view(&self, i: usize) -> EntityView {
        let e = &self.state.entities[i];
        let def = &self.level.defs[&e.kind];
        EntityView {
            id: e.id,
            kind: e.kind.clone(),
            x: e.x,
            y: e.y,
            w: e.w_override.unwrap_or(def.w),
            h: def.h,
            vx: e.vx,
            vy: e.vy,
            on_ground: e.on_ground,
            hit_wall_left: e.hit_wall_left,
            hit_wall_right: e.hit_wall_right,
            harmful: def.harmful,
            solid: def.solid,
            platform: def.platform,
            player_standing: self.state.player.riding_platform == Some(e.id),
            vars: e.vars.clone(),
        }
    }

    fn player_view(&self) -> PlayerView {
        let p = &self.state.player;
        PlayerView {
            x: p.x,
            y: p.y,
            w: self.feel.player_w,
            h: self.player_h_px(),
            vx: p.vx,
            vy: p.vy,
            facing: p.facing,
            holding_run: self.state.prev_buttons.has(Buttons::RUN),
            holding_up: self.state.prev_buttons.has(Buttons::UP),
            holding_down: self.state.prev_buttons.has(Buttons::DOWN),
            carrying: p.carrying.unwrap_or(0),
            powerup: p.powerup.as_str().to_string(),
        }
    }

    /// Apply enemy damage to the player. If a powerup is active, strips the powerup and grants
    /// brief invulnerability with a defensive hop instead of killing the player.
    fn hurt_player(&mut self, hazard_center_x: Option<i32>) {
        if self.state.status != Status::Playing || self.state.player.invuln > 0 {
            return;
        }
        if self.state.player.powerup.is_none() {
            self.state.status = Status::Dead;
            return;
        }
        let solids = self.solid_entity_boxes(None, false);
        let pw = self.feel.player_w * SUB;
        let dh = (self.feel.player_h - self.feel.player_crouch_h) * SUB;
        let was_gliding = self.state.player.gliding;
        self.state.player.powerup = Powerup::None;
        self.state.player.gliding = false;
        self.state.player.glide_braking = false;
        self.state.player.slow_falling = false;
        self.state.player.air_run_released = false;
        self.state.player.bow_cooldown = 0;
        if was_gliding && !self.state.player.crouching && !self.state.player.sliding {
            let can_stand = !box_hits_solid_any(
                &self.level,
                &solids,
                self.state.player.x,
                self.state.player.y - dh,
                pw,
                self.feel.player_h * SUB,
            );
            if can_stand {
                self.state.player.y -= dh;
            } else {
                self.state.player.crouching = true;
            }
        }
        let p = &mut self.state.player;
        p.invuln = self.feel.hurt_invuln_frames;
        let knock_dir = if let Some(hx) = hazard_center_x {
            let px_center = p.x + pw / 2;
            if px_center < hx { -1 } else { 1 }
        } else if p.facing >= 0 {
            -1
        } else {
            1
        };
        p.vx = knock_dir * self.feel.hurt_knockback_vx;
        p.vy = -self.feel.hurt_knockback_vy;
        p.on_ground = false;
        p.ground_slope = None;
        p.riding_platform = None;
        p.coyote = 0;
        p.sprint_charge = 0;
        self.sync_carried();
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_bounce_player(
        &mut self,
        me_idx: usize,
        prev_pbox: (i32, i32, i32, i32),
        buttons: Buttons,
        side_vx: i32,
        up_vy: i32,
        up_vy_held: i32,
        down_vy: i32,
    ) {
        let (me_id, bx, by, bw, bh) = {
            let e = &self.state.entities[me_idx];
            let def = &self.level.defs[&e.kind];
            (e.id, e.x, e.y, self.entity_w_sub(e), def.h * SUB)
        };
        let solids = self.solid_entity_boxes(Some(me_id), false);
        let pw = self.feel.player_w * SUB;
        let ph = self.player_h_sub();
        let (px0, py0, _, ph0) = prev_pbox;
        let px = self.state.player.x;
        let py = self.state.player.y;

        #[derive(Clone, Copy)]
        enum Face {
            Top,
            Bottom,
            Left,
            Right,
        }
        let face = if py0 + ph0 <= by {
            Face::Top
        } else if py0 >= by + bh {
            Face::Bottom
        } else if px0 + pw <= bx {
            Face::Left
        } else if px0 >= bx + bw {
            Face::Right
        } else {
            let ov_top = (py + ph - by).max(0);
            let ov_bottom = (by + bh - py).max(0);
            let ov_left = (px + pw - bx).max(0);
            let ov_right = (bx + bw - px).max(0);
            let min_v = ov_top.min(ov_bottom);
            let min_h = ov_left.min(ov_right);
            if min_v <= min_h {
                if ov_top <= ov_bottom {
                    Face::Top
                } else {
                    Face::Bottom
                }
            } else if ov_left <= ov_right {
                Face::Left
            } else {
                Face::Right
            }
        };

        let side_vx = side_vx.clamp(0, MAX_SPEED);
        let up_vy = up_vy.clamp(0, MAX_SPEED);
        let up_vy_held = up_vy_held.clamp(0, MAX_SPEED);
        let down_vy = down_vy.clamp(0, MAX_SPEED);

        // Exit slope-slide or horizontal glide cleanly (un-compacting only when ceiling allows).
        if self.state.player.sliding || self.state.player.gliding {
            let dh = (self.feel.player_h - self.feel.player_crouch_h) * SUB;
            let can_stand = !box_hits_solid_any(
                &self.level,
                &solids,
                self.state.player.x,
                self.state.player.y - dh,
                pw,
                self.feel.player_h * SUB,
            );
            self.state.player.sliding = false;
            self.state.player.gliding = false;
            self.state.player.glide_braking = false;
            self.state.player.slow_falling = false;
            if can_stand {
                self.state.player.y -= dh;
            } else {
                self.state.player.crouching = true;
            }
        }
        let ph = self.player_h_sub();
        let p = &mut self.state.player;
        match face {
            Face::Top => {
                let ny = by - ph;
                if !box_hits_solid_any(&self.level, &solids, p.x, ny, pw, ph) {
                    p.y = ny;
                }
                p.vy = if buttons.has(Buttons::JUMP) {
                    -up_vy_held
                } else {
                    -up_vy
                };
                p.on_ground = false;
                p.ground_slope = None;
                p.riding_platform = None;
                p.coyote = 0;
                p.buffer = 0;
            }
            Face::Bottom => {
                let ny = by + bh;
                if !box_hits_solid_any(&self.level, &solids, p.x, ny, pw, ph) {
                    p.y = ny;
                }
                p.vy = p.vy.max(down_vy);
                p.on_ground = false;
                p.ground_slope = None;
                p.riding_platform = None;
                p.coyote = 0;
            }
            Face::Left => {
                let nx = bx - pw;
                if !box_hits_solid_any(&self.level, &solids, nx, p.y, pw, ph) {
                    p.x = nx;
                }
                p.vx = -side_vx;
                if p.on_ground || p.vy >= 0 {
                    p.vy = -(up_vy / 2);
                }
                p.on_ground = false;
                p.ground_slope = None;
                p.riding_platform = None;
                p.coyote = 0;
                p.sprint_charge = 0;
            }
            Face::Right => {
                let nx = bx + bw;
                if !box_hits_solid_any(&self.level, &solids, nx, p.y, pw, ph) {
                    p.x = nx;
                }
                p.vx = side_vx;
                if p.on_ground || p.vy >= 0 {
                    p.vy = -(up_vy / 2);
                }
                p.on_ground = false;
                p.ground_slope = None;
                p.riding_platform = None;
                p.coyote = 0;
                p.sprint_charge = 0;
            }
        }
        self.sync_carried();
    }

    /// Apply commands returned by a script hook. Returns `true` if `Command::NoBounce` was issued.
    fn apply_commands(
        &mut self,
        me_idx: usize,
        other_idx: Option<usize>,
        bounce_ctx: Option<((i32, i32, i32, i32), Buttons)>,
        cmds: Vec<Command>,
        emitted: &mut Vec<String>,
    ) -> bool {
        let mut picked_up = false;
        let mut no_bounce = false;
        for cmd in cmds {
            match cmd {
                Command::SetVx(v) => {
                    self.state.entities[me_idx].vx = v.clamp(-MAX_SPEED, MAX_SPEED);
                }
                Command::SetVy(v) => {
                    self.state.entities[me_idx].vy = v.clamp(-MAX_SPEED, MAX_SPEED);
                }
                Command::SetVar(k, v) => {
                    self.state.entities[me_idx].vars.insert(k, v);
                }
                Command::Emit(ev) => emitted.push(ev),
                Command::Remove => {
                    self.state.entities[me_idx].vars.insert(REMOVED.into(), 1);
                }
                Command::RemoveOther => {
                    if let Some(oi) = other_idx {
                        self.state.entities[oi].vars.insert(REMOVED.into(), 1);
                    }
                }
                Command::HurtPlayer => {
                    let e = &self.state.entities[me_idx];
                    let hx = e.x + self.entity_w_sub(e) / 2;
                    self.hurt_player(Some(hx));
                }
                Command::Carry => {
                    if self.state.player.carrying.is_none() {
                        self.state.player.carrying = Some(self.state.entities[me_idx].id);
                        self.state.entities[me_idx].collects_coins = false;
                        picked_up = true;
                    }
                }
                Command::NoBounce => {
                    no_bounce = true;
                }
                Command::SetCollectCoins(flag) => {
                    self.state.entities[me_idx].collects_coins = flag;
                }
                Command::WinExit(exit) => {
                    if self.state.status == Status::Playing {
                        self.state.status = Status::Won;
                        let name = if exit.is_empty() {
                            EXIT_NORMAL.to_string()
                        } else {
                            exit
                        };
                        self.state.won_exit = Some(name);
                    }
                }
                Command::BouncePlayer {
                    side_vx,
                    up_vy,
                    up_vy_held,
                    down_vy,
                } => {
                    let (prev_pbox, buttons) = bounce_ctx.unwrap_or_else(|| {
                        (
                            (
                                self.state.player.x,
                                self.state.player.y,
                                self.feel.player_w * SUB,
                                self.player_h_sub(),
                            ),
                            self.state.prev_buttons,
                        )
                    });
                    self.apply_bounce_player(
                        me_idx, prev_pbox, buttons, side_vx, up_vy, up_vy_held, down_vy,
                    );
                }
                Command::GrantPowerup(name) => {
                    if let Some(pw) = Powerup::from_name(&name)
                        && self.state.player.powerup != pw
                    {
                        let was_gliding = self.state.player.gliding;
                        self.state.player.powerup = pw;
                        self.state.player.gliding = false;
                        self.state.player.glide_braking = false;
                        self.state.player.slow_falling = false;
                        self.state.player.air_run_released = false;
                        self.state.player.bow_cooldown = 0;
                        if was_gliding && !self.state.player.crouching && !self.state.player.sliding
                        {
                            let solids = self.solid_entity_boxes(None, false);
                            let pw_sub = self.feel.player_w * SUB;
                            let dh = (self.feel.player_h - self.feel.player_crouch_h) * SUB;
                            let can_stand = !box_hits_solid_any(
                                &self.level,
                                &solids,
                                self.state.player.x,
                                self.state.player.y - dh,
                                pw_sub,
                                self.feel.player_h * SUB,
                            );
                            if can_stand {
                                self.state.player.y -= dh;
                            } else {
                                self.state.player.crouching = true;
                            }
                        }
                    }
                }
            }
        }
        if picked_up {
            self.state.player.carry_turn = 0;
            self.sync_carried();
        }
        no_bounce
    }

    fn push_script_error(&mut self, i: usize, script_id: &str, hook: &Hook, msg: &str) {
        let entity_id = self.state.entities[i].id;
        let errors = &mut self.state.script_errors;
        errors.push(format!(
            "frame {} entity {} ({}) {}: {msg}",
            self.state.frame,
            entity_id,
            script_id,
            hook.handler_name()
        ));
        if errors.len() > MAX_SCRIPT_ERRORS {
            errors.remove(0);
        }
    }

    /// Run a script hook. Returns `true` if the hook issued `Command::NoBounce`.
    fn run_hook(
        &mut self,
        i: usize,
        hook: &Hook,
        world: &Arc<dyn WorldQuery>,
        scripts: &dyn ScriptBackend,
        emitted: &mut Vec<String>,
    ) -> bool {
        self.run_hook_with_ctx(i, hook, None, world, scripts, emitted)
    }

    fn run_hook_with_ctx(
        &mut self,
        i: usize,
        hook: &Hook,
        bounce_ctx: Option<((i32, i32, i32, i32), Buttons)>,
        world: &Arc<dyn WorldQuery>,
        scripts: &dyn ScriptBackend,
        emitted: &mut Vec<String>,
    ) -> bool {
        if self.state.entities[i].vars.contains_key(REMOVED) {
            return false;
        }
        let script_id = self.level.defs[&self.state.entities[i].kind].script.clone();
        let input = HookInput {
            frame: self.state.frame,
            seed: self.state.seed,
            me: self.entity_view(i),
            player: self.player_view(),
            other: None,
        };
        match scripts.call(&script_id, hook, &input, world.clone()) {
            Ok(cmds) => self.apply_commands(i, None, bounce_ctx, cmds, emitted),
            Err(msg) => {
                self.push_script_error(i, &script_id, hook, &msg);
                false
            }
        }
    }

    fn interact_entities(&mut self, world: &Arc<dyn WorldQuery>, scripts: &dyn ScriptBackend) {
        struct ActiveEntity {
            rect: (i32, i32, i32, i32),
            script: String,
            has_collide: bool,
        }

        if self.state.entities.len() < 2 {
            return;
        }
        let active: Vec<Option<ActiveEntity>> = self
            .state
            .entities
            .iter()
            .map(|e| {
                if e.vars.contains_key(REMOVED) {
                    return None;
                }
                let def = &self.level.defs[&e.kind];
                Some(ActiveEntity {
                    rect: (e.x, e.y, self.entity_w_sub(e), def.h * SUB),
                    has_collide: scripts.has_handler(&def.script, &Hook::Collide),
                    script: def.script.clone(),
                })
            })
            .collect();

        // Snapshot both sides of every overlapping pair before applying any commands,
        // so mutual collisions (such as two moving shells) are symmetric and order-independent.
        let mut calls: Vec<(usize, usize, String, HookInput)> = Vec::new();
        let player = self.player_view();
        for (i, slot_i) in active.iter().enumerate() {
            let Some(a) = slot_i else {
                continue;
            };
            for (j, slot_j) in active.iter().enumerate().skip(i + 1) {
                let Some(b) = slot_j else {
                    continue;
                };
                if (!a.has_collide && !b.has_collide) || !overlaps(a.rect, b.rect) {
                    continue;
                }
                let view_i = self.entity_view(i);
                let view_j = self.entity_view(j);
                if a.has_collide {
                    calls.push((
                        i,
                        j,
                        a.script.clone(),
                        HookInput {
                            frame: self.state.frame,
                            seed: self.state.seed,
                            me: view_i.clone(),
                            player: player.clone(),
                            other: Some(view_j.clone()),
                        },
                    ));
                }
                if b.has_collide {
                    calls.push((
                        j,
                        i,
                        b.script.clone(),
                        HookInput {
                            frame: self.state.frame,
                            seed: self.state.seed,
                            me: view_j,
                            player: player.clone(),
                            other: Some(view_i),
                        },
                    ));
                }
            }
        }
        if calls.is_empty() {
            return;
        }

        let mut results = Vec::with_capacity(calls.len());
        for (me_idx, other_idx, script_id, input) in calls {
            let res = scripts.call(&script_id, &Hook::Collide, &input, world.clone());
            results.push((me_idx, other_idx, script_id, res));
        }

        let mut emitted = Vec::new();
        for (me_idx, other_idx, script_id, res) in results {
            match res {
                Ok(cmds) => {
                    self.apply_commands(me_idx, Some(other_idx), None, cmds, &mut emitted);
                }
                Err(msg) => self.push_script_error(me_idx, &script_id, &Hook::Collide, &msg),
            }
        }
        if !emitted.is_empty() {
            self.state.pending_events.extend(emitted);
        }
        self.retain_entities();
    }

    /// Tick Starlight Bow cooldown and spawn a straight-shooting Starlight Arrow on Run tap.
    fn step_bow(&mut self, buttons: Buttons, prev_buttons: Buttons) {
        let p = &mut self.state.player;
        if p.powerup != Powerup::StarlightBow {
            p.bow_cooldown = 0;
            return;
        }
        if p.bow_cooldown > 0 {
            p.bow_cooldown -= 1;
        }
        let run_tapped = buttons.has(Buttons::RUN) && !prev_buttons.has(Buttons::RUN);
        if self.state.status != Status::Playing
            || !run_tapped
            || p.bow_cooldown > 0
            || p.carrying.is_some()
            || p.sliding
        {
            return;
        }
        let facing = if p.facing < 0 { -1 } else { 1 };
        let pw = self.feel.player_w * SUB;
        let aw = ARROW_W_PX * SUB;
        let ax = if facing > 0 {
            p.x + pw - 2 * SUB
        } else {
            p.x - aw + 2 * SUB
        };
        // Aligns vertically with Luna's bow hand and squarely strikes all ground enemies
        // (walkers, hoppers, rollers) both while standing and crouching.
        let ay = if p.crouching {
            p.y + 6 * SUB
        } else {
            p.y + 13 * SUB
        };
        let next_id = self.state.next_arrow_id.saturating_add(1);
        self.state.next_arrow_id = next_id;
        self.state.arrows.push(StarlightArrow {
            id: next_id,
            x: ax,
            y: ay,
            vx: facing * self.feel.bow_arrow_speed,
            facing,
            life: self.feel.bow_arrow_lifetime,
        });
        p.bow_cooldown = self.feel.bow_cooldown_frames;
    }

    /// Advance active Starlight Arrows straight horizontally, defeating harmful enemies,
    /// collecting overlapping coins, and stopping cleanly on solid tiles, solid slopes, or solid
    /// entities (e.g. stones).
    fn step_arrows(&mut self) {
        if self.state.arrows.is_empty() {
            return;
        }
        let aw = ARROW_W_PX * SUB;
        let ah = ARROW_H_PX * SUB;
        let max_x = self.level.width_px() * SUB;
        let carrying = self.state.player.carrying;
        let solid_entities = self.solid_entity_boxes(None, false);
        let arrows = std::mem::take(&mut self.state.arrows);
        let mut kept = Vec::with_capacity(arrows.len());
        let mut defeated_any = false;

        for mut arrow in arrows {
            if arrow.life == 0 {
                continue;
            }
            arrow.life -= 1;

            // Sub-step horizontal travel in <= 4px increments so fast arrows never tunnel through
            // narrow walls or enemies.
            let total_dx = arrow.vx;
            let max_step = 4 * SUB;
            let steps = ((total_dx.abs() + max_step - 1) / max_step).max(1);
            let mut moved = 0;
            let mut consumed = false;

            for step_i in 0..=steps {
                if step_i > 0 {
                    let target = (total_dx * step_i) / steps;
                    arrow.x += target - moved;
                    moved = target;
                }
                if arrow.x + aw < 0 || arrow.x > max_x {
                    consumed = true;
                    break;
                }
                let abox = (arrow.x, arrow.y, aw, ah);

                // 1. Defeat the first overlapping harmful non-solid enemy.
                for e in &mut self.state.entities {
                    if carrying == Some(e.id) || e.vars.contains_key(REMOVED) {
                        continue;
                    }
                    let def = &self.level.defs[&e.kind];
                    if !def.harmful || def.solid {
                        continue;
                    }
                    let ew = e.w_override.unwrap_or(def.w) * SUB;
                    let ebox = (e.x, e.y, ew, def.h * SUB);
                    if overlaps(abox, ebox) {
                        e.vars.insert(REMOVED.into(), 1);
                        defeated_any = true;
                        consumed = true;
                        break;
                    }
                }
                if consumed {
                    break;
                }

                // 2. Stop on solid tiles, solid entities (stones), or the solid half of slopes.
                if box_hits_solid_any(&self.level, &solid_entities, abox.0, abox.1, abox.2, abox.3)
                    || arrow_hits_solid_slope(&self.level, arrow.x, arrow.y, aw, ah, arrow.facing)
                {
                    consumed = true;
                    break;
                }

                // 3. Collect any overlapping coins or Moon Coins without stopping the arrow.
                self.collect_coins_overlapping(&[abox]);
            }

            if !consumed && arrow.life > 0 {
                kept.push(arrow);
            }
        }

        self.state.arrows = kept;
        if defeated_any {
            self.retain_entities();
        }
    }

    fn interact(
        &mut self,
        b: Buttons,
        prev_pbox: (i32, i32, i32, i32),
        world: &Arc<dyn WorldQuery>,
        scripts: &dyn ScriptBackend,
    ) {
        let prev_bottom = prev_pbox.1 + prev_pbox.3;
        let mut pbox = (
            self.state.player.x,
            self.state.player.y,
            self.feel.player_w * SUB,
            self.player_h_sub(),
        );
        let mut stomped = false;
        let mut should_bounce = false;
        let mut emitted = Vec::new();
        for i in 0..self.state.entities.len() {
            if self.state.player.carrying == Some(self.state.entities[i].id) {
                continue;
            }
            let (ebox, stompable, harmful, solid, script_id) = {
                let e = &self.state.entities[i];
                let def = &self.level.defs[&e.kind];
                (
                    (e.x, e.y, self.entity_w_sub(e), def.h * SUB),
                    def.stompable,
                    def.harmful,
                    def.solid,
                    def.script.clone(),
                )
            };
            // Solid entities stop the player flush on horizontal contact, so include flush side
            // contact (strict vertical overlap, closed horizontal contact) for grab/touch hooks
            // without triggering while standing on top.
            let touched = overlaps(pbox, ebox)
                || (solid
                    && pbox.1 < ebox.1 + ebox.3
                    && ebox.1 < pbox.1 + pbox.3
                    && pbox.0 <= ebox.0 + ebox.2
                    && ebox.0 <= pbox.0 + pbox.2);
            if !touched {
                continue;
            }
            // Butt-sliding down a slope (or carrying slide momentum onto flat ground) defeats
            // harmful enemies on contact without hurting the player.
            if self.state.player.sliding && harmful && !solid {
                self.state.entities[i].vars.insert(REMOVED.into(), 1);
                continue;
            }
            // A stomp: falling, and the player's feet were above the enemy's upper half.
            if stompable && self.state.player.vy > 0 && prev_bottom <= ebox.1 + ebox.3 / 2 {
                let no_bounce = if scripts.has_handler(&script_id, &Hook::Stomp) {
                    let nb = self.run_hook_with_ctx(
                        i,
                        &Hook::Stomp,
                        Some((prev_pbox, b)),
                        world,
                        scripts,
                        &mut emitted,
                    );
                    if self.state.status != Status::Playing {
                        break;
                    }
                    nb
                } else {
                    self.state.entities[i].vars.insert(REMOVED.into(), 1);
                    false
                };
                stomped = true;
                if !no_bounce {
                    should_bounce = true;
                }
            } else if !stomped {
                if scripts.has_handler(&script_id, &Hook::Touch) {
                    self.run_hook_with_ctx(
                        i,
                        &Hook::Touch,
                        Some((prev_pbox, b)),
                        world,
                        scripts,
                        &mut emitted,
                    );
                    if self.state.status != Status::Playing {
                        break;
                    }
                    // Refresh player box in case Touch displaced/bounced the player.
                    pbox = (
                        self.state.player.x,
                        self.state.player.y,
                        self.feel.player_w * SUB,
                        self.player_h_sub(),
                    );
                } else if harmful {
                    let hx = ebox.0 + ebox.2 / 2;
                    self.hurt_player(Some(hx));
                    if self.state.status != Status::Playing {
                        break;
                    }
                    // Refresh player box in case damage knockback displaced the player.
                    pbox = (
                        self.state.player.x,
                        self.state.player.y,
                        self.feel.player_w * SUB,
                        self.player_h_sub(),
                    );
                }
            }
        }
        if !emitted.is_empty() {
            self.state.pending_events.extend(emitted);
        }
        if self.state.status != Status::Playing {
            return;
        }
        if should_bounce {
            self.state.player.vy = if b.has(Buttons::JUMP) {
                -self.feel.stomp_bounce_held
            } else {
                -self.feel.stomp_bounce
            };
        }
        self.retain_entities();
    }

    fn collect_coins(&mut self) {
        if self.level.coins.is_empty() || self.state.status != Status::Playing {
            return;
        }
        let p = &self.state.player;
        let carrying = p.carrying;
        let mut collectors = Vec::with_capacity(1 + self.state.entities.len());
        collectors.push((p.x, p.y, self.feel.player_w * SUB, self.player_h_sub()));
        for e in &self.state.entities {
            if !e.collects_coins || carrying == Some(e.id) || e.vars.contains_key(REMOVED) {
                continue;
            }
            let def = &self.level.defs[&e.kind];
            collectors.push((e.x, e.y, self.entity_w_sub(e), def.h * SUB));
        }
        self.collect_coins_overlapping(&collectors);
    }

    fn collect_coins_overlapping(&mut self, collectors: &[(i32, i32, i32, i32)]) {
        if self.level.coins.is_empty() || self.state.status != Status::Playing {
            return;
        }
        for (idx, coin) in self.level.coins.iter().enumerate() {
            if self.state.is_coin_collected(idx) {
                continue;
            }
            let cbox = Level::coin_box(coin);
            if collectors.iter().any(|&box_| overlaps(box_, cbox)) {
                self.state.mark_coin_collected(idx);
                match coin.kind {
                    CoinKind::Coin => self.state.coins = self.state.coins.saturating_add(1),
                    CoinKind::MoonCoin => {
                        self.state.moon_coins = self.state.moon_coins.saturating_add(1);
                    }
                }
            }
        }
    }

    fn check_status(&mut self) {
        let f = &*self.feel;
        let p = &self.state.player;
        if self.state.status != Status::Playing {
            return;
        }
        if p.y > self.level.height_px() * SUB {
            self.state.status = Status::Dead;
            return;
        }
        let (w, h) = (f.player_w * SUB, f.current_player_h(p.is_compact()) * SUB);
        let cols = p.x.div_euclid(TILE)..=(p.x + w - 1).div_euclid(TILE);
        let rows = p.y.div_euclid(TILE)..=(p.y + h - 1).div_euclid(TILE);
        for c in cols {
            for r in rows.clone() {
                match self.level.tile(c, r) {
                    Tile::Goal => {
                        self.state.status = Status::Won;
                        self.state.won_exit = Some(EXIT_NORMAL.to_string());
                        return;
                    }
                    Tile::SecretGoal => {
                        self.state.status = Status::Won;
                        self.state.won_exit = Some(EXIT_SECRET.to_string());
                        return;
                    }
                    _ => {}
                }
            }
        }
    }

    fn initial_camera(&self) -> (i32, i32) {
        let f = &*self.feel;
        let p = &self.state.player;
        let cx = p.x + f.player_w * SUB / 2 + self.state.cam_dir * f.camera_lead * SUB
            - SCREEN_W * SUB / 2;
        let feet_y = p.y + f.current_player_h(p.is_compact()) * SUB;
        let cy = feet_y - f.camera_vert_top * SUB;
        let max_x = ((self.level.width_px() - SCREEN_W) * SUB).max(0);
        let max_y = ((self.level.height_px() - SCREEN_H) * SUB).max(0);
        (cx.clamp(0, max_x), cy.clamp(0, max_y))
    }

    fn step_camera(&mut self) {
        let f = &*self.feel;
        let p = &self.state.player;
        let max_x = ((self.level.width_px() - SCREEN_W) * SUB).max(0);
        let max_y = ((self.level.height_px() - SCREEN_H) * SUB).max(0);

        let px = p.x + f.player_w * SUB / 2;
        let center_x = self.state.cam_x + SCREEN_W * SUB / 2;
        let offset_x = px - center_x;
        let dz_x = f.camera_deadzone * SUB;
        let lead = f.camera_lead * SUB;

        // Flip horizontal follow direction only after the player crosses the opposite deadzone edge,
        // avoiding camera jolts during skids and brief turnarounds.
        if self.state.cam_dir >= 0 && offset_x <= -dz_x && self.state.cam_x > 0 {
            self.state.cam_dir = -1;
        } else if self.state.cam_dir < 0 && offset_x >= dz_x && self.state.cam_x < max_x {
            self.state.cam_dir = 1;
        }

        let desired_x = px + self.state.cam_dir * lead - SCREEN_W * SUB / 2;
        let tx = if self.state.cam_dir >= 0 {
            desired_x.max(self.state.cam_x)
        } else {
            desired_x.min(self.state.cam_x)
        }
        .clamp(0, max_x);

        self.state.cam_x = approach(self.state.cam_x, tx, f.camera_speed);

        // Vertical follow:
        // - Anchor to feet so crouching, gliding, or slope-sliding never jiggles cam_y.
        // - Feet rest comfortably inside [camera_vert_top, camera_vert_bottom]; normal jumps stay calm.
        // - Landing above `camera_vert_top` latches a steady upward catch-up pan (`camera_vert_up_speed`)
        //   that continues smoothly even across bunny-hops until feet re-enter the resting band.
        // - Falling or descending below `camera_vert_bottom` tracks downward 1:1 immediately to preserve
        //   sightline below the player, stopping cleanly on landing with zero snap-back.
        // - Extreme airborne upward launches (e.g. spring bouncers) that rise above `camera_vert_air_top`
        //   push `cam_y` upward just enough to keep the player visible inside the viewport.
        let feet_y = p.y + f.current_player_h(p.is_compact()) * SUB;
        let top_band = f.camera_vert_top * SUB;
        let bottom_band = f.camera_vert_bottom * SUB;
        let air_top = f.camera_vert_air_top * SUB;
        let screen_feet_y = feet_y - self.state.cam_y;

        if p.on_ground && screen_feet_y < top_band {
            self.state.cam_v_catchup = true;
        }

        let mut next_cam_y = self.state.cam_y;
        if screen_feet_y > bottom_band {
            self.state.cam_v_catchup = false;
            next_cam_y = (feet_y - bottom_band).clamp(0, max_y);
        } else if self.state.cam_v_catchup {
            let target_y = (feet_y - top_band).clamp(0, max_y);
            if target_y < next_cam_y {
                next_cam_y = approach(next_cam_y, target_y, f.camera_vert_up_speed);
            }
            if feet_y - next_cam_y >= top_band || next_cam_y <= 0 {
                self.state.cam_v_catchup = false;
            }
        }

        if feet_y - next_cam_y < air_top {
            next_cam_y = (feet_y - air_top).clamp(0, max_y);
        }

        self.state.cam_y = next_cam_y;
    }
}

/// Internal marker var for entities removed this frame.
const REMOVED: &str = "__removed";
/// Velocity cap for script-set speeds: below one tile per frame keeps collision exact.
const MAX_SPEED: i32 = TILE - 1;
