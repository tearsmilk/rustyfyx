//! Local client state. The storage provider owns the unloaded cubes.
#[cfg(not(target_arch = "wasm32"))]
mod directory;
#[cfg(not(target_arch = "wasm32"))]
pub use directory::DirectoryStore;
mod timer;
use rustyfyx_world::{Chunk, ChunkKey, Position, View, World};
use std::io;
pub use timer::Timer;

/// Unloaded cubes are identified by their full XYZ key. None means empty.
pub trait ChunkStore {
    fn read(&mut self, key: ChunkKey) -> io::Result<Option<Chunk>>;
    fn write(&mut self, key: ChunkKey, chunk: Option<&Chunk>) -> io::Result<()>;
}

#[derive(Default)]
pub struct ClientWorld {
    view: Option<View>,
    world: World,
    dirty: std::collections::BTreeSet<ChunkKey>,
}

impl ClientWorld {
    pub fn world(&self) -> &World {
        &self.world
    }
    pub fn view(&self) -> Option<View> {
        self.view
    }
    /// Returns None outside the active volume, otherwise the previous state.
    pub fn edit(&mut self, p: Position, state: u32) -> Option<u32> {
        let key = ChunkKey::of(p);
        if !self.view?.contains(key) {
            return None;
        }
        let old = self.world.set_state(p, state);
        if old != state {
            self.dirty.insert(key);
        }
        Some(old)
    }

    pub fn flush(&mut self, store: &mut impl ChunkStore) -> io::Result<()> {
        for &key in &self.dirty {
            store.write(key, self.world.chunk(key))?;
        }
        self.dirty.clear();
        Ok(())
    }

    /// Stage reads and save dirty outgoing data before changing the resident set.
    /// On error the old view remains usable and dirty entries can be retried.
    pub fn move_to(&mut self, next: View, store: &mut impl ChunkStore) -> io::Result<()> {
        let mut incoming = Vec::new();
        let mut load = |key| -> io::Result<()> {
            if let Some(chunk) = store.read(key)? {
                if chunk.key() != key {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "wrong XYZ key"));
                }
                incoming.push(chunk);
            }
            Ok(())
        };
        if let Some(prev) = self.view {
            next.excluding(prev).try_for_each(load)?;
            for key in prev.excluding(next) {
                if self.dirty.contains(&key) {
                    store.write(key, self.world.chunk(key))?;
                }
            }
            for key in prev.excluding(next) {
                self.dirty.remove(&key);
                self.world.unload(key);
            }
        } else {
            next.keys().try_for_each(&mut load)?;
        }
        for chunk in incoming {
            self.world.load(chunk);
        }
        self.view = Some(next);
        Ok(())
    }
}
