//! Кадры всех четырёх генераторов в PPM: удобно посмотреть глазами без запуска
//! приложения.
//!
//! `cargo run -p westfolk-gfx --example frame -- export`
//!
//! Аргумент — каталог для файлов `westfolk-<тема>.ppm`. Необязательный второй
//! аргумент — зерно мира в hex; без него берётся зерно «westfolk».

use westfolk_core::{Theme, VideoParams, WorldSeed, author_key, video_key};
use westfolk_gfx::{FrameOptions, VideoRenderer, create_target};

fn main() {
    let directory = std::env::args().nth(1).unwrap_or_else(|| ".".to_owned());
    let seed = match std::env::args().nth(2) {
        Some(hex) => WorldSeed::from_hex(&hex).expect("ключ должен быть 64 hex-символа"),
        None => WorldSeed::from_phrase("westfolk"),
    };

    let (device, queue) = open_device().expect("нужен GPU с Vulkan");
    let (width, height) = westfolk_gfx::frame_size(540);
    let (texture, view) = create_target(&device, width, height);
    let renderer = VideoRenderer::new(&device);
    let smoothness = 0.5;

    std::fs::create_dir_all(&directory).expect("каталог создаётся");

    for theme in Theme::ALL {
        let params = params_of(theme, &seed);
        renderer.render(
            &device,
            &queue,
            &view,
            &params,
            FrameOptions {
                time: 0.0,
                smoothness,
            },
            (width, height),
        );

        let pixels = read_back(&device, &queue, &texture, width, height);
        let mut ppm = format!("P6\n{width} {height}\n255\n").into_bytes();
        for pixel in pixels.chunks_exact(4) {
            ppm.extend_from_slice(&pixel[..3]);
        }

        let path = format!("{directory}/westfolk-{}.ppm", theme.as_str());
        std::fs::write(&path, ppm).expect("кадр записывается");
        println!(
            "{path}: {} c, {width}x{height}, гладкость {smoothness}",
            params.duration_ms / 1000
        );
    }
}

fn open_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("westfolk-frame"),
        ..Default::default()
    }))
    .ok()
}

fn params_of(theme: Theme, seed: &WorldSeed) -> VideoParams {
    let author = author_key(seed, 0);
    for slot in 0..256 {
        let params = VideoParams::from_key(&video_key(&author, 0, slot));
        if params.theme == theme {
            return params;
        }
    }
    panic!("не нашлось видео с темой {}", theme.as_str());
}

fn read_back(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (padded * height) as u64,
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
