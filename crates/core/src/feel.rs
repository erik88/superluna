use serde::{Deserialize, Serialize};

/// The feel spec: every number that shapes how the player moves.
///
/// Speeds are sub-pixels per frame, accelerations sub-pixels per frame per frame, at 60 frames per
/// second. Values live in `content/feel.ron` and are tuned to meet the design targets in
/// `content/feel_targets.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feel {
    pub walk_max: i32,
    pub run_max: i32,
    /// Top speed after building sprint momentum at full run speed.
    pub sprint_max: i32,
    pub walk_accel: i32,
    pub run_accel: i32,
    /// Acceleration from `run_max` to `sprint_max` once sprint momentum is charged.
    pub sprint_accel: i32,
    /// Frames at full run speed required to engage sprint momentum.
    pub sprint_charge_frames: u8,
    pub air_accel: i32,
    /// Deceleration when steering against current horizontal velocity in midair.
    pub air_decel: i32,
    /// Slowing down with no direction held (on the ground), or above the current top speed.
    pub release_decel: i32,
    /// Ground slide deceleration while crouching.
    #[serde(default = "default_crouch_decel")]
    pub crouch_decel: i32,
    /// Pressing against your current direction on the ground.
    pub skid_decel: i32,
    /// Gravity while jump is held (lighter while rising and falling).
    pub gravity_held: i32,
    pub gravity: i32,
    /// Terminal fall speed while jump is held, sub-pixels per frame.
    pub max_fall_held: i32,
    pub max_fall: i32,
    pub jump_velocity: i32,
    /// Extra jump velocity at full sprint speed, scaled linearly with horizontal speed.
    pub jump_run_bonus: i32,
    /// Frames after leaving a ledge during which a jump still works.
    pub coyote_frames: u8,
    /// Frames a jump press is remembered before landing.
    pub buffer_frames: u8,
    /// Upward velocity when stomping an enemy without holding jump.
    pub stomp_bounce: i32,
    /// Upward velocity when stomping an enemy while holding jump.
    pub stomp_bounce_held: i32,
    /// Player hitbox in pixels.
    pub player_w: i32,
    pub player_h: i32,
    /// Player hitbox height while crouching, in pixels (fits under 1-tile gaps).
    #[serde(default = "default_player_crouch_h")]
    pub player_crouch_h: i32,
    /// How far ahead of the player the camera looks, pixels.
    pub camera_lead: i32,
    /// Half-width of the horizontal turnaround deadzone around screen center, pixels.
    pub camera_deadzone: i32,
    /// Max camera movement per frame, sub-pixels.
    pub camera_speed: i32,
}

fn default_player_crouch_h() -> i32 {
    14
}

fn default_crouch_decel() -> i32 {
    16
}

impl Feel {
    pub fn from_ron(s: &str) -> Result<Feel, String> {
        ron::from_str(s).map_err(|e| format!("feel.ron: {e}"))
    }

    pub fn current_player_h(&self, crouching: bool) -> i32 {
        if crouching {
            self.player_crouch_h
        } else {
            self.player_h
        }
    }
}
