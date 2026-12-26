mod app;
mod audio;
mod state;
mod ui_components;

use kiban_types::{GameKind, ThemePreference};

#[derive(Debug, Default, Clone, Copy)]
pub struct LaunchOptions {
    pub initial_game: Option<GameKind>,
    pub theme_override: Option<ThemePreference>,
    pub qa_demo_board: bool,
    pub qa_demo_annotations: bool,
}

fn parse_launch_options() -> LaunchOptions {
    let mut opts = LaunchOptions::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--chess" | "chess" => opts.initial_game = Some(GameKind::Chess),
            "--shogi" | "shogi" => opts.initial_game = Some(GameKind::Shogi),
            "--qa-board" => opts.qa_demo_board = true,
            "--qa-annotations" => {
                opts.qa_demo_board = true;
                opts.qa_demo_annotations = true;
            }
            "--theme" => {
                if let Some(val) = args.get(i + 1) {
                    opts.theme_override = ThemePreference::from_cli_str(val);
                    i += 1;
                }
            }
            other => {
                if let Some(val) = other.strip_prefix("--theme=") {
                    opts.theme_override = ThemePreference::from_cli_str(val);
                }
            }
        }
        i += 1;
    }
    opts
}

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let launch = parse_launch_options();
    let (app_id, title) = match launch.initial_game {
        Some(GameKind::Chess) => ("kiban-chess", "Kiban · Ajedrez"),
        Some(GameKind::Shogi) => ("kiban-shogi", "Kiban · Shogi"),
        None => ("kiban", "Kiban 棋盤 — Ajedrez & Shogi"),
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(app_id)
            .with_title(title)
            .with_inner_size([1180.0, 720.0])
            .with_min_inner_size([620.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        app_id,
        options,
        Box::new(move |cc| Ok(Box::new(app::KibanApp::new(cc, launch)))),
    )
}
