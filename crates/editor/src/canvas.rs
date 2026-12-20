use crate::art::{EditorArt, draw_sub_rect, slope_tile_col, tile_src};
use crate::model::{EditorEntity, EditorLevel, GridCell};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::BTreeMap;
use superluna_core::{
    EntityDef, EntityPath, EntitySpawn, PathMode, SCREEN_H, SCREEN_W, SemiSolidCell,
    SemiSolidSlope, SlopeGrade, SlopeKind, TILE_PX, Tile,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Paint,
    RectFill,
    Erase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Brush {
    Cell(GridCell),
    Entity(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Entity(usize),
    Waypoint { entity: usize, point: usize },
    SemiSolid(usize),
    Slope(usize),
}

#[derive(Clone, Debug)]
pub struct Camera {
    /// World pixel at the top-left of the canvas viewport.
    pub pan: Vec2,
    /// Screen pixels per world pixel (1 tile = `TILE_PX * zoom` screen pixels).
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            pan: Vec2::new(-16.0, -16.0),
            zoom: 2.5,
        }
    }
}

impl Camera {
    pub fn world_to_screen(&self, canvas_min: Pos2, wx: f32, wy: f32) -> Pos2 {
        Pos2::new(
            canvas_min.x + (wx - self.pan.x) * self.zoom,
            canvas_min.y + (wy - self.pan.y) * self.zoom,
        )
    }

    pub fn screen_to_world(&self, canvas_min: Pos2, pos: Pos2) -> Vec2 {
        Vec2::new(
            (pos.x - canvas_min.x) / self.zoom + self.pan.x,
            (pos.y - canvas_min.y) / self.zoom + self.pan.y,
        )
    }

    pub fn tile_rect(&self, canvas_min: Pos2, col: i32, row: i32) -> Rect {
        let t = TILE_PX as f32;
        let min = self.world_to_screen(canvas_min, col as f32 * t, row as f32 * t);
        let max = self.world_to_screen(canvas_min, (col + 1) as f32 * t, (row + 1) as f32 * t);
        Rect::from_min_max(min, max)
    }

    pub fn world_rect(&self, canvas_min: Pos2, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let min = self.world_to_screen(canvas_min, x, y);
        let max = self.world_to_screen(canvas_min, x + w, y + h);
        Rect::from_min_max(min, max)
    }

    pub fn fit_level(&mut self, viewport: Vec2, level: &EditorLevel) {
        let lw = (level.width as f32) * TILE_PX as f32;
        let lh = (level.height as f32) * TILE_PX as f32;
        let zx = (viewport.x - 48.0).max(64.0) / lw.max(16.0);
        let zy = (viewport.y - 48.0).max(64.0) / lh.max(16.0);
        self.zoom = zx.min(zy).clamp(0.5, 4.0);
        let vis_w = viewport.x / self.zoom;
        let vis_h = viewport.y / self.zoom;
        self.pan = Vec2::new((lw - vis_w) * 0.5, (lh - vis_h) * 0.5);
    }

    pub fn reset_view(&mut self, level: &EditorLevel) {
        self.zoom = 2.5;
        let lh = (level.height as f32) * TILE_PX as f32;
        self.pan = Vec2::new(-16.0, (lh - 320.0).max(-16.0));
    }
}

/// Active pointer gesture state on the canvas.
#[derive(Clone, Debug, Default)]
pub struct CanvasInteraction {
    pub hover_tile: Option<(i32, i32)>,
    pub last_paint_tile: Option<(i32, i32)>,
    pub rect_start: Option<(i32, i32)>,
    pub rect_erase: bool,
    pub dragging_selection: Option<DragSelection>,
    pub stroke_snapshot_taken: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct DragSelection {
    pub selection: Selection,
    pub grab_offset: (i32, i32),
}

/// Inputs and callbacks emitted by a single canvas frame.
pub struct CanvasOutput {
    pub modified: bool,
    pub push_undo: Option<EditorLevel>,
    pub picked_brush: Option<Brush>,
    pub status_hint: Option<String>,
}

/// Resolved tile grid used purely for rendering (works even when the level has validation errors).
struct RenderTiles {
    width: i32,
    height: i32,
    tiles: Vec<Tile>,
}

impl RenderTiles {
    fn build(level: &EditorLevel) -> Self {
        let width = level.width as i32;
        let height = level.height as i32;
        let mut tiles = vec![Tile::Empty; level.width * level.height];
        for r in 0..level.height {
            for c in 0..level.width {
                tiles[r * level.width + c] = match level.grid[r * level.width + c] {
                    GridCell::Solid => Tile::Solid,
                    GridCell::Platform => Tile::Platform,
                    GridCell::SlopeUp => Tile::Slope(SlopeKind::SteepUp),
                    GridCell::SlopeDown => Tile::Slope(SlopeKind::SteepDown),
                    GridCell::Goal => Tile::Goal,
                    GridCell::SecretGoal => Tile::SecretGoal,
                    GridCell::Empty
                    | GridCell::PlayerStart
                    | GridCell::Coin
                    | GridCell::MoonCoin => Tile::Empty,
                };
            }
        }
        for sr in &level.slopes {
            if sr.rise <= 0 || (sr.dir != 1 && sr.dir != -1) {
                continue;
            }
            let mut set_tile = |c: i32, r: i32, t: Tile| {
                if c >= 0 && c < width && r >= 0 && r < height {
                    tiles[(r * width + c) as usize] = t;
                }
            };
            match (sr.grade, sr.dir) {
                (SlopeGrade::Steep, 1) => {
                    for k in 0..sr.rise {
                        let c = sr.x + k;
                        let r = sr.y - k;
                        set_tile(c, r, Tile::Slope(SlopeKind::SteepUp));
                        if sr.fill {
                            for fr in (r + 1)..=sr.y {
                                set_tile(c, fr, Tile::Solid);
                            }
                        }
                    }
                }
                (SlopeGrade::Steep, -1) => {
                    for k in 0..sr.rise {
                        let c = sr.x + k;
                        let r = sr.y - (sr.rise - 1) + k;
                        set_tile(c, r, Tile::Slope(SlopeKind::SteepDown));
                        if sr.fill {
                            for fr in (r + 1)..=sr.y {
                                set_tile(c, fr, Tile::Solid);
                            }
                        }
                    }
                }
                (SlopeGrade::Gentle, 1) => {
                    for k in 0..sr.rise {
                        let r = sr.y - k;
                        let c_lo = sr.x + k * 2;
                        let c_hi = c_lo + 1;
                        set_tile(c_lo, r, Tile::Slope(SlopeKind::GentleUpLow));
                        set_tile(c_hi, r, Tile::Slope(SlopeKind::GentleUpHigh));
                        if sr.fill {
                            for fr in (r + 1)..=sr.y {
                                set_tile(c_lo, fr, Tile::Solid);
                                set_tile(c_hi, fr, Tile::Solid);
                            }
                        }
                    }
                }
                (SlopeGrade::Gentle, -1) => {
                    for k in 0..sr.rise {
                        let r = sr.y - (sr.rise - 1) + k;
                        let c_hi = sr.x + k * 2;
                        let c_lo = c_hi + 1;
                        set_tile(c_hi, r, Tile::Slope(SlopeKind::GentleDownHigh));
                        set_tile(c_lo, r, Tile::Slope(SlopeKind::GentleDownLow));
                        if sr.fill {
                            for fr in (r + 1)..=sr.y {
                                set_tile(c_hi, fr, Tile::Solid);
                                set_tile(c_lo, fr, Tile::Solid);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Self {
            width,
            height,
            tiles,
        }
    }

    fn tile(&self, c: i32, r: i32) -> Tile {
        if c < 0 || r < 0 || c >= self.width || r >= self.height {
            return Tile::Empty;
        }
        self.tiles[(r * self.width + c) as usize]
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_canvas(
    ui: &mut egui::Ui,
    level: &mut EditorLevel,
    defs: &BTreeMap<String, EntityDef>,
    art: &EditorArt,
    camera: &mut Camera,
    tool: Tool,
    brush: &Brush,
    selection: &mut Option<Selection>,
    interaction: &mut CanvasInteraction,
    show_grid: bool,
    show_screen_frame: bool,
) -> CanvasOutput {
    let mut out = CanvasOutput {
        modified: false,
        push_undo: None,
        picked_brush: None,
        status_hint: None,
    };

    let avail = ui.available_size();
    let (response, painter) = ui.allocate_painter(avail, Sense::click_and_drag());
    let rect = response.rect;
    let painter = painter.with_clip_rect(rect);

    // Fill outer workspace background.
    painter.rect_filled(rect, 0.0, Color32::from_rgb(24, 27, 36));

    // Handle keyboard panning (WASD / Arrows) when no text edit has focus.
    if !ui.ctx().wants_keyboard_input() {
        let dt = ui.input(|i| i.unstable_dt).min(0.05);
        let speed = 360.0 / camera.zoom;
        let (left, right, up, down) = ui.input(|i| {
            (
                i.key_down(egui::Key::ArrowLeft) || i.key_down(egui::Key::A),
                i.key_down(egui::Key::ArrowRight) || i.key_down(egui::Key::D),
                i.key_down(egui::Key::ArrowUp) || i.key_down(egui::Key::W),
                i.key_down(egui::Key::ArrowDown) || i.key_down(egui::Key::S),
            )
        });
        if left {
            camera.pan.x -= speed * dt;
        }
        if right {
            camera.pan.x += speed * dt;
        }
        if up {
            camera.pan.y -= speed * dt;
        }
        if down {
            camera.pan.y += speed * dt;
        }
    }

    // Handle scroll zoom toward pointer.
    if response.hovered() {
        let scroll_delta = ui.input(|i| i.raw_scroll_delta);
        let zoom_delta = ui.input(|i| i.zoom_delta());
        let pointer_pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
        let factor = if (zoom_delta - 1.0).abs() > 0.001 {
            zoom_delta
        } else if scroll_delta.y.abs() > 0.01 {
            (1.0 + scroll_delta.y * 0.0022).clamp(0.7, 1.4)
        } else {
            1.0
        };
        if (factor - 1.0).abs() > 0.0005 {
            let before = camera.screen_to_world(rect.min, pointer_pos);
            camera.zoom = (camera.zoom * factor).clamp(0.5, 6.0);
            let after = camera.screen_to_world(rect.min, pointer_pos);
            camera.pan += before - after;
        }
    }

    // Middle-mouse drag or Space + primary drag pans the camera.
    let space_down = ui.input(|i| i.key_down(egui::Key::Space)) && !ui.ctx().wants_keyboard_input();
    let middle_drag = ui.input(|i| i.pointer.middle_down()) && response.dragged();
    let space_drag = space_down && response.dragged_by(egui::PointerButton::Primary);
    let is_panning = middle_drag || space_drag;
    if is_panning {
        let delta = ui.input(|i| i.pointer.delta());
        camera.pan -= delta / camera.zoom;
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if space_down && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }

    // Compute hovered tile.
    let pointer_pos = response
        .hover_pos()
        .or_else(|| response.interact_pointer_pos());
    let hover_tile = pointer_pos.map(|pos| {
        let w = camera.screen_to_world(rect.min, pos);
        (
            (w.x / TILE_PX as f32).floor() as i32,
            (w.y / TILE_PX as f32).floor() as i32,
        )
    });
    interaction.hover_tile = hover_tile;

    // Handle editing interactions (only when not panning).
    if !is_panning {
        handle_pointer_interactions(
            ui,
            &response,
            rect.min,
            level,
            defs,
            camera,
            tool,
            brush,
            selection,
            interaction,
            &mut out,
        );
    }

    // --- Render world ---
    let level_w_px = (level.width as f32) * TILE_PX as f32;
    let level_h_px = (level.height as f32) * TILE_PX as f32;
    let level_rect = camera.world_rect(rect.min, 0.0, 0.0, level_w_px, level_h_px);

    let theme = art.theme(level.theme);

    // 1. Sky backdrop inside level bounds.
    let sky_clip = painter.with_clip_rect(level_rect.intersect(rect));
    let sky_w = theme.sky.size_vec2().x;
    let tile_count_x = (level_w_px / sky_w).ceil().max(1.0) as i32;
    for i in 0..tile_count_x {
        let seg = camera.world_rect(rect.min, i as f32 * sky_w, 0.0, sky_w, level_h_px);
        sky_clip.image(
            theme.sky.id(),
            seg,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    // Visible tile range.
    let vis_min = camera.screen_to_world(rect.min, rect.min);
    let vis_max = camera.screen_to_world(rect.min, rect.max);
    let c0 = ((vis_min.x / TILE_PX as f32).floor() as i32 - 1).max(0);
    let r0 = ((vis_min.y / TILE_PX as f32).floor() as i32 - 1).max(0);
    let c1 = ((vis_max.x / TILE_PX as f32).ceil() as i32 + 1).min(level.width as i32 - 1);
    let r1 = ((vis_max.y / TILE_PX as f32).ceil() as i32 + 1).min(level.height as i32 - 1);

    // 2. Layered semi-solids.
    draw_semisolids(
        &painter, rect.min, level, theme, camera, c0, r0, c1, r1, *selection,
    );

    // 3. Autotiled terrain, platforms, slopes, goals.
    let rt = RenderTiles::build(level);
    draw_tiles(&painter, rect.min, &rt, theme, art, camera, c0, r0, c1, r1);

    // 4. Coins (grid + extra_coins).
    for r in r0..=r1 {
        for c in c0..=c1 {
            match level.get(c, r) {
                GridCell::Coin => draw_coin(&painter, rect.min, art, camera, c, r, false),
                GridCell::MoonCoin => draw_coin(&painter, rect.min, art, camera, c, r, true),
                _ => {}
            }
        }
    }
    for coin in &level.extra_coins {
        draw_coin(
            &painter,
            rect.min,
            art,
            camera,
            coin.x,
            coin.y,
            coin.kind == superluna_core::CoinKind::MoonCoin,
        );
    }

    // 5. Player start marker.
    for r in 0..level.height as i32 {
        for c in 0..level.width as i32 {
            if level.get(c, r) == GridCell::PlayerStart {
                draw_player_start(&painter, rect.min, art, camera, c, r);
            }
        }
    }

    // 6. Structured slope outlines when selected (or subtle marker in Select mode).
    for (idx, sr) in level.slopes.iter().enumerate() {
        let is_sel = *selection == Some(Selection::Slope(idx));
        if is_sel || tool == Tool::Select {
            let sw = match sr.grade {
                SlopeGrade::Steep => sr.rise,
                SlopeGrade::Gentle => sr.rise * 2,
            };
            let srect = camera.world_rect(
                rect.min,
                (sr.x * TILE_PX) as f32,
                ((sr.y - sr.rise + 1) * TILE_PX) as f32,
                (sw * TILE_PX) as f32,
                (sr.rise * TILE_PX) as f32,
            );
            let stroke = if is_sel {
                Stroke::new(2.5_f32, Color32::from_rgb(255, 224, 96))
            } else {
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 224, 96, 95))
            };
            painter.rect_stroke(srect, 0.0, stroke, StrokeKind::Inside);
        }
    }

    // 7. Entity movement paths (drawn behind entities).
    for (idx, ent) in level.entities.iter().enumerate() {
        if let Some(path) = &ent.path {
            let selected_ent = matches!(
                *selection,
                Some(Selection::Entity(i)) | Some(Selection::Waypoint { entity: i, .. }) if i == idx
            );
            draw_entity_path(
                &painter,
                rect.min,
                ent,
                path,
                defs,
                camera,
                selected_ent,
                *selection,
                idx,
            );
        }
    }

    // 8. Entities.
    for (idx, ent) in level.entities.iter().enumerate() {
        let selected = matches!(
            *selection,
            Some(Selection::Entity(i)) | Some(Selection::Waypoint { entity: i, .. }) if i == idx
        );
        draw_entity(&painter, rect.min, ent, defs, art, camera, selected);
    }

    // 9. Tile grid overlay.
    if show_grid && camera.zoom >= 0.85 {
        let grid_color = Color32::from_rgba_unmultiplied(255, 255, 255, 28);
        let major_color = Color32::from_rgba_unmultiplied(255, 255, 255, 58);
        for c in c0..=(c1 + 1).min(level.width as i32) {
            let x = camera
                .world_to_screen(rect.min, (c * TILE_PX) as f32, 0.0)
                .x;
            let color = if c % 16 == 0 { major_color } else { grid_color };
            painter.line_segment(
                [
                    Pos2::new(x, level_rect.min.y),
                    Pos2::new(x, level_rect.max.y),
                ],
                Stroke::new(1.0_f32, color),
            );
        }
        for r in r0..=(r1 + 1).min(level.height as i32) {
            let y = camera
                .world_to_screen(rect.min, 0.0, (r * TILE_PX) as f32)
                .y;
            let color = if r % 14 == 0 { major_color } else { grid_color };
            painter.line_segment(
                [
                    Pos2::new(level_rect.min.x, y),
                    Pos2::new(level_rect.max.x, y),
                ],
                Stroke::new(1.0_f32, color),
            );
        }
    }

    // 10. Level boundary border.
    painter.rect_stroke(
        level_rect,
        0.0,
        Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(220, 230, 255, 160)),
        StrokeKind::Outside,
    );

    // 11. Optional 256×224 SNES viewport guide centered on hovered tile (or screen center).
    if show_screen_frame {
        let anchor_world = hover_tile
            .map(|(c, r)| {
                Vec2::new(
                    (c as f32 + 0.5) * TILE_PX as f32,
                    (r as f32 + 0.5) * TILE_PX as f32,
                )
            })
            .unwrap_or_else(|| camera.screen_to_world(rect.min, rect.center()));
        let fx = (anchor_world.x - SCREEN_W as f32 * 0.5)
            .clamp(0.0, (level_w_px - SCREEN_W as f32).max(0.0));
        let fy = (anchor_world.y - SCREEN_H as f32 * 0.5)
            .clamp(0.0, (level_h_px - SCREEN_H as f32).max(0.0));
        let frame_rect = camera.world_rect(rect.min, fx, fy, SCREEN_W as f32, SCREEN_H as f32);
        painter.rect_stroke(
            frame_rect,
            0.0,
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(120, 220, 255, 180)),
            StrokeKind::Inside,
        );
        painter.text(
            frame_rect.min + Vec2::new(6.0, 4.0),
            egui::Align2::LEFT_TOP,
            "256x224 screen",
            FontId::monospace(11.0),
            Color32::from_rgba_unmultiplied(170, 235, 255, 210),
        );
    }

    // 12. Active RectFill drag preview or hover brush cursor.
    if let (Some((sc, sr)), Some((ec, er))) = (interaction.rect_start, hover_tile) {
        let min_c = sc.min(ec).clamp(0, level.width as i32 - 1);
        let max_c = sc.max(ec).clamp(0, level.width as i32 - 1);
        let min_r = sr.min(er).clamp(0, level.height as i32 - 1);
        let max_r = sr.max(er).clamp(0, level.height as i32 - 1);
        let pr = camera.world_rect(
            rect.min,
            (min_c * TILE_PX) as f32,
            (min_r * TILE_PX) as f32,
            ((max_c - min_c + 1) * TILE_PX) as f32,
            ((max_r - min_r + 1) * TILE_PX) as f32,
        );
        let (fill, stroke) = if interaction.rect_erase {
            (
                Color32::from_rgba_unmultiplied(240, 80, 80, 60),
                Color32::from_rgb(255, 120, 120),
            )
        } else {
            (
                Color32::from_rgba_unmultiplied(110, 210, 255, 55),
                Color32::from_rgb(130, 225, 255),
            )
        };
        painter.rect_filled(pr, 0.0, fill);
        painter.rect_stroke(pr, 0.0, Stroke::new(2.0_f32, stroke), StrokeKind::Inside);
        painter.text(
            pr.min + Vec2::new(4.0, 4.0),
            egui::Align2::LEFT_TOP,
            format!("{}x{}", max_c - min_c + 1, max_r - min_r + 1),
            FontId::monospace(12.0),
            Color32::WHITE,
        );
    } else if let Some((hc, hr)) = hover_tile
        && level.in_bounds(hc, hr)
        && response.hovered()
        && !is_panning
    {
        let tile_r = camera.tile_rect(rect.min, hc, hr);
        let border = match tool {
            Tool::Erase => Color32::from_rgb(255, 110, 110),
            Tool::Select => Color32::from_rgb(255, 225, 110),
            Tool::Paint | Tool::RectFill => Color32::from_rgb(120, 230, 255),
        };
        painter.rect_stroke(
            tile_r,
            0.0,
            Stroke::new(2.0_f32, border),
            StrokeKind::Inside,
        );
    }

    out
}

#[allow(clippy::too_many_arguments)]
fn handle_pointer_interactions(
    ui: &egui::Ui,
    response: &egui::Response,
    canvas_min: Pos2,
    level: &mut EditorLevel,
    defs: &BTreeMap<String, EntityDef>,
    camera: &Camera,
    tool: Tool,
    brush: &Brush,
    selection: &mut Option<Selection>,
    interaction: &mut CanvasInteraction,
    out: &mut CanvasOutput,
) {
    let pointer_pos = response
        .interact_pointer_pos()
        .or_else(|| response.hover_pos());
    let alt_down = ui.input(|i| i.modifiers.alt);
    let primary_down = ui.input(|i| i.pointer.primary_down());
    let secondary_down = ui.input(|i| i.pointer.secondary_down());
    let primary_pressed = response.clicked_by(egui::PointerButton::Primary)
        || (response.drag_started_by(egui::PointerButton::Primary));
    let secondary_pressed = response.clicked_by(egui::PointerButton::Secondary)
        || (response.drag_started_by(egui::PointerButton::Secondary));

    let Some(pos) = pointer_pos else {
        return;
    };
    let wpos = camera.screen_to_world(canvas_min, pos);
    let tile = (
        (wpos.x / TILE_PX as f32).floor() as i32,
        (wpos.y / TILE_PX as f32).floor() as i32,
    );

    // Alt+Click anywhere acts as an eyedropper.
    if alt_down && primary_pressed {
        if let Some(idx) = hit_test_entity(level, defs, wpos) {
            out.picked_brush = Some(Brush::Entity(level.entities[idx].kind.clone()));
            out.status_hint = Some(format!("Picked entity: {}", level.entities[idx].kind));
        } else if level.in_bounds(tile.0, tile.1) {
            let cell = level.get(tile.0, tile.1);
            if cell != GridCell::Empty {
                out.picked_brush = Some(Brush::Cell(cell));
                out.status_hint = Some(format!("Picked tile: {}", cell.label()));
            }
        }
        return;
    }

    // Reset stroke state once neither mouse button is held.
    if !primary_down && !secondary_down {
        interaction.last_paint_tile = None;
        interaction.stroke_snapshot_taken = false;
        interaction.dragging_selection = None;
    }

    match tool {
        Tool::Select => {
            if primary_pressed {
                // Hit-test order: selected entity's waypoints -> entities -> slopes -> semisolids.
                let hit = hit_test_waypoint(level, defs, *selection, wpos)
                    .or_else(|| hit_test_entity(level, defs, wpos).map(Selection::Entity))
                    .or_else(|| hit_test_slope(level, tile).map(Selection::Slope))
                    .or_else(|| hit_test_semisolid(level, tile).map(Selection::SemiSolid));
                *selection = hit;
                if let Some(sel) = hit {
                    let anchor = selection_anchor(level, sel);
                    interaction.dragging_selection = Some(DragSelection {
                        selection: sel,
                        grab_offset: (tile.0 - anchor.0, tile.1 - anchor.1),
                    });
                    interaction.stroke_snapshot_taken = false;
                }
            }
            if response.dragged_by(egui::PointerButton::Primary)
                && let Some(drag) = interaction.dragging_selection
            {
                let target = (tile.0 - drag.grab_offset.0, tile.1 - drag.grab_offset.1);
                let cur = selection_anchor(level, drag.selection);
                if target != cur {
                    if !interaction.stroke_snapshot_taken {
                        out.push_undo = Some(level.clone());
                        interaction.stroke_snapshot_taken = true;
                    }
                    move_selection(level, drag.selection, target);
                    out.modified = true;
                }
            }
            if secondary_pressed {
                // Right-click in Select mode clears selection.
                *selection = None;
            }
        }

        Tool::Paint => {
            // Right-click/drag always quick-erases in Paint mode.
            if secondary_pressed
                || (secondary_down && response.dragged_by(egui::PointerButton::Secondary))
            {
                let snap = if !interaction.stroke_snapshot_taken {
                    Some(level.clone())
                } else {
                    None
                };
                if erase_at(level, defs, tile, wpos, selection) {
                    if let Some(s) = snap {
                        out.push_undo = Some(s);
                        interaction.stroke_snapshot_taken = true;
                    }
                    out.modified = true;
                }
                return;
            }

            match brush {
                Brush::Cell(cell) => {
                    if primary_pressed
                        || (primary_down && response.dragged_by(egui::PointerButton::Primary))
                    {
                        let from = interaction.last_paint_tile.unwrap_or(tile);
                        let snap = if !interaction.stroke_snapshot_taken {
                            Some(level.clone())
                        } else {
                            None
                        };
                        let mut changed = false;
                        for (c, r) in bresenham_tiles(from, tile) {
                            if level.set(c, r, *cell) {
                                changed = true;
                            }
                        }
                        if changed {
                            if let Some(s) = snap {
                                out.push_undo = Some(s);
                                interaction.stroke_snapshot_taken = true;
                            }
                            out.modified = true;
                        }
                        interaction.last_paint_tile = Some(tile);
                    }
                }
                Brush::Entity(kind) => {
                    if primary_pressed && level.in_bounds(tile.0, tile.1) {
                        out.push_undo = Some(level.clone());
                        let spawn = make_default_entity_spawn(kind, tile.0, tile.1, level);
                        let in_grid = spawn.path.is_none()
                            && spawn.width_tiles.is_none()
                            && level.legend.values().any(|k| k == kind);
                        level.entities.push(EditorEntity { spawn, in_grid });
                        *selection = Some(Selection::Entity(level.entities.len() - 1));
                        out.modified = true;
                        out.status_hint =
                            Some(format!("Placed {kind} at ({}, {})", tile.0, tile.1));
                    }
                }
            }
        }

        Tool::RectFill => {
            if primary_pressed {
                interaction.rect_start = Some(tile);
                interaction.rect_erase = false;
            } else if secondary_pressed {
                interaction.rect_start = Some(tile);
                interaction.rect_erase = true;
            }
            if interaction.rect_start.is_some()
                && (response.drag_stopped()
                    || response.clicked_by(egui::PointerButton::Primary)
                    || response.clicked_by(egui::PointerButton::Secondary))
                && let Some((sc, sr)) = interaction.rect_start.take()
            {
                let min_c = sc.min(tile.0).clamp(0, level.width as i32 - 1);
                let max_c = sc.max(tile.0).clamp(0, level.width as i32 - 1);
                let min_r = sr.min(tile.1).clamp(0, level.height as i32 - 1);
                let max_r = sr.max(tile.1).clamp(0, level.height as i32 - 1);
                let fill_cell = if interaction.rect_erase {
                    GridCell::Empty
                } else if let Brush::Cell(cell) = brush {
                    *cell
                } else {
                    GridCell::Solid
                };
                let snapshot = level.clone();
                let mut changed = false;
                for r in min_r..=max_r {
                    for c in min_c..=max_c {
                        if level.set(c, r, fill_cell) {
                            changed = true;
                        }
                    }
                }
                if changed {
                    out.push_undo = Some(snapshot);
                    out.modified = true;
                }
            }
        }

        Tool::Erase => {
            if primary_pressed
                || (primary_down && response.dragged_by(egui::PointerButton::Primary))
                || secondary_pressed
                || (secondary_down && response.dragged_by(egui::PointerButton::Secondary))
            {
                let from = interaction.last_paint_tile.unwrap_or(tile);
                let snap = if !interaction.stroke_snapshot_taken {
                    Some(level.clone())
                } else {
                    None
                };
                let mut changed = false;
                for (c, r) in bresenham_tiles(from, tile) {
                    let wp = Vec2::new(
                        (c as f32 + 0.5) * TILE_PX as f32,
                        (r as f32 + 0.5) * TILE_PX as f32,
                    );
                    if erase_at(level, defs, (c, r), wp, selection) {
                        changed = true;
                    }
                }
                if changed {
                    if let Some(s) = snap {
                        out.push_undo = Some(s);
                        interaction.stroke_snapshot_taken = true;
                    }
                    out.modified = true;
                }
                interaction.last_paint_tile = Some(tile);
            }
        }
    }
}

fn erase_at(
    level: &mut EditorLevel,
    defs: &BTreeMap<String, EntityDef>,
    tile: (i32, i32),
    wpos: Vec2,
    selection: &mut Option<Selection>,
) -> bool {
    if let Some(idx) = hit_test_entity(level, defs, wpos) {
        level.entities.remove(idx);
        *selection = None;
        return true;
    }
    level.set(tile.0, tile.1, GridCell::Empty)
}

fn make_default_entity_spawn(kind: &str, col: i32, row: i32, level: &EditorLevel) -> EntitySpawn {
    let end_col = (col + 4).min(level.width as i32 - 2).max(col + 1);
    match kind {
        "moving_platform" => EntitySpawn {
            kind: kind.to_string(),
            x: None,
            y: None,
            width_tiles: Some(3),
            path: Some(EntityPath {
                points: vec![(col, row), (end_col, row)],
                mode: PathMode::PingPong,
                speed: Some(112),
                pause_frames: 14,
                phase_px: 0,
                smooth: false,
                track: true,
            }),
            vars: BTreeMap::new(),
        },
        "bird" => EntitySpawn {
            kind: kind.to_string(),
            x: None,
            y: None,
            width_tiles: None,
            path: Some(EntityPath {
                points: vec![(col, row), ((col + 6).min(level.width as i32 - 2), row)],
                mode: PathMode::PingPong,
                speed: Some(144),
                pause_frames: 12,
                phase_px: 0,
                smooth: false,
                track: false,
            }),
            vars: BTreeMap::new(),
        },
        _ => EntitySpawn {
            kind: kind.to_string(),
            x: Some(col),
            y: Some(row),
            width_tiles: None,
            path: None,
            vars: BTreeMap::new(),
        },
    }
}

fn bresenham_tiles(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let (mut x0, mut y0) = a;
    let (x1, y1) = b;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        out.push((x0, y0));
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
    out
}

fn entity_world_rect(ent: &EntitySpawn, defs: &BTreeMap<String, EntityDef>) -> Rect {
    let (col, row) = EditorLevel::entity_pos(ent);
    let def = defs.get(&ent.kind);
    let w_px = ent
        .width_tiles
        .map(|t| t * TILE_PX)
        .unwrap_or_else(|| def.map(|d| d.w).unwrap_or(16));
    let h_px = def.map(|d| d.h).unwrap_or(16);
    let is_platform = def.is_some_and(|d| d.platform);
    let x = col * TILE_PX + (TILE_PX - w_px) / 2;
    let y = if is_platform {
        row * TILE_PX
    } else {
        (row + 1) * TILE_PX - h_px
    };
    Rect::from_min_size(
        Pos2::new(x as f32, y as f32),
        Vec2::new(w_px.max(12) as f32, h_px.max(10) as f32),
    )
}

fn hit_test_waypoint(
    level: &EditorLevel,
    defs: &BTreeMap<String, EntityDef>,
    selection: Option<Selection>,
    wpos: Vec2,
) -> Option<Selection> {
    let selected_ent = match selection {
        Some(Selection::Entity(i)) | Some(Selection::Waypoint { entity: i, .. }) => Some(i),
        _ => None,
    }?;
    let ent = level.entities.get(selected_ent)?;
    let path = ent.path.as_ref()?;
    let def = defs.get(&ent.kind);
    let is_platform = def.is_some_and(|d| d.platform);
    let h_px = def.map(|d| d.h).unwrap_or(16);
    for (pi, &(c, r)) in path.points.iter().enumerate() {
        let cx = (c * TILE_PX + TILE_PX / 2) as f32;
        let cy = if is_platform {
            (r * TILE_PX + h_px / 2) as f32
        } else {
            ((r + 1) * TILE_PX - h_px / 2) as f32
        };
        if (wpos.x - cx).abs() <= 9.0 && (wpos.y - cy).abs() <= 9.0 {
            return Some(Selection::Waypoint {
                entity: selected_ent,
                point: pi,
            });
        }
    }
    None
}

fn hit_test_entity(
    level: &EditorLevel,
    defs: &BTreeMap<String, EntityDef>,
    wpos: Vec2,
) -> Option<usize> {
    let pt = Pos2::new(wpos.x, wpos.y);
    for (idx, ent) in level.entities.iter().enumerate().rev() {
        let r = entity_world_rect(ent, defs).expand(3.0);
        if r.contains(pt) {
            return Some(idx);
        }
    }
    None
}

fn hit_test_slope(level: &EditorLevel, tile: (i32, i32)) -> Option<usize> {
    for (idx, sr) in level.slopes.iter().enumerate().rev() {
        let sw = match sr.grade {
            SlopeGrade::Steep => sr.rise,
            SlopeGrade::Gentle => sr.rise * 2,
        };
        if tile.0 >= sr.x && tile.0 < sr.x + sw && tile.1 <= sr.y && tile.1 > sr.y - sr.rise {
            return Some(idx);
        }
    }
    None
}

fn hit_test_semisolid(level: &EditorLevel, tile: (i32, i32)) -> Option<usize> {
    for (idx, ss) in level.semisolids.iter().enumerate().rev() {
        if ss.cell_at(tile.0, tile.1) != SemiSolidCell::Empty {
            return Some(idx);
        }
    }
    None
}

fn selection_anchor(level: &EditorLevel, sel: Selection) -> (i32, i32) {
    match sel {
        Selection::Entity(i) => level
            .entities
            .get(i)
            .map(|e| EditorLevel::entity_pos(e))
            .unwrap_or((0, 0)),
        Selection::Waypoint { entity, point } => level
            .entities
            .get(entity)
            .and_then(|e| e.path.as_ref())
            .and_then(|p| p.points.get(point).copied())
            .unwrap_or((0, 0)),
        Selection::SemiSolid(i) => level
            .semisolids
            .get(i)
            .map(|s| (s.x, s.y))
            .unwrap_or((0, 0)),
        Selection::Slope(i) => level.slopes.get(i).map(|s| (s.x, s.y)).unwrap_or((0, 0)),
    }
}

fn move_selection(level: &mut EditorLevel, sel: Selection, target: (i32, i32)) {
    let max_c = (level.width as i32 - 1).max(0);
    let max_r = (level.height as i32 - 1).max(0);
    let tx = target.0.clamp(0, max_c);
    let ty = target.1.clamp(0, max_r);
    match sel {
        Selection::Entity(i) => {
            if let Some(ent) = level.entities.get_mut(i) {
                let (old_x, old_y) = EditorLevel::entity_pos(ent);
                let dx = tx - old_x;
                let dy = ty - old_y;
                if ent.x.is_some() || ent.path.is_none() {
                    ent.x = Some(tx);
                }
                if ent.y.is_some() || ent.path.is_none() {
                    ent.y = Some(ty);
                }
                if let Some(path) = &mut ent.path {
                    for (px, py) in &mut path.points {
                        *px += dx;
                        *py += dy;
                    }
                }
            }
        }
        Selection::Waypoint { entity, point } => {
            if let Some(ent) = level.entities.get_mut(entity)
                && let Some(path) = &mut ent.path
                && let Some(pt) = path.points.get_mut(point)
            {
                *pt = (tx, ty);
                if point == 0 && ent.x.is_some() && ent.y.is_some() {
                    ent.x = Some(tx);
                    ent.y = Some(ty);
                }
            }
        }
        Selection::SemiSolid(i) => {
            if let Some(ss) = level.semisolids.get_mut(i) {
                ss.x = tx;
                ss.y = ty;
            }
        }
        Selection::Slope(i) => {
            if let Some(sr) = level.slopes.get_mut(i) {
                sr.x = tx;
                sr.y = ty;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_semisolids(
    painter: &egui::Painter,
    canvas_min: Pos2,
    level: &EditorLevel,
    theme: &crate::art::ThemeTextures,
    camera: &Camera,
    c0: i32,
    r0: i32,
    c1: i32,
    r1: i32,
    selection: Option<Selection>,
) {
    for (idx, ss) in level.semisolids.iter().enumerate() {
        let (row_base, slope_row) = match ss.style.as_str() {
            "moss" => (2, 4),
            "timber" => (4, 6),
            _ => (0, 2),
        };
        let min_c = ss.x.max(c0);
        let max_c = (ss.x + ss.w - 1).min(c1);
        let min_r = ss.y.max(r0);
        let max_r = (ss.y + ss.h - 1).min(r1);
        let left_sloped = ss.left_slope != SemiSolidSlope::None;
        let right_sloped = ss.right_slope != SemiSolidSlope::None;
        if min_c <= max_c && min_r <= max_r {
            for r in min_r..=max_r {
                for c in min_c..=max_c {
                    let dest = camera.tile_rect(canvas_min, c, r);
                    match ss.cell_at(c, r) {
                        SemiSolidCell::Empty => {}
                        SemiSolidCell::Slope(kind) => {
                            draw_sub_rect(
                                painter,
                                &theme.slopes,
                                tile_src(slope_tile_col(kind), slope_row),
                                dest,
                                Color32::WHITE,
                            );
                        }
                        SemiSolidCell::FlatTop => {
                            let left_edge = c == ss.x && !left_sloped;
                            let right_edge = c == ss.x + ss.w - 1 && !right_sloped;
                            let tx = match (left_edge, right_edge) {
                                (true, true) => 4,
                                (true, false) => 0,
                                (false, true) => 3,
                                (false, false) => 1 + (c - ss.x).rem_euclid(2),
                            };
                            draw_sub_rect(
                                painter,
                                &theme.semisolids,
                                tile_src(tx, row_base),
                                dest,
                                Color32::WHITE,
                            );
                        }
                        SemiSolidCell::Body => {
                            let tx = if ss.w == 1 {
                                4
                            } else if c == ss.x {
                                0
                            } else if c == ss.x + ss.w - 1 {
                                3
                            } else {
                                1 + (c - ss.x).rem_euclid(2)
                            };
                            draw_sub_rect(
                                painter,
                                &theme.semisolids,
                                tile_src(tx, row_base + 1),
                                dest,
                                Color32::WHITE,
                            );
                            if let SemiSolidCell::Slope(kind) = ss.cell_at(c, r - 1) {
                                draw_sub_rect(
                                    painter,
                                    &theme.slopes,
                                    tile_src(slope_tile_col(kind), slope_row + 1),
                                    dest,
                                    Color32::WHITE,
                                );
                            }
                        }
                    }
                }
            }
        }
        if selection == Some(Selection::SemiSolid(idx)) {
            let outline = camera.world_rect(
                canvas_min,
                (ss.x * TILE_PX) as f32,
                (ss.y * TILE_PX) as f32,
                (ss.w * TILE_PX) as f32,
                (ss.h * TILE_PX) as f32,
            );
            painter.rect_stroke(
                outline,
                0.0,
                Stroke::new(2.5_f32, Color32::from_rgb(255, 224, 96)),
                StrokeKind::Inside,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tiles(
    painter: &egui::Painter,
    canvas_min: Pos2,
    rt: &RenderTiles,
    theme: &crate::art::ThemeTextures,
    art: &EditorArt,
    camera: &Camera,
    c0: i32,
    r0: i32,
    c1: i32,
    r1: i32,
) {
    for r in r0..=r1 {
        for c in c0..=c1 {
            let dest = camera.tile_rect(canvas_min, c, r);
            match rt.tile(c, r) {
                Tile::Empty => {}
                Tile::Solid => {
                    let above = rt.tile(c, r - 1);
                    let top_open = !matches!(above, Tile::Solid | Tile::Slope(_));
                    let left_tile = rt.tile(c - 1, r);
                    let right_tile = rt.tile(c + 1, r);
                    let left_open = c > 0
                        && !matches!(left_tile, Tile::Solid)
                        && !matches!(left_tile, Tile::Slope(k) if k.crests_right());
                    let right_open = c + 1 < rt.width
                        && !matches!(right_tile, Tile::Solid)
                        && !matches!(right_tile, Tile::Slope(k) if k.crests_left());
                    if top_open {
                        let tx = match (left_open, right_open) {
                            (true, true) => 4,
                            (true, false) => 0,
                            (false, true) => 3,
                            (false, false) => 1 + c.rem_euclid(2),
                        };
                        draw_sub_rect(painter, &theme.tiles, tile_src(tx, 0), dest, Color32::WHITE);
                        if rt.tile(c, r - 1) == Tile::Empty && (c * 5 + r * 3).rem_euclid(3) == 0 {
                            let deco = 5 + (c * 7 + r).rem_euclid(3);
                            let above_dest = camera.tile_rect(canvas_min, c, r - 1);
                            draw_sub_rect(
                                painter,
                                &theme.tiles,
                                tile_src(deco, 0),
                                above_dest,
                                Color32::WHITE,
                            );
                        }
                    } else if r >= rt.height - 1 {
                        draw_sub_rect(
                            painter,
                            &theme.tiles,
                            tile_src(4 + c.rem_euclid(2), 1),
                            dest,
                            Color32::WHITE,
                        );
                    } else {
                        let parity = (c + r).rem_euclid(2) == 0;
                        let tx = if left_open {
                            if parity { 0 } else { 6 }
                        } else if right_open {
                            if parity { 3 } else { 7 }
                        } else if parity {
                            1
                        } else {
                            2
                        };
                        draw_sub_rect(painter, &theme.tiles, tile_src(tx, 1), dest, Color32::WHITE);
                    }
                    if let Tile::Slope(kind) = above {
                        draw_sub_rect(
                            painter,
                            &theme.slopes,
                            tile_src(slope_tile_col(kind), 1),
                            dest,
                            Color32::WHITE,
                        );
                    }
                }
                Tile::Platform => {
                    let left_open = rt.tile(c - 1, r) != Tile::Platform;
                    let right_open = rt.tile(c + 1, r) != Tile::Platform;
                    let tx = match (left_open, right_open) {
                        (true, true) => 4,
                        (true, false) => 0,
                        (false, true) => 3,
                        (false, false) => 1 + c.rem_euclid(2),
                    };
                    draw_sub_rect(painter, &theme.tiles, tile_src(tx, 2), dest, Color32::WHITE);
                    if (c + r).rem_euclid(2) == 0 {
                        let ivy = 5 + (c * 3 + r).rem_euclid(3);
                        let ivy_dest = camera.world_rect(
                            canvas_min,
                            (c * TILE_PX) as f32,
                            (r * TILE_PX) as f32 + 10.0,
                            TILE_PX as f32,
                            TILE_PX as f32,
                        );
                        draw_sub_rect(
                            painter,
                            &theme.tiles,
                            tile_src(ivy, 2),
                            ivy_dest,
                            Color32::WHITE,
                        );
                    }
                }
                Tile::Slope(kind) => {
                    draw_sub_rect(
                        painter,
                        &theme.slopes,
                        tile_src(slope_tile_col(kind), 0),
                        dest,
                        Color32::WHITE,
                    );
                }
                Tile::Goal => {
                    let top_of_goal = rt.tile(c, r - 1) != Tile::Goal;
                    let bottom_of_goal = rt.tile(c, r + 1) != Tile::Goal;
                    if top_of_goal {
                        draw_sub_rect(painter, &theme.tiles, tile_src(3, 3), dest, Color32::WHITE);
                        let bell_dest = camera.tile_rect(canvas_min, c - 1, r);
                        draw_sub_rect(
                            painter,
                            &theme.tiles,
                            tile_src(2, 3),
                            bell_dest,
                            Color32::WHITE,
                        );
                        let moon_dest = camera.tile_rect(canvas_min, c - 1, r + 1);
                        draw_sub_rect(
                            painter,
                            &theme.tiles,
                            tile_src(4, 3),
                            moon_dest,
                            Color32::WHITE,
                        );
                    } else if bottom_of_goal {
                        draw_sub_rect(painter, &theme.tiles, tile_src(0, 3), dest, Color32::WHITE);
                    } else {
                        draw_sub_rect(painter, &theme.tiles, tile_src(1, 3), dest, Color32::WHITE);
                    }
                }
                Tile::SecretGoal => {
                    let top_of_shrine = rt.tile(c, r - 1) != Tile::SecretGoal;
                    let bottom_of_shrine = rt.tile(c, r + 1) != Tile::SecretGoal;
                    let tx = if top_of_shrine {
                        2
                    } else if bottom_of_shrine {
                        0
                    } else {
                        1
                    };
                    draw_sub_rect(
                        painter,
                        &art.overworld,
                        tile_src(tx, 3),
                        dest,
                        Color32::WHITE,
                    );
                }
            }
        }
    }
}

fn draw_coin(
    painter: &egui::Painter,
    canvas_min: Pos2,
    art: &EditorArt,
    camera: &Camera,
    col: i32,
    row: i32,
    moon: bool,
) {
    if moon {
        let dest = camera.world_rect(
            canvas_min,
            (col * TILE_PX - 4) as f32,
            ((row + 1) * TILE_PX - 28) as f32,
            24.0,
            28.0,
        );
        draw_sub_rect(
            painter,
            &art.coins,
            Rect::from_min_size(Pos2::new(0.0, 16.0), Vec2::new(24.0, 28.0)),
            dest,
            Color32::WHITE,
        );
    } else {
        let dest = camera.tile_rect(canvas_min, col, row);
        draw_sub_rect(
            painter,
            &art.coins,
            Rect::from_min_size(Pos2::ZERO, Vec2::new(16.0, 16.0)),
            dest,
            Color32::WHITE,
        );
    }
}

fn draw_player_start(
    painter: &egui::Painter,
    canvas_min: Pos2,
    art: &EditorArt,
    camera: &Camera,
    col: i32,
    row: i32,
) {
    // Feet sit at bottom of tile (row+1)*16; fox hitbox is 12x25, sprite is 24x28 drawn at x-6, y-3.
    let wx = (col * TILE_PX + (TILE_PX - 12) / 2 - 6) as f32;
    let wy = ((row + 1) * TILE_PX - 25 - 3) as f32;
    let dest = camera.world_rect(canvas_min, wx, wy, 24.0, 28.0);
    draw_sub_rect(
        painter,
        &art.fox,
        Rect::from_min_size(Pos2::ZERO, Vec2::new(24.0, 28.0)),
        dest,
        Color32::WHITE,
    );
    let badge = camera.tile_rect(canvas_min, col, row);
    painter.rect_stroke(
        badge,
        2.0,
        Stroke::new(1.5_f32, Color32::from_rgb(100, 235, 130)),
        StrokeKind::Inside,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_entity_path(
    painter: &egui::Painter,
    canvas_min: Pos2,
    ent: &EntitySpawn,
    path: &EntityPath,
    defs: &BTreeMap<String, EntityDef>,
    camera: &Camera,
    selected_ent: bool,
    selection: Option<Selection>,
    entity_idx: usize,
) {
    if path.points.is_empty() {
        return;
    }
    let def = defs.get(&ent.kind);
    let is_platform = def.is_some_and(|d| d.platform);
    let h_px = def.map(|d| d.h).unwrap_or(16);

    let to_screen = |c: i32, r: i32| -> Pos2 {
        let wx = (c * TILE_PX + TILE_PX / 2) as f32;
        let wy = if is_platform {
            (r * TILE_PX + h_px / 2) as f32
        } else {
            ((r + 1) * TILE_PX - h_px / 2) as f32
        };
        camera.world_to_screen(canvas_min, wx, wy)
    };

    let pts: Vec<Pos2> = path.points.iter().map(|&(c, r)| to_screen(c, r)).collect();
    let line_color = if selected_ent {
        Color32::from_rgb(255, 224, 96)
    } else if path.track {
        Color32::from_rgba_unmultiplied(210, 220, 235, 175)
    } else {
        Color32::from_rgba_unmultiplied(140, 210, 255, 140)
    };
    let width: f32 = if selected_ent { 2.5 } else { 1.6 };

    for seg in pts.windows(2) {
        painter.line_segment([seg[0], seg[1]], Stroke::new(width, line_color));
    }
    if path.mode == PathMode::Loop && pts.len() >= 2 {
        painter.line_segment(
            [*pts.last().unwrap(), pts[0]],
            Stroke::new(width, line_color),
        );
    }

    for (pi, &pt) in pts.iter().enumerate() {
        let is_wp_sel = selection
            == Some(Selection::Waypoint {
                entity: entity_idx,
                point: pi,
            });
        let radius = if is_wp_sel {
            7.0
        } else if selected_ent {
            5.5
        } else {
            3.5
        };
        let fill = if is_wp_sel {
            Color32::from_rgb(255, 140, 60)
        } else if selected_ent {
            Color32::from_rgb(255, 230, 120)
        } else {
            Color32::from_rgba_unmultiplied(180, 225, 255, 180)
        };
        painter.circle_filled(pt, radius, fill);
        if selected_ent {
            painter.circle_stroke(
                pt,
                radius,
                Stroke::new(1.5_f32, Color32::from_rgb(35, 35, 45)),
            );
            painter.text(
                pt + Vec2::new(7.0, -8.0),
                egui::Align2::LEFT_CENTER,
                format!("{}", pi + 1),
                FontId::monospace(11.0),
                Color32::WHITE,
            );
        }
    }
}

fn draw_entity(
    painter: &egui::Painter,
    canvas_min: Pos2,
    ent: &EntitySpawn,
    defs: &BTreeMap<String, EntityDef>,
    art: &EditorArt,
    camera: &Camera,
    selected: bool,
) {
    let wr = entity_world_rect(ent, defs);
    let x = wr.min.x;
    let y = wr.min.y;
    let w = wr.width();
    let h = wr.height();

    match ent.kind.as_str() {
        "walker" => {
            let dest = camera.world_rect(canvas_min, x - 2.0, y - 1.0, 18.0, 16.0);
            draw_sub_rect(
                painter,
                &art.walker,
                Rect::from_min_size(Pos2::ZERO, Vec2::new(18.0, 16.0)),
                dest,
                Color32::WHITE,
            );
        }
        "hopper" => {
            let dest = camera.world_rect(canvas_min, x - 2.0, y - 3.0, 18.0, 16.0);
            draw_sub_rect(
                painter,
                &art.hopper,
                Rect::from_min_size(Pos2::ZERO, Vec2::new(18.0, 16.0)),
                dest,
                Color32::WHITE,
            );
        }
        "roller" => {
            let dest = camera.world_rect(canvas_min, x - 2.0, y - 1.0, 18.0, 16.0);
            draw_sub_rect(
                painter,
                &art.roller,
                Rect::from_min_size(Pos2::ZERO, Vec2::new(18.0, 16.0)),
                dest,
                Color32::WHITE,
            );
        }
        "bird" => {
            let dest = camera.world_rect(canvas_min, x - 2.0, y - 2.0, 18.0, 16.0);
            draw_sub_rect(
                painter,
                &art.bird,
                Rect::from_min_size(Pos2::ZERO, Vec2::new(18.0, 16.0)),
                dest,
                Color32::WHITE,
            );
        }
        "stone" => {
            let dest = camera.world_rect(canvas_min, x, y, 16.0, 16.0);
            draw_sub_rect(
                painter,
                &art.stone,
                Rect::from_min_size(Pos2::ZERO, Vec2::new(16.0, 16.0)),
                dest,
                Color32::WHITE,
            );
        }
        "moving_platform" => {
            let dest = camera.world_rect(canvas_min, x, y, w, h);
            painter.rect_filled(dest, 3.0, Color32::from_rgb(186, 134, 78));
            painter.rect_filled(
                Rect::from_min_max(
                    dest.min,
                    Pos2::new(dest.max.x, dest.min.y + dest.height() * 0.35),
                ),
                2.0,
                Color32::from_rgb(232, 190, 126),
            );
            painter.rect_stroke(
                dest,
                3.0,
                Stroke::new(1.5_f32, Color32::from_rgb(92, 60, 34)),
                StrokeKind::Inside,
            );
        }
        "falling_platform" => {
            let dest = camera.world_rect(canvas_min, x, y, w, h);
            painter.rect_filled(dest, 3.0, Color32::from_rgb(176, 114, 96));
            painter.rect_stroke(
                dest,
                3.0,
                Stroke::new(1.5_f32, Color32::from_rgb(96, 52, 46)),
                StrokeKind::Inside,
            );
        }
        "shudder_platform" => {
            let dest = camera.world_rect(canvas_min, x, y, w, h);
            painter.rect_filled(dest, 3.0, Color32::from_rgb(132, 166, 198));
            painter.rect_stroke(
                dest,
                3.0,
                Stroke::new(1.5_f32, Color32::from_rgb(66, 88, 114)),
                StrokeKind::Inside,
            );
        }
        "bouncer" | "hidden_bouncer" => {
            let dest = camera.world_rect(canvas_min, x, y, w, h);
            let alpha = if ent.kind == "hidden_bouncer" {
                130
            } else {
                255
            };
            let cap = Rect::from_min_max(
                dest.min,
                Pos2::new(dest.max.x, dest.min.y + dest.height() * 0.4),
            );
            let coil = Rect::from_min_max(
                Pos2::new(dest.min.x + dest.width() * 0.25, cap.max.y),
                Pos2::new(dest.max.x - dest.width() * 0.25, dest.max.y),
            );
            painter.rect_filled(
                coil,
                1.0,
                Color32::from_rgba_unmultiplied(195, 205, 220, alpha),
            );
            painter.rect_filled(
                cap,
                3.0,
                Color32::from_rgba_unmultiplied(230, 95, 95, alpha),
            );
            painter.rect_stroke(
                dest,
                2.0,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(80, 40, 50, alpha)),
                StrokeKind::Inside,
            );
        }
        "moonwing_cloak" => {
            let dest = camera.world_rect(canvas_min, x, y, w, h);
            painter.circle_filled(
                dest.center(),
                dest.width().min(dest.height()) * 0.55,
                Color32::from_rgb(120, 155, 245),
            );
            painter.text(
                dest.center(),
                egui::Align2::CENTER_CENTER,
                "M",
                FontId::proportional((dest.height() * 0.65).max(9.0)),
                Color32::from_rgb(255, 245, 190),
            );
        }
        "starlight_bow" => {
            let dest = camera.world_rect(canvas_min, x, y, w, h);
            painter.circle_filled(
                dest.center(),
                dest.width().min(dest.height()) * 0.55,
                Color32::from_rgb(245, 200, 95),
            );
            painter.text(
                dest.center(),
                egui::Align2::CENTER_CENTER,
                "B",
                FontId::proportional((dest.height() * 0.65).max(9.0)),
                Color32::from_rgb(55, 40, 90),
            );
        }
        other => {
            let dest = camera.world_rect(canvas_min, x, y, w, h);
            painter.rect_filled(dest, 2.0, Color32::from_rgb(195, 95, 210));
            painter.text(
                dest.center(),
                egui::Align2::CENTER_CENTER,
                &other[..other.len().min(3)],
                FontId::monospace(10.0),
                Color32::WHITE,
            );
        }
    }

    if selected {
        let sel_rect = camera.world_rect(canvas_min, x, y, w, h).expand(2.0);
        painter.rect_stroke(
            sel_rect,
            2.0,
            Stroke::new(2.2_f32, Color32::from_rgb(255, 224, 96)),
            StrokeKind::Outside,
        );
    }
}
