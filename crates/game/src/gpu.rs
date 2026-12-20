//! Native Vulkan and Metal. Geometry and GLSL material functions are shared with GL.
use crate::{
    Game,
    graphics::Api,
    hud::{self, Canvas},
    render::FOV,
};
use font8x8::UnicodeFonts;
use macroquad::prelude::{Color, Mat4, Mesh, Vec2, Vec3};
use std::{collections::HashMap, sync::Arc};
use wgpu::{
    self as w,
    util::{BufferInitDescriptor, DeviceExt},
};
use winit::{dpi::PhysicalSize, window::Window};

const FRAME: &str = "#version 450
layout(set=0,binding=0,std140) uniform Frame {
    mat4 clip; vec4 Eye; vec4 Look; vec4 target; vec4 viewport;
};
layout(location=0) out vec4 out_color;
#define Daylight viewport.z
";
const SKY: &str = concat!(
    "layout(location=0) centroid in vec2 screen;\n",
    include_str!("sky.frag")
);
const LAND: &str = concat!(
    "layout(location=0) centroid in vec2 uv;
layout(location=1) centroid in vec3 relative;
layout(location=2) centroid in vec4 tint;
layout(location=3) centroid in vec4 info;
layout(set=0,binding=1) uniform texture2D BlockAtlas;
layout(set=0,binding=2) uniform sampler BlockFilter;
vec4 sampleBlock(vec2 p){return texture(sampler2D(BlockAtlas,BlockFilter),p);}
",
    include_str!("terrain.frag")
);
const VERTEX: &str = include_str!("scene.wgsl");
const DEPTH: w::TextureFormat = w::TextureFormat::Depth32Float;

struct Pipelines {
    sky: w::RenderPipeline,
    terrain: w::RenderPipeline,
    selection: w::RenderPipeline,
    hud: w::RenderPipeline,
    frame: w::Buffer,
    group: w::BindGroup,
}

impl Pipelines {
    fn new(
        device: &w::Device,
        queue: &w::Queue,
        format: w::TextureFormat,
        atlas: &crate::assets::Atlas,
    ) -> Self {
        let side = u32::from(atlas.side);
        let texture = device.create_texture_with_data(
            queue,
            &w::TextureDescriptor {
                label: Some("Block atlas"),
                size: w::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: w::TextureDimension::D2,
                format: w::TextureFormat::Rgba8Unorm,
                usage: w::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            w::util::TextureDataOrder::LayerMajor,
            &atlas.rgba,
        );
        let view = texture.create_view(&Default::default());
        let filter = device.create_sampler(&w::SamplerDescriptor::default());
        let frame = device.create_buffer(&w::BufferDescriptor {
            label: Some("Camera and viewport"),
            size: 128,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("Frame"),
            entries: &[
                w::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: w::ShaderStages::VERTEX_FRAGMENT,
                    ty: w::BindingType::Buffer {
                        ty: w::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                w::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: w::ShaderStages::FRAGMENT,
                    ty: w::BindingType::Texture {
                        sample_type: w::TextureSampleType::Float { filterable: true },
                        view_dimension: w::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                w::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: w::ShaderStages::FRAGMENT,
                    ty: w::BindingType::Sampler(w::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let group = device.create_bind_group(&w::BindGroupDescriptor {
            label: Some("Frame"),
            layout: &bindings,
            entries: &[
                w::BindGroupEntry {
                    binding: 0,
                    resource: frame.as_entire_binding(),
                },
                w::BindGroupEntry {
                    binding: 1,
                    resource: w::BindingResource::TextureView(&view),
                },
                w::BindGroupEntry {
                    binding: 2,
                    resource: w::BindingResource::Sampler(&filter),
                },
            ],
        });
        let layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor {
            label: Some("Shared layout"),
            bind_group_layouts: &[&bindings],
            push_constant_ranges: &[],
        });
        let vertex = device.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Scene"),
            source: w::ShaderSource::Wgsl(VERTEX.into()),
        });
        let fragment = |src: &str| {
            device.create_shader_module(w::ShaderModuleDescriptor {
                label: Some("GL material"),
                source: w::ShaderSource::Glsl {
                    shader: format!("{FRAME}{src}").into(),
                    stage: w::naga::ShaderStage::Fragment,
                    defines: &[],
                },
            })
        };
        let pipeline = |name: &str,
                        fs: &w::ShaderModule,
                        buffers: &[w::VertexBufferLayout],
                        test,
                        write,
                        lines| {
            device.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&layout),
                vertex: w::VertexState {
                    module: &vertex,
                    entry_point: Some(name),
                    buffers,
                    compilation_options: Default::default(),
                },
                fragment: Some(w::FragmentState {
                    module: fs,
                    entry_point: Some(if name == "hud" || lines {
                        "solid"
                    } else {
                        "main"
                    }),
                    compilation_options: Default::default(),
                    targets: &[Some(w::ColorTargetState {
                        format,
                        blend: (name == "hud").then_some(w::BlendState::ALPHA_BLENDING),
                        write_mask: w::ColorWrites::ALL,
                    })],
                }),
                primitive: w::PrimitiveState {
                    topology: if lines {
                        w::PrimitiveTopology::LineList
                    } else {
                        w::PrimitiveTopology::TriangleList
                    },
                    ..Default::default()
                },
                depth_stencil: Some(w::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: write,
                    depth_compare: if test {
                        w::CompareFunction::LessEqual
                    } else {
                        w::CompareFunction::Always
                    },
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let terrain_layout = w::VertexBufferLayout {
            array_stride: 52,
            step_mode: w::VertexStepMode::Vertex,
            attributes: &w::vertex_attr_array![0=>Float32x3,1=>Float32x2,2=>Float32x4,3=>Float32x4],
        };
        let ui_layout = w::VertexBufferLayout {
            array_stride: 32,
            step_mode: w::VertexStepMode::Vertex,
            attributes: &w::vertex_attr_array![0=>Float32x2,1=>Float32x4,2=>Float32x2],
        };
        Self {
            sky: pipeline("sky", &fragment(SKY), &[], false, false, false),
            terrain: pipeline(
                "terrain",
                &fragment(LAND),
                &[terrain_layout],
                true,
                true,
                false,
            ),
            selection: pipeline("selection", &vertex, &[], true, false, true),
            hud: pipeline("hud", &vertex, &[ui_layout], false, false, false),
            group,
            frame,
        }
    }
}

struct Geometry {
    vertices: w::Buffer,
    indices: w::Buffer,
    count: u32,
}
impl Geometry {
    fn upload(device: &w::Device, mesh: &Mesh) -> Self {
        let mut data = Vec::with_capacity(mesh.vertices.len() * 13);
        for v in &mesh.vertices {
            data.extend(v.position.to_array());
            data.extend(v.uv.to_array());
            data.extend(v.color.iter().map(|&c| f32::from(c) / 255.));
            data.extend(v.normal.to_array());
        }
        let vertices = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("Chunk vertices"),
            contents: bytemuck::cast_slice(&data),
            usage: w::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("Chunk indices"),
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: w::BufferUsages::INDEX,
        });
        Self {
            vertices,
            indices,
            count: mesh.indices.len() as u32,
        }
    }
}

#[derive(Default)]
struct Overlay(Vec<[f32; 8]>);
impl Canvas for Overlay {
    fn tile(&mut self, points: [Vec2; 4], uv: [Vec2; 4], light: f32) {
        self.0.extend([0, 1, 2, 0, 2, 3].map(|i| {
            [
                points[i].x,
                points[i].y,
                light,
                light,
                light,
                1.,
                uv[i].x,
                uv[i].y,
            ]
        }));
    }
    fn triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, col: Color) {
        self.0
            .extend([a, b, c].map(|p| [p.x, p.y, col.r, col.g, col.b, col.a, -1., -1.]));
    }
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
}

pub struct Gpu {
    surface: w::Surface<'static>,
    device: w::Device,
    queue: w::Queue,
    config: w::SurfaceConfiguration,
    depth: w::TextureView,
    passes: Pipelines,
    cache: HashMap<u64, Vec<Geometry>>,
    overlay: Overlay,
    ui_buffer: w::Buffer,
}
impl Gpu {
    pub async fn new(
        window: Arc<Window>,
        api: Api,
        atlas: &crate::assets::Atlas,
    ) -> Result<Self, String> {
        let size = window.inner_size();
        let backends = match api {
            Api::Metal => w::Backends::METAL,
            Api::Vulkan => w::Backends::VULKAN,
            _ => return Err("Expected Vulkan or Metal".into()),
        };
        let instance = w::Instance::new(&w::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let surface = instance.create_surface(window).map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&w::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                power_preference: w::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
            })
            .await
            .map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        eprintln!(
            "Rustyfyx / {:?} / {} / {:?}",
            info.backend, info.name, info.device_type
        );
        let (device, queue) = adapter
            .request_device(&w::DeviceDescriptor {
                required_limits: w::Limits::downlevel_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("Unsupported surface")?;
        // The GL material functions already return display-encoded RGB.
        config.format = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|f| {
                matches!(
                    f,
                    w::TextureFormat::Bgra8Unorm | w::TextureFormat::Rgba8Unorm
                )
            })
            .ok_or("No 8-bit UNORM presentation format")?;
        device.push_error_scope(w::ErrorFilter::Validation);
        surface.configure(&device, &config);
        let depth = Self::depth(&device, &config);
        let passes = Pipelines::new(&device, &queue, config.format, atlas);
        if let Some(e) = device.pop_error_scope().await {
            return Err(e.to_string());
        }
        let ui_buffer = Self::ui_buffer(&device, 65536);
        Ok(Self {
            surface,
            device,
            queue,
            config,
            depth,
            passes,
            cache: HashMap::new(),
            overlay: Overlay::default(),
            ui_buffer,
        })
    }
    fn ui_buffer(device: &w::Device, size: u64) -> w::Buffer {
        device.create_buffer(&w::BufferDescriptor {
            label: Some("HUD"),
            size,
            usage: w::BufferUsages::VERTEX | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }
    fn depth(device: &w::Device, config: &w::SurfaceConfiguration) -> w::TextureView {
        device
            .create_texture(&w::TextureDescriptor {
                label: Some("Depth"),
                size: w::Extent3d {
                    width: config.width,
                    height: config.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: w::TextureDimension::D2,
                format: DEPTH,
                usage: w::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    }
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
        self.depth = Self::depth(&self.device, &self.config);
    }
    pub fn draw(&mut self, game: &Game, seconds: f32, fps: i32) -> Result<(), w::SurfaceError> {
        let output = self.surface.get_current_texture()?;
        let view = output.texture.create_view(&Default::default());
        let (width, height) = (self.config.width as f32, self.config.height as f32);
        let aspect = width / height;
        let eye = game.eye();
        let p = &game.player;
        let dir = p.direction();
        let clip = Mat4::perspective_rh(FOV, aspect, 0.035, 130.)
            * Mat4::look_at_rh(eye, eye + dir, Vec3::Y);
        let mut frame = [0f32; 32];
        frame[..16].copy_from_slice(&clip.to_cols_array());
        frame[16..20].copy_from_slice(&eye.extend(seconds).to_array());
        frame[20..24].copy_from_slice(&[p.yaw, p.pitch, aspect, (FOV * 0.5).tan()]);
        frame[24..28].copy_from_slice(&game.target.unwrap_or_default().to_array());
        frame[28..30].copy_from_slice(&[width, height]);
        frame[30] = game.scene.day;
        let pipes = &self.passes;
        self.queue
            .write_buffer(&pipes.frame, 0, bytemuck::cast_slice(&frame));
        self.overlay.0.clear();
        hud::draw(&mut self.overlay, game, width, height, fps);
        let data = bytemuck::cast_slice(&self.overlay.0);
        if self.ui_buffer.size() < data.len() as u64 {
            self.ui_buffer = Self::ui_buffer(&self.device, data.len().next_power_of_two() as u64);
        }
        self.queue.write_buffer(&self.ui_buffer, 0, data);

        let visible: Vec<_> = game
            .scene
            .visible(eye, dir, aspect)
            .map(|(_, b)| b)
            .collect();
        let resident: std::collections::HashSet<_> =
            game.scene.meshes.values().map(|b| b.revision).collect();
        self.cache.retain(|id, _| resident.contains(id));
        for batch in &visible {
            self.cache.entry(batch.revision).or_insert_with(|| {
                batch
                    .parts
                    .iter()
                    .map(|m| Geometry::upload(&self.device, m))
                    .collect()
            });
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("Game"),
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: w::Operations {
                        load: w::LoadOp::Clear(w::Color::BLACK),
                        store: w::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(w::Operations {
                        load: w::LoadOp::Clear(1.),
                        store: w::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &pipes.group, &[]);
            pass.set_pipeline(&pipes.sky);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&pipes.terrain);
            for batch in visible {
                for part in &self.cache[&batch.revision] {
                    pass.set_vertex_buffer(0, part.vertices.slice(..));
                    pass.set_index_buffer(part.indices.slice(..), w::IndexFormat::Uint16);
                    pass.draw_indexed(0..part.count, 0, 0..1);
                }
            }
            if game.target.is_some() {
                pass.set_pipeline(&pipes.selection);
                pass.draw(0..24, 0..1);
            }
            pass.set_pipeline(&pipes.hud);
            pass.set_vertex_buffer(0, self.ui_buffer.slice(..));
            pass.draw(0..self.overlay.0.len() as u32, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        output.present();
        Ok(())
    }
}

#[cfg(all(test, feature = "shader-tests"))]
mod tests {
    use super::*;
    use naga::{
        back::msl,
        front::{glsl, wgsl},
        valid,
    };

    #[test]
    fn pipelines_match_without_a_display() {
        let (device, queue) = w::Device::noop(&w::DeviceDescriptor::default());
        let _ = Pipelines::new(
            &device,
            &queue,
            w::TextureFormat::Bgra8Unorm,
            &crate::assets::Atlas::empty(),
        );
    }

    #[test]
    fn shaders_translate_to_metal() {
        // Offline translation only. Native MSL compilation and presentation require a Mac.
        let translate = |module: naga::Module| {
            let info =
                valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
                    .validate(&module)
                    .unwrap();
            let options = msl::Options {
                lang_version: (2, 1),
                ..Default::default()
            };
            let (source, metadata) =
                msl::write_string(&module, &info, &options, &Default::default()).unwrap();
            assert!(!source.is_empty());
            assert_eq!(metadata.entry_point_names.len(), module.entry_points.len());
            for name in metadata.entry_point_names {
                name.unwrap();
            }
        };
        translate(wgsl::parse_str(VERTEX).unwrap());
        for body in [SKY, LAND] {
            let code = format!("{FRAME}{body}");
            translate(
                glsl::Frontend::default()
                    .parse(&naga::ShaderStage::Fragment.into(), &code)
                    .unwrap(),
            );
        }
    }
}
