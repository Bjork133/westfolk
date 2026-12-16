//! westfolk — оффлайн-мир видео, который живёт из одного зерна.

use eframe::egui;
use westfolk_core::{Settings, WorldSeed};
use westfolk_db::{Db, World, default_db_path};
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

struct Westfolk {
    shell: Shell,
    settings: Settings,
    db: Db,
    seed_hex: String,
    epoch: i64,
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
        }
    }
}

impl eframe::App for Westfolk {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let changed = shell::show(
            ui,
            &mut self.shell,
            &mut self.settings,
            &self.seed_hex,
            self.epoch,
        );

        if changed {
            match self.db.save_settings(&self.settings) {
                Ok(saved) => self.settings = saved,
                Err(err) => eprintln!("westfolk: настройки не сохранились: {err}"),
            }
        }
    }
}
