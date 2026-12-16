use std::path::Path;
use std::sync::Arc;
use superluna_core::{Buttons, Game, Level, SUB, Status, TILE};
use superluna_headless::{Content, ascii_view};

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
    let ron = format!(
        "(id: \"bouncer-test\", name: \"Bouncer Test\", {extra_fields} rows: [{rows_ron}])"
    );
    let entities = std::fs::read_to_string(c.dir.join("entities.ron")).unwrap();
    let level = Arc::new(Level::parse(&ron, &entities).expect("level parses"));
    Game::new(level, c.feel.clone(), 0, &c.scripts)
}

#[test]
fn hidden_and_visible_bouncers_initialize_and_reveal_on_contact() {
    let c = content();
    let mut g = make_game(
        &c,
        r#"entities: [
            (kind: "hidden_bouncer", x: Some(3), y: Some(2)),
            (kind: "bouncer", x: Some(7), y: Some(3), vars: { "hidden": 1 }),
            (kind: "bouncer", x: Some(10), y: Some(4)),
        ],"#,
        &[
            "................",
            "................",
            "................",
            "................",
            "...P...........G",
            "################",
        ],
    );

    // Hidden bouncers start unrevealed; regular bouncer starts visible.
    assert_eq!(g.state.entities[0].vars.get("revealed").copied(), Some(0));
    assert_eq!(g.state.entities[1].vars.get("revealed").copied(), Some(0));
    assert_eq!(g.state.entities[2].vars.get("revealed").copied(), Some(1));

    let view_before = ascii_view(&g).join("\n");
    assert!(
        !view_before.contains('h'),
        "unrevealed hidden_bouncer should not appear in ASCII view"
    );
    assert!(
        view_before.contains('b'),
        "visible bouncer should appear in ASCII view from start"
    );

    // Settle on ground, then jump straight up into the hidden_bouncer overhead at (3, 2).
    g.step(Buttons::NONE, &c.scripts);
    let mut revealed_and_bounced_down = false;
    for _ in 0..30 {
        g.step(Buttons::JUMP, &c.scripts);
        assert!(
            g.state.script_errors.is_empty(),
            "{:?}",
            g.state.script_errors
        );
        if g.state.entities[0].vars.get("revealed").copied() == Some(1) {
            assert!(
                g.state.player.vy > 0,
                "hitting hidden_bouncer from below should bounce player downward (vy={})",
                g.state.player.vy
            );
            assert!(
                g.state.player.y >= g.state.entities[0].y + TILE,
                "player should be separated cleanly below the bouncer"
            );
            revealed_and_bounced_down = true;
            break;
        }
    }
    assert!(
        revealed_and_bounced_down,
        "jumping up into hidden_bouncer should reveal it and bounce player down"
    );
    assert_eq!(g.state.status, Status::Playing);

    // Once revealed, it stays revealed and appears in ASCII view.
    for _ in 0..20 {
        g.step(Buttons::NONE, &c.scripts);
    }
    assert_eq!(g.state.entities[0].vars.get("revealed").copied(), Some(1));
    assert!(ascii_view(&g).join("\n").contains('h'));
}

#[test]
fn bouncer_bounces_away_from_top_left_and_right_faces() {
    let c = content();

    // 1. Top bounce: jump-held reaches significantly higher than jump-released.
    let run_top_bounce = |hold_jump: bool| -> i32 {
        let mut g = make_game(
            &c,
            r#"entities: [(kind: "bouncer", x: Some(4), y: Some(7))],"#,
            &[
                "............",
                "............",
                "............",
                "............",
                "............",
                "....P.......",
                "............",
                "............",
                "...........G",
                "############",
            ],
        );
        let mut bounced = false;
        let mut min_y = i32::MAX;
        for _ in 0..80 {
            let b = if hold_jump {
                Buttons::JUMP
            } else {
                Buttons::NONE
            };
            g.step(b, &c.scripts);
            if !bounced && g.state.player.vy < 0 {
                bounced = true;
            }
            if bounced {
                min_y = min_y.min(g.state.player.y);
            }
        }
        assert!(bounced, "falling onto bouncer top should bounce player up");
        assert_eq!(g.state.status, Status::Playing);
        (7 * TILE - g.feel.player_h * SUB - min_y) / SUB
    };
    let low_px = run_top_bounce(false);
    let high_px = run_top_bounce(true);
    assert!(
        low_px >= 28,
        "released top bounce should lift cleanly (got {low_px} px)"
    );
    assert!(
        high_px > low_px + 25,
        "holding jump on top bounce should reach significantly higher ({high_px} px vs {low_px} px)"
    );

    // 2. Left face bounce: walking right into a bouncer bounces player leftward with a hop.
    let mut g_left = make_game(
        &c,
        r#"entities: [(kind: "bouncer", x: Some(6), y: Some(4))],"#,
        &[
            "............",
            "............",
            "............",
            "............",
            "...P.......G",
            "############",
        ],
    );
    let mut bounced_left = false;
    for _ in 0..50 {
        g_left.step(Buttons::RIGHT, &c.scripts);
        if g_left.state.player.vx < -300 {
            assert!(
                g_left.state.player.vy < 0,
                "side bounce from ground should include a lively upward hop"
            );
            assert!(
                g_left.state.player.x + g_left.feel.player_w * SUB <= 6 * TILE,
                "left face bounce should separate player cleanly to left of bouncer"
            );
            bounced_left = true;
            break;
        }
    }
    assert!(
        bounced_left,
        "running into left side of bouncer should bounce player left"
    );

    // 3. Right face bounce: walking left into a bouncer bounces player rightward with a hop.
    let mut g_right = make_game(
        &c,
        r#"entities: [(kind: "bouncer", x: Some(4), y: Some(4))],"#,
        &[
            "............",
            "............",
            "............",
            "............",
            ".......P...G",
            "############",
        ],
    );
    let mut bounced_right = false;
    for _ in 0..50 {
        g_right.step(Buttons::LEFT, &c.scripts);
        if g_right.state.player.vx > 300 {
            assert!(g_right.state.player.vy < 0);
            assert!(
                g_right.state.player.x >= 5 * TILE,
                "right face bounce should separate player cleanly to right of bouncer"
            );
            bounced_right = true;
            break;
        }
    }
    assert!(
        bounced_right,
        "running into right side of bouncer should bounce player right"
    );
}

#[test]
fn bouncer_retriggers_cleanly_respects_walls_and_is_deterministic() {
    let c = content();

    // Repeated top bounces + determinism across save/restore.
    let mut g = make_game(
        &c,
        r#"entities: [(kind: "hidden_bouncer", x: Some(5), y: Some(5))],"#,
        &[
            "............",
            "............",
            "............",
            ".....P......",
            "............",
            "............",
            "...........G",
            "############",
        ],
    );
    let mut bounces = 0;
    let mut prev_anim = 0;
    for _ in 0..140 {
        g.step(Buttons::NONE, &c.scripts);
        let anim = g.state.entities[0].vars.get("anim").copied().unwrap_or(0);
        if anim > prev_anim {
            bounces += 1;
        }
        prev_anim = anim;
    }
    assert!(
        bounces >= 2,
        "player falling repeatedly onto a revealed bouncer should keep bouncing (saw {bounces})"
    );

    let saved = g.state.clone();
    let mut clone = Game::with_state(g.level.clone(), g.feel.clone(), saved);
    for _ in 0..60 {
        g.step(Buttons::NONE, &c.scripts);
        clone.step(Buttons::NONE, &c.scripts);
        assert_eq!(g.hash(), clone.hash());
    }

    // Bouncer right next to a solid wall must never embed player into the wall.
    let mut g_wall = make_game(
        &c,
        r#"entities: [(kind: "bouncer", x: Some(4), y: Some(4))],"#,
        &[
            "............",
            "............",
            "............",
            "............",
            "..#P.......G",
            "############",
        ],
    );
    for _ in 0..40 {
        g_wall.step(Buttons::RIGHT, &c.scripts);
        assert!(
            g_wall.state.player.x >= 3 * TILE,
            "bouncer next to a wall must never push player into solid wall"
        );
    }
}
