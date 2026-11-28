//! 2D software RGBA canvas and system TTF font rasterizer for print-ready A4 PDF pages.

use super::pdf::{PAGE_H, PAGE_W};
use flate2::{write::ZlibEncoder, Compression};
use fontdue::{Font, FontSettings};
use std::{fs, io::Write};

pub type Rgba = (u8, u8, u8, u8);
pub type Rgb = (u8, u8, u8);

pub const INK_DARK: Rgb = (24, 31, 42);
pub const INK_MUTED: Rgb = (100, 112, 128);
pub const CARD_BG: Rgba = (248, 250, 252, 255);
pub const BORDER_LIGHT: Rgba = (224, 230, 238, 255);

pub const ACCENT_GOLD: Rgba = (234, 179, 8, 255);
pub const GREEN: Rgba = (22, 163, 74, 255);
pub const BLUE: Rgba = (37, 99, 235, 255);
pub const ORANGE: Rgba = (234, 88, 12, 255);
pub const RED: Rgba = (220, 38, 38, 255);
pub const PURPLE: Rgba = (124, 58, 237, 255);
pub const SLATE: Rgba = (148, 163, 184, 255);

pub struct Canvas {
    pixels: Vec<u8>,
    fonts: Vec<Font>,
}

impl Canvas {
    pub fn new() -> Result<Self, String> {
        let fonts = load_system_fonts();
        if fonts.is_empty() {
            return Err("No readable TrueType system fonts found for PDF rendering.".to_string());
        }
        let len = (PAGE_W as usize) * (PAGE_H as usize) * 4;
        Ok(Self {
            pixels: vec![255u8; len],
            fonts,
        })
    }

    pub fn reset_page(&mut self) {
        self.pixels.fill(255);
    }

    pub fn encode_rgb_flate(&self) -> Result<Vec<u8>, String> {
        let px_count = (PAGE_W as usize) * (PAGE_H as usize);
        let mut rgb = Vec::with_capacity(px_count * 3);
        for chunk in self.pixels.chunks_exact(4) {
            rgb.push(chunk[0]);
            rgb.push(chunk[1]);
            rgb.push(chunk[2]);
        }
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(&rgb)
            .map_err(|e| format!("PDF compression failed: {e}"))?;
        encoder
            .finish()
            .map_err(|e| format!("PDF stream finalize failed: {e}"))
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, c: Rgba) {
        if x < 0 || y < 0 || x >= PAGE_W as i32 || y >= PAGE_H as i32 || c.3 == 0 {
            return;
        }
        let idx = ((y as usize) * (PAGE_W as usize) + (x as usize)) * 4;
        if c.3 == 255 {
            self.pixels[idx] = c.0;
            self.pixels[idx + 1] = c.1;
            self.pixels[idx + 2] = c.2;
            self.pixels[idx + 3] = 255;
        } else {
            let a = c.3 as u32;
            let inv = 255 - a;
            self.pixels[idx] = ((c.0 as u32 * a + self.pixels[idx] as u32 * inv) / 255) as u8;
            self.pixels[idx + 1] =
                ((c.1 as u32 * a + self.pixels[idx + 1] as u32 * inv) / 255) as u8;
            self.pixels[idx + 2] =
                ((c.2 as u32 * a + self.pixels[idx + 2] as u32 * inv) / 255) as u8;
            self.pixels[idx + 3] = 255;
        }
    }

    pub fn draw_rgba_image(&mut self, rgba: &[u8], img_w: u32, img_h: u32, dst_x: f32, dst_y: f32, dst_size: f32) {
        let scale_x = img_w as f32 / dst_size;
        let scale_y = img_h as f32 / dst_size;
        let x0 = dst_x.floor() as i32;
        let y0 = dst_y.floor() as i32;
        let x1 = (dst_x + dst_size).ceil() as i32;
        let y1 = (dst_y + dst_size).ceil() as i32;
        for py in y0..y1 {
            for px in x0..x1 {
                let sx = (((px as f32 - dst_x) * scale_x) as u32).min(img_w - 1);
                let sy = (((py as f32 - dst_y) * scale_y) as u32).min(img_h - 1);
                let si = ((sy * img_w + sx) * 4) as usize;
                self.blend_px(px, py, (rgba[si], rgba[si + 1], rgba[si + 2], rgba[si + 3]));
            }
        }
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        let x0 = x.round() as i32;
        let y0 = y.round() as i32;
        let x1 = (x + w).round() as i32;
        let y1 = (y + h).round() as i32;
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_px(px, py, c);
            }
        }
    }

    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) {
        let r = r.min(w * 0.5).min(h * 0.5);
        let x0 = x.floor() as i32;
        let y0 = y.floor() as i32;
        let x1 = (x + w).ceil() as i32;
        let y1 = (y + h).ceil() as i32;

        for py in y0..y1 {
            for px in x0..x1 {
                let cx = (px as f32 + 0.5).clamp(x + r, x + w - r);
                let cy = (py as f32 + 0.5).clamp(y + r, y + h - r);
                let dist = (px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy);
                let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = ((c.3 as f32) * cov).round() as u8;
                    self.blend_px(px, py, (c.0, c.1, c.2, a));
                }
            }
        }
    }

    pub fn stroke_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        thickness: f32,
        c: Rgba,
    ) {
        let r = r.min(w * 0.5).min(h * 0.5);
        let x0 = x.floor() as i32;
        let y0 = y.floor() as i32;
        let x1 = (x + w).ceil() as i32;
        let y1 = (y + h).ceil() as i32;

        for py in y0..y1 {
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                let cx = fx.clamp(x + r, x + w - r);
                let cy = fy.clamp(y + r, y + h - r);
                let dist = (fx - cx).hypot(fy - cy);
                let outer = (r + 0.5 - dist).clamp(0.0, 1.0);
                let inner = (r - thickness + 0.5 - dist).clamp(0.0, 1.0);
                let cov = (outer - inner).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = ((c.3 as f32) * cov).round() as u8;
                    self.blend_px(px, py, (c.0, c.1, c.2, a));
                }
            }
        }
    }

    pub fn draw_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thickness: f32, c: Rgba) {
        let half = thickness * 0.5;
        let min_x = x0.min(x1).floor() as i32 - 2;
        let max_x = x0.max(x1).ceil() as i32 + 2;
        let min_y = y0.min(y1).floor() as i32 - 2;
        let max_y = y0.max(y1).ceil() as i32 + 2;

        let dx = x1 - x0;
        let dy = y1 - y0;
        let len_sq = dx * dx + dy * dy;

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                let t = if len_sq <= 1e-6 {
                    0.0
                } else {
                    (((fx - x0) * dx + (fy - y0) * dy) / len_sq).clamp(0.0, 1.0)
                };
                let proj_x = x0 + t * dx;
                let proj_y = y0 + t * dy;
                let dist = (fx - proj_x).hypot(fy - proj_y);
                let cov = (half + 0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = ((c.3 as f32) * cov).round() as u8;
                    self.blend_px(px, py, (c.0, c.1, c.2, a));
                }
            }
        }
    }

    pub fn fill_donut_arc(
        &mut self,
        cx: f32,
        cy: f32,
        inner_r: f32,
        outer_r: f32,
        start_angle: f32,
        end_angle: f32,
        c: Rgba,
    ) {
        let sweep = end_angle - start_angle;
        if sweep <= 0.001 {
            return;
        }
        let x0 = (cx - outer_r - 2.0).floor() as i32;
        let y0 = (cy - outer_r - 2.0).floor() as i32;
        let x1 = (cx + outer_r + 2.0).ceil() as i32;
        let y1 = (cy + outer_r + 2.0).ceil() as i32;
        let tau = std::f32::consts::TAU;

        for py in y0..=y1 {
            for px in x0..=x1 {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let dist = dx.hypot(dy);
                let outer_cov = (outer_r + 0.5 - dist).clamp(0.0, 1.0);
                let inner_cov = (dist - inner_r + 0.5).clamp(0.0, 1.0);
                let ring_cov = outer_cov.min(inner_cov);
                if ring_cov <= 0.0 {
                    continue;
                }
                let mut ang = dy.atan2(dx);
                if ang < 0.0 {
                    ang += tau;
                }
                let mut rel = ang - start_angle;
                while rel < 0.0 {
                    rel += tau;
                }
                while rel >= tau {
                    rel -= tau;
                }
                if rel <= sweep {
                    let a = ((c.3 as f32) * ring_cov).round() as u8;
                    self.blend_px(px, py, (c.0, c.1, c.2, a));
                }
            }
        }
    }

    fn pick_font(&self, ch: char) -> &Font {
        for f in &self.fonts {
            if f.lookup_glyph_index(ch) != 0 {
                return f;
            }
        }
        &self.fonts[0]
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        max_w: f32,
        size: f32,
        line_h: f32,
        bold: bool,
        color: Rgb,
        paint: bool,
    ) -> (f32, f32) {
        let mut cursor_x = 0.0_f32;
        let mut cursor_y = 0.0_f32;
        let mut max_line_w = 0.0_f32;

        for ch in text.chars() {
            if ch == '\n' {
                max_line_w = max_line_w.max(cursor_x);
                cursor_x = 0.0;
                cursor_y += line_h;
                continue;
            }
            if ch.is_control() {
                continue;
            }
            let font = self.pick_font(ch);
            let (metrics, bitmap) = font.rasterize(ch, size);
            let adv = metrics.advance_width;

            if cursor_x > 0.0 && cursor_x + adv > max_w {
                max_line_w = max_line_w.max(cursor_x);
                cursor_x = 0.0;
                cursor_y += line_h;
            }

            if paint && metrics.width > 0 && metrics.height > 0 {
                let baseline = y + cursor_y + size * 0.82;
                let gx = (x + cursor_x + metrics.xmin as f32).round() as i32;
                let gy = (baseline - metrics.height as f32 - metrics.ymin as f32).round() as i32;

                for row in 0..metrics.height {
                    for col in 0..metrics.width {
                        let alpha = bitmap[row * metrics.width + col];
                        if alpha > 0 {
                            self.blend_px(gx + col as i32, gy + row as i32, (color.0, color.1, color.2, alpha));
                            if bold {
                                self.blend_px(
                                    gx + col as i32 + 1,
                                    gy + row as i32,
                                    (color.0, color.1, color.2, alpha / 2),
                                );
                            }
                        }
                    }
                }
            }
            cursor_x += adv;
        }

        max_line_w = max_line_w.max(cursor_x);
        let total_h = if text.is_empty() { 0.0 } else { cursor_y + line_h };
        (max_line_w, total_h)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_centered(
        &mut self,
        text: &str,
        center_x: f32,
        y: f32,
        max_w: f32,
        size: f32,
        line_h: f32,
        bold: bool,
        color: Rgb,
    ) {
        let (w, _) = self.draw_text(text, 0.0, 0.0, max_w, size, line_h, bold, color, false);
        let sx = (center_x - w * 0.5).max(center_x - max_w * 0.5);
        self.draw_text(text, sx, y, max_w, size, line_h, bold, color, true);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_right(
        &mut self,
        text: &str,
        right_x: f32,
        y: f32,
        max_w: f32,
        size: f32,
        line_h: f32,
        bold: bool,
        color: Rgb,
    ) {
        let (w, _) = self.draw_text(text, 0.0, 0.0, max_w, size, line_h, bold, color, false);
        let sx = (right_x - w).max(right_x - max_w);
        self.draw_text(text, sx, y, max_w, size, line_h, bold, color, true);
    }
}

fn load_system_fonts() -> Vec<Font> {
    let candidates: &[&str] = &[
        // Windows (Segoe UI + Leelawadee UI for Khmer script)
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\leelawui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        // macOS
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/System/Library/Fonts/Supplemental/Khmer MN.ttc",
        "/System/Library/Fonts/Helvetica.ttc",
        // Linux
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansKhmer-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansKhmer-Regular.ttf",
    ];

    let mut loaded = Vec::new();
    for path in candidates {
        if let Ok(bytes) = fs::read(path) {
            if let Ok(font) = Font::from_bytes(bytes, FontSettings::default()) {
                loaded.push(font);
            }
        }
    }
    loaded
}