use crate::{ChunkKey, LocalPos, Position, VOLUME, storage::BitStorage};

/// Raw state IDs, with 0 reserved for air. Each section grows independently.
pub struct Chunk {
    key: ChunkKey,
    blocks: BitStorage,
    occupied: usize,
}

impl Chunk {
    pub fn new(key: ChunkKey) -> Self {
        Self {
            key,
            blocks: BitStorage::new(1, VOLUME),
            occupied: 0,
        }
    }
    pub fn key(&self) -> ChunkKey {
        self.key
    }
    pub fn fill(&mut self, state: u32) {
        let bits = (32 - state.leading_zeros()).max(1).next_power_of_two();
        self.blocks = BitStorage::new(bits, VOLUME);
        self.blocks.fill(state);
        self.occupied = if state == 0 { 0 } else { VOLUME };
    }
    pub fn occupied(&self) -> usize {
        self.occupied
    }
    pub fn get(&self, local: LocalPos) -> u32 {
        self.blocks.get(local.index())
    }
    pub fn set(&mut self, local: LocalPos, state: u32) -> u32 {
        if 32 - state.leading_zeros() > self.blocks.bits() {
            let width = (32 - state.leading_zeros()).next_power_of_two();
            let mut larger = BitStorage::new(width, VOLUME);
            for (i, v) in self.blocks.values().enumerate() {
                larger.replace(i, v);
            }
            self.blocks = larger;
        }
        let old = self.blocks.replace(local.index(), state);
        self.occupied = self.occupied + usize::from(state != 0) - usize::from(old != 0);
        old
    }
    /// Includes air, in the same order as the local storage indices.
    pub fn states(&self) -> impl Iterator<Item = u32> + '_ {
        self.blocks.values()
    }
    pub fn voxels(&self) -> impl Iterator<Item = Position> + '_ {
        let n = 64 / self.blocks.bits() as usize;
        self.blocks
            .words()
            .iter()
            .enumerate()
            .filter(|(_, word)| **word != 0)
            .flat_map(move |(j, _)| j * n..((j + 1) * n).min(VOLUME))
            .filter(|&i| self.blocks.get(i) != 0)
            .map(|i| self.key.block(LocalPos::from_index(i).unwrap()))
    }

    /// RFX1: magic, key XYZ, bits per state, big-endian words in YZX order.
    /// This native snapshot is independent of Java region files.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(29 + 8 * self.blocks.words().len());
        out.extend_from_slice(b"RFX1");
        out.extend_from_slice(&self.key.bytes());
        out.push(self.blocks.bits() as u8);
        for word in self.blocks.words() {
            out.extend_from_slice(&word.to_be_bytes());
        }
        out
    }
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.get(..4)? != b"RFX1" {
            return None;
        }
        let key = ChunkKey::from_bytes(bytes.get(4..28)?.try_into().ok()?)?;
        let bits = u32::from(*bytes.get(28)?);
        if !(1..=32).contains(&bits) || bytes.len() != 29 + 8 * VOLUME.div_ceil(64 / bits as usize)
        {
            return None;
        }
        let words = bytes[29..]
            .chunks_exact(8)
            .map(|w| u64::from_be_bytes(w.try_into().unwrap()))
            .collect();
        let blocks = BitStorage::from_words(bits, VOLUME, words)?;
        let occupied = blocks.values().filter(|v| *v != 0).count();
        Some(Self {
            key,
            blocks,
            occupied,
        })
    }
}
