//! Dense section data. The word and nibble layouts match SimpleBitStorage and DataLayer.
use crate::{LocalPos, VOLUME};

#[derive(Debug, Clone)]
pub struct BitStorage {
    bits: u32,
    per_word: usize,
    mask: u64,
    size: usize,
    words: Vec<u64>,
}

impl BitStorage {
    pub fn new(bits: u32, size: usize) -> Self {
        assert!((1..=32).contains(&bits));
        let per_word = 64 / bits as usize;
        Self {
            bits,
            per_word,
            mask: (1u64 << bits) - 1,
            size,
            words: vec![0; size.div_ceil(per_word)],
        }
    }
    pub fn from_words(bits: u32, size: usize, words: Vec<u64>) -> Option<Self> {
        if !(1..=32).contains(&bits) || words.len() != size.div_ceil(64 / bits as usize) {
            return None;
        }
        Some(Self {
            size,
            words,
            ..Self::new(bits, 0)
        })
    }
    pub fn words(&self) -> &[u64] {
        &self.words
    }
    pub fn bits(&self) -> u32 {
        self.bits
    }
    pub fn len(&self) -> usize {
        self.size
    }
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }
    fn address(&self, index: usize) -> (usize, u32) {
        assert!(index < self.size);
        // Padding at the high end of each word is never shared with the next value.
        (
            index / self.per_word,
            (index % self.per_word) as u32 * self.bits,
        )
    }
    pub fn get(&self, index: usize) -> u32 {
        let (word, shift) = self.address(index);
        ((self.words[word] >> shift) & self.mask) as u32
    }
    pub fn replace(&mut self, index: usize, value: u32) -> u32 {
        assert!(u64::from(value) <= self.mask);
        let (word, shift) = self.address(index);
        let prev = self.words[word];
        self.words[word] = (prev & !(self.mask << shift)) | (u64::from(value) << shift);
        ((prev >> shift) & self.mask) as u32
    }
    pub fn fill(&mut self, value: u32) {
        assert!(u64::from(value) <= self.mask);
        let mut word = u64::from(value);
        let mut shift = self.bits;
        while shift < 64 {
            word |= word << shift;
            shift *= 2;
        }
        self.words.fill(word);
    }
    pub fn values(&self) -> impl Iterator<Item = u32> + '_ {
        self.words
            .iter()
            .flat_map(move |&word| {
                (0..self.per_word)
                    .map(move |i| ((word >> (i as u32 * self.bits)) & self.mask) as u32)
            })
            .take(self.size)
    }
}

pub const LIGHT_BYTES: usize = VOLUME / 2;

/// A uniform layer has no allocation until a write or a request for its raw bytes.
#[derive(Clone, Debug, Default)]
pub struct DataLayer {
    default: u8,
    data: Option<Box<[u8; LIGHT_BYTES]>>,
}
impl DataLayer {
    pub fn uniform(value: u8) -> Self {
        assert!(value <= 15);
        Self {
            default: value,
            data: None,
        }
    }
    pub fn from_bytes(bytes: [u8; LIGHT_BYTES]) -> Self {
        Self {
            default: 0,
            data: Some(Box::new(bytes)),
        }
    }
    pub fn fill(&mut self, value: u8) {
        *self = Self::uniform(value);
    }
    pub fn uniform_value(&self) -> Option<u8> {
        self.data.is_none().then_some(self.default)
    }
    pub fn bytes(&mut self) -> &[u8; LIGHT_BYTES] {
        self.materialize()
    }
    fn materialize(&mut self) -> &mut [u8; LIGHT_BYTES] {
        self.data
            .get_or_insert_with(|| Box::new([self.default * 17; LIGHT_BYTES]))
    }
    pub fn get(&self, p: LocalPos) -> u8 {
        let i = p.index();
        self.data
            .as_ref()
            .map_or(self.default, |data| data[i / 2] >> (4 * (i & 1)) & 15)
    }
    pub fn set(&mut self, p: LocalPos, value: u8) {
        let i = p.index();
        let byte = &mut self.materialize()[i / 2];
        let shift = 4 * (i & 1);
        *byte = (*byte & !(15 << shift)) | ((value & 15) << shift);
    }
}
