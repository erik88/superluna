use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use superluna_core::{
    Buttons, EXIT_NORMAL, EXIT_SECRET, Game, Level, MapDir, OverworldEvent, OverworldState, Status,
    WorldMap, WorldProgress,
};
use superluna_headless::Content;
use superluna_script_rhai::RhaiBackend;

fn content_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

const TEST_WORLD_A_RON: &str = r#"(
    id: "test-world-a",
    name: "Test Meadow",
    theme: Meadow,
    start_node: "camp",
    nodes: [
        (id: "camp", name: Some("Camp"), x: 2, y: 6, kind: Marker),
        (id: "stage-1", name: Some("Stage 1"), x: 6, y: 6, kind: Level(level_id: "stage-1", has_secret_exit: true)),
        (id: "stage-secret", name: Some("Secret"), x: 6, y: 3, kind: Level(level_id: "stage-secret", has_secret_exit: false)),
        (id: "warp-b", name: Some("Warp"), x: 10, y: 3, kind: Warp(target_world: "test-world-b", target_node: "b-entry")),
    ],
    edges: [
        (id: "camp-to-s1", from: "camp", to: "stage-1", unlock: Always),
        (id: "s1-to-secret", from: "stage-1", to: "stage-secret", unlock: ClearedExit(level: "stage-1", exit: "secret")),
        (id: "secret-to-warp", from: "stage-secret", to: "warp-b", unlock: ClearedExit(level: "stage-secret", exit: "normal")),
    ],
    rows: [
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
    ],
)"#;

const TEST_WORLD_B_RON: &str = r#"(
    id: "test-world-b",
    name: "Test Ridge",
    theme: Twilight,
    start_node: "b-entry",
    nodes: [
        (id: "b-entry", name: Some("Entry"), x: 2, y: 6, kind: Marker),
        (id: "b-plaza", name: Some("Plaza"), x: 6, y: 6, kind: Marker),
        (id: "stage-b1", name: Some("Stage B1"), x: 10, y: 6, kind: Level(level_id: "stage-b1", has_secret_exit: false)),
    ],
    edges: [
        (id: "entry-to-plaza", from: "b-entry", to: "b-plaza", unlock: Always),
        (id: "plaza-to-b1", from: "b-plaza", to: "stage-b1", unlock: MoonCoins(3)),
    ],
    rows: [
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
    ],
)"#;

#[test]
fn worlds_load_validate_and_support_full_progression_and_warp() {
    // Verify authored content loads and parses cleanly without asserting specific level layouts.
    let _content = Content::load(content_dir()).expect("content and worlds load cleanly");

    // Exercise full overworld progression, secret-exit reveals, Moon Coin gates, and cross-world
    // warps against self-contained synthetic worlds so level-design edits never break code tests.
    let world_a = Arc::new(WorldMap::parse(TEST_WORLD_A_RON).expect("test world A parses"));
    let world_b = Arc::new(WorldMap::parse(TEST_WORLD_B_RON).expect("test world B parses"));
    let mut worlds = BTreeMap::new();
    worlds.insert(world_a.id.clone(), world_a.clone());
    worlds.insert(world_b.id.clone(), world_b.clone());

    let mut progress = WorldProgress::new(&world_a.id, &world_a.start_node);
    progress.seed_initial_reveals(&worlds);
    let mut state = OverworldState::new(&world_a, &world_a.start_node);

    // Walk east from camp to stage-1.
    let evs = state.step(&world_a, &mut progress, Some(MapDir::Right), false);
    assert_eq!(evs, vec![OverworldEvent::StartedWalk]);
    for _ in 0..160 {
        state.step(&world_a, &mut progress, None, false);
        if !state.is_busy() {
            break;
        }
    }
    assert_eq!(state.current_node, "stage-1");

    // Clear stage-1 secret exit with 2 Moon Coins -> reveals s1-to-secret.
    progress.record_level_clear("stage-1", EXIT_SECRET, &[true, true, false]);
    state.queue_new_reveals(&world_a, &mut progress);
    assert_eq!(state.pending_reveals, vec!["s1-to-secret".to_string()]);
    for _ in 0..240 {
        state.step(&world_a, &mut progress, None, false);
        if !state.is_busy() {
            break;
        }
    }
    // Walk north to stage-secret.
    let evs = state.step(&world_a, &mut progress, Some(MapDir::Up), false);
    assert_eq!(evs, vec![OverworldEvent::StartedWalk]);
    for _ in 0..240 {
        state.step(&world_a, &mut progress, None, false);
        if !state.is_busy() {
            break;
        }
    }
    assert_eq!(state.current_node, "stage-secret");

    // Clear stage-secret with 1 Moon Coin (total 3) -> reveals path to warp-b.
    progress.record_level_clear("stage-secret", EXIT_NORMAL, &[true, false, false]);
    assert_eq!(progress.total_moon_coins(), 3);
    state.queue_new_reveals(&world_a, &mut progress);
    for _ in 0..300 {
        state.step(&world_a, &mut progress, None, false);
        if !state.is_busy() {
            break;
        }
    }
    let evs = state.step(&world_a, &mut progress, Some(MapDir::Right), false);
    assert_eq!(evs, vec![OverworldEvent::StartedWalk]);
    for _ in 0..300 {
        state.step(&world_a, &mut progress, None, false);
        if !state.is_busy() {
            break;
        }
    }
    assert_eq!(state.current_node, "warp-b");

    // Confirm on warp-b emits Warp to test-world-b/b-entry.
    let evs = state.step(&world_a, &mut progress, None, true);
    assert_eq!(
        evs,
        vec![OverworldEvent::Warp {
            target_world: "test-world-b".into(),
            target_node: "b-entry".into(),
        }]
    );

    // Switch to World B: with 3 Moon Coins, the Moon Coin Gate unlocks and reveals!
    let mut b_state = OverworldState::new(&world_b, "b-entry");
    b_state.queue_new_reveals(&world_b, &mut progress);
    assert_eq!(b_state.pending_reveals, vec!["plaza-to-b1".to_string()]);
    for _ in 0..300 {
        b_state.step(&world_b, &mut progress, None, false);
        if !b_state.is_busy() {
            break;
        }
    }
    // Walk east to b-plaza, then east across the unlocked Moon Coin Gate to stage-b1.
    b_state.step(&world_b, &mut progress, Some(MapDir::Right), false);
    for _ in 0..200 {
        b_state.step(&world_b, &mut progress, None, false);
        if !b_state.is_busy() {
            break;
        }
    }
    assert_eq!(b_state.current_node, "b-plaza");

    b_state.step(&world_b, &mut progress, Some(MapDir::Right), false);
    for _ in 0..240 {
        b_state.step(&world_b, &mut progress, None, false);
        if !b_state.is_busy() {
            break;
        }
    }
    assert_eq!(b_state.current_node, "stage-b1");
}

#[test]
fn secret_goal_tile_and_rhai_win_exit_set_won_exit() {
    let content = Content::load(content_dir()).unwrap();
    let entities = std::fs::read_to_string(content_dir().join("entities.ron")).unwrap();

    // 1. SecretGoal tile (`S`) records `won_exit == Some("secret")`.
    let lvl_ron =
        "(id: \"sec-test\", name: \"Sec\", rows: [\"........\", \"..P..S..\", \"########\"])";
    let level = Arc::new(Level::parse(lvl_ron, &entities).unwrap());
    assert!(level.has_secret_exit());
    assert!(!level.has_normal_exit());
    let mut game = Game::new(level, content.feel.clone(), 0, &content.scripts);
    for _ in 0..80 {
        game.step(Buttons::RIGHT, &content.scripts);
        if game.state.status != Status::Playing {
            break;
        }
    }
    assert_eq!(game.state.status, Status::Won);
    assert_eq!(game.state.won_exit.as_deref(), Some(EXIT_SECRET));

    // 2. Rhai script `e.win_exit("secret")` triggers a named exit cleanly.
    let mut scripts = RhaiBackend::new();
    scripts
        .load("keyhole", "fn on_touch(e) { e.win_exit(\"secret\"); }")
        .unwrap();
    let ent_ron = "{\"keyhole\": (script: \"keyhole\", w: 12, h: 12, gravity: false, stompable: false, harmful: false)}";
    let lvl2_ron = "(id: \"key-test\", name: \"Key\", legend: {'k': \"keyhole\"}, rows: [\"........\", \"..P..k..\", \"########\"])";
    let level2 = Arc::new(Level::parse(lvl2_ron, ent_ron).unwrap());
    let mut game2 = Game::new(level2, content.feel.clone(), 0, &scripts);
    for _ in 0..80 {
        game2.step(Buttons::RIGHT, &scripts);
        if game2.state.status != Status::Playing {
            break;
        }
    }
    assert_eq!(game2.state.status, Status::Won);
    assert_eq!(game2.state.won_exit.as_deref(), Some(EXIT_SECRET));
}
