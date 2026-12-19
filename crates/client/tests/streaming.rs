use rustyfyx_client::{ChunkStore, ClientWorld};
use rustyfyx_world::{Chunk, ChunkKey, View};
use std::{collections::BTreeMap, io};

#[derive(Default)]
struct Store {
    cubes: BTreeMap<ChunkKey, Vec<u8>>,
    reads: usize,
    writes: usize,
    fail_write: bool,
    bad_read: bool,
}
impl ChunkStore for Store {
    fn read(&mut self, key: ChunkKey) -> io::Result<Option<Chunk>> {
        self.reads += 1;
        if self.bad_read {
            return Ok(Some(Chunk::new(ChunkKey::default())));
        }
        Ok(self.cubes.get(&key).map(|b| Chunk::decode(b).unwrap()))
    }
    fn write(&mut self, key: ChunkKey, chunk: Option<&Chunk>) -> io::Result<()> {
        if self.fail_write {
            return Err(io::Error::other("disk full"));
        }
        self.writes += 1;
        match chunk {
            Some(c) => {
                self.cubes.insert(key, c.encode());
            }
            None => {
                self.cubes.remove(&key);
            }
        }
        Ok(())
    }
}
#[test]
fn vertical_shift_moves_only_one_plane_and_preserves_edits() {
    let mut store = Store::default();
    let mut client = ClientWorld::default();
    let y = 1_i64 << 53;
    let low = View::new(ChunkKey::of([0, y, 0]), [2, 1, 2]);
    let high = View::new(ChunkKey::of([0, y + 16, 0]), [2, 1, 2]);
    client.move_to(low, &mut store).unwrap();
    assert_eq!(store.reads, 75);
    let floor = [0, y - 16, 0];
    assert_eq!(client.edit(floor, 42), Some(0));
    assert_eq!(client.edit([0, y, 0], 123), Some(0));
    assert_eq!(client.edit([0, y + 32, 0], 5), None);
    client.move_to(high, &mut store).unwrap();
    assert_eq!((store.reads, store.writes), (100, 1));
    assert_eq!(client.world().state(floor), 0);
    assert_eq!(client.world().state([0, y, 0]), 123);
    client.move_to(high, &mut store).unwrap();
    assert_eq!((store.reads, store.writes), (100, 1));
    client.move_to(low, &mut store).unwrap();
    assert_eq!(client.edit(floor, 0), Some(42));
    client.flush(&mut store).unwrap();
    assert!(!store.cubes.contains_key(&ChunkKey::of(floor)));
    client.move_to(high, &mut store).unwrap();
    client.move_to(low, &mut store).unwrap();
    assert_eq!(client.world().state(floor), 0);
}
#[test]
fn failed_io_does_not_evict_or_lose_dirty_data() {
    let mut store = Store::default();
    let mut client = ClientWorld::default();
    let low = View::new(ChunkKey::default(), [0; 3]);
    let high = View::new(ChunkKey::of([0, 16, 0]), [0; 3]);
    client.move_to(low, &mut store).unwrap();
    client.edit([0; 3], 1234);
    store.bad_read = true;
    assert_eq!(
        client.move_to(high, &mut store).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    assert_eq!(client.view(), Some(low));
    store.bad_read = false;
    store.fail_write = true;
    assert!(client.move_to(high, &mut store).is_err());
    assert_eq!(client.world().state([0; 3]), 1234);
    assert_eq!(client.view(), Some(low));
    store.fail_write = false;
    client.move_to(high, &mut store).unwrap();
    client.move_to(low, &mut store).unwrap();
    assert_eq!(client.world().state([0; 3]), 1234);
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn disk_restart_and_removal_do_not_affect_other_heights() {
    use rustyfyx_client::DirectoryStore;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("rustyfyx-{}-{stamp}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let a = [-1, -(1_i64 << 56), 19];
    let b = [-1, 1_i64 << 56, 19];
    let view = |p| View::new(ChunkKey::of(p), [0; 3]);
    {
        let mut store = DirectoryStore::new(&path);
        let mut c = ClientWorld::default();
        c.move_to(view(a), &mut store).unwrap();
        c.edit(a, 300);
        c.flush(&mut store).unwrap();
        c.edit(a, 301);
        c.move_to(view(b), &mut store).unwrap();
        c.edit(b, 400);
        c.flush(&mut store).unwrap();
    }
    let mut store = DirectoryStore::new(&path);
    let mut c = ClientWorld::default();
    c.move_to(view(a), &mut store).unwrap();
    assert_eq!(c.edit(a, 0), Some(301));
    c.move_to(view(b), &mut store).unwrap();
    assert_eq!(c.world().state(b), 400);
    assert!(store.read(ChunkKey::of(a)).unwrap().is_none());
    fs::remove_dir_all(path).unwrap();
}
