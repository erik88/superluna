use crate::art::{EditorArt, draw_sub_rect, slope_tile_col, tile_src};
use crate::canvas::{Brush, Camera, CanvasInteraction, Selection, Tool, show_canvas};
use crate::model::{EditorLevel, GridCell, UndoHistory};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::SystemTime;
use superluna_core::{
    EntityDef, EntityPath, PathMode, SCREEN_H, SCREEN_W, SemiSolid, SemiSolidSlope, SlopeGrade,
    SlopeKind, SlopeRun, TILE_PX, WorldTheme,
};

pub struct EditorApp {
    repo_root: PathBuf,
    content_dir: PathBuf,
    defs: BTreeMap<String, EntityDef>,
    music_tracks: Vec<String>,
    level_files: Vec<PathBuf>,
    current_path: Option<PathBuf>,
    level: EditorLevel,
    saved_snapshot: EditorLevel,
    history: UndoHistory,
    validation_err: Option<String>,

    art: Option<EditorArt>,
    art_err: Option<String>,

    camera: Camera,
    tool: Tool,
    brush: Brush,
    selection: Option<Selection>,
    interaction: CanvasInteraction,

    show_grid: bool,
    show_screen_frame: bool,
    show_inspector: bool,

    // Level resize form fields
    resize_w: usize,
    resize_h: usize,
    resize_anchor_bottom: bool,

    // New level modal state
    new_dialog_open: bool,
    new_level_id: String,
    new_level_name: String,

    status_message: Option<String>,
    playtest_child: Option<Child>,
    initial_fit_done: bool,
    monitor_size: Option<Vec2>,
}

impl EditorApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        repo_root: PathBuf,
        initial_level_arg: Option<String>,
    ) -> Self {
        let content_dir = repo_root.join("content");
        let defs = load_entity_defs(&content_dir);
        let music_tracks = scan_files_with_exts(&content_dir.join("music"), &["mp3", "ogg", "wav"])
            .into_iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .collect();
        let level_files = scan_files(&content_dir.join("levels"), "ron");

        let (level, current_path, status_message) =
            load_initial_level(&level_files, initial_level_arg.as_deref());
        let saved_snapshot = level.clone();
        let validation_err = level.compile(&defs).err();
        let (resize_w, resize_h) = (level.width, level.height);

        let (art, art_err) = match EditorArt::load(&cc.egui_ctx, &content_dir) {
            Ok(a) => (Some(a), None),
            Err(e) => (None, Some(e)),
        };

        let mut camera = Camera::default();
        camera.reset_view(&level);

        Self {
            repo_root,
            content_dir,
            defs,
            music_tracks,
            level_files,
            current_path,
            level,
            saved_snapshot,
            history: UndoHistory::default(),
            validation_err,
            art,
            art_err,
            camera,
            tool: Tool::Paint,
            brush: Brush::Cell(GridCell::Solid),
            selection: None,
            interaction: CanvasInteraction::default(),
            show_grid: true,
            show_screen_frame: false,
            show_inspector: true,
            resize_w,
            resize_h,
            resize_anchor_bottom: true,
            new_dialog_open: false,
            new_level_id: "my-level".to_string(),
            new_level_name: "My Level".to_string(),
            status_message,
            playtest_child: None,
            initial_fit_done: false,
            monitor_size: None,
        }
    }

    fn is_dirty(&self) -> bool {
        self.level != self.saved_snapshot
    }

    fn revalidate(&mut self) {
        self.validation_err = self.level.compile(&self.defs).err();
        self.resize_w = self.level.width;
        self.resize_h = self.level.height;
    }

    fn refresh_level_list(&mut self) {
        self.level_files = scan_files(&self.content_dir.join("levels"), "ron");
    }

    fn open_level_path(&mut self, path: PathBuf) {
        match std::fs::read_to_string(&path).and_then(|s| {
            EditorLevel::from_ron_str(&s)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        }) {
            Ok(lvl) => {
                self.level = lvl;
                self.saved_snapshot = self.level.clone();
                self.current_path = Some(path.clone());
                self.history.clear();
                self.selection = None;
                self.camera.reset_view(&self.level);
                self.revalidate();
                self.status_message = Some(format!(
                    "Loaded {}",
                    path.file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default()
                ));
            }
            Err(e) => {
                self.status_message = Some(format!("Failed to load {}: {e}", path.display()));
            }
        }
    }

    fn save_current(&mut self) {
        let target = self.current_path.clone().unwrap_or_else(|| {
            let safe_id = sanitize_id(&self.level.id);
            self.content_dir
                .join("levels")
                .join(format!("{safe_id}.ron"))
        });
        let ron_text = self.level.to_ron_string();
        match std::fs::write(&target, ron_text) {
            Ok(()) => {
                self.current_path = Some(target.clone());
                self.saved_snapshot = self.level.clone();
                self.refresh_level_list();
                self.status_message = Some(format!(
                    "Saved {}",
                    target
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default()
                ));
            }
            Err(e) => {
                self.status_message = Some(format!("Save failed: {e}"));
            }
        }
    }

    fn create_new_level(&mut self, id: String, name: String) {
        let clean_id = sanitize_id(&id);
        let clean_name = if name.trim().is_empty() {
            clean_id.clone()
        } else {
            name.trim().to_string()
        };
        let target = self
            .content_dir
            .join("levels")
            .join(format!("{clean_id}.ron"));
        self.level = EditorLevel::new_blank(clean_id, clean_name);
        self.current_path = Some(target);
        self.history.clear();
        self.selection = None;
        self.camera.reset_view(&self.level);
        self.revalidate();
        self.status_message =
            Some("Created new level (unsaved — press Ctrl+S to write to disk)".to_string());
    }

    fn launch_playtest(&mut self) {
        if let Err(err) = self.level.compile(&self.defs) {
            self.validation_err = Some(err.clone());
            self.status_message = Some(format!("Cannot playtest: {err}"));
            return;
        }
        let tmp_path = std::env::temp_dir().join("superluna-editor-playtest.ron");
        if let Err(e) = std::fs::write(&tmp_path, self.level.to_ron_string()) {
            self.status_message = Some(format!("Failed to write playtest file: {e}"));
            return;
        }

        // Clean up any previous playtest window so F5 refreshes cleanly.
        if let Some(mut child) = self.playtest_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }

        let tmp_arg = tmp_path.to_string_lossy().to_string();
        let scale = playtest_scale(self.camera.zoom, self.monitor_size);
        let scale_arg = scale.to_string();
        let (spawn_result, built_via_cargo) =
            if let Some(bin) = find_frontend_binary(&self.repo_root) {
                (
                    Command::new(&bin)
                        .current_dir(&self.repo_root)
                        .args(["--level-file", &tmp_arg, "--scale", &scale_arg])
                        .spawn(),
                    false,
                )
            } else {
                let mut cmd = Command::new("cargo");
                cmd.current_dir(&self.repo_root).arg("run");
                if !cfg!(debug_assertions) {
                    cmd.arg("--release");
                }
                cmd.args([
                    "-p",
                    "superluna-frontend",
                    "--",
                    "--level-file",
                    &tmp_arg,
                    "--scale",
                    &scale_arg,
                ]);
                (cmd.spawn(), true)
            };

        match spawn_result {
            Ok(child) => {
                self.playtest_child = Some(child);
                self.status_message = Some(if built_via_cargo {
                    format!(
                        "Building & launching playtest for '{}' ({scale}x — F2 in game reloads after F5)",
                        self.level.name
                    )
                } else {
                    format!(
                        "Launched playtest for '{}' ({scale}x — F2 in game reloads after F5)",
                        self.level.name
                    )
                });
            }
            Err(e) => {
                self.status_message = Some(format!("Failed to launch playtest: {e}"));
            }
        }
    }

    fn delete_selected(&mut self) {
        let Some(sel) = self.selection else {
            return;
        };
        self.history.push(self.level.clone());
        match sel {
            Selection::Entity(i) => {
                if i < self.level.entities.len() {
                    self.level.entities.remove(i);
                }
                self.selection = None;
            }
            Selection::Waypoint { entity, point } => {
                if let Some(ent) = self.level.entities.get_mut(entity)
                    && let Some(path) = &mut ent.path
                    && path.points.len() > 1
                    && point < path.points.len()
                {
                    path.points.remove(point);
                    self.selection = Some(Selection::Entity(entity));
                }
            }
            Selection::SemiSolid(i) => {
                if i < self.level.semisolids.len() {
                    self.level.semisolids.remove(i);
                }
                self.selection = None;
            }
            Selection::Slope(i) => {
                if i < self.level.slopes.len() {
                    self.level.slopes.remove(i);
                }
                self.selection = None;
            }
        }
        self.revalidate();
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let typing = ctx.wants_keyboard_input();
        ctx.input(|i| {
            // Ctrl+S save
            if i.modifiers.command && i.key_pressed(egui::Key::S) {
                self.save_current();
            }
            // Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z undo/redo
            if !typing && i.modifiers.command && i.key_pressed(egui::Key::Z) {
                if i.modifiers.shift {
                    if self.history.redo(&mut self.level) {
                        self.selection = None;
                        self.revalidate();
                    }
                } else if self.history.undo(&mut self.level) {
                    self.selection = None;
                    self.revalidate();
                }
            }
            if !typing
                && i.modifiers.command
                && i.key_pressed(egui::Key::Y)
                && self.history.redo(&mut self.level)
            {
                self.selection = None;
                self.revalidate();
            }
            // F5 playtest
            if i.key_pressed(egui::Key::F5) {
                self.launch_playtest();
            }

            if typing || i.modifiers.command || i.modifiers.alt {
                return;
            }

            if i.key_pressed(egui::Key::V) {
                self.tool = Tool::Select;
            } else if i.key_pressed(egui::Key::B) {
                self.tool = Tool::Paint;
            } else if i.key_pressed(egui::Key::R) {
                self.tool = Tool::RectFill;
            } else if i.key_pressed(egui::Key::E) {
                self.tool = Tool::Erase;
            } else if i.key_pressed(egui::Key::G) {
                self.show_grid = !self.show_grid;
            } else if i.key_pressed(egui::Key::F) {
                self.show_screen_frame = !self.show_screen_frame;
            } else if i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace) {
                self.delete_selected();
            } else if i.key_pressed(egui::Key::Escape) {
                self.selection = None;
            }

            // Number keys 1..=9 pick common tiles directly.
            let num_brushes = [
                (egui::Key::Num1, GridCell::Solid),
                (egui::Key::Num2, GridCell::Platform),
                (egui::Key::Num3, GridCell::SlopeUp),
                (egui::Key::Num4, GridCell::SlopeDown),
                (egui::Key::Num5, GridCell::Coin),
                (egui::Key::Num6, GridCell::MoonCoin),
                (egui::Key::Num7, GridCell::PlayerStart),
                (egui::Key::Num8, GridCell::Goal),
                (egui::Key::Num9, GridCell::SecretGoal),
            ];
            for (k, cell) in num_brushes {
                if i.key_pressed(k) {
                    self.brush = Brush::Cell(cell);
                    if matches!(self.tool, Tool::Select | Tool::Erase) {
                        self.tool = Tool::Paint;
                    }
                }
            }
        });
    }

    fn show_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(10, 6)))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Superluna Editor")
                            .strong()
                            .color(Color32::from_rgb(245, 215, 130)),
                    );
                    ui.separator();

                    // Level selector dropdown
                    let current_label = {
                        let name = self
                            .current_path
                            .as_ref()
                            .and_then(|p| p.file_name())
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| format!("{}.ron", self.level.id));
                        if self.is_dirty() {
                            format!("{name} *")
                        } else {
                            name
                        }
                    };
                    let mut to_open: Option<PathBuf> = None;
                    egui::ComboBox::from_id_salt("level_picker")
                        .selected_text(current_label)
                        .width(190.0)
                        .show_ui(ui, |ui| {
                            for path in &self.level_files {
                                let fname = path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_default();
                                let selected = self.current_path.as_ref() == Some(path);
                                if ui.selectable_label(selected, fname).clicked() {
                                    to_open = Some(path.clone());
                                }
                            }
                        });
                    if let Some(p) = to_open {
                        self.open_level_path(p);
                    }

                    if ui.button("New").on_hover_text("Create a new blank level").clicked() {
                        self.new_dialog_open = true;
                    }
                    if ui
                        .add_enabled(
                            self.is_dirty() || self.current_path.as_ref().is_none_or(|p| !p.exists()),
                            egui::Button::new("Save"),
                        )
                        .on_hover_text("Save level to content/levels/*.ron (Ctrl+S)")
                        .clicked()
                    {
                        self.save_current();
                    }
                    if let Some(path) = self.current_path.clone()
                        && path.exists()
                        && ui.button("Reload").on_hover_text("Reload from disk").clicked()
                    {
                        self.open_level_path(path);
                    }

                    ui.separator();

                    if ui
                        .add_enabled(self.history.can_undo(), egui::Button::new("Undo"))
                        .on_hover_text("Ctrl+Z")
                        .clicked()
                        && self.history.undo(&mut self.level)
                    {
                        self.selection = None;
                        self.revalidate();
                    }
                    if ui
                        .add_enabled(self.history.can_redo(), egui::Button::new("Redo"))
                        .on_hover_text("Ctrl+Y / Ctrl+Shift+Z")
                        .clicked()
                        && self.history.redo(&mut self.level)
                    {
                        self.selection = None;
                        self.revalidate();
                    }

                    ui.separator();

                    ui.toggle_value(&mut self.show_grid, "Grid")
                        .on_hover_text("Toggle tile grid (G)");
                    ui.toggle_value(&mut self.show_screen_frame, "Screen")
                        .on_hover_text("Toggle 256×224 SNES screen guide (F)");
                    if ui.button("Reset View").clicked() {
                        self.camera.reset_view(&self.level);
                    }
                    ui.toggle_value(&mut self.show_inspector, "Inspector");

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let play_btn = egui::Button::new(
                            RichText::new("▶ Playtest (F5)")
                                .strong()
                                .color(Color32::from_rgb(20, 32, 22)),
                        )
                        .fill(Color32::from_rgb(122, 224, 142));
                        if ui
                            .add(play_btn)
                            .on_hover_text("Launch Superluna on the current level buffer (including unsaved edits)")
                            .clicked()
                        {
                            self.launch_playtest();
                        }
                    });
                });
            });
    }

    fn show_palette_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("palette_panel")
            .resizable(true)
            .default_width(215.0)
            .min_width(185.0)
            .max_width(300.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Tools");
                    ui.add_space(4.0);
                    egui::Grid::new("tools_grid")
                        .num_columns(2)
                        .spacing([6.0, 6.0])
                        .show(ui, |ui| {
                            self.tool_button(ui, Tool::Select, "Select (V)");
                            self.tool_button(ui, Tool::Paint, "Paint (B)");
                            ui.end_row();
                            self.tool_button(ui, Tool::RectFill, "Rect (R)");
                            self.tool_button(ui, Tool::Erase, "Erase (E)");
                            ui.end_row();
                        });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.heading("Terrain & Tiles");
                    ui.add_space(4.0);

                    let cells = [
                        (GridCell::Solid, "1  Solid", "#"),
                        (GridCell::Platform, "2  Platform", "="),
                        (GridCell::SlopeUp, "3  Slope /", "/"),
                        (GridCell::SlopeDown, "4  Slope \\", "\\"),
                        (GridCell::Coin, "5  Coin", "o"),
                        (GridCell::MoonCoin, "6  Moon Coin", "O"),
                        (GridCell::PlayerStart, "7  Start", "P"),
                        (GridCell::Goal, "8  Goal", "G"),
                        (GridCell::SecretGoal, "9  Secret", "S"),
                    ];
                    for (cell, label, _) in cells {
                        let active = self.brush == Brush::Cell(cell)
                            && matches!(self.tool, Tool::Paint | Tool::RectFill);
                        if self.palette_tile_row(ui, cell, label, active) {
                            self.brush = Brush::Cell(cell);
                            if !matches!(self.tool, Tool::Paint | Tool::RectFill) {
                                self.tool = Tool::Paint;
                            }
                        }
                    }

                    ui.add_space(10.0);
                    ui.separator();
                    ui.heading("Entities");
                    ui.add_space(4.0);

                    let groups: [(&str, &[&str]); 3] = [
                        ("Enemies", &["walker", "hopper", "roller", "bird"]),
                        (
                            "Platforms & Gizmos",
                            &[
                                "moving_platform",
                                "falling_platform",
                                "shudder_platform",
                                "stone",
                                "bouncer",
                                "hidden_bouncer",
                            ],
                        ),
                        ("Power-ups", &["moonwing_cloak", "starlight_bow"]),
                    ];
                    let mut shown = std::collections::BTreeSet::new();
                    for (group_name, kinds) in groups {
                        ui.label(
                            RichText::new(group_name)
                                .small()
                                .color(Color32::from_rgb(165, 175, 195)),
                        );
                        for &kind in kinds {
                            if !self.defs.contains_key(kind) {
                                continue;
                            }
                            shown.insert(kind.to_string());
                            let active = self.brush == Brush::Entity(kind.to_string())
                                && self.tool == Tool::Paint;
                            if self.palette_entity_row(ui, kind, active) {
                                self.brush = Brush::Entity(kind.to_string());
                                self.tool = Tool::Paint;
                            }
                        }
                        ui.add_space(4.0);
                    }
                    // Any extra custom entity kinds defined in content/entities.ron.
                    let extra_kinds: Vec<String> = self
                        .defs
                        .keys()
                        .filter(|k| !shown.contains(*k))
                        .cloned()
                        .collect();
                    if !extra_kinds.is_empty() {
                        ui.label(
                            RichText::new("Custom")
                                .small()
                                .color(Color32::from_rgb(165, 175, 195)),
                        );
                        for kind in extra_kinds {
                            let active = self.brush == Brush::Entity(kind.clone())
                                && self.tool == Tool::Paint;
                            if self.palette_entity_row(ui, &kind, active) {
                                self.brush = Brush::Entity(kind);
                                self.tool = Tool::Paint;
                            }
                        }
                    }

                    ui.add_space(10.0);
                    ui.separator();
                    ui.heading("Structured");
                    ui.add_space(4.0);
                    if ui
                        .button("+ Add Semi-Solid Hill")
                        .on_hover_text("Insert a layered hill/ledge and select it")
                        .clicked()
                    {
                        self.history.push(self.level.clone());
                        let (cx, cy) = self.view_center_tile();
                        let ss = SemiSolid {
                            x: (cx - 3).clamp(0, (self.level.width as i32 - 6).max(0)),
                            y: (cy - 2).clamp(0, (self.level.height as i32 - 4).max(0)),
                            w: 7,
                            h: 4,
                            style: "meadow".to_string(),
                            left_slope: SemiSolidSlope::None,
                            right_slope: SemiSolidSlope::None,
                        };
                        self.level.semisolids.push(ss);
                        self.selection =
                            Some(Selection::SemiSolid(self.level.semisolids.len() - 1));
                        self.tool = Tool::Select;
                        self.status_message = Some(
                            "Added semi-solid — drag corner handles to resize or drag body to move"
                                .to_string(),
                        );
                        self.revalidate();
                    }
                    if ui
                        .button("+ Add Slope Ramp")
                        .on_hover_text("Insert a structured solid slope run and select it")
                        .clicked()
                    {
                        self.history.push(self.level.clone());
                        let (cx, cy) = self.view_center_tile();
                        let sr = SlopeRun {
                            x: cx.clamp(0, (self.level.width as i32 - 4).max(0)),
                            y: cy.clamp(2, (self.level.height as i32 - 2).max(2)),
                            rise: 2,
                            dir: 1,
                            grade: SlopeGrade::Gentle,
                            fill: true,
                        };
                        self.level.slopes.push(sr);
                        self.selection = Some(Selection::Slope(self.level.slopes.len() - 1));
                        self.tool = Tool::Select;
                        self.revalidate();
                    }
                });
            });
    }

    fn view_center_tile(&self) -> (i32, i32) {
        let wx = self.camera.pan.x + 180.0;
        let wy = self.camera.pan.y + 160.0;
        (
            (wx / TILE_PX as f32).floor() as i32,
            (wy / TILE_PX as f32).floor() as i32,
        )
    }

    fn tool_button(&mut self, ui: &mut egui::Ui, tool: Tool, label: &str) {
        let selected = self.tool == tool;
        let btn = egui::Button::new(label)
            .min_size(Vec2::new(82.0, 26.0))
            .selected(selected);
        if ui.add(btn).clicked() {
            self.tool = tool;
        }
    }

    fn palette_tile_row(
        &self,
        ui: &mut egui::Ui,
        cell: GridCell,
        label: &str,
        selected: bool,
    ) -> bool {
        let desired = Vec2::new(ui.available_width(), 26.0);
        let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
        let bg = if selected {
            Color32::from_rgb(56, 86, 128)
        } else if response.hovered() {
            Color32::from_rgb(44, 49, 62)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 4.0, bg);
        if selected {
            ui.painter().rect_stroke(
                rect,
                4.0,
                Stroke::new(1.0_f32, Color32::from_rgb(120, 190, 255)),
                StrokeKind::Inside,
            );
        }

        let icon_rect = Rect::from_min_size(rect.min + Vec2::new(5.0, 3.0), Vec2::splat(20.0));
        if let Some(art) = &self.art {
            let theme = art.theme(self.level.theme);
            match cell {
                GridCell::Solid => {
                    draw_sub_rect(
                        ui.painter(),
                        &theme.tiles,
                        tile_src(4, 0),
                        icon_rect,
                        Color32::WHITE,
                    );
                }
                GridCell::Platform => {
                    draw_sub_rect(
                        ui.painter(),
                        &theme.tiles,
                        tile_src(4, 2),
                        icon_rect,
                        Color32::WHITE,
                    );
                }
                GridCell::SlopeUp => {
                    draw_sub_rect(
                        ui.painter(),
                        &theme.slopes,
                        tile_src(slope_tile_col(SlopeKind::SteepUp), 0),
                        icon_rect,
                        Color32::WHITE,
                    );
                }
                GridCell::SlopeDown => {
                    draw_sub_rect(
                        ui.painter(),
                        &theme.slopes,
                        tile_src(slope_tile_col(SlopeKind::SteepDown), 0),
                        icon_rect,
                        Color32::WHITE,
                    );
                }
                GridCell::Coin => {
                    draw_sub_rect(
                        ui.painter(),
                        &art.coins,
                        Rect::from_min_size(Pos2::ZERO, Vec2::splat(16.0)),
                        icon_rect,
                        Color32::WHITE,
                    );
                }
                GridCell::MoonCoin => {
                    draw_sub_rect(
                        ui.painter(),
                        &art.coins,
                        Rect::from_min_size(Pos2::new(0.0, 16.0), Vec2::new(24.0, 28.0)),
                        icon_rect,
                        Color32::WHITE,
                    );
                }
                GridCell::PlayerStart => {
                    draw_sub_rect(
                        ui.painter(),
                        &art.fox,
                        Rect::from_min_size(Pos2::ZERO, Vec2::new(24.0, 28.0)),
                        icon_rect,
                        Color32::WHITE,
                    );
                }
                GridCell::Goal => {
                    draw_sub_rect(
                        ui.painter(),
                        &theme.tiles,
                        tile_src(2, 3),
                        icon_rect,
                        Color32::WHITE,
                    );
                }
                GridCell::SecretGoal => {
                    draw_sub_rect(
                        ui.painter(),
                        &art.overworld,
                        tile_src(2, 3),
                        icon_rect,
                        Color32::WHITE,
                    );
                }
                GridCell::Empty => {}
            }
        }

        ui.painter().text(
            Pos2::new(icon_rect.max.x + 8.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.0),
            Color32::from_rgb(232, 236, 245),
        );
        response.clicked()
    }

    fn palette_entity_row(&self, ui: &mut egui::Ui, kind: &str, selected: bool) -> bool {
        let desired = Vec2::new(ui.available_width(), 25.0);
        let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
        let bg = if selected {
            Color32::from_rgb(56, 86, 128)
        } else if response.hovered() {
            Color32::from_rgb(44, 49, 62)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 4.0, bg);
        if selected {
            ui.painter().rect_stroke(
                rect,
                4.0,
                Stroke::new(1.0_f32, Color32::from_rgb(120, 190, 255)),
                StrokeKind::Inside,
            );
        }

        let icon_rect = Rect::from_min_size(rect.min + Vec2::new(5.0, 3.0), Vec2::splat(19.0));
        if let Some(art) = &self.art {
            match kind {
                "walker" => draw_sub_rect(
                    ui.painter(),
                    &art.walker,
                    Rect::from_min_size(Pos2::ZERO, Vec2::new(18.0, 16.0)),
                    icon_rect,
                    Color32::WHITE,
                ),
                "hopper" => draw_sub_rect(
                    ui.painter(),
                    &art.hopper,
                    Rect::from_min_size(Pos2::ZERO, Vec2::new(18.0, 16.0)),
                    icon_rect,
                    Color32::WHITE,
                ),
                "roller" => draw_sub_rect(
                    ui.painter(),
                    &art.roller,
                    Rect::from_min_size(Pos2::ZERO, Vec2::new(18.0, 16.0)),
                    icon_rect,
                    Color32::WHITE,
                ),
                "bird" => draw_sub_rect(
                    ui.painter(),
                    &art.bird,
                    Rect::from_min_size(Pos2::ZERO, Vec2::new(18.0, 16.0)),
                    icon_rect,
                    Color32::WHITE,
                ),
                "stone" => draw_sub_rect(
                    ui.painter(),
                    &art.stone,
                    Rect::from_min_size(Pos2::ZERO, Vec2::splat(16.0)),
                    icon_rect,
                    Color32::WHITE,
                ),
                "moving_platform" => {
                    let bar = Rect::from_center_size(icon_rect.center(), Vec2::new(18.0, 7.0));
                    ui.painter()
                        .rect_filled(bar, 2.0, Color32::from_rgb(200, 150, 88));
                }
                "falling_platform" => {
                    let bar = Rect::from_center_size(icon_rect.center(), Vec2::new(18.0, 7.0));
                    ui.painter()
                        .rect_filled(bar, 2.0, Color32::from_rgb(176, 114, 96));
                }
                "shudder_platform" => {
                    let bar = Rect::from_center_size(icon_rect.center(), Vec2::new(18.0, 7.0));
                    ui.painter()
                        .rect_filled(bar, 2.0, Color32::from_rgb(132, 166, 198));
                }
                "bouncer" | "hidden_bouncer" => {
                    let bar = Rect::from_center_size(icon_rect.center(), Vec2::new(14.0, 12.0));
                    ui.painter()
                        .rect_filled(bar, 3.0, Color32::from_rgb(225, 95, 95));
                }
                "moonwing_cloak" => {
                    ui.painter().circle_filled(
                        icon_rect.center(),
                        8.0,
                        Color32::from_rgb(120, 155, 245),
                    );
                }
                "starlight_bow" => {
                    ui.painter().circle_filled(
                        icon_rect.center(),
                        8.0,
                        Color32::from_rgb(245, 200, 95),
                    );
                }
                _ => {
                    ui.painter()
                        .rect_filled(icon_rect, 3.0, Color32::from_rgb(190, 95, 210));
                }
            }
        }

        ui.painter().text(
            Pos2::new(icon_rect.max.x + 8.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            pretty_kind(kind),
            egui::FontId::proportional(13.0),
            Color32::from_rgb(232, 236, 245),
        );
        response.clicked()
    }

    fn show_inspector_panel(&mut self, ctx: &egui::Context) {
        if !self.show_inspector {
            return;
        }
        egui::SidePanel::right("inspector_panel")
            .resizable(true)
            .default_width(265.0)
            .min_width(225.0)
            .max_width(360.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.selection {
                    Some(Selection::Entity(idx))
                    | Some(Selection::Waypoint { entity: idx, .. }) => {
                        self.show_entity_inspector(ui, idx);
                    }
                    Some(Selection::SemiSolid(idx)) => {
                        self.show_semisolid_inspector(ui, idx);
                    }
                    Some(Selection::Slope(idx)) => {
                        self.show_slope_inspector(ui, idx);
                    }
                    None => {
                        self.show_level_inspector(ui);
                    }
                });
            });
    }

    fn show_level_inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading("Level Settings");
        ui.add_space(6.0);

        let mut changed = false;
        let snapshot = self.level.clone();

        ui.label("Name");
        if ui.text_edit_singleline(&mut self.level.name).changed() {
            changed = true;
        }
        ui.add_space(4.0);

        ui.label("ID");
        if ui.text_edit_singleline(&mut self.level.id).changed() {
            changed = true;
        }
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label("Theme");
            egui::ComboBox::from_id_salt("theme_combo")
                .selected_text(format!("{:?}", self.level.theme))
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_value(&mut self.level.theme, WorldTheme::Meadow, "Meadow")
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .selectable_value(&mut self.level.theme, WorldTheme::Twilight, "Twilight")
                        .changed()
                    {
                        changed = true;
                    }
                });
        });

        ui.horizontal(|ui| {
            ui.label("Music");
            let sel_text = self
                .level
                .music
                .clone()
                .unwrap_or_else(|| "(None)".to_string());
            egui::ComboBox::from_id_salt("music_combo")
                .selected_text(sel_text)
                .width(170.0)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_value(&mut self.level.music, None, "(None)")
                        .changed()
                    {
                        changed = true;
                    }
                    for track in &self.music_tracks {
                        if ui
                            .selectable_value(
                                &mut self.level.music,
                                Some(track.clone()),
                                track.as_str(),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    }
                });
        });

        if changed {
            self.history.push(snapshot);
            self.revalidate();
        }

        ui.add_space(10.0);
        ui.separator();
        ui.heading("Grid Size");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("W:");
            ui.add(egui::DragValue::new(&mut self.resize_w).range(16..=512));
            ui.label("H:");
            ui.add(egui::DragValue::new(&mut self.resize_h).range(14..=128));
        });
        ui.checkbox(&mut self.resize_anchor_bottom, "Anchor bottom (grow sky)");
        let size_differs = self.resize_w != self.level.width || self.resize_h != self.level.height;
        if ui
            .add_enabled(size_differs, egui::Button::new("Apply Resize"))
            .clicked()
        {
            self.history.push(self.level.clone());
            self.level
                .resize(self.resize_w, self.resize_h, self.resize_anchor_bottom);
            self.revalidate();
        }

        ui.add_space(10.0);
        ui.separator();
        ui.heading("Summary");
        ui.add_space(4.0);
        let coins = self
            .level
            .grid
            .iter()
            .filter(|&&c| c == GridCell::Coin)
            .count();
        let moon_coins = self
            .level
            .grid
            .iter()
            .filter(|&&c| c == GridCell::MoonCoin)
            .count();
        ui.label(format!(
            "Dimensions: {} × {} tiles",
            self.level.width, self.level.height
        ));
        ui.label(format!("Entities: {}", self.level.entities.len()));
        ui.label(format!("Coins: {coins}   Moon Coins: {moon_coins}"));
        ui.label(format!(
            "Slopes: {}   Semi-Solids: {}",
            self.level.slopes.len(),
            self.level.semisolids.len()
        ));

        ui.add_space(8.0);
        if let Some(err) = &self.validation_err {
            ui.colored_label(Color32::from_rgb(255, 115, 115), format!("⚠ {err}"));
        } else {
            ui.colored_label(Color32::from_rgb(130, 230, 150), "✓ Level is valid");
        }
    }

    fn show_entity_inspector(&mut self, ui: &mut egui::Ui, idx: usize) {
        if idx >= self.level.entities.len() {
            self.selection = None;
            return;
        }
        ui.horizontal(|ui| {
            ui.heading("Entity");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Close").clicked() {
                    self.selection = None;
                }
            });
        });
        ui.add_space(6.0);

        let snapshot = self.level.clone();
        let mut changed = false;
        let ent = &mut self.level.entities[idx];

        ui.horizontal(|ui| {
            ui.label("Kind");
            egui::ComboBox::from_id_salt("ent_kind")
                .selected_text(pretty_kind(&ent.kind))
                .show_ui(ui, |ui| {
                    for k in self.defs.keys() {
                        if ui
                            .selectable_value(&mut ent.kind, k.clone(), pretty_kind(k))
                            .changed()
                        {
                            changed = true;
                        }
                    }
                });
        });

        let (mut x, mut y) = EditorLevel::entity_pos(ent);
        ui.horizontal(|ui| {
            ui.label("Tile X:");
            let cx = ui
                .add(egui::DragValue::new(&mut x).range(0..=511))
                .changed();
            ui.label("Y:");
            let cy = ui
                .add(egui::DragValue::new(&mut y).range(0..=127))
                .changed();
            if cx || cy {
                let (old_x, old_y) = EditorLevel::entity_pos(ent);
                let dx = x - old_x;
                let dy = y - old_y;
                if ent.x.is_some() || ent.path.is_none() {
                    ent.x = Some(x);
                }
                if ent.y.is_some() || ent.path.is_none() {
                    ent.y = Some(y);
                }
                if let Some(path) = &mut ent.path {
                    for (px, py) in &mut path.points {
                        *px += dx;
                        *py += dy;
                    }
                }
                changed = true;
            }
        });

        let is_platform = self.defs.get(&ent.kind).is_some_and(|d| d.platform);
        if is_platform || ent.width_tiles.is_some() {
            let mut w = ent.width_tiles.unwrap_or(3);
            ui.horizontal(|ui| {
                ui.label("Width (tiles):");
                if ui.add(egui::DragValue::new(&mut w).range(1..=16)).changed() {
                    ent.width_tiles = Some(w);
                    changed = true;
                }
            });
        }

        ui.add_space(8.0);
        ui.separator();
        ui.heading("Movement Path");
        let mut has_path = ent.path.is_some();
        if ui.checkbox(&mut has_path, "Enable path").changed() {
            if has_path {
                let (ax, ay) = EditorLevel::entity_pos(ent);
                ent.x = None;
                ent.y = None;
                ent.path = Some(EntityPath {
                    points: vec![(ax, ay), (ax + 4, ay)],
                    mode: PathMode::PingPong,
                    speed: Some(128),
                    pause_frames: 12,
                    phase_px: 0,
                    smooth: false,
                    track: is_platform,
                });
            } else {
                let (ax, ay) = EditorLevel::entity_pos(ent);
                ent.x = Some(ax);
                ent.y = Some(ay);
                ent.path = None;
            }
            changed = true;
        }

        if let Some(path) = &mut ent.path {
            ui.horizontal(|ui| {
                ui.label("Mode");
                egui::ComboBox::from_id_salt("path_mode")
                    .selected_text(format!("{:?}", path.mode))
                    .show_ui(ui, |ui| {
                        for m in [PathMode::PingPong, PathMode::Loop, PathMode::Once] {
                            if ui
                                .selectable_value(&mut path.mode, m, format!("{m:?}"))
                                .changed()
                            {
                                changed = true;
                            }
                        }
                    });
            });

            let mut speed = path.speed.unwrap_or(128);
            ui.horizontal(|ui| {
                ui.label("Speed:");
                if ui
                    .add(egui::DragValue::new(&mut speed).range(16..=1024).speed(4))
                    .changed()
                {
                    path.speed = Some(speed);
                    changed = true;
                }
            });

            ui.horizontal(|ui| {
                ui.label("Pause (frames):");
                if ui
                    .add(egui::DragValue::new(&mut path.pause_frames).range(0..=300))
                    .changed()
                {
                    changed = true;
                }
            });

            if ui.checkbox(&mut path.smooth, "Smooth curve").changed() {
                changed = true;
            }
            if ui.checkbox(&mut path.track, "Show guide track").changed() {
                changed = true;
            }

            ui.add_space(4.0);
            ui.label(RichText::new("Waypoints (drag handles on canvas):").small());
            let mut remove_pt: Option<usize> = None;
            let len = path.points.len();
            for (pi, (px, py)) in path.points.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("#{}:", pi + 1));
                    if ui.add(egui::DragValue::new(px).range(0..=511)).changed() {
                        changed = true;
                    }
                    if ui.add(egui::DragValue::new(py).range(0..=127)).changed() {
                        changed = true;
                    }
                    if len > 1 && ui.small_button("×").clicked() {
                        remove_pt = Some(pi);
                    }
                });
            }
            if let Some(rm) = remove_pt {
                path.points.remove(rm);
                changed = true;
            }
            if ui.button("+ Add Waypoint").clicked() {
                let last = path.points.last().copied().unwrap_or((x, y));
                path.points.push((last.0 + 3, last.1));
                changed = true;
            }
        }

        if changed {
            self.history.push(snapshot);
            self.revalidate();
        }

        ui.add_space(10.0);
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Duplicate").clicked() {
                self.history.push(self.level.clone());
                let mut dup = self.level.entities[idx].clone();
                if let Some(x) = &mut dup.x {
                    *x += 2;
                }
                if let Some(p) = &mut dup.path {
                    for (px, _) in &mut p.points {
                        *px += 2;
                    }
                }
                self.level.entities.push(dup);
                self.selection = Some(Selection::Entity(self.level.entities.len() - 1));
                self.revalidate();
            }
            if ui
                .button(RichText::new("Delete").color(Color32::from_rgb(255, 130, 130)))
                .clicked()
            {
                self.delete_selected();
            }
        });
    }

    fn show_semisolid_inspector(&mut self, ui: &mut egui::Ui, idx: usize) {
        if idx >= self.level.semisolids.len() {
            self.selection = None;
            return;
        }
        ui.horizontal(|ui| {
            ui.heading("Semi-Solid Hill");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Close").clicked() {
                    self.selection = None;
                }
            });
        });
        ui.add_space(6.0);

        let snapshot = self.level.clone();
        let mut changed = false;
        let ss = &mut self.level.semisolids[idx];

        ui.horizontal(|ui| {
            ui.label("X:");
            changed |= ui
                .add(egui::DragValue::new(&mut ss.x).range(0..=511))
                .changed();
            ui.label("Y:");
            changed |= ui
                .add(egui::DragValue::new(&mut ss.y).range(0..=127))
                .changed();
        });
        ui.horizontal(|ui| {
            ui.label("W:");
            changed |= ui
                .add(egui::DragValue::new(&mut ss.w).range(1..=512))
                .changed();
            ui.label("H:");
            changed |= ui
                .add(egui::DragValue::new(&mut ss.h).range(1..=128))
                .changed();
        });
        ui.label(
            RichText::new("Tip: drag the corner handles on the canvas to resize.")
                .small()
                .color(Color32::from_rgb(160, 172, 194)),
        );

        ui.horizontal(|ui| {
            ui.label("Style:");
            egui::ComboBox::from_id_salt("ss_style")
                .selected_text(&ss.style)
                .show_ui(ui, |ui| {
                    for s in ["meadow", "moss", "timber"] {
                        if ui
                            .selectable_value(&mut ss.style, s.to_string(), s)
                            .changed()
                        {
                            changed = true;
                        }
                    }
                });
        });

        changed |= edit_semisolid_slope(ui, "Left slope", "ss_left", &mut ss.left_slope);
        changed |= edit_semisolid_slope(ui, "Right slope", "ss_right", &mut ss.right_slope);

        // Keep w & h valid for chosen slopes.
        let min_w = (ss.left_slope.width() + ss.right_slope.width()).max(1);
        let min_h = ss.left_slope.rise().max(ss.right_slope.rise()).max(1);
        if ss.w < min_w {
            ss.w = min_w;
        }
        if ss.h < min_h {
            ss.h = min_h;
        }

        if changed {
            self.history.push(snapshot);
            self.revalidate();
        }

        ui.add_space(10.0);
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Duplicate").clicked() {
                self.history.push(self.level.clone());
                let mut dup = self.level.semisolids[idx].clone();
                dup.x += 2;
                self.level.semisolids.push(dup);
                self.selection = Some(Selection::SemiSolid(self.level.semisolids.len() - 1));
                self.revalidate();
            }
            if ui
                .button(RichText::new("Delete").color(Color32::from_rgb(255, 130, 130)))
                .clicked()
            {
                self.delete_selected();
            }
        });
    }

    fn show_slope_inspector(&mut self, ui: &mut egui::Ui, idx: usize) {
        if idx >= self.level.slopes.len() {
            self.selection = None;
            return;
        }
        ui.horizontal(|ui| {
            ui.heading("Slope Ramp");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Close").clicked() {
                    self.selection = None;
                }
            });
        });
        ui.add_space(6.0);

        let snapshot = self.level.clone();
        let mut changed = false;
        let sr = &mut self.level.slopes[idx];

        ui.horizontal(|ui| {
            ui.label("X:");
            changed |= ui
                .add(egui::DragValue::new(&mut sr.x).range(0..=511))
                .changed();
            ui.label("Base Y:");
            changed |= ui
                .add(egui::DragValue::new(&mut sr.y).range(0..=127))
                .changed();
        });
        ui.horizontal(|ui| {
            ui.label("Rise:");
            changed |= ui
                .add(egui::DragValue::new(&mut sr.rise).range(1..=16))
                .changed();
        });
        ui.horizontal(|ui| {
            ui.label("Direction:");
            if ui.selectable_label(sr.dir == 1, "Up-Right (/)").clicked() {
                sr.dir = 1;
                changed = true;
            }
            if ui
                .selectable_label(sr.dir == -1, "Down-Right (\\)")
                .clicked()
            {
                sr.dir = -1;
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Grade:");
            if ui
                .selectable_label(sr.grade == SlopeGrade::Steep, "Steep 1:1")
                .clicked()
            {
                sr.grade = SlopeGrade::Steep;
                changed = true;
            }
            if ui
                .selectable_label(sr.grade == SlopeGrade::Gentle, "Gentle 2:1")
                .clicked()
            {
                sr.grade = SlopeGrade::Gentle;
                changed = true;
            }
        });
        changed |= ui.checkbox(&mut sr.fill, "Fill solid below ramp").changed();

        if changed {
            self.history.push(snapshot);
            self.revalidate();
        }

        ui.add_space(10.0);
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Duplicate").clicked() {
                self.history.push(self.level.clone());
                let mut dup = self.level.slopes[idx].clone();
                dup.x += 2;
                self.level.slopes.push(dup);
                self.selection = Some(Selection::Slope(self.level.slopes.len() - 1));
                self.revalidate();
            }
            if ui
                .button(RichText::new("Delete").color(Color32::from_rgb(255, 130, 130)))
                .clicked()
            {
                self.delete_selected();
            }
        });
    }

    fn show_status_bar(&self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(10, 4)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some((c, r)) = self.interaction.hover_tile {
                        ui.monospace(format!("Tile ({c:>3}, {r:>2})"));
                    } else {
                        ui.monospace("Tile (  -,  -)");
                    }
                    ui.separator();
                    ui.label(format!("Zoom {:.0}%", self.camera.zoom * 100.0));
                    ui.separator();
                    let active_brush = match &self.brush {
                        Brush::Cell(c) => c.label().to_string(),
                        Brush::Entity(k) => format!("Entity: {}", pretty_kind(k)),
                    };
                    ui.label(format!("{:?} · {active_brush}", self.tool));
                    ui.separator();

                    if let Some(err) = &self.validation_err {
                        ui.colored_label(Color32::from_rgb(255, 115, 115), format!("⚠ {err}"));
                    } else if let Some(msg) = &self.status_message {
                        ui.colored_label(Color32::from_rgb(175, 220, 255), msg);
                    } else {
                        ui.colored_label(
                            Color32::from_rgb(155, 165, 185),
                            "Scroll/Space: pan · Pinch/Ctrl+Scroll: zoom · Right-click: erase · Alt+Click: pick",
                        );
                    }
                });
            });
    }

    fn show_new_level_dialog(&mut self, ctx: &egui::Context) {
        if !self.new_dialog_open {
            return;
        }
        let mut open = self.new_dialog_open;
        let mut create = false;
        let mut cancel = false;
        egui::Window::new("New Level")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label("Level ID (filename without .ron):");
                ui.text_edit_singleline(&mut self.new_level_id);
                ui.add_space(4.0);
                ui.label("Display Name:");
                ui.text_edit_singleline(&mut self.new_level_name);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Create").clicked() {
                        create = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if create {
            let id = self.new_level_id.clone();
            let name = self.new_level_name.clone();
            self.create_new_level(id, name);
            self.new_dialog_open = false;
        } else {
            self.new_dialog_open = open && !cancel;
        }
    }
}

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
            self.monitor_size = Some(m);
        }
        self.handle_shortcuts(ctx);
        self.show_top_bar(ctx);
        self.show_palette_panel(ctx);
        self.show_inspector_panel(ctx);
        self.show_status_bar(ctx);
        self.show_new_level_dialog(ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                if !self.initial_fit_done {
                    self.initial_fit_done = true;
                    let avail = ui.available_size();
                    if avail.x > 64.0 && avail.y > 64.0 {
                        // Start zoomed in nicely around the player start area.
                        self.camera.reset_view(&self.level);
                        if self.level.width <= 40 {
                            self.camera.fit_level(avail, &self.level);
                        }
                    }
                }
                if let Some(art) = &self.art {
                    let result = show_canvas(
                        ui,
                        &mut self.level,
                        &self.defs,
                        art,
                        &mut self.camera,
                        self.tool,
                        &self.brush,
                        &mut self.selection,
                        &mut self.interaction,
                        self.show_grid,
                        self.show_screen_frame,
                    );
                    if let Some(snap) = result.push_undo {
                        self.history.push(snap);
                    }
                    if result.modified {
                        self.revalidate();
                    }
                    if let Some(picked) = result.picked_brush {
                        self.brush = picked;
                        self.tool = Tool::Paint;
                    }
                    if let Some(hint) = result.status_hint {
                        self.status_message = Some(hint);
                    }
                } else {
                    ui.centered_and_justified(|ui| {
                        let msg = self
                            .art_err
                            .as_deref()
                            .unwrap_or("Failed to load tilesets/sprites");
                        ui.colored_label(Color32::from_rgb(255, 110, 110), msg);
                    });
                }
            });
    }
}

impl Drop for EditorApp {
    fn drop(&mut self) {
        if let Some(mut child) = self.playtest_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn edit_semisolid_slope(
    ui: &mut egui::Ui,
    label: &str,
    id_salt: &str,
    slope: &mut SemiSolidSlope,
) -> bool {
    let mut changed = false;
    let (mut kind_idx, mut rise) = match *slope {
        SemiSolidSlope::None => (0, 2),
        SemiSolidSlope::Steep(r) => (1, r),
        SemiSolidSlope::Gentle(r) => (2, r),
    };
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(match kind_idx {
                1 => "Steep",
                2 => "Gentle",
                _ => "None",
            })
            .width(72.0)
            .show_ui(ui, |ui| {
                changed |= ui.selectable_value(&mut kind_idx, 0, "None").changed();
                changed |= ui.selectable_value(&mut kind_idx, 1, "Steep").changed();
                changed |= ui.selectable_value(&mut kind_idx, 2, "Gentle").changed();
            });
        if kind_idx != 0 {
            changed |= ui
                .add(egui::DragValue::new(&mut rise).range(1..=8))
                .changed();
        }
    });
    if changed {
        *slope = match kind_idx {
            1 => SemiSolidSlope::Steep(rise),
            2 => SemiSolidSlope::Gentle(rise),
            _ => SemiSolidSlope::None,
        };
    }
    changed
}

fn load_entity_defs(content_dir: &Path) -> BTreeMap<String, EntityDef> {
    let path = content_dir.join("entities.ron");
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| ron::from_str(&s).ok())
        .unwrap_or_default()
}

fn scan_files(dir: &Path, ext: &str) -> Vec<PathBuf> {
    scan_files_with_exts(dir, &[ext])
}

fn scan_files_with_exts(dir: &Path, exts: &[&str]) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|x| x.to_str())
                .is_some_and(|e| exts.iter().any(|allowed| e.eq_ignore_ascii_case(allowed)))
        })
        .collect();
    out.sort();
    out
}

fn load_initial_level(
    level_files: &[PathBuf],
    arg: Option<&str>,
) -> (EditorLevel, Option<PathBuf>, Option<String>) {
    let chosen = if let Some(req) = arg {
        let direct = PathBuf::from(req);
        if direct.exists() {
            Some(direct)
        } else {
            level_files
                .iter()
                .find(|p| {
                    p.file_stem().and_then(|s| s.to_str()) == Some(req)
                        || p.file_name().and_then(|s| s.to_str()) == Some(req)
                })
                .cloned()
        }
    } else {
        level_files.first().cloned()
    };

    if let Some(path) = chosen
        && let Ok(src) = std::fs::read_to_string(&path)
        && let Ok(lvl) = EditorLevel::from_ron_str(&src)
    {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        return (lvl, Some(path), Some(format!("Loaded {name}")));
    }
    (
        EditorLevel::new_blank("sandbox", "Sandbox"),
        None,
        Some("Started with a blank sandbox level".to_string()),
    )
}

fn playtest_scale(zoom: f32, monitor_size: Option<Vec2>) -> i32 {
    let max_fit = monitor_size
        .map(|m| {
            let sx = (m.x * 0.95) / SCREEN_W as f32;
            let sy = (m.y * 0.92) / SCREEN_H as f32;
            sx.min(sy).floor().clamp(1.0, 8.0) as i32
        })
        .unwrap_or(8);
    if !zoom.is_finite() || zoom <= 0.0 {
        return 3.min(max_fit);
    }
    (zoom.round() as i32).clamp(1, max_fit)
}

fn find_frontend_binary(repo_root: &Path) -> Option<PathBuf> {
    let cur = std::env::current_exe().ok();
    find_frontend_binary_with_exe(repo_root, cur.as_deref())
}

fn find_frontend_binary_with_exe(repo_root: &Path, current_exe: Option<&Path>) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        "superluna.exe"
    } else {
        "superluna"
    };
    let latest_source = latest_frontend_source_mtime(repo_root);
    let is_fresh = |candidate: &Path| -> bool {
        if !candidate.is_file() {
            return false;
        }
        let Some(src_mtime) = latest_source else {
            return true;
        };
        std::fs::metadata(candidate)
            .and_then(|m| m.modified())
            .is_ok_and(|bin_mtime| bin_mtime >= src_mtime)
    };

    if let Some(cur) = current_exe
        && let Some(dir) = cur.parent()
    {
        let sibling = dir.join(exe_name);
        if is_fresh(&sibling) {
            return Some(sibling);
        }
    }
    for sub in ["target/release", "target/debug"] {
        let candidate = repo_root.join(sub).join(exe_name);
        if is_fresh(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn latest_frontend_source_mtime(repo_root: &Path) -> Option<SystemTime> {
    if !repo_root.join("crates/frontend").is_dir() {
        return None;
    }
    let mut latest: Option<SystemTime> = None;
    record_mtime(&repo_root.join("Cargo.toml"), &mut latest);
    for rel in [
        "crates/frontend",
        "crates/core",
        "crates/script-api",
        "crates/script-rhai",
    ] {
        visit_source_mtimes(&repo_root.join(rel), &mut latest);
    }
    latest
}

fn record_mtime(path: &Path, latest: &mut Option<SystemTime>) {
    if let Ok(meta) = std::fs::metadata(path)
        && let Ok(mtime) = meta.modified()
    {
        *latest = Some(match *latest {
            Some(prev) => prev.max(mtime),
            None => mtime,
        });
    }
}

fn visit_source_mtimes(dir: &Path, latest: &mut Option<SystemTime>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if let Some(name) = path.file_name().and_then(|n| n.to_str())
            && (name.starts_with('.') || name == "target")
        {
            continue;
        }
        if path.is_dir() {
            visit_source_mtimes(&path, latest);
        } else {
            record_mtime(&path, latest);
        }
    }
}

fn sanitize_id(raw: &str) -> String {
    let mut out: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    while out.contains("--") {
        out = out.replace("--", "-");
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "untitled".to_string()
    } else {
        out
    }
}

fn pretty_kind(kind: &str) -> String {
    kind.split('_')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, FileTimes};
    use std::time::Duration;

    fn make_temp_workspace(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "superluna-editor-test-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("crates/frontend/src")).unwrap();
        fs::create_dir_all(dir.join("target/debug")).unwrap();
        fs::create_dir_all(dir.join("target/release")).unwrap();
        fs::write(dir.join("Cargo.toml"), "[workspace]\n").unwrap();
        fs::write(dir.join("crates/frontend/src/main.rs"), "fn main() {}\n").unwrap();
        dir
    }

    fn set_mtime(path: &Path, time: SystemTime) {
        let file = fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_times(FileTimes::new().set_modified(time)).unwrap();
    }

    #[test]
    fn find_frontend_binary_skips_stale_binaries() {
        let root = make_temp_workspace("stale");
        let exe_name = if cfg!(windows) {
            "superluna.exe"
        } else {
            "superluna"
        };
        let now = SystemTime::now();
        let older = now - Duration::from_secs(60);
        let newer = now + Duration::from_secs(60);

        let src = root.join("crates/frontend/src/main.rs");
        set_mtime(&root.join("Cargo.toml"), older);
        set_mtime(&src, now);

        let debug_bin = root.join("target/debug").join(exe_name);
        let release_bin = root.join("target/release").join(exe_name);
        let editor_exe = root.join("target/debug/superluna-editor");
        fs::write(&debug_bin, b"stale-debug").unwrap();
        fs::write(&release_bin, b"stale-release").unwrap();
        fs::write(&editor_exe, b"editor").unwrap();
        set_mtime(&debug_bin, older);
        set_mtime(&release_bin, older);

        // Both prebuilt binaries are older than crates/frontend/src/main.rs -> reject both.
        assert_eq!(
            find_frontend_binary_with_exe(&root, Some(&editor_exe)),
            None
        );

        // Once target/release/superluna is newer than sources, it is selected even if sibling is stale.
        set_mtime(&release_bin, newer);
        assert_eq!(
            find_frontend_binary_with_exe(&root, Some(&editor_exe)),
            Some(release_bin.clone())
        );

        // Once sibling target/debug/superluna is also fresh, sibling takes precedence.
        set_mtime(&debug_bin, newer);
        assert_eq!(
            find_frontend_binary_with_exe(&root, Some(&editor_exe)),
            Some(debug_bin)
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn find_frontend_binary_accepts_standalone_bundle_without_sources() {
        let root = std::env::temp_dir().join(format!(
            "superluna-editor-test-standalone-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        let exe_name = if cfg!(windows) {
            "superluna.exe"
        } else {
            "superluna"
        };
        let bin = root.join(exe_name);
        let editor_exe = root.join("superluna-editor");
        fs::write(&bin, b"standalone").unwrap();
        fs::write(&editor_exe, b"editor").unwrap();

        assert_eq!(
            find_frontend_binary_with_exe(&root, Some(&editor_exe)),
            Some(bin)
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn playtest_scale_matches_editor_zoom_and_clamps_to_monitor() {
        assert_eq!(playtest_scale(2.0, None), 2);
        assert_eq!(playtest_scale(2.5, None), 3);
        assert_eq!(playtest_scale(4.2, None), 4);
        assert_eq!(playtest_scale(0.5, None), 1);
        assert_eq!(playtest_scale(10.0, None), 8);
        // 1920x1080 monitor fits up to 4x (1024x896); 5x (1280x1120) overflows vertically.
        assert_eq!(playtest_scale(6.0, Some(Vec2::new(1920.0, 1080.0))), 4);
        assert_eq!(playtest_scale(3.0, Some(Vec2::new(1920.0, 1080.0))), 3);
        // 2560x1440 monitor fits 5x (1280x1120).
        assert_eq!(playtest_scale(5.0, Some(Vec2::new(2560.0, 1440.0))), 5);
    }
}
