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
        "(id: \"test\", name: \"Test\", legend: {{ 'r': \"roller\", 'w': \"walker\", 'h': \"hopper\", 's': \"stone\" }}, rows: [{}])",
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
    // Stomp roller to curl it (hold jump to clear it cleanly to the left).
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            break;
        }
    }
    // Move left, land, kick it right, then jump to stomp the returning rolling roller.
    step_n(&mut g, &c, "L", 30);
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
        let btn = if e.vx < 0 && dx > 0 && dx < 68 * 256 && p.on_ground {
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

#[test]
fn rolling_roller_kills_walker_and_hopper_and_keeps_rolling() {
    let (c, mut g) = arena(&[
        "....................................",
        ".....P..............................",
        "....................................",
        ".....r..........w........h..........",
        "####################################",
    ]);
    // Stomp roller to curl it, clear left, land, then kick it right.
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state
            .entities
            .iter()
            .any(|e| e.kind == "roller" && e.vars.get("state").copied() == Some(1))
        {
            break;
        }
    }
    step_n(&mut g, &c, "L", 30);
    step_n(&mut g, &c, "-", 25);
    for _ in 0..80 {
        g.step(Buttons::parse("R").unwrap(), &c.scripts);
        if g.state
            .entities
            .iter()
            .any(|e| e.kind == "roller" && e.vars.get("state").copied() == Some(2))
        {
            break;
        }
    }
    let roller_id = g
        .state
        .entities
        .iter()
        .find(|e| e.kind == "roller")
        .unwrap()
        .id;
    let kick_vx = g
        .state
        .entities
        .iter()
        .find(|e| e.id == roller_id)
        .unwrap()
        .vx;
    assert!(kick_vx > 0);

    // Let the rolling roller plow through both the walker and the hopper.
    step_n(&mut g, &c, "-", 160);
    assert_eq!(g.state.status, Status::Playing);
    assert!(
        !g.state.entities.iter().any(|e| e.kind == "walker"),
        "rolling roller should kill the walker"
    );
    assert!(
        !g.state.entities.iter().any(|e| e.kind == "hopper"),
        "rolling roller should kill the hopper"
    );
    let roller = g
        .state
        .entities
        .iter()
        .find(|e| e.id == roller_id)
        .expect("rolling roller should survive killing other enemies");
    assert_eq!(roller.vars.get("state").copied(), Some(2));
    assert_eq!(
        roller.vx.abs(),
        kick_vx,
        "rolling roller should keep its speed after killing enemies"
    );
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn rolling_roller_kills_walking_and_curled_rollers_and_keeps_rolling() {
    // 1. Kicked roller hits a walking roller: walking roller dies, kicked roller keeps rolling.
    {
        let (c, mut g) = arena(&[
            "................................",
            ".....P..........................",
            "................................",
            ".....r.............r............",
            "################################",
        ]);
        for _ in 0..60 {
            g.step(Buttons::parse("J").unwrap(), &c.scripts);
            if g.state.entities[0].vars.get("state").copied() == Some(1) {
                break;
            }
        }
        let kicker_id = g.state.entities[0].id;
        let victim_id = g.state.entities[1].id;
        step_n(&mut g, &c, "L", 30);
        step_n(&mut g, &c, "-", 25);
        for _ in 0..80 {
            g.step(Buttons::parse("R").unwrap(), &c.scripts);
            if g.state.entities[0].vars.get("state").copied() == Some(2) {
                break;
            }
        }
        step_n(&mut g, &c, "-", 100);
        assert!(
            !g.state.entities.iter().any(|e| e.id == victim_id),
            "rolling roller should kill walking roller"
        );
        let kicker = g
            .state
            .entities
            .iter()
            .find(|e| e.id == kicker_id)
            .expect("kicked roller should survive");
        assert_eq!(kicker.vars.get("state").copied(), Some(2));
        assert!(g.state.script_errors.is_empty());
    }

    // 2. Kicked roller hits a stationary curled roller: curled roller dies, kicked roller survives.
    {
        let (c, mut g) = arena(&[
            "................................",
            ".....P..........................",
            "................................",
            ".....r.............r............",
            "################################",
        ]);
        for _ in 0..60 {
            g.step(Buttons::parse("J").unwrap(), &c.scripts);
            if g.state.entities[0].vars.get("state").copied() == Some(1) {
                break;
            }
        }
        let kicker_id = g.state.entities[0].id;
        let curled_id = g.state.entities[1].id;
        // Put the second roller into stationary curled state.
        let second = g
            .state
            .entities
            .iter_mut()
            .find(|e| e.id == curled_id)
            .unwrap();
        second.vars.insert("state".into(), 1);
        second.vars.insert("timer".into(), 300);
        second.vx = 0;

        step_n(&mut g, &c, "L", 30);
        step_n(&mut g, &c, "-", 25);
        for _ in 0..80 {
            g.step(Buttons::parse("R").unwrap(), &c.scripts);
            if g.state.entities[0].vars.get("state").copied() == Some(2) {
                break;
            }
        }
        step_n(&mut g, &c, "-", 120);
        assert!(
            !g.state.entities.iter().any(|e| e.id == curled_id),
            "rolling roller should kill stationary curled roller"
        );
        let kicker = g
            .state
            .entities
            .iter()
            .find(|e| e.id == kicker_id)
            .expect("kicked roller should survive hitting a stationary curled roller");
        assert_eq!(kicker.vars.get("state").copied(), Some(2));
        assert!(g.state.script_errors.is_empty());
    }
}

#[test]
fn two_rolling_rollers_destroy_each_other() {
    let (c, mut g) = arena(&[
        "................................",
        ".P..............................",
        "................................",
        "......r..............r..........",
        "################################",
    ]);
    // Set both rollers into ROLL state heading straight toward each other.
    g.state.entities[0].vars.insert("state".into(), 2);
    g.state.entities[0].vars.insert("dir".into(), 1);
    g.state.entities[0].vars.insert("roll_speed".into(), 736);
    g.state.entities[0].vx = 736;

    g.state.entities[1].vars.insert("state".into(), 2);
    g.state.entities[1].vars.insert("dir".into(), -1);
    g.state.entities[1].vars.insert("roll_speed".into(), 736);
    g.state.entities[1].vx = -736;

    step_n(&mut g, &c, "-", 60);
    assert!(
        g.state.entities.is_empty(),
        "two rolling rollers colliding head-on should both be removed"
    );
    assert_eq!(g.state.status, Status::Playing);
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn stationary_curled_and_walking_rollers_do_not_kill_enemies() {
    // 1. Walking roller and walker cross paths safely.
    {
        let (c, mut g) = arena(&[
            "........................",
            ".P......................",
            "........................",
            "......r.....w...........",
            "########################",
        ]);
        // Send the roller walking right toward the leftward-walking walker.
        g.state.entities[0].vars.insert("dir".into(), 1);
        step_n(&mut g, &c, "-", 160);
        assert_eq!(
            g.state.entities.len(),
            2,
            "walking roller should not kill another enemy"
        );
        assert!(g.state.script_errors.is_empty());
    }

    // 2. Stationary curled roller and walker cross paths safely.
    {
        let (c, mut g) = arena(&[
            "........................",
            ".P......................",
            "........................",
            "........r..w............",
            "########################",
        ]);
        // Let both settle on the ground, then curl the roller in place.
        step_n(&mut g, &c, "-", 2);
        g.state.entities[0].vars.insert("state".into(), 1);
        g.state.entities[0].vars.insert("timer".into(), 300);
        g.state.entities[0].vx = 0;

        let roller_x = g.state.entities[0].x;
        let mut crossed = false;
        for _ in 0..240 {
            g.step(Buttons::NONE, &c.scripts);
            if let Some(w) = g.state.entities.iter().find(|e| e.kind == "walker")
                && w.x < roller_x - 14 * SUB
            {
                crossed = true;
                break;
            }
        }
        assert!(crossed, "walker should walk past stationary curled roller");
        assert_eq!(
            g.state.entities.len(),
            2,
            "stationary curled roller should not kill a passing walker"
        );
        assert!(g.state.script_errors.is_empty());
    }
}

#[test]
fn upward_tossed_roller_kills_enemy_above() {
    let (c, mut g) = arena(&[
        "........................",
        "........................",
        "........................",
        ".......w................",
        ".......=................",
        "........................",
        "......P.................",
        "........................",
        "......r.................",
        "########################",
    ]);
    // Stomp roller, clear left, pick it up, stand directly beneath the penned walker, and toss up.
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state
            .entities
            .iter()
            .any(|e| e.kind == "roller" && e.vars.get("state").copied() == Some(1))
        {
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

    // Align carried roller under the walker at col 7 and stop moving.
    let target_x = 7 * 16 * SUB;
    for _ in 0..60 {
        let rx = g
            .state
            .entities
            .iter()
            .find(|e| e.kind == "roller")
            .unwrap()
            .x;
        let btn = if rx < target_x - 2 * SUB {
            "RX"
        } else if rx > target_x + 2 * SUB {
            "LX"
        } else {
            "X"
        };
        step_n(&mut g, &c, btn, 1);
    }
    step_n(&mut g, &c, "X", 35);
    assert_eq!(g.state.player.vx, 0);

    // Toss straight up into the walker on the platform above.
    step_n(&mut g, &c, "U", 1);
    step_n(&mut g, &c, "-", 60);
    assert!(
        !g.state.entities.iter().any(|e| e.kind == "walker"),
        "upward-tossed roller should kill the enemy above"
    );
    assert_eq!(g.state.status, Status::Playing);
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn rolling_roller_spares_non_harmful_entity() {
    let content = content();
    let entities = r#"{
        "roller": (script: "roller", w: 14, h: 14, gravity_accel: Some(48), max_fall: Some(1024)),
        "prop": (script: "walker", w: 14, h: 14, stompable: false, harmful: false),
    }"#;
    let level_ron = format!(
        "(id: \"test\", name: \"Test\", legend: {{ 'r': \"roller\", 'o': \"prop\" }}, rows: [{:?},{:?},{:?},{:?},{:?}])",
        "........................",
        ".P......................",
        "........................",
        "....r.......o...........",
        "########################",
    );
    let level = Arc::new(Level::parse(&level_ron, entities).unwrap());
    let mut g = Game::new(level, content.feel.clone(), 0, &content.scripts);
    g.state.entities[0].vars.insert("state".into(), 2);
    g.state.entities[0].vars.insert("dir".into(), 1);
    g.state.entities[0].vars.insert("roll_speed".into(), 736);
    g.state.entities[0].vx = 736;

    step_n(&mut g, &content, "-", 80);
    assert!(
        g.state.entities.iter().any(|e| e.kind == "prop"),
        "rolling roller should not kill non-harmful entities"
    );
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn jumping_on_still_curled_roller_kicks_without_bouncing() {
    let (c, mut g) = arena(&[
        "........................",
        "......P.................",
        "........................",
        "......r.................",
        "########################",
    ]);
    // Put the roller into stationary curled state on the ground before the player lands on it.
    step_n(&mut g, &c, "-", 2);
    g.state.entities[0].vars.insert("state".into(), 1);
    g.state.entities[0].vars.insert("timer".into(), 300);
    g.state.entities[0].vx = 0;

    // Fall straight down onto the still-standing curled roller while holding JUMP.
    let mut kicked = false;
    for _ in 0..80 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(2) {
            kicked = true;
            assert!(
                g.state.player.vy >= 0,
                "jumping on a still-standing curled roller must not bounce the player upward (vy={})",
                g.state.player.vy
            );
            break;
        }
    }
    assert!(
        kicked,
        "landing on a still-standing curled roller should kick it"
    );
    // Player continues falling cleanly onto the ground without re-stomping or dying.
    step_n(&mut g, &c, "-", 20);
    assert_eq!(g.state.status, Status::Playing);
    assert!(g.state.player.on_ground);
    assert_eq!(
        g.state.entities[0].vars.get("state").copied(),
        Some(2),
        "kicked roller should keep rolling after player lands past it"
    );
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn jumping_on_still_curled_roller_with_run_picks_it_up_without_bouncing() {
    let (c, mut g) = arena(&[
        "........................",
        "......P.................",
        "........................",
        "......r.................",
        "########################",
    ]);
    step_n(&mut g, &c, "-", 2);
    g.state.entities[0].vars.insert("state".into(), 1);
    g.state.entities[0].vars.insert("timer".into(), 300);
    g.state.entities[0].vx = 0;

    let mut picked_up = false;
    for _ in 0..80 {
        g.step(Buttons::parse("XJ").unwrap(), &c.scripts);
        if g.state.player.carrying == Some(g.state.entities[0].id) {
            picked_up = true;
            assert!(
                g.state.player.vy >= 0,
                "picking up a still-standing curled roller from above must not bounce the player"
            );
            break;
        }
    }
    assert!(
        picked_up,
        "landing on a still-standing curled roller while holding RUN should carry it"
    );
    assert_eq!(g.state.status, Status::Playing);
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn running_into_enemy_while_carrying_roller_destroys_both_and_spares_player() {
    let (c, mut g) = arena(&[
        "................................",
        "......P.........................",
        "................................",
        "......r............w............",
        "################################",
    ]);
    // Stomp roller to curl it, clear left, pick it up.
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            break;
        }
    }
    step_n(&mut g, &c, "L", 30);
    step_n(&mut g, &c, "-", 25);
    for _ in 0..80 {
        g.step(Buttons::parse("RX").unwrap(), &c.scripts);
        if g.state.player.carrying.is_some() {
            break;
        }
    }
    assert!(g.state.player.carrying.is_some());

    // Run straight into the walker while holding the roller in front of the player.
    step_n(&mut g, &c, "RX", 110);
    assert_eq!(
        g.state.status,
        Status::Playing,
        "carrying a roller into an enemy from the front should spare the player"
    );
    assert_eq!(
        g.state.player.carrying, None,
        "carried roller should be destroyed on impact"
    );
    assert!(
        g.state.entities.is_empty(),
        "both the carried roller and the enemy should be removed (remaining: {:?})",
        g.state.entities.iter().map(|e| &e.kind).collect::<Vec<_>>()
    );
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn enemy_hitting_back_of_player_carrying_roller_still_hurts() {
    let (c, mut g) = arena(&[
        "................................",
        "..........P.....................",
        "................................",
        "..w.......r.....................",
        "################################",
    ]);
    // Stomp roller, clear left, pick it up, then face right while a walker approaches from behind.
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state
            .entities
            .iter()
            .any(|e| e.kind == "roller" && e.vars.get("state").copied() == Some(1))
        {
            break;
        }
    }
    step_n(&mut g, &c, "L", 28);
    step_n(&mut g, &c, "-", 20);
    for _ in 0..80 {
        g.step(Buttons::parse("RX").unwrap(), &c.scripts);
        if g.state.player.carrying.is_some() {
            break;
        }
    }
    assert!(g.state.player.carrying.is_some());
    // Walk right and pick up the roller, then confirm walker hits player from behind.
    let walker = g
        .state
        .entities
        .iter_mut()
        .find(|e| e.kind == "walker")
        .unwrap();
    // Place walker behind the player (to the left) walking rightward toward the player's back.
    walker.x = g.state.player.x - 40 * SUB;
    walker.vars.insert("dir".into(), 1);

    step_n(&mut g, &c, "X", 200);
    assert_eq!(
        g.state.status,
        Status::Dead,
        "an enemy hitting the player from behind while carrying a roller should still hurt"
    );
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn stone_block_is_solid_for_standing_jumping_and_turns_enemies_around() {
    let (c, mut g) = arena(&[
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        ".....P...s...w..................",
        "################################",
    ]);
    // Let the walker approach the resting stone block from the right and turn around.
    step_n(&mut g, &c, "-", 260);
    let walker = g
        .state
        .entities
        .iter()
        .find(|e| e.kind == "walker")
        .expect("walker should stay alive when hitting resting stone");
    assert_eq!(
        walker.vars.get("dir").copied(),
        Some(1),
        "walker should turn around after encountering the solid stone block"
    );
    let stone_x = g
        .state
        .entities
        .iter()
        .find(|e| e.kind == "stone")
        .unwrap()
        .x;
    assert!(
        walker.x >= stone_x + 16 * SUB,
        "walker should not pass through the stone block"
    );

    // Walk up near the stone block, hop onto it, land, and jump off while holding RUN.
    step_n(&mut g, &c, "R", 45);
    step_n(&mut g, &c, "RJ", 8);
    step_n(&mut g, &c, "R", 6);
    step_n(&mut g, &c, "-", 35);
    assert!(
        g.state.player.on_ground,
        "player should land on top of stone block"
    );
    let ground_feet_y = 9 * 16 * SUB;
    let on_stone_feet_y = g.state.player.y + g.player_h_sub();
    assert_eq!(
        ground_feet_y - on_stone_feet_y,
        16 * SUB,
        "standing on stone block should elevate player by 16 px"
    );

    // Hold RUN + JUMP from on top of the stone block: must NOT grab the stone under feet,
    // and peak height should be ~16 px higher than a normal ground standing jump.
    let mut min_y = g.state.player.y;
    for _ in 0..45 {
        g.step(Buttons::parse("XJ").unwrap(), &c.scripts);
        min_y = min_y.min(g.state.player.y);
    }
    assert_eq!(
        g.state.player.carrying, None,
        "holding RUN while jumping off top of stone block should not pick it up"
    );
    let peak_above_ground_px = (ground_feet_y - (min_y + g.player_h_sub())) / SUB;
    assert!(
        peak_above_ground_px >= 75,
        "jumping off stone block should reach extra high (got {peak_above_ground_px} px)"
    );
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn stone_block_heavy_throw_reaches_short_distance_and_kills_enemies() {
    let (c, mut g) = arena(&[
        "................................",
        "................................",
        "................................",
        "....P...s..w....................",
        "################################",
    ]);
    // Walk right holding RUN to pick up the stone block.
    let mut picked = false;
    for _ in 0..80 {
        g.step(Buttons::parse("RX").unwrap(), &c.scripts);
        if g.state.player.carrying.is_some() {
            picked = true;
            break;
        }
    }
    assert!(
        picked,
        "walking into stone block while holding RUN should pick it up"
    );

    // Stand still while carrying, position the walker right in front of the throw, then release RUN.
    step_n(&mut g, &c, "X", 35);
    assert_eq!(g.state.player.vx, 0);
    let release_x = g
        .state
        .entities
        .iter()
        .find(|e| e.kind == "stone")
        .unwrap()
        .x;
    let walker = g
        .state
        .entities
        .iter_mut()
        .find(|e| e.kind == "walker")
        .unwrap();
    walker.x = release_x + 22 * SUB;
    walker.vars.insert("dir".into(), 1);
    step_n(&mut g, &c, "-", 1);
    assert_eq!(g.state.player.carrying, None);

    // Let the heavy throw arc, crush the nearby walker, and slide to a short rest.
    step_n(&mut g, &c, "-", 40);
    assert_eq!(g.state.status, Status::Playing);
    assert!(
        !g.state.entities.iter().any(|e| e.kind == "walker"),
        "enemy caught in thrown stone block should die"
    );
    let stone = g
        .state
        .entities
        .iter()
        .find(|e| e.kind == "stone")
        .expect("stone block should survive after crushing an enemy");
    assert!(stone.on_ground);
    assert_eq!(stone.vx, 0);
    let throw_dist_px = (stone.x - release_x) / SUB;
    assert!(
        (10..=42).contains(&throw_dist_px),
        "standing heavy stone throw should travel only a short distance (got {throw_dist_px} px)"
    );
    assert!(g.state.script_errors.is_empty());
}

#[test]
fn shell_jump_off_wall_reaches_high_ledge() {
    // Ground is at row 13; a vertical bounce wall sits at cols 18-19 (rows 4..10) with an open
    // 2-tile archway at rows 11-12, and a high optional ledge sits at row 5 (8 tiles = 128 px
    // above ground, unreachable by a ~5-tile running jump).
    let (c, mut g) = arena(&[
        "............................",
        "............................",
        "............................",
        "............................",
        "..................##........",
        "..........======..##........",
        "..................##........",
        "..................##........",
        "..................##........",
        "..................##........",
        "........P.........##........",
        "..................##........",
        "........r...................",
        "############################",
    ]);

    // Stomp roller to curl it, clear left, land, then pick it up.
    for _ in 0..60 {
        g.step(Buttons::parse("J").unwrap(), &c.scripts);
        if g.state.entities[0].vars.get("state").copied() == Some(1) {
            break;
        }
    }
    assert_eq!(g.state.entities[0].vars.get("state").copied(), Some(1));
    step_n(&mut g, &c, "L", 30);
    step_n(&mut g, &c, "-", 25);
    for _ in 0..100 {
        g.step(Buttons::parse("RX").unwrap(), &c.scripts);
        if g.state.player.carrying.is_some() {
            break;
        }
    }
    assert!(g.state.player.carrying.is_some());

    // Position left of the wall, then perform a shell-jump: jump toward the wall holding RXJ,
    // release X near the wall so the shell rebounds under our feet, and hold J for the bounce.
    let wall_x = 18 * 16 * SUB;
    // Back up left of the wall, come to a stop, then run right at full run speed and jump at ~7 tiles from the wall.
    while g.state.player.x > wall_x - 160 * SUB {
        step_n(&mut g, &c, "LX", 1);
    }
    step_n(&mut g, &c, "X", 45);
    assert!(g.state.player.on_ground);
    while g.state.player.x < wall_x - 116 * SUB {
        step_n(&mut g, &c, "RX", 1);
    }
    let base_state = g.state.clone();

    // Verify a comfortable multi-frame shell-jump release window reaches the 8-tile-high ledge
    // (row 5 = 128 px above ground, unreachable by a ~5-tile running jump).
    let mut succeeded_timings = Vec::new();
    for release_frame in 18..=32 {
        let mut trial = Game::with_state(g.level.clone(), g.feel.clone(), base_state.clone());
        // Jump toward the wall, then release RUN near apex while continuing toward the wall.
        step_n(&mut trial, &c, "RXJ", release_frame);
        let mut bounced_off_shell = false;
        for _ in 0..95 {
            let prev_vy = trial.state.player.vy;
            let btn = if !bounced_off_shell { "RJ" } else { "LJ" };
            step_n(&mut trial, &c, btn, 1);
            if trial.state.player.vy < prev_vy - 400 {
                bounced_off_shell = true;
            }
            if bounced_off_shell
                && trial.state.player.on_ground
                && trial.state.player.y + trial.player_h_sub() <= 5 * 16 * SUB
            {
                succeeded_timings.push(release_frame);
                break;
            }
        }
    }
    assert!(
        succeeded_timings.len() >= 3,
        "shell-jump should have a comfortable multi-frame release window reaching the 8-tile ledge (succeeded timings: {succeeded_timings:?})"
    );
}
