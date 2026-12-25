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
    /// Max horizontal camera movement per frame, sub-pixels.
    pub camera_speed: i32,
    /// Top edge of the resting vertical camera deadzone band (player feet screen y, pixels).
    #[serde(default = "default_camera_vert_top")]
    pub camera_vert_top: i32,
    /// Bottom edge of the resting vertical camera deadzone band (player feet screen y, pixels).
    #[serde(default = "default_camera_vert_bottom")]
    pub camera_vert_bottom: i32,
    /// Max upward vertical catch-up speed per frame, sub-pixels.
    #[serde(default = "default_camera_vert_up_speed")]
    pub camera_vert_up_speed: i32,
    /// Airborne top safety margin (player feet screen y, pixels) for extreme upward launches.
    #[serde(default = "default_camera_vert_air_top")]
    pub camera_vert_air_top: i32,
    /// Uphill speed percentage on 1:1 (45-degree) slopes (e.g. 73 = 73% of flat max speed).
    #[serde(default = "default_slope45_uphill_pct")]
    pub slope45_uphill_pct: i32,
    /// Uphill speed percentage on 2:1 (gentle) slopes (e.g. 88 = 88% of flat max speed).
    #[serde(default = "default_slope21_uphill_pct")]
    pub slope21_uphill_pct: i32,
    /// Max walking speed downhill on a 1:1 slope, sub-pixels per frame.
    #[serde(default = "default_slope45_downhill_walk_max")]
    pub slope45_downhill_walk_max: i32,
    /// Max running speed downhill on a 1:1 slope, sub-pixels per frame.
    #[serde(default = "default_slope45_downhill_run_max")]
    pub slope45_downhill_run_max: i32,
    /// Gentle neutral downhill slip speed on a 1:1 slope with no horizontal input.
    #[serde(default = "default_slope45_neutral_slip_max")]
    pub slope45_neutral_slip_max: i32,
    /// Acceleration toward neutral downhill slip on a 1:1 slope, sub-pixels per frame^2.
    #[serde(default = "default_slope45_neutral_accel")]
    pub slope45_neutral_accel: i32,
    /// Peak downhill butt-slide speed, sub-pixels per frame.
    #[serde(default = "default_slope_slide_max")]
    pub slope_slide_max: i32,
    /// Downhill butt-slide acceleration on 1:1 slopes, sub-pixels per frame^2.
    #[serde(default = "default_slope45_slide_accel")]
    pub slope45_slide_accel: i32,
    /// Downhill butt-slide acceleration on 2:1 slopes, sub-pixels per frame^2.
    #[serde(default = "default_slope21_slide_accel")]
    pub slope21_slide_accel: i32,
    /// Carry-out slide deceleration on flat ground, sub-pixels per frame^2.
    #[serde(default = "default_slope_slide_flat_decel")]
    pub slope_slide_flat_decel: i32,
    /// Terminal fall speed while slow-falling with the Moonwing Cloak (Jump held while falling).
    #[serde(default = "default_slow_fall_max")]
    pub slow_fall_max: i32,
    /// Deceleration arresting fast downward velocity when entering slow-fall, sub-pixels per frame^2.
    #[serde(default = "default_slow_fall_brake")]
    pub slow_fall_brake: i32,
    /// Top horizontal speed during a Moonwing horizontal glide, sub-pixels per frame.
    #[serde(default = "default_glide_max")]
    pub glide_max: i32,
    /// Initial horizontal acceleration at vx = 0 during a Moonwing glide, sub-pixels per frame^2.
    #[serde(default = "default_glide_accel_min")]
    pub glide_accel_min: i32,
    /// Peak horizontal acceleration at top glide speed (progressive wind buildup), sub-pixels per frame^2.
    #[serde(default = "default_glide_accel_max")]
    pub glide_accel_max: i32,
    /// Air-braking deceleration when reversing direction during a glide, sub-pixels per frame^2.
    #[serde(default = "default_glide_brake_decel")]
    pub glide_brake_decel: i32,
    /// Gentle coasting drag when D-pad is neutral while holding Jump+Run in a glide, sub-pixels per frame^2.
    #[serde(default = "default_glide_neutral_decel")]
    pub glide_neutral_decel: i32,
    /// Target descent speed at vx = 0 during a Moonwing glide, sub-pixels per frame.
    #[serde(default = "default_glide_fall_slow")]
    pub glide_fall_slow: i32,
    /// Target descent speed at top horizontal glide speed (lift flattens descent), sub-pixels per frame.
    #[serde(default = "default_glide_fall_fast")]
    pub glide_fall_fast: i32,
    /// Vertical acceleration toward glide target descent when currently rising / descending slower.
    #[serde(default = "default_glide_vy_down_accel")]
    pub glide_vy_down_accel: i32,
    /// Vertical deceleration arresting faster falls toward glide target descent.
    #[serde(default = "default_glide_vy_up_accel")]
    pub glide_vy_up_accel: i32,
    /// Percentage of target descent speed while actively air-braking (buoyancy cushion).
    #[serde(default = "default_glide_brake_lift_pct")]
    pub glide_brake_lift_pct: i32,
    /// Invulnerability duration in frames after losing a powerup to enemy damage.
    #[serde(default = "default_hurt_invuln_frames")]
    pub hurt_invuln_frames: u8,
    /// Horizontal knockback speed when losing a powerup, sub-pixels per frame.
    #[serde(default = "default_hurt_knockback_vx")]
    pub hurt_knockback_vx: i32,
    /// Upward hop velocity when losing a powerup, sub-pixels per frame.
    #[serde(default = "default_hurt_knockback_vy")]
    pub hurt_knockback_vy: i32,
    /// Cooldown in frames between Starlight Bow shots (60 frames = 1.0s at 60 Hz).
    #[serde(default = "default_bow_cooldown_frames")]
    pub bow_cooldown_frames: u8,
    /// Horizontal speed of a fired Starlight Arrow, sub-pixels per frame.
    #[serde(default = "default_bow_arrow_speed")]
    pub bow_arrow_speed: i32,
    /// Maximum lifetime of a Starlight Arrow in frames before naturally dissipating.
    #[serde(default = "default_bow_arrow_lifetime")]
    pub bow_arrow_lifetime: u16,
}

fn default_player_crouch_h() -> i32 {
    14
}

fn default_crouch_decel() -> i32 {
    16
}

fn default_camera_vert_top() -> i32 {
    130
}

fn default_camera_vert_bottom() -> i32 {
    154
}

fn default_camera_vert_up_speed() -> i32 {
    768
}

fn default_camera_vert_air_top() -> i32 {
    40
}

fn default_slope45_uphill_pct() -> i32 {
    73
}

fn default_slope21_uphill_pct() -> i32 {
    88
}

fn default_slope45_downhill_walk_max() -> i32 {
    552
}

fn default_slope45_downhill_run_max() -> i32 {
    616
}

fn default_slope45_neutral_slip_max() -> i32 {
    240
}

fn default_slope45_neutral_accel() -> i32 {
    12
}

fn default_slope_slide_max() -> i32 {
    768
}

fn default_slope45_slide_accel() -> i32 {
    38
}

fn default_slope21_slide_accel() -> i32 {
    22
}

fn default_slope_slide_flat_decel() -> i32 {
    16
}

fn default_slow_fall_max() -> i32 {
    288
}

fn default_slow_fall_brake() -> i32 {
    48
}

fn default_glide_max() -> i32 {
    920
}

fn default_glide_accel_min() -> i32 {
    10
}

fn default_glide_accel_max() -> i32 {
    24
}

fn default_glide_brake_decel() -> i32 {
    24
}

fn default_glide_neutral_decel() -> i32 {
    7
}

fn default_glide_fall_slow() -> i32 {
    340
}

fn default_glide_fall_fast() -> i32 {
    115
}

fn default_glide_vy_down_accel() -> i32 {
    20
}

fn default_glide_vy_up_accel() -> i32 {
    28
}

fn default_glide_brake_lift_pct() -> i32 {
    65
}

fn default_hurt_invuln_frames() -> u8 {
    90
}

fn default_hurt_knockback_vx() -> i32 {
    384
}

fn default_hurt_knockback_vy() -> i32 {
    640
}

fn default_bow_cooldown_frames() -> u8 {
    60
}

fn default_bow_arrow_speed() -> i32 {
    1408
}

fn default_bow_arrow_lifetime() -> u16 {
    75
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
