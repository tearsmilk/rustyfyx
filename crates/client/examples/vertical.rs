//! Move straight up across a chunk boundary, then return to the saved cube.
use rustyfyx_client::{ChunkStore, ClientWorld};
use rustyfyx_world::{Chunk, ChunkKey, View};
use std::{collections::BTreeMap, io};

#[derive(Default)]
struct Memory(BTreeMap<ChunkKey, Vec<u8>>);

impl ChunkStore for Memory {
    fn read(&mut self, k: ChunkKey) -> io::Result<Option<Chunk>> {
        self.0
            .get(&k)
            .map(|bytes| Chunk::decode(bytes).ok_or(io::ErrorKind::InvalidData.into()))
            .transpose()
    }
    fn write(&mut self, k: ChunkKey, c: Option<&Chunk>) -> io::Result<()> {
        if let Some(c) = c {
            self.0.insert(k, c.encode());
        } else {
            self.0.remove(&k);
        }
        Ok(())
    }
}

fn main() -> io::Result<()> {
    let base = [-32, 1_i64 << 56, 16];
    let top = [base[0], base[1] + 16, base[2]];
    let low = View::new(ChunkKey::of(base), [1, 0, 1]);
    let high = View::new(ChunkKey::of(top), [1, 0, 1]);
    let mut store = Memory::default();
    let mut client = ClientWorld::default();
    let anchor = [base[0], base[1] + 18, base[2]];
    let look_down = |w: &ClientWorld| {
        w.world()
            .first_solid(anchor, [0.5, 0.5, 0.5], [0.5, -19.5, 0.5])
    };

    client.move_to(low, &mut store)?;
    client.edit(base, 17);
    client.move_to(high, &mut store)?;
    client.edit(top, 33);
    assert_eq!(client.world().state(base), 0);
    assert_eq!(look_down(&client), Some(top));
    println!("Upper cube loaded, ray hit {:?}", top);

    client.move_to(low, &mut store)?;
    assert_eq!(look_down(&client), Some(base));
    assert_eq!(client.world().state(base), 17);
    client.flush(&mut store)?;
    println!("Lower cube restored, ray hit {:?}", base);
    Ok(())
}
