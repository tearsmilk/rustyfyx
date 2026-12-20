use crate::{
    Game,
    render::{swatch, tint},
    terrain::PALETTE,
};
use macroquad::prelude::*;

pub trait Canvas {
    fn triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, color: Color);
    fn tile(&mut self, points: [Vec2; 4], uv: [Vec2; 4], light: f32);
    fn text(&mut self, s: &str, x: f32, y: f32, size: f32, color: Color);
    fn width(&self, s: &str) -> f32;
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: Color) {
        let a = vec2(x, y);
        let b = vec2(x + w, y + h);
        self.triangle(a, vec2(b.x, a.y), b, col);
        self.triangle(a, b, vec2(a.x, b.y), col);
    }
    fn border(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, color: Color) {
        self.rect(x, y, w, t, color);
        self.rect(x, y + h - t, w, t, color);
        self.rect(x, y + t, t, h - t - t, color);
        self.rect(x + w - t, y + t, t, h - t - t, color);
    }
}
pub struct GlCanvas<'a>(pub &'a Texture2D);
impl Canvas for GlCanvas<'_> {
    fn tile(&mut self, points: [Vec2; 4], uv: [Vec2; 4], light: f32) {
        if self.0.width() <= 1. {
            return;
        }
        let vertices = points
            .into_iter()
            .zip(uv)
            .map(|(p, t)| Vertex::new2(p.extend(0.), t, tint(WHITE, light)))
            .collect();
        draw_mesh(&Mesh {
            vertices,
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: Some(self.0.clone()),
        });
    }
    fn triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, color: Color) {
        draw_triangle(a, b, c, color);
    }
    fn text(&mut self, s: &str, x: f32, y: f32, size: f32, color: Color) {
        draw_text(s, x, y, size, color);
    }
    fn width(&self, s: &str) -> f32 {
        measure_text(s, None, 18, 1.).width
    }
}

fn icon(canvas: &mut impl Canvas, center: Vec2, r: f32, id: u32, game: &Game) {
    let shift = if id == crate::terrain::SLAB { 0.25 } else { 0. };
    for face in game.scene.models.faces(id, [0; 3]) {
        let light = match face.normal {
            IVec3::Y => 1.12,
            IVec3::NEG_Z => 0.85,
            IVec3::X => 0.64,
            _ => continue,
        };
        let points = face
            .points
            .map(|p| center + vec2(p.x + p.z - 1., (p.x - p.z) * 0.53 + 0.54 - p.y - shift) * r);
        let [a, b, c, d] = points;
        let color = tint(swatch(id), light);
        canvas.triangle(a, b, c, color);
        canvas.triangle(a, c, d, color);
        let cell = vec2((face.slot % 8) as f32, (face.slot / 8) as f32);
        let uv = face
            .uv
            .map(|p| (cell + p * 0.998 + Vec2::splat(0.001)) / 8.);
        canvas.tile(points, uv, light.min(1.));
    }
}
pub fn draw(canvas: &mut impl Canvas, game: &Game, w: f32, h: f32, fps: i32) {
    let player = &game.player;
    let (slot, focus, stats, error) = (game.slot, game.locked, game.help, game.failed);
    let ink = Color::new(0.04, 0.08, 0.13, 0.82);
    let gold = Color::from_hex(0xffde90);
    let cx = (w / 2.).round();
    let cy = (h / 2.).round();
    if game.loading_error {
        canvas.text(
            "Could not load the world. Check the save data.",
            25.,
            50.,
            18.,
            RED,
        );
    }
    #[cfg(not(target_arch = "wasm32"))]
    if game.graphics.open {
        let settings = &game.graphics;
        let x = cx - 196.;
        let y = cy - 125.;
        canvas.rect(0., 0., w, h, Color::new(0.02, 0.04, 0.08, 0.48));
        canvas.rect(x, y, 392., 250., Color::new(0.045, 0.08, 0.13, 0.96));
        canvas.text("Graphics API", x + 20., y + 31., 22., gold);
        canvas.text(
            &format!("Active: {}", settings.active.label()),
            x + 216.,
            y + 30.,
            18.,
            WHITE,
        );
        for (i, &api) in crate::graphics::Api::options().iter().enumerate() {
            let top = y + 48. + i as f32 * 36.;
            let selected = api == settings.selected;
            if selected {
                canvas.rect(x + 14., top, 364., 33., Color::new(0.95, 0.74, 0.36, 0.18));
                canvas.border(x + 14., top, 364., 33., 1., gold);
            }
            canvas.text(
                api.label(),
                x + 28.,
                top + 22.,
                18.,
                if selected { gold } else { WHITE },
            );
        }
        canvas.text(
            "Up / Down select    Enter save",
            x + 20.,
            y + 181.,
            18.,
            WHITE,
        );
        canvas.text(
            "Esc close    Restart to apply",
            x + 20.,
            y + 204.,
            18.,
            WHITE,
        );
        canvas.text(settings.status, x + 20., y + 231., 18., gold);
        return;
    }
    for (width, col) in [(4., ink), (2., WHITE)] {
        canvas.rect(cx - 8., cy - width / 2., 16., width, col);
        canvas.rect(cx - width / 2., cy - 8., width, 16., col);
    }
    let size = (w / (PALETTE.len() + 1) as f32).min(49.).floor();
    let bar = size * PALETTE.len() as f32;
    let left = cx - bar * 0.5;
    let bottom = h - 20. - size;
    canvas.rect(left - 4., bottom - 4., bar + 8., size + 8., ink);
    for i in 0..PALETTE.len() {
        let id = game.item(i);
        let x = left + i as f32 * size;
        if i == slot {
            canvas.rect(x, bottom, size, size, Color::new(0.98, 0.82, 0.42, 0.20));
            canvas.border(x, bottom, size, size, 2., gold);
        } else {
            canvas.rect(
                x + 1.,
                bottom + 1.,
                size - 2.,
                size - 2.,
                Color::new(0.84, 0.93, 1., 0.075),
            );
        }
        icon(
            canvas,
            vec2(x + size * 0.53, bottom + size * 0.54),
            size * 0.265,
            id,
            game,
        );
        canvas.text(
            &(i + 1).to_string(),
            x + 4.,
            bottom + 14.,
            15.,
            if i == slot { gold } else { WHITE },
        );
    }
    if !focus || error {
        let msg = if error {
            "Save failed  /  check storage"
        } else {
            "Click to look / WASD / G glowstone / N night / H help"
        };
        let width = canvas.width(msg) + 28.;
        canvas.rect(cx - width * 0.5, bottom - 45., width, 30., ink);
        canvas.text(
            msg,
            cx - width * 0.5 + 14.,
            bottom - 24.,
            18.,
            if error { RED } else { WHITE },
        );
    }
    if stats {
        let [x, y, z] = player.base;
        let mode = if player.flying { "FLY" } else { "WALK" };
        let [sky, block] = game
            .scene
            .light
            .as_ref()
            .map_or([0, 0], |l| l.sample(player.base));
        let phase = if game.night { "Night" } else { "Day" };
        let lines = [
            format!("RUSTYFYX    {mode}    {} fps", fps),
            format!("XYZ    {x}   {y}   {z}"),
            format!("Sky {sky}    Block {block}    {phase}"),
            "N day/night    G glowstone".into(),
            "WASD move    Shift fast    R home".into(),
            "F fly/walk    Space up/jump    Q down".into(),
            "LMB remove    RMB place    1-9 material".into(),
            "Esc release    H hide help".into(),
            #[cfg(not(target_arch = "wasm32"))]
            format!("F4 graphics    {}", game.graphics.active.label()),
        ];
        let width = lines.iter().map(|s| canvas.width(s)).fold(0., f32::max);
        canvas.rect(14., 14., width + 28., 18. + lines.len() as f32 * 22., ink);
        for (i, s) in lines.iter().enumerate() {
            canvas.text(
                s,
                28.,
                39. + i as f32 * 22.,
                18.,
                if i == 0 { gold } else { WHITE },
            );
        }
    }
}
