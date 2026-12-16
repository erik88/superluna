use std::path::Path;
use std::sync::Arc;
use superluna_core::{Buttons, Game, Level, Powerup, Status};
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

    // Walk off the high cliff without Run, then engage Run + Right in midair.
    for _ in 0..80 {
        g.step(Buttons::RIGHT, &c.scripts);
        if !g.state.player.on_ground && g.state.player.vy > 0 {
            break;
        }
    }
    assert!(!g.state.player.on_ground);
    assert!(!g.state.player.gliding);

    let glide_btn = Buttons::RUN.with(Buttons::RIGHT);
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

    // Neutral D-pad while holding Run coasts smoothly in glide with gentle drag.
    let vx_before_coast = g.state.player.vx;
    for _ in 0..10 {
        g.step(Buttons::RUN, &c.scripts);
        assert!(
            g.state.player.gliding,
            "holding Run with neutral pad should keep gliding"
        );
    }
    assert!(
        g.state.player.vx < vx_before_coast && g.state.player.vx > vx_before_coast - 100,
        "neutral coast should decelerate gently"
    );

    // Releasing Run exits glide cleanly while preserving horizontal momentum.
    let vx_before_release = g.state.player.vx;
    g.step(Buttons::NONE, &c.scripts);
    assert!(!g.state.player.gliding, "releasing Run should exit glide");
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
    let glide_r = Buttons::RUN.with(Buttons::RIGHT);
    for _ in 0..55 {
        g.step(glide_r, &c.scripts);
    }
    assert!(g.state.player.gliding && g.state.player.vx > 700);

    // Reverse input: hold Run + Left.
    let glide_l = Buttons::RUN.with(Buttons::LEFT);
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
    let glide_r = Buttons::RUN.with(Buttons::RIGHT);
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
        if !g2.state.player.on_ground && g2.state.player.vy > 0 {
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
        if !g.state.player.on_ground && g.state.player.carrying.is_some() {
            break;
        }
    }
    assert!(
        g.state.player.carrying.is_some(),
        "player should be carrying the stone off the ledge"
    );
    assert!(!g.state.player.on_ground);
    assert!(
        !g.state.player.gliding,
        "carrying an item should take priority and disable horizontal gliding"
    );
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

    let glide_r = Buttons::RUN.with(Buttons::RIGHT);
    let glide_l = Buttons::RUN.with(Buttons::LEFT);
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
