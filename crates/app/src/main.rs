//! westfolk — оффлайн-мир видео, который живёт из одного зерна.

use eframe::egui;
use eframe::wgpu;
use westfolk_core::{Settings, Theme, VideoParams, WorldSeed, author_key, video_key};
use westfolk_db::{Db, World, default_db_path};
use westfolk_ui::screens::Preview;
use westfolk_ui::shell::{self, Shell};
use westfolk_ui::theme;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("westfolk")
            .with_inner_size([430.0, 900.0])
            .with_min_inner_size([360.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "westfolk",
        options,
        Box::new(|cc| Ok(Box::new(Westfolk::new(cc)))),
    )
}

/// Кадр генератора, живущий в GPU-текстуре и отданный в egui.
struct VideoView {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    renderer: westfolk_gfx::VideoRenderer,
    texture_id: egui::TextureId,
    size: (u32, u32),
}

impl VideoView {
    fn new(render_state: &eframe::egui_wgpu::RenderState) -> Self {
        let size = westfolk_gfx::frame_size(540);
        let (texture, view) = westfolk_gfx::create_target(&render_state.device, size.0, size.1);
        let texture_id = render_state.renderer.write().register_native_texture(
            &render_state.device,
            &view,
            wgpu::FilterMode::Linear,
        );
        Self {
            _texture: texture,
            view,
            renderer: westfolk_gfx::VideoRenderer::new(&render_state.device),
            texture_id,
            size,
        }
    }

    fn render(
        &self,
        render_state: &eframe::egui_wgpu::RenderState,
        params: &VideoParams,
        time: f32,
    ) {
        self.renderer.render(
            &render_state.device,
            &render_state.queue,
            &self.view,
            params,
            time,
            self.size,
        );
    }
}

struct Westfolk {
    shell: Shell,
    settings: Settings,
    db: Db,
    seed_hex: String,
    epoch: i64,
    params: VideoParams,
    video: Option<VideoView>,
}

impl Westfolk {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::DARK.apply(&cc.egui_ctx);

        let path = default_db_path();
        let db = Db::open(&path)
            .or_else(|err| {
                eprintln!(
                    "westfolk: не удалось открыть {}: {err}. Работаю на базе в памяти.",
                    path.display()
                );
                Db::open_in_memory()
            })
            .unwrap_or_else(|err| {
                eprintln!("westfolk: база в памяти тоже не открылась: {err}");
                std::process::exit(1);
            });

        let world = db.world().unwrap_or_else(|err| {
            eprintln!("westfolk: мир не читается: {err}. Временное зерно до перезапуска.");
            World {
                seed: WorldSeed::random(),
                epoch: 0,
            }
        });
        let settings = db.settings().unwrap_or_else(|err| {
            eprintln!("westfolk: настройки не читаются: {err}");
            Settings::default()
        });

        Self {
            shell: Shell::new(),
            settings,
            db,
            seed_hex: world.seed_hex(),
            epoch: world.epoch,
            params: demo_params(&world.seed),
            video: None,
        }
    }
}

impl eframe::App for Westfolk {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let mut preview = None;

        if let Some(render_state) = frame.wgpu_render_state() {
            if self.video.is_none() {
                self.video = Some(VideoView::new(render_state));
            }
            if let Some(video) = self.video.as_ref() {
                let duration = (self.params.duration_ms as f32 / 1000.0).max(0.1);
                let time = (ui.input(|input| input.time) as f32) % duration;
                video.render(render_state, &self.params, time);
                preview = Some(Preview {
                    texture: video.texture_id,
                    theme: self.params.theme,
                    duration_ms: self.params.duration_ms,
                });
            }
            ui.ctx().request_repaint();
        }

        let changed = shell::show(
            ui,
            &mut self.shell,
            &mut self.settings,
            &self.seed_hex,
            self.epoch,
            preview,
        );

        if changed {
            match self.db.save_settings(&self.settings) {
                Ok(saved) => self.settings = saved,
                Err(err) => eprintln!("westfolk: настройки не сохранились: {err}"),
            }
        }
    }
}

/// Кадр для демонстрации генератора, пока лента не умеет выбирать видео из базы.
///
/// Из ключей берётся первый слот, тема которого — шум: только этот шейдер
/// существует в текущей фазе.
fn demo_params(seed: &WorldSeed) -> VideoParams {
    let author = author_key(seed, 0);
    for slot in 0..64 {
        let params = VideoParams::from_key(&video_key(&author, 0, slot));
        if params.theme == Theme::Noise {
            return params;
        }
    }
    VideoParams::from_key(&video_key(&author, 0, 0))
}
