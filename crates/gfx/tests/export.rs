//! Проверка экспорта: кадры из gfx складываются в mp4 через ffmpeg.
//!
//! Без GPU или без ffmpeg тест пропускается.

use std::io::Write;
use std::process::{Command, Stdio};

use westfolk_core::{Theme, VideoParams, WorldSeed, author_key, video_key};
use westfolk_gfx::{FrameOptions, VideoRenderer, create_target, read_pixels};

fn open_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("westfolk-export"),
        ..Default::default()
    }))
    .ok()
}

#[test]
fn frames_encode_into_mp4() {
    let Some((device, queue)) = open_device() else {
        eprintln!("нет GPU — тест экспорта пропущен");
        return;
    };
    if Command::new("ffmpeg").arg("-version").output().is_err() {
        eprintln!("нет ffmpeg — тест экспорта пропущен");
        return;
    }

    let seed = WorldSeed::from_phrase("экспорт");
    let author = author_key(&seed, 0);
    let params = VideoParams::from_key(&video_key(&author, 0, 0));
    let _ = Theme::Noise;

    let (width, height) = (270, 480);
    let (texture, view) = create_target(&device, width, height);
    let renderer = VideoRenderer::new(&device);

    let path = std::env::temp_dir().join("westfolk-export-test.mp4");
    let mut child = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{width}x{height}"),
            "-r",
            "12",
            "-i",
            "-",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            path.to_str().expect("путь"),
        ])
        .stdin(Stdio::piped())
        .spawn()
        .expect("ffmpeg запускается");

    let mut stdin = child.stdin.take().expect("stdin");
    for frame in 0..8 {
        renderer.render(
            &device,
            &queue,
            &view,
            &params,
            FrameOptions {
                time: frame as f32 / 12.0,
                smoothness: 0.5,
            },
            (width, height),
        );
        let pixels = read_pixels(&device, &queue, &texture, width, height);
        stdin.write_all(&pixels).expect("кадр записывается");
    }
    drop(stdin);
    let status = child.wait().expect("ffmpeg завершается");
    assert!(status.success(), "ffmpeg вернул {status}");

    let size = std::fs::metadata(&path).expect("файл есть").len();
    assert!(size > 1000, "mp4 подозрительно мал: {size} байт");
    let _ = std::fs::remove_file(&path);
}
