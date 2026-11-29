//! True Vector PDF 1.4 page builder & multi-page document serializer (A4: 595.28 × 841.89 pt).

use super::fonts::{FontBook, ShapedGlyph};
use flate2::{write::ZlibEncoder, Compression};
use std::{fmt::Write as FmtWrite, io::Write as IoWrite};

pub const PAGE_W: f32 = 595.28;
pub const PAGE_H: f32 = 841.89;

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

pub struct VectorPage {
    ops: String,
    pub uses_logo: bool,
}

impl VectorPage {
    pub fn new() -> Self {
        Self {
            ops: String::with_capacity(16 * 1024),
            uses_logo: false,
        }
    }

    fn set_fill_rgba(&mut self, c: Rgba) {
        let (r, g, b) = blend_on_white(c);
        let _ = writeln!(
            self.ops,
            "{:.4} {:.4} {:.4} rg",
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0
        );
    }

    fn set_stroke_rgba(&mut self, c: Rgba) {
        let (r, g, b) = blend_on_white(c);
        let _ = writeln!(
            self.ops,
            "{:.4} {:.4} {:.4} RG",
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0
        );
    }

    pub fn draw_logo(&mut self, x: f32, y: f32, size: f32) {
        self.uses_logo = true;
        let py = PAGE_H - y - size;
        let _ = writeln!(self.ops, "q {size:.2} 0 0 {size:.2} {x:.2} {py:.2} cm /Im0 Do Q");
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        self.set_fill_rgba(c);
        let py = PAGE_H - y - h;
        let _ = writeln!(self.ops, "{x:.2} {py:.2} {w:.2} {h:.2} re f");
    }

    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) {
        self.set_fill_rgba(c);
        self.rounded_rect_path(x, y, w, h, r);
        self.ops.push_str("h f\n");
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
        self.set_stroke_rgba(c);
        let _ = writeln!(self.ops, "{thickness:.2} w");
        self.rounded_rect_path(x, y, w, h, r);
        self.ops.push_str("h S\n");
    }

    fn rounded_rect_path(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let r = r.min(w * 0.5).min(h * 0.5);
        let k = 0.552_284_8 * r;
        let left = x;
        let right = x + w;
        let top = PAGE_H - y;
        let bottom = PAGE_H - (y + h);

        let _ = writeln!(self.ops, "{:.2} {:.2} m", left + r, top);
        let _ = writeln!(self.ops, "{:.2} {:.2} l", right - r, top);
        let _ = writeln!(
            self.ops,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
            right - r + k,
            top,
            right,
            top - r + k,
            right,
            top - r
        );
        let _ = writeln!(self.ops, "{:.2} {:.2} l", right, bottom + r);
        let _ = writeln!(
            self.ops,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
            right,
            bottom + r - k,
            right - r + k,
            bottom,
            right - r,
            bottom
        );
        let _ = writeln!(self.ops, "{:.2} {:.2} l", left + r, bottom);
        let _ = writeln!(
            self.ops,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
            left + r - k,
            bottom,
            left,
            bottom + r - k,
            left,
            bottom + r
        );
        let _ = writeln!(self.ops, "{:.2} {:.2} l", left, top - r);
        let _ = writeln!(
            self.ops,
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
            left,
            top - r + k,
            left + r - k,
            top,
            left + r,
            top
        );
    }

    pub fn draw_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thickness: f32, c: Rgba) {
        self.set_stroke_rgba(c);
        let py0 = PAGE_H - y0;
        let py1 = PAGE_H - y1;
        let _ = writeln!(self.ops, "{thickness:.2} w {x0:.2} {py0:.2} m {x1:.2} {py1:.2} l S");
    }

    /// Draws a pure vector annular (donut) ring sector using cubic Bezier circle approximations.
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
        self.set_fill_rgba(c);
        let py_c = PAGE_H - cy;

        let pa0 = -start_angle;
        let pa1 = -end_angle;

        let ox0 = cx + outer_r * pa0.cos();
        let oy0 = py_c + outer_r * pa0.sin();
        let _ = writeln!(self.ops, "{ox0:.3} {oy0:.3} m");

        self.append_bezier_arc(cx, py_c, outer_r, pa0, pa1);

        let ix1 = cx + inner_r * pa1.cos();
        let iy1 = py_c + inner_r * pa1.sin();
        let _ = writeln!(self.ops, "{ix1:.3} {iy1:.3} l");

        self.append_bezier_arc(cx, py_c, inner_r, pa1, pa0);
        self.ops.push_str("h f\n");
    }

    fn append_bezier_arc(&mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) {
        let total = a1 - a0;
        let steps = ((total.abs() / std::f32::consts::FRAC_PI_2).ceil() as usize).max(1);
        let dt = total / steps as f32;
        let alpha = (4.0 / 3.0) * (dt * 0.25).tan();

        for s in 0..steps {
            let t0 = a0 + dt * s as f32;
            let t1 = t0 + dt;

            let p0x = cx + r * t0.cos();
            let p0y = cy + r * t0.sin();
            let p1x = p0x - alpha * r * t0.sin();
            let p1y = p0y + alpha * r * t0.cos();

            let p3x = cx + r * t1.cos();
            let p3y = cy + r * t1.sin();
            let p2x = p3x + alpha * r * t1.sin();
            let p2y = p3y - alpha * r * t1.cos();

            let _ = writeln!(
                self.ops,
                "{p1x:.3} {p1y:.3} {p2x:.3} {p2y:.3} {p3x:.3} {p3y:.3} c"
            );
        }
    }

    fn emit_shaped_line(
        ops: &mut String,
        glyphs: &[ShapedGlyph],
        sx: f32,
        ly: f32,
        size: f32,
        color: Rgb,
    ) {
        if glyphs.is_empty() {
            return;
        }
        let baseline_py = PAGE_H - (ly + size * 0.80);
        let _ = writeln!(
            ops,
            "BT {:.4} {:.4} {:.4} rg 1 0 0 1 {:.2} {:.2} Tm",
            color.0 as f32 / 255.0,
            color.1 as f32 / 255.0,
            color.2 as f32 / 255.0,
            sx,
            baseline_py
        );

        let mut cur_font: Option<usize> = None;
        let mut cur_rise: f32 = 0.0;
        let mut tj_buf = String::new();

        let flush_tj = |ops: &mut String, buf: &mut String| {
            if !buf.is_empty() {
                let _ = writeln!(ops, "[{buf}] TJ");
                buf.clear();
            }
        };

        for g in glyphs {
            if cur_font != Some(g.font_idx) {
                flush_tj(ops, &mut tj_buf);
                cur_font = Some(g.font_idx);
                let _ = writeln!(ops, "/F{} {size:.2} Tf", g.font_idx);
            }
            if (g.y_off_pt - cur_rise).abs() > 0.05 {
                flush_tj(ops, &mut tj_buf);
                cur_rise = g.y_off_pt;
                let _ = writeln!(ops, "{cur_rise:.2} Ts");
            }

            let adj_before = (-g.x_off_1000).round() as i32;
            if adj_before != 0 {
                let _ = write!(tj_buf, "{adj_before} ");
            }
            let _ = write!(tj_buf, "<{:04X}> ", g.gid);

            let adj_after = (g.w_1000 as f32 + g.x_off_1000 - g.shaped_adv_1000).round() as i32;
            if adj_after != 0 {
                let _ = write!(tj_buf, "{adj_after} ");
            }
        }

        flush_tj(ops, &mut tj_buf);
        if cur_rise.abs() > 0.05 {
            ops.push_str("0 Ts\n");
        }
        ops.push_str("ET\n");
    }

    /// Measures or draws OpenType-shaped Unicode text (`BT ... ET`) with word-aware wrapping.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &mut self,
        fonts: &mut FontBook,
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
        if text.is_empty() {
            return (0.0, 0.0);
        }

        let mut cursor_y = 0.0_f32;
        let mut max_line_w = 0.0_f32;
        let mut line_count = 0usize;

        for raw_line in text.split('\n') {
            let clean_line: String = raw_line.chars().filter(|c| !c.is_control()).collect();
            if clean_line.is_empty() {
                cursor_y += line_h;
                line_count += 1;
                continue;
            }

            // Tokenize preserving spaces so Khmer syllables are shaped intact
            let mut tokens: Vec<String> = Vec::new();
            let mut cur_tok = String::new();
            let mut in_space = false;
            for ch in clean_line.chars() {
                let is_sp = ch == ' ';
                if cur_tok.is_empty() {
                    in_space = is_sp;
                    cur_tok.push(ch);
                } else if is_sp == in_space {
                    cur_tok.push(ch);
                } else {
                    tokens.push(std::mem::take(&mut cur_tok));
                    in_space = is_sp;
                    cur_tok.push(ch);
                }
            }
            if !cur_tok.is_empty() {
                tokens.push(cur_tok);
            }

            let mut line_glyphs: Vec<ShapedGlyph> = Vec::new();
            let mut line_w = 0.0_f32;

            for tok in tokens {
                let tok_glyphs = fonts.shape_text(&tok, size, bold, paint);
                let tok_w: f32 = tok_glyphs.iter().map(|g| g.adv_pt).sum();

                if line_w > 0.0 && line_w + tok_w > max_w {
                    if paint {
                        Self::emit_shaped_line(
                            &mut self.ops,
                            &line_glyphs,
                            x,
                            y + cursor_y,
                            size,
                            color,
                        );
                    }
                    max_line_w = max_line_w.max(line_w);
                    cursor_y += line_h;
                    line_count += 1;
                    line_glyphs.clear();
                    line_w = 0.0;

                    if tok.trim().is_empty() {
                        continue;
                    }
                }

                if tok_w > max_w && line_w == 0.0 {
                    // Long unbroken token: wrap at glyph cluster boundaries
                    for g in tok_glyphs {
                        if line_w > 0.0 && line_w + g.adv_pt > max_w {
                            if paint {
                                Self::emit_shaped_line(
                                    &mut self.ops,
                                    &line_glyphs,
                                    x,
                                    y + cursor_y,
                                    size,
                                    color,
                                );
                            }
                            max_line_w = max_line_w.max(line_w);
                            cursor_y += line_h;
                            line_count += 1;
                            line_glyphs.clear();
                            line_w = 0.0;
                        }
                        line_w += g.adv_pt;
                        line_glyphs.push(g);
                    }
                } else {
                    line_w += tok_w;
                    line_glyphs.extend(tok_glyphs);
                }
            }

            if paint && !line_glyphs.is_empty() {
                Self::emit_shaped_line(&mut self.ops, &line_glyphs, x, y + cursor_y, size, color);
            }
            max_line_w = max_line_w.max(line_w);
            cursor_y += line_h;
            line_count += 1;
        }

        let total_h = if line_count == 0 { 0.0 } else { cursor_y };
        (max_line_w, total_h)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_centered(
        &mut self,
        fonts: &mut FontBook,
        text: &str,
        center_x: f32,
        y: f32,
        max_w: f32,
        size: f32,
        line_h: f32,
        bold: bool,
        color: Rgb,
    ) {
        let (w, _) = self.draw_text(fonts, text, 0.0, 0.0, max_w, size, line_h, bold, color, false);
        let sx = (center_x - w * 0.5).max(center_x - max_w * 0.5);
        self.draw_text(fonts, text, sx, y, max_w, size, line_h, bold, color, true);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_right(
        &mut self,
        fonts: &mut FontBook,
        text: &str,
        right_x: f32,
        y: f32,
        max_w: f32,
        size: f32,
        line_h: f32,
        bold: bool,
        color: Rgb,
    ) {
        let (w, _) = self.draw_text(fonts, text, 0.0, 0.0, max_w, size, line_h, bold, color, false);
        let sx = (right_x - w).max(right_x - max_w);
        self.draw_text(fonts, text, sx, y, max_w, size, line_h, bold, color, true);
    }
}

fn blend_on_white(c: Rgba) -> Rgb {
    if c.3 == 255 {
        (c.0, c.1, c.2)
    } else {
        let a = c.3 as u32;
        let inv = 255 - a;
        (
            ((c.0 as u32 * a + 255 * inv) / 255) as u8,
            ((c.1 as u32 * a + 255 * inv) / 255) as u8,
            ((c.2 as u32 * a + 255 * inv) / 255) as u8,
        )
    }
}

fn flate_bytes(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(data)
        .map_err(|e| format!("Stream compression failed: {e}"))?;
    enc.finish()
        .map_err(|e| format!("Stream finalize failed: {e}"))
}

/// Serializes vector pages, embedded CIDFonts, `ToUnicode` CMaps, and optional logo XObject into a PDF 1.4 file.
pub fn assemble_vector_pdf(
    pages: &[VectorPage],
    fonts: &FontBook,
    logo: Option<(&[u8], u32, u32)>,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(128 * 1024);
    let mut offsets: Vec<usize> = vec![0];

    let reserve_obj = |offsets: &mut Vec<usize>| -> usize {
        let id = offsets.len();
        offsets.push(0);
        id
    };

    let catalog_id = reserve_obj(&mut offsets);
    let pages_root_id = reserve_obj(&mut offsets);

    struct FontObjIds {
        font_idx: usize,
        type0: usize,
        cid: usize,
        desc: usize,
        file2: usize,
        tounicode: usize,
    }
    let mut font_objs = Vec::new();
    for (idx, f) in fonts.fonts.iter().enumerate() {
        if f.used_glyphs.is_empty() {
            continue;
        }
        font_objs.push(FontObjIds {
            font_idx: idx,
            type0: reserve_obj(&mut offsets),
            cid: reserve_obj(&mut offsets),
            desc: reserve_obj(&mut offsets),
            file2: reserve_obj(&mut offsets),
            tounicode: reserve_obj(&mut offsets),
        });
    }

    let logo_objs = if logo.is_some() && pages.iter().any(|p| p.uses_logo) {
        Some((reserve_obj(&mut offsets), reserve_obj(&mut offsets)))
    } else {
        None
    };

    let mut page_objs = Vec::with_capacity(pages.len());
    for _ in pages {
        page_objs.push((reserve_obj(&mut offsets), reserve_obj(&mut offsets)));
    }

    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    // 1. Catalog
    offsets[catalog_id] = out.len();
    out.extend_from_slice(
        format!("{catalog_id} 0 obj\n<< /Type /Catalog /Pages {pages_root_id} 0 R >>\nendobj\n")
            .as_bytes(),
    );

    // 2. Pages Root
    offsets[pages_root_id] = out.len();
    let kids: String = page_objs
        .iter()
        .map(|(pid, _)| format!("{pid} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    out.extend_from_slice(
        format!(
            "{pages_root_id} 0 obj\n<< /Type /Pages /Kids [{kids}] /Count {} >>\nendobj\n",
            page_objs.len()
        )
        .as_bytes(),
    );

    // 3. Embedded CIDFonts + ToUnicode CMaps
    for fo in &font_objs {
        let f = &fonts.fonts[fo.font_idx];
        let comp_ttf = f.compressed_ttf()?;
        let comp_cmap = f.build_tounicode_cmap()?;

        let mut w_arr = String::from("[");
        for (gid, (_, w)) in &f.used_glyphs {
            let _ = write!(w_arr, "{gid} [{w}] ");
        }
        w_arr.push(']');

        offsets[fo.type0] = out.len();
        out.extend_from_slice(
            format!(
                "{} 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /{} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>\nendobj\n",
                fo.type0, f.ps_name, fo.cid, fo.tounicode
            )
            .as_bytes(),
        );

        offsets[fo.cid] = out.len();
        out.extend_from_slice(
            format!(
                "{} 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {} 0 R /DW 1000 /W {} /CIDToGIDMap /Identity >>\nendobj\n",
                fo.cid, f.ps_name, fo.desc, w_arr
            )
            .as_bytes(),
        );

        offsets[fo.desc] = out.len();
        out.extend_from_slice(
            format!(
                "{} 0 obj\n<< /Type /FontDescriptor /FontName /{} /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {} 0 R >>\nendobj\n",
                fo.desc, f.ps_name, f.bbox[0], f.bbox[1], f.bbox[2], f.bbox[3], f.ascent, f.descent, f.cap_height, fo.file2
            )
            .as_bytes(),
        );

        offsets[fo.file2] = out.len();
        out.extend_from_slice(
            format!(
                "{} 0 obj\n<< /Length {} /Length1 {} /Filter /FlateDecode >>\nstream\n",
                fo.file2,
                comp_ttf.len(),
                f.bytes.len()
            )
            .as_bytes(),
        );
        out.extend_from_slice(&comp_ttf);
        out.extend_from_slice(b"\nendstream\nendobj\n");

        offsets[fo.tounicode] = out.len();
        out.extend_from_slice(
            format!(
                "{} 0 obj\n<< /Length {} /Filter /FlateDecode >>\nstream\n",
                fo.tounicode,
                comp_cmap.len()
            )
            .as_bytes(),
        );
        out.extend_from_slice(&comp_cmap);
        out.extend_from_slice(b"\nendstream\nendobj\n");
    }

    // 4. Optional Logo XObject with SMask transparency
    if let (Some((rgba, w, h)), Some((img_id, smask_id))) = (logo, logo_objs) {
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        let mut alpha = Vec::with_capacity((w * h) as usize);
        for px in rgba.chunks_exact(4) {
            rgb.extend_from_slice(&px[0..3]);
            alpha.push(px[3]);
        }
        let comp_rgb = flate_bytes(&rgb)?;
        let comp_alpha = flate_bytes(&alpha)?;

        offsets[smask_id] = out.len();
        out.extend_from_slice(
            format!(
                "{smask_id} 0 obj\n<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
                comp_alpha.len()
            )
            .as_bytes(),
        );
        out.extend_from_slice(&comp_alpha);
        out.extend_from_slice(b"\nendstream\nendobj\n");

        offsets[img_id] = out.len();
        out.extend_from_slice(
            format!(
                "{img_id} 0 obj\n<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask {smask_id} 0 R /Filter /FlateDecode /Length {} >>\nstream\n",
                comp_rgb.len()
            )
            .as_bytes(),
        );
        out.extend_from_slice(&comp_rgb);
        out.extend_from_slice(b"\nendstream\nendobj\n");
    }

    // 5. Pages & Compressed Vector Content Streams
    let font_res: String = font_objs
        .iter()
        .map(|fo| format!("/F{} {} 0 R", fo.font_idx, fo.type0))
        .collect::<Vec<_>>()
        .join(" ");

    for (page, (page_id, cont_id)) in pages.iter().zip(page_objs.iter()) {
        let comp_ops = flate_bytes(page.ops.as_bytes())?;

        let xobj_res = if let Some((img_id, _)) = logo_objs {
            if page.uses_logo {
                format!(" /XObject << /Im0 {img_id} 0 R >>")
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        offsets[*page_id] = out.len();
        out.extend_from_slice(
            format!(
                "{page_id} 0 obj\n<< /Type /Page /Parent {pages_root_id} 0 R /MediaBox [0 0 {PAGE_W:.2} {PAGE_H:.2}] /Resources << /Font << {font_res} >>{xobj_res} >> /Contents {cont_id} 0 R >>\nendobj\n"
            )
            .as_bytes(),
        );

        offsets[*cont_id] = out.len();
        out.extend_from_slice(
            format!(
                "{cont_id} 0 obj\n<< /Length {} /Filter /FlateDecode >>\nstream\n",
                comp_ops.len()
            )
            .as_bytes(),
        );
        out.extend_from_slice(&comp_ops);
        out.extend_from_slice(b"\nendstream\nendobj\n");
    }

    // 6. Cross-reference table
    let xref_pos = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len()).as_bytes());
    for off in offsets.iter().skip(1) {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root {catalog_id} 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
            offsets.len()
        )
        .as_bytes(),
    );

    Ok(out)
}