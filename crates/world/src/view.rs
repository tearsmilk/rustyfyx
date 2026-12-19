//! Finite working sets in an unbounded-by-game-height world.
use crate::{ChunkKey, Position};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    lo: Position,
    hi: Position,
}

impl View {
    /// Per-axis radii in chunks. Clamp at the address space edges, never wrap.
    pub fn new(center: ChunkKey, radii: [u32; 3]) -> Self {
        let c = center.xyz();
        Self {
            lo: std::array::from_fn(|i| (c[i] - i64::from(radii[i])).max(ChunkKey::MIN)),
            hi: std::array::from_fn(|i| (c[i] + i64::from(radii[i])).min(ChunkKey::MAX)),
        }
    }
    pub fn contains(self, key: ChunkKey) -> bool {
        (0..3).all(|i| (self.lo[i]..=self.hi[i]).contains(&key.xyz()[i]))
    }
    pub fn keys(self) -> impl Iterator<Item = ChunkKey> {
        let [x, y, z] = self.lo;
        let [u, v, w] = self.hi;
        (z..=w).flat_map(move |k| {
            (y..=v).flat_map(move |j| (x..=u).map(move |i| ChunkKey::new([i, j, k]).unwrap()))
        })
    }
    /// Visit only cubes in self but not in other. Slice off up to six
    /// disjoint slabs, so a one-chunk move only touches the exposed plane.
    pub fn excluding(self, other: Self) -> impl Iterator<Item = ChunkKey> {
        let mut slabs = [None; 6];
        let mut rest = self;
        for i in 0..3 {
            if rest.lo[i] > other.hi[i] || rest.hi[i] < other.lo[i] {
                slabs[2 * i] = Some(rest);
                break;
            }
            if rest.lo[i] < other.lo[i] {
                let mut part = rest;
                part.hi[i] = other.lo[i] - 1;
                slabs[2 * i] = Some(part);
                rest.lo[i] = other.lo[i];
            }
            if rest.hi[i] > other.hi[i] {
                let mut part = rest;
                part.lo[i] = other.hi[i] + 1;
                slabs[2 * i + 1] = Some(part);
                rest.hi[i] = other.hi[i];
            }
        }
        slabs.into_iter().flatten().flat_map(Self::keys)
    }
}
