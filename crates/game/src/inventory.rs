//! Unlimited building materials. Only placeable items belong in a saved hotbar.
use crate::{Input, terrain::*};
use macroquad::prelude::{KeyCode, Rect, Vec2, vec2};

const KEYS: [KeyCode; 9] = [
    KeyCode::Key1,
    KeyCode::Key2,
    KeyCode::Key3,
    KeyCode::Key4,
    KeyCode::Key5,
    KeyCode::Key6,
    KeyCode::Key7,
    KeyCode::Key8,
    KeyCode::Key9,
];
pub const COUNT: usize = KEYS.len();
type Slots = [u32; COUNT];

#[cfg(not(target_arch = "wasm32"))]
mod storage {
    use super::*;
    use std::{
        fs,
        io::{self, Write},
        path::Path,
    };
    pub const FILE: &str = "rustyfyx.hotbar";

    pub fn load(path: &Path) -> io::Result<Slots> {
        use std::io::Read;
        let mut bytes = Vec::new();
        fs::File::open(path)?.take(1025).read_to_end(&mut bytes)?;
        if bytes.len() <= 1024 {
            if let Ok(slots) = serde_json::from_slice::<Slots>(&bytes) {
                if slots.iter().all(|id| CATALOG.contains(id)) {
                    return Ok(slots);
                }
            }
        }
        Err(io::Error::other("Invalid hotbar layout"))
    }

    pub fn save(path: &Path, slots: &Slots) -> io::Result<()> {
        let tmp = path.with_extension(format!("hotbar.{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&tmp)?;
        let result = (|| {
            serde_json::to_writer(&mut file, slots)?;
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Material(usize),
    Slot(usize),
    Reset,
    Close,
}

/// Drawing and hit testing use the same physical-pixel coordinates on Retina.
pub struct Layout {
    pub origin: Vec2,
    pub scale: f32,
}
impl Layout {
    pub fn new(size: Vec2) -> Self {
        let fit = (size.x / 256.).min(size.y / 184.);
        let scale = if fit >= 1. {
            fit.floor()
        } else {
            fit.max(0.01)
        };
        Self {
            origin: ((size - vec2(244., 166.) * scale) * 0.5).round(),
            scale,
        }
    }
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let p = self.origin + vec2(x, y) * self.scale;
        Rect::new(p.x, p.y, w * self.scale, h * self.scale)
    }
    pub fn bounds(&self, hit: Hit) -> Rect {
        match hit {
            Hit::Material(i) => self.rect(
                15. + 24. * (i % COUNT) as f32,
                32. + 24. * (i / COUNT) as f32,
                22.,
                22.,
            ),
            Hit::Slot(i) => self.rect(15. + 24. * i as f32, 108., 22., 22.),
            Hit::Reset => self.rect(174., 86., 55., 15.),
            Hit::Close => self.rect(214., 8., 16., 16.),
        }
    }
    fn hit(&self, pos: Vec2) -> Option<Hit> {
        (0..CATALOG.len())
            .map(Hit::Material)
            .chain((0..COUNT).map(Hit::Slot))
            .chain([Hit::Reset, Hit::Close])
            .find(|&cell| self.bounds(cell).contains(pos))
    }
}

pub struct Menu {
    pub focus: usize,
    pub hover: Option<Hit>,
    pointer: Option<Vec2>,
    resume: bool,
    viewport: Vec2,
}

pub struct Inventory {
    slots: Slots,
    pub selected: usize,
    lamp: bool,
    pub menu: Option<Menu>,
    pub failed: bool,
    dirty: bool,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            slots: PALETTE,
            selected: 0,
            lamp: false,
            menu: None,
            failed: false,
            dirty: false,
        }
    }
}

impl Inventory {
    pub fn load() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        match storage::load(storage::FILE.as_ref()) {
            Ok(slots) => {
                return Self {
                    slots,
                    ..Self::default()
                };
            }
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                eprintln!("Loading hotbar: {e}");
                return Self {
                    failed: true,
                    ..Self::default()
                };
            }
            _ => {}
        }
        Self::default()
    }
    pub fn flush(&mut self) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.failed = storage::save(storage::FILE.as_ref(), &self.slots)
                .inspect_err(|e| eprintln!("Saving hotbar: {e}"))
                .is_err();
        }
    }
    pub fn item(&self, i: usize) -> u32 {
        if self.lamp && i == COUNT - 1 {
            GLOWSTONE
        } else {
            self.slots[i]
        }
    }
    pub fn held(&self) -> u32 {
        self.item(self.selected)
    }

    fn assign(&mut self, slot: usize, id: u32) {
        self.lamp = false;
        self.selected = slot;
        self.dirty |= self.slots[slot] != id || self.failed;
        self.slots[slot] = id;
    }
    fn pick(&mut self, id: u32) {
        let item = match id {
            LOG_X | LOG_Z => WOOD,
            SLAB_TOP | SLAB_DOUBLE => SLAB,
            id if CATALOG.contains(&id) => id,
            _ => return,
        };
        let index = self
            .slots
            .iter()
            .position(|&i| i == item)
            .unwrap_or(self.selected);
        self.assign(index, item);
    }

    pub fn play(&mut self, input: &Input, picked: Option<u32>) {
        if let Some(i) = KEYS.iter().position(|&key| input.key(key)) {
            self.selected = i;
            if i == COUNT - 1 {
                self.lamp = false;
            }
        }
        if input.key(KeyCode::G) {
            self.lamp = !(self.lamp && self.selected == COUNT - 1);
            self.selected = COUNT - 1;
        }
        if input.wheel != 0. {
            self.selected = (self.selected as i32 - input.wheel.signum() as i32)
                .rem_euclid(COUNT as i32) as usize;
        }
        if let Some(id) = picked {
            self.pick(id);
        }
    }

    /// Consume every input frame while browsing, including opening and closing.
    pub fn browse(&mut self, input: &Input, locked: &mut bool) -> bool {
        if let Some(mut menu) = self.menu.take() {
            let layout = Layout::new(input.viewport);
            if input.pointer != menu.pointer || input.left || input.viewport != menu.viewport {
                menu.viewport = input.viewport;
                menu.pointer = input.pointer;
                menu.hover = input.pointer.and_then(|p| layout.hit(p));
                if let Some(Hit::Material(i)) = menu.hover {
                    menu.focus = i;
                }
            }
            if input.key(KeyCode::E)
                || input.key(KeyCode::Escape)
                || (input.left && menu.hover == Some(Hit::Close))
            {
                *locked = menu.resume;
                return true;
            }
            let mut next = menu.focus;
            for (key, step) in [
                (KeyCode::Left, -1),
                (KeyCode::Right, 1),
                (KeyCode::Up, -9),
                (KeyCode::Down, 9),
            ] {
                if input.key(key) {
                    next = (next as i32 + step).rem_euclid(CATALOG.len() as i32) as usize;
                }
            }
            if next != menu.focus {
                menu.focus = next;
                menu.hover = None;
            }
            let click = if input.left { menu.hover } else { None };
            if input.key(KeyCode::R) || click == Some(Hit::Reset) {
                self.slots = PALETTE;
                self.selected = 0;
                menu.focus = 0;
                menu.hover = None;
                self.dirty = true;
            } else if let Some(i) = KEYS.iter().position(|&key| input.key(key)) {
                self.assign(i, CATALOG[menu.focus]);
            } else if input.key(KeyCode::Enter) || matches!(click, Some(Hit::Material(_))) {
                self.assign(self.selected, CATALOG[menu.focus]);
            } else if let Some(Hit::Slot(i)) = click {
                self.selected = i;
            }
            self.menu = Some(menu);
            return true;
        }
        if input.key(KeyCode::E) {
            self.lamp = false;
            let focus = CATALOG
                .iter()
                .position(|&id| id == self.held())
                .unwrap_or_default();
            self.menu = Some(Menu {
                focus,
                hover: None,
                pointer: input.pointer,
                resume: *locked,
                viewport: input.viewport,
            });
            *locked = false;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(k: KeyCode) -> Input {
        Input {
            pressed: [k].into(),
            viewport: vec2(960., 600.),
            ..Default::default()
        }
    }

    #[test]
    fn catalog_is_unique_and_has_only_placeable_items() {
        let mut unique = std::collections::BTreeSet::new();
        for id in CATALOG {
            assert!(unique.insert(id));
            assert!(!matches!(
                id,
                0 | LOG_X | LOG_Z | SLAB_TOP | SLAB_DOUBLE | WATER
            ));
        }
        assert!(PALETTE.iter().all(|id| unique.contains(id)));
    }

    #[test]
    fn pick_reuses_items_or_replaces_only_the_active_slot() {
        let mut bar = Inventory::default();
        for (state, expected) in [(LOG_X, 2), (LOG_Z, 2), (SLAB_TOP, 6), (SLAB_DOUBLE, 6)] {
            bar.pick(state);
            assert_eq!(bar.selected, expected);
            assert_eq!(bar.slots, PALETTE);
            assert!(!bar.dirty);
        }
        bar.pick(BOOKSHELF);
        assert_eq!(bar.held(), BOOKSHELF);
        assert!(bar.dirty);
        bar.pick(WATER);
        bar.pick(0);
        bar.pick(u32::MAX);
        let mut expected = PALETTE;
        expected[6] = BOOKSHELF;
        assert_eq!(bar.slots, expected);
    }

    #[test]
    fn lamp_override_preserves_custom_ninth_slot() {
        let mut bar = Inventory::default();
        bar.assign(8, GOLD_BLOCK);
        bar.play(&key(KeyCode::G), None);
        assert_eq!(bar.held(), GLOWSTONE);
        bar.play(&key(KeyCode::Key9), None);
        assert_eq!(bar.held(), GOLD_BLOCK);
        bar.play(&key(KeyCode::G), None);
        bar.play(&key(KeyCode::G), None);
        assert_eq!(bar.held(), GOLD_BLOCK);
    }

    #[test]
    fn layout_hit_testing_survives_retina_and_resize() {
        for size in [
            vec2(960., 600.),
            vec2(1920., 1200.),
            vec2(200., 144.),
            vec2(1152., 720.),
        ] {
            let layout = Layout::new(size);
            assert_eq!(layout.hit(Vec2::ZERO), None);
            for hit in (0..CATALOG.len())
                .map(Hit::Material)
                .chain((0..COUNT).map(Hit::Slot))
                .chain([Hit::Reset, Hit::Close])
            {
                let r = layout.bounds(hit);
                assert!(r.x >= 0. && r.y >= 0. && r.x + r.w <= size.x && r.y + r.h <= size.y);
                assert_eq!(layout.hit(r.center()), Some(hit));
            }
        }
    }

    #[test]
    fn navigation_assigns_and_restores_capture_without_click_through() {
        let mut bar = Inventory::default();
        let mut lock = true;
        assert!(bar.browse(&key(KeyCode::E), &mut lock));
        assert!(!lock);
        bar.browse(&key(KeyCode::Left), &mut lock);
        bar.browse(&key(KeyCode::Key1), &mut lock);
        assert_eq!(bar.held(), GOLD_BLOCK);
        let mut input = key(KeyCode::Down);
        input.pressed.clear();
        let layout = Layout::new(input.viewport);
        input.pointer = Some(layout.bounds(Hit::Slot(2)).center());
        input.left = true;
        bar.browse(&input, &mut lock);
        assert_eq!(bar.selected, 2);
        input.pointer = Some(layout.bounds(Hit::Material(5)).center());
        bar.browse(&input, &mut lock);
        assert_eq!(bar.held(), BRICKS);
        input.pointer = Some(layout.bounds(Hit::Close).center());
        assert!(bar.browse(&input, &mut lock));
        assert!(lock && bar.menu.is_none());
        assert!(!bar.browse(&Input::default(), &mut lock));
        bar.browse(&key(KeyCode::E), &mut lock);
        bar.browse(&key(KeyCode::R), &mut lock);
        assert_eq!(bar.slots, PALETTE);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn disk_layout_rejects_unknown_states_and_truncated_files() {
        use std::{env, fs};
        let root = env::temp_dir().join(format!("rustyfyx-hotbar-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let file = root.join(storage::FILE);
        let mut slots = PALETTE;
        slots[8] = GOLD_BLOCK;
        storage::save(&file, &PALETTE).unwrap();
        storage::save(&file, &slots).unwrap();
        assert_eq!(storage::load(&file).unwrap(), slots);
        slots[0] = LOG_X;
        fs::write(&file, serde_json::to_vec(&slots).unwrap()).unwrap();
        assert!(storage::load(&file).is_err());
        fs::write(&file, b"[1,2").unwrap();
        assert!(storage::load(&file).is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
