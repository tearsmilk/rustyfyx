//! A small demonstration landscape using the Java 26.3 noise primitives.
//! Block IDs here belong to the demo, not to the network registry.
use rustyfyx_client::ChunkStore;
use rustyfyx_world::{
    Chunk, ChunkKey, LocalPos,
    noise::{LegacyRandom, Simplex2},
};
use std::io;

pub const GRASS: u32 = 1;
pub const STONE: u32 = 2;
pub const WOOD: u32 = 3;
pub const BLOOM: u32 = 4;
pub const LEAF: u32 = 5;
pub const SAND: u32 = 6;
pub const WATER: u32 = 7;
pub const EARTH: u32 = 8;
pub const SNOW: u32 = 9;
pub const SEA: i64 = 4;
// Do not renumber saved RFX1 states.
pub const SLAB: u32 = 10;
pub const SLAB_TOP: u32 = 11;
pub const SLAB_DOUBLE: u32 = 12;
pub const PLANKS: u32 = 13;
pub const TABLE: u32 = 14;
pub const LOG_X: u32 = 15;
pub const LOG_Z: u32 = 16;
pub const GLOWSTONE: u32 = 17;
pub const COBBLE: u32 = 18;
pub const BRICKS: u32 = 19;
pub const STONE_BRICKS: u32 = 20;
pub const BOOKSHELF: u32 = 21;
pub const IRON_BLOCK: u32 = 22;
pub const GOLD_BLOCK: u32 = 23;
pub const CATALOG: [u32; 18] = [
    GRASS,
    EARTH,
    STONE,
    COBBLE,
    STONE_BRICKS,
    BRICKS,
    SAND,
    SNOW,
    GLOWSTONE,
    WOOD,
    PLANKS,
    SLAB,
    LEAF,
    BLOOM,
    TABLE,
    BOOKSHELF,
    IRON_BLOCK,
    GOLD_BLOCK,
];
pub const PALETTE: [u32; 9] = [GRASS, STONE, WOOD, BLOOM, LEAF, SAND, SLAB, PLANKS, TABLE];

/// Collision and interaction shapes belong to the state, not the resource pack.
pub fn vertical_bounds(state: u32) -> (f32, f32) {
    match state {
        SLAB => (0., 0.5),
        SLAB_TOP => (0.5, 1.),
        _ => (0., 1.),
    }
}

pub fn hash(x: i64, z: i64) -> u32 {
    let mut v =
        (x as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ (z as u64).wrapping_mul(0x94d049bb133111eb);
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d049bb133111eb);
    (v ^ (v >> 31)) as u32
}

pub struct Landscape {
    noise: Simplex2,
    salt: i64,
    flat: bool,
    #[cfg(not(target_arch = "wasm32"))]
    disk: Option<rustyfyx_client::DirectoryStore>,
}
impl Landscape {
    pub fn new(path: &str) -> Self {
        Self::seeded(path, 263, false)
    }
    pub fn seeded(path: impl Into<std::path::PathBuf>, seed: i64, flat: bool) -> Self {
        #[cfg(target_arch = "wasm32")]
        let _ = path;
        Self {
            noise: Simplex2::new(&mut LegacyRandom::new(seed)),
            salt: seed ^ 263,
            flat,
            #[cfg(not(target_arch = "wasm32"))]
            disk: Some(rustyfyx_client::DirectoryStore::new(path)),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn preview() -> Self {
        let mut store = Self::new("");
        store.disk = None;
        store
    }

    pub fn height(&self, x: i64, z: i64) -> i64 {
        if self.flat {
            return 8;
        }
        // Keep sub-block variation for very distant addresses.
        let x = x.rem_euclid(1 << 24);
        let z = z.rem_euclid(1 << 24);
        let x = if x >= 1 << 23 { x - (1 << 24) } else { x } as f64;
        let z = if z >= 1 << 23 { z - (1 << 24) } else { z } as f64;
        let channel = (x + 2.5 + 4.0 * (z / 13.).sin() + 2.3 * (z / 6.).sin()).abs();
        let lift = ((channel - 5.) / 12.).clamp(0., 1.) as f32;
        let hills =
            self.noise.get(x / 42., z / 42.) * 4.5 + self.noise.get(x / 12., z / 12.) * 1.35;
        let ridge = (self.noise.get(x / 50. + 23., z / 44.) + 0.38).max(0.);
        let mountains = ((channel - 14.) / 17.).clamp(0., 1.) as f32;
        let bank = ((channel - 4.25) * 0.86).clamp(-3., 6.) as f32;
        (5. + bank + lift * hills + mountains * ridge * ridge * 16.).floor() as i64
    }

    pub fn generate(&self, key: ChunkKey) -> Option<Chunk> {
        let [ox, oy, oz] = key.origin();
        if oy > 64 {
            return None;
        }
        let mut chunk = Chunk::new(key);
        if oy <= -16 {
            chunk.fill(STONE);
            return Some(chunk);
        }
        let edge = |a: i64| a + 15;
        for x in ox..=edge(ox) {
            for z in oz..=edge(oz) {
                let h = self.height(x, z);
                let top = if h <= SEA + 1 {
                    SAND
                } else if h > 26 {
                    SNOW
                } else if h > 19 {
                    STONE
                } else {
                    GRASS
                };
                for y in oy..=edge(oy).min(h.max(SEA)) {
                    let state = if y > h {
                        WATER
                    } else if y == h {
                        top
                    } else if y < h - 3 || h > 19 {
                        STONE
                    } else if h <= SEA + 1 {
                        SAND
                    } else {
                        EARTH
                    };
                    chunk.set(LocalPos::of([x, y, z]), state);
                }
            }
        }
        if self.flat {
            return (chunk.occupied() > 0).then_some(chunk);
        }
        // Tree roots are determined by global cells, including roots across a seam.
        let cells = |a: i64| a.saturating_sub(4).div_euclid(8)..=a.saturating_add(19).div_euclid(8);
        for gx in cells(ox) {
            for gz in cells(oz) {
                let r = hash(gx ^ self.salt, gz ^ self.salt.rotate_left(29));
                let x = gx * 8 + 2 + i64::from(r % 4);
                let z = gz * 8 + 2 + i64::from((r >> 3) % 4);
                if r % 7 < 2 || ((2..=13).contains(&x) && (-3..=21).contains(&z)) {
                    continue;
                }
                let h = self.height(x, z);
                if (7..=19).contains(&h) {
                    plant(
                        &mut chunk,
                        [x, h, z],
                        r % 5 == 1,
                        5 + i64::from((r >> 6) % 4),
                    );
                }
            }
        }
        for (x, z) in [(12, 5), (-12, 0), (7, -11)] {
            plant(&mut chunk, [x, self.height(x, z), z], true, 6);
        }
        (chunk.occupied() > 0).then_some(chunk)
    }
}

fn plant(c: &mut Chunk, [x, y, z]: [i64; 3], pink: bool, height: i64) {
    let [ox, oy, oz] = c.key().origin();
    let radius = if pink { 4 } else { 2 };
    if ox.abs_diff(x) > 19 || oz.abs_diff(z) > 19 || oy > y + height + 2 || oy + 15 <= y {
        return;
    }
    let mut put = |dx: i64, dy: i64, dz: i64, state| {
        let (Some(a), Some(b)) = (x.checked_add(dx), z.checked_add(dz)) else {
            return;
        };
        let p = [a, y + dy, b];
        if ChunkKey::of(p) == c.key() {
            let q = LocalPos::of(p);
            if c.get(q) == 0 || state == WOOD {
                c.set(q, state);
            }
        }
    };
    for d in 1..=height {
        put(0, d, 0, WOOD);
    }
    if pink {
        for i in [-1, 1] {
            put(i, height - 2, 0, WOOD);
            put(2 * i, height - 1, 0, WOOD);
        }
    }
    for dx in -radius..=radius {
        for dz in -radius..=radius {
            let r = hash(dx + x.rem_euclid(10000), dz + z.rem_euclid(10000));
            if pink {
                let dist = dx * dx + dz * dz;
                if dist > 13 + i64::from(r % 6) {
                    continue;
                }
                let top = if dist < 6 {
                    2
                } else if dist < 12 {
                    1
                } else {
                    0
                };
                for dy in (-1 - i64::from(r % 3 == 0))..=top {
                    put(dx, height + dy, dz, BLOOM);
                }
            } else {
                for dy in -3..=1 {
                    let w = match dy {
                        -3 | -1 => 2,
                        1 => 0,
                        _ => 1,
                    };
                    if dx.abs().max(dz.abs()) <= w
                        && (dx.abs() + dz.abs() <= w + 1)
                        && (dx != 0 || dz != 0 || dy > 0)
                    {
                        put(dx, height + dy, dz, LEAF);
                    }
                }
            }
        }
    }
}

impl ChunkStore for Landscape {
    fn read(&mut self, key: ChunkKey) -> io::Result<Option<Chunk>> {
        #[cfg(not(target_arch = "wasm32"))]
        let saved = match &mut self.disk {
            Some(disk) => disk.read(key)?,
            None => None,
        };
        #[cfg(target_arch = "wasm32")]
        let saved = web::read(key)?;
        Ok(saved.or_else(|| self.generate(key)))
    }
    fn write(&mut self, key: ChunkKey, c: Option<&Chunk>) -> io::Result<()> {
        // An explicitly cleared cube must mask its procedural terrain on reload.
        let empty;
        let saved = if let Some(c) = c {
            c
        } else {
            empty = Chunk::new(key);
            &empty
        };
        #[cfg(not(target_arch = "wasm32"))]
        return self
            .disk
            .as_mut()
            .ok_or_else(|| io::Error::other("Read-only preview"))?
            .write(key, Some(saved));
        #[cfg(target_arch = "wasm32")]
        web::write(saved)
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;
    use quad_storage::STORAGE;
    fn name(key: ChunkKey) -> String {
        format!("rustyfyx.v1.{:?}", key.xyz())
    }
    pub fn read(key: ChunkKey) -> io::Result<Option<Chunk>> {
        let Some(s) = STORAGE.lock().unwrap().get(&name(key)) else {
            return Ok(None);
        };
        let bad = || io::Error::from(io::ErrorKind::InvalidData);
        if !s.is_ascii() || s.len() % 2 != 0 || s.len() > 33000 {
            return Err(bad());
        }
        let data = (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| bad()))
            .collect::<io::Result<Vec<_>>>()?;
        Chunk::decode(&data).map(Some).ok_or_else(bad)
    }
    pub fn write(c: &Chunk) -> io::Result<()> {
        use std::fmt::Write;
        let mut encoded = String::new();
        for b in c.encode() {
            write!(encoded, "{b:02x}").unwrap();
        }
        let k = name(c.key());
        let mut db = STORAGE.lock().unwrap();
        db.set(&k, &encoded);
        if db.get(&k).as_ref() != Some(&encoded) {
            return Err(io::Error::other("Browser storage full"));
        }
        Ok(())
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use rustyfyx_client::ClientWorld;
    use rustyfyx_world::View;
    #[test]
    fn cleared_terrain_and_edits_survive_reopening() {
        use std::{
            fs,
            time::{SystemTime, UNIX_EPOCH},
        };
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("rustyfyx-test-{}-{id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let p = path.to_str().unwrap();
        let key = ChunkKey::of([0, -1, 0]);
        let view = View::new(key, [0, 1, 0]);
        {
            let mut store = Landscape::new(p);
            let mut client = ClientWorld::default();
            client.move_to(view, &mut store).unwrap();
            for cell in key.origin()[1]..=-1 {
                for x in 0..16 {
                    for z in 0..16 {
                        assert_eq!(client.edit([x, cell, z], 0), Some(STONE));
                    }
                }
            }
            client.edit([4, 3, 7], BLOOM);
            client.flush(&mut store).unwrap();
        }
        let mut store = Landscape::new(p);
        let mut client = ClientWorld::default();
        client.move_to(view, &mut store).unwrap();
        assert_eq!(client.world().state([4, 3, 7]), BLOOM);
        assert!(client.world().chunk(key).is_none());
        assert_eq!(client.world().state([0, -17, 0]), STONE);
        fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn generation_is_independent_of_chunk_order() {
        let t = Landscape::new("unused");
        let a = ChunkKey::of([8, 13, 15]);
        let b = ChunkKey::of([8, 13, 16]);
        let saved = t.generate(a).unwrap().encode();
        let _ = t.generate(b);
        assert_eq!(saved, t.generate(a).unwrap().encode());
        for v in [i64::MAX, i64::MIN] {
            let _ = t.generate(ChunkKey::of([v, 0, v]));
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod seeded_tests {
    use super::*;
    #[test]
    fn seed_controls_valley_but_flat_has_no_trees_or_hills() {
        let sample = |t: Landscape| {
            (-4..=4)
                .map(|x| t.generate(ChunkKey::of([x * 16, 0, 0])).map(|c| c.encode()))
                .collect::<Vec<_>>()
        };
        let old = sample(Landscape::new("unused"));
        assert_eq!(
            old,
            sample(Landscape::seeded(
                "other",
                crate::worlds::LEGACY_SEED,
                false
            ))
        );
        let a = sample(Landscape::seeded("first", -42, false));
        assert_ne!(old, a);
        assert_eq!(a, sample(Landscape::seeded("second", -42, false)));
        let flat = Landscape::seeded("unused", 0, true);
        for x in [-32, 0, 16] {
            let chunk = flat.generate(ChunkKey::of([x, 0, 0])).unwrap();
            assert_eq!(chunk.occupied(), 16 * 16 * 9);
            assert_eq!(chunk.get(LocalPos::of([x, 8, 0])), GRASS);
            assert!(flat.generate(ChunkKey::of([x, 16, 0])).is_none());
        }
    }
}
