//! Checks that `content/feel.ron` produces the measurable results in `content/feel_targets.ron`.

use serde::Deserialize;
use std::sync::Arc;
use superluna_core::script_api::NoScripts;
use superluna_core::{Buttons, Feel, Game, Level, SCREEN_H, SCREEN_W, SUB, TILE_PX};

#[derive(Deserialize)]
struct Targets {
    // 1. Variable jump hold
    tap_jump_height_px: (i32, i32),
    short_jump_height_px: (i32, i32),
    mid_jump_height_px: (i32, i32),
    high_jump_height_px: (i32, i32),
    full_jump_height_px: (i32, i32),
    tap_jump_air_frames: (i32, i32),
    full_jump_air_frames: (i32, i32),

    // 2. Ground accel & sprint
    walk_top_subpx: (i32, i32),
    walk_frames_to_90pct: (i32, i32),
    run_top_subpx: (i32, i32),
    frames_to_run_max: (i32, i32),
    sprint_top_subpx: (i32, i32),
    sprint_total_frames: (i32, i32),

    // 3. Release deceleration
    walk_stop_frames: (i32, i32),
    walk_stop_distance_px: (i32, i32),
    run_stop_frames: (i32, i32),
    run_stop_distance_px: (i32, i32),
    sprint_stop_frames: (i32, i32),
    sprint_stop_distance_px: (i32, i32),

    // 4. Skid & turnaround
    run_skid_frames: (i32, i32),
    run_skid_distance_px: (i32, i32),
    sprint_skid_frames: (i32, i32),
    sprint_skid_distance_px: (i32, i32),
    skid_reaccel_frames: (i32, i32),

    // 5. Running & sprint jump arcs
    walk_jump_height_px: (i32, i32),
    walk_jump_distance_px: (i32, i32),
    run_jump_height_px: (i32, i32),
    run_jump_distance_px: (i32, i32),
    run_jump_air_frames: (i32, i32),
    sprint_jump_height_px: (i32, i32),
    sprint_jump_distance_px: (i32, i32),
    sprint_jump_air_frames: (i32, i32),

    // 6. Air control
    neutral_air_shift_px: (i32, i32),
    air_reverse_frames: (i32, i32),
    air_coast_retention_pct: (i32, i32),

    // 7. Fall & gravity
    ascent_gravity_held_subpx: (i32, i32),
    ascent_gravity_cut_subpx: (i32, i32),
    descent_gravity_held_subpx: (i32, i32),
    descent_gravity_released_subpx: (i32, i32),
    terminal_fall_held_subpx: (i32, i32),
    terminal_fall_released_subpx: (i32, i32),

    // 8. Coyote time & jump buffer
    coyote_frames_work: u32,
    coyote_frames_fail: u32,
    buffered_jump_frames: u32,

    // 9. Camera
    camera_lookahead_px: (i32, i32),
    camera_deadzone_width_px: (i32, i32),
    camera_turnaround_hysteresis_px: (i32, i32),
    camera_catchup_speed_subpx: (i32, i32),
    camera_max_reversal_step_px: (i32, i32),
    camera_jump_vert_shift_px: (i32, i32),
    camera_vert_top_px: (i32, i32),
    camera_vert_bottom_px: (i32, i32),
    camera_vert_deadzone_px: (i32, i32),
    camera_vert_bottom_margin_px: (i32, i32),
    camera_vert_up_speed_subpx: (i32, i32),
    camera_vert_air_pre_land_shift_px: (i32, i32),
    camera_vert_fall_overshoot_px: (i32, i32),
    camera_vert_drop_snapback_px: (i32, i32),
    camera_vert_mid_pan_stall_frames: (i32, i32),

    // 10. Enemy stomp bounce
    stomp_bounce_released_px: (i32, i32),
    stomp_bounce_released_ascent_frames: (i32, i32),
    stomp_bounce_held_1f_px: (i32, i32),
    stomp_bounce_held_8f_px: (i32, i32),
    stomp_bounce_held_full_px: (i32, i32),
    stomp_bounce_held_ascent_frames: (i32, i32),

    // 12. Crouching & crouch-slide
    crouch_walk_slide_frames: (i32, i32),
    crouch_walk_slide_px: (i32, i32),
    crouch_run_slide_frames: (i32, i32),
    crouch_run_slide_px: (i32, i32),
    crouch_sprint_slide_frames: (i32, i32),
    crouch_sprint_slide_px: (i32, i32),

    // 13. Slopes & downhill slope-sliding
    slope45_uphill_walk_subpx: (i32, i32),
    slope45_uphill_run_subpx: (i32, i32),
    slope45_downhill_walk_subpx: (i32, i32),
    slope45_downhill_run_subpx: (i32, i32),
    slope45_neutral_slip_subpx: (i32, i32),
    slope45_slide_max_subpx: (i32, i32),
    slope45_slide_frames_to_90pct: (i32, i32),
    slope45_slide_flat_stop_frames: (i32, i32),
    slope45_slide_flat_stop_px: (i32, i32),
    slope45_slide_jump_height_px: (i32, i32),
}

fn feel() -> Arc<Feel> {
    Arc::new(Feel::from_ron(include_str!("../../../content/feel.ron")).unwrap())
}

fn targets() -> Targets {
    ron::from_str(include_str!("../../../content/feel_targets.ron")).unwrap()
}

/// A long flat floor; optionally with a ledge (floor ends) at `ledge_col`.
fn flat(ledge_col: Option<usize>) -> Arc<Level> {
    let w = 400;
    let mut rows = vec![".".repeat(w); 30];
    rows[27].replace_range(6..7, "P");
    let floor: String = (0..w)
        .map(|c| {
            if ledge_col.is_some_and(|l| c >= l) {
                '.'
            } else {
                '#'
            }
        })
        .collect();
    rows[28] = floor.clone();
    rows[29] = floor;
    let file = format!(
        "(id: \"flat\", name: \"Flat\", rows: [{}])",
        rows.iter()
            .map(|r| format!("{r:?}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    Arc::new(Level::parse(&file, "{}").unwrap())
}

/// A tall arena with a raised platform so vertical camera behavior can be checked cleanly.
fn tall_flat() -> Arc<Level> {
    let w = 120;
    let mut rows = vec![".".repeat(w); 36];
    rows[17].replace_range(20..21, "P");
    rows[18] = "#".repeat(w);
    rows[19] = "#".repeat(w);
    let file = format!(
        "(id: \"tall\", name: \"Tall\", rows: [{}])",
        rows.iter()
            .map(|r| format!("{r:?}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    Arc::new(Level::parse(&file, "{}").unwrap())
}

fn game(level: Arc<Level>) -> Game {
    let mut g = Game::new(level, feel(), 0, &NoScripts);
    for _ in 0..4 {
        g.step(Buttons::NONE, &NoScripts);
    }
    assert!(
        g.state.player.on_ground,
        "player should start on the ground"
    );
    g
}

fn b(s: &str) -> Buttons {
    Buttons::parse(s).unwrap()
}

fn player_screen_x(g: &Game) -> i32 {
    (g.state.player.x + g.feel.player_w * SUB / 2 - g.state.cam_x) / SUB
}

fn player_screen_feet_y(g: &Game) -> i32 {
    (g.state.player.y + g.player_h_px() * SUB - g.state.cam_y) / SUB
}

/// Tall multi-tier platform arena with plenty of vertical scroll room above and below:
/// - Mid platform at row 24 (cols 14..32), player spawns on col 20
/// - Upper platform (+4 tiles = 64 px) at row 20 (cols 24..40)
/// - Bottom floor (-10 tiles = 160 px below mid platform) at row 34 across the arena
fn tall_tiers() -> Arc<Level> {
    let w = 80;
    let h = 44;
    let mut rows = vec![".".repeat(w); h];
    rows[20].replace_range(24..40, &"=".repeat(16));
    rows[23].replace_range(20..21, "P");
    rows[24].replace_range(14..32, &"=".repeat(18));
    rows[34] = "#".repeat(w);
    rows[35] = "#".repeat(w);
    let file = format!(
        "(id: \"tall_tiers\", name: \"Tall Tiers\", rows: [{}])",
        rows.iter()
            .map(|r| format!("{r:?}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    Arc::new(Level::parse(&file, "{}").unwrap())
}

struct JumpArc {
    height_px: i32,
    distance_px: i32,
    air_frames: i32,
}

/// Perform a jump holding jump for `press_frames`, returning height, distance, and airtime.
fn jump_arc(g: &mut Game, press_frames: u32, steer: &str) -> JumpArc {
    let ground = g.state.player.y;
    let x0 = g.state.player.x;
    let mut best = ground;
    let mut air_frames = 0;
    for i in 0..160 {
        let jump = if i < press_frames { "J" } else { "" };
        g.step(b(&format!("{steer}{jump}")), &NoScripts);
        best = best.min(g.state.player.y);
        air_frames = i as i32 + 1;
        if i > 2 && g.state.player.on_ground {
            break;
        }
    }
    JumpArc {
        height_px: (ground - best) / SUB,
        distance_px: (g.state.player.x - x0) / SUB,
        air_frames,
    }
}

fn walk_up(g: &mut Game) {
    for _ in 0..45 {
        g.step(b("R"), &NoScripts);
    }
    assert_eq!(g.state.player.vx, feel().walk_max);
}

fn run_up(g: &mut Game) {
    for _ in 0..55 {
        g.step(b("RX"), &NoScripts);
    }
    assert_eq!(g.state.player.vx, feel().run_max);
}

fn sprint_up(g: &mut Game) {
    for _ in 0..115 {
        g.step(b("RX"), &NoScripts);
    }
    assert_eq!(g.state.player.vx, feel().sprint_max);
}

fn in_range(name: &str, v: i32, (lo, hi): (i32, i32)) {
    assert!(lo <= v && v <= hi, "{name} = {v}, target {lo}..={hi}");
}

// ---------------------------------------------------------------------------
// 1. Variable jump hold
// ---------------------------------------------------------------------------

#[test]
fn jump_hold_curve() {
    let t = targets();
    let tap = jump_arc(&mut game(flat(None)), 1, "");
    let short = jump_arc(&mut game(flat(None)), 4, "");
    let mid = jump_arc(&mut game(flat(None)), 8, "");
    let high = jump_arc(&mut game(flat(None)), 16, "");
    let full = jump_arc(&mut game(flat(None)), 40, "");

    in_range("tap jump height", tap.height_px, t.tap_jump_height_px);
    in_range("tap jump air", tap.air_frames, t.tap_jump_air_frames);
    in_range("4f jump height", short.height_px, t.short_jump_height_px);
    in_range("8f jump height", mid.height_px, t.mid_jump_height_px);
    in_range("16f jump height", high.height_px, t.high_jump_height_px);
    in_range("full jump height", full.height_px, t.full_jump_height_px);
    in_range("full jump air", full.air_frames, t.full_jump_air_frames);

    let heights = [
        tap.height_px,
        short.height_px,
        mid.height_px,
        high.height_px,
        full.height_px,
    ];
    assert!(heights.windows(2).all(|w| w[0] < w[1]), "{heights:?}");
}

// ---------------------------------------------------------------------------
// 2. Ground acceleration & sprint momentum
// ---------------------------------------------------------------------------

#[test]
fn ground_accel_and_sprint() {
    let t = targets();
    let f = feel();

    // Walk
    let mut gw = game(flat(None));
    let mut walk_f90 = 0;
    for i in 1..=90 {
        gw.step(b("R"), &NoScripts);
        if walk_f90 == 0 && gw.state.player.vx * 10 >= f.walk_max * 9 {
            walk_f90 = i;
        }
    }
    in_range("walk top speed", gw.state.player.vx, t.walk_top_subpx);
    in_range("walk frames to 90%", walk_f90, t.walk_frames_to_90pct);

    // Run & Sprint
    let mut gr = game(flat(None));
    let mut run_f90 = 0;
    let mut run_top = 0;
    let mut sprint_f95 = 0;
    for i in 1..=120 {
        gr.step(b("RX"), &NoScripts);
        if run_f90 == 0 && gr.state.player.vx * 10 >= f.run_max * 9 {
            run_f90 = i;
        }
        if i == 55 {
            run_top = gr.state.player.vx;
        }
        if sprint_f95 == 0 && gr.state.player.vx * 20 >= f.sprint_max * 19 {
            sprint_f95 = i;
        }
    }
    in_range("run top speed", run_top, t.run_top_subpx);
    in_range("frames to run 90%", run_f90, t.frames_to_run_max);
    in_range("sprint top speed", gr.state.player.vx, t.sprint_top_subpx);
    in_range("sprint total frames", sprint_f95, t.sprint_total_frames);
}

// ---------------------------------------------------------------------------
// 3. Release deceleration
// ---------------------------------------------------------------------------

#[test]
fn release_deceleration() {
    let t = targets();
    let measure_stop = |prep: fn(&mut Game)| -> (i32, i32) {
        let mut g = game(flat(None));
        prep(&mut g);
        let x0 = g.state.player.x;
        let mut frames = 0;
        while g.state.player.vx != 0 {
            g.step(Buttons::NONE, &NoScripts);
            frames += 1;
            assert!(frames < 200);
        }
        (frames, (g.state.player.x - x0) / SUB)
    };

    let (wf, wd) = measure_stop(walk_up);
    let (rf, rd) = measure_stop(run_up);
    let (sf, sd) = measure_stop(sprint_up);

    in_range("walk stop frames", wf, t.walk_stop_frames);
    in_range("walk stop dist", wd, t.walk_stop_distance_px);
    in_range("run stop frames", rf, t.run_stop_frames);
    in_range("run stop dist", rd, t.run_stop_distance_px);
    in_range("sprint stop frames", sf, t.sprint_stop_frames);
    in_range("sprint stop dist", sd, t.sprint_stop_distance_px);
}

// ---------------------------------------------------------------------------
// 4. Skid & turnaround (with jolt-free camera check)
// ---------------------------------------------------------------------------

#[test]
fn skid_and_turnaround() {
    let t = targets();
    let measure_skid = |prep: fn(&mut Game)| -> (i32, i32, i32, i32) {
        let mut g = game(flat(None));
        prep(&mut g);
        let x0 = g.state.player.x;
        let mut skid_frames = 0;
        let mut skid_dist = 0;
        let mut reaccel_frames = 0;
        let mut max_cam_step = 0;
        let mut crossed_zero = false;
        let mut prev_cam = g.state.cam_x;
        for i in 1..=60 {
            g.step(b("LX"), &NoScripts);
            let step_px = (g.state.cam_x - prev_cam).abs() / SUB;
            max_cam_step = max_cam_step.max(step_px);
            prev_cam = g.state.cam_x;

            // Camera must never reverse leftward while the player is still moving right.
            if !crossed_zero {
                assert!(
                    g.state.cam_x >= prev_cam || g.state.player.vx <= 0,
                    "camera jolted left during rightward skid"
                );
            }
            if !crossed_zero && g.state.player.vx <= 0 {
                crossed_zero = true;
                skid_frames = i;
                skid_dist = (g.state.player.x - x0) / SUB;
            }
            if crossed_zero && reaccel_frames == 0 && g.state.player.vx <= -2 * SUB {
                reaccel_frames = i - skid_frames;
            }
        }
        (skid_frames, skid_dist, reaccel_frames, max_cam_step)
    };

    let (rsf, rsd, rra, rcam) = measure_skid(run_up);
    let (ssf, ssd, sra, scam) = measure_skid(sprint_up);

    in_range("run skid frames", rsf, t.run_skid_frames);
    in_range("run skid dist", rsd, t.run_skid_distance_px);
    in_range("run skid reaccel", rra, t.skid_reaccel_frames);
    in_range("run skid max cam step", rcam, t.camera_max_reversal_step_px);

    in_range("sprint skid frames", ssf, t.sprint_skid_frames);
    in_range("sprint skid dist", ssd, t.sprint_skid_distance_px);
    in_range("sprint skid reaccel", sra, t.skid_reaccel_frames);
    in_range(
        "sprint skid max cam step",
        scam,
        t.camera_max_reversal_step_px,
    );
}

// ---------------------------------------------------------------------------
// 5. Running & sprint jump arcs
// ---------------------------------------------------------------------------

#[test]
fn momentum_jump_arcs() {
    let t = targets();

    let mut gw = game(flat(None));
    walk_up(&mut gw);
    let wj = jump_arc(&mut gw, 40, "R");
    in_range("walk jump height", wj.height_px, t.walk_jump_height_px);
    in_range("walk jump dist", wj.distance_px, t.walk_jump_distance_px);

    let mut gr = game(flat(None));
    run_up(&mut gr);
    let rj = jump_arc(&mut gr, 40, "RX");
    in_range("run jump height", rj.height_px, t.run_jump_height_px);
    in_range("run jump dist", rj.distance_px, t.run_jump_distance_px);
    in_range("run jump air", rj.air_frames, t.run_jump_air_frames);

    let mut gs = game(flat(None));
    sprint_up(&mut gs);
    let sj = jump_arc(&mut gs, 40, "RX");
    in_range("sprint jump height", sj.height_px, t.sprint_jump_height_px);
    in_range(
        "sprint jump dist",
        sj.distance_px,
        t.sprint_jump_distance_px,
    );
    in_range("sprint jump air", sj.air_frames, t.sprint_jump_air_frames);
}

// ---------------------------------------------------------------------------
// 6. Air control
// ---------------------------------------------------------------------------

#[test]
fn air_control() {
    let t = targets();

    // Neutral standing jump -> steer right after 6 frames
    let mut g = game(flat(None));
    for _ in 0..6 {
        g.step(b("J"), &NoScripts);
    }
    let x0 = g.state.player.x;
    for _ in 0..34 {
        g.step(b("RXJ"), &NoScripts);
    }
    in_range(
        "neutral air shift",
        (g.state.player.x - x0) / SUB,
        t.neutral_air_shift_px,
    );

    // Running jump -> reverse midair after 8 frames
    let mut gr = game(flat(None));
    run_up(&mut gr);
    for _ in 0..8 {
        gr.step(b("RXJ"), &NoScripts);
    }
    let mut rev_frames = 0;
    for i in 1..=40 {
        gr.step(b("LXJ"), &NoScripts);
        if gr.state.player.vx <= 0 {
            rev_frames = i;
            break;
        }
    }
    in_range("air reverse frames", rev_frames, t.air_reverse_frames);

    // Running jump -> release horizontal input (coast retention)
    let mut gc = game(flat(None));
    run_up(&mut gc);
    for _ in 0..8 {
        gc.step(b("RXJ"), &NoScripts);
    }
    let v_early = gc.state.player.vx;
    for _ in 0..24 {
        gc.step(b("J"), &NoScripts);
    }
    let retention_pct = gc.state.player.vx * 100 / v_early.max(1);
    in_range(
        "air coast retention %",
        retention_pct,
        t.air_coast_retention_pct,
    );
}

// ---------------------------------------------------------------------------
// 7. Fall & gravity
// ---------------------------------------------------------------------------

#[test]
fn fall_and_gravity() {
    let t = targets();

    // Held ascent gravity
    let mut gh = game(flat(None));
    gh.step(b("J"), &NoScripts);
    let vy1 = gh.state.player.vy;
    gh.step(b("J"), &NoScripts);
    let g_held = gh.state.player.vy - vy1;
    in_range("ascent gravity held", g_held, t.ascent_gravity_held_subpx);

    // Released ascent gravity
    let mut gc = game(flat(None));
    gc.step(b("J"), &NoScripts);
    let vy_cut_0 = gc.state.player.vy;
    gc.step(Buttons::NONE, &NoScripts);
    let g_cut = gc.state.player.vy - vy_cut_0;
    in_range("ascent gravity cut", g_cut, t.ascent_gravity_cut_subpx);

    // Descent gravity & terminal velocity walking off a ledge: jump released vs jump held
    let measure_ledge_fall = |hold_jump_in_air: bool| -> (i32, i32) {
        let mut gf = game(flat(Some(14)));
        let mut g_down = 0;
        let mut max_vy = 0;
        let mut prev_vy = 0;
        let mut airborne_frames = 0;
        for _ in 0..180 {
            let input = if !gf.state.player.on_ground && airborne_frames > 0 && hold_jump_in_air {
                b("RJ")
            } else {
                b("R")
            };
            gf.step(input, &NoScripts);
            if !gf.state.player.on_ground {
                airborne_frames += 1;
                let vy = gf.state.player.vy;
                let cap = if hold_jump_in_air {
                    feel().max_fall_held
                } else {
                    feel().max_fall
                };
                if g_down == 0 && airborne_frames >= 3 && prev_vy > 0 && vy < cap {
                    g_down = vy - prev_vy;
                }
                max_vy = max_vy.max(vy);
                prev_vy = vy;
            }
        }
        (g_down, max_vy)
    };

    let (g_down_rel, max_vy_rel) = measure_ledge_fall(false);
    let (g_down_held, max_vy_held) = measure_ledge_fall(true);
    in_range(
        "descent gravity released",
        g_down_rel,
        t.descent_gravity_released_subpx,
    );
    in_range(
        "descent gravity held",
        g_down_held,
        t.descent_gravity_held_subpx,
    );
    in_range(
        "terminal fall released",
        max_vy_rel,
        t.terminal_fall_released_subpx,
    );
    in_range(
        "terminal fall held",
        max_vy_held,
        t.terminal_fall_held_subpx,
    );
    assert!(
        g_down_held < g_down_rel,
        "holding jump should reduce fall gravity ({g_down_held} vs {g_down_rel})"
    );
    assert!(
        max_vy_held < max_vy_rel,
        "holding jump should reduce terminal fall speed ({max_vy_held} vs {max_vy_rel})"
    );

    // Same jump peak: holding jump through descent should produce a longer, floatier fall than releasing at apex.
    let held_arc = jump_arc(&mut game(flat(None)), 80, "");
    let released_arc = jump_arc(&mut game(flat(None)), 29, "");
    assert_eq!(held_arc.height_px, released_arc.height_px);
    assert!(
        held_arc.air_frames >= released_arc.air_frames + 4,
        "holding jump while falling should extend airtime ({} vs {})",
        held_arc.air_frames,
        released_arc.air_frames
    );
}

// ---------------------------------------------------------------------------
// 8. Coyote time & buffered jump
// ---------------------------------------------------------------------------

/// Walk off a ledge, wait `after` frames in the air, press jump: did it jump?
fn jump_after_ledge(after: u32) -> bool {
    let ledge = 12;
    let mut g = game(flat(Some(ledge)));
    let edge = (ledge as i32 * TILE_PX) * SUB;
    while g.state.player.on_ground {
        g.step(b("R"), &NoScripts);
        assert!(g.state.player.x < edge + 20 * SUB);
    }
    for _ in 1..after {
        g.step(b("R"), &NoScripts);
    }
    g.step(b("RJ"), &NoScripts);
    g.state.player.vy < 0
}

#[test]
fn coyote_time() {
    let t = targets();
    assert!(
        jump_after_ledge(1),
        "jumping on the first airborne frame works"
    );
    assert!(
        jump_after_ledge(t.coyote_frames_work),
        "late jump should still work"
    );
    assert!(
        !jump_after_ledge(t.coyote_frames_fail),
        "very late jump should not work"
    );
}

#[test]
fn buffered_jump() {
    let t = targets();
    let mut g = game(flat(None));
    let mut probe = Game::with_state(g.level.clone(), g.feel.clone(), g.state.clone());
    let mut land = 0;
    for i in 0..200 {
        probe.step(if i == 0 { b("J") } else { Buttons::NONE }, &NoScripts);
        if i > 2 && probe.state.player.on_ground {
            land = i;
            break;
        }
    }
    let press = land - t.buffered_jump_frames;
    for i in 0..=land + 1 {
        let input = if i == 0 || i == press {
            b("J")
        } else {
            Buttons::NONE
        };
        g.step(input, &NoScripts);
    }
    assert!(
        g.state.player.vy < 0,
        "buffered press should jump right after landing"
    );
}

// ---------------------------------------------------------------------------
// 9. Camera follow, deadzone, hysteresis & vertical stability
// ---------------------------------------------------------------------------

#[test]
fn camera_behavior() {
    let t = targets();
    let mut g = game(flat(None));

    // Run right until camera is well away from the left border and settled.
    for _ in 0..120 {
        g.step(b("RX"), &NoScripts);
    }
    let sx_right = player_screen_x(&g);
    let lookahead_right = SCREEN_W / 2 - sx_right;
    in_range(
        "camera lookahead right",
        lookahead_right,
        t.camera_lookahead_px,
    );

    // Reverse left: camera must stay locked until player crosses the left deadzone edge,
    // then pan smoothly at catch-up speed to left look-ahead.
    let mut left_trigger_sx = None;
    let mut max_pan_subpx = 0;
    let mut prev_cam = g.state.cam_x;
    for _ in 0..70 {
        let sx_before = player_screen_x(&g);
        g.step(b("LX"), &NoScripts);
        let dcam = g.state.cam_x - prev_cam;
        if left_trigger_sx.is_none() && dcam < 0 {
            left_trigger_sx = Some(sx_before);
        }
        max_pan_subpx = max_pan_subpx.max(dcam.abs());
        prev_cam = g.state.cam_x;
    }
    let left_trig = left_trigger_sx.expect("camera should eventually pan left");
    let sx_left = player_screen_x(&g);
    let lookahead_left = sx_left - SCREEN_W / 2;
    in_range(
        "camera lookahead left",
        lookahead_left,
        t.camera_lookahead_px,
    );
    in_range(
        "camera turnaround hysteresis",
        sx_right - left_trig,
        t.camera_turnaround_hysteresis_px,
    );
    in_range(
        "camera catchup pan speed",
        max_pan_subpx,
        t.camera_catchup_speed_subpx,
    );

    // Reverse right again to measure the right trigger and total deadzone width.
    let mut right_trigger_sx = None;
    prev_cam = g.state.cam_x;
    for _ in 0..80 {
        let sx_before = player_screen_x(&g);
        g.step(b("RX"), &NoScripts);
        if right_trigger_sx.is_none() && g.state.cam_x > prev_cam {
            right_trigger_sx = Some(sx_before);
        }
        prev_cam = g.state.cam_x;
    }
    let right_trig = right_trigger_sx.expect("camera should eventually pan right");
    in_range(
        "camera horizontal deadzone width",
        right_trig - left_trig,
        t.camera_deadzone_width_px,
    );

    // Normal full jump in a tall arena should keep vertical camera calm.
    let mut gt = game(tall_flat());
    let cam_y0 = gt.state.cam_y;
    let mut max_vshift = 0;
    for i in 0..70 {
        gt.step(if i < 40 { b("J") } else { Buttons::NONE }, &NoScripts);
        max_vshift = max_vshift.max((gt.state.cam_y - cam_y0).abs() / SUB);
    }
    in_range(
        "camera normal jump vertical shift",
        max_vshift,
        t.camera_jump_vert_shift_px,
    );
}

#[test]
fn vertical_camera_behavior() {
    let t = targets();

    // 1. Climb +4 tiles (+64 px) from mid platform to upper platform:
    //    - Airborne ascent stays calm before landing
    //    - Touchdown engages smooth upward catch-up pan
    //    - Settled feet rest at the top of the vertical deadzone band
    let mut g = game(tall_tiers());
    let cam_y_start = g.state.cam_y;
    let mut pre_land_shift_px = 0;
    let mut landed_upper = false;
    let mut max_up_step_subpx = 0;
    let mut prev_cam_y = g.state.cam_y;

    for i in 0..120 {
        let input = if i < 20 {
            b("R")
        } else if i < 56 {
            b("RJ")
        } else if i < 66 {
            b("R")
        } else {
            Buttons::NONE
        };
        g.step(input, &NoScripts);
        let dcy = g.state.cam_y - prev_cam_y;
        prev_cam_y = g.state.cam_y;

        let feet_tile_y = (g.state.player.y + g.player_h_px() * SUB) / (TILE_PX * SUB);
        if !landed_upper && g.state.player.on_ground && feet_tile_y <= 20 {
            landed_upper = true;
        }
        if !landed_upper {
            pre_land_shift_px = pre_land_shift_px.max((g.state.cam_y - cam_y_start).abs() / SUB);
        }
        if dcy < 0 {
            max_up_step_subpx = max_up_step_subpx.max(-dcy);
        }
    }
    assert!(landed_upper, "player should land on the upper +4 tile tier");
    let settled_top_sy = player_screen_feet_y(&g);
    in_range(
        "vertical camera airborne pre-land shift",
        pre_land_shift_px,
        t.camera_vert_air_pre_land_shift_px,
    );
    in_range(
        "vertical camera upward catch-up speed",
        max_up_step_subpx,
        t.camera_vert_up_speed_subpx,
    );
    in_range(
        "vertical camera resting top feet_y",
        settled_top_sy,
        t.camera_vert_top_px,
    );
    assert!(
        cam_y_start - g.state.cam_y >= 60 * SUB,
        "camera should pan up ~64 px after climbing 4 tiles, shifted {} px",
        (cam_y_start - g.state.cam_y) / SUB
    );

    // 2. Drop down -4 tiles (-64 px) from upper tier back to mid tier, then do a full jump:
    //    - Tracks downward 1:1 once feet reach the bottom of the resting band
    //    - Preserves generous bottom look-ahead margin
    //    - Zero snap-back after landing or jumping from the bottom of the band
    let cam_y_upper = g.state.cam_y;
    let mut fall_bottom_sy = None;
    let mut max_fall_overshoot_px = 0;
    let mut landed_mid = false;
    let mut cam_y_on_land = 0;
    let mut post_land_snapback_px = 0;
    prev_cam_y = g.state.cam_y;

    for i in 0..170 {
        let input = if i < 45 {
            b("L")
        } else if (80..120).contains(&i) {
            b("J")
        } else {
            Buttons::NONE
        };
        g.step(input, &NoScripts);
        let dcy = g.state.cam_y - prev_cam_y;
        prev_cam_y = g.state.cam_y;
        let sy = player_screen_feet_y(&g);

        if dcy > 0 {
            let lock = *fall_bottom_sy.get_or_insert(sy);
            max_fall_overshoot_px = max_fall_overshoot_px.max((sy - lock).abs());
        }
        let feet_tile_y = (g.state.player.y + g.player_h_px() * SUB) / (TILE_PX * SUB);
        if !landed_mid && i > 20 && g.state.player.on_ground && feet_tile_y == 24 {
            landed_mid = true;
            cam_y_on_land = g.state.cam_y;
        }
        if landed_mid {
            post_land_snapback_px =
                post_land_snapback_px.max((g.state.cam_y - cam_y_on_land).abs() / SUB);
        }
    }
    assert!(landed_mid, "player should land back on the mid tier");
    let bottom_sy = fall_bottom_sy.expect("camera should scroll down during 64 px drop");
    let deadzone_px = bottom_sy - settled_top_sy;
    let bottom_margin_px = SCREEN_H - bottom_sy;
    let drop_cam_shift_px = (cam_y_on_land - cam_y_upper) / SUB;

    in_range(
        "vertical camera resting bottom feet_y",
        bottom_sy,
        t.camera_vert_bottom_px,
    );
    in_range(
        "vertical camera deadzone height",
        deadzone_px,
        t.camera_vert_deadzone_px,
    );
    in_range(
        "vertical camera bottom lookahead margin",
        bottom_margin_px,
        t.camera_vert_bottom_margin_px,
    );
    in_range(
        "vertical camera fall tracking overshoot",
        max_fall_overshoot_px,
        t.camera_vert_fall_overshoot_px,
    );
    in_range(
        "vertical camera post-drop snapback & bottom jump shift",
        post_land_snapback_px,
        t.camera_vert_drop_snapback_px,
    );
    assert!(
        drop_cam_shift_px <= 48,
        "vertical deadzone should absorb part of the 64 px drop (shifted {drop_cam_shift_px} px)"
    );

    // 3. Mid-pan bunny-hop continuity: land on the upper tier and immediately jump again 5 frames
    //    into the upward pan; the upward catch-up latch must keep panning without stalling.
    let mut gb = game(tall_tiers());
    let mut pan_started_f = None;
    let mut bunny_jumped = false;
    let mut airborne_stall_frames = 0;
    let mut airborne_checked = 0;
    prev_cam_y = gb.state.cam_y;

    for i in 0..110 {
        let input = if i < 20 {
            b("R")
        } else if i < 56 {
            b("RJ")
        } else if let Some(pf) = pan_started_f {
            if (pf + 5..pf + 25).contains(&i) {
                bunny_jumped = true;
                b("J")
            } else {
                Buttons::NONE
            }
        } else {
            b("R")
        };
        gb.step(input, &NoScripts);
        let dcy = gb.state.cam_y - prev_cam_y;
        prev_cam_y = gb.state.cam_y;

        if pan_started_f.is_none() && dcy < 0 {
            pan_started_f = Some(i);
        }
        if bunny_jumped
            && !gb.state.player.on_ground
            && player_screen_feet_y(&gb) < settled_top_sy - 4
        {
            airborne_checked += 1;
            if dcy >= 0 {
                airborne_stall_frames += 1;
            }
        }
    }
    assert!(
        airborne_checked >= 8,
        "should observe >= 8 airborne frames during mid-pan bunny-hop, saw {airborne_checked}"
    );
    in_range(
        "vertical camera mid-pan bunny-hop stall frames",
        airborne_stall_frames,
        t.camera_vert_mid_pan_stall_frames,
    );

    // 4. Tall freefall (-10 tiles = -160 px) off the left edge of the mid platform down to bottom floor:
    //    camera must keep up 1:1 with terminal fall speed without letting feet sink below the bottom band.
    let mut gf = game(tall_tiers());
    let mut max_tall_fall_overshoot = 0;
    let mut tracked_fall_frames = 0;
    prev_cam_y = gf.state.cam_y;
    for i in 0..160 {
        gf.step(if i < 100 { b("L") } else { Buttons::NONE }, &NoScripts);
        let dcy = gf.state.cam_y - prev_cam_y;
        prev_cam_y = gf.state.cam_y;
        if dcy > 0 {
            tracked_fall_frames += 1;
            let sy = player_screen_feet_y(&gf);
            max_tall_fall_overshoot =
                max_tall_fall_overshoot.max((sy - gf.feel.camera_vert_bottom).max(0));
        }
    }
    assert!(
        tracked_fall_frames >= 15,
        "expected >= 15 frames of downward fall tracking, got {tracked_fall_frames}"
    );
    in_range(
        "vertical camera tall freefall overshoot",
        max_tall_fall_overshoot,
        t.camera_vert_fall_overshoot_px,
    );
}

// ---------------------------------------------------------------------------
// 10. Enemy stomp bounce (jump released vs held)
// ---------------------------------------------------------------------------

/// Flat arena with a stompable enemy directly beneath a slightly elevated player start.
fn stomp_arena() -> Arc<Level> {
    let w = 40;
    let mut rows = vec![".".repeat(w); 24];
    rows[17].replace_range(10..11, "P");
    rows[21].replace_range(10..11, "e");
    rows[22] = "#".repeat(w);
    rows[23] = "#".repeat(w);
    let level_ron = format!(
        "(id: \"stomp\", name: \"Stomp\", legend: {{ 'e': \"dummy\" }}, rows: [{}])",
        rows.iter()
            .map(|r| format!("{r:?}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    let entities_ron = "{ \"dummy\": (script: \"dummy\", w: 14, h: 14) }";
    Arc::new(Level::parse(&level_ron, entities_ron).unwrap())
}

#[test]
fn stomp_bounce() {
    let t = targets();

    let measure = |hold_on_stomp: bool, extra_hold_frames: u32| -> (i32, i32) {
        let mut g = Game::new(stomp_arena(), feel(), 0, &NoScripts);
        let mut stomp_y = None;
        let mut best_y = i32::MAX;
        let mut ascent_frames = 0;
        let mut held_left = extra_hold_frames;

        for _ in 0..120 {
            let input = if stomp_y.is_none() {
                // Fall straight onto the enemy; hold jump just before contact when testing held stomp.
                if hold_on_stomp && g.state.player.vy > 0 {
                    b("J")
                } else {
                    Buttons::NONE
                }
            } else if held_left > 0 {
                held_left -= 1;
                b("J")
            } else {
                Buttons::NONE
            };

            let had_enemy = !g.state.entities.is_empty();
            g.step(input, &NoScripts);

            if stomp_y.is_none() && had_enemy && g.state.entities.is_empty() {
                assert!(g.state.player.vy < 0, "stomp should bounce player upward");
                stomp_y = Some(g.state.player.y);
                best_y = g.state.player.y;
                continue;
            }
            if stomp_y.is_some() {
                if g.state.player.y < best_y {
                    best_y = g.state.player.y;
                    ascent_frames += 1;
                } else if g.state.player.vy >= 0 {
                    break;
                }
            }
        }
        let sy = stomp_y.expect("player should stomp the enemy");
        ((sy - best_y) / SUB, ascent_frames)
    };

    let (rel_h, rel_asc) = measure(false, 0);
    let (h1_h, _) = measure(true, 1);
    let (h8_h, _) = measure(true, 8);
    let (full_h, full_asc) = measure(true, 60);

    in_range(
        "stomp bounce released height",
        rel_h,
        t.stomp_bounce_released_px,
    );
    in_range(
        "stomp bounce released ascent",
        rel_asc,
        t.stomp_bounce_released_ascent_frames,
    );
    in_range(
        "stomp bounce held 1f height",
        h1_h,
        t.stomp_bounce_held_1f_px,
    );
    in_range(
        "stomp bounce held 8f height",
        h8_h,
        t.stomp_bounce_held_8f_px,
    );
    in_range(
        "stomp bounce held full height",
        full_h,
        t.stomp_bounce_held_full_px,
    );
    in_range(
        "stomp bounce held full ascent",
        full_asc,
        t.stomp_bounce_held_ascent_frames,
    );
    assert!(rel_h < h1_h && h1_h < h8_h && h8_h < full_h);
}

#[test]
fn deterministic() {
    let run = || {
        let mut g = game(flat(None));
        for i in 0..600u32 {
            let s = ["RX", "RXJ", "L", "-", "RJ"][(i / 37 % 5) as usize];
            g.step(b(s), &NoScripts);
        }
        g.hash()
    };
    assert_eq!(run(), run());
}

/// Arena with a 1-tile-tall tunnel (cols `gap_start..gap_end`, open on row 11, solid above on
/// rows 8..=10, solid floor on rows 12..=13).
fn one_tile_gap_arena(gap_start: usize, gap_end: usize) -> Arc<Level> {
    let w = 40;
    let mut rows = vec![".".repeat(w); 14];
    for row in &mut rows[8..=10] {
        row.replace_range(gap_start..gap_end, &"#".repeat(gap_end - gap_start));
    }
    rows[11].replace_range(2..3, "P");
    rows[12] = "#".repeat(w);
    rows[13] = "#".repeat(w);
    let ron = format!(
        "(id: \"gap\", name: \"Gap\", legend: {{}}, rows: [{}])",
        rows.iter()
            .map(|r| format!("{r:?}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    Arc::new(Level::parse(&ron, "{}").unwrap())
}

#[test]
fn crouch_slide_through_one_tile_gap() {
    // 1-tile-wide, 1-tile-tall gap: blocked while standing, cleared by running + crouching.
    let gap_start = 12usize;
    let gap_end = 13usize;
    let level = one_tile_gap_arena(gap_start, gap_end);

    // 1. Standing player cannot pass a 1-tile gap.
    let mut standing = game(level.clone());
    for _ in 0..120 {
        standing.step(b("RX"), &NoScripts);
    }
    assert!(
        standing.state.player.x + standing.feel.player_w * SUB <= (gap_start as i32) * 16 * SUB,
        "standing player should be blocked by the 1-tile gap"
    );

    // 2. Running up and pressing DOWN slides cleanly through the 1-tile gap.
    let mut sliding = game(level);
    let feet_y0 = sliding.state.player.y + sliding.player_h_sub();
    let cam_y0 = sliding.state.cam_y;
    let trigger_x = (gap_start as i32 * 16 - 16) * SUB;
    let mut crouched_frames = 0;
    let mut cleared = false;
    for _ in 0..140 {
        let input = if sliding.state.player.x < trigger_x {
            b("RX")
        } else if sliding.state.player.x < (gap_end as i32) * 16 * SUB {
            // Holding R+D (common on keyboard/d-pad) should still crouch-slide cleanly.
            b("RD")
        } else {
            Buttons::NONE
        };
        sliding.step(input, &NoScripts);
        assert_eq!(
            sliding.state.player.y + sliding.player_h_sub(),
            feet_y0,
            "crouching and standing must keep feet anchored on the ground"
        );
        assert_eq!(
            sliding.state.cam_y, cam_y0,
            "crouching should not jiggle vertical camera"
        );
        if sliding.state.player.crouching {
            crouched_frames += 1;
        }
        if sliding.state.player.x > (gap_end as i32) * 16 * SUB && !sliding.state.player.crouching {
            cleared = true;
            break;
        }
    }
    assert!(crouched_frames > 0, "player should have entered crouch");
    assert!(
        cleared,
        "crouch-sliding player should pass the 1-tile gap and stand up on the far side (x={}px)",
        sliding.state.player.x / SUB
    );

    // 3. Sprinting up and crouching slides cleanly all the way through a 3-tile-long 1-tile tunnel.
    let sprint_gap_start = 24usize;
    let sprint_gap_end = 27usize;
    let mut sprinting = game(one_tile_gap_arena(sprint_gap_start, sprint_gap_end));
    let sprint_trigger_x = (sprint_gap_start as i32 * 16 - 16) * SUB;
    let mut cleared_long = false;
    for _ in 0..220 {
        let input = if sprinting.state.player.x < sprint_trigger_x {
            b("RX")
        } else if sprinting.state.player.x < (sprint_gap_end as i32) * 16 * SUB {
            b("D")
        } else {
            Buttons::NONE
        };
        sprinting.step(input, &NoScripts);
        if sprinting.state.player.x > (sprint_gap_end as i32) * 16 * SUB
            && !sprinting.state.player.crouching
        {
            cleared_long = true;
            break;
        }
    }
    assert!(
        cleared_long,
        "sprinting crouch-slide should clear a 3-tile-long 1-tile tunnel (x={}px)",
        sprinting.state.player.x / SUB
    );
}

#[test]
fn crouch_slide_feel_targets() {
    let t = targets();

    let measure_slide = |setup_btn: &str, setup_frames: usize, slide_btn: &str| -> (i32, i32) {
        let mut g = game(flat(None));
        for _ in 0..setup_frames {
            g.step(b(setup_btn), &NoScripts);
        }
        let x0 = g.state.player.x;
        let mut frames = 0;
        for i in 1..=90 {
            g.step(b(slide_btn), &NoScripts);
            if g.state.player.vx == 0 {
                frames = i;
                break;
            }
        }
        let dist_px = (g.state.player.x - x0) / SUB;
        (frames, dist_px)
    };

    let (wf, wd) = measure_slide("R", 40, "D");
    in_range("crouch walk slide frames", wf, t.crouch_walk_slide_frames);
    in_range("crouch walk slide distance", wd, t.crouch_walk_slide_px);

    let (rf, rd) = measure_slide("RX", 55, "D");
    in_range("crouch run slide frames", rf, t.crouch_run_slide_frames);
    in_range("crouch run slide distance", rd, t.crouch_run_slide_px);
    // Holding D, RD, LD, or RXD must produce the exact same crouch-slide glide.
    assert_eq!(measure_slide("RX", 55, "RD"), (rf, rd));
    assert_eq!(measure_slide("RX", 55, "LD"), (rf, rd));
    assert_eq!(measure_slide("RX", 55, "RXD"), (rf, rd));

    let (sf, sd) = measure_slide("RX", 115, "D");
    in_range(
        "crouch sprint slide frames",
        sf,
        t.crouch_sprint_slide_frames,
    );
    in_range("crouch sprint slide distance", sd, t.crouch_sprint_slide_px);
    assert_eq!(measure_slide("RX", 115, "RD"), (sf, sd));
    assert_eq!(measure_slide("RX", 115, "LD"), (sf, sd));
}

#[test]
fn crouch_ceiling_clearance_and_escape_crawl() {
    // Long 5-tile tunnel: run in and stop inside, then release DOWN and crawl out.
    let gap_start = 12usize;
    let gap_end = 17usize;
    let mut g = game(one_tile_gap_arena(gap_start, gap_end));
    let trigger_x = (gap_start as i32 * 16 - 14) * SUB;

    // Run up, then crouch-slide until coming to a stop inside the tunnel.
    for _ in 0..120 {
        let input = if g.state.player.x < trigger_x {
            b("RX")
        } else {
            b("D")
        };
        g.step(input, &NoScripts);
        if g.state.player.crouching && g.state.player.vx == 0 {
            break;
        }
    }
    assert!(g.state.player.crouching);
    assert_eq!(g.state.player.vx, 0);
    assert!(
        g.state.player.x + g.feel.player_w * SUB > (gap_start as i32) * 16 * SUB
            && g.state.player.x < (gap_end as i32) * 16 * SUB,
        "player should have stopped underneath the 1-tile ceiling"
    );

    // Releasing DOWN under a 1-tile ceiling must keep the player crouched (no ceiling clip).
    for _ in 0..10 {
        g.step(Buttons::NONE, &NoScripts);
        assert!(
            g.state.player.crouching,
            "player must stay crouched while blocked by a ceiling"
        );
    }

    // Holding RIGHT with DOWN released gently crawls out and stands up once clear.
    let mut escaped = false;
    for _ in 0..240 {
        g.step(b("R"), &NoScripts);
        if g.state.player.x > (gap_end as i32) * 16 * SUB && !g.state.player.crouching {
            escaped = true;
            break;
        }
    }
    assert!(
        escaped,
        "player should be able to crawl out of a 1-tile tunnel and stand up once clear"
    );
}

#[test]
fn crouch_jump_keeps_compact_hitbox_until_landing() {
    let mut g = game(flat(None));
    let crouch_h = g.feel.player_crouch_h;
    let stand_h = g.feel.player_h;

    // Enter crouch on the ground, then jump without holding DOWN after takeoff.
    g.step(b("D"), &NoScripts);
    assert!(g.state.player.crouching);
    assert_eq!(g.player_h_px(), crouch_h);

    g.step(b("DJ"), &NoScripts);
    assert!(!g.state.player.on_ground);
    assert!(g.state.player.crouching);

    let mut airborne_frames = 0;
    let mut landed = false;
    for _ in 0..90 {
        g.step(Buttons::NONE, &NoScripts);
        if !g.state.player.on_ground {
            airborne_frames += 1;
            assert!(
                g.state.player.crouching,
                "crouch-jump should stay crouched while airborne"
            );
            assert_eq!(g.player_h_px(), crouch_h);
        } else {
            // Stands back up immediately on the exact landing frame when DOWN is released.
            assert!(
                !g.state.player.crouching,
                "landing from crouch-jump with DOWN released should stand up immediately"
            );
            assert_eq!(g.player_h_px(), stand_h);
            landed = true;
            break;
        }
    }
    assert!(airborne_frames > 10 && landed);

    // Conversely: pressing DOWN in mid-air during a normal jump must NOT crouch until landing,
    // and then engages crouch immediately on the exact landing frame.
    let mut g2 = game(flat(None));
    g2.step(b("J"), &NoScripts);
    let mut air_checked = 0;
    let mut landed_crouched = false;
    for _ in 0..90 {
        g2.step(b("D"), &NoScripts);
        if !g2.state.player.on_ground {
            air_checked += 1;
            assert!(
                !g2.state.player.crouching,
                "pressing DOWN midair must not engage crouch before landing"
            );
        } else {
            assert!(
                g2.state.player.crouching,
                "holding DOWN while landing should enter crouch on the exact landing frame"
            );
            assert_eq!(g2.player_h_px(), crouch_h);
            landed_crouched = true;
            break;
        }
    }
    assert!(air_checked > 10 && landed_crouched);
}

/// Long 45-degree hill arena: flat runway -> 12-tile 1:1 uphill -> flat crest -> 12-tile 1:1 downhill -> long flat runout.
fn steep_hill_arena(start_col: usize, start_row: usize) -> Arc<Level> {
    let w = 120;
    let h = 24;
    let mut rows = vec![".".repeat(w); h];
    rows[start_row].replace_range(start_col..start_col + 1, "P");
    // Flat crest solid tiles at cols 26..36, rows 10..22.
    for row in rows.iter_mut().take(22).skip(10) {
        row.replace_range(26..36, "##########");
    }
    rows[22] = "#".repeat(w);
    rows[23] = "#".repeat(w);
    let file = format!(
        "(id: \"hill\", name: \"Hill\", slopes: [
            (x: 14, y: 21, rise: 12, dir: 1, grade: Steep),
            (x: 36, y: 21, rise: 12, dir: -1, grade: Steep),
        ], rows: [{}])",
        rows.iter()
            .map(|r| format!("{r:?}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    Arc::new(Level::parse(&file, "{}").unwrap())
}

#[test]
fn slopes_feel_targets() {
    let t = targets();

    // 1. Uphill walk & run steady-state speeds on a 1:1 slope.
    let mut g = game(steep_hill_arena(10, 21));
    let mut slope_frames = 0;
    let mut steady_up_walk = 0;
    for _ in 0..140 {
        g.step(b("R"), &NoScripts);
        if g.state.player.ground_slope.is_some() {
            slope_frames += 1;
            if slope_frames >= 20 {
                steady_up_walk = g.state.player.vx;
            }
        }
    }
    assert!(slope_frames >= 20);
    in_range(
        "slope45_uphill_walk_subpx",
        steady_up_walk,
        t.slope45_uphill_walk_subpx,
    );

    let mut g = game(steep_hill_arena(10, 21));
    let mut slope_frames = 0;
    let mut steady_up_run = 0;
    for _ in 0..100 {
        g.step(b("RX"), &NoScripts);
        if g.state.player.ground_slope.is_some() {
            slope_frames += 1;
            if slope_frames >= 20 {
                steady_up_run = g.state.player.vx;
            }
        }
    }
    assert!(slope_frames >= 20);
    in_range(
        "slope45_uphill_run_subpx",
        steady_up_run,
        t.slope45_uphill_run_subpx,
    );

    // 2. Downhill walk, run, and neutral slip on a 1:1 slope (descending right from crest col 34).
    let mut g = game(steep_hill_arena(34, 9));
    let mut max_down_walk = 0;
    let mut left_ground_on_slope = false;
    for _ in 0..70 {
        g.step(b("R"), &NoScripts);
        if g.state.player.ground_slope.is_some() {
            max_down_walk = max_down_walk.max(g.state.player.vx);
        } else if g.state.player.x > 36 * TILE_PX * SUB && g.state.player.x < 47 * TILE_PX * SUB {
            left_ground_on_slope = true;
        }
    }
    assert!(
        !left_ground_on_slope,
        "walking downhill should stay smoothly snapped to the slope"
    );
    in_range(
        "slope45_downhill_walk_subpx",
        max_down_walk,
        t.slope45_downhill_walk_subpx,
    );

    let mut g = game(steep_hill_arena(34, 9));
    let mut max_down_run = 0;
    for _ in 0..60 {
        g.step(b("RX"), &NoScripts);
        if g.state.player.ground_slope.is_some() {
            max_down_run = max_down_run.max(g.state.player.vx);
        }
    }
    in_range(
        "slope45_downhill_run_subpx",
        max_down_run,
        t.slope45_downhill_run_subpx,
    );

    // Neutral slip: step onto the 1:1 slope, then release all buttons and measure steady slip speed.
    let mut g = game(steep_hill_arena(35, 9));
    for _ in 0..16 {
        g.step(b("R"), &NoScripts);
    }
    for _ in 0..45 {
        g.step(Buttons::NONE, &NoScripts);
    }
    assert!(g.state.player.ground_slope.is_some());
    in_range(
        "slope45_neutral_slip_subpx",
        g.state.player.vx,
        t.slope45_neutral_slip_subpx,
    );

    // 3. Butt-slide acceleration, peak speed, latch on release, and flat carry-out glide.
    let mut g = game(steep_hill_arena(35, 9));
    // Walk just onto the top of the downhill slope, then zero vx so slide accelerates from rest.
    for _ in 0..20 {
        g.step(b("R"), &NoScripts);
        if g.state.player.ground_slope.is_some() {
            break;
        }
    }
    g.state.player.vx = 0;
    assert!(g.state.player.ground_slope.is_some());

    // Tap Down for 2 frames then release: slide must stay latched down the slope and onto flat ground.
    let mut peak_slide = 0;
    let mut frames_to_90 = None;
    let target_90 = g.feel.slope_slide_max * 9 / 10;
    let mut flat_start: Option<(i32, i32)> = None;
    let mut flat_frames = 0;
    let mut flat_stop_px = 0;
    for f_idx in 1..=160 {
        let inp = if f_idx <= 2 { b("D") } else { Buttons::NONE };
        g.step(inp, &NoScripts);
        assert!(
            g.state.player.on_ground,
            "sliding down 45-deg slope onto flat ground should stay grounded (frame {f_idx})"
        );
        if g.state.player.ground_slope.is_some() {
            assert!(
                g.state.player.sliding,
                "slide should stay latched after releasing Down"
            );
            peak_slide = peak_slide.max(g.state.player.vx);
            if frames_to_90.is_none() && g.state.player.vx >= target_90 {
                frames_to_90 = Some(f_idx);
            }
        } else if let Some((start_f, start_x)) = flat_start {
            if !g.state.player.sliding {
                flat_frames = f_idx - start_f;
                flat_stop_px = (g.state.player.x - start_x).div_euclid(SUB);
                break;
            }
        } else if g.state.player.x > 47 * TILE_PX * SUB {
            flat_start = Some((f_idx, g.state.player.x));
        }
    }
    in_range(
        "slope45_slide_max_subpx",
        peak_slide,
        t.slope45_slide_max_subpx,
    );
    in_range(
        "slope45_slide_frames_to_90pct",
        frames_to_90.expect("reached 90% slide speed"),
        t.slope45_slide_frames_to_90pct,
    );
    in_range(
        "slope45_slide_flat_stop_frames",
        flat_frames,
        t.slope45_slide_flat_stop_frames,
    );
    in_range(
        "slope45_slide_flat_stop_px",
        flat_stop_px,
        t.slope45_slide_flat_stop_px,
    );

    // 4. Jump out of peak slope slide: exits slide, preserves full slide vx, reaches target height.
    let mut g = game(steep_hill_arena(35, 9));
    for _ in 0..20 {
        g.step(b("R"), &NoScripts);
        if g.state.player.ground_slope.is_some() {
            break;
        }
    }
    g.state.player.vx = 0;
    for _ in 0..24 {
        g.step(b("D"), &NoScripts);
    }
    let vx_before = g.state.player.vx;
    assert!(g.state.player.sliding && vx_before >= g.feel.slope_slide_max);
    let feet0 = g.state.player.y + g.player_h_sub();
    g.step(b("J"), &NoScripts);
    assert!(!g.state.player.sliding, "jumping exits slope slide");
    assert_eq!(
        g.state.player.vx, vx_before,
        "jump preserves full slide momentum"
    );
    let mut min_feet = feet0;
    for _ in 0..36 {
        g.step(b("J"), &NoScripts);
        min_feet = min_feet.min(g.state.player.y + g.player_h_sub());
    }
    let jump_height_px = (feet0 - min_feet).div_euclid(SUB);
    in_range(
        "slope45_slide_jump_height_px",
        jump_height_px,
        t.slope45_slide_jump_height_px,
    );
}
