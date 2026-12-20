use crate::{
    Game,
    render::{swatch, tint},
    terrain::*,
};
use font8x8::UnicodeFonts;
use macroquad::prelude::*;

pub trait Canvas {
    fn triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, color: Color);
    fn tile(&mut self, points: [Vec2; 4], uv: [Vec2; 4], light: f32);
    fn width(&self, s: &str) -> f32 {
        s.len() as f32 * 10.
    }
    fn text(&mut self, s: &str, x: f32, y: f32, size: f32, col: Color) {
        let scale = size / 14.;
        for (i, c) in s.chars().enumerate() {
            let Some(glyph) = font8x8::BASIC_FONTS.get(c) else {
                continue;
            };
            for (row, bits) in glyph.into_iter().enumerate() {
                for bit in 0..8 {
                    if bits & (1 << bit) != 0 {
                        let left = x + i as f32 * size * 10. / 18. + bit as f32 * scale;
                        let top = y + (row as f32 - 8.) * scale;
                        self.rect(
                            left.round(),
                            top.round(),
                            (left + scale).round() - left.round(),
                            (top + scale).round() - top.round(),
                            col,
                        );
                    }
                }
            }
        }
    }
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
}

fn sprite(canvas: &mut impl Canvas, [x, y, w, h]: [u32; 4], pos: Vec2, scale: f32) {
    let offsets = [
        Vec2::ZERO,
        vec2(0., h as f32),
        vec2(w as f32, h as f32),
        vec2(w as f32, 0.),
    ];
    canvas.tile(
        offsets.map(|v| pos + v * scale),
        offsets.map(|v| (vec2(x as f32, y as f32) + v) / 512.),
        1.,
    );
}

fn name(id: u32) -> &'static str {
    match id {
        GRASS => "Grass Block",
        STONE => "Stone",
        WOOD => "Oak Log",
        BLOOM => "Cherry Leaves",
        LEAF => "Oak Leaves",
        SAND => "Sand",
        SLAB => "Oak Slab",
        PLANKS => "Oak Planks",
        TABLE => "Crafting Table",
        GLOWSTONE => "Glowstone",
        _ => "Block",
    }
}

// One model and one set of UV coordinates for the hotbar and first-person view.
// The hand uses a different view angle, plus the 26.3 square-root swing phase.
fn item(canvas: &mut impl Canvas, game: &Game, id: u32, center: Vec2, size: f32, held: bool) {
    let shift = if id == SLAB { 0.25 } else { 0. };
    let t = 1. - game.swing;
    let phase = std::f32::consts::PI * t.sqrt();
    let swing = phase.sin();
    let (yaw, pitch, roll) = if held {
        (
            0.57 + 0.42 * swing,
            0.36 + 0.27 * swing,
            -0.05 - 0.31 * swing,
        )
    } else {
        (std::f32::consts::FRAC_PI_4, 0.52, 0.)
    };
    let rotation =
        Quat::from_rotation_z(roll) * Quat::from_rotation_x(-pitch) * Quat::from_rotation_y(yaw);
    let mut origin = center;
    let mut scale = size;
    let mut brightness = 1.;
    if held {
        origin += size
            * vec2(
                -0.4 * swing + 0.045 * game.bob * game.stride.sin(),
                -0.2 * (phase * 2.).sin()
                    + 0.03 * game.bob * (2. * game.stride).cos()
                    + 0.45 * (game.highlight - 1.36).max(0.),
            );
        scale *= 1. - 0.2 * (std::f32::consts::PI * t).sin();
        if id != GLOWSTONE {
            let [sky, block] = game
                .scene
                .light
                .as_ref()
                .map_or([15, 0], |l| l.sample(game.player.base));
            brightness =
                0.25 + 0.75 * (sky as f32 * (0.2 + 0.8 * game.scene.day)).max(block as f32) / 15.;
        }
    }
    let project = |p: Vec3| {
        let v = rotation * (p - vec3(0.5, 0.5 - shift, 0.5));
        origin + vec2(v.x, -v.y) * scale
    };
    for face in game.scene.models.faces(id, [0; 3]) {
        let light = match face.normal {
            IVec3::Y => 1.,
            IVec3::NEG_Z => 0.86,
            IVec3::X => 0.67,
            _ => continue,
        } * brightness;
        let points = face.points.map(project);
        let [a, b, c, d] = points;
        let color = tint(swatch(id), light);
        canvas.triangle(a, b, c, color);
        canvas.triangle(a, c, d, color);
        let cell = vec2((face.slot % 8) as f32, (face.slot / 8) as f32);
        let uv = face
            .uv
            .map(|p| (cell + p * 0.998 + Vec2::splat(0.001)) / 8.);
        canvas.tile(points, uv, light);
    }
}

fn ui_scale(w: f32, h: f32) -> f32 {
    (w / 320.)
        .min(h / 240.)
        .floor()
        .max(1.)
        .min(w / 186.)
        .min(h / 64.)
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
    if game.hide_ui && !error {
        return;
    }
    let sc = ui_scale(w, h);
    let left = cx - 91. * sc;
    let bottom = h - 22. * sc;
    let hand_size = (h * 0.34).min(w * 0.235);
    item(
        canvas,
        game,
        game.item(slot),
        vec2(w - hand_size * 0.53, h - hand_size * 0.30),
        hand_size,
        true,
    );
    sprite(
        canvas,
        crate::assets::AIM,
        vec2(cx - 7.5 * sc, cy - 7.5 * sc).round(),
        sc,
    );
    sprite(canvas, crate::assets::BAR, vec2(left, bottom), sc);
    sprite(
        canvas,
        crate::assets::SELECT,
        vec2(left + (slot as f32 * 20. - 1.) * sc, bottom - sc),
        sc,
    );
    for i in 0..PALETTE.len() {
        let center = vec2(left + (11. + 20. * i as f32) * sc, bottom + 11. * sc);
        item(canvas, game, game.item(i), center, 10. * sc, false);
    }
    if error || (!focus && !stats) || game.highlight > 0. {
        let (msg, alpha) = if error {
            ("Save failed  /  check storage", 1.)
        } else if !focus {
            ("Click to play   /   H help", 1.)
        } else {
            (name(game.item(slot)), (game.highlight * 2.).min(1.))
        };
        let font = (sc * 10.).clamp(14., 42.).min(w / (msg.len() as f32 * 0.6));
        let width = canvas.width(msg) * font / 18.;
        let x = (cx - width * 0.5).round();
        let y = bottom - 9. * sc;
        let mut fg = if error { RED } else { WHITE };
        fg.a = alpha;
        canvas.rect(
            x - 4. * sc,
            y - font * 0.75,
            width + 8. * sc,
            font,
            Color::new(0., 0., 0., 0.46 * alpha),
        );
        canvas.text(
            msg,
            x + sc,
            y + sc,
            font,
            Color::new(0., 0., 0., 0.8 * alpha),
        );
        canvas.text(msg, x, y, font, fg);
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
            "Esc release    H help    F1 HUD".into(),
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_fits_macbook_windows_and_small_viewports() {
        for (w, h, expected) in [
            (960., 600., 2.),
            (1920., 1200., 5.),
            (1152., 720., 3.),
            (320., 240., 1.),
        ] {
            assert_eq!(ui_scale(w, h), expected);
        }
        assert!(184. * ui_scale(160., 90.) <= 160.);
    }
    #[test]
    fn all_selectable_items_have_labels() {
        for id in PALETTE.into_iter().chain([GLOWSTONE]) {
            assert_ne!(name(id), "Block");
        }
    }
}
