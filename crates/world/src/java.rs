//! Coordinate conventions used by Java Edition 26.3.
//! Packed positions deliberately discard high bits just like their Java codecs.
//! World storage keys always retain the original, untruncated coordinates.

use crate::LocalPos;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct BlockPos(pub [i32; 3]);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, PartialOrd, Ord, Hash)]
pub struct SectionPos(pub [i32; 3]);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, PartialOrd, Ord, Hash)]
pub struct ChunkPos(pub i32, pub i32);

fn pack_xyz([x, y, z]: [i32; 3], horizontal: u32) -> i64 {
    let vertical = 64 - 2 * horizontal;
    let mask = (1_i64 << horizontal) - 1;
    (i64::from(x) << (64 - horizontal))
        | ((i64::from(z) & mask) << vertical)
        | (i64::from(y) & ((1_i64 << vertical) - 1))
}

fn unpack_xyz(key: i64, horizontal: u32) -> [i32; 3] {
    // Move each field's sign bit to bit 63 before the arithmetic shift.
    [
        (key >> (64 - horizontal)) as i32,
        (key << (2 * horizontal) >> (2 * horizontal)) as i32,
        (key << horizontal >> (64 - horizontal)) as i32,
    ]
}

impl BlockPos {
    pub fn containing(point: [f64; 3]) -> Self {
        Self(point.map(|v| v.floor() as i32))
    }
    pub fn pack(self) -> i64 {
        pack_xyz(self.0, 26)
    }
    pub fn unpack(key: i64) -> Self {
        Self(unpack_xyz(key, 26))
    }
    pub fn flat_index(self) -> i64 {
        self.pack() & !15
    }
    pub fn section(self) -> SectionPos {
        SectionPos(self.0.map(|v| v >> 4))
    }
    pub fn chunk(self) -> ChunkPos {
        self.section().chunk()
    }
    pub fn local(self) -> LocalPos {
        LocalPos::of(self.0.map(i64::from))
    }
    pub fn offset(self, delta: [i32; 3]) -> Self {
        Self(std::array::from_fn(|i| self.0[i].wrapping_add(delta[i])))
    }
    /// Sections touching the 3x3x3 neighborhood, in aroundAndAtBlockPos order.
    pub fn nearby_sections(self) -> impl Iterator<Item = SectionPos> {
        let [x, y, z] = self.offset([-1; 3]).section().0;
        let [u, v, w] = self.offset([1; 3]).section().0;
        (x..=u).flat_map(move |a| {
            (y..=v).flat_map(move |b| (z..=w).map(move |c| SectionPos([a, b, c])))
        })
    }
}

impl SectionPos {
    pub fn pack(self) -> i64 {
        pack_xyz(self.0, 22)
    }
    pub fn unpack(key: i64) -> Self {
        Self(unpack_xyz(key, 22))
    }
    pub fn chunk(self) -> ChunkPos {
        ChunkPos(self.0[0], self.0[2])
    }
    pub fn origin(self) -> BlockPos {
        BlockPos(self.0.map(|v| v << 4))
    }
    pub fn center(self) -> BlockPos {
        self.origin().offset([8; 3])
    }
    pub fn block(self, local: LocalPos) -> BlockPos {
        self.origin().offset(local.xyz())
    }
    pub fn blocks(self) -> impl Iterator<Item = BlockPos> {
        let start = self.origin();
        cursor(start, start.offset([15; 3])).map(|(p, _)| p)
    }
}

impl ChunkPos {
    pub fn pack(self) -> i64 {
        (i64::from(self.1) << 32) | i64::from(self.0 as u32)
    }
    pub fn unpack(key: i64) -> Self {
        Self(key as i32, (key >> 32) as i32)
    }
    pub fn section(self, y: i32) -> SectionPos {
        SectionPos([self.0, y, self.1])
    }
    pub fn region(self) -> [i32; 2] {
        [self.0 >> 5, self.1 >> 5]
    }
    pub fn region_local(self) -> [i32; 2] {
        [self.0 & 31, self.1 & 31]
    }
    pub fn region_bounds([x, z]: [i32; 2]) -> (Self, Self) {
        (Self(x << 5, z << 5), Self((x << 5) + 31, (z << 5) + 31))
    }
    pub fn block_at(self, x: i32, y: i32, z: i32) -> BlockPos {
        BlockPos([
            (self.0 << 4).wrapping_add(x),
            y,
            (self.1 << 4).wrapping_add(z),
        ])
    }
    pub fn middle(self, y: i32) -> BlockPos {
        self.block_at(8, y, 8)
    }
    pub fn java_hash(self) -> i32 {
        let transform = |v: i32| v.wrapping_mul(1664525).wrapping_add(1013904223);
        transform(self.0) ^ transform(self.1 ^ -559038737)
    }
    pub fn range_closed(self, end: Self) -> impl Iterator<Item = Self> {
        fn axis(a: i32, b: i32) -> impl Iterator<Item = i32> {
            (0..=a.abs_diff(b)).map(move |i| {
                if a < b {
                    a.wrapping_add(i as i32)
                } else {
                    a.wrapping_sub(i as i32)
                }
            })
        }
        axis(self.1, end.1).flat_map(move |z| axis(self.0, end.0).map(move |x| Self(x, z)))
    }
}

/// QuartPos maps biome cells to four-block intervals.
pub mod quart {
    pub const fn from_block(v: i32) -> i32 {
        v >> 2
    }
    pub const fn local(v: i32) -> i32 {
        v & 3
    }
    pub const fn to_block(v: i32) -> i32 {
        v << 2
    }
    pub const fn from_section(v: i32) -> i32 {
        v << 2
    }
    pub const fn to_section(v: i32) -> i32 {
        v >> 2
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boundary {
    Inside,
    Face,
    Edge,
    Corner,
}

/// Cursor3D over inclusive bounds. Reversed bounds give an empty iterator.
pub fn cursor(
    BlockPos(min): BlockPos,
    BlockPos(max): BlockPos,
) -> impl Iterator<Item = (BlockPos, Boundary)> {
    (min[2]..=max[2]).flat_map(move |z| {
        (min[1]..=max[1]).flat_map(move |y| {
            (min[0]..=max[0]).map(move |x| {
                let p = [x, y, z];
                let count = (0..3).filter(|&i| p[i] == min[i] || p[i] == max[i]).count();
                (
                    BlockPos(p),
                    [
                        Boundary::Inside,
                        Boundary::Face,
                        Boundary::Edge,
                        Boundary::Corner,
                    ][count],
                )
            })
        })
    })
}

/// LevelHeightAccessor with an inclusive upper limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelHeight {
    min: i32,
    max: i32,
}
impl LevelHeight {
    pub fn new(min: i32, height: i32) -> Option<Self> {
        if height <= 0 {
            return None;
        }
        Some(Self {
            min,
            max: min.checked_add(height - 1)?,
        })
    }
    pub fn min_y(self) -> i32 {
        self.min
    }
    pub fn max_y(self) -> i32 {
        self.max
    }
    pub fn contains(self, y: i32) -> bool {
        (self.min..=self.max).contains(&y)
    }
    pub fn min_section(self) -> i32 {
        self.min >> 4
    }
    pub fn max_section(self) -> i32 {
        self.max >> 4
    }
    pub fn count(self) -> i32 {
        self.max_section() - self.min_section() + 1
    }
    pub fn section_index(self, y: i32) -> i32 {
        (y >> 4) - self.min_section()
    }
    pub fn section_y(self, index: i32) -> i32 {
        self.min_section().wrapping_add(index)
    }
}
