//! PreferredGraphicsApi from 26.3, extended with Metal and a native auto policy.
use super::Input;
use macroquad::prelude::KeyCode;
use std::{fs, io, path::Path};

const PATH: &str = "rustyfyx.graphics";
pub const USAGE: &str = "rustyfyx [--graphics-api auto|opengl|vulkan|metal]";

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Api {
    #[default]
    Auto,
    OpenGl,
    Vulkan,
    Metal,
}

impl Api {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic",
            Self::OpenGl => "OpenGL",
            Self::Vulkan => "Vulkan",
            Self::Metal => "Metal",
        }
    }
    fn value(self) -> &'static str {
        match self {
            Self::Auto => "default",
            Self::OpenGl => "opengl",
            Self::Vulkan => "vulkan",
            Self::Metal => "metal",
        }
    }
    fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" | "default" => Ok(Self::Auto),
            "opengl" => Ok(Self::OpenGl),
            "vulkan" => Ok(Self::Vulkan),
            "metal" => Ok(Self::Metal),
            _ => Err(format!("Unknown graphics API '{value}'. {USAGE}")),
        }
    }
    pub fn options() -> &'static [Self] {
        if cfg!(target_os = "macos") {
            &[Self::Auto, Self::OpenGl, Self::Metal]
        } else {
            &[Self::Auto, Self::OpenGl, Self::Vulkan]
        }
    }
    fn native(apple: bool) -> Self {
        if apple { Self::Metal } else { Self::Vulkan }
    }
    fn resolve(self, apple: bool) -> Result<Self, String> {
        let native = Self::native(apple);
        match self {
            Self::Auto => Ok(native),
            Self::OpenGl => Ok(self),
            other if other == native => Ok(other),
            _ => Err(format!(
                "{} is unavailable on this platform. Try {} or OpenGL.",
                self.label(),
                native.label()
            )),
        }
    }
    pub fn load() -> Self {
        match fs::read_to_string(PATH) {
            Ok(raw) => Self::parse(&raw)
                .and_then(|a| {
                    a.resolve(cfg!(target_os = "macos"))?;
                    Ok(a)
                })
                .unwrap_or_else(|e| {
                    eprintln!("{PATH}: {e}");
                    Self::Auto
                }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Self::Auto,
            Err(e) => {
                eprintln!("{PATH}: {e}");
                Self::Auto
            }
        }
    }
    pub fn save_preference(self) -> io::Result<()> {
        self.save(Path::new(PATH))
    }
    fn save(self, path: &Path) -> io::Result<()> {
        fs::write(path, format!("{}\n", self.value()))
    }
}

pub fn launch(args: &[String]) -> Result<(), String> {
    let forced = match args {
        [] => None,
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{USAGE}");
            return Ok(());
        }
        [flag, v] if flag == "--graphics-api" => Some(Api::parse(v)?),
        _ => return Err(USAGE.to_owned()),
    };
    let choice = forced.unwrap_or_else(Api::load);
    let primary = choice.resolve(cfg!(target_os = "macos"))?;
    if primary != Api::OpenGl {
        match super::desktop::run(primary) {
            Ok(()) => return Ok(()),
            Err(super::desktop::Failure::Startup(e)) if forced.is_none() || choice == Api::Auto => {
                eprintln!("{} startup failed: {e}. Trying OpenGL.", primary.label());
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    eprintln!("Rustyfyx / OpenGL");
    macroquad::Window::from_config(super::window(), super::gl_game());
    Ok(())
}

pub struct Settings {
    pub active: Api,
    pub selected: Api,
    pub open: bool,
    pub status: &'static str,
}

impl Settings {
    pub fn new(active: Api) -> Self {
        Self {
            active,
            selected: Api::load(),
            open: false,
            status: "",
        }
    }
    pub fn handle(&mut self, input: &Input) -> bool {
        if input.pressed.contains(&KeyCode::F4) {
            self.open = !self.open;
            self.selected = Api::load();
            self.status = "";
            return true;
        }
        if !self.open {
            return false;
        }
        let options = Api::options();
        let i = options
            .iter()
            .position(|&a| a == self.selected)
            .unwrap_or(0);
        for key in &input.pressed {
            match key {
                KeyCode::Escape => {
                    self.open = false;
                    self.selected = Api::load();
                }
                KeyCode::Up => self.selected = options[(i + options.len() - 1) % options.len()],
                KeyCode::Down => self.selected = options[(i + 1) % options.len()],
                KeyCode::Enter => {
                    self.status = match self.selected.save(Path::new(PATH)) {
                        Ok(()) => "Saved. Restart without CLI flags.",
                        Err(_) => "Save failed. Check permissions.",
                    }
                }
                _ => continue,
            }
            if self.selected != options[i] {
                self.status = ""
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auto_and_explicit_platforms() {
        assert_eq!(Api::Auto.resolve(true), Ok(Api::Metal));
        assert_eq!(Api::Auto.resolve(false), Ok(Api::Vulkan));
        for apple in [false, true] {
            assert_eq!(Api::OpenGl.resolve(apple), Ok(Api::OpenGl));
            assert!(Api::native(!apple).resolve(apple).is_err());
        }
    }
    #[test]
    fn preferences_roundtrip() {
        for api in [Api::Auto, Api::Vulkan, Api::Metal, Api::OpenGl] {
            assert_eq!(Api::parse(&format!("{}\n", api.value())), Ok(api));
        }
        assert!(Api::parse("glitch").is_err());
        assert_eq!(Api::parse("auto"), Ok(Api::Auto));
    }
}
