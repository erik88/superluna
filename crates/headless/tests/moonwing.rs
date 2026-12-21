use std::path::Path;
use std::sync::Arc;
use superluna_core::{Buttons, Game, Level, Powerup, SUB, Status, TILE, Tile};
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
    let ron = format!(
        "(id: \"moonwing-test\", name: \"Moonwing Test\", {extra_fields} rows: [{rows_ron}])"
    );
    let entities = std::fs::read_to_string(c.dir.join("entities.ron")).unwrap();
    let level = Arc::new(Level::parse(&ron, &entities).expect("level parses"));
    Game::new(level, c.feel.clone(), 0, &c.scripts)
}

#[test]
fn pickup_grants_moonwing_and_removes_entity() {
    let c = content();
    let mut g = make_game(
        &c,
        r#"entities: [(kind: "moonwing_cloak", x: Some(4), y: Some(4))],"#,
        &[
            "................",
            "................",
            "................",
            "................",
            "..P............G",
            "################",
        ],
    );
    assert_eq!(g.state.player.powerup, Powerup::None);
    assert_eq!(g.state.entities.len(), 1);

    for _ in 0..45 {
        g.step(Buttons::RIGHT, &c.scripts);
        assert!(g.state.script_errors.is_empty());
        if g.state.player.powerup == Powerup::Moonwing {
            break;
        }
    }
    assert_eq!(g.state.player.powerup, Powerup::Moonwing);
    assert!(
        g.state.entities.is_empty(),
        "moonwing_cloak pickup should be removed once collected"
    );
}

#[test]
fn jump_hold_slow_falls_gently_only_while_falling() {
    let c = content();
    let arena = [
        "................................",
        "..P.............................",
        "#####...........................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "###############################G",
    ];
    let mut normal = make_game(&c, "", &arena);
    let mut cloaked = make_game(&c, "", &arena);
    cloaked.state.player.powerup = Powerup::Moonwing;

    // Walk off the ledge, then hold Jump while falling.
    for _ in 0..80 {
        normal.step(Buttons::RIGHT, &c.scripts);
        cloaked.step(Buttons::RIGHT, &c.scripts);
        if !cloaked.state.player.on_ground && cloaked.state.player.vy > 0 {
            break;
        }
    }
    assert!(!cloaked.state.player.on_ground);

    let mut saw_slow_fall = false;
    let mut max_cloaked_vy = 0;
    for _ in 0..60 {
        normal.step(Buttons::JUMP, &c.scripts);
        cloaked.step(Buttons::JUMP, &c.scripts);
        if cloaked.state.player.slow_falling {
            saw_slow_fall = true;
            max_cloaked_vy = max_cloaked_vy.max(cloaked.state.player.vy);
        }
        assert!(
            !cloaked.state.player.gliding,
            "Jump alone should slow-fall, not enter horizontal glide"
        );
    }
    assert!(
        saw_slow_fall,
        "holding Jump while falling should engage slow_falling"
    );
    assert!(
        max_cloaked_vy <= c.feel.slow_fall_max,
        "slow-fall should cap downward speed at slow_fall_max ({}), got {max_cloaked_vy}",
        c.feel.slow_fall_max
    );
    assert!(
        cloaked.state.player.y < normal.state.player.y,
        "slow-falling player should stay substantially higher than normal Jump-held fall"
    );
}

#[test]
fn progressive_glide_accelerates_flattens_descent_coasts_and_releases_cleanly() {
    let c = content();
    let mut rows = vec![".".repeat(120); 20];
    rows[2].replace_range(2..3, "P");
    rows[3].replace_range(0..6, "######");
    rows[19] = "#".repeat(119) + "G";
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut g = make_game(&c, "", &refs);
    g.state.player.powerup = Powerup::Moonwing;

    // Walk off the high cliff without Run, past coyote time, then engage Jump + Run + Right in midair.
    for _ in 0..80 {
        g.step(Buttons::RIGHT, &c.scripts);
        if !g.state.player.on_ground && g.state.player.coyote == 0 && g.state.player.vy > 0 {
            break;
        }
    }
    assert!(!g.state.player.on_ground);
    assert!(!g.state.player.gliding);

    let glide_btn = Buttons::JUMP.with(Buttons::RUN).with(Buttons::RIGHT);
    let mut early_vy = 0;
    let mut peak_vx = 0;
    let mut late_vy = 0;
    let mut early_dvx = 0;
    let mut mid_dvx = 0;

    for f in 0..90 {
        let prev_vx = g.state.player.vx;
        g.step(glide_btn, &c.scripts);
        assert!(
            g.state.player.gliding,
            "should stay in horizontal glide on frame {f}"
        );
        assert!(
            g.state.player.is_compact(),
            "horizontal glide should use compact hitbox"
        );
        assert!(!g.state.player.glide_braking);
        let dvx = g.state.player.vx - prev_vx;
        if f == 2 {
            early_dvx = dvx;
            early_vy = g.state.player.vy;
        }
        if f == 28 {
            mid_dvx = dvx;
        }
        if f == 80 {
            late_vy = g.state.player.vy;
        }
        peak_vx = peak_vx.max(g.state.player.vx);
    }

    assert!(
        peak_vx > c.feel.sprint_max && peak_vx <= c.feel.glide_max,
        "progressive glide should build above sprint_max ({}) up to glide_max ({}), got {peak_vx}",
        c.feel.sprint_max,
        c.feel.glide_max
    );
    assert!(
        mid_dvx >= early_dvx,
        "progressive glide should accelerate successively faster as speed rises (early {early_dvx}, mid {mid_dvx})"
    );
    assert!(
        late_vy < early_vy && late_vy <= c.feel.glide_fall_fast + 8,
        "lift should flatten descent at top speed (early_vy={early_vy}, late_vy={late_vy})"
    );

    // Neutral D-pad while holding Jump + Run coasts smoothly in glide with gentle drag.
    let vx_before_coast = g.state.player.vx;
    let glide_coast = Buttons::JUMP.with(Buttons::RUN);
    for _ in 0..10 {
        g.step(glide_coast, &c.scripts);
        assert!(
            g.state.player.gliding,
            "holding Jump + Run with neutral pad should keep gliding"
        );
    }
    assert!(
        g.state.player.vx < vx_before_coast && g.state.player.vx > vx_before_coast - 100,
        "neutral coast should decelerate gently"
    );

    // Releasing Jump + Run exits glide cleanly while preserving horizontal momentum.
    let vx_before_release = g.state.player.vx;
    g.step(Buttons::NONE, &c.scripts);
    assert!(
        !g.state.player.gliding,
        "releasing Jump + Run should exit glide"
    );
    assert_eq!(
        g.state.player.vx, vx_before_release,
        "exiting glide should preserve horizontal momentum"
    );
}

#[test]
fn reversing_direction_brakes_smoothly_and_turns_around() {
    let c = content();
    let mut rows = vec![".".repeat(120); 22];
    rows[2].replace_range(30..31, "P");
    rows[3].replace_range(28..34, "######");
    rows[21] = "#".repeat(119) + "G";
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut g = make_game(&c, "", &refs);
    g.state.player.powerup = Powerup::Moonwing;

    // Walk off cliff and build strong rightward glide speed.
    for _ in 0..28 {
        g.step(Buttons::RIGHT, &c.scripts);
    }
    let glide_r = Buttons::JUMP.with(Buttons::RUN).with(Buttons::RIGHT);
    for _ in 0..55 {
        g.step(glide_r, &c.scripts);
    }
    assert!(g.state.player.gliding && g.state.player.vx > 700);

    // Reverse input: hold Jump + Run + Left.
    let glide_l = Buttons::JUMP.with(Buttons::RUN).with(Buttons::LEFT);
    let mut brake_frames = 0;
    let mut turned_around = false;
    for _ in 0..90 {
        g.step(glide_l, &c.scripts);
        assert!(g.state.player.gliding);
        if g.state.player.glide_braking {
            brake_frames += 1;
            assert!(
                g.state.player.vx >= 0,
                "while braking from rightward glide, vx should stay >= 0"
            );
        } else if g.state.player.vx < -400 {
            turned_around = true;
            assert_eq!(g.state.player.facing, -1);
            break;
        }
    }
    assert!(
        brake_frames >= 20,
        "braking from high speed should take noticeable smooth frames (got {brake_frames})"
    );
    assert!(
        turned_around,
        "continuing to hold opposite direction should smoothly turn around into leftward glide"
    );
}

#[test]
fn wall_hit_exits_glide_and_landing_preserves_momentum() {
    let c = content();
    // Test 1: wall hit exits glide.
    let mut g = make_game(
        &c,
        "",
        &[
            "...................#",
            "..P................#",
            "#####..............#",
            "...................#",
            "...................#",
            "...................#",
            "...................#",
            "...................#",
            "...................#",
            "##################G#",
        ],
    );
    g.state.player.powerup = Powerup::Moonwing;
    for _ in 0..26 {
        g.step(Buttons::RIGHT, &c.scripts);
    }
    let glide_r = Buttons::JUMP.with(Buttons::RUN).with(Buttons::RIGHT);
    let mut entered_glide = false;
    let mut exited_at_wall = false;
    for _ in 0..100 {
        let was_gliding = g.state.player.gliding;
        g.step(glide_r, &c.scripts);
        if g.state.player.gliding {
            entered_glide = true;
        } else if was_gliding && !g.state.player.on_ground {
            exited_at_wall = true;
            break;
        }
    }
    assert!(entered_glide);
    assert!(
        exited_at_wall,
        "hitting a wall should exit horizontal glide"
    );

    // Test 2: landing preserves horizontal glide speed.
    let mut rows = vec![".".repeat(80); 10];
    rows[2].replace_range(2..3, "P");
    rows[3].replace_range(0..6, "######");
    rows[9] = "#".repeat(79) + "G";
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut g2 = make_game(&c, "", &refs);
    g2.state.player.powerup = Powerup::Moonwing;
    for _ in 0..80 {
        g2.step(Buttons::RIGHT, &c.scripts);
        if !g2.state.player.on_ground && g2.state.player.coyote == 0 && g2.state.player.vy > 0 {
            break;
        }
    }
    let mut landed_vx = 0;
    for _ in 0..220 {
        let was_gliding = g2.state.player.gliding;
        g2.step(glide_r, &c.scripts);
        if was_gliding && g2.state.player.on_ground {
            assert!(!g2.state.player.gliding);
            landed_vx = g2.state.player.vx;
            break;
        }
    }
    assert!(
        landed_vx >= c.feel.run_max,
        "landing out of a glide should preserve horizontal momentum (landed_vx={landed_vx})"
    );
}

#[test]
fn carrying_item_disables_horizontal_glide() {
    let c = content();
    let mut g = make_game(
        &c,
        r#"legend: { 's': "stone" },"#,
        &[
            "................................",
            "................................",
            "..P.s...........................",
            "########........................",
            "................................",
            "................................",
            "................................",
            "................................",
            "###############################G",
        ],
    );
    g.state.player.powerup = Powerup::Moonwing;
    let rx = Buttons::RUN.with(Buttons::RIGHT);
    for _ in 0..90 {
        g.step(rx, &c.scripts);
        if !g.state.player.on_ground
            && g.state.player.coyote == 0
            && g.state.player.carrying.is_some()
        {
            break;
        }
    }
    assert!(
        g.state.player.carrying.is_some(),
        "player should be carrying the stone off the ledge"
    );
    assert!(!g.state.player.on_ground);
    // Even when holding the full glide chord (Jump + Run + Right) while falling, carrying takes priority.
    let glide_r = Buttons::JUMP.with(Buttons::RUN).with(Buttons::RIGHT);
    for _ in 0..15 {
        g.step(glide_r, &c.scripts);
        assert!(g.state.player.carrying.is_some());
        assert!(
            !g.state.player.gliding,
            "carrying an item should take priority and disable horizontal gliding"
        );
    }
}

#[test]
fn enemy_hit_strips_moonwing_with_invulnerability_while_pit_still_kills() {
    let c = content();
    let mut g = make_game(
        &c,
        r#"legend: { 'w': "walker" },"#,
        &[
            "................",
            "................",
            "................",
            "................",
            "..P....w.......G",
            "################",
        ],
    );
    g.state.player.powerup = Powerup::Moonwing;

    // Walk into the walker: should lose Moonwing + gain invulnerability, NOT die.
    let mut stripped = false;
    for _ in 0..80 {
        g.step(Buttons::RIGHT, &c.scripts);
        assert_eq!(g.state.status, Status::Playing);
        if g.state.player.powerup == Powerup::None {
            stripped = true;
            assert!(
                g.state.player.invuln >= c.feel.hurt_invuln_frames - 1,
                "losing Moonwing should grant invulnerability frames"
            );
            assert!(
                g.state.player.vy < 0,
                "losing Moonwing should give a defensive hop"
            );
            break;
        }
    }
    assert!(
        stripped,
        "enemy hit should strip Moonwing instead of killing"
    );

    // While invulnerable, touching the enemy again does not kill the player.
    for _ in 0..20 {
        g.step(Buttons::RIGHT, &c.scripts);
        assert_eq!(g.state.status, Status::Playing);
    }

    // Pitfall still kills immediately even when wearing Moonwing Cloak.
    let mut pit = make_game(
        &c,
        "",
        &[
            "............",
            "..P........G",
            "####........",
            "............",
        ],
    );
    pit.state.player.powerup = Powerup::Moonwing;
    for _ in 0..90 {
        pit.step(Buttons::RIGHT, &c.scripts);
        if pit.state.status == Status::Dead {
            break;
        }
    }
    assert_eq!(
        pit.state.status,
        Status::Dead,
        "falling into a pit must still kill the player even with Moonwing Cloak"
    );
}

#[test]
fn save_restore_determinism_mid_glide_and_brake() {
    let c = content();
    let mut rows = vec![".".repeat(100); 20];
    rows[2].replace_range(20..21, "P");
    rows[3].replace_range(18..24, "######");
    rows[19] = "#".repeat(99) + "G";
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();

    let mut a = make_game(&c, "", &refs);
    a.state.player.powerup = Powerup::Moonwing;

    let glide_r = Buttons::JUMP.with(Buttons::RUN).with(Buttons::RIGHT);
    let glide_l = Buttons::JUMP.with(Buttons::RUN).with(Buttons::LEFT);
    for _ in 0..25 {
        a.step(Buttons::RIGHT, &c.scripts);
    }
    for _ in 0..35 {
        a.step(glide_r, &c.scripts);
    }
    for _ in 0..8 {
        a.step(glide_l, &c.scripts);
    }
    assert!(a.state.player.gliding && a.state.player.glide_braking);

    let saved = serde_json::to_string(&a.state).expect("state serializes");
    let restored_state = serde_json::from_str(&saved).expect("state deserializes");
    let mut b = Game::with_state(a.level.clone(), a.feel.clone(), restored_state);

    for i in 0..60 {
        let btn = if i < 35 { glide_l } else { Buttons::JUMP };
        a.step(btn, &c.scripts);
        b.step(btn, &c.scripts);
    }
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn run_only_without_jump_does_not_glide_or_slow_fall() {
    let c = content();
    let mut rows = vec![".".repeat(80); 20];
    rows[2].replace_range(2..3, "P");
    rows[3].replace_range(0..6, "######");
    rows[19] = "#".repeat(79) + "G";
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();

    let mut normal = make_game(&c, "", &refs);
    let mut cloaked = make_game(&c, "", &refs);
    cloaked.state.player.powerup = Powerup::Moonwing;

    // Step off the high ledge together.
    for _ in 0..80 {
        normal.step(Buttons::RIGHT, &c.scripts);
        cloaked.step(Buttons::RIGHT, &c.scripts);
        if !cloaked.state.player.on_ground && cloaked.state.player.vy > 0 {
            break;
        }
    }
    assert!(!cloaked.state.player.on_ground);

    // Holding only Run + Right (without Jump) must neither glide nor slow-fall.
    let run_r = Buttons::RUN.with(Buttons::RIGHT);
    for f in 0..25 {
        normal.step(run_r, &c.scripts);
        cloaked.step(run_r, &c.scripts);
        assert!(
            !cloaked.state.player.gliding,
            "Run+Right without Jump must not enter horizontal glide (frame {f})"
        );
        assert!(
            !cloaked.state.player.slow_falling,
            "Run+Right without Jump must not engage slow-fall (frame {f})"
        );
        assert_eq!(
            cloaked.state.player.vy, normal.state.player.vy,
            "Run+Right without Jump must fall under normal gravity (frame {f})"
        );
        assert_eq!(
            cloaked.state.player.y, normal.state.player.y,
            "Run+Right without Jump must match normal fall height (frame {f})"
        );
    }
}

#[test]
fn releasing_jump_mid_glide_exits_glide_and_falls_under_normal_gravity() {
    let c = content();
    let mut rows = vec![".".repeat(120); 24];
    rows[2].replace_range(2..3, "P");
    rows[3].replace_range(0..6, "######");
    rows[23] = "#".repeat(119) + "G";
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();

    let mut g = make_game(&c, "", &refs);
    g.state.player.powerup = Powerup::Moonwing;

    for _ in 0..80 {
        g.step(Buttons::RIGHT, &c.scripts);
        if !g.state.player.on_ground && g.state.player.coyote == 0 && g.state.player.vy > 0 {
            break;
        }
    }
    let glide_r = Buttons::JUMP.with(Buttons::RUN).with(Buttons::RIGHT);
    for _ in 0..40 {
        g.step(glide_r, &c.scripts);
    }
    assert!(g.state.player.gliding && g.state.player.vx > 500);

    // Release Jump while keeping Run + Right held: must immediately exit glide and fall normally.
    let run_r = Buttons::RUN.with(Buttons::RIGHT);
    let mut prev_vy = g.state.player.vy;
    for f in 0..10 {
        g.step(run_r, &c.scripts);
        assert!(
            !g.state.player.gliding,
            "releasing Jump must immediately exit horizontal glide (frame {f})"
        );
        assert!(!g.state.player.glide_braking);
        assert!(
            !g.state.player.slow_falling,
            "releasing Jump must not fall back into slow-fall (frame {f})"
        );
        assert!(
            !g.state.player.is_compact(),
            "releasing Jump in open air should un-compact hitbox (frame {f})"
        );
        let expected_vy = (prev_vy + c.feel.gravity).min(c.feel.max_fall);
        assert_eq!(
            g.state.player.vy, expected_vy,
            "should accelerate downward under normal gravity after releasing Jump (frame {f})"
        );
        prev_vy = g.state.player.vy;
    }
    assert!(
        g.state.player.vy > c.feel.glide_fall_slow && g.state.player.vy > c.feel.slow_fall_max,
        "downward speed should exceed glide and slow-fall caps under normal gravity (got {})",
        g.state.player.vy
    );

    // Pressing Jump + Run + Right again while still falling cleanly re-enters horizontal glide.
    g.step(glide_r, &c.scripts);
    assert!(
        g.state.player.gliding && !g.state.player.slow_falling,
        "re-pressing Jump + Run + Right while falling should re-enter horizontal glide"
    );
}

#[test]
fn releasing_run_while_holding_jump_exits_glide_into_slow_fall() {
    let c = content();
    let mut rows = vec![".".repeat(120); 24];
    rows[2].replace_range(2..3, "P");
    rows[3].replace_range(0..6, "######");
    rows[23] = "#".repeat(119) + "G";
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();

    let mut g = make_game(&c, "", &refs);
    g.state.player.powerup = Powerup::Moonwing;

    for _ in 0..80 {
        g.step(Buttons::RIGHT, &c.scripts);
        if !g.state.player.on_ground && g.state.player.coyote == 0 && g.state.player.vy > 0 {
            break;
        }
    }
    let glide_r = Buttons::JUMP.with(Buttons::RUN).with(Buttons::RIGHT);
    for _ in 0..40 {
        g.step(glide_r, &c.scripts);
    }
    assert!(g.state.player.gliding && !g.state.player.slow_falling);

    // Release Run while keeping Jump held: must exit glide straight into upright slow-fall.
    let jump_r = Buttons::JUMP.with(Buttons::RIGHT);
    for f in 0..25 {
        g.step(jump_r, &c.scripts);
        assert!(
            !g.state.player.gliding,
            "releasing Run while holding Jump must exit horizontal glide (frame {f})"
        );
        assert!(!g.state.player.glide_braking);
        assert!(
            !g.state.player.is_compact(),
            "upright slow-fall should use full standing hitbox (frame {f})"
        );
        assert!(
            g.state.player.slow_falling,
            "keeping Jump held after releasing Run must engage slow_falling (frame {f})"
        );
        assert!(
            g.state.player.vy <= c.feel.slow_fall_max,
            "slow-fall descent should stay capped at slow_fall_max ({}), got {}",
            c.feel.slow_fall_max,
            g.state.player.vy
        );
    }

    // Pressing Run again while holding Jump + Right re-enters horizontal glide.
    g.step(glide_r, &c.scripts);
    assert!(
        g.state.player.gliding && !g.state.player.slow_falling,
        "re-pressing Run while holding Jump + Right should re-enter horizontal glide"
    );
}

#[test]
fn exiting_glide_under_low_ceiling_does_not_clip_into_ceiling() {
    let c = content();
    let mut g = make_game(
        &c,
        "",
        &[
            "........................................",
            "........................................",
            ".....####################...............",
            ".P......................................",
            "####....................................",
            "........................................",
            "........................................",
            "........................................",
            "........................................",
            "#######################################G",
        ],
    );
    g.state.player.powerup = Powerup::Moonwing;

    let assert_no_solid_overlap = |game: &Game, ctx: &str| {
        let p = &game.state.player;
        let w = game.feel.player_w * SUB;
        let h = game.player_h_sub();
        let cols = p.x.div_euclid(TILE)..=(p.x + w - 1).div_euclid(TILE);
        let rows = p.y.div_euclid(TILE)..=(p.y + h - 1).div_euclid(TILE);
        for r in rows {
            for col in cols.clone() {
                assert_ne!(
                    game.level.tile(col, r),
                    Tile::Solid,
                    "{ctx}: player hitbox ({}, {}, {}x{}) overlapped solid tile ({col}, {r})",
                    p.x,
                    p.y,
                    w,
                    h
                );
            }
        }
    };

    // Walk off the ledge, past coyote time, then glide right directly underneath the row-2 overhang ceiling.
    for _ in 0..80 {
        g.step(Buttons::RIGHT, &c.scripts);
        if !g.state.player.on_ground && g.state.player.coyote == 0 && g.state.player.vy > 0 {
            break;
        }
    }
    let dh = (c.feel.player_h - c.feel.player_crouch_h) * SUB;
    let pw = c.feel.player_w * SUB;
    let ceiling_bottom = 3 * TILE;
    let glide_r = Buttons::JUMP.with(Buttons::RUN).with(Buttons::RIGHT);
    let mut under_low_ceiling = false;
    for _ in 0..40 {
        g.step(glide_r, &c.scripts);
        assert_no_solid_overlap(&g, "while gliding under ceiling");
        let p = &g.state.player;
        let cols = p.x.div_euclid(TILE)..=(p.x + pw - 1).div_euclid(TILE);
        let ceiling_overhead = cols
            .into_iter()
            .any(|col| g.level.tile(col, 2) == Tile::Solid);
        if p.gliding && ceiling_overhead && p.y >= ceiling_bottom && p.y - dh < ceiling_bottom {
            under_low_ceiling = true;
            break;
        }
    }
    assert!(
        under_low_ceiling,
        "test setup should position gliding player directly beneath the low ceiling with < dh headroom"
    );

    // Release Jump while keeping Run + Right held: must exit glide cleanly without clipping into ceiling.
    let run_r = Buttons::RUN.with(Buttons::RIGHT);
    g.step(run_r, &c.scripts);
    assert!(
        !g.state.player.gliding,
        "releasing Jump under low ceiling must still exit horizontal glide"
    );
    assert!(
        g.state.player.crouching && g.state.player.is_compact(),
        "exiting glide with insufficient headroom must stay compact instead of clipping into ceiling"
    );
    assert!(
        g.state.player.y >= ceiling_bottom,
        "player top ({}) must stay at or below ceiling bottom ({ceiling_bottom})",
        g.state.player.y
    );
    assert_no_solid_overlap(&g, "immediately after exiting glide under low ceiling");

    // Continue falling to open ground and verify clean landing + automatic stand-up.
    let mut landed = false;
    for _ in 0..90 {
        g.step(run_r, &c.scripts);
        assert_no_solid_overlap(&g, "falling and landing after low-ceiling glide exit");
        if g.state.player.on_ground {
            landed = true;
            assert!(
                !g.state.player.crouching && !g.state.player.is_compact(),
                "landing on open ground after midair low-ceiling exit should stand back up"
            );
            break;
        }
    }
    assert!(landed, "player should land cleanly on the floor below");
}

#[test]
fn running_jump_arcs_upright_to_apex_then_glides() {
    let c = content();
    let mut rows = vec![".".repeat(100); 14];
    rows[12].replace_range(2..3, "P");
    rows[13] = "#".repeat(99) + "G";
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();

    let mut g = make_game(&c, "", &refs);
    g.state.player.powerup = Powerup::Moonwing;

    // Build running speed on the ground.
    let run_r = Buttons::RUN.with(Buttons::RIGHT);
    for _ in 0..25 {
        g.step(run_r, &c.scripts);
    }
    assert!(g.state.player.on_ground && g.state.player.vx > 0);

    // Hold Jump + Run + Right continuously from takeoff.
    let glide_r = Buttons::JUMP.with(Buttons::RUN).with(Buttons::RIGHT);
    let mut saw_rising_upright = false;
    let mut saw_glide_past_apex = false;
    for _ in 0..80 {
        g.step(glide_r, &c.scripts);
        let p = &g.state.player;
        if !p.on_ground && p.vy < 0 {
            assert!(
                !p.gliding,
                "continuous running jump must stay upright while rising (vy={})",
                p.vy
            );
            saw_rising_upright = true;
        } else if !p.on_ground && p.gliding {
            assert!(p.vy >= 0, "glide should only engage once past apex");
            saw_glide_past_apex = true;
            break;
        }
    }
    assert!(saw_rising_upright, "should observe upright rising phase");
    assert!(
        saw_glide_past_apex,
        "holding Jump+Run+Right continuously should engage horizontal glide past apex"
    );
}
