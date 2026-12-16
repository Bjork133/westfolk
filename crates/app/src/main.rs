//! westfolk — оффлайн-мир видео, который живёт из одного зерна.

use std::collections::HashMap;
use std::io::Write;
use std::sync::Arc;

use eframe::egui;
use eframe::wgpu;
use westfolk_core::{Composition, Settings, SoundRecipe, Theme, VideoParams, WorldSeed, text};
use westfolk_db::{Db, InteractionState, NewVideo, NotificationKind, World, default_db_path};
use westfolk_gfx::FrameOptions;
use westfolk_sim::feed::{FeedEntry, engage, materialize};
use westfolk_ui::Icons;
use westfolk_ui::screens::collection::{CollectionAction, CollectionTile, CollectionView};
use westfolk_ui::screens::editor::EditorState;
use westfolk_ui::screens::inbox::{InboxAction, InboxItem, InboxKind};
use westfolk_ui::screens::profile::{ProfileAction, ProfileTile, ProfileView};
use westfolk_ui::screens::search::{SearchAction, SearchAuthor, SearchVideo, SearchView};
use westfolk_ui::screens::{
    CommentView, CommentsOutcome, CommentsSheet, FeedAction, FeedFrame, ShareOutcome, ShareSheet,
};
use westfolk_ui::shell::{self, Nav, Screen, Shell};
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
    texture: wgpu::Texture,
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
            texture,
            view,
            renderer: westfolk_gfx::VideoRenderer::new(&render_state.device),
            texture_id,
            size,
        }
    }

    fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    fn render(
        &self,
        render_state: &eframe::egui_wgpu::RenderState,
        composition: &Composition,
        options: FrameOptions,
    ) {
        let duration_ms = composition.duration_ms();
        let time_ms = (options.time * 1000.0).max(0.0) as u32;
        let computed: Vec<(VideoParams, f32)> = composition
            .layers
            .iter()
            .map(|layer| {
                (
                    layer.params_at(time_ms, duration_ms),
                    layer.opacity_at(time_ms, duration_ms),
                )
            })
            .filter(|(_, opacity)| *opacity > 0.001)
            .collect();
        let layers: Vec<(&VideoParams, f32)> = computed
            .iter()
            .map(|(params, opacity)| (params, *opacity))
            .collect();
        self.renderer.render_layers(
            &render_state.device,
            &render_state.queue,
            &self.view,
            &layers,
            options,
            self.size,
        );
    }
}

/// Состояние ленты: список видео, текущий индекс и момент, когда элемент
/// появился на экране.
struct Feed {
    entries: Vec<FeedEntry>,
    index: usize,
    started: f64,
    scroll: f32,
}

impl Feed {
    fn new(entries: Vec<FeedEntry>) -> Self {
        Self {
            entries,
            index: 0,
            started: 0.0,
            scroll: 0.0,
        }
    }

    fn current(&self) -> Option<&FeedEntry> {
        self.entries.get(self.index)
    }

    fn step(&mut self, delta: i32, now: f64) {
        if self.entries.is_empty() || delta == 0 {
            return;
        }
        let length = self.entries.len() as i64;
        self.index = ((self.index as i64 + i64::from(delta)).rem_euclid(length)) as usize;
        self.started = now;
    }

    /// Колесо и перетаскивание двигают ленту, когда накопился заметный сдвиг.
    fn gesture(&mut self, ui: &egui::Ui, now: f64) {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        let dragged = if ui.input(|input| input.pointer.primary_down()) {
            ui.input(|input| input.pointer.delta().y)
        } else {
            0.0
        };
        self.scroll += scroll + dragged;

        const THRESHOLD: f32 = 90.0;
        if self.scroll <= -THRESHOLD {
            self.step(1, now);
            self.scroll = 0.0;
        } else if self.scroll >= THRESHOLD {
            self.step(-1, now);
            self.scroll = 0.0;
        }

        if ui.input(|input| input.key_pressed(egui::Key::ArrowDown))
            || ui.input(|input| input.key_pressed(egui::Key::Space))
        {
            self.step(1, now);
        }
        if ui.input(|input| input.key_pressed(egui::Key::ArrowUp)) {
            self.step(-1, now);
        }
    }
}

struct Westfolk {
    shell: Shell,
    settings: Settings,
    db: Db,
    user_id: i64,
    seed_hex: String,
    epoch: i64,
    feed: Feed,
    video: Option<VideoView>,
    interactions: Option<(i64, InteractionState)>,
    sheet: Option<CommentsSheet>,
    last_viewed: Option<i64>,
    audio: Option<westfolk_snd::Engine>,
    sound_cache: HashMap<String, Arc<Vec<f32>>>,
    current_sound: Option<String>,
    last_tick: f64,
    profile: Option<ProfileView>,
    profile_author: i64,
    icons: Icons,
    editor: Option<EditorState>,
    editor_started: f64,
    search: SearchView,
    search_done: String,
    inbox: Vec<InboxItem>,
    collection: Option<CollectionView>,
    share: Option<ShareSheet>,
    pending_download: Option<i64>,
    panel_comments: Vec<CommentView>,
    panel_loaded: Option<i64>,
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

        if let Err(err) = materialize(&db, &world.seed, &settings) {
            eprintln!("westfolk: мир не материализуется: {err}");
        }
        if let Err(err) = westfolk_sim::tick::tick(&db, &settings, world.epoch, now_unix()) {
            eprintln!("westfolk: мир не продвигается: {err}");
        }

        let entries = westfolk_sim::feed::feed(&db, &settings, 500).unwrap_or_else(|err| {
            eprintln!("westfolk: лента не собирается: {err}");
            Vec::new()
        });

        let user_id = db.ensure_user("я", world.epoch).unwrap_or(0);

        let audio = match westfolk_snd::Engine::new() {
            Ok(engine) => {
                engine.set_volume(settings.volume);
                Some(engine)
            }
            Err(err) => {
                eprintln!("westfolk: звук недоступен: {err}");
                None
            }
        };

        let icons = Icons::load(&cc.egui_ctx);

        Self {
            shell: Shell::new(),
            settings,
            db,
            user_id,
            seed_hex: world.seed_hex(),
            epoch: world.epoch,
            feed: Feed::new(entries),
            video: None,
            interactions: None,
            sheet: None,
            last_viewed: None,
            audio,
            sound_cache: HashMap::new(),
            current_sound: None,
            last_tick: 0.0,
            profile: None,
            profile_author: 0,
            icons,
            editor: None,
            editor_started: 0.0,
            search: SearchView::default(),
            search_done: String::new(),
            inbox: Vec::new(),
            collection: None,
            share: None,
            pending_download: None,
            panel_comments: Vec::new(),
            panel_loaded: None,
        }
    }

    /// Рендерит видео в кадры, кодирует mp4 через ffmpeg и возвращает путь.
    fn export_video(
        &self,
        render_state: &eframe::egui_wgpu::RenderState,
        entry: &FeedEntry,
    ) -> Result<String, String> {
        const FPS: u32 = 24;
        const MAX_SECONDS: f32 = 20.0;

        let video = self.video.as_ref().ok_or("нет рендера")?;
        let seconds = (entry.composition.duration_ms() as f32 / 1000.0).min(MAX_SECONDS);
        let frames = (seconds * FPS as f32).max(1.0) as u32;

        let directory = westfolk_db::data_dir().join("export");
        std::fs::create_dir_all(&directory).map_err(|err| err.to_string())?;

        let wav = directory.join(format!("sound-{}.wav", entry.video_id));
        let samples = westfolk_snd::render(&entry.sound_recipe, westfolk_snd::SAMPLE_RATE);
        westfolk_snd::write_wav(&wav, &samples, westfolk_snd::SAMPLE_RATE)
            .map_err(|err| err.to_string())?;

        let output = directory.join(format!("westfolk-{}.mp4", entry.video_id));
        let mut child = std::process::Command::new("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-s",
                &format!("{}x{}", video.size.0, video.size.1),
                "-r",
                &FPS.to_string(),
                "-i",
                "-",
                "-i",
                wav.to_str().unwrap_or("sound.wav"),
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-b:a",
                "128k",
                "-shortest",
                output.to_str().unwrap_or("westfolk.mp4"),
            ])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|err| format!("ffmpeg не запустился: {err}"))?;

        let mut stdin = child.stdin.take().ok_or("у ffmpeg нет stdin")?;
        for frame in 0..frames {
            let time = frame as f32 / FPS as f32;
            video.render(
                render_state,
                &entry.composition,
                FrameOptions {
                    time,
                    smoothness: self.settings.smoothness,
                },
            );
            let pixels = westfolk_gfx::read_pixels(
                &render_state.device,
                &render_state.queue,
                video.texture(),
                video.size.0,
                video.size.1,
            );
            stdin.write_all(&pixels).map_err(|err| err.to_string())?;
        }
        drop(stdin);

        let status = child.wait().map_err(|err| err.to_string())?;
        if !status.success() {
            return Err(format!("ffmpeg завершился с {status}"));
        }
        Ok(output.display().to_string())
    }

    fn collection_tiles(&self, rows: Vec<westfolk_db::VideoRow>) -> Vec<CollectionTile> {
        rows.iter()
            .filter_map(|row| {
                let composition = Composition::parse(&row.params_json)?;
                let base = composition.base();
                Some(CollectionTile {
                    video_id: row.id,
                    theme: base.theme,
                    colors: base.palette.colors().map(srgb_bytes),
                    duration_ms: base.duration_ms,
                })
            })
            .collect()
    }

    /// Открывает страницу звука: имя, автор, waveform и видео на этом звуке.
    fn open_sound(&mut self, sound_id: i64) {
        let Some(sound) = self.db.sound_by_id(sound_id).ok().flatten() else {
            return;
        };
        let recipe: SoundRecipe = serde_json::from_str(&sound.recipe_json)
            .unwrap_or_else(|_| SoundRecipe::from_key(&WorldSeed::from_phrase("звук").key()));
        let samples = westfolk_snd::render(&recipe, westfolk_snd::SAMPLE_RATE);
        let peaks = westfolk_snd::peaks(&samples, 64);
        if let Some(audio) = &self.audio {
            audio.set_volume(self.settings.volume);
            audio.play(Arc::new(samples));
        }
        self.current_sound = None;

        let tiles =
            self.collection_tiles(self.db.videos_by_sound(sound_id, 60).unwrap_or_default());
        self.collection = Some(CollectionView {
            title: sound.name,
            subtitle: format!("@{} · {}", sound.author_name, sound.videos),
            waveform: Some(peaks),
            tiles,
        });
        self.shell.screen = Screen::Collection;
    }

    /// Открывает страницу хештега.
    fn open_tag(&mut self, tag: &str) {
        let rows = self.db.videos_by_tag(tag, 60).unwrap_or_default();
        let tiles = self.collection_tiles(rows);
        self.collection = Some(CollectionView {
            title: format!("#{}", tag.trim_start_matches('#')),
            subtitle: tiles.len().to_string(),
            waveform: None,
            tiles,
        });
        self.shell.screen = Screen::Collection;
    }

    /// Загружает входящие и открывает экран.
    fn open_inbox(&mut self) {
        self.inbox = self
            .db
            .notifications(self.user_id, 100)
            .unwrap_or_default()
            .into_iter()
            .map(|row| InboxItem {
                kind: match row.kind {
                    NotificationKind::Like => InboxKind::Like,
                    NotificationKind::Comment => InboxKind::Comment,
                    NotificationKind::Follow => InboxKind::Follow,
                },
                author: row.author_name,
                body: row.body,
                at: row.at,
                video_id: row.video_id,
            })
            .collect();
        self.shell.screen = Screen::Inbox;
    }

    /// Перезапрашивает поиск по текущей строке.
    fn run_search(&mut self) {
        let query = self.search.query.trim().to_owned();
        self.search_done = query.clone();
        if query.is_empty() {
            self.search.authors.clear();
            self.search.videos.clear();
            return;
        }

        self.search.authors = self
            .db
            .search_authors(&query, 10)
            .unwrap_or_default()
            .into_iter()
            .map(|hit| SearchAuthor {
                id: hit.id,
                name: hit.name,
                followers: hit.followers,
                avatar: hit
                    .author_key
                    .as_deref()
                    .map(avatar_color)
                    .unwrap_or([90, 90, 90]),
            })
            .collect();

        self.search.videos = self
            .db
            .search_videos(&query, 20)
            .unwrap_or_default()
            .into_iter()
            .map(|row| SearchVideo {
                id: row.id,
                caption: row.caption,
                theme: Theme::from_name(&row.theme).unwrap_or(Theme::Noise),
                duration_ms: row.duration_ms,
            })
            .collect();
    }

    /// Открывает найденное видео в ленте.
    fn open_video(&mut self, video_id: i64) {
        if let Some(index) = self
            .feed
            .entries
            .iter()
            .position(|entry| entry.video_id == video_id)
        {
            self.feed.index = index;
            self.feed.started = 0.0;
            self.shell.screen = Screen::Feed;
        } else {
            self.reload_feed();
            if let Some(index) = self
                .feed
                .entries
                .iter()
                .position(|entry| entry.video_id == video_id)
            {
                self.feed.index = index;
                self.feed.started = 0.0;
                self.shell.screen = Screen::Feed;
            }
        }
    }

    /// Собирает профиль автора (или свой) и открывает экран.
    fn open_profile(&mut self, author_id: i64) {
        let Some(card) = self.db.author_card(author_id).ok().flatten() else {
            return;
        };
        let is_user = author_id == self.user_id;
        let rows = self.db.author_videos(author_id, 60).unwrap_or_default();

        let tiles = rows
            .iter()
            .filter_map(|row| {
                let composition = Composition::parse(&row.params_json)?;
                let base = composition.base();
                Some(ProfileTile {
                    theme: base.theme,
                    colors: base.palette.colors().map(srgb_bytes),
                    duration_ms: base.duration_ms,
                })
            })
            .collect();

        let avatar = card
            .author_key
            .as_deref()
            .map(avatar_color)
            .unwrap_or([90, 90, 90]);

        self.profile = Some(ProfileView {
            name: card.name,
            is_user,
            avatar,
            followers: self.db.follower_count(author_id).unwrap_or(0),
            following: self.db.following_count(author_id).unwrap_or(0),
            likes: self.db.author_likes(author_id).unwrap_or(0),
            following_author: self
                .db
                .is_following(self.user_id, author_id)
                .unwrap_or(false),
            tiles,
        });
        self.profile_author = author_id;
        self.shell.screen = Screen::Profile;
    }

    /// Включает звук текущего видео, если он ещё не играет.
    fn ensure_sound(&mut self, entry: &FeedEntry) {
        let key = serde_json::to_string(&entry.sound_recipe).unwrap_or_default();
        if self.current_sound.as_deref() == Some(key.as_str()) {
            return;
        }
        let buffer = self.sound_buffer(&entry.sound_recipe);
        if let Some(audio) = &self.audio {
            audio.set_volume(self.settings.volume);
            audio.play(buffer);
        }
        self.current_sound = Some(key);
    }

    fn sound_buffer(&mut self, recipe: &SoundRecipe) -> Arc<Vec<f32>> {
        let key = serde_json::to_string(recipe).unwrap_or_default();
        if let Some(buffer) = self.sound_cache.get(&key) {
            return Arc::clone(buffer);
        }
        let buffer = Arc::new(westfolk_snd::render(recipe, westfolk_snd::SAMPLE_RATE));
        if self.sound_cache.len() >= 8 {
            self.sound_cache.clear();
        }
        self.sound_cache.insert(key, Arc::clone(&buffer));
        buffer
    }

    fn reload_feed(&mut self) {
        let current_id = self.feed.current().map(|entry| entry.video_id);
        match westfolk_sim::feed::feed(&self.db, &self.settings, 500) {
            Ok(entries) => {
                self.feed.index = current_id
                    .and_then(|id| entries.iter().position(|entry| entry.video_id == id))
                    .unwrap_or(0);
                self.feed.entries = entries;
                self.feed.started = 0.0;
                self.interactions = None;
            }
            Err(err) => eprintln!("westfolk: лента не пересобирается: {err}"),
        }
    }

    /// Публикует видео из редактора от имени пользователя.
    fn publish(&mut self) {
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        let composition = Composition {
            layers: editor.layers.clone(),
        }
        .sanitized();
        let sound = editor.sound;
        let params = *composition.base();
        let key = WorldSeed::random().key();
        let key_hex = key.to_hex();
        let caption = text::caption(&key, self.settings.english_chance);
        let params_json = match composition.to_json() {
            Ok(json) => json,
            Err(err) => {
                eprintln!("westfolk: параметры не сериализуются: {err}");
                return;
            }
        };

        let video_id = match self.db.ensure_video(&NewVideo {
            author_id: self.user_id,
            video_key: &key_hex,
            period_index: 0,
            slot: 0,
            content_type: params.content_type.as_str(),
            theme: params.theme.as_str(),
            duration_ms: params.duration_ms,
            params_json: &params_json,
            caption: &caption,
            source: "user",
            created_at: now_unix(),
        }) {
            Ok(id) => id,
            Err(err) => {
                eprintln!("westfolk: видео не опубликовалось: {err}");
                return;
            }
        };

        let sound_key = WorldSeed::random().key();
        let sound_name = text::sound_name(&sound_key, self.settings.english_chance);
        match serde_json::to_string(&sound) {
            Ok(recipe_json) => {
                match self.db.ensure_sound(
                    self.user_id,
                    &sound_key.to_hex(),
                    &recipe_json,
                    &sound_name,
                    now_unix(),
                ) {
                    Ok(sound_id) => {
                        if let Err(err) = self.db.attach_sound(video_id, sound_id) {
                            eprintln!("westfolk: звук не прикрепился: {err}");
                        }
                    }
                    Err(err) => eprintln!("westfolk: звук не сохранился: {err}"),
                }
            }
            Err(err) => eprintln!("westfolk: рецепт звука не сериализуется: {err}"),
        }

        if let Err(err) = engage(&self.db, &self.settings, video_id, &key) {
            eprintln!("westfolk: реакции на видео не создались: {err}");
        }

        self.reload_feed();
        if let Some(index) = self
            .feed
            .entries
            .iter()
            .position(|entry| entry.video_id == video_id)
        {
            self.feed.index = index;
            self.feed.started = 0.0;
        }
        self.shell.screen = Screen::Feed;
    }

    /// Продвигает мир по времени и подтягивает новые видео в ленту.
    fn advance_world(&mut self) {
        match westfolk_sim::tick::tick(&self.db, &self.settings, self.epoch, now_unix()) {
            Ok(report) if report.new_videos > 0 => {
                eprintln!(
                    "westfolk: мир опубликовал {} новых видео",
                    report.new_videos
                );
                self.reload_feed();
            }
            Ok(_) => {}
            Err(err) => eprintln!("westfolk: мир не продвигается: {err}"),
        }
    }

    fn interactions_for(&mut self, entry: &FeedEntry) -> InteractionState {
        if let Some((video_id, state)) = self.interactions {
            if video_id == entry.video_id {
                return state;
            }
        }
        let state = self
            .db
            .interaction_state(entry.video_id, self.user_id, entry.author_id)
            .unwrap_or_default();
        self.interactions = Some((entry.video_id, state));
        state
    }

    fn apply_action(&mut self, action: FeedAction, entry: &FeedEntry) {
        let state = self.interactions_for(entry);
        let result = match action {
            FeedAction::Like => self.db.set_like(entry.video_id, self.user_id, !state.liked),
            FeedAction::Save => self.db.set_saved(entry.video_id, !state.saved),
            FeedAction::Follow => {
                self.db
                    .set_follow(self.user_id, entry.author_id, !state.following)
            }
            FeedAction::Comment => {
                self.open_comments(entry.video_id);
                Ok(())
            }
            FeedAction::Share => {
                self.share = Some(ShareSheet::default());
                Ok(())
            }
            FeedAction::OpenAuthor => {
                self.open_profile(entry.author_id);
                Ok(())
            }
            FeedAction::OpenSound => {
                if let Some(sound_id) = entry.sound_id {
                    self.open_sound(sound_id);
                }
                Ok(())
            }
        };
        if let Err(err) = result {
            eprintln!("westfolk: действие не сохранилось: {err}");
        }
        self.interactions = None;
    }

    fn open_comments(&mut self, video_id: i64) {
        let rows = self
            .db
            .comments(video_id, 100)
            .unwrap_or_default()
            .into_iter()
            .map(|row| CommentView {
                author: row.author_name,
                body: row.body,
                is_user: row.is_user,
            })
            .collect::<Vec<_>>();
        self.sheet = Some(CommentsSheet {
            count: rows.len() as i64,
            rows,
            draft: String::new(),
        });
    }

    fn send_comment(&mut self, video_id: i64) {
        let Some(sheet) = self.sheet.as_mut() else {
            return;
        };
        let body = sheet.draft.trim().to_owned();
        if body.is_empty() {
            return;
        }
        if let Err(err) = self.db.add_comment(video_id, self.user_id, &body) {
            eprintln!("westfolk: комментарий не сохранился: {err}");
            return;
        }
        sheet.draft.clear();
        let rows = self
            .db
            .comments(video_id, 100)
            .unwrap_or_default()
            .into_iter()
            .map(|row| CommentView {
                author: row.author_name,
                body: row.body,
                is_user: row.is_user,
            })
            .collect::<Vec<_>>();
        sheet.count = rows.len() as i64;
        sheet.rows = rows;
        self.interactions = None;
    }
}

impl eframe::App for Westfolk {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let wide = ui.available_width() >= westfolk_ui::theme::DESKTOP_BREAKPOINT;
        if wide && self.shell.screen == Screen::Feed {
            if let Some(entry) = self.feed.current() {
                if self.panel_loaded != Some(entry.video_id) {
                    self.panel_comments = self
                        .db
                        .comments(entry.video_id, 100)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|row| CommentView {
                            author: row.author_name,
                            body: row.body,
                            is_user: row.is_user,
                        })
                        .collect();
                    self.panel_loaded = Some(entry.video_id);
                }
            }
        }

        if self.shell.screen == Screen::Search && self.search.query.trim() != self.search_done {
            self.run_search();
        }

        if let Some(video_id) = self.pending_download {
            if let Some(render_state) = frame.wgpu_render_state() {
                self.pending_download = None;
                if let Some(entry) = self
                    .feed
                    .entries
                    .iter()
                    .find(|entry| entry.video_id == video_id)
                    .cloned()
                {
                    let result = self.export_video(render_state, &entry);
                    if let Some(share) = self.share.as_mut() {
                        share.status = Some(match result {
                            Ok(path) => format!("готово: {path}"),
                            Err(err) => format!("ошибка: {err}"),
                        });
                    }
                }
            }
        }

        let now = ui.input(|input| input.time);
        if now - self.last_tick > 60.0 {
            self.last_tick = now;
            self.advance_world();
        }
        if self.sheet.is_none() {
            self.feed.gesture(ui, now);
        }
        if self.feed.started == 0.0 {
            self.feed.started = now;
        }

        let entry = self.feed.current().cloned();
        let state = entry
            .as_ref()
            .map(|entry| self.interactions_for(entry))
            .unwrap_or_default();
        let mut feed_frame = None;
        let mut editor_frame = None;

        if let Some(render_state) = frame.wgpu_render_state() {
            if self.video.is_none() {
                self.video = Some(VideoView::new(render_state));
            }

            if self.shell.screen == Screen::Editor {
                if self.editor_started == 0.0 {
                    self.editor_started = now;
                }
                if let (Some(video), Some(state)) = (self.video.as_ref(), self.editor.as_ref()) {
                    let composition = Composition {
                        layers: state.layers.clone(),
                    }
                    .sanitized();
                    let base = *composition.base();
                    let duration = (base.duration_ms as f32 / 1000.0).max(0.1);
                    let time = ((now - self.editor_started).max(0.0) as f32) % duration;
                    video.render(
                        render_state,
                        &composition,
                        FrameOptions {
                            time,
                            smoothness: self.settings.smoothness,
                        },
                    );
                    editor_frame = Some(FeedFrame {
                        texture: video.texture_id,
                        theme: base.theme,
                        duration_ms: base.duration_ms,
                        author: "я".to_owned(),
                        caption: String::new(),
                        likes: 0,
                        comments: 0,
                        liked: false,
                        saved: false,
                        following: false,
                        progress: time / duration,
                        sound_name: String::new(),
                        disc_angle: now as f32 * 1.6,
                        avatar: [120, 120, 120],
                    });
                }
                ui.ctx().request_repaint();
            } else if let Some(entry) = entry.as_ref() {
                self.ensure_sound(entry);

                if self.last_viewed != Some(entry.video_id) {
                    if let Err(err) = self.db.record_view(entry.video_id, 0) {
                        eprintln!("westfolk: просмотр не записался: {err}");
                    }
                    self.last_viewed = Some(entry.video_id);
                }

                if let Some(video) = self.video.as_ref() {
                    let duration = (entry.composition.duration_ms() as f32 / 1000.0).max(0.1);
                    let elapsed = (now - self.feed.started).max(0.0) as f32;
                    let time = elapsed % duration;

                    video.render(
                        render_state,
                        &entry.composition,
                        FrameOptions {
                            time,
                            smoothness: self.settings.smoothness,
                        },
                    );

                    feed_frame = Some(FeedFrame {
                        texture: video.texture_id,
                        theme: entry.composition.theme(),
                        duration_ms: entry.composition.duration_ms(),
                        author: entry.author_name.clone(),
                        caption: entry.caption.clone(),
                        likes: state.likes,
                        comments: state.comments,
                        liked: state.liked,
                        saved: state.saved,
                        following: state.following,
                        progress: time / duration,
                        sound_name: entry.sound_name.clone(),
                        disc_angle: now as f32 * 1.6,
                        avatar: avatar_color(&entry.author_key),
                    });
                }
                ui.ctx().request_repaint();
            }
        }

        let outcome = shell::show(
            ui,
            &mut self.shell,
            shell::View {
                settings: &mut self.settings,
                seed_hex: &self.seed_hex,
                epoch: self.epoch,
                frame: feed_frame,
                sheet: self.sheet.as_mut(),
                profile: self.profile.as_ref(),
                icons: Some(&self.icons),
                editor: self.editor.as_mut(),
                editor_frame,
                search: Some(&mut self.search),
                inbox: Some((&self.inbox, now_unix())),
                collection: self.collection.as_ref(),
                share: self.share.as_mut(),
                panel_comments: Some(&self.panel_comments),
            },
        );

        if let Some(action) = outcome.feed.action {
            if let Some(entry) = entry.as_ref() {
                self.apply_action(action, entry);
            }
        }

        match outcome.profile {
            Some(ProfileAction::Follow) => {
                let following = self
                    .profile
                    .as_ref()
                    .map(|profile| profile.following_author)
                    .unwrap_or(false);
                if let Err(err) = self
                    .db
                    .set_follow(self.user_id, self.profile_author, !following)
                {
                    eprintln!("westfolk: подписка не сохранилась: {err}");
                }
                self.open_profile(self.profile_author);
            }
            None => {}
        }

        match outcome.nav_clicked {
            Some(Nav::Profile) => self.open_profile(self.user_id),
            Some(Nav::Inbox) => self.open_inbox(),
            Some(Nav::Friends) => self.shell.screen = Screen::Search,
            Some(Nav::Home) => self.shell.screen = Screen::Feed,
            Some(Nav::Create) => {
                let key = WorldSeed::random().key();
                self.editor = Some(EditorState::from_params(VideoParams::from_key(&key)));
                self.editor_started = 0.0;
                self.shell.screen = Screen::Editor;
            }
            _ => {}
        }

        match outcome.editor {
            Some(westfolk_ui::screens::editor::EditorAction::Publish) => self.publish(),
            Some(westfolk_ui::screens::editor::EditorAction::PreviewSound) => {
                if let Some(editor) = self.editor.as_ref() {
                    let recipe = editor.sound;
                    let buffer = self.sound_buffer(&recipe);
                    if let Some(audio) = &self.audio {
                        audio.set_volume(self.settings.volume);
                        audio.play(buffer);
                    }
                    self.current_sound = None;
                }
            }
            None => {}
        }

        match outcome.search {
            Some(SearchAction::OpenAuthor(author_id)) => self.open_profile(author_id),
            Some(SearchAction::OpenVideo(video_id)) => self.open_video(video_id),
            Some(SearchAction::OpenTag(tag)) => self.open_tag(&tag),
            None => {}
        }

        if let Some(CollectionAction::OpenVideo(video_id)) = outcome.collection {
            self.open_video(video_id);
        }

        if let Some(InboxAction::OpenVideo(video_id)) = outcome.inbox {
            self.open_video(video_id);
        }

        match outcome.feed.share {
            ShareOutcome::Close => self.share = None,
            ShareOutcome::CopyLink => {
                if let Some(entry) = entry.as_ref() {
                    ui.ctx()
                        .copy_text(format!("westfolk://video/{}", entry.video_id));
                    if let Some(share) = self.share.as_mut() {
                        share.status = Some("код скопирован".to_owned());
                    }
                }
            }
            ShareOutcome::Download => {
                if let Some(entry) = entry.as_ref() {
                    self.pending_download = Some(entry.video_id);
                    if let Some(share) = self.share.as_mut() {
                        share.status = Some("рендерю кадры…".to_owned());
                    }
                }
            }
            ShareOutcome::None => {}
        }

        match outcome.feed.comments {
            CommentsOutcome::Close => self.sheet = None,
            CommentsOutcome::Send => {
                if let Some(entry) = entry.as_ref() {
                    self.send_comment(entry.video_id);
                }
            }
            CommentsOutcome::None => {}
        }

        if outcome.settings_changed {
            match self.db.save_settings(&self.settings) {
                Ok(saved) => {
                    self.settings = saved;
                    if let Some(audio) = &self.audio {
                        audio.set_volume(self.settings.volume);
                    }
                    self.reload_feed();
                }
                Err(err) => eprintln!("westfolk: настройки не сохранились: {err}"),
            }
        }
    }
}

/// Линейный цвет палитры в байты sRGB для плиток профиля.
fn srgb_bytes(color: [f32; 3]) -> [u8; 3] {
    let convert = |value: f32| {
        let value = value.clamp(0.0, 1.0);
        let srgb = if value <= 0.003_130_8 {
            value * 12.92
        } else {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        };
        (srgb * 255.0).round() as u8
    };
    [convert(color[0]), convert(color[1]), convert(color[2])]
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

/// Цвет аватарки из ключа автора: пока авторы не рисуют настоящие.
fn avatar_color(author_key: &str) -> [u8; 3] {
    let mut hash = 2_166_136_261u32;
    for byte in author_key.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    [
        90 + (hash % 120) as u8,
        90 + ((hash >> 8) % 120) as u8,
        90 + ((hash >> 16) % 120) as u8,
    ]
}
