//! Two four-bit light channels for the streamed XYZ window. Empty chunks can carry
//! light even though they have no block storage. Never flatten absolute i64 keys.
use crate::terrain::{BLOOM, GLOWSTONE, LEAF, SLAB, SLAB_TOP, WATER};
use rustyfyx_world::{ChunkKey, Position, View, World};
use std::collections::VecDeque;

pub const LOAD_RADIUS: u32 = 4;
const SKY: u8 = 0xf0;
const LAMP: u8 = 0x0f;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cell {
    Border,
    Air,
    Direct,
    Filter,
    Wall,
    Lamp,
    Lower,
    Upper,
}

impl Cell {
    fn from_state(id: u32) -> Self {
        match id {
            0 => Self::Air,
            LEAF | BLOOM | WATER => Self::Filter,
            GLOWSTONE => Self::Lamp,
            SLAB => Self::Lower,
            SLAB_TOP => Self::Upper,
            _ => Self::Wall,
        }
    }

    fn accepts(self, other: Self, direction: usize) -> bool {
        // Directions 4 and 5 point down and up from the receiving cell.
        match direction {
            4 => self != Self::Lower && other != Self::Upper,
            5 => self != Self::Upper && other != Self::Lower,
            _ => !matches!(
                (self, other),
                (Self::Upper, Self::Lower) | (Self::Lower, Self::Upper)
            ),
        }
    }
}

#[derive(Default)]
struct Queue {
    work: VecDeque<usize>,
    pending: Vec<bool>,
}
impl Queue {
    fn push(&mut self, i: usize) {
        if !self.pending[i] {
            self.work.push_back(i);
            self.pending[i] = true;
        }
    }
}

pub struct Lighting {
    pub center: ChunkKey,
    origin: Position,
    size: [usize; 3],
    row: usize,
    plane: usize,
    cells: Vec<Cell>,
    levels: Vec<u8>,
    queue: Queue,
}

impl Lighting {
    pub fn new(world: &World, center: ChunkKey) -> Self {
        Self::build(world, center, LOAD_RADIUS)
    }

    fn build(world: &World, center: ChunkKey, radius: u32) -> Self {
        let view = View::new(center, [radius; 3]);
        let origin = view.keys().next().unwrap().origin();
        let last = view.keys().last().unwrap().origin();
        let size = std::array::from_fn(|i| (last[i] - origin[i]) as usize + 16);
        // Padding keeps every neighbor access local, even on the last i64 chunk.
        let row = size[0] + 2;
        let plane = row * (size[2] + 2);
        let len = plane * (size[1] + 2);
        let mut grid = Self {
            center,
            origin,
            size,
            row,
            plane,
            cells: vec![Cell::Border; len],
            levels: vec![0; len],
            queue: Queue {
                work: VecDeque::new(),
                pending: vec![false; len],
            },
        };
        for key in view.keys() {
            let first = grid.index(key.origin()).unwrap();
            let mut states = world.chunk(key).map(|c| c.states());
            for y in 0..16 {
                for z in 0..16 {
                    let i = first + y * plane + z * row;
                    let line = &mut grid.cells[i..i + 16];
                    if let Some(seq) = states.as_mut() {
                        for (out, id) in line.iter_mut().zip(seq.take(16)) {
                            *out = Cell::from_state(id);
                        }
                    } else {
                        line.fill(Cell::Air)
                    }
                }
            }
        }
        // Equivalent to seeding direct sky sources down to the first blocker.
        // The top of this finite window is open. Sides and bottom are closed.
        for z in 1..=size[2] {
            for x in 1..=size[0] {
                let mut i = (size[1] + 1) * plane + z * row + x;
                grid.levels[i] = SKY;
                i -= plane;
                while grid.cells[i] == Cell::Air {
                    grid.cells[i] = Cell::Direct;
                    grid.levels[i] = SKY;
                    i -= plane;
                }
            }
        }
        for i in plane..len - plane {
            match grid.cells[i] {
                Cell::Lamp => grid.queue.push(i),
                Cell::Air | Cell::Filter | Cell::Upper | Cell::Lower
                    if grid.neighbors(i).iter().any(|&n| grid.levels[n] == SKY) =>
                {
                    grid.queue.push(i);
                }
                _ => {}
            }
        }
        grid.propagate(|_| {});
        grid
    }

    fn index(&self, p: Position) -> Option<usize> {
        let mut offset = [0; 3];
        for i in 0..3 {
            let d = p[i].wrapping_sub(self.origin[i]) as u64;
            if d >= self.size[i] as u64 {
                return None;
            }
            offset[i] = d as usize + 1;
        }
        Some(offset[0] + offset[2] * self.row + offset[1] * self.plane)
    }

    pub fn sample(&self, p: Position) -> [u8; 2] {
        let level = self.index(p).map_or(0, |i| self.levels[i]);
        [level >> 4, level & LAMP]
    }

    fn neighbors(&self, i: usize) -> [usize; 6] {
        [
            i - 1,
            i + 1,
            i - self.row,
            i + self.row,
            i - self.plane,
            i + self.plane,
        ]
    }
    fn enqueue_neighbors(&mut self, i: usize) {
        for n in self.neighbors(i) {
            if !matches!(self.cells[n], Cell::Border | Cell::Wall | Cell::Lamp) {
                self.queue.push(n);
            }
        }
    }

    fn value(&self, i: usize) -> u8 {
        let cell = self.cells[i];
        match cell {
            Cell::Wall => return 0,
            Cell::Lamp => return LAMP,
            Cell::Border => unreachable!(),
            _ => {}
        }
        let mut sky = 0;
        let mut block = 0;
        for (dir, n) in self.neighbors(i).into_iter().enumerate() {
            let value = self.levels[n];
            if value != 0 && cell.accepts(self.cells[n], dir) {
                sky = sky.max(value >> 4);
                block = block.max(value & LAMP);
            }
        }
        let daylight = if cell == Cell::Direct {
            SKY
        } else {
            sky.saturating_sub(1) << 4
        };
        daylight | block.saturating_sub(1)
    }

    // Re-evaluate both increases and decreases. Every non-source path loses at
    // least one level per edge, so stale light cannot sustain itself in a loop.
    fn propagate(&mut self, mut changed: impl FnMut(usize)) {
        while let Some(i) = self.queue.work.pop_front() {
            self.queue.pending[i] = false;
            let v = self.value(i);
            if self.levels[i] != v {
                self.levels[i] = v;
                changed(i);
                self.enqueue_neighbors(i);
            }
        }
    }

    /// Update one column of direct sources, then visit only affected neighbors.
    /// Return the inclusive bounds of affected cells for mesh invalidation.
    pub fn edit(&mut self, p: Position, id: u32) -> (Position, Position) {
        let Some(i) = self.index(p) else {
            return (p, p);
        };
        let next = Cell::from_state(id);
        if self.cells[i] == next {
            return (p, p);
        }
        self.cells[i] = next;
        self.queue.push(i);
        // A shape can block a path even when its own level stays unchanged.
        self.enqueue_neighbors(i);
        let mut open = true;
        for y in (1..=self.size[1]).rev() {
            let n = i % self.plane + y * self.plane;
            let old = self.cells[n];
            if matches!(old, Cell::Air | Cell::Direct) {
                let new = if open { Cell::Direct } else { Cell::Air };
                if new != old {
                    self.cells[n] = new;
                    self.queue.push(n);
                }
            } else {
                open = false
            }
        }
        let (row, plane, origin) = (self.row, self.plane, self.origin);
        let (mut lo, mut hi) = (p, p);
        self.propagate(|j| {
            let xyz = [j % row, j / plane, j % plane / row];
            for axis in 0..3 {
                let v = origin[axis] + (xyz[axis] - 1) as i64;
                lo[axis] = lo[axis].min(v);
                hi[axis] = hi[axis].max(v);
            }
        });
        (lo, hi)
    }

    /// Only invalidate a retained mesh when its one-cell lighting halo changed.
    pub fn matches_section(&self, old: &Self, key: ChunkKey) -> bool {
        let Some(a) = self.index(key.origin()) else {
            return false;
        };
        let Some(b) = old.index(key.origin()) else {
            return false;
        };
        for y in 0..18 {
            for z in 0..18 {
                let ia = a - self.plane - self.row - 1 + y * self.plane + z * self.row;
                let ib = b - old.plane - old.row - 1 + y * old.plane + z * old.row;
                if self.levels[ia..ia + 18] != old.levels[ib..ib + 18] {
                    return false;
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::STONE;

    #[test]
    fn lamp_crosses_xyz_seams_at_large_height_and_leaves_no_residual_light() {
        let y = 1_i64 << 56;
        let center = ChunkKey::of([0, y, 0]);
        let mut light = Lighting::build(&World::default(), center, 1);
        let source = [-1, y - 1, -1];
        let (lo, hi) = light.edit(source, GLOWSTONE);
        assert_eq!(light.sample(source), [0, 15]);
        assert_eq!(light.sample([0, y, 0]), [15, 12]);
        for axis in 0..3 {
            for d in -15_i64..=15 {
                let mut p = source;
                p[axis] += d;
                let v = 15 - d.unsigned_abs() as u8;
                assert_eq!(light.sample(p)[1], v);
                if v > 0 {
                    assert!((lo[axis]..=hi[axis]).contains(&p[axis]));
                }
            }
        }
        light.edit(source, 0);
        assert_eq!(light.sample(source), [15, 0]);
        assert_eq!(light.sample([0, y, 0]), [15, 0]);
        assert!(light.levels.iter().all(|v| v & LAMP == 0));
    }

    #[test]
    fn overlapping_sources_relight_after_removal_and_occlusion() {
        let mut light = Lighting::build(&World::default(), ChunkKey::default(), 0);
        light.edit([3, 5, 8], GLOWSTONE);
        light.edit([11, 5, 8], GLOWSTONE);
        assert_eq!(light.sample([4, 5, 8]), [15, 14]);
        light.edit([3, 5, 8], 0);
        assert_eq!(light.sample([4, 5, 8]), [15, 8]);
        light.edit([9, 5, 8], STONE);
        assert_eq!(light.sample([4, 5, 8]), [15, 6]);
        light.edit([9, 5, 8], 0);
        assert_eq!(light.sample([4, 5, 8]), [15, 8]);
    }

    #[test]
    fn skylight_shaft_reaches_bottom_then_spreads_sideways_and_closes() {
        let mut world = World::default();
        for x in 0..16 {
            for z in 0..16 {
                world.set_state([x, 12, z], STONE);
            }
        }
        let mut light = Lighting::build(&world, ChunkKey::default(), 0);
        assert_eq!(light.sample([8, 0, 8]), [0, 0]);
        light.edit([8, 12, 8], 0);
        assert_eq!(light.sample([8, 0, 8]), [15, 0]);
        assert_eq!(light.sample([9, 0, 8]), [14, 0]);
        assert_eq!(light.sample([9, 0, 10]), [12, 0]);
        light.edit([8, 12, 8], STONE);
        assert_eq!(light.sample([8, 0, 8]), [0, 0]);
        assert_eq!(light.sample([9, 0, 10]), [0, 0]);
    }

    #[test]
    fn filters_and_full_slab_faces_in_a_vertical_shaft() {
        let mut world = World::default();
        for y in 0..16 {
            for [x, z] in [[7, 8], [9, 8], [8, 7], [8, 9]] {
                world.set_state([x, y, z], STONE);
            }
        }
        let mut light = Lighting::build(&world, ChunkKey::default(), 0);
        for id in [WATER, LEAF, BLOOM] {
            light.edit([8, 14, 8], id);
            assert_eq!(light.sample([8, 14, 8]), [14, 0]);
            assert_eq!(light.sample([8, 13, 8]), [13, 0]);
        }
        light.edit([8, 14, 8], SLAB);
        assert_eq!(light.sample([8, 14, 8]), [14, 0]);
        assert_eq!(light.sample([8, 13, 8]), [0, 0]);
        light.edit([8, 14, 8], SLAB_TOP);
        assert_eq!(light.sample([8, 14, 8]), [0, 0]);
        assert_eq!(light.sample([8, 13, 8]), [0, 0]);
    }

    #[test]
    fn incremental_changes_match_fresh_world_loads() {
        let mut world = World::default();
        let key = ChunkKey::default();
        let mut light = Lighting::build(&world, key, 0);
        let states = [GLOWSTONE, STONE, SLAB, SLAB_TOP, 0, WATER, LEAF, 0];
        for step in 0..64 {
            let i = step % 23;
            let p = [i % 5 + 5, (i * 3) % 7 + 4, i / 5 + 5];
            let id = states[step as usize % states.len()];
            world.set_state(p, id);
            light.edit(p, id);
            let fresh = Lighting::build(&world, key, 0);
            let diff = light
                .levels
                .iter()
                .zip(&fresh.levels)
                .position(|(a, b)| a != b);
            assert_eq!(diff, None, "step {step}, edited {p:?} to {id}");
        }
    }

    #[test]
    fn retained_mesh_compares_its_halo_when_window_moves() {
        let mut world = World::default();
        let key = ChunkKey::default();
        let old = Lighting::build(&world, key, 1);
        let next = ChunkKey::of([0, 16, 0]);
        let moved = Lighting::build(&world, next, 2);
        assert!(moved.matches_section(&old, key));
        // The newly loaded roof casts a shadow just outside the east face.
        world.set_state([16, 35, 8], STONE);
        let shadow = Lighting::build(&world, next, 2);
        assert!(!shadow.matches_section(&old, key));
        assert_eq!(shadow.sample([15, 10, 8]), [15, 0]);
        assert_eq!(shadow.sample([16, 10, 8]), [14, 0]);
    }

    #[test]
    fn extreme_coordinates_do_not_wrap_around() {
        for edge in [i64::MIN, i64::MAX] {
            let key = ChunkKey::of([edge; 3]);
            let mut light = Lighting::build(&World::default(), key, 1);
            assert_eq!(light.sample([edge; 3]), [15, 0]);
            assert!(light.matches_section(&light, key));
            light.edit([edge; 3], GLOWSTONE);
            assert_eq!(light.sample([edge; 3]), [0, 15]);
            assert_eq!(light.sample([!edge, edge, edge]), [0, 0]);
        }
    }
}
