use std::path::Path;
use std::sync::Arc;
use superluna_core::{Buttons, Game, Level, SUB, Status, TILE_PX};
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
    let ron = format!("(id: \"test\", name: \"Test\", {extra_fields} rows: [{rows_ron}])");
    let entities = std::fs::read_to_string(c.dir.join("entities.ron")).unwrap();
    let level = Arc::new(Level::parse(&ron, &entities).expect("level parses"));
    Game::new(level, c.feel.clone(), 0, &c.scripts)
}

#[test]
fn gentle_2_to_1_solid_hill_walk_crest_descend_and_slide() {
    let c = content();
    // 2:1 gentle hill: 6 cols up (cols 4..10, rise 3), 4 cols flat crest (10..14, row 4),
    // 6 cols down (cols 14..20, rise 3), then flat ground to col 36.
    let mut g = make_game(
        &c,
        r#"slopes: [
            (x: 4, y: 6, rise: 3, dir: 1, grade: Gentle),
            (x: 14, y: 6, rise: 3, dir: -1, grade: Gentle),
        ],"#,
        &[
            "....................................",
            "....................................",
            "....................................",
            "....................................",
            "..........####......................",
            "..........####......................",
            ".P........####......................",
            "####################################",
        ],
    );
    // Walk up the 2:1 slope onto the flat crest at row 4 without snagging.
    let mut saw_gentle_up = false;
    let mut reached_crest = false;
    for _ in 0..160 {
        g.step(Buttons::RIGHT, &c.scripts);
        if g.state.player.ground_slope.is_some_and(|s| !s.is_steep()) {
            saw_gentle_up = true;
        }
        let feet_y = (g.state.player.y + g.player_h_sub()).div_euclid(SUB);
        if g.state.player.on_ground
            && g.state.player.ground_slope.is_none()
            && feet_y == 4 * TILE_PX
        {
            reached_crest = true;
            break;
        }
    }
    assert!(saw_gentle_up, "should climb gentle 2:1 slope");
    assert!(reached_crest, "should smoothly crest onto flat row 4");

    // Continue walking across the crest and onto the 2:1 downhill slope, then press Down to slide!
    let mut slid_down = false;
    for _ in 0..100 {
        let on_down = g
            .state
            .player
            .ground_slope
            .is_some_and(|s| s.downhill_dir() > 0);
        let inp = if on_down || g.state.player.sliding {
            Buttons::DOWN
        } else {
            Buttons::RIGHT
        };
        g.step(inp, &c.scripts);
        if g.state.player.sliding {
            slid_down = true;
        }
    }
    assert!(slid_down, "should slide down gentle 2:1 slope");
    assert_eq!(
        (g.state.player.y + g.player_h_sub()).div_euclid(SUB),
        7 * TILE_PX,
        "should finish sliding onto flat ground row 7"
    );
}

#[test]
fn sloped_semisolid_jump_through_and_walk_over() {
    let c = content();
    // Sloped semi-solid mound: left 45° ramp (cols 4..7), flat top (cols 7..10 at row 4),
    // right 2:1 gentle ramp (cols 10..14), body down to row 8.
    let mut g = make_game(
        &c,
        r#"semisolids: [
            (x: 4, y: 4, w: 10, h: 4, style: "moss", left_slope: Steep(3), right_slope: Gentle(2)),
        ],"#,
        &[
            "....................",
            "....................",
            "....................",
            "....................",
            "....................",
            "....................",
            "....................",
            "......P.............",
            "####################",
        ],
    );
    // Player starts at col 6, row 7 (underneath the sloped semi-solid body!).
    // Jump straight up through the sloped semi-solid and land cleanly on its sloped/top surface!
    for _ in 0..5 {
        g.step(Buttons::NONE, &c.scripts);
    }
    for _ in 0..18 {
        g.step(Buttons::JUMP, &c.scripts);
    }
    for _ in 0..35 {
        g.step(Buttons::NONE, &c.scripts);
    }
    assert!(
        g.state.player.on_ground,
        "player should land on sloped semi-solid"
    );
    assert!(
        g.state.player.ground_slope.is_some(),
        "player should land directly on the semi-solid's 45-deg slope"
    );
    let feet_y = (g.state.player.y + g.player_h_sub()).div_euclid(SUB);
    assert!(
        feet_y < 7 * TILE_PX,
        "player should land on upper sloped semi-solid (got feet_y={feet_y})"
    );

    // Now walk right across the flat top and down the 2:1 sloped semi-solid shoulder!
    let mut saw_gentle_down = false;
    for _ in 0..100 {
        g.step(Buttons::RIGHT, &c.scripts);
        if g.state
            .player
            .ground_slope
            .is_some_and(|s| !s.is_steep() && s.downhill_dir() > 0)
        {
            saw_gentle_down = true;
        }
    }
    assert!(
        saw_gentle_down,
        "player should walk smoothly down the 2:1 sloped semi-solid shoulder"
    );
}

#[test]
fn slope_slide_defeats_enemies_and_cancels_on_uphill() {
    let c = content();
    // 6-tile 45° downhill slope into flat ground with two walkers waiting at the bottom.
    let mut g = make_game(
        &c,
        r#"legend: { 'w': "walker", 'r': "roller" },
        slopes: [
            (x: 5, y: 8, rise: 5, dir: -1, grade: Steep),
        ],"#,
        &[
            "............................",
            "............................",
            "............................",
            "...P........................",
            "#####.......................",
            "#####.......................",
            "#####.......................",
            "#####.......................",
            "#####........w...r..........",
            "############################",
        ],
    );
    // Walk onto the downhill slope, then press Down to butt-slide through both enemies!
    let mut slid = false;
    for _ in 0..110 {
        let inp = if g.state.player.ground_slope.is_some() || slid {
            slid = true;
            Buttons::DOWN
        } else {
            Buttons::RIGHT
        };
        g.step(inp, &c.scripts);
        assert_eq!(
            g.state.status,
            Status::Playing,
            "sliding into enemies must not hurt the player"
        );
    }
    assert!(
        g.state.entities.is_empty(),
        "sliding down slope and across flat carry-out should defeat both enemies"
    );

    // Verify uphill cancel: start sliding down, then hold LEFT (uphill) -> exits slide cleanly.
    let mut g2 = make_game(
        &c,
        r#"slopes: [(x: 5, y: 8, rise: 5, dir: -1, grade: Steep)],"#,
        &[
            "....................",
            "....................",
            "....................",
            "...P................",
            "#####...............",
            "#####...............",
            "#####...............",
            "#####...............",
            "#####...............",
            "####################",
        ],
    );
    for _ in 0..45 {
        let inp = if g2.state.player.ground_slope.is_some() || g2.state.player.sliding {
            Buttons::DOWN
        } else {
            Buttons::RIGHT
        };
        g2.step(inp, &c.scripts);
        if g2.state.player.sliding && g2.state.player.vx > 200 {
            break;
        }
    }
    assert!(g2.state.player.sliding);
    g2.step(Buttons::LEFT, &c.scripts);
    assert!(
        !g2.state.player.sliding,
        "holding uphill should cancel slope-sliding immediately"
    );
}

#[test]
fn enemies_and_rolling_shells_traverse_sloped_semisolids() {
    let c = content();
    // Sloped semi-solid with a walker spawning on its flat top and walking smoothly down the slope
    // and turning around at the drop-off edge!
    let mut g = make_game(
        &c,
        r#"legend: { 'w': "walker", 'r': "roller" },
        semisolids: [
            (x: 4, y: 3, w: 8, h: 4, style: "meadow", left_slope: Steep(2), right_slope: Steep(2)),
        ],"#,
        &[
            "....................",
            "....................",
            "........w...........",
            "....................",
            "....................",
            "....................",
            ".P..................",
            "####################",
        ],
    );
    let mut went_down_left_slope = false;
    let mut turned_right = false;
    for _ in 0..180 {
        g.step(Buttons::NONE, &c.scripts);
        let w = &g.state.entities[0];
        let feet_y = (w.y + 14 * SUB).div_euclid(SUB);
        if feet_y > 3 * TILE_PX + 8 {
            went_down_left_slope = true;
        }
        assert!(
            feet_y <= 5 * TILE_PX + 2,
            "walker should turn around at bottom of sloped semi-solid instead of falling off (feet_y={feet_y})"
        );
        if w.vars.get("dir").copied().unwrap_or(0) > 0 {
            turned_right = true;
        }
    }
    assert!(
        went_down_left_slope,
        "walker should walk down the semi-solid slope"
    );
    assert!(
        turned_right,
        "walker should turn around at the slope's ledge edge"
    );
}

#[test]
fn descending_slope_transitions_onto_intersecting_platform_bar() {
    let c = content();
    // Moss hill descending slope at cols 7..=8, rows 3..=4 intersects a horizontal `=` platform
    // bar at row 4, cols 7..=11. Running down the slope should smoothly catch onto the bar at
    // y = 4 * TILE_PX instead of falling through to the ground below.
    let mut g = make_game(
        &c,
        r#"semisolids: [
            (x: 2, y: 3, w: 7, h: 4, style: "moss", right_slope: Steep(2)),
        ],"#,
        &[
            "....................",
            "....................",
            "....P...............",
            "....................",
            ".......=====........",
            "....................",
            "####################",
        ],
    );
    let feet_y_px = |g: &Game| (g.state.player.y + g.player_h_sub()).div_euclid(SUB);
    // Settle onto the hill top first.
    for _ in 0..10 {
        g.step(Buttons::NONE, &c.scripts);
    }
    assert!(g.state.player.on_ground);
    assert_eq!(feet_y_px(&g), 3 * TILE_PX);

    // Run right down the slope across the intersecting platform bar.
    let mut stood_on_bar_past_slope = false;
    for _ in 0..70 {
        g.step(Buttons::RIGHT.with(Buttons::RUN), &c.scripts);
        let px = g.state.player.x.div_euclid(SUB);
        if (9 * TILE_PX..=11 * TILE_PX).contains(&px) {
            assert_eq!(
                feet_y_px(&g),
                4 * TILE_PX,
                "running down a slope into an intersecting platform bar should stay on the bar (px={px})"
            );
            assert!(g.state.player.on_ground);
            stood_on_bar_past_slope = true;
        }
    }
    assert!(
        stood_on_bar_past_slope,
        "player should run smoothly onto and across the intersecting platform bar"
    );
}

#[test]
fn enemies_patrol_full_sloped_semisolid_without_oscillating() {
    let c = content();
    // Sloped semi-solid mound: left 2:1 gentle slope (cols 4..8, rise 2), flat top (cols 8..11),
    // right 45-deg steep slope (cols 11..13, rise 2), with real drop-offs at cols 3 and 13.
    let mut g = make_game(
        &c,
        r#"legend: { 'w': "walker", 'r': "roller" },
        semisolids: [
            (x: 4, y: 3, w: 9, h: 4, style: "meadow", left_slope: Gentle(2), right_slope: Steep(2)),
        ],"#,
        &[
            "....................",
            "....................",
            ".........w..........",
            "....................",
            "....................",
            "....................",
            ".P..................",
            "####################",
        ],
    );
    let mut min_x = i32::MAX;
    let mut max_x = i32::MIN;
    let mut turns = 0u32;
    let mut prev_dir = -1i64;
    for _ in 0..800 {
        g.step(Buttons::NONE, &c.scripts);
        let w = &g.state.entities[0];
        let cx = (w.x + 7 * SUB).div_euclid(SUB);
        let feet_y = (w.y + 14 * SUB).div_euclid(SUB);
        min_x = min_x.min(cx);
        max_x = max_x.max(cx);
        assert!(
            feet_y <= 5 * TILE_PX + 2,
            "walker should stay on the sloped semi-solid instead of falling off (feet_y={feet_y})"
        );
        let dir = w.vars.get("dir").copied().unwrap_or(0);
        if dir != prev_dir {
            turns += 1;
            prev_dir = dir;
        }
    }
    // Must reach near the bottom of the left gentle slope (col 4) AND climb all the way back up,
    // across the flat top, and down the right steep slope (col 12).
    assert!(
        min_x <= 4 * TILE_PX + 10,
        "walker should descend to bottom of left gentle slope (min_x={min_x})"
    );
    assert!(
        max_x >= 12 * TILE_PX + 4,
        "walker should climb back up left slope and reach bottom of right steep slope (max_x={max_x})"
    );
    assert!(
        turns <= 4,
        "walker should only turn at the two ledge ends, not oscillate on slopes (turns={turns})"
    );
}

#[test]
fn enemies_traverse_solid_slopes_onto_flat_ground_and_respect_real_ledges() {
    let c = content();
    // Solid hill: flat ground cols 1..4 (wall at col 0), 2:1 gentle up cols 4..8 (rise 2),
    // flat crest cols 8..10, 45-deg steep down cols 10..12 (rise 2), flat ground cols 12..15,
    // then a 1-tile flat drop-off ledge at col 15 (floor drops from row 6 to row 7) plus an
    // overhead platform at row 5 over the drop-off.
    let mut g = make_game(
        &c,
        r#"legend: { 'w': "walker", 'r': "roller" },
        slopes: [
            (x: 4, y: 5, rise: 2, dir: 1, grade: Gentle),
            (x: 10, y: 5, rise: 2, dir: -1, grade: Steep),
        ],"#,
        &[
            "....................",
            "....................",
            "....................",
            "........w...........",
            "#.......##..........",
            "#..r....##.....===..",
            "###############...P.",
            "####################",
        ],
    );
    let mut w_min_x = i32::MAX;
    let mut w_max_x = i32::MIN;
    let mut w_turns = 0u32;
    let mut w_prev_dir = -1i64;

    let mut r_min_x = i32::MAX;
    let mut r_max_x = i32::MIN;
    let mut r_turns = 0u32;
    let mut r_prev_dir = -1i64;

    for _ in 0..900 {
        g.step(Buttons::NONE, &c.scripts);
        let w = g
            .state
            .entities
            .iter()
            .find(|e| e.kind == "walker")
            .unwrap();
        let w_cx = (w.x + 7 * SUB).div_euclid(SUB);
        let w_feet_y = (w.y + 14 * SUB).div_euclid(SUB);
        w_min_x = w_min_x.min(w_cx);
        w_max_x = w_max_x.max(w_cx);
        assert!(
            w_feet_y <= 6 * TILE_PX + 1,
            "walker must not step off the 1-tile ledge drop at col 15 (feet_y={w_feet_y}, cx={w_cx})"
        );
        let w_dir = w.vars.get("dir").copied().unwrap_or(0);
        if w_dir != w_prev_dir {
            w_turns += 1;
            w_prev_dir = w_dir;
        }

        let r = g
            .state
            .entities
            .iter()
            .find(|e| e.kind == "roller")
            .unwrap();
        let r_cx = (r.x + 7 * SUB).div_euclid(SUB);
        let r_feet_y = (r.y + 14 * SUB).div_euclid(SUB);
        r_min_x = r_min_x.min(r_cx);
        r_max_x = r_max_x.max(r_cx);
        assert!(
            r_feet_y <= 6 * TILE_PX + 1,
            "roller must not step off the 1-tile ledge drop at col 15 (feet_y={r_feet_y}, cx={r_cx})"
        );
        let r_dir = r.vars.get("dir").copied().unwrap_or(0);
        if r_dir != r_prev_dir {
            r_turns += 1;
            r_prev_dir = r_dir;
        }
    }

    // Both enemies should traverse the entire range: left flat ground (col 1) <-> crest <-> right
    // flat ground (col 14), turning only at the left wall (col 1) and right 1-tile ledge (col 15).
    assert!(
        w_min_x <= 2 * TILE_PX,
        "walker should descend gentle slope onto left flat ground (w_min_x={w_min_x})"
    );
    assert!(
        w_max_x >= 14 * TILE_PX,
        "walker should climb gentle slope, descend steep slope, and reach right flat ground (w_max_x={w_max_x})"
    );
    assert!(
        w_turns <= 4,
        "walker should not oscillate on solid slopes (w_turns={w_turns})"
    );

    assert!(
        r_min_x <= 2 * TILE_PX,
        "roller should reach left wall on flat ground (r_min_x={r_min_x})"
    );
    assert!(
        r_max_x >= 14 * TILE_PX,
        "roller should climb gentle slope, descend steep slope, and reach right flat ground (r_max_x={r_max_x})"
    );
    assert!(
        r_turns <= 4,
        "roller should not oscillate on solid slopes (r_turns={r_turns})"
    );
}
