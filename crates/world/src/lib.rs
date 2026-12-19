//! Sparse voxel storage and surface extraction, independent of the renderer.
use std::collections::BTreeMap;

pub type Position = [i32; 3];
pub type Quad = [[i64; 3]; 4];

const EDGE: i32 = 16;
const ROWS: usize = (EDGE * EDGE) as usize;

// Each row packs the sixteen X coordinates into a single word.
#[derive(Default)]
pub struct World {
    chunks: BTreeMap<Position, Box<[u16; ROWS]>>,
}

fn address(p: Position) -> (Position, usize, u16) {
    let chunk = p.map(|v| v.div_euclid(EDGE));
    let [x, y, z] = p.map(|v| v.rem_euclid(EDGE));
    (chunk, (y * EDGE + z) as usize, 1 << x)
}

impl World {
    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn solid(&self, p: Position) -> bool {
        let (key, row, bit) = address(p);
        self.chunks
            .get(&key)
            .is_some_and(|rows| rows[row] & bit != 0)
    }

    pub fn set(&mut self, p: Position, solid: bool) {
        let (key, row, bit) = address(p);
        if solid {
            self.chunks
                .entry(key)
                .or_insert_with(|| Box::new([0; ROWS]))[row] |= bit;
        } else if let Some(rows) = self.chunks.get_mut(&key) {
            rows[row] &= !bit;
            if rows.iter().all(|&bits| bits == 0) {
                self.chunks.remove(&key);
            }
        }
    }

    /// Stable order across runs, regardless of insertion order.
    pub fn voxels(&self) -> impl Iterator<Item = Position> + '_ {
        self.chunks.iter().flat_map(|(&key, rows)| {
            let [x, y, z] = key.map(|v| v * EDGE);
            rows.iter().enumerate().flat_map(move |(row, &bits)| {
                let mut remaining = bits;
                std::iter::from_fn(move || {
                    if remaining == 0 {
                        return None;
                    }
                    let offset = remaining.trailing_zeros() as i32;
                    remaining &= remaining - 1;
                    Some([x + offset, y + row as i32 / EDGE, z + row as i32 % EDGE])
                })
            })
        })
    }

    /// Exposed unit faces, counterclockwise when viewed from outside.
    /// Corners use i64 because the last voxel can end at i32::MAX + 1.
    pub fn surface(&self) -> impl Iterator<Item = Quad> + '_ {
        self.voxels().flat_map(move |p| {
            (0..3).flat_map(move |axis| {
                [-1, 1].into_iter().filter_map(move |sign| {
                    let mut neighbor = p;
                    if let Some(n) = p[axis].checked_add(sign) {
                        neighbor[axis] = n;
                        if self.solid(neighbor) {
                            return None;
                        }
                    }
                    // Cyclic axes give u cross v = positive face normal.
                    let mut u = (axis + 1) % 3;
                    let mut v = (axis + 2) % 3;
                    let mut origin = p.map(i64::from);
                    if sign > 0 {
                        origin[axis] += 1;
                    } else {
                        std::mem::swap(&mut u, &mut v);
                    }
                    Some([(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| {
                        let mut corner = origin;
                        corner[u] += a;
                        corner[v] += b;
                        corner
                    }))
                })
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_air_allocates_nothing() {
        let mut world = World::default();
        world.set([-1, 0, 0], false);
        assert_eq!(world.chunk_count(), 0);
        assert_eq!(world.surface().count(), 0);
    }

    #[test]
    fn seams_and_removal_on_all_axes() {
        for axis in 0..3 {
            for edge in [-16, 0, 16] {
                let mut w = World::default();
                let mut a = [0; 3];
                a[axis] = edge;
                let mut b = a;
                b[axis] -= 1;
                w.set(a, true);
                w.set(b, true);
                w.set(b, true);
                assert_eq!(w.chunk_count(), 2);
                assert_eq!(w.voxels().collect::<Vec<_>>(), [b, a]);
                assert_eq!(w.surface().count(), 10);
                w.set(a, false);
                assert_eq!(w.chunk_count(), 1);
                assert_eq!(w.surface().count(), 6);
                w.set(b, false);
                assert_eq!(w.chunk_count(), 0);
            }
        }
    }

    #[test]
    fn full_chunk_has_only_exterior_faces() {
        let mut w = World::default();
        for x in -16..0 {
            for y in 0..16 {
                for z in 16..32 {
                    w.set([x, y, z], true);
                }
            }
        }
        assert_eq!(w.chunk_count(), 1);
        assert_eq!(w.voxels().count(), 4096);
        assert_eq!(w.surface().count(), 6 * 16 * 16);
        w.set([-8, 8, 24], false);
        assert_eq!(w.surface().count(), 6 * 16 * 16 + 6);
    }

    #[test]
    fn extreme_coordinates_do_not_wrap() {
        let mut w = World::default();
        w.set([i32::MIN, 0, 0], true);
        w.set([i32::MAX, 0, 0], true);
        assert_eq!(w.surface().count(), 12);
        assert_eq!(
            w.surface().flatten().map(|p| p[0]).max(),
            Some(i64::from(i32::MAX) + 1)
        );
    }

    #[test]
    fn unit_cube_normals_point_outward() {
        let mut w = World::default();
        w.set([0; 3], true);
        for [a, b, _, d] in w.surface() {
            let axis = (0..3).find(|&i| a[i] == b[i] && a[i] == d[i]).unwrap();
            let u = (axis + 1) % 3;
            let v = (axis + 2) % 3;
            let normal = (b[u] - a[u]) * (d[v] - a[v]) - (b[v] - a[v]) * (d[u] - a[u]);
            assert_eq!(normal, 2 * a[axis] - 1);
        }
    }
}
