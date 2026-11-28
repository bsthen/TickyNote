//! TrueType CIDFont (`Identity-H`) + `ToUnicode` CMap builder for selectable Unicode PDF text.

use flate2::{write::ZlibEncoder, Compression};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::Write,
};
use ttf_parser::{Face, GlyphId};

pub struct PdfFont {
    pub ps_name: String,
    pub bytes: Vec<u8>,
    pub units_per_em: f32,
    pub ascent: i32,
    pub descent: i32,
    pub cap_height: i32,
    pub bbox: [i32; 4],
    /// Maps Unicode `char` -> `Some((glyph_id, advance_width_in_1000_em))`
    glyph_cache: HashMap<char, Option<(u16, u32)>>,
    /// Tracks all glyphs actually drawn in this PDF so `/W` and `/ToUnicode` stay compact.
    pub used_glyphs: BTreeMap<u16, (char, u32)>,
}

impl PdfFont {
    fn from_file(path: &str, ps_name: &str) -> Option<Self> {
        let bytes = fs::read(path).ok()?;
        let face = Face::parse(&bytes, 0).ok()?;
        let upem = face.units_per_em() as f32;
        if upem <= 0.0 {
            return None;
        }
        let scale = 1000.0 / upem;
        let ascent = (face.ascender() as f32 * scale).round() as i32;
        let descent = (face.descender() as f32 * scale).round() as i32;
        let cap_height = (face.capital_height().unwrap_or(face.ascender()) as f32 * scale).round() as i32;
        let r = face.global_bounding_box();
        let bbox = [
            (r.x_min as f32 * scale).round() as i32,
            (r.y_min as f32 * scale).round() as i32,
            (r.x_max as f32 * scale).round() as i32,
            (r.y_max as f32 * scale).round() as i32,
        ];

        Some(Self {
            ps_name: ps_name.to_string(),
            bytes,
            units_per_em: upem,
            ascent,
            descent,
            cap_height,
            bbox,
            glyph_cache: HashMap::new(),
            used_glyphs: BTreeMap::new(),
        })
    }

    pub fn lookup(&mut self, ch: char) -> Option<(u16, u32)> {
        if let Some(cached) = self.glyph_cache.get(&ch) {
            return *cached;
        }
        let res = Face::parse(&self.bytes, 0).ok().and_then(|face| {
            let gid: GlyphId = face.glyph_index(ch)?;
            if gid.0 == 0 {
                return None;
            }
            let adv = face.glyph_hor_advance(gid).unwrap_or(0) as f32;
            let w_1000 = ((adv / self.units_per_em) * 1000.0).round() as u32;
            Some((gid.0, w_1000))
        });
        self.glyph_cache.insert(ch, res);
        res
    }

    pub fn record_glyph(&mut self, ch: char, gid: u16, w_1000: u32) {
        self.used_glyphs.entry(gid).or_insert((ch, w_1000));
    }

    pub fn compressed_ttf(&self) -> Result<Vec<u8>, String> {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&self.bytes)
            .map_err(|e| format!("Font compression failed: {e}"))?;
        enc.finish()
            .map_err(|e| format!("Font stream finalize failed: {e}"))
    }

    pub fn build_tounicode_cmap(&self) -> Result<Vec<u8>, String> {
        let mut cmap = String::from(
            "/CIDInit /ProcSet findresource begin\n\
             12 dict begin\n\
             begincmap\n\
             /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
             /CMapName /Adobe-Identity-UCS def\n\
             /CMapType 2 def\n\
             1 begincodespacerange\n\
             <0000> <FFFF>\n\
             endcodespacerange\n",
        );

        let entries: Vec<(u16, char)> = self
            .used_glyphs
            .iter()
            .map(|(gid, (ch, _))| (*gid, *ch))
            .collect();

        for chunk in entries.chunks(100) {
            cmap.push_str(&format!("{} beginbfchar\n", chunk.len()));
            for (gid, ch) in chunk {
                let mut utf16 = [0u16; 2];
                let units = ch.encode_utf16(&mut utf16);
                let hex_unicode = if units.len() == 1 {
                    format!("{:04X}", units[0])
                } else {
                    format!("{:04X}{:04X}", units[0], units[1])
                };
                cmap.push_str(&format!("<{:04X}> <{}>\n", gid, hex_unicode));
            }
            cmap.push_str("endbfchar\n");
        }

        cmap.push_str(
            "endcmap\n\
             CMapName currentdict /CMap defineresource pop\n\
             end\n\
             end\n",
        );

        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(cmap.as_bytes())
            .map_err(|e| format!("ToUnicode compression failed: {e}"))?;
        enc.finish()
            .map_err(|e| format!("ToUnicode finalize failed: {e}"))
    }
}

pub struct FontBook {
    pub fonts: Vec<PdfFont>,
}

impl FontBook {
    pub fn load_system() -> Result<Self, String> {
        let groups: &[(&str, &[&str])] = &[
            (
                "TickyNote-Regular",
                &[
                    r"C:\Windows\Fonts\segoeui.ttf",
                    r"C:\Windows\Fonts\arial.ttf",
                    "/System/Library/Fonts/Supplemental/Arial.ttf",
                    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
                ],
            ),
            (
                "TickyNote-Bold",
                &[
                    r"C:\Windows\Fonts\segoeuib.ttf",
                    r"C:\Windows\Fonts\arialbd.ttf",
                    "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
                    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
                    "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
                ],
            ),
            (
                "TickyNote-Khmer",
                &[
                    r"C:\Windows\Fonts\leelawui.ttf",
                    "/System/Library/Fonts/Supplemental/Khmer MN.ttc",
                    "/usr/share/fonts/truetype/noto/NotoSansKhmer-Regular.ttf",
                    "/usr/share/fonts/noto/NotoSansKhmer-Regular.ttf",
                ],
            ),
            (
                "TickyNote-KhmerBold",
                &[
                    r"C:\Windows\Fonts\leeluisl.ttf",
                    "/usr/share/fonts/truetype/noto/NotoSansKhmer-Bold.ttf",
                    "/usr/share/fonts/noto/NotoSansKhmer-Bold.ttf",
                ],
            ),
        ];

        let mut fonts = Vec::new();
        for (ps_name, candidates) in groups {
            for path in *candidates {
                if let Some(f) = PdfFont::from_file(path, ps_name) {
                    fonts.push(f);
                    break;
                }
            }
        }

        if fonts.is_empty() {
            return Err("No readable TrueType system fonts found for PDF export.".to_string());
        }
        Ok(Self { fonts })
    }

    /// Resolves a character to `(font_idx, glyph_id, advance_pt)` at the given `size_pt`.
    pub fn resolve_char(&mut self, ch: char, size_pt: f32, bold: bool, record: bool) -> (usize, u16, f32) {
        let order: &[usize] = if bold {
            &[1, 3, 0, 2]
        } else {
            &[0, 2, 1, 3]
        };

        for &idx in order {
            if idx < self.fonts.len() {
                if let Some((gid, w_1000)) = self.fonts[idx].lookup(ch) {
                    if record {
                        self.fonts[idx].record_glyph(ch, gid, w_1000);
                    }
                    return (idx, gid, (w_1000 as f32 / 1000.0) * size_pt);
                }
            }
        }

        // Fallback to glyph 0 (.notdef) on primary font if character has no glyph
        let fallback_idx = if bold && self.fonts.len() > 1 { 1 } else { 0 };
        if record {
            self.fonts[fallback_idx].record_glyph(ch, 0, 500);
        }
        (fallback_idx, 0, 0.5 * size_pt)
    }
}