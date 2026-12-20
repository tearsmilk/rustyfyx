//! Original 16-pixel materials for installations without a resource pack.
//! Build once, then use exactly the same UVs and shading as external PNGs.
use super::{GRID, HEIGHT, TILE, WATER_START, WIDTH};
use image::{Rgba, RgbaImage};

fn pixel(slot: u32, x: u32, y: u32) -> u32 {
    let noise = |u: u32, v: u32| crate::terrain::hash(u as i64, v as i64);
    let n = noise(x, y);
    let cluster = noise(x / 2, y / 2);
    let tone = ((n % 4 + cluster % 4) / 2) as usize;
    let grass = [0x67963b, 0x78a944, 0x87b54d, 0x95c35a][tone];
    let dirt = match n % 24 {
        0 => 0x948778,
        1 => 0x67452e,
        _ => [0x835434, 0x94613c, 0xa36e48, 0xb67e54][tone],
    };
    let boards = || {
        let joint = (x + 5 * (y / 4)) % 16;
        match (y % 4, joint) {
            (3, _) | (_, 0) => 0x80522e,
            (0, _) => 0xe3b775,
            (_, 1) => 0xab7744,
            _ => [0xbc884f, 0xcb9657, 0xd7a768][((noise(x / 3, y) % 3 + n % 2) % 3) as usize],
        }
    };
    match slot {
        0 => grass,
        1 => [0x73757a, 0x838486, 0x91918f, 0xa5a39d]
            [((n % 3 + noise(x / 3, y / 2) % 5) / 2) as usize],
        2 => {
            let ridge = (noise(x, 1) % 5 + noise(x, y / 5) % 3 + n % 2) / 2;
            [0x4f3424, 0x67452f, 0x805836, 0x946a43, 0xae8054][ridge as usize]
        }
        3 | 4 => {
            let colors = if slot == 3 {
                [0x853e59, 0xb95a7a, 0xdf809b, 0xf298b0, 0xffb7c9, 0xffd9df]
            } else {
                [0x234527, 0x336134, 0x45803a, 0x599735, 0x73aa40, 0x94c455]
            };
            let leaf = (n % 6 + noise((x + y % 2) / 2, y / 2) % 6) / 2;
            colors[leaf as usize]
        }
        5 => [0xe0c88f, 0xebd59d, 0xf1dfae, 0xf7e9bf][tone],
        7 | 11 => dirt,
        8 => [0xcddfec, 0xdce9f4, 0xebf3fa, 0xfafcff][tone],
        9 => {
            let root = 2 + noise(x, 23) % 4;
            if y < root {
                grass
            } else if y == root {
                0x654b26
            } else {
                dirt
            }
        }
        10 => {
            let ring = (2 * x).abs_diff(15).max((2 * y).abs_diff(15)) / 2;
            match ring {
                7 => 0x674428,
                6 => 0xe3b677,
                4 | 2 | 0 => 0xad7742,
                _ => 0xd49d5e,
            }
        }
        12 => boards(),
        13 => match (x, y) {
            (0 | 15, _) | (_, 0 | 15) => 0x52311e,
            (1 | 14, _) | (_, 1 | 14) => 0xd7924a,
            (2 | 6 | 10 | 13, _) | (_, 2 | 6 | 10 | 13) => 0x6a3922,
            _ => [0xac5627, 0xbf6932, 0xce7e41, 0xe29b54][tone],
        },
        14 | 15 => match (x, y) {
            (0 | 15, _) | (_, 0 | 2 | 15) => 0x54321f,
            (1 | 14, _) | (_, 1) => 0x90532d,
            (4..=11, 5..=6) if slot == 14 => 0x47281b,
            (6..=9, 5..=10) if slot == 15 => 0x854529,
            (4..=11, 9..=11) if slot == 14 => 0x603824,
            (6..=9, 12) => 0xf0b95b,
            _ => boards(),
        },
        16 => {
            let crack = (x + 2 * (y / 4)) % 5 == 0 || (y + x / 5) % 5 == 0;
            if crack {
                0x935523
            } else {
                [0xd88a32, 0xffb847, 0xffdf77, 0xfff9c5][tone]
            }
        }
        // Uneven, staggered stones with a chipped edge.
        17 => {
            let u = (x + 3 * (y / 4)) % 8;
            let v = y % 4;
            if v == 3 || u == 0 || (v == 0 && u == 7) {
                0x44484e
            } else if v == 0 || u == 1 {
                0xa8a9a5
            } else {
                [0x636569, 0x737880, 0x848787, 0x989893][tone]
            }
        }
        18 | 19 => {
            let height = if slot == 18 { 4 } else { 8 };
            let u = (x + height * (y / height)) % (height * 2);
            let v = y % height;
            if slot == 18 {
                if v == height - 1 || u == 0 {
                    0xd4be9e
                } else if v == 0 {
                    0xcf7355
                } else {
                    [0x944636, 0xa54a39, 0xb35a46, 0xbf604b][tone]
                }
            } else if v == height - 1 || u == 0 {
                0x48494d
            } else if v == 0 || u == 1 {
                0xadb0b2
            } else if v == height - 2 || u == 15 {
                0x686b72
            } else {
                [0x787c82, 0x858990, 0x8c8f95, 0x979597][tone]
            }
        }
        20 => {
            let v = y % 8;
            let book = noise(x / 2, y / 8 + 29);
            if v == 7 || v == 0 {
                boards()
            } else if x == 0 || x == 15 || v <= book % 3 {
                0x452a22
            } else if v == 5 && book % 2 == 0 {
                0xeac079
            } else if x % 2 == 0 {
                0x553735
            } else {
                [0xb93739, 0x47754f, 0x336098, 0xc17c30, 0x67989d, 0x8c4359][(book % 6) as usize]
            }
        }
        21 | 22 => {
            let shades = if slot == 21 {
                [0x828992, 0xb8c1c9, 0xd3dadf, 0xe4eaec, 0xf9fcff]
            } else {
                [0xa26318, 0xd39118, 0xf5bd26, 0xffd849, 0xfff398]
            };
            shades[if x == 15 || y == 15 {
                0
            } else if x == 0 || y == 0 {
                4
            } else if x == 14 || y == 14 {
                1
            } else if (6..=8).contains(&(x + y)) || x + y == 12 {
                4
            } else if x + y < 19 {
                3
            } else {
                2
            }]
        }
        40..72 => {
            let t = std::f32::consts::TAU / 32.;
            let phase = (slot - WATER_START) as f32 * t;
            let u = x as f32 * t * 2.;
            let v = y as f32 * t * 2.;
            let ripple = (v * 3. + (u + phase).sin() + phase).sin() + (u + v * 2. - phase).sin();
            match (ripple * 3. + (n % 3) as f32) as i32 {
                ..=-3 => 0x2159b6,
                -2..=0 => 0x2764c4,
                1..=4 => 0x3074d2,
                5..=6 => 0x4085de,
                _ => 0x6ca6ed,
            }
        }
        _ => 0,
    }
}

pub(super) fn atlas() -> RgbaImage {
    let mut out = RgbaImage::new(WIDTH, HEIGHT);
    let step = TILE / 16;
    for slot in (0..crate::terrain::GOLD_BLOCK).chain(WATER_START..WATER_START + 32) {
        if slot == 6 {
            continue;
        }
        for y in 0..16 {
            for x in 0..16 {
                let [_, r, g, b] = pixel(slot, x, y).to_be_bytes();
                let ox = slot % GRID * TILE + x * step;
                let oy = slot / GRID * TILE + y * step;
                for u in ox..ox + step {
                    for v in oy..oy + step {
                        out.put_pixel(u, v, Rgba([r, g, b, 255]));
                    }
                }
            }
        }
    }
    interface(&mut out);
    out
}

// Beveled slate with a copper inlay. The 3 UI sprites share one strip.
fn interface(out: &mut RgbaImage) {
    use super::{AIM, BAR, SELECT};
    for [ox, oy, w, h] in [BAR, SELECT, AIM] {
        for y in 0..h {
            for x in 0..w {
                let edge = x.min(w - 1 - x).min(y).min(h - 1 - y);
                let rgba = if ox == BAR[0] && oy == BAR[1] {
                    match (edge, x % 20, y) {
                        (0, _, _) => [22, 20, 22, 255],
                        (1, _, _) => [126, 122, 116, 255],
                        (_, 0, _) | (_, _, 19) => [124, 125, 124, 236],
                        (_, 1, _) | (_, _, 2) => [39, 37, 43, 240],
                        _ => [25, 23, 29, 174],
                    }
                } else if oy == SELECT[1] && ox == SELECT[0] {
                    match edge {
                        0 => [57, 35, 25, 255],
                        1 => [255, 234, 189, 255],
                        2 => [225, 157, 86, 255],
                        _ => continue,
                    }
                } else {
                    let dx = x.abs_diff(7);
                    let dy = y.abs_diff(7);
                    match (dx.min(dy), dx.max(dy)) {
                        (0, 2..=6) | (0, 0) => [255, 255, 255, 255],
                        (0..=1, 1..=7) => [12, 15, 20, 165],
                        _ => continue,
                    }
                };
                out.put_pixel(ox + x, oy + y, Rgba(rgba));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn faces_have_distinct_materials_and_water_moves() {
        let tex = atlas();
        let tile = |i: u32| {
            image::imageops::crop_imm(&tex, i % GRID * TILE, i / GRID * TILE, TILE, TILE).to_image()
        };
        for slot in (0..crate::terrain::GOLD_BLOCK)
            .chain(WATER_START..WATER_START + 32)
            .filter(|&i| i != 6)
        {
            let material = tile(slot);
            assert!(material.pixels().all(|p| p[3] == 255));
            assert!(material.pixels().any(|p| p != material.get_pixel(0, 0)));
        }
        assert_eq!(tile(7), tile(11));
        for (a, b) in [
            (0, 9),
            (9, 11),
            (2, 10),
            (12, 13),
            (14, 15),
            (WATER_START, WATER_START + 1),
        ] {
            assert_ne!(tile(a), tile(b));
        }
    }
}
