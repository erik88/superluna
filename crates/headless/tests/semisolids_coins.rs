use std::path::Path;
use std::sync::Arc;
use superluna_core::{Buttons, Game, Level, SUB, Status, TILE_PX};
use superluna_headless::{Content, observe};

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
    let ron = format!("(id: \"test\", name: \"Test\", {extra_fields} rows: [{rows_ron}])");
    let entities = std::fs::read_to_string(c.dir.join("entities.ron")).unwrap();
    let level = Arc::new(Level::parse(&ron, &entities).expect("level parses"));
    Game::new(level, c.feel.clone(), 0, &c.scripts)
}

#[test]
fn player_jumps_up_through_overlapping_semisolids_and_lands_on_top() {
    let c = content();
    // Two overlapping semi-solids: a lower wide ledge at row 4 (cols 2..10) and a taller
    // narrower ledge behind it at row 2 (cols 5..9).
    let mut g = make_game(
        &c,
        r#"semisolids: [
            (x: 5, y: 2, w: 4, h: 5, style: "moss"),
            (x: 2, y: 4, w: 8, h: 3, style: "meadow"),
        ],"#,
        &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "....P...........",
            "################",
        ],
    );
    // Settle onto ground at row 6 (feet at y = 96 px).
    for _ in 0..5 {
        g.step(Buttons::NONE, &c.scripts);
    }
    assert!(g.state.player.on_ground);
    assert_eq!(
        (g.state.player.y + g.player_h_sub()).div_euclid(SUB),
        6 * TILE_PX
    );

    // Jump straight up through the row-4 semi-solid body and land on row 4 (feet at y = 64 px).
    for _ in 0..16 {
        g.step(Buttons::JUMP, &c.scripts);
    }
    for _ in 0..30 {
        g.step(Buttons::NONE, &c.scripts);
    }
    assert!(g.state.player.on_ground);
    assert_eq!(
        (g.state.player.y + g.player_h_sub()).div_euclid(SUB),
        4 * TILE_PX,
        "player should pass up through semi-solid body and land on top at row 4"
    );

    // Walk right onto col 6 (inside the taller semi-solid's body), then jump up onto row 2.
    for _ in 0..24 {
        g.step(Buttons::RIGHT, &c.scripts);
    }
    for _ in 0..18 {
        g.step(Buttons::JUMP, &c.scripts);
    }
    for _ in 0..35 {
        g.step(Buttons::NONE, &c.scripts);
    }
    assert!(g.state.player.on_ground);
    assert_eq!(
        (g.state.player.y + g.player_h_sub()).div_euclid(SUB),
        2 * TILE_PX,
        "player should jump up through overlapping semi-solid and land on upper top at row 2"
    );
}

#[test]
fn enemies_walk_on_semisolids_and_turn_at_edges_even_with_overlapping_body() {
    let c = content();
    // Tall background semi-solid spans cols 2..12 at row 1.
    // Foreground semi-solid spans cols 4..8 at row 4.
    // A walker spawns on row 3, col 6 (standing on row 4) and must patrol cols 4..8 without
    // treating the taller semi-solid's interior body at row 4 (cols 2..4, 8..12) as floor.
    let mut g = make_game(
        &c,
        r#"legend: { 'w': "walker" },
        semisolids: [
            (x: 2, y: 1, w: 10, h: 6, style: "moss"),
            (x: 4, y: 4, w: 4, h: 3, style: "meadow"),
        ],"#,
        &[
            "................",
            "................",
            "................",
            "......w.........",
            "................",
            ".P..............",
            "################",
        ],
    );
    let mut turned_right = false;
    let mut turned_left = false;
    for _ in 0..240 {
        g.step(Buttons::NONE, &c.scripts);
        let w = &g.state.entities[0];
        let feet_y = (w.y + 14 * SUB).div_euclid(SUB);
        assert_eq!(
            feet_y,
            4 * TILE_PX,
            "walker should stay standing on semi-solid row 4"
        );
        let dir = w.vars.get("dir").copied().unwrap_or(0);
        if dir > 0 {
            turned_right = true;
        }
        if turned_right && dir < 0 {
            turned_left = true;
        }
        let cx = w.x.div_euclid(SUB);
        assert!(
            (4 * TILE_PX - 2..=8 * TILE_PX).contains(&cx),
            "walker must stay on cols 4..8 (got x={cx})"
        );
    }
    assert!(
        turned_right && turned_left,
        "walker should turn at both edges of semi-solid"
    );
}

#[test]
fn carried_stone_and_tossed_roller_land_on_semisolid_tops() {
    let c = content();
    // 1. Player grabs a stone block and tosses it UP through a semi-solid 1 tile above ground;
    // it passes upward through the semi-solid body and lands cleanly on its top row.
    let mut g = make_game(
        &c,
        r#"legend: { 's': "stone" },
        semisolids: [
            (x: 3, y: 5, w: 6, h: 2, style: "timber"),
        ],"#,
        &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "....P.s.........",
            "################",
        ],
    );
    let rx = Buttons::RIGHT.with(Buttons::RUN);
    for _ in 0..45 {
        g.step(rx, &c.scripts);
        if g.state.player.carrying.is_some() {
            break;
        }
    }
    assert!(g.state.player.carrying.is_some(), "should pick up stone");
    // Hold UP + RUN for a frame so `player_up` is latched, then release RUN while holding UP.
    g.step(Buttons::UP.with(Buttons::RUN), &c.scripts);
    g.step(Buttons::UP, &c.scripts);
    assert!(
        g.state.player.carrying.is_none(),
        "stone should be tossed upward"
    );

    for _ in 0..60 {
        g.step(Buttons::NONE, &c.scripts);
    }
    let stone = &g.state.entities[0];
    assert!(stone.on_ground, "tossed stone should land on semi-solid");
    assert_eq!(
        (stone.y + 16 * SUB).div_euclid(SUB),
        5 * TILE_PX,
        "stone should rest on semi-solid top row 5"
    );

    // 2. A rolling shell kicked across a semi-solid rides along its top surface.
    let mut g2 = make_game(
        &c,
        r#"legend: { 'r': "roller" },
        semisolids: [
            (x: 2, y: 4, w: 10, h: 3, style: "meadow"),
        ],"#,
        &[
            "................",
            "................",
            "................",
            "....r...........",
            "................",
            ".P..............",
            "################",
        ],
    );
    g2.state.entities[0].vars.insert("state".into(), 2);
    g2.state.entities[0].vars.insert("dir".into(), 1);
    g2.state.entities[0].vars.insert("roll_speed".into(), 736);
    g2.state.entities[0].vx = 736;
    for _ in 0..20 {
        g2.step(Buttons::NONE, &c.scripts);
    }
    let roller = &g2.state.entities[0];
    assert!(roller.on_ground, "rolling shell should stay on semi-solid");
    assert_eq!(
        (roller.y + 14 * SUB).div_euclid(SUB),
        4 * TILE_PX,
        "rolling shell should ride along semi-solid top row 4"
    );
}

#[test]
fn coins_and_moon_coins_collect_once_and_survive_save_restore() {
    let c = content();
    let mut g = make_game(
        &c,
        "",
        &[
            "................",
            "................",
            "..P..ooo..O..G..",
            "################",
        ],
    );
    assert_eq!(g.level.coins.len(), 4);
    assert_eq!(g.level.total_moon_coins(), 1);
    assert_eq!(g.state.coins, 0);
    assert_eq!(g.state.moon_coins, 0);

    // Walk across the 3 regular coins, save mid-way, then collect the moon coin and reach goal.
    let mut saved = None;
    for _ in 0..160 {
        g.step(Buttons::RIGHT, &c.scripts);
        if saved.is_none() && g.state.coins == 2 {
            saved = Some(g.state.clone());
        }
        if g.state.status == Status::Won {
            break;
        }
    }
    assert_eq!(g.state.status, Status::Won);
    assert_eq!(g.state.coins, 3);
    assert_eq!(g.state.moon_coins, 1);
    let obs = observe(&g, true);
    assert_eq!(obs["coins"], 3);
    assert_eq!(obs["moon_coins"], 1);
    assert_eq!(obs["total_moon_coins"], 1);

    // Restoring the mid-run save state replays identically and never double-counts coins.
    let mid = saved.expect("should hit 2 coins mid-run");
    let mut g2 = Game::with_state(g.level.clone(), g.feel.clone(), mid);
    for _ in 0..160 {
        g2.step(Buttons::RIGHT, &c.scripts);
        if g2.state.status == Status::Won {
            break;
        }
    }
    assert_eq!(g2.state.coins, 3);
    assert_eq!(g2.state.moon_coins, 1);
    assert_eq!(g2.hash(), g.hash());
}

#[test]
fn thrown_and_kicked_objects_collect_coins_and_moon_coins() {
    let c = content();

    // 1. Forward-thrown stone block collects regular coins and a Moon Coin along its short heavy arc,
    // then stops collecting once it comes to rest on the ground.
    let mut g = make_game(
        &c,
        "legend: { 's': \"stone\" },",
        &[
            "................",
            "................",
            "................",
            "................",
            "..P.soO.........",
            "################",
        ],
    );
    let rx = Buttons::RIGHT.with(Buttons::RUN);
    for _ in 0..45 {
        g.step(rx, &c.scripts);
        if g.state.player.carrying.is_some() {
            break;
        }
    }
    assert!(g.state.player.carrying.is_some(), "should pick up stone");
    assert_eq!(g.state.coins, 0);
    // Throw forward while running, then immediately stop moving so only the thrown stone reaches the coins.
    g.step(Buttons::RIGHT, &c.scripts);
    assert!(g.state.player.carrying.is_none());
    for _ in 0..60 {
        g.step(Buttons::NONE, &c.scripts);
    }
    assert!(
        (g.state.player.x + g.feel.player_w * SUB).div_euclid(SUB) < 5 * TILE_PX,
        "player should stay clear of the coins so only the thrown stone collects them"
    );
    assert_eq!(
        g.state.coins, 1,
        "thrown stone block should collect regular coin"
    );
    assert_eq!(
        g.state.moon_coins, 1,
        "thrown stone block should collect Moon Coin"
    );
    assert!(
        !g.state.entities[0].collects_coins,
        "resting stone block should clear collects_coins once stopped"
    );

    // 2. Upward-tossed stone block snags an overhead coin (~2 tiles up).
    let mut g_up = make_game(
        &c,
        "legend: { 's': \"stone\" },",
        &[
            "................",
            "................",
            ".....o..........",
            "................",
            "...P.s..........",
            "################",
        ],
    );
    for _ in 0..45 {
        g_up.step(rx, &c.scripts);
        if g_up.state.player.carrying.is_some() {
            break;
        }
    }
    assert!(g_up.state.player.carrying.is_some());
    // Toss straight up while holding UP (heavy stone rises ~2 tiles).
    for _ in 0..10 {
        g_up.step(Buttons::UP.with(Buttons::RUN), &c.scripts);
    }
    g_up.step(Buttons::UP, &c.scripts);
    for _ in 0..45 {
        g_up.step(Buttons::NONE, &c.scripts);
    }
    assert_eq!(
        g_up.state.coins, 1,
        "upward-tossed stone block should collect overhead coin"
    );

    // 3. Ground-kicked roller shell collects coins and a Moon Coin as it rolls (including against a wall).
    let mut g_kick = make_game(
        &c,
        "legend: { 'r': \"roller\" },",
        &[
            "................",
            "................",
            "................",
            "..............##",
            "..P..r..oo.O.o##",
            "################",
        ],
    );
    // Start roller curled so walking into it kicks it right.
    g_kick.state.entities[0].vars.insert("state".into(), 1);
    g_kick.state.entities[0].vars.insert("timer".into(), 300);
    g_kick.state.entities[0].vx = 0;
    for _ in 0..40 {
        g_kick.step(Buttons::RIGHT, &c.scripts);
        if g_kick.state.entities[0].vars.get("state").copied() == Some(2) {
            break;
        }
    }
    assert_eq!(
        g_kick.state.entities[0].vars.get("state").copied(),
        Some(2),
        "player should kick the curled roller"
    );
    // Hold still while the kicked shell rolls through all 3 coins + Moon Coin (even the one flush with the wall).
    for _ in 0..70 {
        g_kick.step(Buttons::NONE, &c.scripts);
    }
    assert_eq!(
        g_kick.state.coins, 3,
        "kicked roller shell should collect all regular coins in its path"
    );
    assert_eq!(
        g_kick.state.moon_coins, 1,
        "kicked roller shell should collect Moon Coin"
    );

    // 4. Upward-tossed roller shell collects a high overhead Moon Coin.
    let mut g_toss = make_game(
        &c,
        "legend: { 'r': \"roller\" },",
        &[
            "................",
            ".....O..........",
            "................",
            "................",
            "................",
            "................",
            "...P.r..........",
            "################",
        ],
    );
    g_toss.state.entities[0].vars.insert("state".into(), 1);
    g_toss.state.entities[0].vars.insert("timer".into(), 300);
    g_toss.state.entities[0].vx = 0;
    for _ in 0..40 {
        g_toss.step(rx, &c.scripts);
        if g_toss.state.player.carrying.is_some() {
            break;
        }
    }
    assert!(g_toss.state.player.carrying.is_some());
    g_toss.step(Buttons::UP.with(Buttons::RUN), &c.scripts);
    g_toss.step(Buttons::UP, &c.scripts);
    for _ in 0..60 {
        g_toss.step(Buttons::NONE, &c.scripts);
    }
    assert_eq!(
        g_toss.state.moon_coins, 1,
        "upward-tossed roller should collect high overhead Moon Coin"
    );
}

#[test]
fn walking_enemies_and_resting_objects_do_not_collect_coins() {
    let c = content();
    let mut g = make_game(
        &c,
        "legend: { 'w': \"walker\", 'r': \"roller\", 's': \"stone\" },",
        &[
            "....................",
            "....................",
            ".P...oo.w...oo.r..s.",
            "####################",
        ],
    );
    for _ in 0..90 {
        g.step(Buttons::NONE, &c.scripts);
    }
    assert_eq!(
        g.state.coins, 0,
        "walking enemies and untouched resting objects must not collect coins"
    );
}
