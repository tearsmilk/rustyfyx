use crate::{
    player::Player,
    render::{swatch, tint},
    terrain::PALETTE,
};
use macroquad::prelude::*;

fn icon(center: Vec2, r: f32, c: Color) {
    let pt = |x, y| center + vec2(x, y) * r;
    let face = |[a, b, d, e]: [Vec2; 4], color| {
        draw_triangle(a, b, d, color);
        draw_triangle(a, d, e, color);
    };
    let l = pt(-1., -0.46);
    let top = pt(0., -1.);
    let right = pt(1., -0.46);
    let m = pt(0., 0.07);
    face([l, top, right, m], tint(c, 1.12));
    face([l, m, pt(0., 1.1), pt(-1., 0.56)], tint(c, 0.85));
    face([m, right, pt(1., 0.56), pt(0., 1.1)], tint(c, 0.64));
}
pub fn draw(player: &Player, slot: usize, focus: bool, stats: bool, error: bool) {
    let w = screen_width();
    let h = screen_height();
    let ink = Color::new(0.04, 0.08, 0.13, 0.82);
    let gold = Color::from_hex(0xffde90);
    let cx = (w / 2.).round();
    let cy = (h / 2.).round();
    for (width, col) in [(4., ink), (2., WHITE)] {
        draw_rectangle(cx - 8., cy - width / 2., 16., width, col);
        draw_rectangle(cx - width / 2., cy - 8., width, 16., col);
    }
    let size = (w / 8.).min(49.).floor();
    let left = cx - 3. * size;
    let bottom = h - 20. - size;
    draw_rectangle(left - 4., bottom - 4., size * 6. + 8., size + 8., ink);
    for (i, &id) in PALETTE.iter().enumerate() {
        let x = left + i as f32 * size;
        if i == slot {
            draw_rectangle(x, bottom, size, size, Color::new(0.98, 0.82, 0.42, 0.20));
            draw_rectangle_lines(x, bottom, size, size, 4., gold);
        } else {
            draw_rectangle(
                x + 1.,
                bottom + 1.,
                size - 2.,
                size - 2.,
                Color::new(0.84, 0.93, 1., 0.075),
            );
        }
        icon(
            vec2(x + size * 0.53, bottom + size * 0.54),
            size * 0.265,
            swatch(id),
        );
        draw_text(
            (i + 1).to_string(),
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
            "Click to look   /   WASD move   /   F fly   /   H help"
        };
        let width = measure_text(msg, None, 18, 1.).width + 28.;
        draw_rectangle(cx - width * 0.5, bottom - 45., width, 30., ink);
        draw_text(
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
        let lines = [
            format!("RUSTYFYX    {mode}    {} fps", get_fps()),
            format!("XYZ    {x}   {y}   {z}"),
            "WASD move    Shift fast    R home".into(),
            "F fly/walk    Space up/jump    Q down".into(),
            "LMB remove    RMB place    1-6 material".into(),
            "Esc release    H hide help".into(),
        ];
        let width = lines
            .iter()
            .map(|s| measure_text(s, None, 18, 1.).width)
            .fold(0., f32::max);
        draw_rectangle(14., 14., width + 28., 150., ink);
        for (i, s) in lines.iter().enumerate() {
            draw_text(
                s,
                28.,
                39. + i as f32 * 22.,
                18.,
                if i == 0 { gold } else { WHITE },
            );
        }
    }
}
