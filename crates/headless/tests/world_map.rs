use std::path::Path;
use std::sync::Arc;
use superluna_core::{
    Buttons, EXIT_NORMAL, EXIT_SECRET, Game, Level, MapDir, OverworldEvent, OverworldState, Status,
    WorldProgress, WorldTheme,
};
use superluna_headless::Content;
use superluna_script_rhai::RhaiBackend;

fn content_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

#[test]
fn worlds_load_validate_and_support_full_progression_and_warp() {
    let content = Content::load(content_dir()).expect("content and worlds load cleanly");
    let meadow = content
        .worlds
        .get("sunlit-meadow")
        .expect("sunlit-meadow world exists");
    let ridge = content
        .worlds
        .get("moonlit-ridge")
        .expect("moonlit-ridge world exists");

    // Meadow 1 ships with both normal and secret exits plus 3 Moon Coins.
    let m1 = content.level("meadow-1").unwrap();
    assert!(m1.has_normal_exit());
    assert!(m1.has_secret_exit());
    assert_eq!(m1.moon_coin_count(), 3);
    assert_eq!(m1.theme, WorldTheme::Meadow);

    // Moonlit Ridge levels use the matching Twilight theme.
    assert_eq!(
        content.level("moonlit-1").unwrap().theme,
        WorldTheme::Twilight
    );
    assert_eq!(
        content.level("moonlit-2").unwrap().theme,
        WorldTheme::Twilight
    );

    let mut progress = WorldProgress::new(&meadow.id, &meadow.start_node);
    progress.seed_initial_reveals(&content.worlds);
    let mut state = OverworldState::new(meadow, &meadow.start_node);

    // Walk east from camp to meadow-1.
    let evs = state.step(meadow, &mut progress, Some(MapDir::Right), false);
    assert_eq!(evs, vec![OverworldEvent::StartedWalk]);
    for _ in 0..160 {
        state.step(meadow, &mut progress, None, false);
        if !state.is_busy() {
            break;
        }
    }
    assert_eq!(state.current_node, "meadow-1");

    // Clear meadow-1 secret exit with 2 Moon Coins -> reveals m1-to-secret, not m1-to-m2.
    progress.record_level_clear("meadow-1", EXIT_SECRET, &[true, true, false]);
    state.queue_new_reveals(meadow, &mut progress);
    assert_eq!(state.pending_reveals, vec!["m1-to-secret".to_string()]);
    for _ in 0..240 {
        state.step(meadow, &mut progress, None, false);
        if !state.is_busy() {
            break;
        }
    }
    // Walk north to meadow-secret.
    let evs = state.step(meadow, &mut progress, Some(MapDir::Up), false);
    assert_eq!(evs, vec![OverworldEvent::StartedWalk]);
    for _ in 0..240 {
        state.step(meadow, &mut progress, None, false);
        if !state.is_busy() {
            break;
        }
    }
    assert_eq!(state.current_node, "meadow-secret");

    // Clear meadow-secret with 1 Moon Coin (total 3) -> reveals shortcut to warp-ridge.
    progress.record_level_clear("meadow-secret", EXIT_NORMAL, &[true, false, false]);
    assert_eq!(progress.total_moon_coins(), 3);
    state.queue_new_reveals(meadow, &mut progress);
    for _ in 0..300 {
        state.step(meadow, &mut progress, None, false);
        if !state.is_busy() {
            break;
        }
    }
    let evs = state.step(meadow, &mut progress, Some(MapDir::Right), false);
    assert_eq!(evs, vec![OverworldEvent::StartedWalk]);
    for _ in 0..300 {
        state.step(meadow, &mut progress, None, false);
        if !state.is_busy() {
            break;
        }
    }
    assert_eq!(state.current_node, "warp-ridge");

    // Confirm on warp-ridge emits Warp to moonlit-ridge/ridge-entry.
    let evs = state.step(meadow, &mut progress, None, true);
    assert_eq!(
        evs,
        vec![OverworldEvent::Warp {
            target_world: "moonlit-ridge".into(),
            target_node: "ridge-entry".into(),
        }]
    );

    // Switch to Moonlit Ridge: with 3 Moon Coins, the Moon Coin Gate unlocks and reveals!
    let mut ridge_state = OverworldState::new(ridge, "ridge-entry");
    ridge_state.queue_new_reveals(ridge, &mut progress);
    assert_eq!(
        ridge_state.pending_reveals,
        vec!["plaza-to-moonlit".to_string()]
    );
    for _ in 0..300 {
        ridge_state.step(ridge, &mut progress, None, false);
        if !ridge_state.is_busy() {
            break;
        }
    }
    // Walk east to ridge-plaza, then east across the unlocked Moon Bridge to moonlit-1.
    ridge_state.step(ridge, &mut progress, Some(MapDir::Right), false);
    for _ in 0..200 {
        ridge_state.step(ridge, &mut progress, None, false);
        if !ridge_state.is_busy() {
            break;
        }
    }
    assert_eq!(ridge_state.current_node, "ridge-plaza");

    ridge_state.step(ridge, &mut progress, Some(MapDir::Right), false);
    for _ in 0..240 {
        ridge_state.step(ridge, &mut progress, None, false);
        if !ridge_state.is_busy() {
            break;
        }
    }
    assert_eq!(ridge_state.current_node, "moonlit-1");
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
