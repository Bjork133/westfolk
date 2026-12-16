//! Проверка, что шейдер компилируется и выдаёт неоднородный кадр.
//!
//! Без GPU тест пропускается: на машинах без Vulkan он не должен падать.

use westfolk_core::{VideoParams, WorldSeed, author_key, video_key};
use westfolk_gfx::{VideoRenderer, create_target};

fn open_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("westfolk-test"),
        ..Default::default()
    }))
    .ok()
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

#[test]
fn shader_renders_a_varied_frame() {
    let Some((device, queue)) = open_device() else {
        eprintln!("нет доступного GPU — тест рендера пропущен");
        return;
    };

    let seed = WorldSeed::from_phrase("кадр");
    let author = author_key(&seed, 0);
    let params = VideoParams::from_key(&video_key(&author, 0, 0));

    let (width, height) = (64, 64);
    let (texture, view) = create_target(&device, width, height);
    let renderer = VideoRenderer::new(&device);
    renderer.render(&device, &queue, &view, &params, 1.5, (width, height));

    let pixels = read_back(&device, &queue, &texture, width, height);
    let distinct: std::collections::HashSet<[u8; 3]> = pixels
        .chunks_exact(4)
        .map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();

    assert!(
        distinct.len() > 16,
        "кадр слишком однородный: всего {} цветов",
        distinct.len()
    );
    assert!(
        pixels.chunks_exact(4).any(|pixel| pixel[0] > 0),
        "кадр полностью чёрный"
    );
}
