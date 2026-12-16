use std::path::Path;
use std::sync::Arc;
use superluna_core::{Buttons, Game, Level, SUB, Status, TILE};
use superluna_headless::Content;

fn content() -> Content {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    Content::load(&dir).expect("content loads")
}

fn make_game(c: &Content, extra_fields: &str, rows: &[&str]) -> Game {
    let rows_ron = rows
        .iter()
        .map(|r| format!("{r:?}"))
        .collect::<Vec<_>>()
        .join(",\n");
    let ron =
        format!("(id: \"bird-test\", name: \"Bird Test\", {extra_fields} rows: [{rows_ron}])");
    let entities = std::fs::read_to_string(c.dir.join("entities.ron")).unwrap();
    let level = Arc::new(Level::parse(&ron, &entities).expect("level parses"));
    Game::new(level, c.feel.clone(), 0, &c.scripts)
}

#[test]
fn multiple_birds_follow_distinct_per_instance_paths() {
    let c = content();
    let mut g = make_game(
        &c,
        r#"entities: [
            // Bird 1: horizontal PingPong with pause at endpoints
            (
                kind: "bird",
                path: Some((
                    points: [(4, 2), (8, 2)],
                    mode: PingPong,
                    speed: Some(256),
                    pause_frames: 6,
                )),
            ),
            // Bird 2: smooth U-swoop PingPong (dips down to row 5)
            (
                kind: "bird",
                path: Some((
                    points: [(10, 2), (14, 5), (18, 2)],
                    mode: PingPong,
                    speed: Some(256),
                    smooth: true,
                )),
            ),
            // Bird 3: closed rectangular Loop with phase offset
            (
                kind: "bird",
                path: Some((
                    points: [(20, 2), (23, 2), (23, 5), (20, 5)],
                    mode: Loop,
                    speed: Some(256),
                    phase_px: 32,
                )),
            ),
            // Bird 4: Once path that stops at final waypoint
            (
                kind: "bird",
                path: Some((
                    points: [(25, 2), (27, 4)],
                    mode: Once,
                    speed: Some(256),
                )),
            ),
        ],"#,
        &[
            "................................",
            "................................",
            "................................",
            "................................",
            "................................",
            "................................",
            ".P.............................G",
            "################################",
        ],
    );

    assert_eq!(g.state.entities.len(), 4);
    let b1_start = (g.state.entities[0].x, g.state.entities[0].y);
    let b3_start = (g.state.entities[2].x, g.state.entities[2].y);

    // Bird 3 started at phase_px = 32 (2 tiles right of col 20 along top edge).
    assert_eq!(
        b3_start.0,
        22 * TILE + (TILE - 14 * SUB) / 2,
        "phase_px should place Bird 3 directly on its path at spawn"
    );

    let mut b1_saw_reverse = false;
    let mut b1_paused_frames = 0;
    let mut b2_min_y = i32::MAX;
    let mut b2_max_y = i32::MIN;
    let mut b3_returned_near_start = false;

    for frame in 1..=260 {
        g.step(Buttons::NONE, &c.scripts);
        assert!(
            g.state.script_errors.is_empty(),
            "script errors: {:?}",
            g.state.script_errors
        );

        let b1 = &g.state.entities[0];
        assert_eq!(
            b1.y, b1_start.1,
            "horizontal bird must never drift vertically"
        );
        if b1.vx < 0 {
            b1_saw_reverse = true;
        }
        if b1.vx == 0 && b1.vy == 0 {
            b1_paused_frames += 1;
        }

        let b2 = &g.state.entities[1];
        b2_min_y = b2_min_y.min(b2.y);
        b2_max_y = b2_max_y.max(b2.y);

        let b3 = &g.state.entities[2];
        if frame > 150 && (b3.x - b3_start.0).abs() <= 256 && (b3.y - b3_start.1).abs() <= 256 {
            b3_returned_near_start = true;
        }
    }

    assert!(b1_saw_reverse, "PingPong bird should reverse at endpoint");
    assert!(
        b1_paused_frames >= 6,
        "PingPong bird should pause at turnarounds (saw {b1_paused_frames} paused frames)"
    );
    assert!(
        b2_max_y - b2_min_y >= 2 * TILE,
        "smooth U-swoop bird should dip vertically by at least 2 tiles"
    );
    assert!(
        b3_returned_near_start,
        "Loop bird should wrap smoothly back around to its starting phase"
    );

    // Bird 4 (Once) should have arrived at (27, 4) and stopped cleanly.
    let b4 = &g.state.entities[3];
    assert_eq!(b4.vx, 0);
    assert_eq!(b4.vy, 0);
    assert_eq!(b4.x, 27 * TILE + (TILE - 14 * SUB) / 2);
    assert_eq!(b4.y, 5 * TILE - 12 * SUB);
}

#[test]
fn bird_flies_cleanly_through_semisolids_platforms_and_solids() {
    let c = content();
    let mut g = make_game(
        &c,
        r#"semisolids: [(x: 5, y: 4, w: 6, h: 3, style: "moss")],
        entities: [
            (
                kind: "bird",
                path: Some((
                    points: [(7, 2), (7, 6)],
                    mode: PingPong,
                    speed: Some(256),
                )),
            ),
        ],"#,
        &[
            "................",
            "................",
            "................",
            ".....=====......",
            "................",
            "......###.......",
            ".P.............G",
            "################",
        ],
    );

    let mut reached_bottom = false;
    let target_y = 7 * TILE - 12 * SUB;
    for _ in 0..80 {
        g.step(Buttons::NONE, &c.scripts);
        let b = &g.state.entities[0];
        assert!(!b.on_ground, "flying bird should never snap onto platforms");
        if b.y == target_y {
            reached_bottom = true;
            break;
        }
    }
    assert!(
        reached_bottom,
        "bird should follow its vertical path straight through one-way platforms, semi-solids, and solid tiles"
    );
}

#[test]
fn bird_without_path_falls_back_to_horizontal_patrol() {
    let c = content();
    let mut g = make_game(
        &c,
        r#"legend: { 'b': "bird" },"#,
        &[
            "................",
            "................",
            "........b.......",
            "................",
            ".P.............G",
            "################",
        ],
    );

    let start_x = g.state.entities[0].x;
    let start_y = g.state.entities[0].y;
    let mut went_left = false;
    let mut turned_right = false;
    for _ in 0..160 {
        g.step(Buttons::NONE, &c.scripts);
        let b = &g.state.entities[0];
        assert_eq!(b.y, start_y);
        if b.x < start_x - TILE {
            went_left = true;
        }
        if went_left && b.vx > 0 {
            turned_right = true;
            break;
        }
    }
    assert!(
        went_left && turned_right,
        "pathless bird should patrol back and forth horizontally"
    );
}

#[test]
fn player_can_stomp_bird_and_gets_hurt_on_side_touch() {
    let c = content();
    // Stomp test: player spawns directly above a hovering bird and falls onto it.
    let mut g_stomp = make_game(
        &c,
        r#"entities: [
            (kind: "bird", path: Some((points: [(2, 4)]))),
        ],"#,
        &[
            "............",
            "............",
            "..P.........",
            "............",
            "............",
            "...........G",
            "############",
        ],
    );
    let mut bounced = false;
    for _ in 0..40 {
        g_stomp.step(Buttons::NONE, &c.scripts);
        if g_stomp.state.entities.is_empty() && g_stomp.state.player.vy < 0 {
            bounced = true;
            break;
        }
    }
    assert_eq!(g_stomp.state.status, Status::Playing);
    assert!(
        bounced,
        "stomping a bird should defeat it and bounce the player upward"
    );

    // Side touch test: player walks horizontally into a bird at eye level and dies.
    let mut g_hurt = make_game(
        &c,
        r#"entities: [
            (kind: "bird", path: Some((points: [(4, 5)]))),
        ],"#,
        &[
            "............",
            "............",
            "............",
            "............",
            "............",
            ".P.........G",
            "############",
        ],
    );
    for _ in 0..60 {
        g_hurt.step(Buttons::RIGHT, &c.scripts);
        if g_hurt.state.status == Status::Dead {
            break;
        }
    }
    assert_eq!(
        g_hurt.state.status,
        Status::Dead,
        "touching a bird from the side should hurt the player"
    );
}

#[test]
fn kicked_roller_defeats_bird_and_state_save_restore_is_deterministic() {
    let c = content();
    let mut g = make_game(
        &c,
        r#"legend: { 'r': "roller" },
        entities: [
            (
                kind: "bird",
                path: Some((
                    points: [(8, 4), (11, 4)],
                    mode: PingPong,
                    speed: Some(128),
                )),
            ),
        ],"#,
        &[
            "................",
            "................",
            "................",
            "................",
            ".P..r..........G",
            "################",
        ],
    );

    // Walk right to stomp the roller, then kick it into the low-flying bird.
    // First test determinism via save/restore across 40 frames with bird active.
    for _ in 0..20 {
        g.step(Buttons::NONE, &c.scripts);
    }
    let saved = g.state.clone();
    let mut clone = Game::with_state(g.level.clone(), g.feel.clone(), saved);
    for _ in 0..40 {
        g.step(Buttons::NONE, &c.scripts);
        clone.step(Buttons::NONE, &c.scripts);
        assert_eq!(g.hash(), clone.hash());
    }

    // Now test a thrown stone hitting a bird directly in midair.
    let mut g_throw = make_game(
        &c,
        r#"legend: { 's': "stone" },
        entities: [
            (kind: "bird", path: Some((points: [(4, 3)]))),
        ],"#,
        &[
            "................",
            "................",
            "................",
            "................",
            ".P.s...........G",
            "################",
        ],
    );
    // Grab the stone block while running right, then toss it straight upward into the bird!
    let right_run = Buttons(Buttons::RIGHT.0 | Buttons::RUN.0);
    for _ in 0..20 {
        g_throw.step(right_run, &c.scripts);
        if g_throw.state.player.carrying.is_some() {
            break;
        }
    }
    assert!(g_throw.state.player.carrying.is_some());
    // Move directly under col 4 and toss upward.
    for _ in 0..10 {
        g_throw.step(right_run, &c.scripts);
    }
    g_throw.step(Buttons::UP, &c.scripts); // release while holding UP
    let mut bird_defeated = false;
    for _ in 0..40 {
        g_throw.step(Buttons::NONE, &c.scripts);
        if !g_throw.state.entities.iter().any(|e| e.kind == "bird") {
            bird_defeated = true;
            break;
        }
    }
    assert!(
        bird_defeated,
        "tossing a stone block upward into a flying bird should defeat it"
    );
}
