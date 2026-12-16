use serde::Deserialize;
use std::path::Path;
use std::sync::Arc;
use superluna_core::{Buttons, Game, Level, PathMode, SUB, Status, TILE, TILE_PX};
use superluna_headless::Content;

#[derive(Deserialize)]
struct PlatformTargets {
    falling_platform_delay_frames: (i32, i32),
    falling_platform_accel_subpx: (i32, i32),
    falling_platform_max_fall_subpx: (i32, i32),
    falling_platform_drop_30f_px: (i32, i32),
    shudder_platform_delay_frames: (i32, i32),
    shudder_platform_accel_subpx: (i32, i32),
    shudder_platform_max_fall_subpx: (i32, i32),
    shudder_platform_drop_20f_px: (i32, i32),
}

fn content() -> Content {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    Content::load(&dir).expect("content loads")
}

fn targets(c: &Content) -> PlatformTargets {
    let raw = std::fs::read_to_string(c.dir.join("feel_targets.ron")).expect("feel_targets.ron");
    ron::from_str(&raw).expect("platform targets parse")
}

fn in_range(name: &str, value: i32, (lo, hi): (i32, i32)) {
    assert!(
        (lo..=hi).contains(&value),
        "{name}: measured {value}, expected {lo}..={hi}"
    );
}

fn make_game(c: &Content, extra_fields: &str, rows: &[&str]) -> Game {
    let rows_ron = rows
        .iter()
        .map(|r| format!("{r:?}"))
        .collect::<Vec<_>>()
        .join(",\n");
    let ron =
        format!("(id: \"plat-test\", name: \"Platform Test\", {extra_fields} rows: [{rows_ron}])");
    let entities = std::fs::read_to_string(c.dir.join("entities.ron")).unwrap();
    let level = Arc::new(Level::parse(&ron, &entities).expect("level parses"));
    Game::new(level, c.feel.clone(), 0, &c.scripts)
}

#[test]
fn falling_platform_immediate_drop_meets_feel_targets_and_stays_gone() {
    let c = content();
    let t = targets(&c);
    // Tall pit so the platform reaches terminal fall speed before leaving the bottom of the level.
    let mut rows = vec!["................"; 28];
    rows[2] = ".....P..........";
    rows[27] = "...............G";
    let mut g = make_game(
        &c,
        r#"entities: [
            (kind: "falling_platform", x: Some(5), y: Some(4)),
            // Stone block sitting on the platform should NOT trigger it before player lands.
            (kind: "stone", x: Some(4), y: Some(3)),
        ],"#,
        &rows,
    );

    let start_y = g.state.entities[0].y;
    assert_eq!(start_y, 4 * TILE);

    // Step until player lands on the platform.
    let mut land_frame = None;
    for f in 0..40 {
        g.step(Buttons::NONE, &c.scripts);
        assert!(
            g.state.script_errors.is_empty(),
            "{:?}",
            g.state.script_errors
        );
        if g.state.player.on_ground && g.state.player.riding_platform == Some(1) {
            land_frame = Some(f);
            break;
        }
        assert_eq!(
            g.state.entities[0].y, start_y,
            "falling platform must not move before player lands on it (even with a stone block on it)"
        );
    }
    assert!(
        land_frame.is_some(),
        "player should land on falling platform"
    );

    // Measure immediate acceleration, 30-frame drop distance, and terminal speed while riding.
    let mut delay_frames = None;
    let mut first_vy = 0;
    let mut drop_30f_px = 0;
    let mut max_vy = 0;
    for after in 1..=70 {
        g.step(Buttons::NONE, &c.scripts);
        assert!(
            g.state.script_errors.is_empty(),
            "{:?}",
            g.state.script_errors
        );
        let Some(plat) = g.state.entities.iter().find(|e| e.id == 1) else {
            break;
        };
        if delay_frames.is_none() && plat.y > start_y {
            delay_frames = Some(after - 1);
            first_vy = plat.vy;
        }
        if after == 30 {
            drop_30f_px = (plat.y - start_y) / SUB;
        }
        max_vy = max_vy.max(plat.vy);
        if after <= 30 {
            assert!(
                g.state.player.on_ground && g.state.player.riding_platform == Some(1),
                "player should remain smoothly grounded while riding falling platform (frame +{after})"
            );
        }
    }

    in_range(
        "falling_platform delay",
        delay_frames.expect("platform started falling"),
        t.falling_platform_delay_frames,
    );
    in_range(
        "falling_platform accel",
        first_vy,
        t.falling_platform_accel_subpx,
    );
    in_range(
        "falling_platform 30f drop",
        drop_30f_px,
        t.falling_platform_drop_30f_px,
    );
    in_range(
        "falling_platform terminal speed",
        max_vy,
        t.falling_platform_max_fall_subpx,
    );

    // Jump off in a separate run and verify the platform keeps falling and stays gone once fallen.
    let mut g2 = make_game(
        &c,
        r#"entities: [
            (kind: "falling_platform", x: Some(5), y: Some(4)),
            (kind: "stone", x: Some(6), y: Some(3)),
        ],"#,
        &[
            "................",
            "................",
            ".....P..........",
            "................",
            "........####....",
            "................",
            "...............G",
            "................",
        ],
    );
    for _ in 0..30 {
        g2.step(Buttons::NONE, &c.scripts);
        if g2.state.player.riding_platform == Some(1) {
            break;
        }
    }
    // Step 2 frames to trigger drop, then jump right onto the solid ledge at col 8.
    g2.step(Buttons::NONE, &c.scripts);
    g2.step(Buttons::NONE, &c.scripts);
    for _ in 0..35 {
        g2.step(Buttons(Buttons::RIGHT.0 | Buttons::JUMP.0), &c.scripts);
    }
    for _ in 0..120 {
        g2.step(Buttons::NONE, &c.scripts);
    }
    assert_eq!(g2.state.status, Status::Playing);
    assert!(
        !g2.state.entities.iter().any(|e| e.id == 1),
        "falling platform should stay gone once it falls past the bottom"
    );
    assert!(
        !g2.state.entities.iter().any(|e| e.kind == "stone"),
        "stone block resting on the falling platform should fall with it into the pit"
    );
}

#[test]
fn shudder_platform_pauses_shakes_then_drops_and_meets_feel_targets() {
    let c = content();
    let t = targets(&c);
    let mut rows = vec!["................"; 30];
    rows[2] = ".....P..........";
    rows[29] = "...............G";
    let mut g = make_game(
        &c,
        r#"entities: [
            (kind: "shudder_platform", x: Some(5), y: Some(4)),
            (kind: "walker", x: Some(5), y: Some(3)),
        ],"#,
        &rows,
    );

    let start_y = g.state.entities[0].y;
    // Wait until player lands on the platform (walker walks on it without triggering it).
    for _ in 0..40 {
        g.step(Buttons::NONE, &c.scripts);
        assert!(
            g.state.script_errors.is_empty(),
            "{:?}",
            g.state.script_errors
        );
        if g.state.player.riding_platform == Some(1) {
            break;
        }
        assert_eq!(
            g.state.entities[0].y, start_y,
            "walker alone must not trigger shudder platform"
        );
        assert_eq!(
            g.state.entities[0].vars.get("state").copied().unwrap_or(0),
            0
        );
    }
    assert_eq!(g.state.player.riding_platform, Some(1));

    // Measure shudder delay, drop acceleration, 20f drop distance, and terminal fall speed.
    let mut shudder_frames = 0;
    let mut drop_start_frame = None;
    let mut first_vy = 0;
    let mut drop_20f_px = 0;
    let mut max_vy = 0;
    for after in 1..=90 {
        g.step(Buttons::NONE, &c.scripts);
        let Some(plat) = g.state.entities.iter().find(|e| e.id == 1) else {
            break;
        };
        let state = plat.vars.get("state").copied().unwrap_or(0);
        if let Some(start) = drop_start_frame {
            let since_drop = after - start + 1;
            if since_drop == 20 {
                drop_20f_px = (plat.y - start_y) / SUB;
            }
        } else if plat.y == start_y {
            assert_eq!(
                state, 1,
                "platform should be in shudder state while waiting"
            );
            shudder_frames += 1;
        } else {
            assert_eq!(
                state, 2,
                "platform should be in falling state once dropping"
            );
            drop_start_frame = Some(after);
            first_vy = plat.vy;
        }
        max_vy = max_vy.max(plat.vy);
        if after <= 40 {
            assert!(
                g.state.player.on_ground && g.state.player.riding_platform == Some(1),
                "player should stay grounded through shudder and drop (frame +{after})"
            );
        }
    }

    in_range(
        "shudder_platform delay",
        shudder_frames,
        t.shudder_platform_delay_frames,
    );
    in_range(
        "shudder_platform accel",
        first_vy,
        t.shudder_platform_accel_subpx,
    );
    in_range(
        "shudder_platform 20f drop",
        drop_20f_px,
        t.shudder_platform_drop_20f_px,
    );
    in_range(
        "shudder_platform terminal speed",
        max_vy,
        t.shudder_platform_max_fall_subpx,
    );

    // Jumping off immediately during shudder should still cause the platform to finish shuddering and drop.
    let mut g2 = make_game(
        &c,
        r#"entities: [(kind: "shudder_platform", x: Some(4), y: Some(4))],"#,
        &[
            "................",
            "................",
            "....P...........",
            "................",
            ".......#####....",
            "................",
            "...............G",
            "................",
        ],
    );
    for _ in 0..30 {
        g2.step(Buttons::NONE, &c.scripts);
        if g2.state.player.riding_platform == Some(1) {
            break;
        }
    }
    // Let 1 tick latch shudder, then jump away to the solid ledge.
    g2.step(Buttons::NONE, &c.scripts);
    assert_eq!(
        g2.state.entities[0].vars.get("state").copied().unwrap_or(0),
        1
    );
    for _ in 0..35 {
        g2.step(Buttons(Buttons::RIGHT.0 | Buttons::JUMP.0), &c.scripts);
    }
    for _ in 0..120 {
        g2.step(Buttons::NONE, &c.scripts);
    }
    assert_eq!(g2.state.status, Status::Playing);
    assert!(
        g2.state.entities.is_empty(),
        "shudder platform should still drop and vanish after player jumps off mid-shudder"
    );
}

#[test]
fn platforms_are_one_way_and_support_per_instance_configurable_widths() {
    let c = content();
    let mut g = make_game(
        &c,
        r#"entities: [
            // Default 3-tile width (48 px)
            (kind: "falling_platform", x: Some(4), y: Some(4)),
            // Narrow 1-tile width (16 px)
            (kind: "shudder_platform", x: Some(9), y: Some(4), width_tiles: Some(1)),
            // Wide 5-tile width (80 px)
            (kind: "moving_platform", width_tiles: Some(5), path: Some((points: [(14, 4)]))),
        ],"#,
        &[
            "....................",
            "....................",
            "....................",
            "....................",
            "....................",
            "....P...............",
            "###################G",
        ],
    );

    assert_eq!(g.entity_w_px(&g.state.entities[0]), 3 * TILE_PX);
    assert_eq!(g.entity_w_px(&g.state.entities[1]), TILE_PX);
    assert_eq!(g.entity_w_px(&g.state.entities[2]), 5 * TILE_PX);

    // Jump straight up from underneath the falling platform at (4, 4).
    // Player should pass cleanly through from below (without triggering a fall on the way up)
    // and then land on top on the way down!
    let plat_start_y = g.state.entities[0].y;
    for _ in 0..10 {
        g.step(Buttons::NONE, &c.scripts); // settle on ground
    }
    assert!(g.state.player.on_ground);
    assert_eq!(g.state.entities[0].y, plat_start_y);

    let mut passed_above = false;
    let mut landed_on_top = false;
    for _ in 0..50 {
        let btn = if !passed_above {
            Buttons::JUMP
        } else {
            Buttons::NONE
        };
        g.step(btn, &c.scripts);
        if g.state.player.y + g.player_h_sub() < plat_start_y {
            passed_above = true;
            assert_eq!(
                g.state.entities[0].y, plat_start_y,
                "jumping up through falling platform from below must not trigger it"
            );
        }
        if passed_above && g.state.player.riding_platform == Some(1) {
            landed_on_top = true;
            break;
        }
    }
    assert!(
        passed_above,
        "player should jump up through one-way platform"
    );
    assert!(
        landed_on_top,
        "player should land on top after passing above"
    );

    // Validate invalid width_tiles are rejected at parse time.
    let entities = std::fs::read_to_string(c.dir.join("entities.ron")).unwrap();
    assert!(
        Level::parse(
            "(id: \"bad\", name: \"Bad\", entities: [(kind: \"falling_platform\", x: Some(2), y: Some(2), width_tiles: Some(0))], rows: [\"P..G\", \"####\"])",
            &entities
        )
        .is_err()
    );
}

#[test]
fn moving_platform_reuses_entity_path_modes_track_flag_and_wait_trigger() {
    let c = content();
    let mut g = make_game(
        &c,
        r#"entities: [
            // 1: Linear horizontal PingPong with pause and visible track
            (
                kind: "moving_platform",
                path: Some((
                    points: [(3, 4), (7, 4)],
                    mode: PingPong,
                    speed: Some(256),
                    pause_frames: 8,
                    track: true,
                )),
            ),
            // 2: Smooth closed Loop with phase offset and visible track
            (
                kind: "moving_platform",
                width_tiles: Some(2),
                path: Some((
                    points: [(11, 3), (14, 3), (14, 6), (11, 6)],
                    mode: Loop,
                    speed: Some(256),
                    phase_px: 16,
                    smooth: true,
                    track: true,
                )),
            ),
            // 3: Once path without track that waits until player steps on it
            (
                kind: "moving_platform",
                path: Some((
                    points: [(20, 4), (23, 4)],
                    mode: Once,
                    speed: Some(256),
                )),
                vars: { "wait_for_player": 1 },
            ),
        ],"#,
        &[
            "............................",
            "............................",
            "....................P.......",
            "............................",
            "............................",
            "............................",
            "...........................G",
            "############################",
        ],
    );

    assert!(g.level.spawn_path(1).unwrap().track);
    assert_eq!(g.level.spawn_path(1).unwrap().mode, PathMode::PingPong);
    assert!(g.level.spawn_path(2).unwrap().track);
    assert_eq!(g.level.spawn_path(2).unwrap().mode, PathMode::Loop);
    assert!(!g.level.spawn_path(3).unwrap().track);
    assert_eq!(g.level.spawn_path(3).unwrap().mode, PathMode::Once);

    let p3_start_x = g.state.entities[2].x;
    let mut p1_reversed = false;
    let mut p1_paused = 0;

    // Wait 5 frames while player is still falling toward platform 3: platform 3 must stay put.
    for _ in 0..5 {
        g.step(Buttons::NONE, &c.scripts);
        assert_eq!(
            g.state.entities[2].x, p3_start_x,
            "wait_for_player platform should not move before player lands"
        );
    }

    // Continue stepping: player lands on platform 3, triggering its Once trip to col 23.
    for _ in 0..160 {
        g.step(Buttons::NONE, &c.scripts);
        assert!(
            g.state.script_errors.is_empty(),
            "{:?}",
            g.state.script_errors
        );
        let p1 = &g.state.entities[0];
        if p1.vx < 0 {
            p1_reversed = true;
        }
        if p1.vx == 0 && p1.vy == 0 {
            p1_paused += 1;
        }
    }

    assert!(p1_reversed, "PingPong moving platform should reverse");
    assert!(
        p1_paused >= 8,
        "PingPong moving platform should pause at turnaround"
    );
    let p3 = &g.state.entities[2];
    assert_eq!(
        p3.x,
        p3_start_x + 3 * TILE,
        "Once platform should arrive at final waypoint"
    );
    assert_eq!(p3.vx, 0);
    assert_eq!(p3.vy, 0);
    assert!(
        g.state.player.on_ground && g.state.player.riding_platform == Some(3),
        "player should arrive safely on Once platform"
    );
}

#[test]
fn moving_platform_carries_player_smoothly_and_handles_walls_ceilings_and_floors() {
    let c = content();

    // 1. Diagonal / smooth vertical + horizontal carry: player stays grounded every frame.
    let mut g = make_game(
        &c,
        r#"entities: [
            (
                kind: "moving_platform",
                path: Some((
                    points: [(4, 6), (8, 3), (12, 6)],
                    mode: PingPong,
                    speed: Some(256),
                    smooth: true,
                    track: true,
                )),
            ),
        ],"#,
        &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "....P...........",
            "................",
            "...............G",
            "################",
        ],
    );

    let mut min_player_y = i32::MAX;
    let mut max_player_x = i32::MIN;
    for frame in 0..180 {
        g.step(Buttons::NONE, &c.scripts);
        assert!(
            g.state.script_errors.is_empty(),
            "{:?}",
            g.state.script_errors
        );
        if frame >= 1 {
            assert!(
                g.state.player.on_ground && g.state.player.riding_platform == Some(1),
                "player should stay continuously grounded on curved moving platform (frame {frame})"
            );
            let plat = &g.state.entities[0];
            assert_eq!(
                g.state.player.y + g.player_h_sub(),
                plat.y,
                "player feet should stay flush with moving platform top (frame {frame})"
            );
        }
        min_player_y = min_player_y.min(g.state.player.y);
        max_player_x = max_player_x.max(g.state.player.x);
    }
    assert!(
        max_player_x >= 10 * TILE,
        "player should be carried across the path horizontally"
    );
    assert!(
        min_player_y <= 3 * TILE,
        "player should be lifted upward along the smooth arc"
    );

    // 2. Ceiling safety: rising one-way platform passes through player when player hits a solid ceiling.
    let mut g_ceil = make_game(
        &c,
        r#"entities: [
            (
                kind: "moving_platform",
                path: Some((
                    points: [(4, 6), (4, 2)],
                    mode: Once,
                    speed: Some(256),
                )),
            ),
        ],"#,
        &[
            "................",
            "................",
            "................",
            "...###..........",
            "................",
            "....P...........",
            "................",
            "...............G",
            "################",
        ],
    );
    for _ in 0..50 {
        g_ceil.step(Buttons::NONE, &c.scripts);
        assert!(
            g_ceil.state.player.y >= 4 * TILE,
            "rising one-way platform must never push player into solid ceiling"
        );
    }
    assert_eq!(g_ceil.state.status, Status::Playing);

    // 3. Wall safety: horizontal platform passing through a wall leaves player flush against the wall.
    let mut g_wall = make_game(
        &c,
        r#"entities: [
            (
                kind: "moving_platform",
                path: Some((
                    points: [(4, 5), (10, 5)],
                    mode: Once,
                    speed: Some(256),
                )),
            ),
        ],"#,
        &[
            "................",
            "................",
            "................",
            ".......#........",
            "....P..#........",
            ".......#........",
            "...............G",
            "################",
        ],
    );
    for _ in 0..60 {
        g_wall.step(Buttons::NONE, &c.scripts);
        assert!(
            g_wall.state.player.x + g_wall.feel.player_w * SUB <= 7 * TILE,
            "horizontal platform must never push player into a solid wall"
        );
    }
    assert_eq!(g_wall.state.status, Status::Playing);
}

#[test]
fn enemies_and_stone_blocks_walk_and_ride_on_moving_platforms() {
    let c = content();
    let mut g = make_game(
        &c,
        r#"entities: [
            // 1: 4-tile moving horizontal/vertical platform with a walker patrolling on top
            (
                kind: "moving_platform",
                width_tiles: Some(4),
                path: Some((
                    points: [(5, 6), (11, 4)],
                    mode: PingPong,
                    speed: Some(192),
                    track: true,
                )),
            ),
            // 2: Walker spawned on top of platform 1
            (kind: "walker", x: Some(5), y: Some(5)),
            // 3: 3-tile moving platform carrying a resting stone block + player standing on the stone
            (
                kind: "moving_platform",
                width_tiles: Some(3),
                path: Some((
                    points: [(17, 6), (21, 6)],
                    mode: PingPong,
                    speed: Some(192),
                    track: true,
                )),
            ),
            // 4: Stone block resting on platform 3
            (kind: "stone", x: Some(17), y: Some(5)),
        ],"#,
        &[
            "............................",
            "............................",
            "............................",
            ".................P..........",
            "............................",
            "............................",
            "............................",
            "...........................G",
            "############################",
        ],
    );

    let mut walker_saw_left = false;
    let mut walker_saw_right = false;
    let mut stone_max_x = i32::MIN;
    let mut player_rode_stone = false;

    for frame in 0..220 {
        g.step(Buttons::NONE, &c.scripts);
        assert!(
            g.state.script_errors.is_empty(),
            "{:?}",
            g.state.script_errors
        );

        let plat1 = g.state.entities.iter().find(|e| e.id == 1).unwrap();
        let walker = g
            .state
            .entities
            .iter()
            .find(|e| e.id == 2)
            .expect("walker stayed on moving platform");
        if frame >= 2 {
            assert!(
                walker.on_ground && walker.riding_platform == Some(1),
                "walker should stay grounded on moving platform (frame {frame})"
            );
            let p1_w = g.entity_w_sub(plat1);
            assert!(
                walker.x >= plat1.x - SUB && walker.x + 14 * SUB <= plat1.x + p1_w + SUB,
                "walker should patrol within moving platform bounds and turn at edges (frame {frame})"
            );
        }
        if walker.vx < 0 {
            walker_saw_left = true;
        }
        if walker.vx > 0 {
            walker_saw_right = true;
        }

        let plat3 = g.state.entities.iter().find(|e| e.id == 3).unwrap();
        let stone = g
            .state
            .entities
            .iter()
            .find(|e| e.id == 4)
            .expect("stone stayed on platform 3");
        if frame >= 2 {
            assert!(
                stone.on_ground && stone.riding_platform == Some(3),
                "stone block should ride smoothly on moving platform (frame {frame})"
            );
            assert_eq!(stone.y + 16 * SUB, plat3.y);
        }
        stone_max_x = stone_max_x.max(stone.x);

        if g.state.player.on_ground && g.state.player.y + g.player_h_sub() == stone.y {
            player_rode_stone = true;
        }
    }

    assert!(
        walker_saw_left && walker_saw_right,
        "walker should patrol in both directions and turn around at moving platform edges"
    );
    assert!(
        stone_max_x >= 20 * TILE,
        "stone block should be carried smoothly to the far end of the moving platform"
    );
    assert!(
        player_rode_stone,
        "player standing on a stone block resting on a moving platform should ride smoothly with it"
    );
}

#[test]
fn platforms_are_deterministic_across_save_and_restore() {
    let c = content();
    let mut g = make_game(
        &c,
        r#"entities: [
            (
                kind: "moving_platform",
                path: Some((
                    points: [(3, 6), (8, 5), (12, 6)],
                    mode: PingPong,
                    speed: Some(180),
                    smooth: true,
                    track: true,
                )),
            ),
            (kind: "walker", x: Some(3), y: Some(5)),
            (kind: "shudder_platform", x: Some(15), y: Some(6)),
            (kind: "falling_platform", x: Some(19), y: Some(6)),
            (kind: "stone", x: Some(15), y: Some(5)),
        ],"#,
        &[
            "........................",
            "........................",
            "........................",
            "........................",
            "........................",
            "...P....................",
            "........................",
            ".......................G",
            "########################",
        ],
    );

    for _ in 0..30 {
        g.step(Buttons::NONE, &c.scripts);
    }
    let saved = g.state.clone();
    let mut clone = Game::with_state(g.level.clone(), g.feel.clone(), saved);

    for _ in 0..120 {
        g.step(Buttons::RIGHT, &c.scripts);
        clone.step(Buttons::RIGHT, &c.scripts);
        assert_eq!(g.hash(), clone.hash());
    }
}
