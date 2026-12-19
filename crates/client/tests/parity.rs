//! Reproduce the output of tools/Reference26.java without requiring Java at test time.
use rustyfyx_client::Timer;
use rustyfyx_world::{
    LocalPos,
    java::{BlockPos, LevelHeight, SectionPos, cursor, quart},
    ray,
    storage::{BitStorage, DataLayer},
    wire::*,
};

fn expected(name: &str) -> &'static str {
    include_str!("reference.txt")
        .lines()
        .filter_map(|s| s.split_once(' '))
        .find(|x| x.0 == name)
        .unwrap()
        .1
}
struct Digest(i64);
impl Digest {
    fn add(&mut self, v: impl Into<i64>) {
        self.0 = self.0.wrapping_mul(31).wrapping_add(v.into());
    }
    fn check(&self, name: &str) {
        assert_eq!(format!("{:016x}", self.0), expected(name));
    }
}

#[test]
fn java_positions() {
    let mut h = Digest(1);
    let height = LevelHeight::new(-64, 384).unwrap();
    for i in -4096..=4096 {
        let p = BlockPos([i * 7919, i, 31 - i * 8191]);
        let s = p.section();
        let c = p.chunk();
        h.add(p.pack());
        h.add(BlockPos::unpack(p.pack()).0[1]);
        h.add(p.local().pack());
        h.add(s.pack());
        h.add(SectionPos::unpack(s.pack()).0[1]);
        h.add(c.pack());
        h.add(c.java_hash());
        h.add(c.region()[0]);
        h.add(c.region_local()[1]);
        h.add(quart::from_block(i));
        h.add(quart::local(i));
        h.add(height.section_index(i));
        for n in p.nearby_sections() {
            h.add(n.pack());
        }
    }
    h.check("positions");
}
#[test]
fn java_cursor() {
    let mut h = Digest(1);
    for (p, kind) in cursor(BlockPos([-4, -2, 7]), BlockPos([3, 9, 13])) {
        for coord in p.0 {
            h.add(coord);
        }
        h.add(kind as i32);
    }
    h.check("cursor");
}
#[test]
fn java_rays() {
    let mut h = Digest(1);
    for i in -64..=64 {
        let a = [i as f64 / 4., (i % 3) as f64, i as f64 / 2.];
        let b = [-i as f64 / 4., 0., (i % 7) as f64];
        ray::traverse(a, b, |p| {
            h.add(p.pack());
            None::<()>
        });
        h.add(i);
    }
    h.check("rays");
}
#[test]
fn java_light() {
    let mut h = Digest(1);
    let mut light = DataLayer::uniform(13);
    for i in (0..4096).step_by(3) {
        light.set(LocalPos::from_index(i).unwrap(), ((i * 7) & 15) as u8);
    }
    for &b in light.bytes() {
        h.add(b);
    }
    h.check("light");
}
#[test]
fn java_bit_storage() {
    let mut h = Digest(1);
    for bits in 1..=32 {
        let mut storage = BitStorage::new(bits, 4096);
        let mask = ((1u64 << bits) - 1) as u32;
        for i in 0..4096 {
            storage.replace(i, (i as u32 * 193939 + 17) & mask);
        }
        for &word in storage.words() {
            h.add(word as i64);
        }
        for i in 0..4096 {
            h.add(storage.get(i));
        }
    }
    h.check("storage");
}
#[test]
fn java_timer() {
    let mut h = Digest(1);
    let mut timer = Timer::new(20., 0);
    for t in [9, 32, 55, 80, 113, 520, 573, 581] {
        timer.set_paused((55..113).contains(&t));
        timer.set_frozen(t == 80 || t == 573);
        timer.advance_real(t);
        h.add(timer.advance_game(t, |v| v));
        for f in [
            timer.real_delta(),
            timer.game_delta(),
            timer.partial_tick(false),
            timer.partial_tick(true),
        ] {
            h.add(f.to_bits() as i32);
        }
    }
    h.check("timer");
}
#[test]
fn java_variable_integers() {
    let values = [0, 127, 128, 255, 16384, -1, -2147483648, i64::MAX, i64::MIN];
    let mut buf = vec![];
    for v in values {
        write_var_int(&mut buf, v as i32);
        write_var_long(&mut buf, v);
    }
    let mut hex = String::new();
    use std::fmt::Write;
    for b in &buf {
        write!(hex, "{b:02x}").unwrap();
    }
    assert_eq!(hex, expected("varints"));
    let mut bytes = buf.as_slice();
    for v in values {
        assert_eq!(read_var_int(&mut bytes), Ok(v as i32));
        assert_eq!(read_var_long(&mut bytes), Ok(v));
    }
    assert!(bytes.is_empty());
}

#[test]
fn java_simplex_and_random() {
    use rustyfyx_world::noise::{LegacyRandom, Simplex2};
    let mut h = Digest(1);
    for seed in [0, -245, 263, i64::MIN, i64::MAX] {
        let mut rng = LegacyRandom::new(seed);
        for i in 1..=256 {
            h.add(rng.bounded(i));
            h.add(rng.bounded(1073741825));
            h.add(rng.next_i64());
            h.add(rng.next_double().to_bits() as i64);
        }
        let noise = Simplex2::new(&mut rng);
        for x in -32..=32 {
            for z in -32..=32 {
                h.add(noise.get(x as f64 / 17., z as f64 / 31.).to_bits() as i32);
            }
        }
    }
    h.check("noise");
}
