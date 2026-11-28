// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod models;

use eframe::egui;

fn main() -> eframe::Result {
    let state = models::AppState::load();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(concat!("TickyNote v", env!("CARGO_PKG_VERSION")))
        .with_has_shadow(false)
        .with_inner_size(app::MINIMAL_SIZE)
        .with_min_inner_size([280.0, 360.0])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(true);
    if state.pinned {
        viewport = viewport.with_always_on_top();
    }
    // Window / taskbar icon from assets/logo.png.
    if let Some(rgba) = app::logo_rgba(128) {
        viewport = viewport.with_icon(egui::IconData { rgba, width: 128, height: 128 });
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    install_panic_log();

    let result = eframe::run_native(
        "TickyNote",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            let hwnd = native_window_handle(cc);
            Ok(Box::new(app::StickyApp::new(state, &cc.egui_ctx, hwnd)))
        }),
    );

    if let Err(err) = &result {
        log_error(&format!("startup failed: {err}"));
    }
    result
}

/// Win32 `HWND` of the window (Windows only); 0 on other platforms.
#[cfg(windows)]
fn native_window_handle(cc: &eframe::CreationContext<'_>) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}

#[cfg(not(windows))]
fn native_window_handle(_cc: &eframe::CreationContext<'_>) -> isize {
    0
}

/// Path of `error.log`, next to `tasks.json`.
fn log_path() -> std::path::PathBuf {
    let mut p = models::AppState::data_path();
    p.set_file_name("error.log");
    p
}

/// Appends a line to `error.log`. Release builds on Windows have no console,
/// so this is the only way to see why the app failed to start.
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

/// Appends system Unicode / emoji fonts after egui's bundled ones so symbols and
/// emoji never fall back to empty boxes. Only outline (monochrome) fonts are used
/// because egui cannot rasterise colour bitmap emoji fonts.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let candidates: &[&str] = &[
        // Windows
        r"C:\Windows\Fonts\seguiemj.ttf",
        r"C:\Windows\Fonts\seguisym.ttf",
        // macOS
        "/System/Library/Fonts/Apple Symbols.ttf",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        // Linux (common distro locations)
        "/usr/share/fonts/truetype/noto/NotoEmoji-Regular.ttf",
        "/usr/share/fonts/noto/NotoEmoji-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoEmoji-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/symbola/Symbola.ttf",
    ];

    for (i, path) in candidates.iter().enumerate() {
        let Ok(meta) = std::fs::metadata(path) else {
            continue;
        };
        if meta.len() > 32 * 1024 * 1024 {
            continue;
        }
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let name = format!("system_fallback_{i}");
        fonts
            .font_data
            .insert(name.clone(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push(name.clone());
        }
    }

    ctx.set_fonts(fonts);
}
