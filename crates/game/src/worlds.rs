//! Native profiles. Directory names are generated locally, never from user input.
use crate::{player::Player, terrain::Landscape};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const ROOT: &str = "worlds";
pub const LEGACY_SEED: i64 = 263;
pub const NAME_LEN: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub seed: i64,
    pub flat: bool,
    pub path: PathBuf,
}

// WorldOptions.parseSeed. Java String.hashCode operates on UTF-16 code units.
pub fn parse_seed(text: &str) -> Option<i64> {
    let s = text.trim_matches(|c: char| c <= ' ');
    if s.is_empty() {
        return None;
    }
    Some(s.parse::<i64>().unwrap_or_else(|_| {
        s.encode_utf16()
            .fold(0_i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32)) as i64
    }))
}
pub fn random_seed() -> i64 {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    rustyfyx_world::noise::LegacyRandom::new(t as i64 ^ i64::from(std::process::id())).next_i64()
}

pub fn read(path: &Path) -> io::Result<Value> {
    let mut buf = Vec::new();
    fs::File::open(path)?.take(4097).read_to_end(&mut buf)?;
    if buf.len() > 4096 {
        return Err(io::Error::other("Profile file too large"));
    }
    Ok(serde_json::from_slice(&buf)?)
}

pub fn write(path: &Path, value: Value) -> io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    let result = (|| {
        serde_json::to_writer(&mut file, &value)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

impl Entry {
    pub fn legacy(root: &Path) -> Self {
        Self {
            name: "Цветущая долина".into(),
            seed: LEGACY_SEED,
            flat: false,
            path: root.join("blossom-v1"),
        }
    }
    fn decode(path: PathBuf, info: &Value) -> Option<Self> {
        if info["version"] != 1 {
            return None;
        }
        let name = info["name"].as_str()?;
        if name.trim().is_empty()
            || name.chars().count() > NAME_LEN
            || name.chars().any(char::is_control)
        {
            return None;
        }
        Some(Self {
            path,
            name: name.into(),
            seed: info["seed"].as_i64()?,
            flat: info["flat"].as_bool()?,
        })
    }
    pub fn landscape(&self) -> Landscape {
        Landscape::seeded(self.path.clone(), self.seed, self.flat)
    }
    pub fn save_player(&self, p: &Player, night: bool) -> io::Result<()> {
        fs::create_dir_all(&self.path)?;
        write(
            &self.path.join("player.json"),
            json!({
                "base":p.base,"sub":p.sub.to_array(),"yaw":p.yaw,"pitch":p.pitch,
                "night":night,"flying":p.flying
            }),
        )
    }
    pub fn player(&self, spawn: Player) -> Option<(Player, bool)> {
        let data = read(&self.path.join("player.json")).ok()?;
        let mut p = spawn;
        p.base = serde_json::from_value(data["base"].clone()).ok()?;
        let sub: [f32; 3] = serde_json::from_value(data["sub"].clone()).ok()?;
        p.sub = sub.into();
        p.yaw = data["yaw"].as_f64()? as f32;
        p.pitch = data["pitch"].as_f64()? as f32;
        p.flying = data["flying"].as_bool()?;
        if !sub.iter().all(|v| (0.0..1.).contains(v)) || !p.yaw.is_finite() || p.pitch.abs() > 1.54
        {
            return None;
        }
        Some((p, data["night"].as_bool()?))
    }
}

pub fn list(root: &Path) -> io::Result<Vec<Entry>> {
    fs::create_dir_all(root)?;
    let mut worlds = Vec::new();
    for dir in fs::read_dir(root)? {
        let dir = dir?;
        if !dir.file_type()?.is_dir() || !dir.file_name().to_string_lossy().starts_with("world-") {
            continue;
        }
        let path = dir.path();
        match read(&path.join("world.json"))
            .ok()
            .and_then(|v| Entry::decode(path.clone(), &v))
        {
            Some(entry) => worlds.push(entry),
            None => eprintln!("Ignoring unreadable world metadata at {}", path.display()),
        }
    }
    worlds.sort_by(|a, b| b.path.cmp(&a.path));
    worlds.push(Entry::legacy(root));
    Ok(worlds)
}

pub fn create(root: &Path, name: &str, seed: i64, flat: bool) -> io::Result<Entry> {
    let worlds = list(root)?;
    let name = name.trim();
    let base = if name.is_empty() {
        "Новый мир"
    } else {
        name
    };
    let mut unique: String = base.chars().take(NAME_LEN).collect();
    for n in 2.. {
        if worlds
            .iter()
            .all(|w| w.name.to_lowercase() != unique.to_lowercase())
        {
            break;
        }
        let suffix = format!(" ({n})");
        unique = base
            .chars()
            .take(NAME_LEN - suffix.len())
            .collect::<String>()
            + &suffix;
    }
    let mut id = worlds
        .iter()
        .filter_map(|w| {
            w.path
                .file_name()?
                .to_str()?
                .strip_prefix("world-")?
                .parse::<u64>()
                .ok()
        })
        .max()
        .unwrap_or(0);
    loop {
        id = id
            .checked_add(1)
            .ok_or_else(|| io::Error::other("World index overflow"))?;
        let path = root.join(format!("world-{id:08}"));
        match fs::create_dir(&path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            result => result?,
        }
        let info = json!({"name":unique,"seed":seed,"flat":flat,"version":1});
        if let Err(e) = write(&path.join("world.json"), info) {
            let _ = fs::remove_dir(&path);
            return Err(e);
        }
        return Ok(Entry {
            path,
            name: unique,
            seed,
            flat,
        });
    }
}

#[cfg(test)]
pub(crate) struct TempDir(pub PathBuf);

#[cfg(test)]
impl TempDir {
    pub fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("rustyfyx-profile-{}-{stamp}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
#[cfg(test)]
impl Drop for TempDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_and_java_text_seeds() {
        assert_eq!(parse_seed(" \t "), None);
        assert_eq!(parse_seed(" -42 "), Some(-42));
        assert_eq!(parse_seed("+0"), Some(0));
        for n in [i64::MAX, i64::MIN] {
            assert_eq!(parse_seed(&n.to_string()), Some(n));
        }
        assert_eq!(parse_seed("abc"), Some(96354));
        assert_eq!(parse_seed("😀"), Some(1772899));
        assert_eq!(parse_seed("hello world"), Some(1794106052));
        assert_eq!(parse_seed("Minecraft"), Some(-1595926131));
        assert_eq!(parse_seed("9223372036854775808"), Some(-1773151197));
    }

    #[test]
    fn profiles_survive_reopening_without_using_labels_as_paths() {
        let dir = TempDir::new();
        let root = &dir.0;
        let old = Entry::legacy(root);
        fs::create_dir(&old.path).unwrap();
        fs::create_dir(root.join("world-00000001")).unwrap();
        let a = create(root, "../Дом", i64::MIN, false).unwrap();
        assert_eq!(a.path, root.join("world-00000002"));
        let b = create(root, "../дом", i64::MAX, true).unwrap();
        assert_eq!(b.name, "../дом (2)");
        let c = create(root, " ", 0, false).unwrap();
        assert_eq!(c.name, "Новый мир");
        assert_eq!(list(root).unwrap(), [c, b, a, old]);
    }

    #[test]
    fn player_round_trip_keeps_large_integral_positions() {
        let dir = TempDir::new();
        let w = Entry::legacy(&dir.0);
        let spawn = Player::spawn(12);
        let mut p = spawn;
        p.base = [(1 << 58) + 7, -9999999999999999, 123];
        p.flying = false;
        p.sub.x = 0.25;
        p.pitch = -1.54;
        p.yaw = -0.65;
        w.save_player(&p, true).unwrap();
        let (q, night) = w.player(spawn).unwrap();
        assert_eq!(
            (q.base, q.sub, q.pitch, q.yaw),
            (p.base, p.sub, p.pitch, p.yaw)
        );
        assert!(!q.flying && night);
        p.sub.y = 1.0;
        w.save_player(&p, false).unwrap();
        assert!(w.player(spawn).is_none());
        fs::write(w.path.join("player.json"), b"{").unwrap();
        assert!(w.player(spawn).is_none());
    }
}
