//! Проверки шейдеров: каждый генератор рисует непустой неоднородный кадр,
//! а гладкость действительно уменьшает разброс цвета между соседями.
//!
//! Без GPU тесты пропускаются: на машинах без Vulkan они не должны падать.

use std::collections::HashSet;

use westfolk_core::{Theme, VideoParams, WorldSeed, author_key, video_key};
use westfolk_gfx::{FrameOptions, VideoRenderer, create_target};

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

fn distinct_colors(pixels: &[u8]) -> usize {
    pixels
        .chunks_exact(4)
        .map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect::<HashSet<_>>()
        .len()
}

/// Средняя разница красного канала по горизонтали: прямое измерение «разброса
/// цвета между соседними пикселями».
fn neighbour_spread(pixels: &[u8], width: u32) -> f32 {
    let mut total = 0.0f64;
    let mut count = 0u32;
    for row_start in (0..pixels.len()).step_by(width as usize * 4) {
        for column in 0..width - 1 {
            let left = row_start + column as usize * 4;
            let right = left + 4;
            total += (pixels[left] as f32 - pixels[right] as f32).abs() as f64;
            count += 1;
        }
    }
    (total / f64::from(count.max(1))) as f32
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

#[test]
fn every_generator_renders_a_varied_frame() {
    let Some((device, queue)) = open_device() else {
        eprintln!("нет доступного GPU — тест рендера пропущен");
        return;
    };

    let seed = WorldSeed::from_phrase("кадр");
    let (width, height) = (64, 64);
    let (texture, view) = create_target(&device, width, height);
    let renderer = VideoRenderer::new(&device);

    for theme in Theme::ALL {
        let params = params_of(theme, &seed);
        renderer.render(
            &device,
            &queue,
            &view,
            &params,
            FrameOptions {
                time: 1.5,
                smoothness: 0.5,
            },
            (width, height),
        );
        let pixels = read_back(&device, &queue, &texture, width, height);

        let colors = distinct_colors(&pixels);
        assert!(
            colors > 16,
            "тема {} слишком однородная: {colors} цветов",
            theme.as_str()
        );
        assert!(
            pixels.chunks_exact(4).any(|pixel| pixel[0] > 0),
            "тема {} дала полностью чёрный кадр",
            theme.as_str()
        );
    }
}

#[test]
fn layers_blend_into_a_different_frame() {
    let Some((device, queue)) = open_device() else {
        eprintln!("нет доступного GPU — тест слоёв пропущен");
        return;
    };

    let seed = WorldSeed::from_phrase("слои");
    let first = params_of(Theme::Noise, &seed);
    let second = params_of(Theme::Morph, &seed);

    let (width, height) = (64, 64);
    let (texture, view) = create_target(&device, width, height);
    let renderer = VideoRenderer::new(&device);
    let options = FrameOptions {
        time: 1.5,
        smoothness: 0.5,
    };

    renderer.render(&device, &queue, &view, &first, options, (width, height));
    let single = read_back(&device, &queue, &texture, width, height);

    renderer.render_layers(
        &device,
        &queue,
        &view,
        &[(&first, 1.0), (&second, 0.6)],
        options,
        (width, height),
    );
    let blended = read_back(&device, &queue, &texture, width, height);

    let changed = single
        .chunks_exact(4)
        .zip(blended.chunks_exact(4))
        .filter(|(left, right)| left[..3] != right[..3])
        .count();
    let total = single.len() / 4;
    assert!(
        changed * 10 > total,
        "второй слой почти не повлиял: {changed} из {total} пикселей"
    );
}

#[test]
fn smoothness_reduces_neighbour_spread() {
    let Some((device, queue)) = open_device() else {
        eprintln!("нет доступного GPU — тест гладкости пропущен");
        return;
    };

    let seed = WorldSeed::from_phrase("гладкость");
    let params = params_of(Theme::Noise, &seed);
    let (width, height) = (96, 96);
    let (texture, view) = create_target(&device, width, height);
    let renderer = VideoRenderer::new(&device);

    let render_at = |smoothness: f32| {
        renderer.render(
            &device,
            &queue,
            &view,
            &params,
            FrameOptions {
                time: 1.5,
                smoothness,
            },
            (width, height),
        );
        neighbour_spread(&read_back(&device, &queue, &texture, width, height), width)
    };

    let grainy = render_at(0.0);
    let smooth = render_at(1.0);
    assert!(
        smooth < grainy * 0.9,
        "гладкость не уменьшила разброс: {grainy} → {smooth}"
    );
}
