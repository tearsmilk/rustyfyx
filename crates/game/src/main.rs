mod assets;
#[cfg(not(target_arch = "wasm32"))]
mod desktop;
mod frustum;
#[cfg(not(target_arch = "wasm32"))]
mod gpu;
#[cfg(not(target_arch = "wasm32"))]
mod graphics;
mod hud;
mod inventory;
mod lighting;
#[cfg(not(target_arch = "wasm32"))]
mod menu;
mod models;
mod player;
mod render;
mod terrain;
#[cfg(not(target_arch = "wasm32"))]
mod worlds;

use macroquad::prelude::*;
use player::Player;
use render::{Gl, Scene, relative};
use rustyfyx_client::ClientWorld;
use rustyfyx_world::{ChunkKey, View};
use terrain::Landscape;

fn window() -> macroquad::conf::Conf {
    macroquad::conf::Conf {
        miniquad_conf: Conf {
            window_title: "Rustyfyx  /  OpenGL".into(),
            window_width: 1152,
            window_height: 720,
            ..Default::default()
        },
        draw_call_vertex_capacity: 18000,
        draw_call_index_capacity: 27000,
        ..Default::default()
    }
}

#[derive(Default)]
struct Input {
    down: std::collections::HashSet<KeyCode>,
    pressed: std::collections::HashSet<KeyCode>,
    delta: Vec2,
    #[cfg(not(target_arch = "wasm32"))]
    text: String,
    viewport: Vec2,
    pointer: Option<Vec2>,
    middle: bool,
    left: bool,
    right: bool,
    wheel: f32,
}
impl Input {
    fn key(&self, k: KeyCode) -> bool {
        self.pressed.contains(&k)
    }
    fn axis(&self, a: KeyCode, b: KeyCode) -> f32 {
        f32::from(u8::from(self.down.contains(&a))) - f32::from(u8::from(self.down.contains(&b)))
    }
}

struct Game {
    store: Landscape,
    spawn: Player,
    player: Player,
    scene: Scene,
    client: ClientWorld,
    locked: bool,
    help: bool,
    inventory: inventory::Inventory,
    night: bool,
    hide_ui: bool,
    swing: f32,
    highlight: f32,
    stride: f32,
    bob: f32,
    failed: bool,
    loading_error: bool,
    previous: Option<ChunkKey>,
    spawning: bool,
    target: Option<Vec4>,
    #[cfg(not(target_arch = "wasm32"))]
    graphics: graphics::Settings,
    #[cfg(not(target_arch = "wasm32"))]
    menu: menu::Menu,
}
impl Game {
    fn new(models: models::Models, #[cfg(not(target_arch = "wasm32"))] api: graphics::Api) -> Self {
        let store = Landscape::new("worlds/blossom-v1");
        let spawn = Player::spawn(store.height(8, 15));
        Self {
            store,
            spawn,
            player: spawn,
            scene: Scene::new(spawn.base, models),
            client: ClientWorld::default(),
            locked: false,
            help: false,
            inventory: inventory::Inventory::load(),
            night: false,
            hide_ui: false,
            swing: 0.,
            highlight: 0.,
            stride: 0.,
            bob: 0.,
            failed: false,
            loading_error: false,
            previous: None,
            spawning: true,
            target: None,
            #[cfg(not(target_arch = "wasm32"))]
            graphics: graphics::Settings::new(api),
            #[cfg(not(target_arch = "wasm32"))]
            menu: menu::Menu::new(),
        }
    }
    fn eye(&self) -> Vec3 {
        relative(self.player.base, self.scene.anchor) + self.player.sub
    }
    fn update(&mut self, input: &Input, dt: f32) {
        let dt = dt.clamp(0., 0.08);
        #[cfg(not(target_arch = "wasm32"))]
        if self.inventory.menu.is_none() && !self.graphics.open && self.handle_menu(input, dt) {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.inventory.menu.is_none() && self.graphics.handle(input) {
            self.locked = false;
            return;
        }
        if self.inventory.browse(input, &mut self.locked) {
            self.inventory.flush();
            self.target = None;
            self.highlight = 1.6;
            self.swing = 0.;
            return;
        }
        let before = self.inventory.held();
        self.swing = (self.swing - dt / 0.30).max(0.);
        self.highlight = (self.highlight - dt).max(0.);
        if input.key(KeyCode::F1) {
            self.hide_ui = !self.hide_ui;
        }
        let click = input.left;
        let edit = self.locked;
        if input.key(KeyCode::Escape) {
            self.locked = false;
        } else if !self.locked && click {
            self.locked = true;
        } else if self.locked {
            let sensitivity = 0.0026;
            #[cfg(not(target_arch = "wasm32"))]
            let sensitivity = sensitivity * self.menu.options.sensitivity as f32 / 100.;
            let dy = input.delta.y;
            #[cfg(not(target_arch = "wasm32"))]
            let dy = if self.menu.options.invert { -dy } else { dy };
            self.player.yaw += input.delta.x * sensitivity;
            self.player.pitch -= dy * sensitivity;
        }
        self.loading_error = false;
        if input.key(KeyCode::H) {
            self.help = !self.help;
        }
        if input.key(KeyCode::N) {
            self.night = !self.night;
        }
        let delta = if self.night { -dt } else { dt };
        self.scene.day = (self.scene.day + delta * 1.6).clamp(0., 1.);
        if input.key(KeyCode::F) {
            self.player.flying = !self.player.flying;
        }
        self.player.yaw += input.axis(KeyCode::Right, KeyCode::Left) * dt * 1.9;
        self.player.pitch = (self.player.pitch + input.axis(KeyCode::Up, KeyCode::Down) * dt * 1.6)
            .clamp(-1.54, 1.54);
        if input.key(KeyCode::R) {
            self.player = self.spawn;
            self.spawning = true;
        }
        let moving = self.locked
            && [KeyCode::W, KeyCode::S, KeyCode::A, KeyCode::D]
                .into_iter()
                .any(|key| input.down.contains(&key));
        #[cfg(not(target_arch = "wasm32"))]
        let moving = moving && self.menu.options.bob;
        let amplitude = if moving {
            if self.player.flying { 0.35 } else { 1. }
        } else {
            0.
        };
        self.bob += (amplitude - self.bob) * (dt * 10.).min(1.);
        self.stride = (self.stride + dt * 9.) % std::f32::consts::TAU;
        if edit && self.locked && click {
            self.swing = 1.;
        }
        let mut step = self.player;
        if self.previous.is_some() && !self.spawning {
            let movement = vec3(
                input.axis(KeyCode::D, KeyCode::A),
                input.axis(KeyCode::Space, KeyCode::Q),
                input.axis(KeyCode::W, KeyCode::S),
            );
            step.advance(
                self.client.world(),
                movement,
                dt,
                input.down.contains(&KeyCode::LeftShift),
            );
        }
        let center = ChunkKey::of(step.base);
        if self.previous != Some(center) {
            if let Err(e) = self.client.move_to(
                View::new(center, [lighting::LOAD_RADIUS; 3]),
                &mut self.store,
            ) {
                eprintln!("Loading world: {e}");
                self.failed = true;
                if self.previous.is_none() || self.spawning {
                    self.loading_error = true;
                    return;
                }
            } else {
                self.scene.sync(self.client.world(), center);
                self.previous = Some(center);
                self.player = step;
            }
        } else {
            self.player = step;
        }
        if self.spawning {
            self.spawning = !self.player.clear_spawn(self.client.world());
            if self.previous != Some(ChunkKey::of(self.player.base)) {
                return;
            }
        }
        let mut target = self.player.target(self.client.world());
        let picking = self.locked && edit && (input.middle || input.key(KeyCode::P));
        let picked = target
            .filter(|_| picking)
            .map(|h| self.client.world().state(h.cell));
        self.inventory.play(input, picked);
        self.inventory.flush();
        if self.inventory.held() != before || picked.is_some() {
            self.highlight = 1.6;
        }
        if let Some(hit) = target.filter(|_| self.locked && edit && !picking) {
            let change = if click {
                Some((hit.cell, 0))
            } else if input.right {
                hit.placement(self.client.world(), self.inventory.held())
                    .filter(|&(p, id)| !self.player.overlaps(p, id))
            } else {
                None
            };
            if let Some((p, state)) = change {
                self.swing = 1.;
                self.client.edit(p, state);
                self.failed = self.client.flush(&mut self.store).is_err();
                self.scene.changed(p, state);
                self.scene
                    .sync(self.client.world(), ChunkKey::of(self.player.base));
                target = self.player.target(self.client.world());
            }
        }

        self.target = target.map(|hit| {
            let (low, high) = terrain::vertical_bounds(self.client.world().state(hit.cell));
            (relative(hit.cell, self.scene.anchor) + vec3(0.5, (low + high) * 0.5, 0.5))
                .extend(high - low)
        });
    }
}
impl Drop for Game {
    fn drop(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        let result = self.save_level();
        #[cfg(target_arch = "wasm32")]
        let result = self.client.flush(&mut self.store);
        if let Err(e) = result {
            eprintln!("Save failed: {e}");
        }
    }
}

// A Finder launch can start at /. Keep mutable data out of the signed bundle.
#[cfg(not(target_arch = "wasm32"))]
fn prepare_directory() -> std::io::Result<()> {
    use std::{env, fs, path::PathBuf};
    let dir = env::var_os("RUSTYFYX_GAME_DIR").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let dir = if dir.is_none()
        && env::current_exe()?
            .parent()
            .is_some_and(|p| p.ends_with("Contents/MacOS"))
    {
        let home = env::var_os("HOME").ok_or_else(|| std::io::Error::other("Missing HOME"))?;
        Some(PathBuf::from(home).join("Library/Application Support/Rustyfyx"))
    } else {
        dir
    };
    if let Some(dir) = dir {
        fs::create_dir_all(&dir)?;
        env::set_current_dir(dir)?;
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    if let Err(e) = prepare_directory() {
        eprintln!("Cannot open the game directory: {e}");
        std::process::exit(1);
    }
    if let Err(e) = graphics::launch(&std::env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
#[cfg(target_arch = "wasm32")]
#[macroquad::main(window)]
async fn main() {
    gl_game().await
}

async fn gl_game() {
    let atlas = assets::Atlas::load();
    let gl = Gl::new(&atlas);
    let mut game = Game::new(
        atlas.models,
        #[cfg(not(target_arch = "wasm32"))]
        graphics::Api::OpenGl,
    );

    let mut mouse: Vec2 = mouse_position().into();
    prevent_quit();
    while !is_quit_requested() {
        let now: Vec2 = mouse_position().into();
        let input = Input {
            #[cfg(not(target_arch = "wasm32"))]
            text: std::iter::from_fn(get_char_pressed).collect(),
            down: get_keys_down(),
            pressed: get_keys_pressed(),
            delta: now - mouse,
            pointer: Some(now),
            viewport: vec2(screen_width(), screen_height()),
            middle: is_mouse_button_pressed(MouseButton::Middle),
            left: is_mouse_button_pressed(MouseButton::Left),
            right: is_mouse_button_pressed(MouseButton::Right),
            wheel: mouse_wheel().1,
        };
        mouse = now;
        let was_locked = game.locked;
        game.update(&input, get_frame_time());
        #[cfg(not(target_arch = "wasm32"))]
        if game.menu.quit {
            break;
        }
        if game.locked != was_locked {
            set_cursor_grab(game.locked);
            show_mouse(!game.locked);
        }
        let p = &game.player;
        gl.draw(&game.scene, game.eye(), p.direction(), p.yaw, p.pitch);
        if let Some(pos) = game.target.filter(|_| !game.hide_ui) {
            draw_cube_wires(
                pos.truncate(),
                vec3(1.007, pos.w + 0.007, 1.007),
                Color::from_hex(0x282834),
            );
        }
        set_default_camera();
        hud::draw(
            &mut hud::GlCanvas(&gl.atlas),
            &game,
            screen_width(),
            screen_height(),
            get_fps(),
        );
        next_frame().await;
    }
}
