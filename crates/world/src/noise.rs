//! Single-owner LegacyRandomSource and the 2-D path of GradientNoise/SimplexNoise.
#[derive(Clone)]
pub struct LegacyRandom(u64);

impl LegacyRandom {
    const MULTIPLIER: u64 = 25_214_903_917;
    const MASK: u64 = (1 << 48) - 1;

    pub fn new(seed: i64) -> Self {
        Self((seed as u64 ^ Self::MULTIPLIER) & Self::MASK)
    }
    fn bits(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(Self::MULTIPLIER).wrapping_add(11) & Self::MASK;
        (self.0 >> (48 - n)) as u32
    }
    pub fn next_i32(&mut self) -> i32 {
        self.bits(32) as i32
    }
    pub fn next_i64(&mut self) -> i64 {
        let hi = i64::from(self.next_i32()) << 32;
        hi.wrapping_add(i64::from(self.next_i32()))
    }
    pub fn bounded(&mut self, bound: i32) -> i32 {
        assert!(bound > 0);
        if (bound as u32).is_power_of_two() {
            return ((i64::from(bound) * i64::from(self.bits(31))) >> 31) as i32;
        }
        loop {
            let sample = self.bits(31) as i32;
            let rest = sample % bound;
            if (sample - rest).wrapping_add(bound - 1) >= 0 {
                return rest;
            }
        }
    }
    pub fn next_double(&mut self) -> f64 {
        let n = (u64::from(self.bits(26)) << 27) + u64::from(self.bits(27));
        n as f64 / (1_u64 << 53) as f64
    }
}

pub struct Simplex2 {
    perm: [u8; 256],
    offset: [f64; 2],
}

impl Simplex2 {
    pub fn new(rng: &mut LegacyRandom) -> Self {
        let offset = [rng.next_double() * 256., rng.next_double() * 256.];
        // The shared Java constructor draws the Z offset even on the 2-D path.
        rng.next_double();
        let mut perm = std::array::from_fn(|i| i as u8);
        for i in 0..256 {
            perm.swap(i, i + rng.bounded(256 - i as i32) as usize);
        }
        Self { perm, offset }
    }
    pub fn get(&self, x: f64, y: f64) -> f32 {
        let x = x + self.offset[0];
        let y = y + self.offset[1];
        let root = 3_f64.sqrt();
        let g = (3. - root) / 6.;
        let skew = (x + y) * (0.5 * (root - 1.));
        let i = (x + skew).floor() as i32;
        let j = (y + skew).floor() as i32;
        let t = f64::from(i.wrapping_add(j)) * g;
        let a = x - (f64::from(i) - t);
        let b = y - (f64::from(j) - t);
        let (u, v) = if a > b { (1, 0) } else { (0, 1) };
        let corner = |di: usize, dj: usize, dx: f64, dy: f64| {
            let f = 0.5 - dx * dx - dy * dy;
            if f < 0. {
                return 0.;
            }
            let row = self.perm[((j as usize & 255) + dj) & 255] as usize;
            let index = self.perm[((i as usize & 255) + di + row) & 255] % 12;
            let dot = match index {
                0 => dx + dy,
                1 => -dx + dy,
                2 => dx - dy,
                3 => -dx - dy,
                4 | 6 => dx,
                5 | 7 => -dx,
                8 | 10 => dy,
                _ => -dy,
            };
            let s = f * f;
            s * s * dot
        };
        let n0 = corner(0, 0, a, b);
        let n1 = corner(u, v, a - u as f64 + g, b - v as f64 + g);
        let n2 = corner(1, 1, a - 1. + 2. * g, b - 1. + 2. * g);
        (70. * (n0 + n1 + n2)) as f32
    }
}
