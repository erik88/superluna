//! Organic, non-tile-based 16-bit storybook pixel-art canvas baker for Superluna's world maps.
//!
//! Instead of drawing isolated 16×16 square tiles, this bakes each `WorldMap` into a smooth,
//! painterly 16-bit pixel-art RGBA image with:
//! - Organic rounded coastlines, multi-band water depth contours, and 3/4 beveled southern cliffs
//!   with scalloped overhanging grass lips
//! - Painterly dithered meadows with scattered wildflower clusters
//! - Connected terraced rolling hill ranges (`^`) and rocky bluff plateaus (`r`)
//! - Continuous multi-scale overlapping storybook forest canopies (`T` and `t`)
//! - Mossy irregular flagstone plazas (`s`), ancient crescent ruins (`m`), arched timber bridges (`=`),
//!   and a detailed multi-tile Fox Cottage (`H`)

use superluna_core::{OverworldTile, TILE_PX, WorldMap, WorldTheme};

/// Baked static terrain canvas + metadata for live animation overlays (shore foam, smoke, water glints).
pub struct BakedWorldCanvas {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// Shoreline pixels `(x, y)` where animated foam ripples gently pulse.
    pub shore_foam: Vec<(i16, i16)>,
    /// Open-water pixels `(x, y)` chosen for gentle animated wave glints.
    pub water_glints: Vec<(i16, i16)>,
    /// Chimney emitter positions `(x, y)` for live drifting cottage smoke.
    pub chimneys: Vec<(f32, f32)>,
    /// Wildflower pixels `(x, y, variant)` for subtle gentle breeze sway/shimmer.
    pub flowers: Vec<(i16, i16, u8)>,
}

#[derive(Clone, Copy)]
struct Palette {
    water_deep: [u8; 4],
    water_mid: [u8; 4],
    water_shallow: [u8; 4],
    water_foam: [u8; 4],
    cliff_dark: [u8; 4],
    cliff_mid: [u8; 4],
    cliff_hi: [u8; 4],
    grass_outline: [u8; 4],
    grass_shadow: [u8; 4],
    grass_dark: [u8; 4],
    grass_mid: [u8; 4],
    grass_sun: [u8; 4],
    grass_bright: [u8; 4],
    hill_outline: [u8; 4],
    hill_shadow: [u8; 4],
    hill_mid: [u8; 4],
    hill_hi: [u8; 4],
    hill_crest: [u8; 4],
    ridge_out: [u8; 4],
    ridge_dark: [u8; 4],
    ridge_mid: [u8; 4],
    ridge_hi: [u8; 4],
    ridge_cap: [u8; 4],
    tree_out: [u8; 4],
    tree_shadow: [u8; 4],
    tree_dark: [u8; 4],
    tree_mid: [u8; 4],
    tree_hi: [u8; 4],
    tree_sun: [u8; 4],
    trunk_dark: [u8; 4],
    trunk_mid: [u8; 4],
    trunk_hi: [u8; 4],
    stone_out: [u8; 4],
    stone_dark: [u8; 4],
    stone_mid: [u8; 4],
    stone_hi: [u8; 4],
    wood_out: [u8; 4],
    wood_dark: [u8; 4],
    wood_mid: [u8; 4],
    wood_hi: [u8; 4],
    roof_dark: [u8; 4],
    roof_mid: [u8; 4],
    roof_hi: [u8; 4],
    wall_mid: [u8; 4],
    wall_hi: [u8; 4],
    win_glow: [u8; 4],
    rune_glow: [u8; 4],
    flower_a: [u8; 4],
    flower_b: [u8; 4],
    flower_c: [u8; 4],
}

fn palette_for(theme: WorldTheme) -> Palette {
    match theme {
        WorldTheme::Meadow => Palette {
            water_deep: [38, 108, 178, 255],
            water_mid: [56, 138, 206, 255],
            water_shallow: [88, 178, 228, 255],
            water_foam: [204, 242, 252, 255],
            cliff_dark: [96, 62, 42, 255],
            cliff_mid: [148, 98, 62, 255],
            cliff_hi: [188, 134, 86, 255],
            grass_outline: [36, 72, 42, 255],
            grass_shadow: [62, 122, 56, 255],
            grass_dark: [82, 152, 66, 255],
            grass_mid: [110, 182, 82, 255],
            grass_sun: [142, 206, 98, 255],
            grass_bright: [176, 226, 122, 255],
            hill_outline: [38, 76, 44, 255],
            hill_shadow: [66, 128, 58, 255],
            hill_mid: [98, 170, 74, 255],
            hill_hi: [138, 202, 94, 255],
            hill_crest: [182, 228, 124, 255],
            ridge_out: [54, 42, 38, 255],
            ridge_dark: [108, 86, 74, 255],
            ridge_mid: [154, 128, 108, 255],
            ridge_hi: [198, 176, 150, 255],
            ridge_cap: [132, 198, 94, 255],
            tree_out: [26, 52, 36, 255],
            tree_shadow: [38, 78, 48, 255],
            tree_dark: [46, 104, 58, 255],
            tree_mid: [72, 146, 72, 255],
            tree_hi: [114, 184, 86, 255],
            tree_sun: [158, 214, 110, 255],
            trunk_dark: [78, 46, 28, 255],
            trunk_mid: [122, 76, 46, 255],
            trunk_hi: [162, 108, 68, 255],
            stone_out: [66, 62, 68, 255],
            stone_dark: [124, 118, 122, 255],
            stone_mid: [172, 166, 166, 255],
            stone_hi: [216, 212, 206, 255],
            wood_out: [58, 34, 20, 255],
            wood_dark: [116, 72, 38, 255],
            wood_mid: [168, 112, 64, 255],
            wood_hi: [214, 162, 104, 255],
            roof_dark: [142, 48, 38, 255],
            roof_mid: [194, 78, 56, 255],
            roof_hi: [236, 122, 86, 255],
            wall_mid: [232, 214, 182, 255],
            wall_hi: [252, 244, 224, 255],
            win_glow: [255, 220, 106, 255],
            rune_glow: [116, 224, 252, 255],
            flower_a: [255, 242, 142, 255],
            flower_b: [255, 202, 218, 255],
            flower_c: [252, 252, 246, 255],
        },
        WorldTheme::Twilight => Palette {
            water_deep: [18, 28, 66, 255],
            water_mid: [28, 46, 98, 255],
            water_shallow: [48, 76, 140, 255],
            water_foam: [152, 198, 244, 255],
            cliff_dark: [30, 28, 54, 255],
            cliff_mid: [54, 54, 92, 255],
            cliff_hi: [86, 90, 134, 255],
            grass_outline: [20, 32, 56, 255],
            grass_shadow: [30, 52, 80, 255],
            grass_dark: [42, 70, 102, 255],
            grass_mid: [56, 90, 126, 255],
            grass_sun: [76, 116, 154, 255],
            grass_bright: [108, 152, 190, 255],
            hill_outline: [20, 30, 54, 255],
            hill_shadow: [34, 56, 88, 255],
            hill_mid: [52, 84, 122, 255],
            hill_hi: [76, 116, 156, 255],
            hill_crest: [114, 158, 196, 255],
            ridge_out: [20, 20, 42, 255],
            ridge_dark: [46, 48, 82, 255],
            ridge_mid: [78, 82, 124, 255],
            ridge_hi: [122, 128, 174, 255],
            ridge_cap: [74, 112, 148, 255],
            tree_out: [16, 20, 42, 255],
            tree_shadow: [24, 34, 64, 255],
            tree_dark: [32, 50, 86, 255],
            tree_mid: [48, 76, 118, 255],
            tree_hi: [74, 112, 158, 255],
            tree_sun: [112, 156, 202, 255],
            trunk_dark: [38, 30, 54, 255],
            trunk_mid: [62, 50, 82, 255],
            trunk_hi: [92, 78, 114, 255],
            stone_out: [24, 26, 48, 255],
            stone_dark: [58, 62, 98, 255],
            stone_mid: [96, 102, 146, 255],
            stone_hi: [152, 160, 204, 255],
            wood_out: [26, 24, 48, 255],
            wood_dark: [64, 62, 100, 255],
            wood_mid: [108, 108, 154, 255],
            wood_hi: [164, 168, 212, 255],
            roof_dark: [66, 46, 104, 255],
            roof_mid: [102, 74, 152, 255],
            roof_hi: [148, 120, 198, 255],
            wall_mid: [154, 162, 198, 255],
            wall_hi: [204, 212, 238, 255],
            win_glow: [255, 232, 134, 255],
            rune_glow: [152, 224, 255, 255],
            flower_a: [164, 224, 255, 255],
            flower_b: [206, 178, 255, 255],
            flower_c: [244, 248, 255, 255],
        },
    }
}

#[inline]
fn hash2(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x27d4_eb2d)
        ^ (y as u32).wrapping_mul(0x1656_67b1)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}

#[inline]
fn hash_f(x: i32, y: i32, seed: u32) -> f32 {
    (hash2(x, y, seed) & 0xFFFF) as f32 / 65535.0
}

#[inline]
fn smoothstep(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = smoothstep(x - ix as f32);
    let fy = smoothstep(y - iy as f32);
    let a = hash_f(ix, iy, seed);
    let b = hash_f(ix + 1, iy, seed);
    let c = hash_f(ix, iy + 1, seed);
    let d = hash_f(ix + 1, iy + 1, seed);
    let top = a + (b - a) * fx;
    let bot = c + (d - c) * fx;
    top + (bot - top) * fy
}

fn fbm(x: f32, y: f32, seed: u32) -> f32 {
    value_noise(x, y, seed) * 0.65 + value_noise(x * 2.1, y * 2.1, seed ^ 0x55) * 0.35
}

/// Smooth bilinear interpolation of a tile predicate at continuous pixel coordinates `(px, py)`.
fn sample_tile_field(
    world: &WorldMap,
    px: f32,
    py: f32,
    pred: impl Fn(OverworldTile) -> bool,
) -> f32 {
    let gx = px / TILE_PX as f32 - 0.5;
    let gy = py / TILE_PX as f32 - 0.5;
    let c0 = gx.floor() as i32;
    let r0 = gy.floor() as i32;
    let fx = smoothstep((gx - c0 as f32).clamp(0.0, 1.0));
    let fy = smoothstep((gy - r0 as f32).clamp(0.0, 1.0));
    let v = |c: i32, r: i32| if pred(world.tile(c, r)) { 1.0 } else { 0.0 };
    let v00 = v(c0, r0);
    let v10 = v(c0 + 1, r0);
    let v01 = v(c0, r0 + 1);
    let v11 = v(c0 + 1, r0 + 1);
    let top = v00 + (v10 - v00) * fx;
    let bot = v01 + (v11 - v01) * fx;
    top + (bot - top) * fy
}

#[inline]
fn bayer2(x: i32, y: i32) -> f32 {
    const M: [[f32; 2]; 2] = [[0.0, 0.5], [0.75, 0.25]];
    M[(y & 1) as usize][(x & 1) as usize]
}

fn put(rgba: &mut [u8], w: i32, h: i32, x: i32, y: i32, col: [u8; 4]) {
    if x < 0 || y < 0 || x >= w || y >= h || col[3] == 0 {
        return;
    }
    let idx = ((y * w + x) * 4) as usize;
    if col[3] == 255 {
        rgba[idx..idx + 4].copy_from_slice(&col);
    } else {
        let a = u16::from(col[3]);
        let inv = 255 - a;
        for c in 0..3 {
            rgba[idx + c] = ((u16::from(col[c]) * a + u16::from(rgba[idx + c]) * inv) / 255) as u8;
        }
        rgba[idx + 3] = 255;
    }
}

fn blend_shadow(rgba: &mut [u8], w: i32, h: i32, x: i32, y: i32, alpha: u8) {
    put(rgba, w, h, x, y, [16, 26, 36, alpha]);
}

#[allow(clippy::too_many_arguments)]
fn fill_ellipse(rgba: &mut [u8], w: i32, h: i32, cx: f32, cy: f32, rx: f32, ry: f32, col: [u8; 4]) {
    let x0 = (cx - rx - 1.0).floor() as i32;
    let x1 = (cx + rx + 1.0).ceil() as i32;
    let y0 = (cy - ry - 1.0).floor() as i32;
    let y1 = (cy + ry + 1.0).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = (x as f32 + 0.5 - cx) / rx;
            let dy = (y as f32 + 0.5 - cy) / ry;
            if dx * dx + dy * dy <= 1.0 {
                put(rgba, w, h, x, y, col);
            }
        }
    }
}

/// Bake a `WorldMap` into an organic, high-fidelity 16-bit storybook pixel-art canvas.
pub fn bake_world_canvas(world: &WorldMap) -> BakedWorldCanvas {
    let w = world.width_px();
    let h = world.height_px();
    let pal = palette_for(world.theme);
    let mut rgba = vec![0u8; (w * h * 4) as usize];

    let is_land_tile =
        |t: OverworldTile| !matches!(t, OverworldTile::Water | OverworldTile::Bridge);
    let mut land_mask = vec![false; (w * h) as usize];
    let mut land_val = vec![0.0_f32; (w * h) as usize];

    // 1. Evaluate smooth organic land field (curves away every 16x16 square corner!).
    for y in 0..h {
        for x in 0..w {
            let base = sample_tile_field(world, x as f32 + 0.5, y as f32 + 0.5, is_land_tile);
            let wobble = (fbm(x as f32 / 14.0, y as f32 / 14.0, 101) - 0.5) * 0.24;
            let v = (base + wobble).clamp(0.0, 1.0);
            let idx = (y * w + x) as usize;
            land_val[idx] = v;
            land_mask[idx] = v >= 0.48;
        }
    }
    // Guarantee every node center sits comfortably on dry land (unless it's explicitly on a bridge).
    for node in &world.nodes {
        let (nx, ny) = node.center_px();
        for dy in -8..=8 {
            for dx in -8..=8 {
                if dx * dx + dy * dy <= 64 {
                    let x = nx + dx;
                    let y = ny + dy;
                    if x >= 0 && y >= 0 && x < w && y < h {
                        let idx = (y * w + x) as usize;
                        land_mask[idx] = true;
                        land_val[idx] = land_val[idx].max(0.75);
                    }
                }
            }
        }
    }

    // 2. Paint multi-band coastal water + painterly dithered meadows.
    let mut shore_foam = Vec::new();
    let mut water_glints = Vec::new();
    let mut flowers = Vec::new();

    // Compute approximate coastal water distance (0..12px) for smooth depth contour bands.
    let mut water_dist = vec![12u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            if land_mask[(y * w + x) as usize] {
                water_dist[(y * w + x) as usize] = 0;
            }
        }
    }
    // Two-pass Manhattan/Chamfer distance transform (fast, crisp 16-bit depth rings).
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let mut d = water_dist[idx];
            if x > 0 {
                d = d.min(water_dist[idx - 1].saturating_add(1));
            }
            if y > 0 {
                d = d.min(water_dist[idx - w as usize].saturating_add(1));
            }
            water_dist[idx] = d;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let idx = (y * w + x) as usize;
            let mut d = water_dist[idx];
            if x + 1 < w {
                d = d.min(water_dist[idx + 1].saturating_add(1));
            }
            if y + 1 < h {
                d = d.min(water_dist[idx + w as usize].saturating_add(1));
            }
            water_dist[idx] = d;
        }
    }

    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            if !land_mask[idx] {
                let d = water_dist[idx] as f32
                    + (fbm(x as f32 / 11.0, y as f32 / 11.0, 202) - 0.5) * 2.2;
                let dith = bayer2(x, y);
                let col = if d <= 2.1 {
                    if (x + y * 3) % 3 == 0 {
                        shore_foam.push((x as i16, y as i16));
                    }
                    pal.water_shallow
                } else if d <= 5.0 + dith * 1.4 {
                    pal.water_shallow
                } else if d <= 9.2 + dith * 1.6 {
                    pal.water_mid
                } else {
                    pal.water_deep
                };
                put(&mut rgba, w, h, x, y, col);
                if d > 3.5
                    && hash2(x / 5, y / 4, 303).is_multiple_of(19)
                    && x % 5 == 0
                    && y % 4 == 0
                {
                    water_glints.push((x as i16, y as i16));
                }
            } else {
                // Organic sunlit meadow gradient + Bayer dithered tones
                let n = fbm(x as f32 / 24.0, y as f32 / 24.0, 404);
                let micro = fbm(x as f32 / 7.5, y as f32 / 7.5, 409) * 0.16;
                let t = n + micro + (bayer2(x, y) - 0.35) * 0.12;
                let col = if t > 0.72 {
                    pal.grass_bright
                } else if t > 0.55 {
                    pal.grass_sun
                } else if t > 0.34 {
                    pal.grass_mid
                } else {
                    pal.grass_dark
                };
                put(&mut rgba, w, h, x, y, col);

                // Occasional tiny organic grass blades
                if hash2(x, y, 419).is_multiple_of(53) && t > 0.32 && t < 0.78 {
                    put(&mut rgba, w, h, x, y, pal.grass_shadow);
                    put(&mut rgba, w, h, x, y - 1, pal.grass_sun);
                }
            }
        }
    }

    // 3. 3/4 Beveled Southern Coastal Cliffs + Scalloped Grass Overhang Lips + Shore Rim.
    const CLIFF_H: i32 = 5;
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            if land_mask[idx] {
                let top_water = y > 0 && !land_mask[((y - 1) * w + x) as usize];
                let left_water = x > 0 && !land_mask[(y * w + x - 1) as usize];
                let right_water = x + 1 < w && !land_mask[(y * w + x + 1) as usize];
                let bot_water = y + 1 < h && !land_mask[((y + 1) * w + x) as usize];
                if top_water || left_water || right_water {
                    put(&mut rgba, w, h, x, y, pal.grass_outline);
                } else if bot_water {
                    put(&mut rgba, w, h, x, y, pal.grass_shadow);
                    if y > 0 && land_mask[((y - 1) * w + x) as usize] {
                        put(&mut rgba, w, h, x, y - 1, pal.grass_bright);
                    }
                }
            } else {
                // Check how many pixels above this water pixel is a land edge -> draw beveled cliff!
                let mut dist_up = 0;
                for d in 1..=CLIFF_H {
                    if y >= d && land_mask[((y - d) * w + x) as usize] {
                        dist_up = d;
                        break;
                    }
                }
                if dist_up > 0 {
                    let scallop = (hash2(x / 2, 0, 505) % 2) as i32;
                    let strata = (hash2(x / 3, y / 2, 509) % 3) as i32;
                    let col = if dist_up == 1 || (dist_up == 2 && scallop == 0) {
                        pal.grass_dark
                    } else if dist_up == CLIFF_H {
                        pal.cliff_dark
                    } else if strata == 0 {
                        pal.cliff_hi
                    } else if strata == 1 {
                        pal.cliff_mid
                    } else {
                        pal.cliff_dark
                    };
                    put(&mut rgba, w, h, x, y, col);
                    // Water reflection foam line just below cliff base
                    if dist_up == CLIFF_H
                        && y + 1 < h
                        && !land_mask[((y + 1) * w + x) as usize]
                        && (x % 3 != 0)
                    {
                        put(&mut rgba, w, h, x, y + 1, pal.water_foam);
                    }
                }
            }
        }
    }

    // 4. Organic Mossy Cobblestone Courtyards (`s`) with soft irregular stones & moss peeking in.
    let is_stone = |t: OverworldTile| t == OverworldTile::Stone;
    for y in 0..h {
        for x in 0..w {
            if !land_mask[(y * w + x) as usize] {
                continue;
            }
            let sf = sample_tile_field(world, x as f32 + 0.5, y as f32 + 0.5, is_stone)
                + (fbm(x as f32 / 8.0, y as f32 / 8.0, 601) - 0.5) * 0.28;
            if sf >= 0.48 {
                let row = y / 6;
                let stagger = (row & 1) * 4 + (hash2(0, row, 613) % 2) as i32;
                let lx = (x + stagger).rem_euclid(7);
                let ly = y.rem_euclid(6);
                let stone_id = hash2((x + stagger) / 7, row, 607) % 4;
                let moss_tuft = sf < 0.60 && hash2(x, y, 619).is_multiple_of(7);
                let col = if moss_tuft {
                    pal.grass_dark
                } else if sf < 0.52 {
                    pal.stone_dark
                } else if lx == 0 || ly == 0 {
                    // Subtle weathered grout seam
                    if hash2(x, y, 623).is_multiple_of(5) {
                        pal.grass_shadow
                    } else {
                        pal.stone_dark
                    }
                } else if (ly == 1 && lx < 5) || stone_id == 0 {
                    pal.stone_hi
                } else if stone_id == 3 {
                    pal.stone_dark
                } else {
                    pal.stone_mid
                };
                put(&mut rgba, w, h, x, y, col);
            }
        }
    }

    // 5. Sculpted 3/4 Elevated Storybook Hills (`^`) — bright sunlit domes with stepped southern
    //    terraced slopes so they pop upward off the map!
    let is_hill = |t: OverworldTile| t == OverworldTile::Hill;
    let mut hill_f = vec![0.0_f32; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let v = sample_tile_field(world, x as f32 + 0.5, y as f32 + 0.5, is_hill)
                + (fbm(x as f32 / 14.0, y as f32 / 14.0, 701) - 0.5) * 0.18;
            hill_f[(y * w + x) as usize] = v.clamp(0.0, 1.0);
        }
    }
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let v = hill_f[idx];
            if !land_mask[idx] {
                continue;
            }
            if v < 0.38 {
                if y >= 3 && hill_f[((y - 3) * w + x) as usize] >= 0.40 {
                    blend_shadow(&mut rgba, w, h, x, y, 54);
                }
                continue;
            }
            let edge = (x > 0 && hill_f[idx - 1] < 0.38)
                || (x + 1 < w && hill_f[idx + 1] < 0.38)
                || (y > 0 && hill_f[idx - w as usize] < 0.38)
                || (y + 1 < h && hill_f[idx + w as usize] < 0.38);
            // Measure how close to the southern base skirt we are (elevated 3/4 terrace look!)
            let south_skirt_2 = y + 2 < h && hill_f[((y + 2) * w + x) as usize] < 0.38;
            let south_skirt_5 = y + 5 < h && hill_f[((y + 5) * w + x) as usize] < 0.38;
            let north_crest = y >= 2 && hill_f[((y - 2) * w + x) as usize] < 0.56;
            let dith = bayer2(x, y);
            let col = if edge {
                pal.hill_outline
            } else if south_skirt_2 {
                // Dark shaded lower grassy bank
                pal.hill_shadow
            } else if south_skirt_5 {
                // Mid terraced slope with subtle vertical grass streaks
                if (x + (y / 2)) % 4 == 0 {
                    pal.hill_shadow
                } else {
                    pal.hill_mid
                }
            } else if north_crest || v + dith * 0.10 > 0.72 {
                pal.hill_crest
            } else if v + dith * 0.10 > 0.52 {
                pal.hill_hi
            } else {
                pal.hill_mid
            };
            put(&mut rgba, w, h, x, y, col);
        }
    }

    // 6. Sculpted Rocky Mountain Ridges / Plateaus (`r`) — organic mossy mesa caps + striated cliffs!
    let is_ridge = |t: OverworldTile| t == OverworldTile::Ridge;
    let mut ridge_f = vec![0.0_f32; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let v = sample_tile_field(world, x as f32 + 0.5, y as f32 + 0.5, is_ridge)
                + (fbm(x as f32 / 12.0, y as f32 / 12.0, 801) - 0.5) * 0.20;
            ridge_f[(y * w + x) as usize] = v.clamp(0.0, 1.0);
        }
    }
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let v = ridge_f[idx];
            if v < 0.40 {
                if land_mask[idx] && y >= 4 && ridge_f[((y - 4) * w + x) as usize] >= 0.42 {
                    blend_shadow(&mut rgba, w, h, x, y, 64);
                }
                continue;
            }
            let south_cliff = y + 6 < h && ridge_f[((y + 6) * w + x) as usize] < 0.40;
            let south_lip = y + 7 < h && ridge_f[((y + 7) * w + x) as usize] < 0.40 && !south_cliff;
            let edge = (x > 0 && ridge_f[idx - 1] < 0.40)
                || (x + 1 < w && ridge_f[idx + 1] < 0.40)
                || (y > 0 && ridge_f[idx - w as usize] < 0.40)
                || (y + 1 < h && ridge_f[idx + w as usize] < 0.40);
            let crack = hash2(x / 5, 0, 811) % 3;
            let col = if edge {
                pal.ridge_out
            } else if south_cliff {
                // Vertical striated rock cliff face
                if (y + 1 < h && ridge_f[((y + 1) * w + x) as usize] < 0.40)
                    || (x + (crack as i32)) % 6 == 0
                {
                    pal.ridge_dark
                } else if (x + (crack as i32)) % 6 == 1 {
                    pal.ridge_hi
                } else {
                    pal.ridge_mid
                }
            } else if south_lip {
                pal.grass_shadow
            } else {
                // Organic mossy plateau cap matching meadow dither (no mechanical diagonal stripes)
                let cap_n =
                    fbm(x as f32 / 14.0, y as f32 / 14.0, 823) + (bayer2(x, y) - 0.3) * 0.14;
                if cap_n > 0.66 {
                    pal.grass_bright
                } else if cap_n > 0.45 {
                    pal.ridge_cap
                } else {
                    pal.grass_mid
                }
            };
            put(&mut rgba, w, h, x, y, col);
        }
    }

    // 7. Wildflower Meadows (`,`) — scattered organic storybook blooms.
    for r in 0..world.height {
        for c in 0..world.width {
            if world.tile(c, r) != OverworldTile::Flowers {
                continue;
            }
            for k in 0..5 {
                let fx = c * TILE_PX + 2 + (hash2(c * 7 + k, r * 11, 901) % 12) as i32;
                let fy = r * TILE_PX + 2 + (hash2(c * 13, r * 17 + k, 907) % 12) as i32;
                if fx < 1 || fy < 1 || fx + 1 >= w || fy + 1 >= h {
                    continue;
                }
                if !land_mask[(fy * w + fx) as usize] {
                    continue;
                }
                let variant = (hash2(fx, fy, 911) % 3) as u8;
                let petal = match variant {
                    0 => pal.flower_a,
                    1 => pal.flower_b,
                    _ => pal.flower_c,
                };
                put(&mut rgba, w, h, fx, fy + 1, pal.grass_shadow);
                put(&mut rgba, w, h, fx - 1, fy, petal);
                put(&mut rgba, w, h, fx + 1, fy, petal);
                put(&mut rgba, w, h, fx, fy - 1, petal);
                put(&mut rgba, w, h, fx, fy, pal.win_glow);
                flowers.push((fx as i16, fy as i16, variant));
            }
        }
    }

    // 8. Bridges (`=`) — arched timber/moonstone spans with handrails & water shadows!
    for r in 0..world.height {
        for c in 0..world.width {
            if world.tile(c, r) != OverworldTile::Bridge {
                continue;
            }
            let bx = c * TILE_PX;
            let by = r * TILE_PX;
            // Water shadow underneath bridge
            for dy in 12..17 {
                for dx in -1..17 {
                    blend_shadow(&mut rgba, w, h, bx + dx, by + dy, 70);
                }
            }
            // Bridge body: horizontal planks with raised side rails
            for dx in -2..18 {
                let x = bx + dx;
                let arch = if (3..=12).contains(&dx) { -1 } else { 0 };
                put(&mut rgba, w, h, x, by + 2 + arch, pal.wood_out);
                put(&mut rgba, w, h, x, by + 3 + arch, pal.wood_hi);
                put(&mut rgba, w, h, x, by + 4 + arch, pal.wood_out);
                for py in 5..11 {
                    let seam = dx.rem_euclid(4) == 0;
                    let c_plank = if seam {
                        pal.wood_dark
                    } else if py == 5 {
                        pal.wood_hi
                    } else if py == 10 {
                        pal.wood_dark
                    } else {
                        pal.wood_mid
                    };
                    put(&mut rgba, w, h, x, by + py + arch, c_plank);
                }
                put(&mut rgba, w, h, x, by + 11 + arch, pal.wood_out);
                put(&mut rgba, w, h, x, by + 12 + arch, pal.wood_mid);
                put(&mut rgba, w, h, x, by + 13 + arch, pal.wood_out);
                if dx.rem_euclid(5) == 0 {
                    for py in 1..5 {
                        put(&mut rgba, w, h, x, by + py + arch, pal.wood_out);
                        put(&mut rgba, w, h, x + 1, by + py + arch, pal.wood_hi);
                    }
                    for py in 10..14 {
                        put(&mut rgba, w, h, x, by + py + arch, pal.wood_out);
                        put(&mut rgba, w, h, x + 1, by + py + arch, pal.wood_mid);
                    }
                }
            }
        }
    }

    // 9. Continuous Multi-Scale Overlapping Storybook Forest Canopies (`T` and `t`)!
    // Collect jittered crowns sorted top-to-bottom so trees overlap organically with ZERO grid!
    struct TreeCrown {
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        show_trunk: bool,
    }
    let mut crowns = Vec::new();
    for r in 0..world.height {
        for c in 0..world.width {
            match world.tile(c, r) {
                OverworldTile::Forest => {
                    let south_open = world.tile(c, r + 1) != OverworldTile::Forest;
                    // 3 overlapping jittered crowns per Forest cell fuse into a lush woodland!
                    for k in 0..3 {
                        let jx = (hash_f(c * 13 + k, r * 17, 1001) - 0.5) * 11.0;
                        let jy = (hash_f(c * 19, r * 23 + k, 1009) - 0.5) * 10.0;
                        let rad = 6.2 + hash_f(c * 7 + k, r * 5, 1013) * 3.4;
                        let cx = (c * TILE_PX + 8) as f32 + jx;
                        let cy = (r * TILE_PX + 7) as f32 + jy;
                        crowns.push(TreeCrown {
                            cx,
                            cy,
                            rx: rad,
                            ry: rad * 0.88,
                            show_trunk: south_open && jy > 0.0,
                        });
                    }
                }
                OverworldTile::Tree => {
                    let jx = (hash_f(c * 11, r * 7, 1021) - 0.5) * 3.0;
                    let jy = (hash_f(c * 5, r * 13, 1031) - 0.5) * 3.0;
                    let rad = 6.5 + hash_f(c, r, 1039) * 1.8;
                    crowns.push(TreeCrown {
                        cx: (c * TILE_PX + 8) as f32 + jx,
                        cy: (r * TILE_PX + 6) as f32 + jy,
                        rx: rad,
                        ry: rad * 0.86,
                        show_trunk: true,
                    });
                }
                _ => {}
            }
        }
    }
    crowns.sort_by(|a, b| a.cy.total_cmp(&b.cy));

    // Pass A: Unified ground shadows beneath all trees
    for tr in &crowns {
        fill_ellipse(
            &mut rgba,
            w,
            h,
            tr.cx + 1.5,
            tr.cy + tr.ry + 2.5,
            tr.rx * 0.88,
            tr.ry * 0.45,
            [20, 42, 34, 72],
        );
    }
    // Pass B: Trunks for standalone trees & southern woodland edges
    for tr in &crowns {
        if !tr.show_trunk {
            continue;
        }
        let tx = tr.cx.round() as i32;
        let ty = (tr.cy + tr.ry * 0.65).round() as i32;
        for dy in 0..5 {
            put(&mut rgba, w, h, tx - 2, ty + dy, pal.tree_out);
            put(&mut rgba, w, h, tx - 1, ty + dy, pal.trunk_hi);
            put(&mut rgba, w, h, tx, ty + dy, pal.trunk_mid);
            put(&mut rgba, w, h, tx + 1, ty + dy, pal.trunk_dark);
            put(&mut rgba, w, h, tx + 2, ty + dy, pal.tree_out);
        }
    }
    // Pass C: Fluffy multi-lobe 16-bit storybook leafy canopies (not smooth geometric spheres!).
    let draw_leafy_crown = |rgba: &mut [u8], cx: f32, cy: f32, rx: f32, ry: f32, seed: u32| {
        // 4 overlapping leafy bough lobes form a scalloped organic cloud silhouette
        let lobes = [
            (cx, cy - ry * 0.28, rx * 0.68, ry * 0.62),
            (cx - rx * 0.46, cy + ry * 0.08, rx * 0.58, ry * 0.54),
            (cx + rx * 0.44, cy + ry * 0.10, rx * 0.58, ry * 0.54),
            (cx, cy + ry * 0.24, rx * 0.72, ry * 0.54),
        ];
        // Outer outline around combined lobes
        for &(lx, ly, lrx, lry) in &lobes {
            fill_ellipse(rgba, w, h, lx, ly, lrx + 1.0, lry + 1.0, pal.tree_out);
        }
        // Deep pine canopy shadow base
        for &(lx, ly, lrx, lry) in &lobes {
            fill_ellipse(rgba, w, h, lx, ly, lrx, lry, pal.tree_shadow);
        }
        // Lower-mid shaded foliage
        for &(lx, ly, lrx, lry) in &lobes {
            fill_ellipse(
                rgba,
                w,
                h,
                lx - 0.5,
                ly - 0.8,
                lrx * 0.90,
                lry * 0.86,
                pal.tree_dark,
            );
        }
        // Rich mid-canopy leafy puffs
        for &(lx, ly, lrx, lry) in &lobes[..3] {
            fill_ellipse(
                rgba,
                w,
                h,
                lx - 0.6,
                ly - 1.4,
                lrx * 0.78,
                lry * 0.74,
                pal.tree_mid,
            );
        }
        // Sunlit top-left leafy highlight clusters
        fill_ellipse(
            rgba,
            w,
            h,
            cx - rx * 0.14,
            cy - ry * 0.34,
            rx * 0.48,
            ry * 0.36,
            pal.tree_hi,
        );
        fill_ellipse(
            rgba,
            w,
            h,
            cx - rx * 0.46,
            cy - ry * 0.06,
            rx * 0.34,
            ry * 0.26,
            pal.tree_hi,
        );
        // Crisp sunlit leaf-tip sparkles
        fill_ellipse(
            rgba,
            w,
            h,
            cx - rx * 0.22,
            cy - ry * 0.44,
            rx * 0.24,
            ry * 0.18,
            pal.tree_sun,
        );
        // Subtle 1px scalloped foliage texture pips
        for k in 0..4 {
            let px = (cx + (hash_f(k, seed as i32, 1103) - 0.5) * rx * 1.1).round() as i32;
            let py = (cy + (hash_f(seed as i32, k, 1109) - 0.5) * ry * 0.8).round() as i32;
            put(rgba, w, h, px, py, pal.tree_hi);
            put(rgba, w, h, px, py + 1, pal.tree_dark);
        }
    };

    for (i, tr) in crowns.iter().enumerate() {
        draw_leafy_crown(&mut rgba, tr.cx, tr.cy, tr.rx, tr.ry, i as u32);
    }

    // 10. Multi-Tile Hand-Crafted Landmarks: Fox Cottage (`H`) & Ancient Moon Ruins (`m`).
    let mut chimneys = Vec::new();
    for r in 0..world.height {
        for c in 0..world.width {
            let cx = c * TILE_PX + 8;
            let cy = r * TILE_PX + 8;
            match world.tile(c, r) {
                OverworldTile::Camp => {
                    draw_cottage(&mut rgba, w, h, cx, cy, &pal);
                    chimneys.push(((cx + 6) as f32, (cy - 12) as f32));
                }
                OverworldTile::Ruins => {
                    draw_moon_ruins(&mut rgba, w, h, cx, cy, &pal);
                }
                _ => {}
            }
        }
    }

    BakedWorldCanvas {
        width: w as u32,
        height: h as u32,
        rgba,
        shore_foam,
        water_glints,
        chimneys,
        flowers,
    }
}

/// Detailed 22x22 storybook Fox Camp cottage with chimney, warm window, and garden shadow.
fn draw_cottage(rgba: &mut [u8], w: i32, h: i32, cx: i32, cy: i32, pal: &Palette) {
    // Soft ground shadow
    fill_ellipse(
        rgba,
        w,
        h,
        cx as f32 + 1.0,
        cy as f32 + 6.0,
        11.0,
        4.5,
        [20, 32, 28, 76],
    );
    // Stone chimney on upper-right roof
    for dy in -12..=-5 {
        for dx in 4..=8 {
            let col = if dx == 4 || dx == 8 || dy == -12 {
                pal.wood_out
            } else if dx == 5 {
                pal.stone_hi
            } else {
                pal.stone_mid
            };
            put(rgba, w, h, cx + dx, cy + dy, col);
        }
    }
    // Cream timber-framed walls
    for dy in -2..=6 {
        for dx in -7..=7 {
            let col = if dx == -7 || dx == 7 || dy == 6 {
                pal.wood_out
            } else if dy == 5 {
                pal.stone_dark
            } else if dx <= -4 {
                pal.wall_hi
            } else {
                pal.wall_mid
            };
            put(rgba, w, h, cx + dx, cy + dy, col);
        }
    }
    // Cozy arched door + glowing warm window
    for dy in 1..=5 {
        for dx in -2..=1 {
            let col = if dx == -2 || dx == 1 || dy == 1 {
                pal.wood_out
            } else {
                pal.wood_dark
            };
            put(rgba, w, h, cx + dx, cy + dy, col);
        }
    }
    for dy in 0..=3 {
        for dx in 3..=5 {
            let col = if dx == 3 || dy == 0 {
                pal.wood_out
            } else {
                pal.win_glow
            };
            put(rgba, w, h, cx + dx, cy + dy, col);
        }
    }
    // Pitched shingled terracotta / twilight roof with overhanging eaves
    for row in 0..=8 {
        let half = row + 2;
        let y = cy - 10 + row;
        for dx in -half..=half {
            let col = if dx == -half || dx == half || row == 0 || row == 8 {
                pal.wood_out
            } else if dx < -1 && row < 6 {
                pal.roof_hi
            } else if (dx + row) % 3 == 0 {
                pal.roof_dark
            } else {
                pal.roof_mid
            };
            put(rgba, w, h, cx + dx, y, col);
        }
    }
}

/// Detailed 18x20 weathered ancient standing stones with glowing lunar crescent carving.
fn draw_moon_ruins(rgba: &mut [u8], w: i32, h: i32, cx: i32, cy: i32, pal: &Palette) {
    fill_ellipse(
        rgba,
        w,
        h,
        cx as f32 + 1.0,
        cy as f32 + 6.0,
        8.5,
        3.5,
        [20, 28, 42, 72],
    );
    // Twin weathered stone pillars + lintel arch
    for dy in -8_i32..=5 {
        for dx in -6_i32..=6 {
            let in_left = (-6..=-2).contains(&dx);
            let in_right = (2..=6).contains(&dx);
            let in_top = dy <= -3 && dx.abs() <= 6;
            if !(in_left || in_right || in_top) {
                continue;
            }
            let border = dy == -8
                || dy == 5
                || dx == -6
                || dx == 6
                || (!in_top && (dx == -2 || dx == 2))
                || (dy == -3 && dx.abs() < 2);
            let col = if border {
                pal.stone_out
            } else if dy == -7 && dx.abs() <= 4 {
                pal.grass_mid // mossy cap!
            } else if dy == -5 && dx.abs() <= 2 {
                pal.rune_glow // glowing crescent carving!
            } else if dx < 0 {
                pal.stone_hi
            } else if (dx + dy) % 3 == 0 {
                pal.stone_dark
            } else {
                pal.stone_mid
            };
            put(rgba, w, h, cx + dx, cy + dy, col);
        }
    }
}

/// Sample a smooth cubic spline through pixel waypoints at uniform ~1.5 px arc spacing so
/// long and short segments alike draw silky, unbroken roads.
pub fn sample_smooth_spline(pts: &[(i32, i32)], min_steps_per_seg: usize) -> Vec<(f32, f32)> {
    if pts.len() < 2 {
        return pts.iter().map(|&(x, y)| (x as f32, y as f32)).collect();
    }
    let mut out = Vec::new();
    let n = pts.len();
    for i in 0..(n - 1) {
        let p0 = if i == 0 { pts[0] } else { pts[i - 1] };
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = if i + 2 >= n { pts[n - 1] } else { pts[i + 2] };
        let dx = (p2.0 - p1.0) as f32;
        let dy = (p2.1 - p1.1) as f32;
        let seg_px = (dx * dx + dy * dy).sqrt();
        let steps = ((seg_px / 1.5).ceil() as usize)
            .max(min_steps_per_seg)
            .max(2);
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let cat = |a: i32, b: i32, c: i32, d: i32| -> f32 {
                let (a, b, c, d) = (a as f32, b as f32, c as f32, d as f32);
                0.5 * ((2.0 * b)
                    + (-a + c) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            out.push((cat(p0.0, p1.0, p2.0, p3.0), cat(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    let last = *pts.last().unwrap();
    out.push((last.0 as f32, last.1 as f32));
    out
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn bakes_organic_worlds_with_coastal_features_and_splines() {
        for (id, ron) in [
            (
                "sunlit-meadow",
                include_str!("../../../content/worlds/sunlit-meadow.ron"),
            ),
            (
                "moonlit-ridge",
                include_str!("../../../content/worlds/moonlit-ridge.ron"),
            ),
        ] {
            let world = WorldMap::parse(ron).expect("valid world");
            let baked = bake_world_canvas(&world);
            assert_eq!(baked.width, world.width_px() as u32);
            assert_eq!(baked.height, world.height_px() as u32);
            assert_eq!(baked.rgba.len(), (baked.width * baked.height * 4) as usize);
            assert!(!baked.shore_foam.is_empty());
            assert!(!baked.water_glints.is_empty());
            if id == "sunlit-meadow" {
                assert!(!baked.chimneys.is_empty());
            }
            if let Ok(dir) = std::env::var("SUPERLUNA_DUMP_MAPS") {
                // Composite spline roads onto a preview copy so we can inspect the full layout.
                let mut preview = baked.rgba.clone();
                let w = baked.width as i32;
                let h = baked.height as i32;
                for edge in &world.edges {
                    let pts = sample_smooth_spline(&world.edge_points_px(edge), 14);
                    for &(px, py) in &pts {
                        fill_ellipse(&mut preview, w, h, px, py, 3.2, 3.2, [92, 58, 36, 255]);
                    }
                    for &(px, py) in &pts {
                        fill_ellipse(&mut preview, w, h, px, py, 2.1, 2.1, [224, 192, 136, 255]);
                    }
                }
                for node in &world.nodes {
                    let (nx, ny) = node.center_px();
                    fill_ellipse(
                        &mut preview,
                        w,
                        h,
                        nx as f32,
                        ny as f32,
                        5.5,
                        4.5,
                        [68, 38, 22, 255],
                    );
                    fill_ellipse(
                        &mut preview,
                        w,
                        h,
                        nx as f32,
                        ny as f32,
                        4.2,
                        3.2,
                        [246, 204, 96, 255],
                    );
                }
                let out = std::path::Path::new(&dir).join(format!("{id}_{w}x{h}.rgba"));
                std::fs::write(out, &preview).expect("write map preview");
            }
        }
    }
}
