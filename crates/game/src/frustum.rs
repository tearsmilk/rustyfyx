//! Camera-relative Frustum.isVisible from 26.3. As in JOML, reject a box
//! only when its most positive corner is outside one of the six clip planes.
#[cfg(test)]
use crate::render::FOV;
use macroquad::prelude::{Mat4, Vec3, Vec4};

pub struct Frustum([Vec4; 6]);
impl Frustum {
    pub fn new(dir: Vec3, aspect: f32, fov: f32) -> Self {
        let view = Mat4::look_at_rh(Vec3::ZERO, dir, Vec3::Y);
        let clip = Mat4::perspective_rh_gl(fov, aspect, 0.035, 130.) * view;
        let w = clip.row(3);
        Self([
            w + clip.row(0),
            w - clip.row(0),
            w + clip.row(1),
            w - clip.row(1),
            w + clip.row(2),
            w - clip.row(2),
        ])
    }

    pub fn visible(&self, min: Vec3, max: Vec3) -> bool {
        self.0.iter().all(|plane| {
            let n = plane.truncate();
            let positive = Vec3::select(n.cmpge(Vec3::ZERO), max, min);
            n.dot(positive) >= -plane.w
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn java_frustum_27783_boxes() {
        let mut digest = 1u64;
        for aspect in [1., 1.6, 0.75] {
            let f = Frustum::new(Vec3::new(-0.41, -0.23, -0.92), aspect, FOV);
            let cam = Vec3::new(8.5, 11.25, 15.75);
            for x in -10..=10 {
                for y in -10..=10 {
                    for z in -10..=10 {
                        let min = Vec3::new(x as f32, y as f32, z as f32) * 16. - cam;
                        let visible = f.visible(min, min + Vec3::splat(16.));
                        digest = digest.wrapping_mul(31).wrapping_add(u64::from(visible));
                    }
                }
            }
        }
        let expected = include_str!("../../client/tests/reference.txt")
            .lines()
            .find_map(|s| s.strip_prefix("frustum "))
            .unwrap();
        assert_eq!(format!("{digest:016x}"), expected);
    }
}
