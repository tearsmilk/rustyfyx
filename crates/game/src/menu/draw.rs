use super::{
    Action::*,
    Game, Layout, PAGE_SIZE, Page,
    font::{self, centered, text},
};
use crate::hud::Canvas;
use macroquad::prelude::*;

pub fn printable(c: char) -> bool {
    font::supported(c) && (c.is_alphanumeric() || " .,-+_/()".contains(c))
}

fn box_fill(c: &mut impl Canvas, r: Rect, color: Color) {
    c.rect(r.x, r.y, r.w, r.h, color);
}
fn bevel(c: &mut impl Canvas, r: Rect, s: f32, focus: bool, primary: bool) {
    let rgb = Color::from_hex;
    let [base, highlight, shade] = if primary {
        if focus {
            [0x4e8d56, 0x88be6e, 0x305037]
        } else {
            [0x386749, 0x689863, 0x243b2b]
        }
    } else if focus {
        [0x766050, 0xab9170, 0x463635]
    } else {
        [0x45424a, 0x706b6d, 0x292733]
    };
    let Rect { x, y, w, h } = r;
    c.rect(x - s, y - s, w + 2. * s, h + 3. * s, rgb(0x1d1922));
    c.rect(x, y, w, h, rgb(shade));
    c.rect(x, y, w - s, h - 2. * s, rgb(highlight));
    c.rect(x + s, y + s, w - 2. * s, h - 3. * s, rgb(base));
    if focus {
        c.border(x - s, y - s, w + 2. * s, h + 2. * s, s, rgb(0xffe6a5));
    }
}

fn heading(c: &mut impl Canvas, l: &Layout, title: &str, y: f32) {
    let pos = l.point(180., y);
    centered(
        c,
        title,
        pos + vec2(0., 2. * l.scale),
        l.scale * 1.65,
        Color::from_hex(0x191320),
    );
    centered(c, title, pos, l.scale * 1.65, Color::from_hex(0xffedcc));
}

pub fn screen(c: &mut impl Canvas, game: &Game, viewport: Vec2) -> bool {
    let menu = &game.menu;
    let page = menu.page;
    if page == Page::Playing {
        return false;
    }
    let l = Layout::new(viewport);
    let s = l.scale;
    let rgb = Color::from_hex;
    let cream = rgb(0xfff5dc);
    let gold = rgb(0xffda8b);
    let dark = rgb(0x1c1924);
    let title = page == Page::Title;
    c.rect(
        0.,
        0.,
        viewport.x,
        viewport.y,
        Color::new(0.055, 0.06, 0.11, if title { 0.24 } else { 0.64 }),
    );
    if title {
        font::logo(c, l.point(180., 54.), s);
        let y = viewport.y - 13. * s;
        let version = format!(
            "V{}   /   {}",
            env!("CARGO_PKG_VERSION"),
            game.graphics.active.label()
        );
        text(c, &version, vec2(8. * s, y + s), s * 0.86, dark);
        text(c, &version, vec2(8. * s, y), s * 0.86, cream);
    } else {
        let r = if page == Page::Pause {
            l.rect(74., 31., 212., 153.)
        } else {
            l.rect(36., 12., 288., 216.)
        };
        box_fill(c, r, Color::new(0.08, 0.072, 0.093, 0.84));
        c.border(r.x, r.y, r.w, r.h, s, rgb(0x9b8160));
        match page {
            Page::Pause => {
                heading(c, &l, "ПАУЗА", 45.);
                if let Some(world) = &menu.current {
                    centered(c, &world.name, l.point(180., 61.), s * 1.1, cream);
                    centered(
                        c,
                        &format!("СИД   {}", world.seed),
                        l.point(180., 73.),
                        s * 0.9,
                        gold,
                    );
                }
            }
            Page::Worlds => {
                heading(c, &l, "МОИ МИРЫ", 28.);
                let pages = menu.entries.len().div_ceil(PAGE_SIZE);
                centered(
                    c,
                    &format!("{} / {}", menu.first / PAGE_SIZE + 1, pages),
                    l.point(180., 182.),
                    s,
                    cream,
                );
            }
            Page::Create => {
                heading(c, &l, "НОВЫЙ МИР", 31.);
                text(c, "НАЗВАНИЕ", l.point(55., 50.), s, cream);
                text(c, "СИД МИРА", l.point(55., 95.), s, cream);
                let caption = if let Some(seed) = crate::worlds::parse_seed(&menu.seed) {
                    format!("СИД   {seed}")
                } else {
                    "ПУСТОЕ ПОЛЕ   /   СЛУЧАЙНЫЙ СИД".into()
                };
                text(c, &caption, l.point(55., 137.), s * 0.93, gold);
            }
            Page::Settings => {
                heading(c, &l, "НАСТРОЙКИ", 28.);
                centered(
                    c,
                    "СМЕНА API ПОСЛЕ ПЕРЕЗАПУСКА",
                    l.point(180., 184.),
                    s * 0.9,
                    gold,
                );
            }
            _ => {}
        }
    }

    for (i, (a, r)) in menu.widgets(&l).into_iter().enumerate() {
        let active = menu.focus == i;
        let center = r.center();
        if matches!(a, Name | Seed) {
            box_fill(c, r, rgb(0x18161e));
            c.border(
                r.x,
                r.y,
                r.w,
                r.h,
                s,
                if active { gold } else { rgb(0x8b8178) },
            );
            let (field, hint) = if a == Name {
                (&menu.name, "Новый мир")
            } else {
                (&menu.seed, "Число или текст")
            };
            let start = vec2(r.x + 7. * s, center.y - 4. * s);
            if field.is_empty() {
                text(c, hint, start, s * 1.15, rgb(0x98939c));
            } else {
                text(c, field, start, s * 1.15, cream);
            }
            if active && menu.clock.fract() < 0.65 {
                c.rect(
                    start.x + field.chars().count() as f32 * 6. * s * 1.15,
                    start.y - s,
                    s,
                    10. * s,
                    gold,
                );
            }
            continue;
        }
        let primary = matches!(a, Browse | Create | Resume) || (a == New && page == Page::Worlds);
        bevel(c, r, s, active, primary);
        if let Open(idx) = a {
            let entry = &menu.entries[idx];
            let icon = if entry.flat {
                crate::terrain::GRASS
            } else {
                crate::terrain::BLOOM
            };
            crate::hud::item(c, game, icon, vec2(r.x + 15. * s, center.y), 12. * s, false);
            text(
                c,
                &entry.name,
                vec2(r.x + 31. * s, r.y + 5. * s),
                1.18 * s,
                cream,
            );
            let line = format!(
                "{}   /   {}",
                if entry.flat {
                    "ПЛОСКИЙ"
                } else {
                    "ДОЛИНА"
                },
                entry.seed
            );
            text(c, &line, vec2(r.x + 31. * s, r.y + 17. * s), s * 0.92, gold);
            centered(c, ">", vec2(r.x + r.w - 10. * s, center.y), s * 1.15, cream);
            continue;
        }
        let options = menu.options;
        let toggle = |v| if v { "ВКЛ" } else { "ВЫКЛ" };
        let label = match a {
            Browse => "МОИ МИРЫ".into(),
            New => "СОЗДАТЬ МИР".into(),
            Settings => "НАСТРОЙКИ".into(),
            Quit => "ВЫХОД".into(),
            Resume => "ПРОДОЛЖИТЬ".into(),
            Leave => "СОХРАНИТЬ И ВЫЙТИ".into(),
            Back => if page == Page::Settings {
                "ГОТОВО"
            } else {
                "НАЗАД"
            }
            .into(),
            Prev => "<".into(),
            Next => ">".into(),
            Kind => if menu.flat {
                "МИР   /   ПЛОСКИЙ"
            } else {
                "МИР   /   ДОЛИНА"
            }
            .into(),
            Create => "СОЗДАТЬ".into(),
            Fov => format!("УГОЛ ОБЗОРА   {}°", options.fov),
            Sensitivity => format!("ЧУВСТВИТЕЛЬНОСТЬ   {}%", options.sensitivity),
            Invert => format!("ИНВЕРСИЯ Y   {}", toggle(options.invert)),
            Bob => format!("КАЧАНИЕ РУКИ   {}", toggle(options.bob)),
            Api => {
                let mode = match game.graphics.selected {
                    crate::graphics::Api::Auto => "Авто",
                    mode => mode.label(),
                };
                format!("ГРАФИКА   {mode}")
            }
            Name | Seed | Open(_) => unreachable!(),
        };
        if matches!(a, Fov | Sensitivity | Api | Kind) {
            centered(c, "<", vec2(r.x + 11. * s, center.y), s, gold);
            centered(c, ">", vec2(r.x + r.w - 11. * s, center.y), s, gold);
        }
        let scale = if title {
            1.35
        } else if matches!(a, Prev | Next) {
            1.
        } else {
            1.2
        };
        centered(c, &label, center + vec2(0., s * 0.6), s * scale, dark);
        centered(
            c,
            &label,
            center - vec2(0., s * 0.6),
            s * scale,
            if active { cream } else { rgb(0xe4e1d9) },
        );
    }
    if !menu.error.is_empty() {
        box_fill(c, l.rect(40., 225., 280., 14.), rgb(0x502330));
        centered(c, menu.error, l.point(180., 232.), s, cream);
    }
    true
}
