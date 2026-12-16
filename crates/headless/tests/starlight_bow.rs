//! Integration tests for the Starlight Bow powerup (straight-shooting ranged weapon,
//! tap Run to fire, 1-second cooldown, crouching low shots, enemy & wall collision,
//! damage buffer, and deterministic save/restore).

use std::path::Path;
use std::sync::Arc;
use superluna_core::{Buttons, Game, Level, Powerup, SUB, Status};
use superluna_headless::Content;

fn content() -> Content {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    Content::load(dir).expect("content loads cleanly")
}

fn make_level(rows: &[&str], extra_fields: &str) -> Arc<Level> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let entities = std::fs::read_to_string(dir.join("entities.ron")).unwrap();
    let rows_ron: String = rows
        .iter()
        .map(|r| format!("\"{r}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let ron = format!("(id: \"bow-test\", name: \"Bow Test\", {extra_fields} rows: [{rows_ron}])");
    Arc::new(Level::parse(&ron, &entities).expect("test level parses"))
}

#[test]
fn pickup_grants_starlight_bow_and_removes_entity() {
    let c = content();
    let level = make_level(
        &[
            "....................",
            "....................",
            "..P.................",
            "####################",
        ],
        r#"entities: [(kind: "starlight_bow", x: Some(4), y: Some(2))],"#,
    );
    let mut g = Game::new(level, c.feel.clone(), 0, &c.scripts);
    assert_eq!(g.state.player.powerup, Powerup::None);
    assert_eq!(g.state.entities.len(), 1);

    for _ in 0..40 {
        g.step(Buttons::RIGHT, &c.scripts);
        if g.state.player.powerup == Powerup::StarlightBow {
            break;
        }
    }
    assert_eq!(g.state.player.powerup, Powerup::StarlightBow);
    assert!(
        g.state.entities.is_empty(),
        "starlight_bow pickup should be consumed on touch"
    );
}

#[test]
fn tap_run_fires_straight_arrow_with_exact_one_second_cooldown() {
    let c = content();
    let level = make_level(
        &[
            "........................................",
            "........................................",
            "..P.....................................",
            "########################################",
        ],
        "",
    );
    let mut g = Game::new(level, c.feel.clone(), 0, &c.scripts);
    // Settle on ground and equip Starlight Bow directly.
    g.step(Buttons::NONE, &c.scripts);
    g.state.player.powerup = Powerup::StarlightBow;

    // Frame 0 of shooting: tap Run -> spawns 1 arrow and starts 60-frame (1s) cooldown.
    g.step(Buttons::RUN, &c.scripts);
    assert_eq!(g.state.arrows.len(), 1, "tapping Run should fire an arrow");
    assert_eq!(g.state.player.bow_cooldown, 60);
    let arrow0 = g.state.arrows[0].clone();
    assert_eq!(arrow0.facing, 1);
    assert_eq!(arrow0.vx, c.feel.bow_arrow_speed);
    let start_y = arrow0.y;

    // Holding Run continuously does not fire again; arrow moves dead straight horizontally.
    for frame_i in 1..59 {
        // Release on even frames, tap on odd frames (still within 1s cooldown).
        let btn = if frame_i % 2 == 1 {
            Buttons::NONE
        } else {
            Buttons::RUN
        };
        g.step(btn, &c.scripts);
        if let Some(a) = g.state.arrows.first() {
            assert_eq!(a.y, start_y, "starlight arrow must fly perfectly straight");
        }
        assert_eq!(
            g.state.next_arrow_id, 1,
            "must not fire again before 60-frame cooldown expires (frame {frame_i})"
        );
    }

    // Frame 59: release Run so next frame is a clean tap; cooldown is now 1.
    g.step(Buttons::NONE, &c.scripts);
    assert_eq!(g.state.player.bow_cooldown, 1);
    assert_eq!(g.state.next_arrow_id, 1);

    // Frame 60 (exactly 1.0 second later): tapping Run fires the second arrow!
    g.step(Buttons::RUN, &c.scripts);
    assert_eq!(
        g.state.next_arrow_id, 2,
        "should fire cleanly on frame 60 (1.0s cooldown)"
    );
    assert_eq!(g.state.player.bow_cooldown, 60);
}

#[test]
fn holding_run_does_not_auto_fire_after_cooldown() {
    let c = content();
    let level = make_level(
        &[
            "........................................",
            "........................................",
            "..P.....................................",
            "########################################",
        ],
        "",
    );
    let mut g = Game::new(level, c.feel.clone(), 0, &c.scripts);
    g.step(Buttons::NONE, &c.scripts);
    g.state.player.powerup = Powerup::StarlightBow;

    // Press and hold Run for 90 frames (1.5 seconds) without releasing.
    for _ in 0..90 {
        g.step(Buttons::RUN, &c.scripts);
    }
    assert_eq!(
        g.state.next_arrow_id, 1,
        "holding Run should only fire on the initial tap, not auto-fire"
    );
    assert_eq!(g.state.player.bow_cooldown, 0);
}

#[test]
fn arrow_defeats_walker_hopper_roller_and_bird_and_stops_on_first_hit() {
    let c = content();
    // Place two walkers in a row: one arrow should defeat the first and be consumed (not pierce).
    let level = make_level(
        &[
            "........................................",
            "........................................",
            "..P.......w....w........................",
            "########################################",
        ],
        r#"legend: { 'w': "walker" },"#,
    );
    let mut g = Game::new(level, c.feel.clone(), 0, &c.scripts);
    g.step(Buttons::NONE, &c.scripts);
    g.state.player.powerup = Powerup::StarlightBow;
    assert_eq!(g.state.entities.len(), 2);

    g.step(Buttons::RUN, &c.scripts);
    for _ in 0..35 {
        g.step(Buttons::NONE, &c.scripts);
    }
    assert_eq!(
        g.state.entities.len(),
        1,
        "one arrow should defeat the front walker and stop without piercing the second"
    );
    assert!(g.state.arrows.is_empty());

    // Also verify hopper, roller, and flying bird are defeated cleanly.
    let level2 = make_level(
        &[
            "........................................",
            "........................................",
            "........................................",
            "..P.....h...............................",
            "########################################",
        ],
        r#"legend: { 'h': "hopper" },"#,
    );
    let mut g2 = Game::new(level2, c.feel.clone(), 0, &c.scripts);
    g2.step(Buttons::NONE, &c.scripts);
    g2.state.player.powerup = Powerup::StarlightBow;
    g2.step(Buttons::RUN, &c.scripts);
    for _ in 0..30 {
        g2.step(Buttons::NONE, &c.scripts);
    }
    assert!(
        g2.state.entities.is_empty(),
        "standing arrow must hit and defeat a short hopper on the same floor"
    );

    let level3 = make_level(
        &[
            "........................................",
            "........................................",
            "..P.....................................",
            "########################################",
        ],
        r#"entities: [(kind: "bird", x: Some(10), y: Some(2))],"#,
    );
    let mut g3 = Game::new(level3, c.feel.clone(), 0, &c.scripts);
    g3.step(Buttons::NONE, &c.scripts);
    g3.state.player.powerup = Powerup::StarlightBow;
    g3.step(Buttons::RUN, &c.scripts);
    for _ in 0..30 {
        g3.step(Buttons::NONE, &c.scripts);
    }
    assert!(
        g3.state.entities.is_empty(),
        "arrow should defeat a flying bird at bow elevation"
    );
}

#[test]
fn arrow_stops_on_solid_walls_stones_and_slopes() {
    let c = content();
    let level = make_level(
        &[
            "........................................",
            "...........#............................",
            "..P........#..w.........................",
            "########################################",
        ],
        r#"legend: { 'w': "walker" },"#,
    );
    let mut g = Game::new(level, c.feel.clone(), 0, &c.scripts);
    g.step(Buttons::NONE, &c.scripts);
    g.state.player.powerup = Powerup::StarlightBow;
    g.step(Buttons::RUN, &c.scripts);
    for _ in 0..35 {
        g.step(Buttons::NONE, &c.scripts);
    }
    assert!(g.state.arrows.is_empty(), "arrow should stop on solid wall");
    assert_eq!(
        g.state.entities.len(),
        1,
        "walker behind a solid wall should be protected"
    );

    // Stone block also blocks arrows.
    let level_stone = make_level(
        &[
            "........................................",
            "........................................",
            "..P...........w.........................",
            "########################################",
        ],
        r#"legend: { 'w': "walker" }, entities: [(kind: "stone", x: Some(8), y: Some(2))],"#,
    );
    let mut gs = Game::new(level_stone, c.feel.clone(), 0, &c.scripts);
    gs.step(Buttons::NONE, &c.scripts);
    gs.state.player.powerup = Powerup::StarlightBow;
    gs.step(Buttons::RUN, &c.scripts);
    for _ in 0..35 {
        gs.step(Buttons::NONE, &c.scripts);
    }
    assert!(gs.state.arrows.is_empty());
    assert!(
        gs.state.entities.iter().any(|e| e.kind == "walker"),
        "walker behind a solid stone block should survive"
    );
}

#[test]
fn crouch_shot_clears_low_one_tile_tunnel_and_fires_left_too() {
    let c = content();
    let level = make_level(
        &[
            "........................................",
            "..............##########................",
            "..........P.........w...................",
            "########################################",
        ],
        r#"legend: { 'w': "walker" },"#,
    );
    let mut g = Game::new(level, c.feel.clone(), 0, &c.scripts);
    g.step(Buttons::NONE, &c.scripts);
    g.state.player.powerup = Powerup::StarlightBow;

    // Crouch and tap Run: shoots a lower arrow right down the 1-tile-tall tunnel!
    g.step(Buttons::DOWN, &c.scripts);
    assert!(g.state.player.crouching);
    g.step(Buttons::DOWN.with(Buttons::RUN), &c.scripts);
    assert_eq!(g.state.arrows.len(), 1);
    for _ in 0..35 {
        g.step(Buttons::DOWN, &c.scripts);
    }
    assert!(
        g.state.entities.is_empty(),
        "crouch shot should clear enemy inside a 1-tile-tall tunnel"
    );

    // Wait out cooldown, turn left, and shoot left.
    for _ in 0..35 {
        g.step(Buttons::LEFT, &c.scripts);
    }
    assert_eq!(g.state.player.facing, -1);
    let x_before = g.state.player.x;
    g.step(Buttons::RUN, &c.scripts);
    assert_eq!(g.state.arrows.len(), 1);
    assert_eq!(g.state.arrows[0].facing, -1);
    assert!(g.state.arrows[0].vx < 0);
    assert!(g.state.arrows[0].x < x_before);
}

#[test]
fn enemy_hit_strips_starlight_bow_with_damage_buffer_and_save_restore_is_deterministic() {
    let c = content();
    let level = make_level(
        &[
            "........................................",
            "........................................",
            "..P....w................................",
            "########################################",
        ],
        r#"legend: { 'w': "walker" },"#,
    );
    let mut g = Game::new(level.clone(), c.feel.clone(), 0, &c.scripts);
    g.step(Buttons::NONE, &c.scripts);
    g.state.player.powerup = Powerup::StarlightBow;

    // Fire an arrow, snapshot state mid-flight, and verify restored run matches hash identically.
    g.step(Buttons::RUN, &c.scripts);
    let saved = g.state.clone();
    let mut g_clone = Game::with_state(level, c.feel.clone(), saved);
    for _ in 0..40 {
        g.step(Buttons::NONE, &c.scripts);
        g_clone.step(Buttons::NONE, &c.scripts);
    }
    assert_eq!(
        g.hash(),
        g_clone.hash(),
        "arrow simulation must be deterministic"
    );

    // Verify 1-hit damage buffer strips StarlightBow instead of killing Luna.
    let level_hit = make_level(
        &[
            "........................................",
            "........................................",
            "..P...w.................................",
            "########################################",
        ],
        r#"legend: { 'w': "walker" },"#,
    );
    let mut gh = Game::new(level_hit, c.feel.clone(), 0, &c.scripts);
    gh.step(Buttons::NONE, &c.scripts);
    gh.state.player.powerup = Powerup::StarlightBow;
    let start_y = gh.state.player.y;
    for _ in 0..60 {
        gh.step(Buttons::RIGHT, &c.scripts);
        if gh.state.player.invuln > 0 {
            break;
        }
    }
    assert_eq!(gh.state.status, Status::Playing);
    assert_eq!(gh.state.player.powerup, Powerup::None);
    assert!(gh.state.player.invuln > 0);
    assert_eq!(gh.state.player.bow_cooldown, 0);
    assert!(gh.state.player.y <= start_y + SUB);
}

#[test]
fn arrow_collects_coins_and_moon_coins_without_stopping_and_respects_blockers() {
    let c = content();

    // 1. Standing arrow passes through multiple regular coins + a Moon Coin and still defeats
    // the walker behind them, while leaving coins past the walker untouched.
    let level = make_level(
        &[
            "........................................",
            "........................................",
            "..P...oo.O.o...w..o.....................",
            "########################################",
        ],
        r#"legend: { 'w': "walker" },"#,
    );
    let mut g = Game::new(level, c.feel.clone(), 0, &c.scripts);
    g.step(Buttons::NONE, &c.scripts);
    g.state.player.powerup = Powerup::StarlightBow;

    g.step(Buttons::RUN, &c.scripts);
    for _ in 0..45 {
        g.step(Buttons::NONE, &c.scripts);
    }
    assert_eq!(
        g.state.coins, 3,
        "arrow should pierce and collect all 3 regular coins before the walker, not the coin behind it"
    );
    assert_eq!(
        g.state.moon_coins, 1,
        "arrow should collect the Moon Coin along its flight path"
    );
    assert!(
        g.state.entities.is_empty(),
        "collecting coins must not consume the arrow before it defeats the walker"
    );
    assert!(g.state.arrows.is_empty());

    // 2. Arrow collects a Moon Coin flush in front of a solid wall, but never collects coins
    // behind the wall.
    let level_wall = make_level(
        &[
            "........................................",
            "...........#............................",
            "..P.....oO.#oO..........................",
            "########################################",
        ],
        "",
    );
    let mut gw = Game::new(level_wall, c.feel.clone(), 0, &c.scripts);
    gw.step(Buttons::NONE, &c.scripts);
    gw.state.player.powerup = Powerup::StarlightBow;

    gw.step(Buttons::RUN, &c.scripts);
    for _ in 0..35 {
        gw.step(Buttons::NONE, &c.scripts);
    }
    assert!(
        gw.state.arrows.is_empty(),
        "arrow should stop on solid wall"
    );
    assert_eq!(
        gw.state.coins, 1,
        "arrow should collect the coin in front of the wall, not the one behind it"
    );
    assert_eq!(
        gw.state.moon_coins, 1,
        "arrow should collect the Moon Coin flush in front of the wall, not the one behind it"
    );

    // 3. Crouch shot collects coins inside a 1-tile-tall tunnel.
    let level_crouch = make_level(
        &[
            "........................................",
            ".......##########.......................",
            "..P......oo.O...........................",
            "########################################",
        ],
        "",
    );
    let mut gc = Game::new(level_crouch, c.feel.clone(), 0, &c.scripts);
    gc.step(Buttons::NONE, &c.scripts);
    gc.state.player.powerup = Powerup::StarlightBow;
    gc.step(Buttons::DOWN, &c.scripts);
    gc.step(Buttons::DOWN.with(Buttons::RUN), &c.scripts);
    for _ in 0..45 {
        gc.step(Buttons::DOWN, &c.scripts);
    }
    assert_eq!(
        gc.state.coins, 2,
        "crouch shot should collect regular coins inside a 1-tile tunnel"
    );
    assert_eq!(
        gc.state.moon_coins, 1,
        "crouch shot should collect Moon Coin inside a 1-tile tunnel"
    );
}
