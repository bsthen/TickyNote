// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod models;

use eframe::egui;

fn main() -> eframe::Result {
    let state = models::AppState::load();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("TickyNote")
        .with_inner_size(app::MINIMAL_SIZE)
        .with_min_inner_size([280.0, 360.0])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(true);
    if state.pinned {
        viewport = viewport.with_always_on_top();
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "TickyNote",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(app::StickyApp::new(state)))
        }),
    )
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
