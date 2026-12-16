//! Built for `wasm32-unknown-unknown` with no imports, then run by `scripts/web-check.mjs`
//! under Node. It replays every embedded level replay and reports whether each one matches its
//! recorded checkpoints, which were produced by the desktop build.

use superluna_headless::{Content, Replay};

const FEEL: &str = include_str!("../../../content/feel.ron");
const ENTITIES: &str = include_str!("../../../content/entities.ron");
const LEVELS: [&str; 6] = [
    include_str!("../../../content/levels/meadow-1.ron"),
    include_str!("../../../content/levels/meadow-2.ron"),
    include_str!("../../../content/levels/meadow-secret.ron"),
    include_str!("../../../content/levels/moonlit-1.ron"),
    include_str!("../../../content/levels/moonlit-2.ron"),
    include_str!("../../../content/levels/starlight-range.ron"),
];
const WORLDS: [&str; 2] = [
    include_str!("../../../content/worlds/sunlit-meadow.ron"),
    include_str!("../../../content/worlds/moonlit-ridge.ron"),
];
const REPLAYS: [&str; 6] = [
    include_str!("../../../content/levels/meadow-1.replay"),
    include_str!("../../../content/levels/meadow-2.replay"),
    include_str!("../../../content/levels/meadow-secret.replay"),
    include_str!("../../../content/levels/moonlit-1.replay"),
    include_str!("../../../content/levels/moonlit-2.replay"),
    include_str!("../../../content/levels/starlight-range.replay"),
];
const SCRIPTS: [(&str, &str); 11] = [
    (
        "walker",
        include_str!("../../../content/scripts/walker.rhai"),
    ),
    (
        "hopper",
        include_str!("../../../content/scripts/hopper.rhai"),
    ),
    (
        "roller",
        include_str!("../../../content/scripts/roller.rhai"),
    ),
    ("stone", include_str!("../../../content/scripts/stone.rhai")),
    ("bird", include_str!("../../../content/scripts/bird.rhai")),
    (
        "falling_platform",
        include_str!("../../../content/scripts/falling_platform.rhai"),
    ),
    (
        "shudder_platform",
        include_str!("../../../content/scripts/shudder_platform.rhai"),
    ),
    (
        "moving_platform",
        include_str!("../../../content/scripts/moving_platform.rhai"),
    ),
    (
        "bouncer",
        include_str!("../../../content/scripts/bouncer.rhai"),
    ),
    (
        "moonwing_cloak",
        include_str!("../../../content/scripts/moonwing_cloak.rhai"),
    ),
    (
        "starlight_bow",
        include_str!("../../../content/scripts/starlight_bow.rhai"),
    ),
];

/// Number of embedded replays that pass, or -1 if the content fails to load.
#[unsafe(no_mangle)]
pub extern "C" fn passing_replays() -> i32 {
    let Ok(content) = Content::from_sources_with_worlds(FEEL, ENTITIES, &LEVELS, &WORLDS, &SCRIPTS)
    else {
        return -1;
    };
    REPLAYS
        .iter()
        .filter(|text| Replay::parse(text).is_ok_and(|r| r.check(&content).ok))
        .count() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn total_replays() -> i32 {
    REPLAYS.len() as i32
}

#[cfg(test)]
mod tests {
    #[test]
    fn natively_all_pass() {
        assert_eq!(super::passing_replays(), super::total_replays());
    }
}
