//! Integration tests for the `roller` enemy script and stomp/touch hooks.

use serde::Deserialize;
use std::path::Path;
use std::sync::Arc;
use superluna_core::{Buttons, Game, Level, SUB, Status};
use superluna_headless::Content;

#[derive(Deserialize)]
struct RollerTargets {
    roller_standing_kick_subpx: (i32, i32),
    roller_walk_into_kick_subpx: (i32, i32),
    roller_running_kick_subpx: (i32, i32),
    roller_sprinting_kick_subpx: (i32, i32),
    roller_post_kick_grace_frames: (i32, i32),
    roller_carry_center_dx_px: (i32, i32),
    roller_carry_above_feet_dy_px: (i32, i32),
    roller_carry_turnaround_frames: (i32, i32),
    roller_drop_stand_slide_px: (i32, i32),
    roller_drop_run_slide_px: (i32, i32),
    roller_drop_run_stop_frames: (i32, i32),
    roller_drop_sprint_slide_px: (i32, i32),
    roller_drop_sprint_stop_frames: (i32, i32),
    roller_toss_stand_peak_px: (i32, i32),
    roller_toss_stand_ascent_frames: (i32, i32),
    roller_toss_gravity_subpx: (i32, i32),
    roller_toss_terminal_fall_subpx: (i32, i32),
    roller_toss_run_air_vx_subpx: (i32, i32),
    roller_toss_run_air_distance_px: (i32, i32),
    roller_toss_run_land_slide_px: (i32, i32),
    roller_toss_sprint_air_vx_subpx: (i32, i32),
    roller_toss_sprint_air_distance_px: (i32, i32),
    roller_toss_sprint_land_slide_px: (i32, i32),
    roller_post_toss_grace_frames: (i32, i32),
}

fn roller_targets() -> RollerTargets {
    ron::from_str(include_str!("../../../content/feel_targets.ron")).unwrap()
}

fn in_range(name: &str, v: i32, (lo, hi): (i32, i32)) {
    assert!(lo <= v && v <= hi, "{name} = {v}, target {lo}..={hi}");
}

fn content() -> Content {
    Content::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")).unwrap()
}

fn arena(rows: &[&str]) -> (Content, Game) {
    let content = content();
    let entities = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/entities.ron"),
    )
    .unwrap();
    let level_ron = format!(
        "(id: \"test\", name: \"Test\", legend: {{ 'r': \"roller\" }}, rows: [{}])",
        rows.iter()
            .map(|r| format!("{r:?}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    let level = Arc::new(Level::parse(&level_ron, &entities).unwrap());
    let game = Game::new(level, content.feel.clone(), 0, &content.scripts);
    (content, game)
}

fn step_n(game: &mut Game, content: &Content, buttons: &str, frames: usize) {
    let b = Buttons::parse(buttons).unwrap();
    for _ in 0..frames {
        game.step(b, &content.scripts);
    }
}

#[test]
fn walking_roller_hurts_player_on_side_contact() {
    let (c, mut g) = arena(&["................", "..P...r.........", "################"]);
    step_n(&mut g, &c, "R", 90);
    assert_eq!(g.state.status, Status::Dead);
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn stomp_curls_roller_and_bounces_without_auto_kick() {
    let (c, mut g) = arena(&[
        "................",
        "......P.........",
        "................",
        "......r.........",
        "################",
    ]);
    // Fall onto the walking roller and wait past bounce-off.
    let mut stomped = false;
    for _ in 0..80 {
        g.step(Buttons::NONE, &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            stomped = true;
            assert!(g.state.player.vy < 0, "player should bounce on stomp");
            break;
        }
    }
    assert!(stomped, "roller should curl when stomped");

    // Hold jump + left while rising so the player clears the curled roller cleanly without landing on it.
    step_n(&mut g, &c, "LJ", 25);
    assert_eq!(g.state.status, Status::Playing);
    assert_eq!(g.state.entities.len(), 1);
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(1));
    assert_eq!(g.state.entities[0].vx, 0);
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn kick_curled_roller_rolls_bounces_off_wall_and_hurts_on_rebound() {
    let (c, mut g) = arena(&[
        "................",
        ".....P..........",
        "................",
        ".....r.....#....",
        "################",
    ]);
    // Stomp the roller into curled state (hold jump so we get a high bounce to clear it).
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            break;
        }
    }
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(1));

    // Bounce far to the left and land cleanly to the left of the curled roller.
    step_n(&mut g, &c, "L", 30);
    step_n(&mut g, &c, "-", 25);
    assert_eq!(g.state.status, Status::Playing);
    assert!(g.state.player.on_ground);
    assert_eq!(
        g.state.entities[0].vars.get("state").copied(),
        Some(1),
        "roller should still be curled before kicking"
    );
    assert!(g.state.player.x < g.state.entities[0].x);

    // Walk right into the curled roller to kick it rightward.
    let mut kicked = false;
    for _ in 0..80 {
        g.step(Buttons::parse("R").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(2) {
            kicked = true;
            break;
        }
    }
    assert!(
        kicked,
        "touching curled roller from the side should kick it"
    );
    assert_eq!(
        g.state.status,
        Status::Playing,
        "kicking should not hurt player"
    );
    assert!(
        g.state.entities[0].vx > 0,
        "kicked from left should roll right"
    );

    // Stand still: roller hits the wall at col 11, reverses left, and hurts the player from the side.
    let mut reversed = false;
    for _ in 0..120 {
        g.step(Buttons::NONE, &c.scripts);
        if g.state.entities[0].vx < 0 {
            reversed = true;
        }
        if g.state.status == Status::Dead {
            break;
        }
    }
    assert!(reversed, "rolling roller should bounce off the wall");
    assert_eq!(
        g.state.status,
        Status::Dead,
        "being hit from the side by a rolling roller should hurt the player"
    );
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn stomp_rolling_roller_stops_it() {
    let (c, mut g) = arena(&[
        "........................",
        "....P...................",
        "........................",
        "....r.............#.....",
        "########################",
    ]);
    // Stomp roller to curl it.
    for _ in 0..60 {
        g.step(Buttons::NONE, &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            break;
        }
    }
    // Move left, land, kick it right, then immediately jump and chase to stomp the returning roller.
    step_n(&mut g, &c, "L", 24);
    step_n(&mut g, &c, "-", 20);
    for _ in 0..80 {
        g.step(Buttons::parse("R").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(2) {
            break;
        }
    }
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(2));

    // Wait for it to bounce off the right wall and come back, then jump onto it.
    let mut stopped = false;
    for _ in 0..200 {
        let e = &g.state.entities[0];
        let p = &g.state.player;
        let dx = e.x - p.x;
        // When the returning roller approaches from the right, jump up to land on top of it.
        let btn = if e.vx < 0 && dx > 0 && dx < 48 * 256 && p.on_ground {
            Buttons::parse("J").unwrap()
        } else {
            Buttons::NONE
        };
        g.step(btn, &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            stopped = true;
            assert!(
                g.state.player.vy < 0,
                "player should bounce when stopping roller"
            );
            break;
        }
    }
    assert!(stopped, "jumping on a rolling roller should stop it");

    // Steer left and hold jump out of its way so we clear it cleanly and confirm it stays stopped.
    step_n(&mut g, &c, "LJ", 20);
    assert_eq!(g.state.status, Status::Playing);
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(1));
    assert_eq!(g.state.entities[0].vx, 0);
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn idle_curled_roller_returns_to_walking() {
    let (c, mut g) = arena(&[
        "................",
        "......P.........",
        "................",
        "......r.........",
        "################",
    ]);
    // Stomp roller to curl it (hold jump for a high bounce to clear it).
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            break;
        }
    }
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(1));

    // Move far left and land away from it so we don't touch it.
    step_n(&mut g, &c, "L", 35);
    step_n(&mut g, &c, "-", 20);
    let curled_x = g.state.entities[0].x;
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(1));

    // Wait long enough for the wake timer (300 frames) to expire and for it to walk.
    step_n(&mut g, &c, "-", 320);
    assert_eq!(g.state.status, Status::Playing);
    assert_eq!(
        g.state.entities[0].vars.get("state").copied(),
        Some(0),
        "curled roller should wake up back into walking state"
    );
    assert_ne!(g.state.entities[0].vx, 0, "woken roller should walk again");
    assert_ne!(g.state.entities[0].x, curled_x, "woken roller should move");
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn carry_while_holding_run_and_release_to_kick_off_ledge() {
    let (c, mut g) = arena(&[
        "........................",
        ".............P..........",
        "........................",
        ".............r..........",
        "#################.......",
        "........................",
        "........................",
        "########################",
    ]);
    // Stomp roller to curl it (hold jump to clear it to the left).
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            break;
        }
    }
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(1));

    // Move left and land.
    step_n(&mut g, &c, "L", 35);
    step_n(&mut g, &c, "-", 20);
    assert!(g.state.player.on_ground);
    let start_y = g.state.entities[0].y;

    // Run right into the curled roller while holding RUN (X) to pick it up.
    let mut picked_up = false;
    for _ in 0..100 {
        g.step(Buttons::parse("RX").unwrap(), &c.scripts);
        if g.state.player.carrying == Some(g.state.entities[0].id) {
            picked_up = true;
            break;
        }
    }
    assert!(
        picked_up,
        "holding RUN when touching curled roller should carry it"
    );
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(3));
    assert!(
        g.state.entities[0].x > g.state.player.x,
        "carried roller should sit in front of player facing right"
    );

    // Jump and turn left while still holding RUN: roller follows smoothly onto the left side.
    step_n(&mut g, &c, "LXJ", 12);
    assert_eq!(g.state.player.carrying, Some(g.state.entities[0].id));
    assert!(
        g.state.entities[0].x < g.state.player.x,
        "carried roller should flip to the left side when facing left"
    );

    // Turn back right and land while still carrying, then release RUN to kick it rightward.
    step_n(&mut g, &c, "RX", 15);
    assert_eq!(g.state.player.carrying, Some(g.state.entities[0].id));
    step_n(&mut g, &c, "R", 1);
    assert_eq!(
        g.state.player.carrying, None,
        "releasing RUN should release roller"
    );
    assert_eq!(
        g.state.entities[0].vars.get("state").copied(),
        Some(2),
        "releasing without DOWN should kick roller into rolling state"
    );
    assert!(
        g.state.entities[0].vx > 0,
        "released roller should roll in the player's facing direction"
    );

    // Back off before the ledge and let the kicked roller roll off the ledge onto the lower floor.
    step_n(&mut g, &c, "L", 25);
    step_n(&mut g, &c, "-", 70);
    assert_eq!(
        g.state.status,
        Status::Playing,
        "releasing a carried roller should not hurt the player"
    );
    assert!(
        g.state.entities[0].y > start_y,
        "rolling roller should roll off the ledge and fall to the lower floor"
    );
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn holding_down_on_release_puts_roller_down_gently() {
    let (c, mut g) = arena(&[
        "................",
        "......P.........",
        "................",
        "......r.........",
        "################",
    ]);
    // Stomp roller to curl it, move left, then pick it up while holding RUN.
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            break;
        }
    }
    step_n(&mut g, &c, "L", 30);
    step_n(&mut g, &c, "-", 20);
    for _ in 0..80 {
        g.step(Buttons::parse("RX").unwrap(), &c.scripts);
        if g.state.player.carrying.is_some() {
            break;
        }
    }
    assert_eq!(g.state.player.carrying, Some(g.state.entities[0].id));

    // Stop moving completely while still holding RUN, then hold DOWN and release RUN.
    step_n(&mut g, &c, "X", 40);
    assert!(g.state.player.on_ground);
    assert_eq!(g.state.player.vx, 0);
    step_n(&mut g, &c, "D", 1);

    assert_eq!(g.state.player.carrying, None);
    assert_eq!(
        g.state.entities[0].vars.get("state").copied(),
        Some(1),
        "releasing while holding DOWN should keep roller curled"
    );
    assert_eq!(
        g.state.entities[0].vx, 0,
        "gentle put-down should have zero vx"
    );

    // Standing still for a bit: it stays put without auto-kicking or hurting the player.
    let dropped_x = g.state.entities[0].x;
    step_n(&mut g, &c, "-", 30);
    assert_eq!(g.state.status, Status::Playing);
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(1));
    assert_eq!(g.state.entities[0].x, dropped_x);

    // Stepping away and walking back without RUN kicks it normally.
    step_n(&mut g, &c, "L", 20);
    step_n(&mut g, &c, "R", 40);
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(2));
    assert!(g.state.entities[0].vx > 0);
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn releasing_against_wall_does_not_embed_roller() {
    let (c, mut g) = arena(&[
        "................",
        ".....P..........",
        "................",
        ".....r.....#....",
        "################",
    ]);
    // Stomp, clear left, pick up while holding RUN.
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            break;
        }
    }
    step_n(&mut g, &c, "L", 30);
    step_n(&mut g, &c, "-", 20);
    for _ in 0..80 {
        g.step(Buttons::parse("RX").unwrap(), &c.scripts);
        if g.state.player.carrying.is_some() {
            break;
        }
    }
    assert!(g.state.player.carrying.is_some());

    // Walk all the way flush against the wall at col 11 while carrying.
    step_n(&mut g, &c, "RX", 60);
    let wall_x = 11 * 16 * 256;

    // Gentle put-down right against the wall: must stay outside the solid tile and not auto-kick.
    step_n(&mut g, &c, "D", 1);
    assert_eq!(g.state.player.carrying, None);
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(1));
    assert!(
        g.state.entities[0].x + 14 * 256 <= wall_x,
        "dropped roller must not clip into the solid wall"
    );
    step_n(&mut g, &c, "-", 15);
    assert_eq!(g.state.status, Status::Playing);
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(1));

    // Pick it back up and kick-release right against the wall: bounces back left cleanly.
    step_n(&mut g, &c, "RX", 5);
    assert!(g.state.player.carrying.is_some());
    step_n(&mut g, &c, "-", 1);
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(2));
    assert!(
        g.state.entities[0].x + 14 * 256 <= wall_x,
        "kicked roller must not clip into the solid wall"
    );
    step_n(&mut g, &c, "-", 4);
    assert!(
        g.state.entities[0].vx < 0,
        "roller kicked flush against a right wall should bounce left"
    );
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn holding_up_on_release_tosses_roller_upward_and_lands_curled() {
    let (c, mut g) = arena(&[
        "........................",
        "........................",
        "........................",
        "........................",
        "........................",
        "............=====.......",
        "......P.................",
        "........................",
        "......r.................",
        "########################",
    ]);
    // Stomp roller to curl it, clear left, then pick it up while holding RUN.
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            break;
        }
    }
    step_n(&mut g, &c, "L", 30);
    step_n(&mut g, &c, "-", 20);
    for _ in 0..80 {
        g.step(Buttons::parse("RX").unwrap(), &c.scripts);
        if g.state.player.carrying.is_some() {
            break;
        }
    }
    assert_eq!(g.state.player.carrying, Some(g.state.entities[0].id));

    // Run right briefly, then release RUN while holding UP to toss it up and forward.
    step_n(&mut g, &c, "RX", 12);
    let release_x = g.state.entities[0].x;
    let release_y = g.state.entities[0].y;
    step_n(&mut g, &c, "U", 1);

    assert_eq!(g.state.player.carrying, None);
    assert_eq!(
        g.state.entities[0].vars.get("state").copied(),
        Some(1),
        "upward toss should stay in curled state"
    );
    assert!(
        g.state.entities[0].vy < 0,
        "upward toss should launch upward"
    );
    assert!(
        g.state.entities[0].vx > 0,
        "upward toss while running right should inherit forward momentum"
    );

    // Track peak height and let it arc and land.
    let mut min_y = g.state.entities[0].y;
    for _ in 0..90 {
        g.step(Buttons::NONE, &c.scripts);
        min_y = min_y.min(g.state.entities[0].y);
    }
    let rise_px = (release_y - min_y) / 256;
    assert!(
        rise_px >= 48,
        "upward toss should arc at least 3 tiles high (got {rise_px} px)"
    );
    assert!(
        g.state.entities[0].x > release_x,
        "tossed roller should travel forward along its arc"
    );
    assert!(
        g.state.entities[0].on_ground,
        "tossed roller should land on ground or platform"
    );
    assert_eq!(
        g.state.entities[0].vars.get("state").copied(),
        Some(1),
        "tossed roller should remain curled after landing"
    );
    assert_eq!(
        g.state.entities[0].vx, 0,
        "tossed roller should stop horizontally once it lands"
    );
    assert_eq!(g.state.status, Status::Playing);
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn standing_upward_toss_can_be_caught_on_the_way_down() {
    let (c, mut g) = arena(&[
        "................",
        "................",
        "................",
        "................",
        "................",
        "......P.........",
        "................",
        "......r.........",
        "################",
    ]);
    // Stomp, clear left, pick up, come to a complete stop.
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            break;
        }
    }
    step_n(&mut g, &c, "L", 30);
    step_n(&mut g, &c, "-", 20);
    for _ in 0..80 {
        g.step(Buttons::parse("RX").unwrap(), &c.scripts);
        if g.state.player.carrying.is_some() {
            break;
        }
    }
    step_n(&mut g, &c, "X", 40);
    assert_eq!(g.state.player.vx, 0);

    // Toss straight up while standing still.
    step_n(&mut g, &c, "U", 1);
    assert_eq!(g.state.player.carrying, None);
    assert_eq!(g.state.entities[0].vx, 0);
    assert!(g.state.entities[0].vy < 0);

    // Hold RUN again while standing underneath to catch it on the way back down.
    let mut caught = false;
    for _ in 0..110 {
        g.step(Buttons::parse("X").unwrap(), &c.scripts);
        if g.state.player.carrying == Some(g.state.entities[0].id) {
            caught = true;
            break;
        }
    }
    assert!(
        caught,
        "holding RUN under a falling tossed roller should catch it"
    );
    assert_eq!(g.state.status, Status::Playing);
    assert!(g.state.script_errors.is_empty());
}

/// Long flat runway with a carried roller ready to test kick, drop, toss, and carry feel targets.
fn flat_carrying_roller(width: usize, player_col: usize) -> (Content, Game) {
    let mut rows = vec![".".repeat(width); 18];
    rows[13].replace_range(player_col..player_col + 1, "P");
    rows[15].replace_range(player_col..player_col + 1, "r");
    rows[16] = "#".repeat(width);
    rows[17] = "#".repeat(width);
    let row_refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    let (c, mut g) = arena(&row_refs);
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            break;
        }
    }
    step_n(&mut g, &c, "L", 30);
    step_n(&mut g, &c, "-", 25);
    for _ in 0..90 {
        g.step(Buttons::parse("RX").unwrap(), &c.scripts);
        if g.state.player.carrying == Some(g.state.entities[0].id) {
            break;
        }
    }
    assert_eq!(g.state.player.carrying, Some(g.state.entities[0].id));
    step_n(&mut g, &c, "X", 45);
    assert_eq!(g.state.player.vx, 0);
    assert!(g.state.player.on_ground);
    (c, g)
}

#[test]
fn feel_targets_roller_kick_speeds_rebound_and_grace() {
    let t = roller_targets();

    // 1. Standing kick release
    {
        let (c, mut g) = flat_carrying_roller(60, 12);
        step_n(&mut g, &c, "-", 1);
        let vx = g.state.entities[0].vx;
        in_range("roller standing kick", vx, t.roller_standing_kick_subpx);
        let grace = g.state.entities[0].vars.get("grace").copied().unwrap_or(0) as i32;
        in_range(
            "roller post-kick grace",
            grace,
            t.roller_post_kick_grace_frames,
        );
    }

    // 2. Walk-into stationary curled roller kick
    {
        let (c, mut g) = flat_carrying_roller(60, 12);
        step_n(&mut g, &c, "D", 1);
        step_n(&mut g, &c, "L", 25);
        step_n(&mut g, &c, "-", 20);
        for _ in 0..80 {
            g.step(Buttons::parse("R").unwrap(), &c.scripts);
            if g.state.entities[0].vars.get("state").copied() == Some(2) {
                break;
            }
        }
        in_range(
            "roller walk-into kick",
            g.state.entities[0].vx,
            t.roller_walk_into_kick_subpx,
        );
    }

    // 3. Running release kick + wall rebound speed preservation
    {
        let (c, mut g) = flat_carrying_roller(60, 10);
        step_n(&mut g, &c, "RX", 55);
        assert_eq!(g.state.player.vx, c.feel.run_max);
        step_n(&mut g, &c, "R", 1);
        let kick_vx = g.state.entities[0].vx;
        in_range("roller running kick", kick_vx, t.roller_running_kick_subpx);
        // Let it roll to the right level boundary and rebound left: must preserve boosted speed.
        step_n(&mut g, &c, "L", 20);
        let mut rebound_vx = 0;
        for _ in 0..260 {
            g.step(Buttons::NONE, &c.scripts);
            if g.state.entities[0].vx < 0 {
                rebound_vx = g.state.entities[0].vx;
                break;
            }
        }
        assert_eq!(
            rebound_vx, -kick_vx,
            "wall rebound should preserve full momentum-scaled kick speed"
        );
    }

    // 4. Sprinting release kick
    {
        let (c, mut g) = flat_carrying_roller(120, 10);
        step_n(&mut g, &c, "RX", 115);
        assert_eq!(g.state.player.vx, c.feel.sprint_max);
        step_n(&mut g, &c, "R", 1);
        in_range(
            "roller sprinting kick",
            g.state.entities[0].vx,
            t.roller_sprinting_kick_subpx,
        );
    }
}

#[test]
fn feel_targets_roller_carry_anchor_turnaround_and_movement() {
    let t = roller_targets();
    let (c, mut g) = flat_carrying_roller(120, 14);

    // Carry anchor offsets while facing right
    let p = &g.state.player;
    let e = &g.state.entities[0];
    let p_cx = p.x + c.feel.player_w * SUB / 2;
    let e_cx = e.x + 14 * SUB / 2;
    let dx_px = (e_cx - p_cx) / SUB;
    let dy_above_feet = ((p.y + c.feel.player_h * SUB) - (e.y + 14 * SUB)) / SUB;
    in_range("carry center dx", dx_px, t.roller_carry_center_dx_px);
    in_range(
        "carry above feet dy",
        dy_above_feet,
        t.roller_carry_above_feet_dy_px,
    );

    // Turnaround crossover frames when flipping direction
    let mut turn_frames = 0;
    for i in 1..=20 {
        g.step(Buttons::parse("LX").unwrap(), &c.scripts);
        let p = &g.state.player;
        let e = &g.state.entities[0];
        let p_cx = p.x + c.feel.player_w * SUB / 2;
        let e_cx = e.x + 14 * SUB / 2;
        let cur_dx = (e_cx - p_cx) / SUB;
        if cur_dx <= -dx_px {
            turn_frames = i - 1;
            break;
        }
    }
    in_range(
        "carry turnaround frames",
        turn_frames,
        t.roller_carry_turnaround_frames,
    );

    // Zero movement penalty while carrying: reaches full run_max and sprint_max
    let (c2, mut g2) = flat_carrying_roller(140, 10);
    step_n(&mut g2, &c2, "RX", 55);
    assert_eq!(g2.state.player.vx, c2.feel.run_max);
    step_n(&mut g2, &c2, "RX", 65);
    assert_eq!(g2.state.player.vx, c2.feel.sprint_max);
}

#[test]
fn feel_targets_roller_gentle_put_down_slides() {
    let t = roller_targets();

    let measure_drop = |run_frames: usize| -> (i32, i32) {
        let (c, mut g) = flat_carrying_roller(140, 10);
        if run_frames > 0 {
            step_n(&mut g, &c, "RX", run_frames);
        }
        let x0 = g.state.entities[0].x;
        step_n(&mut g, &c, "D", 1);
        let mut frames = 0;
        // Jump away left so the player never re-touches the sliding roller.
        for i in 1..=60 {
            g.step(Buttons::parse("LJ").unwrap(), &c.scripts);
            if g.state.entities[0].vx == 0 {
                frames = i;
                break;
            }
        }
        let slide_px = (g.state.entities[0].x - x0) / SUB;
        (slide_px, frames)
    };

    let (stand_dx, _) = measure_drop(0);
    in_range(
        "gentle drop stand slide",
        stand_dx,
        t.roller_drop_stand_slide_px,
    );

    let (run_dx, run_f) = measure_drop(55);
    in_range("gentle drop run slide", run_dx, t.roller_drop_run_slide_px);
    in_range(
        "gentle drop run stop frames",
        run_f,
        t.roller_drop_run_stop_frames,
    );

    let (sprint_dx, sprint_f) = measure_drop(115);
    in_range(
        "gentle drop sprint slide",
        sprint_dx,
        t.roller_drop_sprint_slide_px,
    );
    in_range(
        "gentle drop sprint stop frames",
        sprint_f,
        t.roller_drop_sprint_stop_frames,
    );
}

#[test]
fn feel_targets_roller_upward_toss_arcs_and_landing_slide() {
    let t = roller_targets();

    // 1. Standing upward toss: peak, ascent frames, gravity, terminal fall, post-toss grace
    {
        let (c, mut g) = flat_carrying_roller(80, 16);
        let y0 = g.state.entities[0].y;
        step_n(&mut g, &c, "U", 1);
        let grace = g.state.entities[0].vars.get("grace").copied().unwrap_or(0) as i32;
        in_range("post-toss grace", grace, t.roller_post_toss_grace_frames);

        let vy1 = g.state.entities[0].vy;
        let mut best_y = g.state.entities[0].y;
        let mut ascent_frames = 1;
        let mut g_measured = 0;
        let mut max_fall = 0;
        for i in 2..=140 {
            g.step(Buttons::parse("L").unwrap(), &c.scripts);
            let e = &g.state.entities[0];
            if i == 2 {
                g_measured = e.vy - vy1;
            }
            if e.y < best_y {
                best_y = e.y;
                ascent_frames = i;
            }
            max_fall = max_fall.max(e.vy);
            if e.on_ground {
                break;
            }
        }
        let peak_px = (y0 - best_y) / SUB;
        in_range("toss stand peak", peak_px, t.roller_toss_stand_peak_px);
        in_range(
            "toss stand ascent frames",
            ascent_frames,
            t.roller_toss_stand_ascent_frames,
        );
        in_range("toss gravity", g_measured, t.roller_toss_gravity_subpx);
        in_range(
            "toss terminal fall",
            max_fall,
            t.roller_toss_terminal_fall_subpx,
        );
    }

    // 2. Moving upward toss (run & sprint): inherited vx, air distance, and landing slide
    let measure_moving_toss = |run_frames: usize| -> (i32, i32, i32) {
        let (c, mut g) = flat_carrying_roller(160, 10);
        step_n(&mut g, &c, "RX", run_frames);
        let x0 = g.state.entities[0].x;
        step_n(&mut g, &c, "U", 1);
        let air_vx = g.state.entities[0].vx;
        let mut land_x = x0;
        let mut landed = false;
        for _ in 0..140 {
            g.step(Buttons::parse("L").unwrap(), &c.scripts);
            let e = &g.state.entities[0];
            if !landed && e.on_ground {
                landed = true;
                land_x = e.x;
            }
            if landed && e.vx == 0 {
                break;
            }
        }
        assert!(landed, "tossed roller should land on flat ground");
        let air_dx = (land_x - x0) / SUB;
        let slide_dx = (g.state.entities[0].x - land_x) / SUB;
        (air_vx, air_dx, slide_dx)
    };

    let (rvx, rair, rslide) = measure_moving_toss(55);
    in_range("toss run air vx", rvx, t.roller_toss_run_air_vx_subpx);
    in_range("toss run air dist", rair, t.roller_toss_run_air_distance_px);
    in_range(
        "toss run land slide",
        rslide,
        t.roller_toss_run_land_slide_px,
    );

    let (svx, sair, sslide) = measure_moving_toss(115);
    in_range("toss sprint air vx", svx, t.roller_toss_sprint_air_vx_subpx);
    in_range(
        "toss sprint air dist",
        sair,
        t.roller_toss_sprint_air_distance_px,
    );
    in_range(
        "toss sprint land slide",
        sslide,
        t.roller_toss_sprint_land_slide_px,
    );
}
