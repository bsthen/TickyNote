// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod models;
mod report;
mod ui;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    install_panic_log();

    // Force CPU-only software rendering (0% GPU / never wakes discrete NVIDIA GPUs).
    slint::BackendSelector::new()
        .renderer_name("software".into())
        .select()?;

    let state = models::AppState::load();
    ui::run(state)?;
    Ok(())
}

fn log_path() -> std::path::PathBuf {
    let mut p = models::AppState::data_path();
    p.set_file_name("error.log");
    p
}

fn log_error(msg: &str) {
    use std::io::Write;
    let path = log_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "[{}] {msg}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

fn install_panic_log() {
    std::panic::set_hook(Box::new(|info| {
        log_error(&format!("panic: {info}"));
    }));
}