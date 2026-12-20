use crate::{lighting::Lighting, models::Models, terrain::*};
use macroquad::prelude::*;
use rustyfyx_world::{ChunkKey, Position, VOLUME, View, World};
use std::collections::BTreeMap;

pub const FOV: f32 = 1.12;
const SKY: &str = r#"#version 100
attribute vec3 position;
uniform mat4 Model;
uniform mat4 Projection;
varying highp vec2 screen;
void main(){
    gl_Position=Projection*Model*vec4(position,1.);
    screen=gl_Position.xy;
}"#;
const VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec4 Eye;
varying highp vec3 relative;
varying highp vec2 uv;
varying lowp vec4 tint;
varying highp vec4 info;
void main(){
    gl_Position=Projection*Model*vec4(position,1.);
    relative=position-Eye.xyz;
    tint=color0/255.;
    info=normal;
    uv=texcoord;
}"#;

pub fn swatch(kind: u32) -> Color {
    Color::from_hex(match kind {
        GRASS => 0x96c756,
        STONE => 0x96939e,
        PLANKS | SLAB | SLAB_TOP | SLAB_DOUBLE => 0xc3975f,
        TABLE => 0xb37544,
        GLOWSTONE => 0xffce65,
        COBBLE | STONE_BRICKS => 0x929498,
        BRICKS => 0xaf5642,
        BOOKSHELF => 0x94613c,
        IRON_BLOCK => 0xd7dfe3,
        GOLD_BLOCK => 0xffce32,
        WOOD | LOG_X | LOG_Z => 0x8c5141,
        BLOOM => 0xff95bc,
        LEAF => 0x328565,
        SAND => 0xf2d098,
        WATER => 0x32b8c5,
        EARTH => 0x9d6949,
        SNOW => 0xf6f5ff,
        _ => 0xbd94df,
    })
}
pub fn tint(c: Color, v: f32) -> Color {
    Color::new((c.r * v).min(1.), (c.g * v).min(1.), (c.b * v).min(1.), 1.)
}
pub fn relative(p: Position, origin: Position) -> Vec3 {
    Vec3::from_array(std::array::from_fn(|i| {
        (i128::from(p[i]) - i128::from(origin[i])) as f32
    }))
}

fn adjacent(p: Position, dir: IVec3) -> Option<Position> {
    Some([
        p[0].checked_add(i64::from(dir.x))?,
        p[1].checked_add(i64::from(dir.y))?,
        p[2].checked_add(i64::from(dir.z))?,
    ])
}

fn covered(models: &Models, w: &World, p: Position, id: u32, dir: IVec3) -> bool {
    let Some(next) = adjacent(p, dir) else {
        return false;
    };
    let other = w.state(next);
    if models.opaque(other) {
        return true;
    }
    match other {
        SLAB => dir.y == 1 || (dir.y == 0 && id == SLAB),
        SLAB_TOP => dir.y == -1 || (dir.y == 0 && id == SLAB_TOP),
        _ => false,
    }
}

fn mesh(
    world: &World,
    key: ChunkKey,
    anchor: Position,
    models: &Models,
    sealed: &mut BTreeMap<ChunkKey, bool>,
    lights: &Lighting,
) -> Vec<Mesh> {
    let Some(c) = world.chunk(key) else {
        return vec![];
    };
    // Occupied slabs need not seal a section. Cache the shape check for neighbors.
    let mut full = |k| {
        *sealed.entry(k).or_insert_with(|| {
            world.chunk(k).is_some_and(|chunk| {
                chunk.occupied() == VOLUME && chunk.states().all(|id| models.opaque(id))
            })
        })
    };
    if full(key)
        && crate::models::DIRS.iter().all(|&d| {
            adjacent(key.xyz(), d)
                .and_then(ChunkKey::new)
                .is_some_and(&mut full)
        })
    {
        return vec![];
    }
    let mut list = Vec::new();
    let empty = || Mesh {
        vertices: vec![],
        indices: vec![],
        texture: None,
    };
    let mut batch = empty();
    for p in c.voxels() {
        let id = world.state(p);
        for face in models.faces(id, p) {
            if face
                .cull
                .is_some_and(|dir| covered(models, world, p, id, dir))
            {
                continue;
            }
            if batch.vertices.len() >= 16000 {
                list.push(batch);
                batch = empty();
            }
            let n = face.normal.as_vec3();
            let seed = hash(p[0] ^ p[1].wrapping_mul(17), p[2]) as f32 / u32::MAX as f32;
            let daylight = if !face.shade {
                1.
            } else if n.y > 0.5 {
                1.05
            } else if n.y < -0.5 {
                0.51
            } else if n.x > 0.5 {
                0.7
            } else if n.x < -0.5 {
                0.96
            } else {
                0.81
            };
            let mut shade = daylight * (0.91 + seed * 0.15);
            if id == WATER {
                shade = daylight * (0.94 + seed * 0.07);
            }
            // Sample the free space on the visible side of the face. The inner
            // horizontal surface of a slab lies in its own cell.
            let inside = (id == SLAB && n.y > 0.) || (id == SLAB_TOP && n.y < 0.);
            let normal = if inside { IVec3::ZERO } else { face.normal };
            let sample = |delta: IVec3| adjacent(p, delta).map_or([0, 0], |q| lights.sample(q));
            let center = sample(normal);
            let base = batch.vertices.len() as u16;
            for (j, local) in face.points.into_iter().enumerate() {
                let axis = if n.x != 0. {
                    0
                } else if n.y != 0. {
                    1
                } else {
                    2
                };
                let mut a = [0; 3];
                a[axis] = n[axis] as i64;
                let mut b = a;
                let mut both = a;
                let u = (axis + 1) % 3;
                let v = (axis + 2) % 3;
                a[u] = if local[u] < 0.5 { -1 } else { 1 };
                b[v] = if local[v] < 0.5 { -1 } else { 1 };
                both[u] = a[u];
                both[v] = b[v];
                let offset =
                    |d: Position| IVec3::from_array(d.map(|x| x as i32)) - face.normal + normal;
                let neighbor =
                    |d: IVec3| adjacent(p, d).is_some_and(|q| models.opaque(world.state(q)));
                let (a, b, both) = (offset(a), offset(b), offset(both));
                let (side_a, side_b) = (neighbor(a), neighbor(b));
                let diagonal = side_a && side_b || neighbor(both);
                let mut sum = vec2(center[0] as f32, center[1] as f32);
                let mut count = 1.;
                for (d, blocked) in [(a, side_a), (b, side_b), (both, diagonal)] {
                    if !blocked {
                        let [sky, block] = sample(d);
                        sum += vec2(sky as f32, block as f32);
                        count += 1.;
                    }
                }
                let levels = sum / (count * 15.);
                let occlusion = if id == WATER {
                    0
                } else {
                    u8::from(side_a) + u8::from(side_b) + u8::from(diagonal)
                };
                let light = if id == GLOWSTONE {
                    1.
                } else {
                    shade * (1. - 0.105 * f32::from(occlusion))
                };
                let point = relative(p, anchor) + local;
                let mut vert = Vertex::new2(point, face.uv[j], tint(swatch(id), light));
                // RGB is the procedural fallback. Alpha carries the directional
                // shade for textured faces. The remaining fields are shared GLSL inputs.
                vert.color[3] = (light * 204.).round().clamp(0., 255.) as u8;
                let packed = (id.min(31) + 32 * face.slot) as f32;
                let grain = seed + if n.y > 0.5 { 2. } else { 0. };
                vert.normal = vec4(packed, grain, levels.x, levels.y);
                batch.vertices.push(vert);
            }
            batch
                .indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    if !batch.indices.is_empty() {
        list.push(batch);
    }
    list
}

pub struct Scene {
    pub models: Models,
    pub light: Option<Lighting>,
    pub day: f32,
    pub fov: f32,
    pub anchor: Position,
    pub meshes: BTreeMap<ChunkKey, Batch>,
    revision: u64,
}
pub struct Batch {
    pub parts: Vec<Mesh>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub revision: u64,
}
pub struct Gl {
    sky: Material,
    land: Material,
    // Miniquad stores the raw handle. Keep the texture alive with the material.
    pub atlas: Texture2D,
}
impl Gl {
    pub fn new(pixels: &crate::assets::Atlas) -> Self {
        let material = |vertex, fragment, name, depth| {
            load_material(
                ShaderSource::Glsl { vertex, fragment },
                MaterialParams {
                    pipeline_params: PipelineParams {
                        depth_write: depth,
                        depth_test: if depth {
                            Comparison::LessOrEqual
                        } else {
                            Comparison::Always
                        },
                        ..Default::default()
                    },
                    textures: if depth {
                        vec!["BlockAtlas".to_owned()]
                    } else {
                        vec![]
                    },
                    uniforms: vec![
                        UniformDesc::new(name, UniformType::Float4),
                        UniformDesc::new("Sun", UniformType::Float4),
                    ],
                },
            )
            .expect("GL shader compilation")
        };

        let texture = Texture2D::from_rgba8(
            crate::assets::WIDTH as u16,
            crate::assets::HEIGHT as u16,
            &pixels.rgba,
        );
        texture.set_filter(FilterMode::Nearest);
        let gl = Self {
            atlas: texture,
            sky: material(
                SKY,
                concat!(
                    r#"#version 100
precision highp float;
varying highp vec2 screen;
uniform vec4 Look;
uniform vec4 Sun;
#define Daylight Sun.x
#define out_color gl_FragColor
"#,
                    include_str!("sky.frag")
                ),
                "Look",
                false,
            ),
            land: material(
                VERT,
                concat!(
                    r#"#version 100
precision highp float;
varying highp vec2 uv;
varying highp vec3 relative;
varying lowp vec4 tint;
varying highp vec4 info;
uniform vec4 Eye;
uniform vec4 Sun;
#define Daylight Sun.x
uniform sampler2D BlockAtlas;
vec4 sampleBlock(vec2 p){return texture2D(BlockAtlas,p);}
#define out_color gl_FragColor
"#,
                    include_str!("terrain.frag")
                ),
                "Eye",
                true,
            ),
        };
        gl.land.set_texture("BlockAtlas", gl.atlas.clone());
        gl
    }
}
impl Scene {
    pub fn new(anchor: Position, models: Models) -> Self {
        Self {
            anchor,
            models,
            light: None,
            day: 1.,
            fov: FOV,
            meshes: BTreeMap::new(),
            revision: 0,
        }
    }
    pub fn sync(&mut self, world: &World, center: ChunkKey) {
        if relative(center.origin(), self.anchor).abs().max_element() > 512. {
            self.anchor = center.origin();
            self.meshes.clear();
        }
        let visible = View::new(center, [3, 3, 3]);
        self.meshes.retain(|k, _| visible.contains(*k));
        if self.light.as_ref().is_none_or(|old| old.center != center) {
            let next = Lighting::new(world, center);
            if let Some(old) = &self.light {
                self.meshes.retain(|&key, _| next.matches_section(old, key));
            }
            self.light = Some(next);
        }
        let lights = self.light.as_ref().unwrap();
        let mut sealed = BTreeMap::new();
        for key in visible.keys() {
            if world.chunk(key).is_some() {
                self.meshes.entry(key).or_insert_with(|| {
                    self.revision += 1;
                    Batch {
                        parts: mesh(world, key, self.anchor, &self.models, &mut sealed, lights),
                        revision: self.revision,
                    }
                });
            }
        }
    }
    pub fn changed(&mut self, p: Position, state: u32) {
        let (min, max) = self.light.as_mut().map_or((p, p), |l| l.edit(p, state));
        // Corner lighting and face culling also touch the one-cell halo.
        let lo = ChunkKey::of(min.map(|x| x.saturating_sub(1))).xyz();
        let hi = ChunkKey::of(max.map(|x| x.saturating_add(1))).xyz();
        self.meshes
            .retain(|k, _| (0..3).any(|i| !(lo[i]..=hi[i]).contains(&k.xyz()[i])));
    }
    pub fn visible(
        &self,
        eye: Vec3,
        dir: Vec3,
        aspect: f32,
    ) -> impl Iterator<Item = (ChunkKey, &Batch)> {
        let frustum = crate::frustum::Frustum::new(dir, aspect, self.fov);
        self.meshes.iter().filter_map(move |(k, batch)| {
            let min = relative(k.origin(), self.anchor) - eye;
            let center = min + Vec3::splat(8.);
            (center.length_squared() <= 70. * 70. && frustum.visible(min, min + Vec3::splat(16.)))
                .then_some((*k, batch))
        })
    }
}
impl Gl {
    pub fn draw(&self, scene: &Scene, eye: Vec3, dir: Vec3, yaw: f32, pitch: f32) {
        clear_background(SKYBLUE);
        let sun = vec4(scene.day, 0., 0., 0.);
        self.sky.set_uniform("Sun", sun);
        self.land.set_uniform("Sun", sun);
        let aspect = screen_width() / screen_height().max(1.);
        self.sky
            .set_uniform("Look", vec4(yaw, pitch, aspect, (scene.fov * 0.5).tan()));
        gl_use_material(&self.sky);
        draw_rectangle(0., 0., screen_width(), screen_height(), WHITE);
        gl_use_default_material();
        set_camera(&Camera3D {
            position: eye,
            target: eye + dir,
            up: Vec3::Y,
            fovy: scene.fov,
            z_near: 0.035,
            z_far: 130.,
            ..Default::default()
        });
        self.land
            .set_uniform("Eye", eye.extend((get_time() % 3600.) as f32));
        gl_use_material(&self.land);
        for (_, batch) in scene.visible(eye, dir, aspect) {
            for part in &batch.parts {
                draw_mesh(part);
            }
        }
        gl_use_default_material();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slab_at_chunk_seam_preserves_visible_half() {
        let mut w = World::default();
        let models = Models::default();
        let p = [-1, 1i64 << 56, 16];
        let q = [0, p[1], 16];
        w.set_state(p, STONE);
        w.set_state(q, SLAB);
        assert!(!covered(&models, &w, p, STONE, IVec3::X));
        assert!(covered(&models, &w, q, SLAB, IVec3::NEG_X));
        w.set_state(p, SLAB);
        assert!(covered(&models, &w, p, SLAB, IVec3::X));
        let lights = Lighting::new(&w, ChunkKey::of(q));
        let parts = mesh(
            &w,
            ChunkKey::of(q),
            p,
            &models,
            &mut BTreeMap::new(),
            &lights,
        );
        assert_eq!(parts[0].indices.len(), 30);
        assert!(parts[0].vertices.iter().all(|v| v.position.y <= 0.5));
        assert!(parts[0].vertices.iter().any(|v| v.position.y == 0.5));
        w.set_state(p, SLAB_TOP);
        assert!(!covered(&models, &w, p, SLAB_TOP, IVec3::X));
    }
}
