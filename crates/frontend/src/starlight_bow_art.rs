//! Hand-authored 16-bit SNES storybook pixel-art sprites for the Starlight Bow powerup,
//! Luna's forest-emerald ranger cap, back-slung bow & quiver, held shooting bow overlay,
//! luminous Starlight Arrow projectile, and miniature HUD icon.
//!
//! Harmonizes with Luna's `fox.png` palette using warm amber-wood, forest-emerald, burnished
//! gold, and celestial white-aqua ramps with soft tinted tonal contours (no pure black outlines).

use macroquad::prelude::*;

pub(crate) struct StarlightBowArt {
    /// Floating 16x16 pickup sprite (2 frames of subtle starlight shimmer).
    pub pickup: [Texture2D; 2],
    /// Forest-green & gold ranger cap with a jaunty feather (20x12, 2 frames), facing right.
    pub cap: [Texture2D; 2],
    /// Small back-slung bow & quiver accent (10x14, 1 frame) drawn behind upright Luna.
    pub back_quiver: Texture2D,
    /// Held Starlight Bow draw/release overlay (18x16, 3 frames), facing right.
    pub bow_shoot: [Texture2D; 3],
    /// Straight-flying Starlight Arrow projectile (16x9, 2 frames of shimmering pulse), facing right.
    pub arrow: [Texture2D; 2],
    /// Crisp miniature HUD icon (14x12, 1 frame) showing the Starlight Bow and ranger accent.
    pub hud_icon: Texture2D,
}

impl StarlightBowArt {
    pub fn build() -> Self {
        Self {
            pickup: [build_tex(&PICKUP_0), build_tex(&PICKUP_1)],
            cap: [build_tex(&CAP_0), build_tex(&CAP_1)],
            back_quiver: build_tex(&BACK_QUIVER),
            bow_shoot: [
                build_tex(&BOW_SHOOT_0),
                build_tex(&BOW_SHOOT_1),
                build_tex(&BOW_SHOOT_2),
            ],
            arrow: [build_tex(&ARROW_0), build_tex(&ARROW_1)],
            hud_icon: build_tex(&HUD_ICON),
        }
    }
}

fn palette(ch: u8) -> [u8; 4] {
    match ch {
        b'.' => [0, 0, 0, 0],
        // Ranger Cap — forest-emerald green ramp (soft pine contours)
        b'p' => [0x1f, 0x4a, 0x33, 255], // deep pine contour (underside/shaded rim)
        b'P' => [0x2c, 0x5e, 0x3f, 255], // soft forest-pine contour (upper/outer)
        b'e' => [0x3d, 0x84, 0x52, 255], // mid forest-emerald cloth
        b'E' => [0x68, 0xb8, 0x6b, 255], // sunlit leaf highlight
        b'L' => [0x9b, 0xe0, 0x8a, 255], // soft sage glint
        // Warm gold trim, crescent bow tips & arrow gold
        b'd' => [0xd9, 0x9b, 0x26, 255], // burnished gold shadow
        b'G' => [0xf7, 0xc9, 0x48, 255], // storybook gold (matches Luna's satchel buckle)
        b'g' => [0xff, 0xf1, 0xa8, 255], // starlight gold highlight
        // Jaunty feather — warm cream & amber ramp
        b'C' => [0xff, 0xfc, 0xf5, 255], // warm cream highlight (matches Luna's muzzle/belly)
        b'f' => [0xf5, 0xa6, 0x4b, 255], // warm amber feather midtone
        b'F' => [0xc9, 0x6b, 0x2b, 255], // soft cinnamon feather contour/shade
        // Starlight Bow & quiver — polished amber-wood / chestnut ramp
        b'K' => [0x6e, 0x34, 0x1a, 255], // soft warm umber contour
        b'B' => [0xa8, 0x55, 0x28, 255], // chestnut wood shadow / quiver leather
        b'b' => [0xdb, 0x84, 0x44, 255], // amber-wood midtone (matches Luna's boots/satchel)
        b'H' => [0xf2, 0xb4, 0x6b, 255], // sunlit honey-amber highlight
        // Celestial white-gold-aqua starlight energy & moonthread
        b'W' => [0xff, 0xff, 0xff, 255], // pure starlight white core
        b'a' => [0xd8, 0xf6, 0xff, 255], // bright moonthread silver-aqua
        b'A' => [0x9e, 0xe6, 0xff, 255], // celestial aqua glow
        b'c' => [0x5c, 0xb8, 0xe6, 255], // mid cerulean-aqua edge glow
        b'T' => [0x2e, 0x6f, 0xa8, 255], // soft twilight-cerulean contour (keeps bright sky pop)
        // Subtle translucent starlight halo/shimmer
        b's' => [0xd8, 0xf6, 0xff, 175], // soft translucent moonthread glow
        b'y' => [0xff, 0xf1, 0xa8, 180], // soft translucent gold shimmer
        b't' => [0x5c, 0xb8, 0xe6, 150], // soft translucent aqua aura
        other => panic!("unknown pixel art palette symbol: {}", other as char),
    }
}

fn build_rgba(rows: &[&str]) -> (u16, u16, Vec<u8>) {
    let h = rows.len();
    let w = rows[0].len();
    let mut bytes = Vec::with_capacity(w * h * 4);
    for row in rows {
        debug_assert_eq!(row.len(), w, "pixel art row width mismatch");
        for &b in row.as_bytes() {
            bytes.extend_from_slice(&palette(b));
        }
    }
    (w as u16, h as u16, bytes)
}

fn build_tex(rows: &[&str]) -> Texture2D {
    let (w, h, bytes) = build_rgba(rows);
    let img = Image {
        bytes,
        width: w,
        height: h,
    };
    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Nearest);
    tex
}

// 1. Starlight Bow pickup item (16x16, 2 frames of subtle starlight shimmer).
// Deeply curved amber-wood crescent bow with golden tips, taut moonthread, and nocked arrow.
const PICKUP_0: [&str; 16] = [
    "....dG......y...",
    "..dgGKKK...Tcc..",
    "..dBKHHbKKcGWc..",
    "...saKKbbHWWgT..",
    "...a...KpbWWc...",
    "...a....KGWbK...",
    "....a..gWKeHK...",
    "....a.AW..KbHK..",
    "....sAW....KbbK.",
    "...TAW.....KBBK.",
    "..cAWa.....KBBK.",
    "..gWaaaa....KBK.",
    ".cGW..saaasKdGd.",
    "..cT......dGgd..",
    ".y.........dd...",
    "................",
];

const PICKUP_1: [&str; 16] = [
    "....dG.....sW...",
    "..dGGKKK...Tcc..",
    "..dBKHHbKKcGWc..",
    "...aWKKbbHWWgT..",
    "...s...KpbWWc...",
    "...a....KGWbK...",
    "....a..gWKeHK...",
    "....s.AW..KbHK..",
    "....aAW....KbbK.",
    "...TAW.....KBBK.",
    "..cAWs.....KBBK.",
    "..gWaaas....KBK.",
    ".cGW..saaasKdGd.",
    "..cT......dGGd..",
    "...........dd...",
    "..y.............",
];

// 2. Forest-green & gold ranger cap with jaunty curved feather (20x12, 2 frames), facing right.
// Asymmetric peaked forest cap with folded brim & slim gold band; sits cleanly on Luna's crown.
const CAP_0: [&str; 12] = [
    "..FFF...............",
    ".FCCCF..............",
    "..FFCgFF............",
    "...FCgfF.PPPP.......",
    "....FCgFPLEEEPP.....",
    ".....FgPLEEEEEEP....",
    ".....PGPEEEeeeeeP...",
    "....PPpEEeeeeeeeep..",
    "...PeeGggGGGGGGddPP.",
    "..PeeeppeeeeeeepdEGP",
    "...pppp..ppppppppp..",
    "....................",
];

const CAP_1: [&str; 12] = [
    ".FFF................",
    "FCCCF...............",
    ".FFCgFF.............",
    "..FFCgfF.PPPP.......",
    "....FCgFPLEEEPP.....",
    ".....FgPLEEEEEEP....",
    ".....PGPEEEeeeeeP...",
    "....PPpEEeeeeeeeep..",
    "...PeeGggGGGGGGddPP.",
    "..PeeeppeeeeeeepdEGP",
    "...pppp..ppppppppp..",
    "....................",
];

// 3. Back-slung Starlight Bow & quiver accent (10x14, 1 frame), facing right.
// Drawn behind upright Luna so bow crescent tip & glowing starlight fletchings peek behind her.
const BACK_QUIVER: [&str; 14] = [
    ".dG.......",
    "dgGK......",
    "dBHK.Tc...",
    ".Kbs.GWc..",
    ".KbKTGWc..",
    "..saPGGp..",
    "..s.PeeP..",
    "...KBbBK..",
    "...KBbBK..",
    "....KBBK..",
    "....KBBK..",
    ".....KK...",
    "..........",
    "..........",
];

// 4. Held Starlight Bow draw/release overlay (18x16, 3 frames), facing right.
// Frame 0: Crisp release + bright starlight muzzle flash at the front!
const BOW_SHOOT_0: [&str; 16] = [
    "..................",
    "..dG..............",
    ".dgGKK............",
    ".dBHHbK.....t.....",
    "..saKbbK....A.....",
    "..a..KbK...cWc..y.",
    ".sW..KeGK.tAWAt...",
    ".aW..KeGWWWWWWgWT.",
    ".sW..KeGK.tAWAt...",
    "..a..KbK...cWc..y.",
    "..a..KbK....A.....",
    "..saKbbK....t.....",
    ".dBHHbK...........",
    ".dgGKK............",
    "..dG..............",
    "..................",
];

// Frame 1: Extended follow-through bow with lingering glowing moonthread and faint starlight motes.
const BOW_SHOOT_1: [&str; 16] = [
    "..................",
    "...dG.............",
    "..dgGKK...........",
    "..dBHHbK..........",
    "...a.KbbK....y....",
    "...s..KbK.........",
    "...a..KeGK.....s..",
    "...s..KeGK....A...",
    "...a..KeGK.....W..",
    "...a..KbK.....s...",
    "...s..KbK.........",
    "...a.KbbK....y....",
    "..dBHHbK..........",
    "..dgGKK...........",
    "...dG.............",
    "..................",
];

// Frame 2: Slightly relaxed, gently lowered bow returning to rest.
const BOW_SHOOT_2: [&str; 16] = [
    "..................",
    "..................",
    "..................",
    "...dG.............",
    "..dgGK............",
    "..dBHK............",
    "...s.KbK..........",
    "...s..KeK.........",
    "...s..KeK.........",
    "...s..KbK.........",
    "..s..KbbK.........",
    "..s.KBHK..........",
    "..dgGKK...........",
    "...dG.............",
    "..................",
    "..................",
];

// 5. Straight-flying Starlight Arrow projectile (16x9, 2 frames of shimmering pulse), facing right.
// Sleek barbed silver-gold arrowhead pointing right, luminous shaft, delicate glowing fletching.
const ARROW_0: [&str; 9] = [
    "................",
    ".........tT.....",
    ".tTc.....TGc....",
    "..cAAcAAcGgGT...",
    "sAAWWWWWWWWWWWT.",
    "..cAAcAAcGgGT...",
    ".tTc.....TGc....",
    ".........tT.....",
    "................",
];

const ARROW_1: [&str; 9] = [
    "................",
    ".........tT.....",
    "y.Tc.....TWc....",
    ".tcAAcAycGgWGT..",
    "yAWWWWWWWWWWWWT.",
    ".tcAAcAycGgWGT..",
    "y.Tc.....TWc....",
    ".........tT.....",
    "................",
];

// 6. Crisp miniature HUD icon (14x12, 1 frame) showing curved Starlight Bow & emerald-gold accent.
const HUD_ICON: [&str; 12] = [
    "...dG....Tcc..",
    ".dgGKKK.cGWc..",
    ".dBKHHbKGWgT..",
    "..a..KbWWgT...",
    "..a...KeWK....",
    "..a..gWKeK....",
    "...aAW..KbK...",
    "..cAW....KBK..",
    ".cGWa....KBK..",
    "..cTPEGsKdGd..",
    "...PEep.dGgd..",
    "....pp...dd...",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_starlight_bow_sprite_grids_have_valid_dimensions_and_palette() {
        for (rows, ew, eh) in [
            (&PICKUP_0[..], 16, 16),
            (&PICKUP_1[..], 16, 16),
            (&CAP_0[..], 20, 12),
            (&CAP_1[..], 20, 12),
            (&BACK_QUIVER[..], 10, 14),
            (&BOW_SHOOT_0[..], 18, 16),
            (&BOW_SHOOT_1[..], 18, 16),
            (&BOW_SHOOT_2[..], 18, 16),
            (&ARROW_0[..], 16, 9),
            (&ARROW_1[..], 16, 9),
            (&HUD_ICON[..], 14, 12),
        ] {
            let (w, h, bytes) = build_rgba(rows);
            assert_eq!((w, h), (ew, eh));
            assert_eq!(bytes.len(), (ew as usize) * (eh as usize) * 4);
            for &px in bytes.as_chunks::<4>().0 {
                assert_ne!(px, [0, 0, 0, 255], "pure black pixel forbidden");
            }
        }
    }
}
