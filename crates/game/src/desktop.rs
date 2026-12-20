use crate::{Game, Input, gpu::Gpu, graphics::Api};
use macroquad::prelude::{KeyCode as Key, vec2};
use std::{sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode as K, PhysicalKey},
    window::{CursorGrabMode, Window, WindowId},
};

pub enum Failure {
    Startup(String),
    Running(String),
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Startup(e) | Self::Running(e) => f.write_str(e),
        }
    }
}

fn key(k: K) -> Option<Key> {
    Some(match k {
        K::Backspace => Key::Backspace,
        K::Tab => Key::Tab,
        K::KeyE => Key::E,
        K::KeyP => Key::P,
        K::KeyW => Key::W,
        K::KeyA => Key::A,
        K::KeyS => Key::S,
        K::KeyD => Key::D,
        K::KeyR => Key::R,
        K::KeyF => Key::F,
        K::KeyQ => Key::Q,
        K::KeyH => Key::H,
        K::KeyG => Key::G,
        K::KeyN => Key::N,
        K::ShiftLeft => Key::LeftShift,
        K::Space => Key::Space,
        K::ArrowLeft => Key::Left,
        K::ArrowRight => Key::Right,
        K::ArrowUp => Key::Up,
        K::ArrowDown => Key::Down,
        K::Escape => Key::Escape,
        K::F1 => Key::F1,
        K::F4 => Key::F4,
        K::Enter => Key::Enter,
        K::Digit1 => Key::Key1,
        K::Digit2 => Key::Key2,
        K::Digit3 => Key::Key3,
        K::Digit4 => Key::Key4,
        K::Digit5 => Key::Key5,
        K::Digit6 => Key::Key6,
        K::Digit7 => Key::Key7,
        K::Digit8 => Key::Key8,
        K::Digit9 => Key::Key9,
        _ => return None,
    })
}

struct Client {
    window: Arc<Window>,
    gpu: Gpu,
    game: Game,
    input: Input,
    start: Instant,
    last: Instant,
    fps: i32,
    frames: i32,
    sample: Instant,
}

impl Client {
    fn new(events: &ActiveEventLoop, api: Api) -> Result<Self, String> {
        // A 1152-pixel window is only 576 points across on a Retina screen.
        let initial_size = if cfg!(target_os = "macos") {
            winit::dpi::Size::Logical(LogicalSize::new(960., 600.))
        } else {
            winit::dpi::Size::Physical(PhysicalSize::new(1152, 720))
        };
        let window = Arc::new(
            events
                .create_window(
                    Window::default_attributes()
                        .with_title(format!("Rustyfyx  /  {}", api.label()))
                        .with_inner_size(initial_size)
                        .with_visible(false),
                )
                .map_err(|e| e.to_string())?,
        );
        let atlas = crate::assets::Atlas::load();
        let gpu = pollster::block_on(Gpu::new(window.clone(), api, &atlas))?;
        let game = Game::new(atlas.models, api);
        let start = Instant::now();
        window.set_visible(true);
        window.request_redraw();
        Ok(Self {
            window,
            gpu,
            game,
            input: Input::default(),
            start,
            last: start,
            sample: start,
            fps: 0,
            frames: 0,
        })
    }
    fn capture(&mut self, lock: bool) {
        let result = if lock {
            self.window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined))
        } else {
            self.window.set_cursor_grab(CursorGrabMode::None)
        };
        if let Err(e) = result {
            eprintln!("Pointer grab: {e}");
        }
        self.window.set_cursor_visible(!lock);
    }
    fn redraw(&mut self) -> Result<(), String> {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32();
        self.last = now;
        self.frames += 1;
        let elapsed = (now - self.sample).as_secs_f32();
        if elapsed >= 0.5 {
            self.fps = (self.frames as f32 / elapsed).round() as i32;
            self.sample = now;
            self.frames = 0;
        }
        let locked = self.game.locked;
        self.input.viewport = vec2(size.width as f32, size.height as f32);
        self.game.update(&self.input, dt);
        if locked != self.game.locked {
            self.capture(self.game.locked);
        }
        self.input.pressed.clear();
        self.input.text.clear();
        self.input.middle = false;
        self.input.left = false;
        self.input.right = false;
        self.input.delta = Default::default();
        self.input.wheel = 0.;
        let seconds = (self.start.elapsed().as_secs_f64() % 3600.) as f32;
        use wgpu::SurfaceError;
        match self.gpu.draw(&self.game, seconds, self.fps) {
            Ok(()) | Err(SurfaceError::Timeout) => {}
            Err(SurfaceError::Outdated | SurfaceError::Lost) => self.gpu.resize(size),
            Err(e) => return Err(e.to_string()),
        }
        self.window.request_redraw();
        Ok(())
    }
}

struct Application {
    api: Api,
    client: Option<Client>,
    result: Result<(), Failure>,
}
impl ApplicationHandler for Application {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.client.is_some() {
            return;
        }
        match Client::new(events, self.api) {
            Ok(client) => self.client = Some(client),
            Err(e) => {
                self.result = Err(Failure::Startup(e));
                events.exit();
            }
        }
    }
    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let Some(client) = &mut self.client {
            if let DeviceEvent::MouseMotion { delta: (x, y) } = event {
                if client.game.locked {
                    client.input.delta += vec2(x as f32, y as f32);
                }
            }
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(client) = self.client.as_mut() else {
            return;
        };
        let input = &mut client.input;
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) => {
                client.gpu.resize(size);
                client.window.request_redraw();
            }
            WindowEvent::Focused(false) => {
                *input = Input::default();
                if client.game.locked {
                    client.game.locked = false;
                    client.capture(false);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state.is_pressed() {
                    if let Some(text) = event.text.as_deref() {
                        input.text.push_str(text);
                    }
                }
                if let PhysicalKey::Code(k) = event.physical_key {
                    if let Some(code) = key(k) {
                        if event.state.is_pressed() {
                            if input.down.insert(code) || code == Key::Backspace {
                                input.pressed.insert(code);
                            }
                        } else {
                            input.down.remove(&code);
                        }
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                input.pointer = Some(vec2(position.x as f32, position.y as f32))
            }
            WindowEvent::CursorLeft { .. } => input.pointer = None,
            WindowEvent::MouseInput {
                button,
                state: ElementState::Pressed,
                ..
            } => match button {
                MouseButton::Left => input.left = true,
                MouseButton::Middle => input.middle = true,
                MouseButton::Right => input.right = true,
                _ => {}
            },
            WindowEvent::MouseWheel { delta, .. } => {
                input.wheel += match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = client.redraw() {
                    self.result = Err(Failure::Running(e));
                    events.exit();
                } else if client.game.menu.quit {
                    events.exit();
                }
            }
            _ => {}
        }
    }
}

pub fn run(api: Api) -> Result<(), Failure> {
    let events = EventLoop::new().map_err(|e| Failure::Startup(e.to_string()))?;
    let mut app = Application {
        api,
        client: None,
        result: Ok(()),
    };
    events
        .run_app(&mut app)
        .map_err(|e| Failure::Running(e.to_string()))?;
    app.result
}
