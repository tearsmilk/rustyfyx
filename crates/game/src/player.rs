use macroquad::prelude::*;
use rustyfyx_world::{Position, World, ray};

/// Keep absolute coordinates integral and only convert short distances to floats.
#[derive(Clone, Copy)]
pub struct Player {
    pub base: Position,
    pub sub: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub flying: bool,
    speed_y: f32,
    grounded: bool,
}

fn plus(base: Position, d: [i32; 3]) -> Option<Position> {
    Some([
        base[0].checked_add(i64::from(d[0]))?,
        base[1].checked_add(i64::from(d[1]))?,
        base[2].checked_add(i64::from(d[2]))?,
    ])
}
const LOW: Vec3 = Vec3::new(-0.3, -1.62, -0.3);
const HIGH: Vec3 = Vec3::new(0.3, 0.18, 0.3);

impl Player {
    pub fn spawn(height: i64) -> Self {
        Self {
            base: [8, height + 4, 15],
            sub: vec3(0.5, 0.5, 0.5),
            yaw: -0.39,
            pitch: -0.21,
            flying: true,
            speed_y: 0.,
            grounded: false,
        }
    }
    pub fn direction(&self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        let (p, q) = self.pitch.sin_cos();
        vec3(s * q, p, -c * q)
    }
    pub fn overlaps(&self, p: Position) -> bool {
        let v = crate::render::relative(p, self.base);
        (self.sub + HIGH).cmpgt(v).all() && (self.sub + LOW).cmplt(v + Vec3::ONE).all()
    }
    fn blocked(&self, w: &World, sub: Vec3) -> bool {
        let lo = (sub + LOW).floor().as_ivec3();
        let hi = (sub + HIGH - Vec3::splat(1e-5)).floor().as_ivec3();
        for x in lo.x..=hi.x {
            for y in lo.y..=hi.y {
                for z in lo.z..=hi.z {
                    if plus(self.base, [x, y, z]).is_none_or(|p| w.solid(p)) {
                        return true;
                    }
                }
            }
        }
        false
    }
    /// If a saved build covers the starting position, find space above it.
    /// Retry after streaming the next layer for towers taller than the view.
    pub fn clear_spawn(&mut self, w: &World) -> bool {
        for _ in 0..48 {
            if !self.blocked(w, self.sub) {
                return true;
            }
            self.base[1] = self.base[1].saturating_add(1);
        }
        false
    }
    pub fn advance(&mut self, w: &World, input: Vec3, dt: f32, fast: bool) {
        let dir = vec3(self.yaw.sin(), 0., -self.yaw.cos());
        let speed = if self.flying {
            if fast { 21. } else { 8. }
        } else if fast {
            6.5
        } else {
            4.3
        };
        let mut v = (dir * input.z + dir.cross(Vec3::Y) * input.x).normalize_or_zero() * speed;
        if self.flying {
            self.speed_y = input.y * speed;
        } else {
            if self.grounded && input.y > 0. {
                self.speed_y = 8.5;
            }
            self.speed_y = (self.speed_y - 25. * dt).max(-37.);
        }
        v.y = self.speed_y;
        let steps = ((v.abs().max_element() * dt / 0.18).ceil() as i32).max(1);
        let mut step = v * dt / steps as f32;
        self.grounded = false;
        for _ in 0..steps {
            for axis in [1, 0, 2] {
                if step[axis] == 0. {
                    continue;
                }
                let mut next = self.sub;
                next[axis] += step[axis];
                if self.blocked(w, next) {
                    let mut lo = 0.;
                    let mut hi = 1.;
                    for _ in 0..12 {
                        let mid = (lo + hi) * 0.5;
                        next[axis] = self.sub[axis] + step[axis] * mid;
                        if self.blocked(w, next) {
                            hi = mid;
                        } else {
                            lo = mid;
                        }
                    }
                    next[axis] = self.sub[axis] + step[axis] * lo;
                    if axis == 1 {
                        self.grounded = step[axis] < 0.;
                        self.speed_y = 0.;
                    }
                    step[axis] = 0.;
                }
                let carry = next.floor();
                if let Some(base) = plus(self.base, carry.as_ivec3().to_array()) {
                    self.base = base;
                    self.sub = next - carry;
                }
            }
        }
    }

    /// The last empty cell before a hit is the placement cell.
    pub fn target(&self, w: &World) -> Option<(Position, Option<Position>)> {
        let mut previous = None;
        let from = self.sub.to_array().map(f64::from);
        let to = (self.sub + self.direction() * 8.).to_array().map(f64::from);
        ray::traverse(from, to, |p| {
            let cell = plus(self.base, p.0)?;
            if w.solid(cell) {
                return Some((cell, previous));
            }
            previous = Some(cell);
            None
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restart_above_a_build_crosses_vertical_seam() {
        let mut p = Player::spawn(9);
        let mut w = World::default();
        for y in 13..=16 {
            w.set([8, y, 15], true);
        }
        assert!(p.clear_spawn(&w));
        assert_eq!(p.base, [8, 19, 15]);
        assert!(!p.blocked(&w, p.sub));
    }
    #[test]
    fn walking_lands_jumps_and_stops_before_a_wall() {
        let mut world = World::default();
        for x in 6..11 {
            for z in 8..18 {
                world.set([x, 0, z], true);
                if z == 10 {
                    for y in 1..5 {
                        world.set([x, y, z], true);
                    }
                }
            }
        }
        let mut p = Player::spawn(0);
        p.flying = false;
        p.yaw = 0.;
        for _ in 0..60 {
            p.advance(&world, Vec3::ZERO, 0.02, false);
        }
        assert!(p.grounded);
        assert_eq!(p.base[1], 2);
        assert!((p.sub.y - 0.62).abs() < 0.001);
        p.advance(&world, Vec3::Y, 0.02, false);
        assert!(!p.grounded);
        assert!(p.sub.y > 0.7);
        for _ in 0..90 {
            p.advance(&world, Vec3::Z, 0.05, true);
        }
        assert!(p.grounded);
        assert_eq!(p.base[2], 11);
        assert!((p.sub.z - 0.3).abs() < 0.001);
    }
    #[test]
    fn target_on_an_xyz_seam_keeps_adjacent_placement_cell() {
        let mut w = World::default();
        let mut p = Player::spawn(0);
        p.base = [-2, 1 << 56, 16];
        p.yaw = 0.;
        p.pitch = 0.;
        let hit = [-2, 1 << 56, 15];
        w.set(hit, true);
        assert_eq!(p.target(&w), Some((hit, Some(p.base))));
        assert!(p.overlaps(p.base));
        assert!(!p.overlaps(hit));
        w.set(hit, false);
        assert!(p.target(&w).is_none());
    }
    #[test]
    fn fast_flight_cannot_tunnel_through_a_floor() {
        let mut w = World::default();
        w.set([8, 0, 15], true);
        let mut p = Player::spawn(0);
        for _ in 0..4 {
            p.advance(&w, -Vec3::Y, 0.08, true);
        }
        assert_eq!(p.base, [8, 2, 15]);
        assert!((p.sub.y - 0.62).abs() < 0.001);
    }
}
