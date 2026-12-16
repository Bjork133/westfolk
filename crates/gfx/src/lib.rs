//! GPU-рендер контента: четыре семейства генераторов на общем uniform-контракте.
//!
//! Кадр считается целиком из [`VideoParams`] и [`FrameOptions`]: ни файлов, ни
//! кэша. Рендерер рисует в текстуру, которую вызывающий отдаёт в egui или
//! читает для экспорта.
//!
//! Раскладка `Uniforms` общая для всех шейдеров: поля `p` и `q` каждый шейдер
//! толкует по-своему, палитра и гладкость — общие.

use bytemuck::{Pod, Zeroable};
use westfolk_core::VideoParams;
use westfolk_core::settings::Theme;
use wgpu::util::DeviceExt;

/// Формат кадра: sRGB, чтобы шейдеры работали в линейном пространстве.
pub const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub const NOISE_SHADER: &str = include_str!("../../../assets/shaders/noise.wgsl");
pub const GEOMETRY_SHADER: &str = include_str!("../../../assets/shaders/geometry.wgsl");
pub const FRACTALS_SHADER: &str = include_str!("../../../assets/shaders/fractals.wgsl");
pub const MORPH_SHADER: &str = include_str!("../../../assets/shaders/morph.wgsl");

/// Когда кадр и насколько он сглажен.
#[derive(Clone, Copy, Debug)]
pub struct FrameOptions {
    /// Время внутри видео, секунды.
    pub time: f32,
    /// Гладкость из настроек: 0 — максимально зернисто, 1 — максимально плавно.
    pub smoothness: f32,
}

impl Default for FrameOptions {
    fn default() -> Self {
        Self {
            time: 0.0,
            smoothness: 0.5,
        }
    }
}

/// Раскладка обязана совпадать со структурами `Uniforms` в `assets/shaders`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    resolution: [f32; 2],
    time: f32,
    seed: f32,
    smoothness: f32,
    reserved: f32,
    pad: [f32; 2],
    p: [f32; 4],
    q: [f32; 4],
    c0: [f32; 4],
    c1: [f32; 4],
    c2: [f32; 4],
}

impl Uniforms {
    fn new(params: &VideoParams, options: FrameOptions, size: (u32, u32)) -> Self {
        let (p, q, seed) = match params.theme {
            Theme::Noise => {
                let noise = params.noise;
                (
                    [noise.scale, noise.warp, noise.speed, noise.contrast],
                    [noise.octaves as f32, 0.0, 0.0, 0.0],
                    noise.seed,
                )
            }
            Theme::Geometry => {
                let geometry = params.geometry;
                (
                    [
                        geometry.symmetry as f32,
                        geometry.rings,
                        geometry.spin,
                        geometry.weight,
                    ],
                    [geometry.glow, 0.0, 0.0, 0.0],
                    geometry.symmetry ^ geometry.rings.to_bits(),
                )
            }
            Theme::Fractals => {
                let fractals = params.fractals;
                (
                    [
                        fractals.center_x,
                        fractals.center_y,
                        fractals.zoom,
                        fractals.phase,
                    ],
                    [fractals.kind as f32, fractals.iterations as f32, 0.0, 0.0],
                    fractals.iterations,
                )
            }
            Theme::Morph => {
                let morph = params.morph;
                (
                    [morph.shapes as f32, morph.speed, morph.warp, morph.glow],
                    [0.0; 4],
                    morph.shapes ^ morph.speed.to_bits(),
                )
            }
        };

        let [c0, c1, c2] = params.palette.colors();

        Self {
            resolution: [size.0 as f32, size.1 as f32],
            time: options.time,
            seed: (seed % 4096) as f32,
            smoothness: options.smoothness.clamp(0.0, 1.0),
            reserved: 0.0,
            pad: [0.0, 0.0],
            p,
            q,
            c0: [c0[0], c0[1], c0[2], 1.0],
            c1: [c1[0], c1[1], c1[2], 1.0],
            c2: [c2[0], c2[1], c2[2], 1.0],
        }
    }
}

fn shader_for(theme: Theme) -> &'static str {
    match theme {
        Theme::Geometry => GEOMETRY_SHADER,
        Theme::Fractals => FRACTALS_SHADER,
        Theme::Noise => NOISE_SHADER,
        Theme::Morph => MORPH_SHADER,
    }
}

/// Порядок совпадает с [`Theme::ALL`].
const THEMES: [Theme; 4] = Theme::ALL;

pub struct VideoRenderer {
    pipelines: [wgpu::RenderPipeline; 4],
    bind_group: wgpu::BindGroup,
    uniforms: wgpu::Buffer,
}

impl VideoRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("westfolk-video"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let uniforms = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("westfolk-video-uniforms"),
            contents: bytemuck::bytes_of(&Uniforms::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("westfolk-video"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("westfolk-video"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pipelines = THEMES.map(|theme| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(theme.as_str()),
                source: wgpu::ShaderSource::Wgsl(shader_for(theme).into()),
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(theme.as_str()),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: TARGET_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        });

        Self {
            pipelines,
            bind_group,
            uniforms,
        }
    }

    /// Рисует кадр `params` в момент `options.time` секунд.
    pub fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        params: &VideoParams,
        options: FrameOptions,
        size: (u32, u32),
    ) {
        let uniforms = Uniforms::new(params, options, size);
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));

        let index = THEMES
            .iter()
            .position(|theme| *theme == params.theme)
            .unwrap_or(0);
        let pipeline = &self.pipelines[index];

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("westfolk-video"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("westfolk-video"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit(Some(encoder.finish()));
    }
}

/// Текстура кадра. `copy_src` нужен для чтения пикселей при экспорте и тестах.
pub fn create_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("westfolk-target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// Высота кадра по ширине: вертикаль 9:16.
pub fn frame_size(width: u32) -> (u32, u32) {
    (width, width * 16 / 9)
}
