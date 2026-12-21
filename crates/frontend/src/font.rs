//! Crisp original 16-bit pixel bitmap font rendered onto the native `256×224` target.
//!
//! All printable ASCII glyphs (`' '..='~'`) are authored as proportional pixel bitmaps on an
//! 8-pixel cell grid (7 px cap height + 1 px descender row, tabular 5 px digits so timers and
//! counters never jitter horizontally), baked once into a single `FilterMode::Nearest` texture
//! atlas, and drawn strictly at integer pixel coordinates.

use macroquad::prelude::*;

/// First printable ASCII code point in the glyph table (`' '`).
pub const FIRST_CHAR: u8 = b' ';
/// Last printable ASCII code point in the glyph table (`'~'`).
pub const LAST_CHAR: u8 = b'~';
/// Total number of printable ASCII glyphs (`' '..='~'`).
pub const GLYPH_COUNT: usize = (LAST_CHAR - FIRST_CHAR + 1) as usize;

/// Visual cap height of uppercase letters and digits in 1× pixels (rows `0..7`).
pub const CAP_HEIGHT: u32 = 7;
/// Full glyph cell height in 1× pixels, including the 1 px descender row (row `7`).
pub const LINE_HEIGHT: u32 = 8;
/// Horizontal pixel gap between adjacent glyphs at 1× scale.
pub const GLYPH_SPACING: u32 = 1;
/// Vertical pixel gap between wrapped/multiline lines at 1× scale.
pub const LINE_GAP: u32 = 2;

/// Maximum ink width supported by a single glyph in 1× pixels.
const MAX_GLYPH_W: usize = 6;
/// Atlas cell pitch in texels (includes transparent guard margin to prevent UV bleed).
const ATLAS_CELL_W: usize = 8;
const ATLAS_CELL_H: usize = 8;
const ATLAS_COLS: usize = 16;
const ATLAS_ROWS: usize = GLYPH_COUNT.div_ceil(ATLAS_COLS);
const ATLAS_W: usize = ATLAS_COLS * ATLAS_CELL_W;
const ATLAS_H: usize = ATLAS_ROWS * ATLAS_CELL_H;

/// Compact bitmap representation of a single proportional pixel glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    /// Ink width of the glyph in 1× pixels (`1..=6`).
    pub width: u8,
    /// 8 rows of packed pixel bits; bit `col` (`0..width`) is lit when set.
    pub rows: [u8; LINE_HEIGHT as usize],
}

impl Glyph {
    /// Returns whether the pixel at `(col, row)` is lit.
    #[inline]
    pub const fn pixel(self, col: usize, row: usize) -> bool {
        if col >= self.width as usize || row >= LINE_HEIGHT as usize {
            return false;
        }
        ((self.rows[row] >> col) & 1) != 0
    }

    /// Count of lit pixels in this glyph.
    #[cfg(test)]
    pub const fn lit_pixels(self) -> u32 {
        let mut count = 0;
        let mut r = 0;
        while r < LINE_HEIGHT as usize {
            count += self.rows[r].count_ones();
            r += 1;
        }
        count
    }
}

/// Compile-time glyph builder from visual 8-row ASCII art (`'#'` lit, `'.'` transparent).
const fn glyph(rows: [&str; 8]) -> Glyph {
    let w = rows[0].len();
    assert!(w >= 1 && w <= MAX_GLYPH_W, "glyph width must be 1..=6");
    let mut packed = [0u8; 8];
    let mut r = 0;
    while r < 8 {
        let bytes = rows[r].as_bytes();
        assert!(bytes.len() == w, "all glyph rows must share the same width");
        let mut bits = 0u8;
        let mut c = 0;
        while c < w {
            match bytes[c] {
                b'#' => bits |= 1u8 << c,
                b'.' => {}
                _ => panic!("glyph bitmap may only contain '#' or '.'"),
            }
            c += 1;
        }
        packed[r] = bits;
        r += 1;
    }
    Glyph {
        width: w as u8,
        rows: packed,
    }
}

/// Original proportional 16-bit storybook pixel font table for ASCII `' '` (`0x20`)..=`'~'` (`0x7E`).
#[rustfmt::skip]
const GLYPHS: [Glyph; GLYPH_COUNT] = [
    // 0x20 ' ' (space: 2 px + 1 px spacing on each side = 4 px between words)
    glyph([
        "..",
        "..",
        "..",
        "..",
        "..",
        "..",
        "..",
        "..",
    ]),
    // 0x21 '!'
    glyph([
        "#",
        "#",
        "#",
        "#",
        "#",
        ".",
        "#",
        ".",
    ]),
    // 0x22 '"'
    glyph([
        "#.#",
        "#.#",
        "...",
        "...",
        "...",
        "...",
        "...",
        "...",
    ]),
    // 0x23 '#'
    glyph([
        ".#.#.",
        "#####",
        ".#.#.",
        ".#.#.",
        "#####",
        ".#.#.",
        ".....",
        ".....",
    ]),
    // 0x24 '$'
    glyph([
        "..#..",
        ".####",
        "#.#..",
        ".###.",
        "..#.#",
        "####.",
        "..#..",
        ".....",
    ]),
    // 0x25 '%'
    glyph([
        "##..#",
        "##.#.",
        "..#..",
        ".#...",
        "#.##.",
        "..##.",
        ".....",
        ".....",
    ]),
    // 0x26 '&'
    glyph([
        ".##..",
        "#..#.",
        ".##..",
        "#.#.#",
        "#..#.",
        "#..#.",
        ".##.#",
        ".....",
    ]),
    // 0x27 '\''
    glyph([
        "#",
        "#",
        ".",
        ".",
        ".",
        ".",
        ".",
        ".",
    ]),
    // 0x28 '('
    glyph([
        ".#",
        "#.",
        "#.",
        "#.",
        "#.",
        "#.",
        ".#",
        "..",
    ]),
    // 0x29 ')'
    glyph([
        "#.",
        ".#",
        ".#",
        ".#",
        ".#",
        ".#",
        "#.",
        "..",
    ]),
    // 0x2A '*'
    glyph([
        ".....",
        "..#..",
        "#.#.#",
        ".###.",
        "#.#.#",
        "..#..",
        ".....",
        ".....",
    ]),
    // 0x2B '+'
    glyph([
        "...",
        "...",
        ".#.",
        "###",
        ".#.",
        "...",
        "...",
        "...",
    ]),
    // 0x2C ','
    glyph([
        "..",
        "..",
        "..",
        "..",
        "..",
        ".#",
        ".#",
        "#.",
    ]),
    // 0x2D '-'
    glyph([
        "...",
        "...",
        "...",
        "###",
        "...",
        "...",
        "...",
        "...",
    ]),
    // 0x2E '.'
    glyph([
        ".",
        ".",
        ".",
        ".",
        ".",
        ".",
        "#",
        ".",
    ]),
    // 0x2F '/'
    glyph([
        "..#",
        "..#",
        ".#.",
        ".#.",
        ".#.",
        "#..",
        "#..",
        "...",
    ]),
    // 0x30 '0' (tabular 5 px)
    glyph([
        ".###.",
        "#..##",
        "#.#.#",
        "#.#.#",
        "##..#",
        "#...#",
        ".###.",
        ".....",
    ]),
    // 0x31 '1' (tabular 5 px)
    glyph([
        "..#..",
        ".##..",
        "..#..",
        "..#..",
        "..#..",
        "..#..",
        ".###.",
        ".....",
    ]),
    // 0x32 '2' (tabular 5 px)
    glyph([
        ".###.",
        "#...#",
        "....#",
        "..##.",
        ".#...",
        "#....",
        "#####",
        ".....",
    ]),
    // 0x33 '3' (tabular 5 px)
    glyph([
        ".###.",
        "#...#",
        "....#",
        "..##.",
        "....#",
        "#...#",
        ".###.",
        ".....",
    ]),
    // 0x34 '4' (tabular 5 px)
    glyph([
        "...#.",
        "..##.",
        ".#.#.",
        "#..#.",
        "#####",
        "...#.",
        "...#.",
        ".....",
    ]),
    // 0x35 '5' (tabular 5 px)
    glyph([
        "#####",
        "#....",
        "####.",
        "....#",
        "....#",
        "#...#",
        ".###.",
        ".....",
    ]),
    // 0x36 '6' (tabular 5 px)
    glyph([
        ".###.",
        "#....",
        "####.",
        "#...#",
        "#...#",
        "#...#",
        ".###.",
        ".....",
    ]),
    // 0x37 '7' (tabular 5 px)
    glyph([
        "#####",
        "....#",
        "...#.",
        "..#..",
        ".#...",
        ".#...",
        ".#...",
        ".....",
    ]),
    // 0x38 '8' (tabular 5 px)
    glyph([
        ".###.",
        "#...#",
        "#...#",
        ".###.",
        "#...#",
        "#...#",
        ".###.",
        ".....",
    ]),
    // 0x39 '9' (tabular 5 px)
    glyph([
        ".###.",
        "#...#",
        "#...#",
        ".####",
        "....#",
        "...#.",
        ".##..",
        ".....",
    ]),
    // 0x3A ':'
    glyph([
        ".",
        ".",
        "#",
        ".",
        ".",
        "#",
        ".",
        ".",
    ]),
    // 0x3B ';'
    glyph([
        "..",
        "..",
        ".#",
        "..",
        "..",
        ".#",
        ".#",
        "#.",
    ]),
    // 0x3C '<'
    glyph([
        "...",
        "..#",
        ".#.",
        "#..",
        ".#.",
        "..#",
        "...",
        "...",
    ]),
    // 0x3D '='
    glyph([
        "...",
        "...",
        "###",
        "...",
        "###",
        "...",
        "...",
        "...",
    ]),
    // 0x3E '>'
    glyph([
        "...",
        "#..",
        ".#.",
        "..#",
        ".#.",
        "#..",
        "...",
        "...",
    ]),
    // 0x3F '?'
    glyph([
        ".##.",
        "#..#",
        "...#",
        "..#.",
        ".#..",
        "....",
        ".#..",
        "....",
    ]),
    // 0x40 '@'
    glyph([
        ".###.",
        "#...#",
        "#.##.",
        "#.#.#",
        "#.##.",
        "#....",
        ".###.",
        ".....",
    ]),
    // 0x41 'A'
    glyph([
        ".###.",
        "#...#",
        "#...#",
        "#####",
        "#...#",
        "#...#",
        "#...#",
        ".....",
    ]),
    // 0x42 'B'
    glyph([
        "####.",
        "#...#",
        "#...#",
        "####.",
        "#...#",
        "#...#",
        "####.",
        ".....",
    ]),
    // 0x43 'C'
    glyph([
        ".###.",
        "#...#",
        "#....",
        "#....",
        "#....",
        "#...#",
        ".###.",
        ".....",
    ]),
    // 0x44 'D'
    glyph([
        "####.",
        "#...#",
        "#...#",
        "#...#",
        "#...#",
        "#...#",
        "####.",
        ".....",
    ]),
    // 0x45 'E'
    glyph([
        "#####",
        "#....",
        "#....",
        "####.",
        "#....",
        "#....",
        "#####",
        ".....",
    ]),
    // 0x46 'F'
    glyph([
        "#####",
        "#....",
        "#....",
        "####.",
        "#....",
        "#....",
        "#....",
        ".....",
    ]),
    // 0x47 'G'
    glyph([
        ".###.",
        "#...#",
        "#....",
        "#..##",
        "#...#",
        "#...#",
        ".###.",
        ".....",
    ]),
    // 0x48 'H'
    glyph([
        "#...#",
        "#...#",
        "#...#",
        "#####",
        "#...#",
        "#...#",
        "#...#",
        ".....",
    ]),
    // 0x49 'I'
    glyph([
        "###",
        ".#.",
        ".#.",
        ".#.",
        ".#.",
        ".#.",
        "###",
        "...",
    ]),
    // 0x4A 'J'
    glyph([
        "..##",
        "...#",
        "...#",
        "...#",
        "#..#",
        "#..#",
        ".##.",
        "....",
    ]),
    // 0x4B 'K'
    glyph([
        "#...#",
        "#..#.",
        "#.#..",
        "##...",
        "#.#..",
        "#..#.",
        "#...#",
        ".....",
    ]),
    // 0x4C 'L'
    glyph([
        "#...",
        "#...",
        "#...",
        "#...",
        "#...",
        "#...",
        "####",
        "....",
    ]),
    // 0x4D 'M'
    glyph([
        "#...#",
        "##.##",
        "#.#.#",
        "#.#.#",
        "#...#",
        "#...#",
        "#...#",
        ".....",
    ]),
    // 0x4E 'N'
    glyph([
        "#...#",
        "##..#",
        "#.#.#",
        "#..##",
        "#...#",
        "#...#",
        "#...#",
        ".....",
    ]),
    // 0x4F 'O'
    glyph([
        ".###.",
        "#...#",
        "#...#",
        "#...#",
        "#...#",
        "#...#",
        ".###.",
        ".....",
    ]),
    // 0x50 'P'
    glyph([
        "####.",
        "#...#",
        "#...#",
        "####.",
        "#....",
        "#....",
        "#....",
        ".....",
    ]),
    // 0x51 'Q'
    glyph([
        ".###.",
        "#...#",
        "#...#",
        "#...#",
        "#.#.#",
        "#..#.",
        ".##.#",
        ".....",
    ]),
    // 0x52 'R'
    glyph([
        "####.",
        "#...#",
        "#...#",
        "####.",
        "#.#..",
        "#..#.",
        "#...#",
        ".....",
    ]),
    // 0x53 'S'
    glyph([
        ".####",
        "#....",
        "#....",
        ".###.",
        "....#",
        "....#",
        "####.",
        ".....",
    ]),
    // 0x54 'T'
    glyph([
        "#####",
        "..#..",
        "..#..",
        "..#..",
        "..#..",
        "..#..",
        "..#..",
        ".....",
    ]),
    // 0x55 'U'
    glyph([
        "#...#",
        "#...#",
        "#...#",
        "#...#",
        "#...#",
        "#...#",
        ".###.",
        ".....",
    ]),
    // 0x56 'V'
    glyph([
        "#...#",
        "#...#",
        "#...#",
        "#...#",
        "#...#",
        ".#.#.",
        "..#..",
        ".....",
    ]),
    // 0x57 'W'
    glyph([
        "#...#",
        "#...#",
        "#...#",
        "#.#.#",
        "#.#.#",
        "##.##",
        "#...#",
        ".....",
    ]),
    // 0x58 'X'
    glyph([
        "#...#",
        "#...#",
        ".#.#.",
        "..#..",
        ".#.#.",
        "#...#",
        "#...#",
        ".....",
    ]),
    // 0x59 'Y'
    glyph([
        "#...#",
        "#...#",
        ".#.#.",
        "..#..",
        "..#..",
        "..#..",
        "..#..",
        ".....",
    ]),
    // 0x5A 'Z'
    glyph([
        "#####",
        "....#",
        "...#.",
        "..#..",
        ".#...",
        "#....",
        "#####",
        ".....",
    ]),
    // 0x5B '['
    glyph([
        "##",
        "#.",
        "#.",
        "#.",
        "#.",
        "#.",
        "##",
        "..",
    ]),
    // 0x5C '\\'
    glyph([
        "#..",
        "#..",
        ".#.",
        ".#.",
        ".#.",
        "..#",
        "..#",
        "...",
    ]),
    // 0x5D ']'
    glyph([
        "##",
        ".#",
        ".#",
        ".#",
        ".#",
        ".#",
        "##",
        "..",
    ]),
    // 0x5E '^'
    glyph([
        ".#.",
        "#.#",
        "...",
        "...",
        "...",
        "...",
        "...",
        "...",
    ]),
    // 0x5F '_'
    glyph([
        "....",
        "....",
        "....",
        "....",
        "....",
        "....",
        "....",
        "####",
    ]),
    // 0x60 '`'
    glyph([
        "#.",
        ".#",
        "..",
        "..",
        "..",
        "..",
        "..",
        "..",
    ]),
    // 0x61 'a'
    glyph([
        "....",
        "....",
        ".###",
        "...#",
        ".###",
        "#..#",
        ".###",
        "....",
    ]),
    // 0x62 'b'
    glyph([
        "#...",
        "#...",
        "###.",
        "#..#",
        "#..#",
        "#..#",
        "###.",
        "....",
    ]),
    // 0x63 'c'
    glyph([
        "....",
        "....",
        ".###",
        "#...",
        "#...",
        "#...",
        ".###",
        "....",
    ]),
    // 0x64 'd'
    glyph([
        "...#",
        "...#",
        ".###",
        "#..#",
        "#..#",
        "#..#",
        ".###",
        "....",
    ]),
    // 0x65 'e'
    glyph([
        "....",
        "....",
        ".##.",
        "#..#",
        "####",
        "#...",
        ".###",
        "....",
    ]),
    // 0x66 'f'
    glyph([
        ".##",
        "#..",
        "###",
        "#..",
        "#..",
        "#..",
        "#..",
        "...",
    ]),
    // 0x67 'g'
    glyph([
        "....",
        "....",
        ".###",
        "#..#",
        "#..#",
        ".###",
        "...#",
        ".##.",
    ]),
    // 0x68 'h'
    glyph([
        "#...",
        "#...",
        "###.",
        "#..#",
        "#..#",
        "#..#",
        "#..#",
        "....",
    ]),
    // 0x69 'i'
    glyph([
        ".",
        "#",
        ".",
        "#",
        "#",
        "#",
        "#",
        ".",
    ]),
    // 0x6A 'j'
    glyph([
        "..#",
        "...",
        "..#",
        "..#",
        "..#",
        "..#",
        "#.#",
        ".#.",
    ]),
    // 0x6B 'k'
    glyph([
        "#...",
        "#...",
        "#..#",
        "#.#.",
        "##..",
        "#.#.",
        "#..#",
        "....",
    ]),
    // 0x6C 'l'
    glyph([
        "#.",
        "#.",
        "#.",
        "#.",
        "#.",
        "#.",
        ".#",
        "..",
    ]),
    // 0x6D 'm'
    glyph([
        ".....",
        ".....",
        "##.#.",
        "#.#.#",
        "#.#.#",
        "#.#.#",
        "#...#",
        ".....",
    ]),
    // 0x6E 'n'
    glyph([
        "....",
        "....",
        "###.",
        "#..#",
        "#..#",
        "#..#",
        "#..#",
        "....",
    ]),
    // 0x6F 'o'
    glyph([
        "....",
        "....",
        ".##.",
        "#..#",
        "#..#",
        "#..#",
        ".##.",
        "....",
    ]),
    // 0x70 'p'
    glyph([
        "....",
        "....",
        "###.",
        "#..#",
        "#..#",
        "###.",
        "#...",
        "#...",
    ]),
    // 0x71 'q'
    glyph([
        "....",
        "....",
        ".###",
        "#..#",
        "#..#",
        ".###",
        "...#",
        "...#",
    ]),
    // 0x72 'r'
    glyph([
        "...",
        "...",
        "#.#",
        "##.",
        "#..",
        "#..",
        "#..",
        "...",
    ]),
    // 0x73 's'
    glyph([
        "....",
        "....",
        ".###",
        "#...",
        ".##.",
        "...#",
        "###.",
        "....",
    ]),
    // 0x74 't'
    glyph([
        "...",
        ".#.",
        "###",
        ".#.",
        ".#.",
        ".#.",
        "..#",
        "...",
    ]),
    // 0x75 'u'
    glyph([
        "....",
        "....",
        "#..#",
        "#..#",
        "#..#",
        "#..#",
        ".###",
        "....",
    ]),
    // 0x76 'v'
    glyph([
        ".....",
        ".....",
        "#...#",
        "#...#",
        ".#.#.",
        ".#.#.",
        "..#..",
        ".....",
    ]),
    // 0x77 'w'
    glyph([
        ".....",
        ".....",
        "#...#",
        "#.#.#",
        "#.#.#",
        "#.#.#",
        ".#.#.",
        ".....",
    ]),
    // 0x78 'x'
    glyph([
        ".....",
        ".....",
        "#...#",
        ".#.#.",
        "..#..",
        ".#.#.",
        "#...#",
        ".....",
    ]),
    // 0x79 'y'
    glyph([
        "....",
        "....",
        "#..#",
        "#..#",
        "#..#",
        ".###",
        "...#",
        ".##.",
    ]),
    // 0x7A 'z'
    glyph([
        "....",
        "....",
        "####",
        "..#.",
        ".#..",
        "#...",
        "####",
        "....",
    ]),
    // 0x7B '{'
    glyph([
        "..#",
        ".#.",
        ".#.",
        "#..",
        ".#.",
        ".#.",
        "..#",
        "...",
    ]),
    // 0x7C '|'
    glyph([
        "#",
        "#",
        "#",
        "#",
        "#",
        "#",
        "#",
        ".",
    ]),
    // 0x7D '}'
    glyph([
        "#..",
        ".#.",
        ".#.",
        "..#",
        ".#.",
        ".#.",
        "#..",
        "...",
    ]),
    // 0x7E '~'
    glyph([
        ".....",
        ".....",
        ".##.#",
        "#..#.",
        ".....",
        ".....",
        ".....",
        ".....",
    ]),
];

/// Map any Unicode scalar value to a glyph table index, falling back to `'?'`.
#[inline]
pub const fn glyph_index(ch: char) -> usize {
    let code = ch as u32;
    if code >= FIRST_CHAR as u32 && code <= LAST_CHAR as u32 {
        (code - FIRST_CHAR as u32) as usize
    } else {
        (b'?' - FIRST_CHAR) as usize
    }
}

/// Look up the [`Glyph`] bitmap for `ch` (falling back to `'?'` for non-ASCII / control chars).
#[inline]
pub const fn glyph_for(ch: char) -> Glyph {
    GLYPHS[glyph_index(ch)]
}

/// Pure, GPU-free pixel measurement for `text` at integer `scale`.
///
/// Returns `(width_px, height_px)`. Empty strings or `scale == 0` return `(0, 0)`.
/// Multi-line strings separated by `'\n'` measure the widest line and total stacked height.
pub fn measure_text_px(text: &str, scale: u32) -> (u32, u32) {
    if text.is_empty() || scale == 0 {
        return (0, 0);
    }
    let mut max_w = 0u32;
    let mut lines = 0u32;
    for line in text.split('\n') {
        lines += 1;
        let mut line_w = 0u32;
        let mut first = true;
        for ch in line.chars() {
            if !first {
                line_w += GLYPH_SPACING;
            }
            line_w += u32::from(glyph_for(ch).width);
            first = false;
        }
        max_w = max_w.max(line_w);
    }
    let total_h = lines * LINE_HEIGHT + lines.saturating_sub(1) * LINE_GAP;
    (max_w * scale, total_h * scale)
}

/// Bake the RGBA8 pixel buffer for the glyph atlas (`ATLAS_W × ATLAS_H`).
fn bake_atlas_rgba() -> Vec<u8> {
    let mut bytes = vec![0u8; ATLAS_W * ATLAS_H * 4];
    for (idx, glyph) in GLYPHS.iter().enumerate() {
        let cell_x = (idx % ATLAS_COLS) * ATLAS_CELL_W;
        let cell_y = (idx / ATLAS_COLS) * ATLAS_CELL_H;
        for row in 0..LINE_HEIGHT as usize {
            for col in 0..glyph.width as usize {
                if glyph.pixel(col, row) {
                    let px = cell_x + col;
                    let py = cell_y + row;
                    let off = (py * ATLAS_W + px) * 4;
                    bytes[off] = 255;
                    bytes[off + 1] = 255;
                    bytes[off + 2] = 255;
                    bytes[off + 3] = 255;
                }
            }
        }
    }
    bytes
}

/// GPU-backed nearest-neighbor pixel bitmap font atlas.
pub struct PixelFont {
    atlas: Texture2D,
}

impl PixelFont {
    /// Procedurally bake the glyph atlas into a `FilterMode::Nearest` `Texture2D`.
    pub fn new() -> Self {
        let bytes = bake_atlas_rgba();
        let atlas = Texture2D::from_rgba8(ATLAS_W as u16, ATLAS_H as u16, &bytes);
        atlas.set_filter(FilterMode::Nearest);
        Self { atlas }
    }

    /// Measure `(width, height)` of `text` in integer pixels at `scale`.
    pub fn measure_text(&self, text: &str, scale: u32) -> (f32, f32) {
        let (w, h) = measure_text_px(text, scale);
        (w as f32, h as f32)
    }

    /// Draw `text` with top-left snapped to integer pixels `(x.floor(), y.floor())`.
    pub fn draw_text(&self, text: &str, x: f32, y: f32, scale: u32, color: Color) {
        if text.is_empty() || scale == 0 || color.a <= 0.0 {
            return;
        }
        let start_x = x.floor();
        let mut pen_x = start_x;
        let mut pen_y = y.floor();
        let s = scale as f32;
        let step_y = ((LINE_HEIGHT + LINE_GAP) * scale) as f32;

        for ch in text.chars() {
            if ch == '\n' {
                pen_x = start_x;
                pen_y += step_y;
                continue;
            }
            let idx = glyph_index(ch);
            let g = GLYPHS[idx];
            if ch != ' ' {
                let src_x = ((idx % ATLAS_COLS) * ATLAS_CELL_W) as f32;
                let src_y = ((idx / ATLAS_COLS) * ATLAS_CELL_H) as f32;
                let gw = f32::from(g.width);
                let gh = LINE_HEIGHT as f32;
                draw_texture_ex(
                    &self.atlas,
                    pen_x,
                    pen_y,
                    color,
                    DrawTextureParams {
                        source: Some(Rect::new(src_x, src_y, gw, gh)),
                        dest_size: Some(vec2(gw * s, gh * s)),
                        ..Default::default()
                    },
                );
            }
            pen_x += (u32::from(g.width) + GLYPH_SPACING) as f32 * s;
        }
    }

    /// Draw `text` with a crisp 1 px drop shadow at `(+1, +1)` in native canvas pixels.
    pub fn draw_text_shadowed(
        &self,
        text: &str,
        x: f32,
        y: f32,
        scale: u32,
        color: Color,
        shadow: Color,
    ) {
        let sx = x.floor();
        let sy = y.floor();
        self.draw_text(text, sx + 1.0, sy + 1.0, scale, shadow);
        self.draw_text(text, sx, sy, scale, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use superluna_core::SCREEN_W;

    #[test]
    fn printable_ascii_glyph_coverage_is_complete_and_non_empty() {
        assert_eq!(GLYPHS.len(), 95);
        for code in FIRST_CHAR..=LAST_CHAR {
            let ch = code as char;
            let g = glyph_for(ch);
            assert!(
                (1..=MAX_GLYPH_W as u8).contains(&g.width),
                "glyph '{ch}' width {} out of bounds",
                g.width
            );
            if ch == ' ' {
                assert_eq!(g.lit_pixels(), 0, "space glyph must have no lit pixels");
            } else {
                assert!(
                    g.lit_pixels() > 0,
                    "printable glyph '{ch}' (0x{code:02X}) must have lit pixels"
                );
            }
        }
    }

    #[test]
    fn unknown_characters_fall_back_to_question_mark() {
        assert_eq!(glyph_for('\u{2603}'), glyph_for('?'));
        assert_eq!(glyph_for('\0'), glyph_for('?'));
        assert_eq!(measure_text_px("\u{2603}", 1), measure_text_px("?", 1));
    }

    #[test]
    fn digits_are_tabular_for_jitter_free_hud_counters() {
        let w0 = glyph_for('0').width;
        for d in '0'..='9' {
            assert_eq!(
                glyph_for(d).width,
                w0,
                "digit '{d}' must match tabular width {w0}"
            );
        }
        assert_eq!(measure_text_px(" 0.0s", 1), measure_text_px(" 9.9s", 1));
        assert_eq!(measure_text_px("12.3s", 1), measure_text_px("88.8s", 1));
        assert_eq!(measure_text_px("00", 1), measure_text_px("99", 1));
    }

    #[test]
    fn measure_text_px_is_deterministic_and_scales_linearly() {
        assert_eq!(measure_text_px("", 1), (0, 0));
        assert_eq!(measure_text_px("Hello", 0), (0, 0));

        let (w1, h1) = measure_text_px("PAUSED", 1);
        let (w2, h2) = measure_text_px("PAUSED", 2);
        assert_eq!(h1, LINE_HEIGHT);
        assert_eq!((w2, h2), (w1 * 2, h1 * 2));

        // Proportional: narrow letters take fewer pixels than wide letters.
        let (wi, _) = measure_text_px("iiii", 1);
        let (wm, _) = measure_text_px("MMMM", 1);
        assert!(
            wi < wm,
            "expected narrow 'iiii' ({wi}) < wide 'MMMM' ({wm})"
        );

        // Multi-line height includes LINE_GAP between lines.
        let (ml_w, ml_h) = measure_text_px("AB\nCD", 1);
        assert_eq!(ml_w, measure_text_px("AB", 1).0);
        assert_eq!(ml_h, LINE_HEIGHT * 2 + LINE_GAP);
    }

    #[test]
    fn atlas_rgba_bake_has_exact_dimensions_and_lit_pixels() {
        let rgba = bake_atlas_rgba();
        assert_eq!(rgba.len(), ATLAS_W * ATLAS_H * 4);
        let lit_rgba = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[3] == 255)
            .count() as u32;
        let expected: u32 = GLYPHS.iter().map(|g| g.lit_pixels()).sum();
        assert_eq!(lit_rgba, expected);
    }

    #[test]
    fn ui_strings_fit_within_256x224_panels() {
        // Stage clear / secret exit banner box: width = 228 px (14 px margins on 256 px).
        let banner_inner_w = (SCREEN_W as u32 - 28) - 12;
        for banner in [
            "STAGE CLEAR!  12.3s",
            "SECRET EXIT!  12.3s",
            "STAGE CLEAR!  999.9s",
            "SECRET EXIT!  999.9s",
        ] {
            let (w2, h2) = measure_text_px(banner, 2);
            assert!(
                w2 <= banner_inner_w,
                "banner '{banner}' at 2x ({w2} px) exceeds inner box width {banner_inner_w} px"
            );
            assert!(h2 <= 34, "banner height {h2} px exceeds 34 px box");
        }

        // Overworld floating notice toast: max width = 240 px (8 px margins on 256 px).
        let toast_inner_w = SCREEN_W as u32 - 32;
        for notice in [
            "Need 3 Moon Coins (1/3)",
            "Need 12 Moon Coins (11/12)",
            "Sunlit Meadow",
            "Moonlit Ridge",
        ] {
            let (w, _) = measure_text_px(notice, 1);
            assert!(
                w <= toast_inner_w,
                "notice '{notice}' ({w} px) exceeds toast inner width {toast_inner_w} px"
            );
        }

        // Pause menu box: 152 px wide.
        let (paused_w, _) = measure_text_px("PAUSED", 2);
        assert!(
            paused_w <= 140,
            "PAUSED at 2x ({paused_w} px) must fit 152 px menu"
        );
        for item in ["Resume", "Restart Level", "World Map", "Starlight Range"] {
            let (w, _) = measure_text_px(item, 1);
            assert!(w <= 116, "pause item '{item}' ({w} px) must fit menu width");
        }

        // Bottom HUD status toast & level timer.
        let (sel_w, _) = measure_text_px("Select again: world map", 1);
        assert!(sel_w <= SCREEN_W as u32 - 8);
        let (timer_w, _) = measure_text_px("999.9s", 1);
        assert!(
            4 + timer_w < 47,
            "timer width ({timer_w} px) must not overlap powerup icon at x=47"
        );
    }
}
