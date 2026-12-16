//! Headless trajectory measurement (CSV) and software frame rendering (PNG).
//!
//! Used for offline feel verification and visual calibration.

use crate::{Content, parse_inputs};
use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;
use superluna_core::script_api::NoScripts;
use superluna_core::{
    Buttons, CoinKind, Game, Level, SCREEN_H, SCREEN_W, SUB, SemiSolidCell, SlopeKind, TILE_PX,
    Tile,
};

/// One frame of ground-truth kinematics.
#[derive(Clone, Debug)]
pub struct MeasureRow {
    pub frame: u64,
    pub x: f64,
    pub feet_y: f64,
    pub vx: f64,
    pub vy: f64,
    pub on_ground: bool,
    pub cam_x: f64,
    pub cam_y: f64,
}

impl MeasureRow {
    pub fn from_game(frame: u64, game: &Game) -> Self {
        let p = &game.state.player;
        let f = &game.feel;
        let sub = f64::from(SUB);
        Self {
            frame,
            x: (f64::from(p.x) + f64::from(f.player_w) * sub * 0.5) / sub,
            feet_y: (f64::from(p.y) + f64::from(game.player_h_px()) * sub) / sub,
            vx: f64::from(p.vx) / sub,
            vy: f64::from(p.vy) / sub,
            on_ground: p.on_ground,
            cam_x: f64::from(game.state.cam_x) / sub,
            cam_y: f64::from(game.state.cam_y) / sub,
        }
    }
}

/// Format measured rows into the standard CSV schema.
pub fn format_csv(rows: &[MeasureRow]) -> String {
    let mut out = String::from("frame,x,feet_y,vx,vy,on_ground,cam_x,cam_y\n");
    for r in rows {
        let _ = writeln!(
            out,
            "{},{:.3},{:.3},{:.4},{:.4},{},{:.3},{:.3}",
            r.frame,
            r.x,
            r.feet_y,
            r.vx,
            r.vy,
            u8::from(r.on_ground),
            r.cam_x,
            r.cam_y
        );
    }
    out
}

/// Build a long flat test arena, optionally with a drop-off ledge starting at `ledge_col`.
pub fn flat_arena(ledge_col: Option<usize>) -> Arc<Level> {
    let w = 400;
    let h = 24;
    let mut rows = vec![".".repeat(w); h];
    rows[h - 3].replace_range(6..7, "P");
    let floor: String = (0..w)
        .map(|c| {
            if ledge_col.is_some_and(|l| c >= l) {
                '.'
            } else {
                '#'
            }
        })
        .collect();
    rows[h - 2] = floor.clone();
    rows[h - 1] = floor;
    let file = format!(
        "(id: \"flat\", name: \"Flat\", rows: [{}])",
        rows.iter()
            .map(|r| format!("{r:?}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    Arc::new(Level::parse(&file, "{}").expect("flat arena parses"))
}

/// Built-in measurement scenarios: `(arena_kind, default_inputs)`.
fn builtin_scenario(name: &str) -> Option<(Option<usize>, &'static str)> {
    match name {
        "jump_hold" => Some((None, "5*- 40*J 30*-")),
        "ground_accel" => Some((None, "5*- 110*RX")),
        "release_decel" => Some((None, "5*- 60*RX 60*-")),
        "skid_turnaround" => Some((None, "5*- 60*RX 40*LX 30*-")),
        "running_jump" => Some((None, "5*- 60*RX 40*RXJ 35*RX")),
        "air_control" => Some((None, "5*- 60*RX 2*RXJ 40*LJ 30*L")),
        "fall_gravity" => Some((Some(20), "5*- 120*R")),
        "ledge" => Some((Some(20), "5*- 120*R")),
        "camera" => Some((None, "5*- 70*RX 50*LX 40*RX")),
        _ => None,
    }
}

/// Resolve a level or built-in scenario name and inputs, and construct a settled `Game`.
pub fn resolve_measurement(
    content: &Content,
    target: &str,
    custom_inputs: Option<&str>,
    seed: u64,
) -> Result<(Game, Vec<Buttons>, bool), String> {
    let (level, use_scripts, default_inputs) = if target == "@flat" {
        (flat_arena(None), false, "60*RX")
    } else if let Some(rest) = target.strip_prefix("@ledge") {
        let col = if let Some(n) = rest.strip_prefix(':') {
            n.parse::<usize>()
                .map_err(|_| format!("bad ledge column in '{target}'"))?
        } else if rest.is_empty() {
            20
        } else {
            return Err(format!("unknown arena '{target}'"));
        };
        (flat_arena(Some(col)), false, "120*R")
    } else if let Some((ledge, def_in)) = builtin_scenario(target) {
        (flat_arena(ledge), false, def_in)
    } else {
        (content.level(target)?, true, "120*RX")
    };

    let inputs = parse_inputs(custom_inputs.unwrap_or(default_inputs))?;
    let game = if use_scripts {
        Game::new(level, content.feel.clone(), seed, &content.scripts)
    } else {
        let mut g = Game::new(level, content.feel.clone(), seed, &NoScripts);
        // Settle onto the floor before frame 0 so tests start cleanly grounded.
        for _ in 0..4 {
            g.step(Buttons::NONE, &NoScripts);
        }
        g.state.frame = 0;
        g
    };
    Ok((game, inputs, use_scripts))
}

/// Run a measurement and collect per-frame rows (frame 0 plus one row per input frame).
pub fn run_measure(
    content: &Content,
    target: &str,
    custom_inputs: Option<&str>,
    seed: u64,
) -> Result<Vec<MeasureRow>, String> {
    let (mut game, inputs, use_scripts) =
        resolve_measurement(content, target, custom_inputs, seed)?;
    let mut rows = Vec::with_capacity(inputs.len() + 1);
    rows.push(MeasureRow::from_game(0, &game));
    for (idx, b) in inputs.into_iter().enumerate() {
        if use_scripts {
            game.step(b, &content.scripts);
        } else {
            game.step(b, &NoScripts);
        }
        rows.push(MeasureRow::from_game(idx as u64 + 1, &game));
    }
    Ok(rows)
}

/// Run a measurement and write every frame as an RGB PNG into `out_dir`, plus optional CSV.
pub fn run_render(
    content: &Content,
    target: &str,
    custom_inputs: Option<&str>,
    seed: u64,
    out_dir: &Path,
    truth_csv: Option<&Path>,
) -> Result<usize, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let (mut game, inputs, use_scripts) =
        resolve_measurement(content, target, custom_inputs, seed)?;
    let mut rows = Vec::with_capacity(inputs.len() + 1);

    let write_frame = |frame: u64, g: &Game| -> Result<(), String> {
        let rgb = render_frame_rgb(g);
        let png = encode_png_rgb(SCREEN_W as u32, SCREEN_H as u32, &rgb);
        let path = out_dir.join(format!("frame_{frame:04}.png"));
        std::fs::write(&path, png).map_err(|e| format!("{}: {e}", path.display()))
    };

    rows.push(MeasureRow::from_game(0, &game));
    write_frame(0, &game)?;

    for (idx, b) in inputs.into_iter().enumerate() {
        if use_scripts {
            game.step(b, &content.scripts);
        } else {
            game.step(b, &NoScripts);
        }
        let frame = idx as u64 + 1;
        rows.push(MeasureRow::from_game(frame, &game));
        write_frame(frame, &game)?;
    }

    if let Some(csv_path) = truth_csv {
        if let Some(parent) = csv_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(csv_path, format_csv(&rows))
            .map_err(|e| format!("{}: {e}", csv_path.display()))?;
    }

    Ok(rows.len())
}

fn tile_hash(c: i32, r: i32, lx: i32, ly: i32) -> u32 {
    let mut h = (c as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((r as u32).wrapping_mul(668_265_263))
        .wrapping_add((lx as u32).wrapping_mul(2_147_483_647))
        .wrapping_add((ly as u32).wrapping_mul(1_274_126_177));
    h ^= h >> 13;
    h = h.wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn fill_rect(buf: &mut [u8], x0: i32, y0: i32, w: i32, h: i32, color: [u8; 3]) {
    let x_start = x0.max(0);
    let y_start = y0.max(0);
    let x_end = (x0 + w).min(SCREEN_W);
    let y_end = (y0 + h).min(SCREEN_H);
    for y in y_start..y_end {
        for x in x_start..x_end {
            let idx = ((y * SCREEN_W + x) * 3) as usize;
            buf[idx..idx + 3].copy_from_slice(&color);
        }
    }
}

/// Software-render the current simulation state into a `SCREEN_W x SCREEN_H` RGB24 buffer.
///
/// Uses the same placeholder palette as the playable frontend, adding deterministic per-tile
/// world texture so each ground block has distinct 2D visual features.
pub fn render_frame_rgb(game: &Game) -> Vec<u8> {
    const SKY: [u8; 3] = [140, 184, 219];
    const SOLID: [u8; 3] = [107, 84, 69];
    const SOLID_TOP: [u8; 3] = [92, 158, 92];
    const PLATFORM: [u8; 3] = [204, 179, 115];
    const SEMISOLID_BODY: [u8; 3] = [171, 152, 122];
    const SEMISOLID_TOP: [u8; 3] = [122, 179, 86];
    const COIN: [u8; 3] = [242, 196, 78];
    const MOON_COIN: [u8; 3] = [254, 243, 168];
    const GOAL: [u8; 3] = [242, 242, 242];
    const PLAYER: [u8; 3] = [51, 77, 191];
    const WHITE: [u8; 3] = [255, 255, 255];

    let mut buf = vec![0u8; (SCREEN_W * SCREEN_H * 3) as usize];
    for px in buf.as_chunks_mut::<3>().0 {
        *px = SKY;
    }

    let s = &game.state;
    let cx = s.cam_x.div_euclid(SUB);
    let cy = s.cam_y.div_euclid(SUB);
    let c0 = cx.div_euclid(TILE_PX);
    let r0 = cy.div_euclid(TILE_PX);

    let draw_slope_tile =
        |buf: &mut [u8], tx: i32, ty: i32, kind: SlopeKind, body: [u8; 3], top_col: [u8; 3]| {
            for lx in 0..TILE_PX {
                let sx = tx + lx;
                if !(0..SCREEN_W).contains(&sx) {
                    continue;
                }
                let surf_y = kind.surface_offset(lx * SUB + SUB / 2).div_euclid(SUB);
                for ly in surf_y.max(0)..TILE_PX {
                    let sy = ty + ly;
                    if !(0..SCREEN_H).contains(&sy) {
                        continue;
                    }
                    let rgb = if ly < surf_y + 4 { top_col } else { body };
                    let idx = ((sy * SCREEN_W + sx) * 3) as usize;
                    buf[idx..idx + 3].copy_from_slice(&rgb);
                }
            }
        };

    for ss in &game.level.semisolids {
        for r in ss.y..ss.y + ss.h {
            let ty = r * TILE_PX - cy;
            if ty + TILE_PX <= 0 || ty >= SCREEN_H {
                continue;
            }
            for c in ss.x..ss.x + ss.w {
                let tx = c * TILE_PX - cx;
                if tx + TILE_PX <= 0 || tx >= SCREEN_W {
                    continue;
                }
                match ss.cell_at(c, r) {
                    SemiSolidCell::Empty => {}
                    SemiSolidCell::FlatTop => {
                        fill_rect(&mut buf, tx, ty, TILE_PX, TILE_PX, SEMISOLID_BODY);
                        fill_rect(&mut buf, tx, ty, TILE_PX, 5, SEMISOLID_TOP);
                    }
                    SemiSolidCell::Slope(kind) => {
                        draw_slope_tile(&mut buf, tx, ty, kind, SEMISOLID_BODY, SEMISOLID_TOP);
                    }
                    SemiSolidCell::Body => {
                        fill_rect(&mut buf, tx, ty, TILE_PX, TILE_PX, SEMISOLID_BODY);
                    }
                }
            }
        }
    }

    for r in r0..=r0 + SCREEN_H / TILE_PX + 1 {
        for c in c0..=c0 + SCREEN_W / TILE_PX + 1 {
            let tx = c * TILE_PX - cx;
            let ty = r * TILE_PX - cy;
            match game.level.tile(c, r) {
                Tile::Solid => {
                    let top_exposed = game.level.tile(c, r - 1) != Tile::Solid;
                    for ly in 0..TILE_PX {
                        let sy = ty + ly;
                        if !(0..SCREEN_H).contains(&sy) {
                            continue;
                        }
                        for lx in 0..TILE_PX {
                            let sx = tx + lx;
                            if !(0..SCREEN_W).contains(&sx) {
                                continue;
                            }
                            let base = if top_exposed && ly < 4 {
                                SOLID_TOP
                            } else {
                                SOLID
                            };
                            // Deterministic 2x2 brick/pebble variation keyed by world tile coord.
                            let h = tile_hash(c, r, lx / 2, ly / 2);
                            let delta: i32 = match h % 5 {
                                0 => -24,
                                1 => 22,
                                2 => -12,
                                _ => 0,
                            };
                            let mortar = if ly == 0 || (lx == ((r & 1) * 8) && ly >= 4) {
                                -18
                            } else {
                                0
                            };
                            let d = delta + mortar;
                            let rgb = [
                                (i32::from(base[0]) + d).clamp(0, 255) as u8,
                                (i32::from(base[1]) + d).clamp(0, 255) as u8,
                                (i32::from(base[2]) + d).clamp(0, 255) as u8,
                            ];
                            let idx = ((sy * SCREEN_W + sx) * 3) as usize;
                            buf[idx..idx + 3].copy_from_slice(&rgb);
                        }
                    }
                }
                Tile::Platform => {
                    fill_rect(&mut buf, tx, ty, TILE_PX, 5, PLATFORM);
                    // Plank seam so platform tiles also have unique 2D features.
                    let notch = (tile_hash(c, r, 1, 1) % 12) as i32 + 2;
                    fill_rect(&mut buf, tx + notch, ty, 2, 5, [158, 134, 80]);
                }
                Tile::Slope(kind) => {
                    draw_slope_tile(&mut buf, tx, ty, kind, SOLID, SOLID_TOP);
                }
                Tile::Goal => {
                    fill_rect(&mut buf, tx + 6, ty, 4, TILE_PX, GOAL);
                }
                Tile::SecretGoal => {
                    fill_rect(&mut buf, tx + 5, ty, 6, TILE_PX, [168, 132, 232]);
                }
                Tile::Empty => {}
            }
        }
    }

    for (idx, coin) in game.level.coins.iter().enumerate() {
        if s.is_coin_collected(idx) {
            continue;
        }
        let (bx, by, bw, bh) = Level::coin_box(coin);
        let col = match coin.kind {
            CoinKind::Coin => COIN,
            CoinKind::MoonCoin => MOON_COIN,
        };
        fill_rect(
            &mut buf,
            bx.div_euclid(SUB) - cx,
            by.div_euclid(SUB) - cy,
            bw / SUB,
            bh / SUB,
            col,
        );
    }

    for e in &s.entities {
        if matches!(e.kind.as_str(), "bouncer" | "hidden_bouncer")
            && e.vars.get("revealed").copied().unwrap_or(1) == 0
        {
            continue;
        }
        let def = &game.level.defs[&e.kind];
        let ew = game.entity_w_px(e);
        let ex = e.x.div_euclid(SUB) - cx;
        let ey = e.y.div_euclid(SUB) - cy;
        let col = match e.kind.as_str() {
            "walker" => [191, 77, 64],
            "hopper" => [115, 64, 153],
            "roller" => [46, 134, 152],
            "bird" => [204, 46, 69],
            "stone" => [124, 132, 146],
            "falling_platform" => [138, 152, 170],
            "shudder_platform" => [186, 124, 64],
            "moving_platform" => [216, 168, 84],
            "bouncer" | "hidden_bouncer" => [216, 94, 126],
            "moonwing_cloak" => [88, 96, 186],
            "starlight_bow" => [72, 152, 92],
            _ => [255, 0, 255],
        };
        fill_rect(&mut buf, ex, ey, ew, def.h, col);
        if !def.platform
            && !matches!(
                e.kind.as_str(),
                "bouncer" | "hidden_bouncer" | "moonwing_cloak" | "starlight_bow"
            )
        {
            fill_rect(&mut buf, ex + 3, ey + 3, 2, 2, WHITE);
            fill_rect(&mut buf, ex + ew - 5, ey + 3, 2, 2, WHITE);
        }
    }

    for arrow in &s.arrows {
        let ax = arrow.x.div_euclid(SUB) - cx;
        let ay = arrow.y.div_euclid(SUB) - cy;
        fill_rect(
            &mut buf,
            ax,
            ay,
            superluna_core::ARROW_W_PX,
            superluna_core::ARROW_H_PX,
            [255, 241, 168],
        );
    }

    let p = &s.player;
    let pw = game.feel.player_w;
    let ph = game.player_h_px();
    let px = p.x.div_euclid(SUB) - cx;
    let py = p.y.div_euclid(SUB) - cy;
    fill_rect(&mut buf, px, py, pw, ph, PLAYER);
    let eye_x = if p.facing > 0 { px + pw - 4 } else { px + 2 };
    fill_rect(&mut buf, eye_x, py + 5, 2, 3, WHITE);

    buf
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65_521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + u32::from(byte)) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}

fn push_png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Encode an RGB24 buffer as an uncompressed (stored-deflate) PNG.
pub fn encode_png_rgb(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let stride = (width as usize) * 3;
    assert_eq!(rgb.len(), stride * (height as usize));

    let mut raw = Vec::with_capacity((stride + 1) * (height as usize));
    for y in 0..height as usize {
        raw.push(0); // Filter type 0 (None)
        raw.extend_from_slice(&rgb[y * stride..(y + 1) * stride]);
    }

    // Zlib stream with stored (uncompressed) deflate blocks.
    let mut zlib = Vec::with_capacity(raw.len() + 32);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let mut offset = 0;
    while offset < raw.len() {
        let len = (raw.len() - offset).min(65_535);
        let is_last = offset + len == raw.len();
        zlib.push(u8::from(is_last));
        let len16 = len as u16;
        zlib.extend_from_slice(&len16.to_le_bytes());
        zlib.extend_from_slice(&(!len16).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = Vec::with_capacity(zlib.len() + 64);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit RGB
    push_png_chunk(&mut out, b"IHDR", &ihdr);
    push_png_chunk(&mut out, b"IDAT", &zlib);
    push_png_chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_header_and_chunks_valid() {
        let rgb = vec![128u8; 4 * 3 * 3];
        let png = encode_png_rgb(4, 3, &rgb);
        assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
    }
}
