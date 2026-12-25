//! Same inputs, same result: twice in a row, and across a save state written to JSON and back.

use std::path::Path;
use std::sync::Arc;
use superluna_core::{Game, Level, State};
use superluna_headless::{Content, parse_inputs};

fn content() -> Content {
    Content::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")).unwrap()
}

fn synthetic_level() -> Arc<Level> {
    let entities = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/entities.ron"),
    )
    .unwrap();
    let rows = [
        "................................................",
        "................................................",
        "................................................",
        "................................................",
        "................................................",
        "..............ooo..............O................",
        "............=======..........=====..............",
        "................................................",
        "..P........o...........w...............w.....G..",
        "################################################",
        "################################################",
    ];
    let ron = format!(
        "(id: \"det-test\", name: \"Determinism Test\", legend: {{ 'w': \"walker\" }}, rows: [{}])",
        rows.iter()
            .map(|r| format!("{r:?}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    Arc::new(Level::parse(&ron, &entities).unwrap())
}

#[test]
fn replay_runs_identically_and_survives_save_states() {
    let content = content();
    let level = synthetic_level();
    let inputs =
        parse_inputs("20*RX 30*RJX 25*RX 35*RJX 40*RX 25*RJX 45*RX 20*LX 30*RX 35*RJX 50*RX")
            .unwrap();
    let seed = 42;

    let straight = |c: &Content| {
        let mut g = Game::new(level.clone(), c.feel.clone(), seed, &c.scripts);
        for b in &inputs {
            g.step(*b, &c.scripts);
        }
        g.hash()
    };
    let a = straight(&content);
    assert_eq!(a, straight(&content), "two runs differ");

    for split in [1, 73, inputs.len() / 2, inputs.len() - 1] {
        let mut g = Game::new(level.clone(), content.feel.clone(), seed, &content.scripts);
        for b in &inputs[..split] {
            g.step(*b, &content.scripts);
        }
        let saved = serde_json::to_string(&g.state).unwrap();
        let state: State = serde_json::from_str(&saved).unwrap();
        let mut g = Game::with_state(level.clone(), content.feel.clone(), state);
        for b in &inputs[split..] {
            g.step(*b, &content.scripts);
        }
        assert_eq!(
            g.hash(),
            a,
            "resuming from a save at frame {split} changed the outcome"
        );
    }
}
