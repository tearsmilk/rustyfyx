use crate::ChunkStore;
use rustyfyx_world::{Chunk, ChunkKey, VOLUME};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// Single-writer native storage with one file per nonempty cube.
/// Regions contain 32 x 32 x 32 cubes. A missing file means air.
pub struct DirectoryStore(PathBuf);
impl DirectoryStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self(root.into())
    }
    fn path(&self, key: ChunkKey) -> PathBuf {
        let [x, y, z] = key.region();
        let [a, b, c] = key.region_local();
        self.0
            .join(format!("r.{x}.{y}.{z}"))
            .join(format!("c.{a}.{b}.{c}.rfx"))
    }
}
impl ChunkStore for DirectoryStore {
    fn read(&mut self, key: ChunkKey) -> io::Result<Option<Chunk>> {
        let file = match File::open(self.path(key)) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        // At most a 29-byte header and 32 bits per voxel, plus one byte
        // to detect trailing garbage without reading an unbounded file.
        let mut bytes = Vec::new();
        file.take((30 + 4 * VOLUME) as u64)
            .read_to_end(&mut bytes)?;
        Chunk::decode(&bytes)
            .filter(|c| c.key() == key)
            .map(Some)
            .ok_or_else(|| {
                io::Error::new(
                    ErrorKind::InvalidData,
                    "invalid RFX1 cube or mismatched key",
                )
            })
    }

    fn write(&mut self, key: ChunkKey, chunk: Option<&Chunk>) -> io::Result<()> {
        let path = self.path(key);
        let Some(chunk) = chunk else {
            return match fs::remove_file(path) {
                Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
                other => other,
            };
        };
        if chunk.key() != key {
            return Err(io::Error::new(ErrorKind::InvalidInput, "wrong XYZ key"));
        }
        fs::create_dir_all(path.parent().unwrap())?;
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let temp = path.with_extension(format!(
            "tmp.{}.{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = File::create_new(&temp)?;
        let result = (|| {
            file.write_all(&chunk.encode())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }
}
