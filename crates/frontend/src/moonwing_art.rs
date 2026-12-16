//! Hand-authored 16-bit SNES pixel-art sprites for the Moonwing Cloak powerup and Luna's
//! horizontal gliding, air-braking, and billowing back-cape poses.
//!
//! Uses Luna's exact `fox.png` palette plus a harmonious starlit indigo-and-gold cape ramp with
//! soft tonal contours (no pure black outlines).

use macroquad::prelude::*;

pub(crate) struct MoonwingArt {
    pub pickup: [Texture2D; 2],
    pub drape_cape: [Texture2D; 3],
    pub slow_fall_cape: [Texture2D; 3],
    pub glide: [Texture2D; 2],
    pub brake: [Texture2D; 2],
}

impl MoonwingArt {
    pub fn build() -> Self {
        Self {
            pickup: [build_tex(&PICKUP_0), build_tex(&PICKUP_1)],
            drape_cape: [
                build_tex(&DRAPE_0),
                build_tex(&DRAPE_1),
                build_tex(&DRAPE_2),
            ],
            slow_fall_cape: [
                build_tex(&SLOW_CAPE_0),
                build_tex(&SLOW_CAPE_1),
                build_tex(&SLOW_CAPE_2),
            ],
            glide: [build_tex(&GLIDE_0), build_tex(&GLIDE_1)],
            brake: [build_tex(&BRAKE_0), build_tex(&BRAKE_1)],
        }
    }
}

fn palette(ch: u8) -> [u8; 4] {
    match ch {
        b'.' => [0, 0, 0, 0],
        // Luna (exact fox.png colors)
        b'W' => [0xff, 0xff, 0xff, 255], // bright specular highlight
        b'H' => [0xeb, 0xf6, 0xff, 255], // pale ice-blue highlight
        b'F' => [0xa3, 0xcb, 0xf5, 255], // main moonlight-blue fur
        b'S' => [0x70, 0x9a, 0xd4, 255], // mid-shadow fur
        b'O' => [0x46, 0x68, 0xa0, 255], // soft steel-blue tonal contour
        b'D' => [0x26, 0x37, 0x61, 255], // deep twilight-navy contour (undersides only)
        b'E' => [0x1c, 0x26, 0x47, 255], // eye pupil & nose tip
        b'C' => [0xff, 0xfc, 0xf5, 255], // cream muzzle, belly, tail tip, sclera
        b'M' => [0xe0, 0xd2, 0xba, 255], // warm parchment shadow
        b'P' => [0xf7, 0xc4, 0xaa, 255], // peach inner ear
        b'b' => [0xdb, 0x84, 0x44, 255], // amber boot/satchel highlight
        b'B' => [0xa3, 0x4d, 0x24, 255], // chestnut boot/satchel mid
        b'K' => [0x61, 0x2a, 0x18, 255], // soft umber boot/satchel shadow
        b'G' => [0xf7, 0xc9, 0x48, 255], // gold buckle / scalloped trim
        b'g' => [0xff, 0xf1, 0xa8, 255], // starlight gold glint / inner lining
        // Moonwing Cloak (soft tonal indigo-violet ramp)
        b'v' => [0xa8, 0xa2, 0xe8, 255], // lavender-moonlight highlight
        b'V' => [0x78, 0x70, 0xc8, 255], // bright twilight indigo
        b'I' => [0x50, 0x46, 0xa2, 255], // main starlit indigo cloth
        b'i' => [0x36, 0x2e, 0x78, 255], // deep shaded indigo fold
        b'R' => [0x44, 0x3c, 0x86, 255], // soft muted violet contour (upper/outer)
        b'r' => [0x2c, 0x26, 0x60, 255], // shaded violet contour (underside)
        // Subtle translucent wind shimmer
        b'w' => [0xff, 0xf9, 0xe0, 190],
        b'u' => [0xd6, 0xec, 0xff, 145],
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

// 1. Horizontal Glide Luna (32x20, 2 frames) — facing right.
const GLIDE_0: [&str; 20] = [
    "................................",
    "....................OO...OO.....",
    "...................OHWO.OHWO....",
    "...........RRRRR...OFPFOOFPFO...",
    ".......RRRRvvVVVRR.OHFFFOHFFO...",
    ".....RRvVVVIIIIIIVRWFFFFFFFFFO..",
    "...RRvVIIIIIIIIIIIOWFFCWFFCWFO..",
    "..RvvIIIIIIIIIIIIIGWFFCEFFCEFO..",
    ".RGGIIIIiiiiiiIIIIGOFFCEFFCEFO..",
    "..rrrGGiiirrrrriiiGFFFFCCCCCCCE.",
    "......rrr.OOO..rriFBbFFCCCCCMMD.",
    "....OOOHCCCO...OOFBBbBFODDDDD...",
    "..OOHCCCFSSOO.OOFBGBCCCCFFO.....",
    ".OOWCCFFSSOFFFOOFKBKCCCCWCCCO...",
    ".OHCCFFSSOKbbBKOOFSSCCCCFWWCO...",
    "..OMMMSSOKbbBBKOOFSSSSSSSOOO....",
    "....OODD.KBBBBK.OODDDDDDD.......",
    "..........KKKK..................",
    "................................",
    "................................",
];

const GLIDE_1: [&str; 20] = [
    "................................",
    "....................OO...OO.....",
    "...................OHWO.OHWO....",
    ".........RRRRRR....OFPFOOFPFO...",
    ".....RRRRvvVVVVRR..OHFFFOHFFO...",
    "...RRvVVVIIIIIIIVR.WFFFFFFFFFO..",
    "..RvvIIIIIIIIIIIIIOWFFCWFFCWFO..",
    ".RGGIIIIIIIIIIIIIIGWFFCEFFCEFO..",
    "..rrrGGiiiiiiiIIIIGOFFCEFFCEFO..",
    "......rrrGiiirriiiGFFFFCCCCCCCE.",
    ".........OOOr..rriFBbFFCCCCCMMD.",
    "...OOOOHCCCO...OOFBBbBFODDDDD...",
    "..OHCCCFSSOO..OOFBGBCCCCFFO.....",
    ".OOWCCFFSSOFFFOOFKBKCCCCWCCCO...",
    ".OHCCFFSSOKbbBKOOFSSCCCCFWWCO...",
    "..OMMMSSOKbbBBKOOFSSSSSSSOOO....",
    "....OODD.KBBBBK.OODDDDDDD.......",
    "..........KKKK..................",
    "................................",
    "................................",
];

// 2. Air-Brake Luna (32x24, 2 frames) — facing right, nose-up bracing against the wind.
const BRAKE_0: [&str; 24] = [
    "................................",
    "................OO...OO.........",
    ".......RRRR....OHWO.OHWO........",
    ".....RRvVVVR...OFPFOOFPFO.......",
    "....RvVVVIIVR..OHFFFOHFFO.......",
    "...RvVIIIIIIVR.WFFFFFFFFFO......",
    "..RvVIIIIIIgGR.WFFCWFFCWFO...u..",
    ".RvVIIIIIIggGR.WFFCEFFCEFO....w.",
    ".RVIIIIIIggGgR.OFFCEFFCEFO....w.",
    ".RIVIIIIiggGGR.FFFFCCCCCCCE...w.",
    "..RIVIIIigGGGR.FFFCCCCCMMD....w.",
    "..RIiIIIigGGGR.FBbFODDDDD.....w.",
    "...RiiIIigGGR.OFBBbBCCCCFO...u..",
    "...RGGiiigGR.OOFBGBCCCCWCCO.....",
    "....rrGGGGr..OOFKBKCCCCFWWCO....",
    "....OOOrr...OOFSSSCCCCSSSOO.....",
    "..OHCCCO...OOFSSSSSKbbBKO.......",
    ".OWCCFFSO..OOFSSDDKbbBBK....u...",
    ".OHCCFFSOO.OODDDDKBBBBK.....w...",
    "..OMMSSSSOO......KbbBK.....u....",
    "....ODDDD........KBBBK..........",
    "..................KKK...........",
    "................................",
    "................................",
];

const BRAKE_1: [&str; 24] = [
    "................................",
    "................OO...OO.........",
    "......RRRRR....OHWO.OHWO........",
    "....RRvVVVVR...OFPFOOFPFO.......",
    "...RvVVVIIIVR..OHFFFOHFFO.......",
    "..RvVIIIIIIIVR.WFFFFFFFFFO..u...",
    ".RvVIIIIIIIgGR.WFFCWFFCWFO...w..",
    ".RVIIIIIIIggGR.WFFCEFFCEFO...w..",
    ".RIVIIIIIggGgR.OFFCEFFCEFO...w..",
    "..RIVIIIiggGGR.FFFFCCCCCCCE..w..",
    "..RIiIIIigGGGR.FFFCCCCCMMD..u...",
    "...RiiIIigGGGR.FBbFODDDDD.......",
    "...RGGiiigGGR.OFBBbBCCCCFO......",
    "....rrGGigGR.OOFBGBCCCCWCCO.....",
    "......rrrGr..OOFKBKCCCCFWWCO....",
    "....OOO.....OOFSSSCCCCSSSOO.u...",
    "..OHCCCO...OOFSSSSSKbbBKO...w...",
    ".OWCCFFSO..OOFSSDDKbbBBK....w...",
    ".OHCCFFSOO.OODDDDKBBBBK....u....",
    "..OMMSSSSOO......KbbBK..........",
    "....ODDDD........KBBBK..........",
    "..................KKK...........",
    "................................",
    "................................",
];

// 3. Slow-fall ("neutral glide") floating back-cape (22x20, 3 frames) — extends freely behind Luna.
const SLOW_CAPE_0: [&str; 20] = [
    "......................",
    "......RRRRRR..........",
    "....RRvVVVVVRR........",
    "...RvVVVIIIIIVRR......",
    "..RvVIIIIIIIIIVVRR....",
    ".RvVIIIIIIIIIIIIVVR...",
    ".RVIIIIIIIIIIIIIIIIR..",
    "RIVIIIIIIiiiiiiIIIIIR.",
    "RIiIIIIiiirrrrriiIIIG.",
    "RiiIIIir........riIGG.",
    "RGGiiir..........rriir",
    ".rrGGr.............rr.",
    "......................",
    "......................",
    "......................",
    "......................",
    "......................",
    "......................",
    "......................",
    "......................",
];

const SLOW_CAPE_1: [&str; 20] = [
    "......................",
    "......................",
    ".....RRRRRRR..........",
    "...RRvVVVVVVRR........",
    "..RvVVVIIIIIVVRR......",
    ".RvVIIIIIIIIIIVVR.....",
    ".RVIIIIIIIIIIIIIIVR...",
    "RIVIIIIIiiiiiiIIIIIR..",
    "RIiIIIiirrrrrriiiIIG..",
    ".RGGiir........rriIGG.",
    "..rrGGr..........rriir",
    "...................rr.",
    "......................",
    "......................",
    "......................",
    "......................",
    "......................",
    "......................",
    "......................",
    "......................",
];

const SLOW_CAPE_2: [&str; 20] = [
    "......................",
    ".......RRRRR..........",
    ".....RRvVVVVRR........",
    "...RRvVVIIIIIVRR......",
    "..RvVIIIIIIIIIVVR.....",
    ".RvVIIIIIIIIIIIIVVR...",
    ".RIVIIIIIIIIIIIIIIIR..",
    "..RIiIIIiiiiiiIIIIIR..",
    "..RGGiiirrrrrriiiIIG..",
    "...rrGGrr......rriIGG.",
    ".................rriir",
    "...................rr.",
    "......................",
    "......................",
    "......................",
    "......................",
    "......................",
    "......................",
    "......................",
    "......................",
];

// 4. Upright worn shoulder cloak (18x16, 3 frames: idle drape, run/jump stream A & B).
const DRAPE_0: [&str; 16] = [
    "..................",
    "..................",
    "............RRRR..",
    "..........RRvVIG..",
    ".........RvVIIIG..",
    "........RVIIIIIr..",
    ".......RIVIIIIIr..",
    ".......RIiIIIIIr..",
    "......RiiIIIIir...",
    "......RiiIIIIr....",
    "......RGGiiiGr....",
    ".......rrGGGr.....",
    "..................",
    "..................",
    "..................",
    "..................",
];

const DRAPE_1: [&str; 16] = [
    "..................",
    "..................",
    ".........RRRRRR...",
    "......RRRvVVVIG...",
    "....RRvVVIIIIIG...",
    "...RvVIIIIIIIIr...",
    "..RVIIIIiiiiIIr...",
    "..RIVIIirrrriIr...",
    "..RGGiir...rriGr..",
    "...rrGr......rr...",
    "..................",
    "..................",
    "..................",
    "..................",
    "..................",
    "..................",
];

const DRAPE_2: [&str; 16] = [
    "..................",
    "..................",
    "........RRRRRRR...",
    ".....RRRvVVVVIG...",
    "...RRvVVIIIIIIG...",
    "..RvVIIIIIIIIIr...",
    ".RVIIIIiiiiiIIr...",
    "..RGGiirrrrriIr...",
    "...rrGrr...rriGr..",
    ".............rr...",
    "..................",
    "..................",
    "..................",
    "..................",
    "..................",
    "..................",
];

// 5. Moonwing Cloak pickup item (16x16, 2 frames).
const PICKUP_0: [&str; 16] = [
    "................",
    "......RRRR......",
    ".....RvggVR.....",
    "....RvIGGIVR....",
    "...RvVIGGIVVR...",
    "..RvVIIIIIVVVR..",
    ".RvVIIIIIIIIVVR.",
    ".RVIIIIiiIIIIVR.",
    "RIVIIIiiiiIIIVIR",
    "RIiIIiiiiiiIIiIR",
    "RGGiiirrrriiiGGR",
    ".rrGGr....rGGrr.",
    "...rr......rr...",
    "..g.............",
    ".............g..",
    "................",
];

const PICKUP_1: [&str; 16] = [
    "................",
    "......RRRR......",
    ".....RvggVR.....",
    "....RvIGGIVR....",
    "...RvVIGGIVVR...",
    "..RvVIIIIIVVVR..",
    ".RvVIIIIIIIIVVR.",
    ".RVIIIIiiIIIIVR.",
    "RIVIIIiiiiIIIVIR",
    "RIiIIiiiiiiIIiIR",
    "RGGiiirrrriiiGGR",
    ".rrGGr....rGGrr.",
    "...rr......rr...",
    ".............g..",
    "..g.............",
    "................",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_moonwing_sprite_grids_have_valid_dimensions_and_palette() {
        for (rows, ew, eh) in [
            (&GLIDE_0[..], 32, 20),
            (&GLIDE_1[..], 32, 20),
            (&BRAKE_0[..], 32, 24),
            (&BRAKE_1[..], 32, 24),
            (&SLOW_CAPE_0[..], 22, 20),
            (&SLOW_CAPE_1[..], 22, 20),
            (&SLOW_CAPE_2[..], 22, 20),
            (&DRAPE_0[..], 18, 16),
            (&DRAPE_1[..], 18, 16),
            (&DRAPE_2[..], 18, 16),
            (&PICKUP_0[..], 16, 16),
            (&PICKUP_1[..], 16, 16),
        ] {
            let (w, h, bytes) = build_rgba(rows);
            assert_eq!((w, h), (ew, eh));
            assert_eq!(bytes.len(), (ew as usize) * (eh as usize) * 4);
        }
    }
}
