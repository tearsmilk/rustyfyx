//! Native cubic world with a separate Java Edition compatibility layer.
mod chunk;
mod coords;
pub mod java;
pub mod noise;
pub mod ray;
pub mod storage;
mod view;
pub mod wire;

pub use chunk::Chunk;
pub use coords::{ChunkKey, EDGE, LocalPos, Position, VOLUME, java_block};
use std::collections::BTreeMap;
pub use view::View;

pub type Quad = [[i128; 3]; 4];

#[derive(Default)]
pub struct World {
    chunks: BTreeMap<ChunkKey, Chunk>,
}

impl World {
    /// Count of nonempty cubes, not vertical columns.
    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }
    pub fn chunk(&self, key: ChunkKey) -> Option<&Chunk> {
        self.chunks.get(&key)
    }
    pub fn unload(&mut self, key: ChunkKey) -> Option<Chunk> {
        self.chunks.remove(&key)
    }
    /// Replaces only the cube with the corresponding XYZ address.
    pub fn load(&mut self, chunk: Chunk) -> Option<Chunk> {
        if chunk.occupied() == 0 {
            return self.unload(chunk.key());
        }
        self.chunks.insert(chunk.key(), chunk)
    }
    pub fn state(&self, p: Position) -> u32 {
        self.chunk(ChunkKey::of(p))
            .map_or(0, |c| c.get(LocalPos::of(p)))
    }
    pub fn set_state(&mut self, p: Position, state: u32) -> u32 {
        let key = ChunkKey::of(p);
        let chunk = if state == 0 {
            let Some(chunk) = self.chunks.get_mut(&key) else {
                return 0;
            };
            chunk
        } else {
            self.chunks.entry(key).or_insert_with(|| Chunk::new(key))
        };
        let old = chunk.set(LocalPos::of(p), state);
        if chunk.occupied() == 0 {
            self.unload(key);
        }
        old
    }
    pub fn solid(&self, p: Position) -> bool {
        self.state(p) != 0
    }
    pub fn set(&mut self, p: Position, solid: bool) {
        self.set_state(p, u32::from(solid));
    }
    pub fn voxels(&self) -> impl Iterator<Item = Position> + '_ {
        self.chunks.values().flat_map(Chunk::voxels)
    }
    /// Cast in coordinates relative to an integer anchor to preserve sub-block
    /// precision even when the absolute world coordinate exceeds 2^53.
    pub fn first_solid(&self, anchor: Position, from: [f64; 3], to: [f64; 3]) -> Option<Position> {
        ray::traverse(from, to, |java::BlockPos([x, y, z])| {
            let p = [
                anchor[0].checked_add(i64::from(x))?,
                anchor[1].checked_add(i64::from(y))?,
                anchor[2].checked_add(i64::from(z))?,
            ];
            self.solid(p).then_some(p)
        })
    }
    pub fn surface(&self) -> impl Iterator<Item = Quad> + '_ {
        self.voxels().flat_map(|p| self.faces(p))
    }
    /// Check all six neighbors against the entire world, including adjacent cubes.
    pub fn chunk_surface(&self, key: ChunkKey) -> impl Iterator<Item = Quad> + '_ {
        self.chunk(key)
            .into_iter()
            .flat_map(Chunk::voxels)
            .flat_map(|p| self.faces(p))
    }
    /// Chunk-local mesh for the GPU. Subtract the origin as integers before
    /// any floating-point conversion, so adjacent corners remain distinct.
    pub fn local_mesh(&self, key: ChunkKey) -> impl Iterator<Item = [[u8; 3]; 4]> + '_ {
        let origin = key.origin().map(i128::from);
        self.chunk_surface(key).map(move |quad| {
            quad.map(|corner| std::array::from_fn(|i| (corner[i] - origin[i]) as u8))
        })
    }

    pub fn faces(&self, p: Position) -> impl Iterator<Item = Quad> + '_ {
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
                let mut origin = p.map(i128::from);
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
        w.set([i64::MIN, 0, 0], true);
        w.set([i64::MAX, 0, 0], true);
        assert_eq!(w.surface().count(), 12);
        assert_eq!(
            w.surface().flatten().map(|p| p[0]).max(),
            Some(i128::from(i64::MAX) + 1)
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
