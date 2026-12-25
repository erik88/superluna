//! Embedded fallback content, disk content loading, and sprite/tileset textures.

use crate::CliOptions;
use crate::DEFAULT_WORLD_ID;
use crate::beat_art::BeatArt;
use crate::font::PixelFont;
use crate::moonwing_art::MoonwingArt;
use crate::starlight_bow_art::StarlightBowArt;
use macroquad::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use superluna_core::{Feel, Level, WorldMap, WorldTheme, validate_worlds};
use superluna_script_rhai::RhaiBackend;

/// Content compiled into the binary as a fallback when `content/` is unavailable on disk.
pub(crate) mod embedded {
    pub const FEEL: &str = include_str!("../../../content/feel.ron");
    pub const ENTITIES: &str = include_str!("../../../content/entities.ron");
    pub const LEVELS: [&str; 6] = [
        include_str!("../../../content/levels/meadow-1.ron"),
        include_str!("../../../content/levels/meadow-2.ron"),
        include_str!("../../../content/levels/meadow-secret.ron"),
        include_str!("../../../content/levels/moonlit-1.ron"),
        include_str!("../../../content/levels/moonlit-2.ron"),
        include_str!("../../../content/levels/starlight-range.ron"),
    ];
    pub const WORLDS: [&str; 2] = [
        include_str!("../../../content/worlds/sunlit-meadow.ron"),
        include_str!("../../../content/worlds/moonlit-ridge.ron"),
    ];
    pub const SCRIPTS: [(&str, &str); 11] = [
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
    pub const MUSIC: [(&str, &[u8]); 6] = [
        (
            "01-sunny-meadow.mp3",
            include_bytes!("../../../content/music/01-sunny-meadow.mp3"),
        ),
        (
            "02-whimsical-hillside.mp3",
            include_bytes!("../../../content/music/02-whimsical-hillside.mp3"),
        ),
        (
            "03-athletic-groove.mp3",
            include_bytes!("../../../content/music/03-athletic-groove.mp3"),
        ),
        (
            "04-meadow-trail.ogg",
            include_bytes!("../../../content/music/04-meadow-trail.ogg"),
        ),
        (
            "05-sky-skip.ogg",
            include_bytes!("../../../content/music/05-sky-skip.ogg"),
        ),
        (
            "06-kite-parade.ogg",
            include_bytes!("../../../content/music/06-kite-parade.ogg"),
        ),
    ];
    pub const TILES_MEADOW: &[u8] = include_bytes!("../../../content/tilesets/meadow.png");
    pub const TILES_SEMISOLIDS: &[u8] = include_bytes!("../../../content/tilesets/semisolids.png");
    pub const TILES_SLOPES: &[u8] = include_bytes!("../../../content/tilesets/slopes.png");
    pub const TILES_MOONLIT: &[u8] = include_bytes!("../../../content/tilesets/moonlit.png");
    pub const TILES_MOONLIT_SEMISOLIDS: &[u8] =
        include_bytes!("../../../content/tilesets/moonlit_semisolids.png");
    pub const TILES_MOONLIT_SLOPES: &[u8] =
        include_bytes!("../../../content/tilesets/moonlit_slopes.png");
    pub const TILES_OVERWORLD: &[u8] = include_bytes!("../../../content/tilesets/overworld.png");
    pub const BG_SKY: &[u8] = include_bytes!("../../../content/tilesets/meadow_sky.png");
    pub const BG_HILLS_FAR: &[u8] =
        include_bytes!("../../../content/tilesets/meadow_hills_far.png");
    pub const BG_HILLS_NEAR: &[u8] =
        include_bytes!("../../../content/tilesets/meadow_hills_near.png");
    pub const BG_MOONLIT_SKY: &[u8] = include_bytes!("../../../content/tilesets/moonlit_sky.png");
    pub const BG_MOONLIT_HILLS_FAR: &[u8] =
        include_bytes!("../../../content/tilesets/moonlit_hills_far.png");
    pub const BG_MOONLIT_HILLS_NEAR: &[u8] =
        include_bytes!("../../../content/tilesets/moonlit_hills_near.png");
    pub const SPRITE_FOX: &[u8] = include_bytes!("../../../content/sprites/fox.png");
    pub const SPRITE_FOX_MAP: &[u8] = include_bytes!("../../../content/sprites/fox_map.png");
    pub const SPRITE_WALKER: &[u8] = include_bytes!("../../../content/sprites/walker.png");
    pub const SPRITE_HOPPER: &[u8] = include_bytes!("../../../content/sprites/hopper.png");
    pub const SPRITE_ROLLER: &[u8] = include_bytes!("../../../content/sprites/roller.png");
    pub const SPRITE_STONE: &[u8] = include_bytes!("../../../content/sprites/stone.png");
    pub const SPRITE_BIRD: &[u8] = include_bytes!("../../../content/sprites/bird.png");
    pub const SPRITE_COINS: &[u8] = include_bytes!("../../../content/sprites/coins.png");
}

pub(crate) struct ThemeArt {
    pub(crate) tiles: Texture2D,
    pub(crate) semisolids: Texture2D,
    pub(crate) slopes: Texture2D,
    pub(crate) sky: Texture2D,
    pub(crate) hills_far: Texture2D,
    pub(crate) hills_near: Texture2D,
}

pub(crate) struct Art {
    meadow: ThemeArt,
    twilight: ThemeArt,
    pub(crate) overworld: Texture2D,
    pub(crate) fox: Texture2D,
    pub(crate) fox_map: Texture2D,
    pub(crate) walker: Texture2D,
    pub(crate) hopper: Texture2D,
    pub(crate) roller: Texture2D,
    pub(crate) stone: Texture2D,
    pub(crate) bird: Texture2D,
    pub(crate) coins: Texture2D,
    pub(crate) beat: BeatArt,
    pub(crate) moonwing: MoonwingArt,
    pub(crate) starlight_bow: StarlightBowArt,
    pub(crate) font: PixelFont,
}

fn texture_from_png(bytes: &[u8]) -> Texture2D {
    let tex = Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png));
    tex.set_filter(FilterMode::Nearest);
    tex
}

fn load_texture_asset(rel_path: &str, fallback: &[u8]) -> Texture2D {
    let path = std::path::Path::new("content").join(rel_path);
    match std::fs::read(&path) {
        Ok(bytes) => texture_from_png(&bytes),
        Err(_) => texture_from_png(fallback),
    }
}

impl Art {
    pub(crate) fn load() -> Self {
        Self {
            meadow: ThemeArt {
                tiles: load_texture_asset("tilesets/meadow.png", embedded::TILES_MEADOW),
                semisolids: load_texture_asset(
                    "tilesets/semisolids.png",
                    embedded::TILES_SEMISOLIDS,
                ),
                slopes: load_texture_asset("tilesets/slopes.png", embedded::TILES_SLOPES),
                sky: load_texture_asset("tilesets/meadow_sky.png", embedded::BG_SKY),
                hills_far: load_texture_asset(
                    "tilesets/meadow_hills_far.png",
                    embedded::BG_HILLS_FAR,
                ),
                hills_near: load_texture_asset(
                    "tilesets/meadow_hills_near.png",
                    embedded::BG_HILLS_NEAR,
                ),
            },
            twilight: ThemeArt {
                tiles: load_texture_asset("tilesets/moonlit.png", embedded::TILES_MOONLIT),
                semisolids: load_texture_asset(
                    "tilesets/moonlit_semisolids.png",
                    embedded::TILES_MOONLIT_SEMISOLIDS,
                ),
                slopes: load_texture_asset(
                    "tilesets/moonlit_slopes.png",
                    embedded::TILES_MOONLIT_SLOPES,
                ),
                sky: load_texture_asset("tilesets/moonlit_sky.png", embedded::BG_MOONLIT_SKY),
                hills_far: load_texture_asset(
                    "tilesets/moonlit_hills_far.png",
                    embedded::BG_MOONLIT_HILLS_FAR,
                ),
                hills_near: load_texture_asset(
                    "tilesets/moonlit_hills_near.png",
                    embedded::BG_MOONLIT_HILLS_NEAR,
                ),
            },
            overworld: load_texture_asset("tilesets/overworld.png", embedded::TILES_OVERWORLD),
            fox: load_texture_asset("sprites/fox.png", embedded::SPRITE_FOX),
            fox_map: load_texture_asset("sprites/fox_map.png", embedded::SPRITE_FOX_MAP),
            walker: load_texture_asset("sprites/walker.png", embedded::SPRITE_WALKER),
            hopper: load_texture_asset("sprites/hopper.png", embedded::SPRITE_HOPPER),
            roller: load_texture_asset("sprites/roller.png", embedded::SPRITE_ROLLER),
            stone: load_texture_asset("sprites/stone.png", embedded::SPRITE_STONE),
            bird: load_texture_asset("sprites/bird.png", embedded::SPRITE_BIRD),
            coins: load_texture_asset("sprites/coins.png", embedded::SPRITE_COINS),
            beat: BeatArt::build(),
            moonwing: MoonwingArt::build(),
            starlight_bow: StarlightBowArt::build(),
            font: PixelFont::new(),
        }
    }

    pub(crate) fn theme(&self, theme: WorldTheme) -> &ThemeArt {
        match theme {
            WorldTheme::Meadow => &self.meadow,
            WorldTheme::Twilight => &self.twilight,
        }
    }
}

pub(crate) struct Loaded {
    pub(crate) feel: Arc<Feel>,
    pub(crate) levels: BTreeMap<String, Arc<Level>>,
    pub(crate) worlds: BTreeMap<String, Arc<WorldMap>>,
    pub(crate) scripts: RhaiBackend,
}

impl Loaded {
    pub(crate) fn level(&self, id: &str) -> Option<Arc<Level>> {
        self.levels.get(id).cloned()
    }

    pub(crate) fn world(&self, id: &str) -> Option<Arc<WorldMap>> {
        self.worlds.get(id).cloned()
    }

    pub(crate) fn default_world_id(&self) -> String {
        if self.worlds.contains_key(DEFAULT_WORLD_ID) {
            DEFAULT_WORLD_ID.to_string()
        } else {
            self.worlds
                .keys()
                .next()
                .cloned()
                .unwrap_or_else(|| DEFAULT_WORLD_ID.to_string())
        }
    }
}

pub(crate) fn build(
    feel: &str,
    entities: &str,
    levels: &[String],
    worlds: &[String],
    scripts: &[(String, String)],
) -> Result<Loaded, String> {
    let mut backend = RhaiBackend::new();
    for (id, src) in scripts {
        backend.load(id, src)?;
    }
    let mut level_map = BTreeMap::new();
    for src in levels {
        let lvl = Level::parse(src, entities).map_err(|e| e.to_string())?;
        level_map.insert(lvl.id.clone(), Arc::new(lvl));
    }
    let mut world_map = BTreeMap::new();
    for src in worlds {
        let world = WorldMap::parse(src).map_err(|e| e.to_string())?;
        world_map.insert(world.id.clone(), Arc::new(world));
    }
    if !world_map.is_empty() {
        validate_worlds(&world_map, &level_map).map_err(|errs| errs.join("; "))?;
    }
    Ok(Loaded {
        feel: Arc::new(Feel::from_ron(feel)?),
        levels: level_map,
        worlds: world_map,
        scripts: backend,
    })
}

pub(crate) fn load_embedded() -> Loaded {
    let scripts: Vec<(String, String)> = embedded::SCRIPTS
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    let levels: Vec<String> = embedded::LEVELS.iter().map(|s| (*s).to_string()).collect();
    let worlds: Vec<String> = embedded::WORLDS.iter().map(|s| (*s).to_string()).collect();
    build(
        embedded::FEEL,
        embedded::ENTITIES,
        &levels,
        &worlds,
        &scripts,
    )
    .expect("embedded content is valid")
}

/// Desktop: read the live content directory so edits show up on F2.
/// When `extra_level_file` is set (`--level-file`), also load that level (overriding any
/// level with the same `id`) and return its parsed `id`.
pub(crate) fn load_from_disk(
    extra_level_file: Option<&str>,
) -> Result<(Loaded, Option<String>), String> {
    load_from_dir(std::path::Path::new("content"), extra_level_file)
}

pub(crate) fn load_from_dir(
    dir: &std::path::Path,
    extra_level_file: Option<&str>,
) -> Result<(Loaded, Option<String>), String> {
    let read = |p: std::path::PathBuf| {
        std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    let read_dir_ext = |sub: &str, ext: &str| -> Result<Vec<std::path::PathBuf>, String> {
        let mut entries: Vec<_> = std::fs::read_dir(dir.join(sub))
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == ext))
            .collect();
        entries.sort();
        Ok(entries)
    };
    let mut scripts = Vec::new();
    for p in read_dir_ext("scripts", "rhai")? {
        scripts.push((
            p.file_stem().unwrap().to_string_lossy().to_string(),
            read(p.clone())?,
        ));
    }
    let entities_ron = read(dir.join("entities.ron"))?;
    let feel_ron = read(dir.join("feel.ron"))?;
    let mut worlds = Vec::new();
    if dir.join("worlds").is_dir() {
        for p in read_dir_ext("worlds", "ron")? {
            worlds.push(read(p)?);
        }
    }

    if let Some(extra_path) = extra_level_file {
        // Playtest mode: validate the target level strictly, but tolerate unrelated WIP/broken
        // files in `content/levels/` or world cross-reference mismatches so F5 never silently
        // drops back to the world map.
        let extra_ron = read(std::path::PathBuf::from(extra_path))?;
        let extra_level = Level::parse(&extra_ron, &entities_ron).map_err(|e| e.to_string())?;
        let extra_id = extra_level.id.clone();

        let mut backend = RhaiBackend::new();
        for (id, src) in &scripts {
            backend.load(id, src)?;
        }
        let mut level_map = BTreeMap::new();
        for p in read_dir_ext("levels", "ron")? {
            match read(p.clone()).and_then(|src| {
                Level::parse(&src, &entities_ron).map_err(|e| format!("{}: {e}", p.display()))
            }) {
                Ok(lvl) => {
                    level_map.insert(lvl.id.clone(), Arc::new(lvl));
                }
                Err(err) => {
                    eprintln!("superluna: skipping invalid level during playtest ({err})");
                }
            }
        }
        level_map.insert(extra_id.clone(), Arc::new(extra_level));

        let mut world_map = BTreeMap::new();
        for src in &worlds {
            let world = WorldMap::parse(src).map_err(|e| e.to_string())?;
            world_map.insert(world.id.clone(), Arc::new(world));
        }
        if !world_map.is_empty()
            && let Err(errs) = validate_worlds(&world_map, &level_map)
        {
            eprintln!(
                "superluna: ignoring world validation warning during playtest: {}",
                errs.join("; ")
            );
        }
        let loaded = Loaded {
            feel: Arc::new(Feel::from_ron(&feel_ron)?),
            levels: level_map,
            worlds: world_map,
            scripts: backend,
        };
        return Ok((loaded, Some(extra_id)));
    }

    let mut levels = Vec::new();
    for p in read_dir_ext("levels", "ron")? {
        levels.push(read(p)?);
    }
    let loaded = build(&feel_ron, &entities_ron, &levels, &worlds, &scripts)?;
    Ok((loaded, None))
}

pub(crate) fn load_startup_content(
    dir: &std::path::Path,
    cli: &CliOptions,
) -> (Loaded, Option<String>) {
    match load_from_dir(dir, cli.level_file.as_deref()) {
        Ok(res) => res,
        Err(err) => {
            eprintln!(
                "superluna: failed to load content from disk ({err}); falling back to embedded content"
            );
            let mut loaded = load_embedded();
            let extra_id = cli.level_file.as_deref().and_then(|extra_path| {
                match std::fs::read_to_string(extra_path)
                    .map_err(|e| e.to_string())
                    .and_then(|src| {
                        Level::parse(&src, embedded::ENTITIES).map_err(|e| e.to_string())
                    }) {
                    Ok(lvl) => {
                        let id = lvl.id.clone();
                        loaded.levels.insert(id.clone(), Arc::new(lvl));
                        Some(id)
                    }
                    Err(e) => {
                        eprintln!("superluna: failed to load --level-file '{extra_path}': {e}");
                        None
                    }
                }
            });
            (loaded, extra_id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::embedded;
    use crate::render::{HILLS_FAR_Y, HILLS_NEAR_Y};
    use superluna_core::SCREEN_H;

    fn png_height(bytes: &[u8]) -> i32 {
        assert!(bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n");
        u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]) as i32
    }

    #[test]
    fn parallax_layers_cover_screen_bottom() {
        let layers = [
            ("meadow_sky", embedded::BG_SKY, 0),
            ("meadow_hills_far", embedded::BG_HILLS_FAR, HILLS_FAR_Y),
            ("meadow_hills_near", embedded::BG_HILLS_NEAR, HILLS_NEAR_Y),
            ("moonlit_sky", embedded::BG_MOONLIT_SKY, 0),
            (
                "moonlit_hills_far",
                embedded::BG_MOONLIT_HILLS_FAR,
                HILLS_FAR_Y,
            ),
            (
                "moonlit_hills_near",
                embedded::BG_MOONLIT_HILLS_NEAR,
                HILLS_NEAR_Y,
            ),
        ];
        for (name, bytes, y_offset) in layers {
            let bottom = y_offset + png_height(bytes);
            assert!(
                bottom >= SCREEN_H,
                "{name} ends at y={bottom}, leaving a {}px gap above SCREEN_H={SCREEN_H}",
                SCREEN_H - bottom,
            );
        }
    }
}
