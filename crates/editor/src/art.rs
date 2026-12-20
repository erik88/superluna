use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use std::path::Path;
use superluna_core::{SlopeKind, TILE_PX, WorldTheme};

pub struct ThemeTextures {
    pub tiles: TextureHandle,
    pub semisolids: TextureHandle,
    pub slopes: TextureHandle,
    pub sky: TextureHandle,
}

pub struct EditorArt {
    pub meadow: ThemeTextures,
    pub twilight: ThemeTextures,
    pub overworld: TextureHandle,
    pub fox: TextureHandle,
    pub walker: TextureHandle,
    pub hopper: TextureHandle,
    pub roller: TextureHandle,
    pub stone: TextureHandle,
    pub bird: TextureHandle,
    pub coins: TextureHandle,
}

impl EditorArt {
    pub fn load(ctx: &egui::Context, content_dir: &Path) -> Result<Self, String> {
        let load = |rel: &str| load_png_texture(ctx, &content_dir.join(rel), rel);
        Ok(Self {
            meadow: ThemeTextures {
                tiles: load("tilesets/meadow.png")?,
                semisolids: load("tilesets/semisolids.png")?,
                slopes: load("tilesets/slopes.png")?,
                sky: load("tilesets/meadow_sky.png")?,
            },
            twilight: ThemeTextures {
                tiles: load("tilesets/moonlit.png")?,
                semisolids: load("tilesets/moonlit_semisolids.png")?,
                slopes: load("tilesets/moonlit_slopes.png")?,
                sky: load("tilesets/moonlit_sky.png")?,
            },
            overworld: load("tilesets/overworld.png")?,
            fox: load("sprites/fox.png")?,
            walker: load("sprites/walker.png")?,
            hopper: load("sprites/hopper.png")?,
            roller: load("sprites/roller.png")?,
            stone: load("sprites/stone.png")?,
            bird: load("sprites/bird.png")?,
            coins: load("sprites/coins.png")?,
        })
    }

    pub fn theme(&self, theme: WorldTheme) -> &ThemeTextures {
        match theme {
            WorldTheme::Meadow => &self.meadow,
            WorldTheme::Twilight => &self.twilight,
        }
    }
}

fn load_png_texture(ctx: &egui::Context, path: &Path, name: &str) -> Result<TextureHandle, String> {
    let file =
        std::fs::File::open(path).map_err(|e| format!("failed to open {}: {e}", path.display()))?;
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("failed to decode {}: {e}", path.display()))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("failed to read frame {}: {e}", path.display()))?;
    let bytes = &buf[..info.buffer_size()];
    let (w, h) = (info.width as usize, info.height as usize);
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(w * h * 4);
            for chunk in bytes.as_chunks::<3>().0 {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(w * h * 4);
            for chunk in bytes.as_chunks::<2>().0 {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(w * h * 4);
            for &g in bytes {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        other => {
            return Err(format!(
                "unsupported PNG color type {other:?} in {}",
                path.display()
            ));
        }
    };
    let image = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
    Ok(ctx.load_texture(name, image, TextureOptions::NEAREST))
}

/// Draw a pixel sub-rectangle of `tex` onto `dest` with crisp nearest-neighbor filtering.
pub fn draw_sub_rect(
    painter: &egui::Painter,
    tex: &TextureHandle,
    src_px: Rect,
    dest: Rect,
    tint: Color32,
) {
    let size = tex.size_vec2();
    let uv = Rect::from_min_max(
        Pos2::new(src_px.min.x / size.x, src_px.min.y / size.y),
        Pos2::new(src_px.max.x / size.x, src_px.max.y / size.y),
    );
    painter.image(tex.id(), dest, uv, tint);
}

pub fn tile_src(tx: i32, ty: i32) -> Rect {
    let t = TILE_PX as f32;
    Rect::from_min_size(Pos2::new(tx as f32 * t, ty as f32 * t), Vec2::splat(t))
}

pub fn slope_tile_col(kind: SlopeKind) -> i32 {
    match kind {
        SlopeKind::SteepUp => 0,
        SlopeKind::SteepDown => 1,
        SlopeKind::GentleUpLow => 2,
        SlopeKind::GentleUpHigh => 3,
        SlopeKind::GentleDownHigh => 4,
        SlopeKind::GentleDownLow => 5,
    }
}
