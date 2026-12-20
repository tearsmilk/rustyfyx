use crate::terrain::{LOG_X, LOG_Z, SLAB, SLAB_DOUBLE, SLAB_TOP, WOOD, vertical_bounds};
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

#[derive(Debug, Clone, Copy)]
pub struct Hit {
    pub cell: Position,
    pub normal: IVec3,
    pub height: f32,
}
impl Hit {
    pub fn placement(self, w: &World, item: u32) -> Option<(Position, u32)> {
        let face = self.normal;
        if item == SLAB {
            let above = self.height > 0.5;
            let merge = match w.state(self.cell) {
                SLAB => face.y > 0 || (face.y == 0 && above),
                SLAB_TOP => face.y < 0 || (face.y == 0 && !above),
                _ => false,
            };
            if merge {
                return Some((self.cell, SLAB_DOUBLE));
            }
        }
        let dest = plus(self.cell, face.to_array())?;
        let current = w.state(dest);
        if item == SLAB && matches!(current, SLAB | SLAB_TOP) {
            return Some((dest, SLAB_DOUBLE));
        }
        if current != 0 {
            return None;
        }
        let state = match item {
            WOOD if face.x != 0 => LOG_X,
            WOOD if face.z != 0 => LOG_Z,
            SLAB if face.y < 0 || (face.y == 0 && self.height > 0.5) => SLAB_TOP,
            _ => item,
        };
        Some((dest, state))
    }
}

// Slab intersection in camera-relative coordinates. The grid walk alone can
// visit the empty half of a cell and cannot tell which face the ray entered.
fn ray_box(origin: Vec3, dir: Vec3, state: u32) -> Option<(IVec3, f32)> {
    let (low, high) = vertical_bounds(state);
    let min = vec3(0., low, 0.);
    let max = vec3(1., high, 1.);
    let mut near = f32::NEG_INFINITY;
    let mut far = 8f32;
    let mut normal = IVec3::ZERO;
    for axis in 0..3 {
        if dir[axis] == 0. {
            if origin[axis] < min[axis] || origin[axis] >= max[axis] {
                return None;
            }
            continue;
        }
        let a = (min[axis] - origin[axis]) / dir[axis];
        let b = (max[axis] - origin[axis]) / dir[axis];
        if a.min(b) > near {
            near = a.min(b);
            normal = IVec3::ZERO;
            normal[axis] = if dir[axis] > 0. { -1 } else { 1 };
        }
        far = far.min(a.max(b));
        if far < near || far <= 0. {
            return None;
        }
    }
    Some((normal, (origin.y + near.max(0.) * dir.y).clamp(low, high)))
}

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
    pub fn overlaps(&self, p: Position, state: u32) -> bool {
        let v = crate::render::relative(p, self.base);
        let (low, high) = vertical_bounds(state);
        (self.sub + HIGH).cmpgt(v + Vec3::Y * low).all()
            && (self.sub + LOW).cmplt(v + vec3(1., high, 1.)).all()
    }
    fn blocked(&self, w: &World, sub: Vec3) -> bool {
        let lo = (sub + LOW).floor().as_ivec3();
        let hi = (sub + HIGH - Vec3::splat(1e-5)).floor().as_ivec3();
        for x in lo.x..=hi.x {
            for y in lo.y..=hi.y {
                for z in lo.z..=hi.z {
                    let Some(cell) = plus(self.base, [x, y, z]) else {
                        return true;
                    };
                    let state = w.state(cell);
                    let (bottom, top) = vertical_bounds(state);
                    if state != 0
                        && sub.y + HIGH.y > y as f32 + bottom + 1e-5
                        && sub.y + LOW.y < y as f32 + top - 1e-5
                    {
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
                let blocked = self.blocked(w, next);
                // Raise the full player box first. Never step into a low overhang.
                let lift = Vec3::Y * 0.5;
                if blocked
                    && axis != 1
                    && !self.flying
                    && self.grounded
                    && !self.blocked(w, self.sub + lift)
                    && !self.blocked(w, next + lift)
                {
                    next += lift;
                } else if blocked {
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

    pub fn target(&self, w: &World) -> Option<Hit> {
        let dir = self.direction();
        let from = self.sub.to_array().map(f64::from);
        let to = (self.sub + dir * 8.).to_array().map(f64::from);
        ray::traverse(from, to, |p| {
            let cell = plus(self.base, p.0)?;
            let state = w.state(cell);
            if state == 0 {
                return None;
            }
            let origin = self.sub - IVec3::from_array(p.0).as_vec3();
            let (normal, height) = ray_box(origin, dir, state)?;
            Some(Hit {
                cell,
                normal,
                height,
            })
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
        let result = p.target(&w).unwrap();
        assert_eq!(result.cell, hit);
        assert_eq!(result.placement(&w, WOOD), Some((p.base, LOG_Z)));
        assert!(p.overlaps(p.base, WOOD));
        assert!(!p.overlaps(hit, WOOD));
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

    #[test]
    fn ray_passes_through_empty_half_then_hits_internal_face() {
        let mut p = Player::spawn(0);
        let mut w = World::default();
        p.base = [15, 1 << 56, 16];
        p.sub = vec3(0.5, 0.75, 0.5);
        p.yaw = 0.;
        p.pitch = 0.;
        let slab = [15, 1 << 56, 15];
        let wall = [15, 1 << 56, 14];
        w.set_state(slab, SLAB);
        w.set_state(wall, WOOD);
        let hit = p.target(&w).unwrap();
        assert_eq!(hit.cell, wall);
        assert_eq!(hit.placement(&w, WOOD), None);
        assert_eq!(hit.placement(&w, SLAB), Some((slab, SLAB_DOUBLE)));
        p.pitch = -0.3;
        let hit = p.target(&w).unwrap();
        assert_eq!(hit.cell, slab);
        assert_eq!(hit.normal, IVec3::Y);
        assert_eq!(hit.placement(&w, SLAB), Some((slab, SLAB_DOUBLE)));
    }
    #[test]
    fn slab_and_pillar_placement_depend_on_face() {
        let mut w = World::default();
        let mut hit = Hit {
            cell: [0; 3],
            normal: IVec3::X,
            height: 0.5,
        };
        assert_eq!(hit.placement(&w, SLAB), Some(([1, 0, 0], SLAB)));
        assert_eq!(hit.placement(&w, WOOD), Some(([1, 0, 0], LOG_X)));
        hit.height = 0.51;
        assert_eq!(hit.placement(&w, SLAB), Some(([1, 0, 0], SLAB_TOP)));
        hit.normal = IVec3::NEG_Y;
        assert_eq!(hit.placement(&w, SLAB), Some(([0, -1, 0], SLAB_TOP)));
        w.set_state(hit.cell, SLAB_TOP);
        assert_eq!(hit.placement(&w, SLAB), Some(([0; 3], SLAB_DOUBLE)));
        hit.cell = [0, i64::MIN, 0];
        assert_eq!(hit.placement(&w, WOOD), None);
    }
    #[test]
    fn player_stands_half_a_block_lower_on_bottom_slab() {
        let mut w = World::default();
        w.set_state([8, 0, 15], SLAB);
        let mut p = Player::spawn(0);
        p.flying = false;
        for _ in 0..60 {
            p.advance(&w, Vec3::ZERO, 0.02, false);
        }
        assert!(p.grounded);
        assert_eq!(p.base[1], 2);
        assert!((p.sub.y - 0.12).abs() < 0.001);
        assert!(p.overlaps([8, 0, 15], SLAB_DOUBLE));
    }

    #[test]
    fn step_up_needs_headroom() {
        for ceiling in [false, true] {
            let mut w = World::default();
            for z in 8..=16 {
                w.set_state([8, 0, z], WOOD);
                if z < 14 {
                    w.set_state([8, 1, z], SLAB);
                }
                if ceiling {
                    w.set_state([8, 3, z], WOOD);
                }
            }
            let mut p = Player::spawn(0);
            p.base = [8, 2, 15];
            p.sub.y = 0.62;
            p.pitch = 0.;
            p.yaw = 0.;
            p.flying = false;
            for _ in 0..28 {
                p.advance(&w, Vec3::Z, 0.02, false);
            }
            assert_eq!(p.base[2] < 14, !ceiling);
            assert!(!p.blocked(&w, p.sub));
            assert!(p.grounded);
        }
    }
}
