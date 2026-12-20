//! Shared block-state geometry. Bake local positions and UVs once per variant.
use crate::terrain::*;
use macroquad::prelude::*;
use rustyfyx_world::{Position, noise::LegacyRandom};

pub const DIRS: [IVec3; 6] = [
    IVec3::NEG_Y,
    IVec3::Y,
    IVec3::NEG_Z,
    IVec3::Z,
    IVec3::NEG_X,
    IVec3::X,
];

pub struct Face {
    pub points: [Vec3; 4],
    pub uv: [Vec2; 4],
    pub normal: IVec3,
    pub cull: Option<IVec3>,
    pub slot: u32,
    pub shade: bool,
}

// Top left, bottom left, bottom right, top right as seen from outside.
pub fn corners(i: usize, low: Vec3, high: Vec3) -> [Vec3; 4] {
    let [x, y, z] = low.to_array();
    let [a, b, c] = high.to_array();
    match i {
        0 => [[x, y, c], [x, y, z], [a, y, z], [a, y, c]],
        1 => [[x, b, z], [x, b, c], [a, b, c], [a, b, z]],
        2 => [[a, b, z], [a, y, z], [x, y, z], [x, b, z]],
        3 => [[x, b, c], [x, y, c], [a, y, c], [a, b, c]],
        4 => [[x, b, z], [x, y, z], [x, y, c], [x, b, c]],
        _ => [[a, b, c], [a, y, c], [a, y, z], [a, b, z]],
    }
    .map(Vec3::from_array)
}

pub fn default_uv(i: usize, p: Vec3) -> Vec2 {
    match i {
        0 => vec2(p.x, 1. - p.z),
        1 => vec2(p.x, p.z),
        2 => vec2(1. - p.x, 1. - p.y),
        3 => vec2(p.x, 1. - p.y),
        4 => vec2(p.z, 1. - p.y),
        _ => vec2(1. - p.z, 1. - p.y),
    }
}

pub fn tile_index(id: u32, dir: IVec3) -> u32 {
    match id {
        GRASS => match dir.y {
            1 => 0,
            -1 => 11,
            _ => 9,
        },
        WOOD | LOG_X | LOG_Z => {
            let axis = match id {
                LOG_X => 0,
                LOG_Z => 2,
                _ => 1,
            };
            if dir[axis] != 0 { 10 } else { 2 }
        }
        SLAB | SLAB_TOP | SLAB_DOUBLE | PLANKS => 12,
        BOOKSHELF if dir.y != 0 => 12,
        TABLE => match dir {
            IVec3::Y => 13,
            IVec3::NEG_Y => 12,
            IVec3::NEG_Z | IVec3::NEG_X => 14,
            _ => 15,
        },
        _ => id.saturating_sub(1),
    }
}

fn fallback(id: u32) -> Vec<Face> {
    let (low, high) = vertical_bounds(id);
    DIRS.into_iter()
        .enumerate()
        .map(|(i, normal)| {
            let points = corners(i, vec3(0., low, 0.), vec3(1., high, 1.));
            let mut uv = points.map(|v| default_uv(i, v));
            if (id == LOG_X && normal.x == 0) || (id == LOG_Z && normal.y == 0 && normal.z == 0) {
                uv.rotate_left(1);
            }
            let internal = (i == 0 && low > 0.) || (i == 1 && high < 1.);
            Face {
                points,
                uv,
                normal,
                cull: (!internal).then_some(normal),
                slot: tile_index(id, normal),
                shade: true,
            }
        })
        .collect()
}

// Java Mth.getSeed uses an int multiplication on X and a long on Z.
fn sample([x, y, z]: Position, bound: i32) -> i32 {
    let seed = i64::from((x as i32).wrapping_mul(3129871))
        ^ i64::from(z as i32).wrapping_mul(116129781)
        ^ i64::from(y as i32);
    let seed = seed
        .wrapping_mul(seed)
        .wrapping_mul(42317861)
        .wrapping_add(seed.wrapping_mul(11))
        >> 16;
    LegacyRandom::new(seed).bounded(bound)
}

pub struct Variants {
    pub choices: Vec<(i32, Vec<Face>)>,
    pub opaque: bool,
}
impl Variants {
    fn select(&self, p: Position) -> &[Face] {
        if self.choices.len() == 1 {
            return &self.choices[0].1;
        }
        let mut r = sample(p, self.choices.iter().map(|x| x.0).sum());
        for (weight, faces) in &self.choices {
            if r < *weight {
                return faces;
            }
            r -= weight;
        }
        unreachable!("positive weights")
    }
}

pub struct Models(pub [Variants; GOLD_BLOCK as usize + 1]);
impl Default for Models {
    fn default() -> Self {
        Self(std::array::from_fn(|i| Variants {
            choices: vec![(1, fallback(i as u32))],
            opaque: !matches!(i as u32, 0 | SLAB | SLAB_TOP),
        }))
    }
}
impl Models {
    pub fn faces(&self, id: u32, p: Position) -> &[Face] {
        self.0
            .get(id as usize)
            .unwrap_or(&self.0[STONE as usize])
            .select(p)
    }
    pub fn opaque(&self, id: u32) -> bool {
        self.0.get(id as usize).is_none_or(|v| v.opaque)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn winding_and_half_slab_uvs() {
        for face in fallback(SLAB) {
            let [a, b, c, _] = face.points;
            assert_eq!((b - a).cross(c - a).normalize(), face.normal.as_vec3());
            if face.normal.y == 0 {
                assert_eq!(face.uv[0].y, 0.5)
            }
            if face.normal == IVec3::Y {
                assert!(face.cull.is_none())
            }
        }
    }

    #[test]
    fn weighted_rolls_match_26_3() {
        let mut digest = 1u64;
        for i in -4096..=4096 {
            for bound in [4, 17, 1073741825] {
                let v = sample([i * 7919, i, 31 - i * 8191], bound);
                digest = digest.wrapping_mul(31).wrapping_add(v as u64);
            }
        }
        let expected = include_str!("../../client/tests/reference.txt")
            .lines()
            .find_map(|s| s.strip_prefix("variants "))
            .unwrap();
        assert_eq!(format!("{digest:016x}"), expected);
    }
}
