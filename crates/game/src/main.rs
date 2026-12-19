mod hud;
mod player;
mod render;
mod terrain;

use macroquad::prelude::*;
use player::Player;
use render::{Scene, relative};
use rustyfyx_client::ClientWorld;
use rustyfyx_world::{ChunkKey, View};
use terrain::{Landscape, PALETTE};

fn window() -> macroquad::conf::Conf {
    macroquad::conf::Conf {
        miniquad_conf: Conf {
            window_title: "Rustyfyx  /  Blossom Valley".into(),
            window_width: 1152,
            window_height: 720,
            ..Default::default()
        },
        draw_call_vertex_capacity: 18000,
        draw_call_index_capacity: 27000,
        ..Default::default()
    }
}

fn axis(a: KeyCode, b: KeyCode) -> f32 {
    f32::from(u8::from(is_key_down(a))) - f32::from(u8::from(is_key_down(b)))
}

#[macroquad::main(window)]
async fn main() {
    let mut store = Landscape::new("worlds/blossom-v1");
    let spawn = Player::spawn(store.height(8, 15));
    let mut player = spawn;
    let mut scene = Scene::new(spawn.base);
    let mut client = ClientWorld::default();
    let mut locked = false;
    let mut help = false;
    let mut slot = 0;
    let mut failed = false;
    let mut mouse: Vec2 = mouse_position().into();
    let mut previous = None;
    let mut spawning = true;
    prevent_quit();
    loop {
        if is_quit_requested() {
            if let Err(e) = client.flush(&mut store) {
                error!("{e}");
            }
            break;
        }
        let dt = get_frame_time().clamp(0., 0.08);
        let now: Vec2 = mouse_position().into();
        let click = is_mouse_button_pressed(MouseButton::Left);
        let edit = locked;
        if is_key_pressed(KeyCode::Escape) {
            set_cursor_grab(false);
            show_mouse(true);
            locked = false;
        } else if !locked && click {
            set_cursor_grab(true);
            show_mouse(false);
            locked = true;
        } else if locked {
            let d = now - mouse;
            player.yaw += d.x * 0.0026;
            player.pitch -= d.y * 0.0026;
        }
        mouse = now;
        if is_key_pressed(KeyCode::H) {
            help = !help;
        }
        if is_key_pressed(KeyCode::F) {
            player.flying = !player.flying;
        }
        player.yaw += axis(KeyCode::Right, KeyCode::Left) * dt * 1.9;
        player.pitch =
            (player.pitch + axis(KeyCode::Up, KeyCode::Down) * dt * 1.6).clamp(-1.54, 1.54);
        if is_key_pressed(KeyCode::R) {
            player = spawn;
            spawning = true;
        }
        let keys = [
            KeyCode::Key1,
            KeyCode::Key2,
            KeyCode::Key3,
            KeyCode::Key4,
            KeyCode::Key5,
            KeyCode::Key6,
        ];
        if let Some(i) = keys.into_iter().position(is_key_pressed) {
            slot = i;
        }
        let wheel = mouse_wheel().1;
        if wheel != 0. {
            slot = (slot as i32 - wheel.signum() as i32).rem_euclid(PALETTE.len() as i32) as usize;
        }
        let mut step = player;
        if previous.is_some() && !spawning {
            let input = vec3(
                axis(KeyCode::D, KeyCode::A),
                axis(KeyCode::Space, KeyCode::Q),
                axis(KeyCode::W, KeyCode::S),
            );
            step.advance(client.world(), input, dt, is_key_down(KeyCode::LeftShift));
        }
        let center = ChunkKey::of(step.base);
        if previous != Some(center) {
            if let Err(e) = client.move_to(View::new(center, [4, 4, 4]), &mut store) {
                error!("Loading world: {e}");
                failed = true;
                if previous.is_none() || spawning {
                    clear_background(BLACK);
                    draw_text(
                        "Could not load the world. Check the save data.",
                        25.,
                        50.,
                        24.,
                        WHITE,
                    );
                    next_frame().await;
                    continue;
                }
            } else {
                scene.sync(client.world(), center);
                previous = Some(center);
                player = step;
            }
        } else {
            player = step;
        }
        if spawning {
            spawning = !player.clear_spawn(client.world());
            if previous != Some(ChunkKey::of(player.base)) {
                next_frame().await;
                continue;
            }
        }
        let mut target = player.target(client.world());
        if let Some((hit, last)) = target.filter(|_| locked && edit) {
            let change = if click {
                Some((hit, 0))
            } else if is_mouse_button_pressed(MouseButton::Right) {
                last.filter(|&p| !player.overlaps(p))
                    .map(|p| (p, PALETTE[slot]))
            } else {
                None
            };
            if let Some((p, state)) = change {
                client.edit(p, state);
                failed = client.flush(&mut store).is_err();
                scene.changed(p);
                scene.sync(client.world(), ChunkKey::of(player.base));
                target = player.target(client.world());
            }
        }
        let eye = relative(player.base, scene.anchor) + player.sub;
        scene.draw(eye, player.direction(), player.yaw, player.pitch);
        if let Some((p, _)) = target {
            draw_cube_wires(
                relative(p, scene.anchor) + Vec3::splat(0.5),
                Vec3::splat(1.007),
                Color::from_hex(0x282834),
            );
        }
        set_default_camera();
        hud::draw(&player, slot, locked, help, failed);
        next_frame().await;
    }
}
