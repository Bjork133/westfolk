//! GPU-рендер контента: четыре семейства генераторов на общем uniform-контракте.
//!
//! Кадр считается целиком из слоёв [`VideoParams`] и [`FrameOptions`]: ни
//! файлов, ни кэша. Слои смешиваются по прозрачности через альфа-блендинг,
//! поэтому композиция из нескольких генераторов рисуется одним проходом.
//!
//! Раскладка `Uniforms` общая для всех шейдеров: поля `p` и `q` каждый шейдер
//! толкует по-своему, палитра, гладкость и прозрачность — общие.

use bytemuck::{Pod, Zeroable};
use westfolk_core::settings::Theme;
use westfolk_core::{MAX_LAYERS, VideoParams};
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
    /// Прозрачность слоя: шейдеры пишут её в альфу.
    opacity: f32,
    pad: [f32; 2],
    p: [f32; 4],
    q: [f32; 4],
    c0: [f32; 4],
    c1: [f32; 4],
    c2: [f32; 4],
}

impl Uniforms {
    fn new(params: &VideoParams, options: FrameOptions, size: (u32, u32), opacity: f32) -> Self {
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
            opacity: opacity.clamp(0.0, 1.0),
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
    bind_groups: [wgpu::BindGroup; MAX_LAYERS],
    uniforms: [wgpu::Buffer; MAX_LAYERS],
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

        let uniforms: [wgpu::Buffer; MAX_LAYERS] = std::array::from_fn(|_| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("westfolk-video-uniforms"),
                contents: bytemuck::bytes_of(&Uniforms::zeroed()),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        });
        let bind_groups: [wgpu::BindGroup; MAX_LAYERS] = std::array::from_fn(|index| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("westfolk-video"),
                layout: &bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms[index].as_entire_binding(),
                }],
            })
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
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        });

        Self {
            pipelines,
            bind_groups,
            uniforms,
        }
    }

    /// Рисует один слой с полной непрозрачностью.
    pub fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        params: &VideoParams,
        options: FrameOptions,
        size: (u32, u32),
    ) {
        self.render_layers(device, queue, view, &[(params, 1.0)], options, size);
    }

    /// Рисует композицию: слои снизу вверх, каждый со своей прозрачностью.
    pub fn render_layers(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        layers: &[(&VideoParams, f32)],
        options: FrameOptions,
        size: (u32, u32),
    ) {
        let layers = &layers[..layers.len().min(MAX_LAYERS)];
        for (index, (params, opacity)) in layers.iter().enumerate() {
            let uniforms = Uniforms::new(params, options, size, *opacity);
            queue.write_buffer(&self.uniforms[index], 0, bytemuck::bytes_of(&uniforms));
        }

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
            for (index, (params, _)) in layers.iter().enumerate() {
                let pipeline = &self.pipelines[THEMES
                    .iter()
                    .position(|theme| *theme == params.theme)
                    .unwrap_or(0)];
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &self.bind_groups[index], &[]);
                pass.draw(0..3, 0..1);
            }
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

/// Читает пиксели текстуры в RGBA. Нужно для экспорта и проверок.
pub fn read_pixels(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("westfolk-readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));

    let slice = buffer.slice(..);
    let (sender, receiver) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("устройство опрашивается");
    receiver
        .recv()
        .expect("колбэк срабатывает")
        .expect("буфер мапится");

    let data = slice.get_mapped_range().expect("буфер читается");
    let mut pixels = Vec::with_capacity((unpadded * height) as usize);
    for row in 0..height {
        let start = (row * padded) as usize;
        pixels.extend_from_slice(&data[start..start + unpadded as usize]);
    }
    drop(data);
    buffer.unmap();
    pixels
}

/// Высота кадра по ширине: вертикаль 9:16.
pub fn frame_size(width: u32) -> (u32, u32) {
    (width, width * 16 / 9)
}
