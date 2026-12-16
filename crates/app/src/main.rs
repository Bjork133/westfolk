//! westfolk — оффлайн-мир видео, который живёт из одного зерна.

use eframe::egui;
use westfolk_ui::Lang;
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
}

impl Westfolk {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::DARK.apply(&cc.egui_ctx);
        Self {
            shell: Shell::new(Lang::from_system()),
        }
    }
}

impl eframe::App for Westfolk {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        shell::show(ui, &mut self.shell);
    }
}
