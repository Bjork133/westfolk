//! GPU-рендер контента: пока одно семейство — «шум».
//!
//! Кадр считается целиком из [`VideoParams`]: ни файлов, ни кэша. Рендерер
//! рисует в текстуру, которую вызывающий отдаёт в egui или читает для экспорта.

use bytemuck::{Pod, Zeroable};
use westfolk_core::content::VideoParams;
use wgpu::util::DeviceExt;

/// Формат кадра: sRGB, чтобы шейдер работал в линейном пространстве.
pub const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub const NOISE_SHADER: &str = include_str!("../../../assets/shaders/noise.wgsl");

/// Раскладка обязана совпадать с `Uniforms` в `assets/shaders/noise.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    resolution: [f32; 2],
    time: f32,
    seed: f32,
    scale: f32,
    warp: f32,
    speed: f32,
    contrast: f32,
    octaves: f32,
    reserved: f32,
    pad: [f32; 2],
    c0: [f32; 4],
    c1: [f32; 4],
    c2: [f32; 4],
}

impl Uniforms {
    fn from_params(params: &VideoParams, time: f32, size: (u32, u32)) -> Self {
        let [c0, c1, c2] = params.palette.colors();
        Self {
            resolution: [size.0 as f32, size.1 as f32],
            time,
            seed: (params.noise.seed % 4096) as f32,
            scale: params.noise.scale,
            warp: params.noise.warp,
            speed: params.noise.speed,
            contrast: params.noise.contrast,
            octaves: params.noise.octaves as f32,
            reserved: 0.0,
            pad: [0.0, 0.0],
            c0: [c0[0], c0[1], c0[2], 1.0],
            c1: [c1[0], c1[1], c1[2], 1.0],
            c2: [c2[0], c2[1], c2[2], 1.0],
        }
    }
}

pub struct VideoRenderer {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniforms: wgpu::Buffer,
}

impl VideoRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("westfolk-noise"),
            source: wgpu::ShaderSource::Wgsl(NOISE_SHADER.into()),
        });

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

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("westfolk-noise"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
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
        });

        Self {
            pipeline,
            bind_group,
            uniforms,
        }
    }

    /// Рисует кадр параметров `params` в момент `time` секунд.
    pub fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        params: &VideoParams,
        time: f32,
        size: (u32, u32),
    ) {
        let uniforms = Uniforms::from_params(params, time, size);
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));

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
            pass.set_pipeline(&self.pipeline);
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
