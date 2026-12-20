//! Native front end. Input and rendering use one logical 360 by 240 grid.
pub mod draw;
mod font;
use crate::{
    Game, Input,
    player::Player,
    terrain::Landscape,
    worlds::{self, Entry},
};
use macroquad::prelude::{KeyCode as K, Rect, Vec2, vec2};
use rustyfyx_client::ClientWorld;
use rustyfyx_world::{ChunkKey, View};
use std::{io, path::Path};

const PAGE_SIZE: usize = 4;
const OPTIONS: &str = "rustyfyx.options";
#[derive(PartialEq, Eq, Clone, Copy)]
enum Page {
    Title,
    Worlds,
    Create,
    Settings,
    Playing,
    Pause,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Browse,
    New,
    Settings,
    Quit,
    Resume,
    Leave,
    Back,
    Open(usize),
    Prev,
    Next,
    Name,
    Seed,
    Kind,
    Create,
    Fov,
    Sensitivity,
    Invert,
    Bob,
    Api,
}
use Action::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    fov: i32,
    pub sensitivity: i32,
    pub invert: bool,
    pub bob: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            fov: 65,
            sensitivity: 100,
            invert: false,
            bob: true,
        }
    }
}
impl Options {
    fn load(path: &Path) -> Self {
        let Ok(value) = worlds::read(path) else {
            return Self::default();
        };
        Self {
            fov: value["fov"].as_i64().unwrap_or(65).clamp(50, 105) as i32,
            sensitivity: value["sensitivity"].as_i64().unwrap_or(100).clamp(20, 200) as i32,
            invert: value["invert"].as_bool().unwrap_or(false),
            bob: value["bob"].as_bool().unwrap_or(true),
        }
    }
    fn save(self, path: &Path) -> io::Result<()> {
        worlds::write(
            path,
            serde_json::json!({"fov":self.fov,"sensitivity":self.sensitivity,"invert":self.invert,"bob":self.bob}),
        )
    }
}

struct Layout {
    scale: f32,
    center: Vec2,
}
impl Layout {
    fn new(size: Vec2) -> Self {
        Self {
            scale: (size.x / 360.).min(size.y / 240.).max(0.01),
            center: (size * 0.5).round(),
        }
    }
    fn point(&self, x: f32, y: f32) -> Vec2 {
        (self.center + vec2(x - 180., y - 120.) * self.scale).round()
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let a = self.point(x, y);
        let b = self.point(x + w, y + h);
        Rect::new(a.x, a.y, b.x - a.x, b.y - a.y)
    }
}

pub struct Menu {
    page: Page,
    return_to: Page,
    entries: Vec<Entry>,
    current: Option<Entry>,
    first: usize,
    focus: usize,
    pointer: Option<Vec2>,
    clock: f32,
    pub options: Options,
    name: String,
    seed: String,
    flat: bool,
    error: &'static str,
    pub quit: bool,
}

impl Menu {
    pub fn new() -> Self {
        Self {
            page: Page::Title,
            return_to: Page::Title,
            entries: vec![],
            current: None,
            first: 0,
            focus: 0,
            pointer: None,
            clock: 0.,
            name: String::new(),
            seed: String::new(),
            flat: false,
            error: "",
            options: Options::load(OPTIONS.as_ref()),
            quit: false,
        }
    }
    fn go(&mut self, page: Page) {
        self.page = page;
        self.focus = 0;
        self.error = "";
    }
    fn widgets(&self, l: &Layout) -> Vec<(Action, Rect)> {
        let mut list = Vec::new();
        let mut add = |action, x, y, w, h| list.push((action, l.rect(x, y, w, h)));
        match self.page {
            Page::Title => {
                add(Browse, 99., 99., 162., 24.);
                add(New, 99., 127., 162., 24.);
                add(Settings, 99., 155., 162., 24.);
                add(Quit, 99., 183., 162., 24.);
            }
            Page::Pause => {
                add(Resume, 86., 86., 188., 25.);
                add(Settings, 86., 115., 188., 25.);
                add(Leave, 86., 144., 188., 25.);
            }
            Page::Worlds => {
                for i in self.first..self.entries.len().min(self.first + PAGE_SIZE) {
                    add(Open(i), 46., 44. + 32. * (i - self.first) as f32, 268., 29.);
                }
                if self.first > 0 {
                    add(Prev, 46., 174., 34., 17.);
                }
                if self.first + PAGE_SIZE < self.entries.len() {
                    add(Next, 280., 174., 34., 17.);
                }
                add(New, 46., 197., 156., 23.);
                add(Back, 206., 197., 108., 23.);
            }
            Page::Create => {
                add(Name, 55., 62., 250., 24.);
                add(Seed, 55., 107., 250., 24.);
                add(Kind, 55., 155., 250., 23.);
                add(Create, 55., 190., 154., 24.);
                add(Back, 213., 190., 92., 24.);
            }
            Page::Settings => {
                for (i, act) in [Fov, Sensitivity, Invert, Bob, Api].into_iter().enumerate() {
                    add(act, 47., 45. + 27. * i as f32, 266., 23.);
                }
                add(Back, 100., 196., 160., 23.);
            }
            Page::Playing => {}
        }
        list
    }

    fn input(&mut self, input: &Input) -> Option<(Action, i32)> {
        let buttons = self.widgets(&Layout::new(input.viewport));
        let n = buttons.len();
        if input.key(K::Escape) {
            return Some((Back, 0));
        }
        let pointer = input
            .pointer
            .and_then(|p| buttons.iter().position(|(_, r)| r.contains(p)));
        if self.pointer != input.pointer || input.left || input.right {
            self.pointer = input.pointer;
            if let Some(i) = pointer {
                // Moving the mouse over another field must not redirect typed text.
                if self.page != Page::Create || input.left {
                    self.focus = i;
                }
            }
        }
        if self.page == Page::Worlds && input.wheel != 0. {
            return Some((if input.wheel > 0. { Prev } else { Next }, 0));
        }
        if input.key(K::Up) {
            self.focus = (self.focus + n - 1) % n;
        }
        if input.key(K::Down) || input.key(K::Tab) {
            self.focus = (self.focus + 1) % n;
        }
        let (action, rect) = buttons[self.focus];
        if matches!(action, Name | Seed) {
            let (field, max) = if action == Name {
                (&mut self.name, worlds::NAME_LEN)
            } else {
                (&mut self.seed, 32)
            };
            if input.key(K::Backspace) {
                field.pop();
            }
            for c in input.text.chars() {
                if field.chars().count() < max && draw::printable(c) {
                    field.push(c);
                }
            }
            if input.key(K::Enter) {
                if action == Name {
                    self.focus = 1;
                    return None;
                }
                return Some((Create, 1));
            }
        }
        if input.left && pointer.is_some() {
            let dec = matches!(action, Fov | Sensitivity | Api)
                && input.pointer.unwrap().x < rect.center().x;
            return Some((action, if dec { -1 } else { 1 }));
        }
        if matches!(action, Fov | Sensitivity | Invert | Bob | Api | Kind) {
            if input.key(K::Left) || input.right && pointer == Some(self.focus) {
                return Some((action, -1));
            }
            if input.key(K::Right) {
                return Some((action, 1));
            }
        }
        input.key(K::Enter).then_some((action, 1))
    }
}

impl Game {
    fn open_level(&mut self, entry: Option<Entry>) -> io::Result<()> {
        let mut store = entry
            .as_ref()
            .map_or_else(Landscape::preview, Entry::landscape);
        let spawn = Player::spawn(store.height(8, 15));
        let (player, night) = entry
            .as_ref()
            .and_then(|e| e.player(spawn))
            .unwrap_or((spawn, false));
        let center = ChunkKey::of(player.base);
        let mut client = ClientWorld::default();
        client.move_to(
            View::new(center, [crate::lighting::LOAD_RADIUS; 3]),
            &mut store,
        )?;
        // Keep GPU revision numbers monotonic across worlds with the same keys.
        self.scene.meshes.clear();
        self.scene.light = None;
        self.scene.anchor = player.base;
        self.scene.day = if night { 0. } else { 1. };
        self.scene.sync(client.world(), center);
        self.client = client;
        self.store = store;
        self.player = player;
        self.spawn = spawn;
        self.night = night;
        self.previous = Some(center);
        self.spawning = true;
        self.loading_error = false;
        self.failed = false;
        self.help = false;
        self.hide_ui = false;
        self.bob = 0.;
        self.swing = 0.;
        self.highlight = 0.;
        self.target = None;
        self.menu.current = entry;
        self.locked = self.menu.current.is_some();
        self.menu.go(if self.locked {
            Page::Playing
        } else {
            Page::Title
        });
        Ok(())
    }

    pub fn save_level(&mut self) -> io::Result<()> {
        self.client.flush(&mut self.store)?;
        if let Some(entry) = &self.menu.current {
            entry.save_player(&self.player, self.night)?;
        }
        Ok(())
    }

    fn menu_action(&mut self, action: Action, step: i32) -> io::Result<()> {
        let menu = &mut self.menu;
        match action {
            Browse => {
                menu.entries = worlds::list(Path::new(worlds::ROOT))?;
                menu.first = 0;
                menu.go(Page::Worlds);
            }
            Prev | Next => {
                if action == Prev {
                    menu.first = menu.first.saturating_sub(PAGE_SIZE);
                } else if menu.first + PAGE_SIZE < menu.entries.len() {
                    menu.first += PAGE_SIZE;
                }
                menu.focus = 0;
            }
            New => {
                menu.return_to = menu.page;
                menu.go(Page::Create);
                menu.name.clear();
                menu.seed.clear();
                menu.flat = false;
            }
            Name | Seed => {}
            Kind => menu.flat = !menu.flat,
            Create => {
                let seed = worlds::parse_seed(&menu.seed).unwrap_or_else(worlds::random_seed);
                let world = worlds::create(worlds::ROOT.as_ref(), &menu.name, seed, menu.flat)?;
                self.open_level(Some(world))?;
            }
            Open(i) => {
                let world = menu.entries[i].clone();
                self.open_level(Some(world))?;
            }
            Settings => {
                menu.return_to = menu.page;
                menu.go(Page::Settings);
            }
            Fov | Sensitivity | Bob | Invert => {
                let mut options = menu.options;
                match action {
                    Fov => options.fov = (options.fov + 5 * step).clamp(50, 105),
                    Sensitivity => {
                        options.sensitivity = (options.sensitivity + 10 * step).clamp(20, 200)
                    }
                    Bob => options.bob = !options.bob,
                    _ => options.invert = !options.invert,
                }
                options.save(OPTIONS.as_ref())?;
                menu.options = options;
            }
            Api => {
                let choices = crate::graphics::Api::options();
                let i = choices
                    .iter()
                    .position(|a| *a == self.graphics.selected)
                    .unwrap_or(0);
                let selected = choices[(i as i32 + step).rem_euclid(choices.len() as i32) as usize];
                selected.save_preference()?;
                self.graphics.selected = selected;
            }
            Back => match menu.page {
                Page::Settings | Page::Create => menu.go(menu.return_to),
                Page::Pause => {
                    menu.go(Page::Playing);
                    self.locked = true;
                }
                _ => menu.go(Page::Title),
            },
            Resume => {
                menu.go(Page::Playing);
                self.locked = true;
            }
            Leave => {
                self.save_level()?;
                self.open_level(None)?;
            }
            Quit => menu.quit = true,
        }
        Ok(())
    }

    pub fn handle_menu(&mut self, input: &Input, dt: f32) -> bool {
        if self.menu.page == Page::Playing {
            if !input.key(K::Escape) {
                return false;
            }
            self.menu.go(Page::Pause);
            self.target = None;
            self.locked = false;
            return true;
        }
        if self.previous.is_none() {
            self.menu.pointer = input.pointer;
            if let Err(e) = self.open_level(None) {
                eprintln!("Preview: {e}");
            }
        }
        self.menu.clock += dt;
        if self.menu.current.is_none() {
            self.player.yaw = self.spawn.yaw + 0.2 * (self.menu.clock * 0.16).sin();
            self.player.pitch = -0.16;
        }
        if let Some((action, step)) = self.menu.input(input) {
            self.menu.error = "";
            if let Err(e) = self.menu_action(action, step) {
                eprintln!("Menu: {e}");
                self.menu.error = match action {
                    Open(_) => "Не удалось загрузить мир",
                    Browse => "Не удалось прочитать папку миров",
                    Create => "Не удалось создать мир",
                    _ => "Не удалось сохранить изменения",
                };
            }
        }
        self.scene.fov = (self.menu.options.fov as f32).to_radians();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{graphics, terrain::GOLD_BLOCK, worlds::TempDir};
    use std::fs;

    #[test]
    fn options_persist_and_invalid_values_are_bounded() {
        let d = TempDir::new();
        let path = d.0.join(OPTIONS);
        let options = Options {
            fov: 75,
            sensitivity: 90,
            invert: true,
            bob: false,
        };
        options.save(&path).unwrap();
        assert_eq!(Options::load(&path), options);
        worlds::write(&path, serde_json::json!({"fov":-8,"sensitivity":9999})).unwrap();
        assert_eq!(
            Options::load(&path),
            Options {
                fov: 50,
                sensitivity: 200,
                ..Options::default()
            }
        );
        fs::write(&path, b"{").unwrap();
        assert_eq!(Options::load(&path), Options::default());
    }

    #[test]
    fn text_follows_keyboard_focus_even_when_mouse_moves() {
        let mut menu = Menu::new();
        menu.go(Page::Create);
        let mut i = Input {
            viewport: vec2(920., 570.),
            text: "Берёза 2".into(),
            ..Input::default()
        };
        i.pointer = Some(menu.widgets(&Layout::new(i.viewport))[1].1.center());
        menu.input(&i);
        assert_eq!(menu.name, "Берёза 2");
        i.pressed.insert(K::Tab);
        i.text = "\t".into();
        menu.input(&i);
        i.pressed.clear();
        i.text = "-432".into();
        menu.input(&i);
        i.text.clear();
        i.pressed.insert(K::Backspace);
        menu.input(&i);
        assert_eq!(menu.seed, "-43");
        i.pressed.clear();
        i.pressed.insert(K::Enter);
        assert!(menu.input(&i) == Some((Create, 1)));
    }

    #[test]
    fn paging_keeps_the_last_world_selectable() {
        let mut game = Game::new(Default::default(), graphics::Api::OpenGl);
        game.menu.entries = vec![Entry::legacy(Path::new("unused")); PAGE_SIZE + 1];
        game.menu.go(Page::Worlds);
        game.menu_action(Next, 1).unwrap();
        let i = Input {
            pressed: [K::Enter].into(),
            viewport: vec2(800., 500.),
            ..Input::default()
        };
        assert!(game.menu.input(&i) == Some((Open(PAGE_SIZE), 1)));
        game.menu_action(Next, 1).unwrap();
        assert_eq!(game.menu.first, PAGE_SIZE);
        game.menu_action(Prev, 1).unwrap();
        assert!(game.menu.input(&i) == Some((Open(0), 1)));
    }

    #[test]
    fn switching_keeps_edits_separate_and_failed_load_keeps_scene() {
        let dir = TempDir::new();
        let a = worlds::create(&dir.0, "A", 77, true).unwrap();
        let b = worlds::create(&dir.0, "B", 77, true).unwrap();
        let mut game = Game::new(Default::default(), graphics::Api::OpenGl);
        let cell = [1, 10, 3];
        game.open_level(Some(a.clone())).unwrap();
        assert_eq!(game.client.edit(cell, GOLD_BLOCK), Some(0));
        game.night = true;
        game.save_level().unwrap();
        game.open_level(Some(b.clone())).unwrap();
        assert_eq!(game.client.world().state(cell), 0);
        assert!(!game.night);
        game.open_level(Some(a.clone())).unwrap();
        assert_eq!(game.client.world().state(cell), GOLD_BLOCK);
        assert!(game.night);
        let region = b.path.join("r.0.0.0");
        fs::create_dir_all(&region).unwrap();
        fs::write(region.join("c.0.0.0.rfx"), b"broken").unwrap();
        assert!(game.open_level(Some(b)).is_err());
        assert_eq!(game.menu.current, Some(a));
        assert_eq!(game.client.world().state(cell), GOLD_BLOCK);
        assert!(game.night);
    }
}
