// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use clap::Parser;
use lobbyguard::{gui, policy::Mode, theme};

#[derive(Parser)]
#[command(version, about = "Session firewall for GTA Online (Legacy, PC).")]
struct Cli {
    /// Config file [default: config.toml next to lobbyguard.exe]
    #[arg(short, long)]
    config: Option<PathBuf>,
    /// Mode to start in (overrides the start-up mode from the config)
    #[arg(short, long, value_enum)]
    mode: Option<Mode>,
}

fn main() -> eframe::Result<()> {
    let cli = Cli::parse();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("lobbyguard")
            .with_inner_size([1120.0, 700.0])
            .with_min_inner_size([900.0, 560.0])
            .with_icon(theme::app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "lobbyguard",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(gui::GuiApp::new(cli.config, cli.mode)))
        }),
    )
}
