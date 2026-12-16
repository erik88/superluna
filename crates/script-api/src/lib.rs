//! The boundary between the simulation and any scripting language.
//!
//! Rules every backend must follow (see the project plan):
//! 1. Scripts only provide handlers (`on_spawn`, `on_tick`, `on_stomp`, `on_touch`, `on_release`,
//!    `on_collide`, `on_event`); they never call each other.
//! 2. Handlers receive a read-only [`HookInput`] and return [`Command`]s. The core applies them in a
//!    fixed order, so the language that produced them does not matter.
//! 3. Persistent script state lives in engine-owned `vars`, never in interpreter globals.
//! 4. Backends must be deterministic: no clock, no unseeded randomness, no order-dependent iteration.
//!
//! Units: positions and velocities are integers in sub-pixels ([`SUB`] per pixel).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Sub-pixel units per pixel.
pub const SUB: i32 = 256;
/// Tile size in pixels.
pub const TILE_PX: i32 = 16;

/// Which handler is being invoked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hook {
    Spawn,
    Tick,
    /// Player stomped this entity from above.
    Stomp,
    /// Player touched this entity without stomping it.
    Touch,
    /// Player released this entity after carrying it.
    Release,
    /// Another entity overlapped this entity.
    Collide,
    /// An event emitted (by any entity) during the previous frame.
    Event(String),
}

impl Hook {
    pub fn handler_name(&self) -> &'static str {
        match self {
            Hook::Spawn => "on_spawn",
            Hook::Tick => "on_tick",
            Hook::Stomp => "on_stomp",
            Hook::Touch => "on_touch",
            Hook::Release => "on_release",
            Hook::Collide => "on_collide",
            Hook::Event(_) => "on_event",
        }
    }
}

/// Read-only view of the entity running the script.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityView {
    pub id: u32,
    pub kind: String,
    /// Top-left corner, sub-pixels.
    pub x: i32,
    pub y: i32,
    /// Hitbox size, pixels.
    pub w: i32,
    pub h: i32,
    pub vx: i32,
    pub vy: i32,
    pub on_ground: bool,
    pub hit_wall_left: bool,
    pub hit_wall_right: bool,
    pub harmful: bool,
    #[serde(default)]
    pub solid: bool,
    #[serde(default)]
    pub platform: bool,
    #[serde(default)]
    pub player_standing: bool,
    pub vars: BTreeMap<String, i64>,
}

/// Read-only view of the player.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerView {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub vx: i32,
    pub vy: i32,
    /// -1 left, 1 right.
    pub facing: i32,
    pub holding_run: bool,
    pub holding_up: bool,
    pub holding_down: bool,
    /// Entity id currently carried by the player, or 0 if none.
    pub carrying: u32,
    /// Active powerup id (empty string if none, e.g. `"moonwing"`).
    #[serde(default)]
    pub powerup: String,
}

/// Everything a handler may read.
#[derive(Clone, Debug)]
pub struct HookInput {
    pub frame: u64,
    pub seed: u64,
    pub me: EntityView,
    pub player: PlayerView,
    /// For [`Hook::Collide`], the other entity overlapping `me`.
    pub other: Option<EntityView>,
}

/// Queries against the static level geometry (pixel coordinates) and per-instance paths.
pub trait WorldQuery: Send + Sync {
    /// A fully solid tile covers this pixel.
    fn solid_at(&self, px: i32, py: i32) -> bool;
    /// Something can be stood on at this pixel (solid or a jump-through platform).
    fn floor_at(&self, px: i32, py: i32) -> bool;
    /// Total arc length in sub-pixels of the path assigned to `entity_id` (0 if none).
    fn path_len(&self, _entity_id: u32) -> i32 {
        0
    }
    /// Traversal mode of `entity_id`'s path: 0 = ping-pong, 1 = loop, 2 = once.
    fn path_mode(&self, _entity_id: u32) -> i32 {
        0
    }
    /// Configured path speed in sub-pixels per frame (0 if unspecified).
    fn path_speed(&self, _entity_id: u32) -> i32 {
        0
    }
    /// Configured pause frames at endpoints for `entity_id`'s path.
    fn path_pause(&self, _entity_id: u32) -> i32 {
        0
    }
    /// Configured initial phase offset in sub-pixels for `entity_id`'s path.
    fn path_phase(&self, _entity_id: u32) -> i32 {
        0
    }
    /// Sample `entity_id`'s assigned path at `dist_sub` sub-pixels, returning `(x_sub, y_sub)`.
    fn path_sample(&self, _entity_id: u32, _dist_sub: i32) -> Option<(i32, i32)> {
        None
    }
}

/// Everything a handler may ask the core to do. Applied in the order returned.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    SetVx(i32),
    SetVy(i32),
    SetVar(String, i64),
    /// Broadcast an event to every entity's `on_event` next frame.
    Emit(String),
    /// Remove this entity from the level.
    Remove,
    /// Remove the other entity involved in [`Hook::Collide`] (ignored in other hooks).
    RemoveOther,
    /// Damage the player.
    HurtPlayer,
    /// Have the player pick up and carry this entity (ignored if already carrying one).
    Carry,
    /// Suppress the automatic player bounce during [`Hook::Stomp`] (ignored in other hooks).
    NoBounce,
    /// Toggle whether this entity collects coins for the player on overlap (e.g. while thrown or kicked).
    SetCollectCoins(bool),
    /// Complete the level through a named exit (e.g. `"normal"` or `"secret"`).
    WinExit(String),
    /// Bounce the player cleanly away from this entity's contacted face.
    BouncePlayer {
        side_vx: i32,
        up_vy: i32,
        up_vy_held: i32,
        down_vy: i32,
    },
    /// Grant the player a named powerup (e.g. `"moonwing"`).
    GrantPowerup(String),
}

/// A scripting language implementation.
///
/// Implementations hold only compiled code, never game state, so they can be shared and the
/// simulation stays fully serializable.
pub trait ScriptBackend {
    /// Whether `script_id` defines a handler for `hook`. Used for interaction hooks (`on_stomp`,
    /// `on_touch`) that fall back to default engine behavior when omitted.
    fn has_handler(&self, _script_id: &str, _hook: &Hook) -> bool {
        false
    }

    /// Run `hook` for the script `script_id`. A missing handler is not an error: return no commands.
    fn call(
        &self,
        script_id: &str,
        hook: &Hook,
        input: &HookInput,
        world: Arc<dyn WorldQuery>,
    ) -> Result<Vec<Command>, String>;
}

/// A backend that runs no scripts. Useful for physics-only tests.
pub struct NoScripts;

impl ScriptBackend for NoScripts {
    fn call(
        &self,
        _: &str,
        _: &Hook,
        _: &HookInput,
        _: Arc<dyn WorldQuery>,
    ) -> Result<Vec<Command>, String> {
        Ok(Vec::new())
    }
}

/// Deterministic random number for scripts: a pure function of its inputs (splitmix64).
pub fn det_rand(seed: u64, frame: u64, entity: u32, counter: u64) -> u64 {
    let mut z = seed
        ^ frame.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (u64::from(entity)).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ counter.wrapping_mul(0x1656_67B1_9E37_79F9);
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
