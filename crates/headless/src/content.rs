use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use superluna_core::{Feel, Level, WorldMap, validate_worlds};
use superluna_script_rhai::RhaiBackend;

/// All game content, loaded from a content directory:
/// `feel.ron`, `entities.ron`, `levels/*.ron`, `worlds/*.ron`, `scripts/*.rhai`.
pub struct Content {
    pub dir: PathBuf,
    pub feel: Arc<Feel>,
    pub levels: BTreeMap<String, Arc<Level>>,
    pub worlds: BTreeMap<String, Arc<WorldMap>>,
    pub scripts: RhaiBackend,
}

fn read(p: &Path) -> Result<String, String> {
    std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
}

fn files_with_ext(dir: &Path, ext: &str) -> Result<Vec<PathBuf>, String> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == ext))
        .collect();
    out.sort();
    Ok(out)
}

impl Content {
    /// Build from in-memory sources (used by the web build, which has no file access).
    pub fn from_sources(
        feel: &str,
        entities: &str,
        levels: &[&str],
        scripts: &[(&str, &str)],
    ) -> Result<Content, String> {
        Self::from_sources_with_worlds(feel, entities, levels, &[], scripts)
    }

    /// Build from in-memory sources including optional world map RON definitions.
    pub fn from_sources_with_worlds(
        feel: &str,
        entities: &str,
        levels: &[&str],
        worlds: &[&str],
        scripts: &[(&str, &str)],
    ) -> Result<Content, String> {
        let feel = Arc::new(Feel::from_ron(feel)?);
        let mut backend = RhaiBackend::new();
        for (id, src) in scripts {
            backend.load(id, src)?;
        }
        let mut map = BTreeMap::new();
        for src in levels {
            let level = Level::parse(src, entities).map_err(|e| e.to_string())?;
            map.insert(level.id.clone(), Arc::new(level));
        }
        let mut world_map = BTreeMap::new();
        for src in worlds {
            let world = WorldMap::parse(src).map_err(|e| e.to_string())?;
            world_map.insert(world.id.clone(), Arc::new(world));
        }
        if !world_map.is_empty() {
            validate_worlds(&world_map, &map).map_err(|errs| errs.join("; "))?;
        }
        Ok(Content {
            dir: PathBuf::new(),
            feel,
            levels: map,
            worlds: world_map,
            scripts: backend,
        })
    }

    pub fn load(dir: impl AsRef<Path>) -> Result<Content, String> {
        let dir = dir.as_ref().to_path_buf();
        let feel = Arc::new(Feel::from_ron(&read(&dir.join("feel.ron"))?)?);
        let entities = read(&dir.join("entities.ron"))?;

        let mut scripts = RhaiBackend::new();
        for p in files_with_ext(&dir.join("scripts"), "rhai")? {
            let id = p.file_stem().unwrap().to_string_lossy().to_string();
            scripts.load(&id, &read(&p)?)?;
        }

        let mut levels = BTreeMap::new();
        for p in files_with_ext(&dir.join("levels"), "ron")? {
            let level =
                Level::parse(&read(&p)?, &entities).map_err(|e| format!("{}: {e}", p.display()))?;
            for def in level.defs.values() {
                if !scripts.has(&def.script) {
                    return Err(format!(
                        "{}: entity uses missing script '{}'",
                        level.id, def.script
                    ));
                }
            }
            levels.insert(level.id.clone(), Arc::new(level));
        }

        let mut worlds = BTreeMap::new();
        let worlds_dir = dir.join("worlds");
        if worlds_dir.is_dir() {
            for p in files_with_ext(&worlds_dir, "ron")? {
                let world =
                    WorldMap::parse(&read(&p)?).map_err(|e| format!("{}: {e}", p.display()))?;
                worlds.insert(world.id.clone(), Arc::new(world));
            }
        }
        if !worlds.is_empty() {
            validate_worlds(&worlds, &levels).map_err(|errs| errs.join("; "))?;
        }

        Ok(Content {
            dir,
            feel,
            levels,
            worlds,
            scripts,
        })
    }

    /// Load or override a single level from an external `.ron` file (e.g. a recorded playtest
    /// snapshot) using this content directory's `entities.ron` and scripts.
    pub fn load_level_file(&mut self, path: impl AsRef<Path>) -> Result<String, String> {
        let path = path.as_ref();
        let entities = read(&self.dir.join("entities.ron"))?;
        let level = Level::parse(&read(path)?, &entities)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        for def in level.defs.values() {
            if !self.scripts.has(&def.script) {
                return Err(format!(
                    "{}: entity uses missing script '{}'",
                    level.id, def.script
                ));
            }
        }
        let id = level.id.clone();
        self.levels.insert(id.clone(), Arc::new(level));
        Ok(id)
    }

    pub fn level(&self, id: &str) -> Result<Arc<Level>, String> {
        self.levels.get(id).cloned().ok_or_else(|| {
            let known: Vec<&str> = self.levels.keys().map(String::as_str).collect();
            format!("unknown level '{id}' (known: {})", known.join(", "))
        })
    }

    /// Where a level's verified replay lives.
    pub fn replay_path(&self, level_id: &str) -> PathBuf {
        self.dir.join("levels").join(format!("{level_id}.replay"))
    }
}
