//! Native positions. No position is flattened to a Java long inside the world.
use crate::java::{BlockPos, SectionPos};

pub type Position = [i64; 3];
pub const EDGE: i64 = 16;
pub const VOLUME: usize = 4096;

/// A cubic chunk. All three components index 16-block intervals.
/// Keep the entire cube addressable by signed 64-bit block positions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkKey([i64; 3]);

impl ChunkKey {
    pub const MIN: i64 = i64::MIN >> 4;
    pub const MAX: i64 = i64::MAX >> 4;

    pub fn new(xyz: Position) -> Option<Self> {
        xyz.iter()
            .all(|v| (Self::MIN..=Self::MAX).contains(v))
            .then_some(Self(xyz))
    }
    pub fn of(block: Position) -> Self {
        Self(block.map(|x| x >> 4))
    }
    pub fn xyz(self) -> Position {
        self.0
    }
    pub fn origin(self) -> Position {
        self.0.map(|x| x << 4)
    }
    pub fn block(self, p: LocalPos) -> Position {
        let local = p.xyz();
        std::array::from_fn(|i| (self.0[i] << 4) + i64::from(local[i]))
    }
    pub fn region(self) -> Position {
        self.0.map(|v| v >> 5)
    }
    pub fn region_local(self) -> [u8; 3] {
        self.0.map(|v| (v & 31) as u8)
    }
    /// Three signed 64-bit integers in XYZ order, big-endian.
    pub fn bytes(self) -> [u8; 24] {
        let mut bytes = [0; 24];
        for (out, v) in bytes.chunks_exact_mut(8).zip(self.0) {
            out.copy_from_slice(&v.to_be_bytes());
        }
        bytes
    }
    pub fn from_bytes(bytes: [u8; 24]) -> Option<Self> {
        Self::new(std::array::from_fn(|i| {
            i64::from_be_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap())
        }))
    }
    pub fn java_section(self) -> Option<SectionPos> {
        let [x, y, z] = self.0;
        let s = SectionPos([x.try_into().ok()?, y.try_into().ok()?, z.try_into().ok()?]);
        (SectionPos::unpack(s.pack()) == s).then_some(s)
    }
}

/// Convert only positions that survive the 26/12/26 wire representation.
pub fn java_block([x, y, z]: Position) -> Option<BlockPos> {
    let p = BlockPos([x.try_into().ok()?, y.try_into().ok()?, z.try_into().ok()?]);
    (BlockPos::unpack(p.pack()) == p).then_some(p)
}

/// The private representation is the 12-bit XZY field used by section updates.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct LocalPos(u16);

impl LocalPos {
    pub fn of([x, y, z]: Position) -> Self {
        Self((((x & 15) << 8) | ((z & 15) << 4) | (y & 15)) as u16)
    }
    pub fn from_packed(bits: u16) -> Option<Self> {
        (bits < 4096).then_some(Self(bits))
    }
    pub fn pack(self) -> u16 {
        self.0
    }
    pub fn xyz(self) -> [i32; 3] {
        let p = i32::from(self.0);
        [p >> 8, p & 15, (p >> 4) & 15]
    }
    /// DataLayer and palette storage are YZX (X advances first).
    pub fn index(self) -> usize {
        let [x, y, z] = self.xyz();
        (y << 8 | z << 4 | x) as usize
    }
    pub fn from_index(index: usize) -> Option<Self> {
        if index >= VOLUME {
            return None;
        }
        let i = index as u16;
        Some(Self((i & 15) << 8 | (i & 240) | i >> 8))
    }
}
