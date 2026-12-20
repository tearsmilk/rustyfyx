//! Original five-by-seven glyphs for compact Russian menu labels and editable text.
use crate::hud::Canvas;
use macroquad::prelude::*;

pub fn supported(c: char) -> bool {
    c.is_ascii_graphic() || c == ' ' || matches!(c, 'А'..='я' | 'Ё' | 'ё')
}

fn glyph(c: char) -> [u8; 7] {
    match c {
        'А' | 'A' => [14, 17, 17, 31, 17, 17, 17],
        'Б' => [31, 16, 16, 30, 17, 17, 30],
        'В' | 'B' => [30, 17, 17, 30, 17, 17, 30],
        'Г' => [31, 16, 16, 16, 16, 16, 16],
        'Д' => [6, 10, 10, 10, 10, 31, 17],
        'Е' | 'E' => [31, 16, 16, 30, 16, 16, 31],
        'Ё' => [10, 0, 31, 16, 30, 16, 31],
        'Ж' => [21, 21, 21, 14, 21, 21, 21],
        'З' => [30, 1, 1, 14, 1, 1, 30],
        'И' => [17, 17, 19, 21, 25, 17, 17],
        'Й' => [10, 4, 17, 19, 21, 25, 17],
        'К' | 'K' => [17, 18, 20, 24, 20, 18, 17],
        'Л' => [7, 9, 9, 9, 9, 9, 17],
        'М' | 'M' => [17, 27, 21, 21, 17, 17, 17],
        'Н' | 'H' => [17, 17, 17, 31, 17, 17, 17],
        'О' | 'O' => [14, 17, 17, 17, 17, 17, 14],
        'П' => [31, 17, 17, 17, 17, 17, 17],
        'Р' | 'P' => [30, 17, 17, 30, 16, 16, 16],
        'С' | 'C' => [15, 16, 16, 16, 16, 16, 15],
        'Т' | 'T' => [31, 4, 4, 4, 4, 4, 4],
        'У' => [17, 17, 17, 15, 1, 1, 30],
        'Ф' => [4, 14, 21, 21, 21, 14, 4],
        'Х' | 'X' => [17, 17, 10, 4, 10, 17, 17],
        'Ц' => [18, 18, 18, 18, 18, 31, 1],
        'Ч' => [17, 17, 17, 15, 1, 1, 1],
        'Ш' => [21, 21, 21, 21, 21, 21, 31],
        'Щ' => [21, 21, 21, 21, 21, 31, 1],
        'Ъ' => [24, 8, 8, 14, 9, 9, 14],
        'Ы' => [17, 17, 17, 29, 21, 21, 29],
        'Ь' => [16, 16, 16, 30, 17, 17, 30],
        'Э' => [30, 1, 1, 15, 1, 1, 30],
        'Ю' => [18, 21, 21, 29, 21, 21, 18],
        'Я' => [15, 17, 17, 15, 5, 9, 17],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [15, 16, 16, 23, 17, 17, 15],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'N' => [17, 25, 25, 21, 19, 19, 17],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        ' ' => [0; 7],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '_' => [0, 0, 0, 0, 0, 0, 31],
        '.' => [0, 0, 0, 0, 0, 6, 6],
        ',' => [0, 0, 0, 0, 0, 6, 4],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        '<' => [1, 2, 4, 8, 4, 2, 1],
        '>' => [16, 8, 4, 2, 4, 8, 16],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '%' => [25, 25, 2, 4, 8, 19, 19],
        '°' => [14, 10, 14, 0, 0, 0, 0],
        _ => [14, 17, 1, 2, 4, 0, 4],
    }
}

pub fn text(c: &mut impl Canvas, label: &str, at: Vec2, s: f32, col: Color) {
    for (i, ch) in label.chars().enumerate() {
        let x = at.x + i as f32 * 6. * s;
        let upper = ch.to_uppercase().next().unwrap_or(ch);
        let short = if ch.is_lowercase() { 1. } else { 0. };
        let size = s * (7. - short) / 7.;
        let top = at.y + short * s;
        for (row, bits) in glyph(upper).into_iter().enumerate() {
            let y = (top + row as f32 * size).round();
            let h = (top + (row + 1) as f32 * size).round() - y;
            let mut start = None;
            for k in 0..=5 {
                if k < 5 && bits & (16 >> k) != 0 {
                    start.get_or_insert(k);
                } else if let Some(first) = start.take() {
                    let a = (x + first as f32 * s).round();
                    let b = (x + k as f32 * s).round();
                    c.rect(a, y, b - a, h, col);
                }
            }
        }
    }
}

pub fn centered(c: &mut impl Canvas, label: &str, center: Vec2, s: f32, col: Color) {
    text(
        c,
        label,
        center - vec2((label.chars().count() as f32 * 6. - 1.) * 0.5, 3.5) * s,
        s,
        col,
    );
}

pub fn logo(c: &mut impl Canvas, pos: Vec2, scale: f32) {
    let s = scale * 5.;
    let start = pos - vec2(23.5, 3.5) * s;
    for layer in (0..=2).rev() {
        for (i, ch) in "RUSTYFYX".chars().enumerate() {
            for (row, bits) in glyph(ch).into_iter().enumerate() {
                for k in 0..5 {
                    if bits & (16 >> k) == 0 {
                        continue;
                    }
                    let x = (start.x + (i * 6 + k) as f32 * s).round();
                    let y = (start.y + row as f32 * s).round();
                    let ink = Color::from_hex(0x261e28);
                    match layer {
                        2 => c.rect(
                            x - scale * 1.35,
                            y - scale * 1.35,
                            s + 2.7 * scale,
                            s + 6.5 * scale,
                            ink,
                        ),
                        1 => c.rect(
                            x,
                            y,
                            s,
                            s + 3.8 * scale,
                            Color::from_hex(if i < 5 { 0x906950 } else { 0x81384e }),
                        ),
                        _ => {
                            let rgb = if i < 5 {
                                [0xfff9df, 0xffefc8, 0xf2d295]
                            } else {
                                [0xffd0d5, 0xffa4b9, 0xed7694]
                            };
                            c.rect(x, y, s, s, Color::from_hex(rgb[row / 3]));
                            if row == 0 || glyph(ch)[row - 1] & (16 >> k) == 0 {
                                c.rect(x, y, s, scale, Color::from_hex(0xfff9e9));
                            }
                        }
                    }
                }
            }
        }
    }
}
