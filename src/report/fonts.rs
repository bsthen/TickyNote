//! Embedded Kantumruy Pro & System TrueType CIDFont (`Identity-H`) + OpenType shaping (`rustybuzz`) + `ToUnicode` CMap.

use flate2::{write::ZlibEncoder, Compression};
use rustybuzz::{Face as RbFace, UnicodeBuffer};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::Write,
};
use ttf_parser::{Face, GlyphId};

const KANTUMRUY_REGULAR: &[u8] = include_bytes!("../../assets/fonts/KantumruyPro-Regular.ttf");
const KANTUMRUY_BOLD: &[u8] = include_bytes!("../../assets/fonts/KantumruyPro-Bold.ttf");

#[derive(Clone, Debug)]
pub struct ShapedGlyph {
    pub font_idx: usize,
    pub gid: u16,
    pub w_1000: u32,
    pub shaped_adv_1000: f32,
    pub x_off_1000: f32,
    pub y_off_pt: f32,
    pub adv_pt: f32,
}

pub struct PdfFont {
    pub ps_name: String,
    pub bytes: Vec<u8>,
    pub units_per_em: f32,
    pub ascent: i32,
    pub descent: i32,
    pub cap_height: i32,
    pub bbox: [i32; 4],
    glyph_cache: HashMap<char, Option<(u16, u32)>>,
    /// Maps `glyph_id` -> `(unicode_text, hmtx_advance_width_in_1000_em)`
    pub used_glyphs: BTreeMap<u16, (String, u32)>,
}

impl PdfFont {
    fn from_bytes(bytes: Vec<u8>, ps_name: &str) -> Option<Self> {
        let face = Face::parse(&bytes, 0).ok()?;
        let upem = face.units_per_em() as f32;
        if upem <= 0.0 {
            return None;
        }
        let scale = 1000.0 / upem;
        let ascent = (face.ascender() as f32 * scale).round() as i32;
        let descent = (face.descender() as f32 * scale).round() as i32;
        let cap_height =
            (face.capital_height().unwrap_or(face.ascender()) as f32 * scale).round() as i32;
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

    fn from_file(path: &str, ps_name: &str) -> Option<Self> {
        let bytes = fs::read(path).ok()?;
        Self::from_bytes(bytes, ps_name)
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

    pub fn record_glyph_text(&mut self, text: &str, gid: u16, w_1000: u32) {
        self.used_glyphs
            .entry(gid)
            .or_insert_with(|| (text.to_string(), w_1000));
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

        let entries: Vec<(u16, &str)> = self
            .used_glyphs
            .iter()
            .map(|(gid, (txt, _))| (*gid, txt.as_str()))
            .collect();

        for chunk in entries.chunks(100) {
            cmap.push_str(&format!("{} beginbfchar\n", chunk.len()));
            for (gid, txt) in chunk {
                let mut hex_unicode = String::new();
                for ch in txt.chars() {
                    let mut utf16 = [0u16; 2];
                    for unit in ch.encode_utf16(&mut utf16) {
                        hex_unicode.push_str(&format!("{unit:04X}"));
                    }
                }
                if hex_unicode.is_empty() {
                    hex_unicode.push_str("FFFD");
                }
                cmap.push_str(&format!("<{gid:04X}> <{hex_unicode}>\n"));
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
    /// Loads embedded `Kantumruy Pro` as primary font when `is_km` is true,
    /// or as Unicode Khmer fallback when English is active.
    pub fn load(is_km: bool) -> Result<Self, String> {
        let mut fonts = Vec::with_capacity(4);

        let load_system_latin = |fonts: &mut Vec<PdfFont>| {
            let latin_groups: &[(&str, &[&str])] = &[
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
            ];
            for (ps_name, candidates) in latin_groups {
                for path in *candidates {
                    if let Some(f) = PdfFont::from_file(path, ps_name) {
                        fonts.push(f);
                        break;
                    }
                }
            }
        };

        let load_kantumruy = |fonts: &mut Vec<PdfFont>| {
            if let Some(f) = PdfFont::from_bytes(KANTUMRUY_REGULAR.to_vec(), "KantumruyPro-Regular")
            {
                fonts.push(f);
            }
            if let Some(f) = PdfFont::from_bytes(KANTUMRUY_BOLD.to_vec(), "KantumruyPro-Bold") {
                fonts.push(f);
            }
        };

        if is_km {
            load_kantumruy(&mut fonts);
            load_system_latin(&mut fonts);
        } else {
            load_system_latin(&mut fonts);
            load_kantumruy(&mut fonts);
        }

        if fonts.is_empty() {
            return Err("No readable TrueType fonts available for PDF export.".to_string());
        }
        Ok(Self { fonts })
    }

    fn pick_font_for_char(&mut self, ch: char, bold: bool) -> usize {
        let order: &[usize] = if bold {
            &[1, 3, 0, 2]
        } else {
            &[0, 2, 1, 3]
        };
        for &idx in order {
            if idx < self.fonts.len() && self.fonts[idx].lookup(ch).is_some() {
                return idx;
            }
        }
        if bold && self.fonts.len() > 1 {
            1
        } else {
            0
        }
    }

    /// Shapes a text segment with OpenType GSUB/GPOS (`rustybuzz`) so Khmer conjuncts,
    /// subscripts, and reordered vowels render accurately.
    pub fn shape_text(
        &mut self,
        text: &str,
        size_pt: f32,
        bold: bool,
        record: bool,
    ) -> Vec<ShapedGlyph> {
        if text.is_empty() {
            return Vec::new();
        }

        // Partition into runs sharing the same font face
        let mut runs: Vec<(usize, String)> = Vec::new();
        for ch in text.chars() {
            if ch.is_control() {
                continue;
            }
            let f_idx = self.pick_font_for_char(ch, bold);
            if let Some((last_idx, buf)) = runs.last_mut() {
                if *last_idx == f_idx {
                    buf.push(ch);
                } else {
                    runs.push((f_idx, ch.to_string()));
                }
            } else {
                runs.push((f_idx, ch.to_string()));
            }
        }

        let mut out = Vec::new();
        for (f_idx, run_str) in runs {
            let upem = self.fonts[f_idx].units_per_em;
            let shaped = {
                let Some(rb_face) = RbFace::from_slice(&self.fonts[f_idx].bytes, 0) else {
                    continue;
                };
                let mut buffer = UnicodeBuffer::new();
                buffer.push_str(&run_str);
                rustybuzz::shape(&rb_face, &[], buffer)
            };

            let infos = shaped.glyph_infos();
            let positions = shaped.glyph_positions();

            for (i, (info, pos)) in infos.iter().zip(positions.iter()).enumerate() {
                let gid = info.glyph_id as u16;
                let hmtx_adv = Face::parse(&self.fonts[f_idx].bytes, 0)
                    .ok()
                    .and_then(|f| f.glyph_hor_advance(GlyphId(gid)))
                    .unwrap_or(0) as f32;
                let w_1000 = ((hmtx_adv / upem) * 1000.0).round() as u32;

                let shaped_adv_1000 = (pos.x_advance as f32 / upem) * 1000.0;
                let x_off_1000 = (pos.x_offset as f32 / upem) * 1000.0;
                let y_off_pt = (pos.y_offset as f32 / upem) * size_pt;
                let adv_pt = (pos.x_advance as f32 / upem) * size_pt;

                if record {
                    let start_byte = (info.cluster as usize).min(run_str.len());
                    let end_byte = infos
                        .get(i + 1)
                        .map(|next| (next.cluster as usize).min(run_str.len()))
                        .unwrap_or(run_str.len());
                    let cluster_txt = if end_byte > start_byte {
                        &run_str[start_byte..end_byte]
                    } else {
                        run_str[start_byte..]
                            .chars()
                            .next()
                            .map(|c| &run_str[start_byte..start_byte + c.len_utf8()])
                            .unwrap_or("")
                    };
                    self.fonts[f_idx].record_glyph_text(cluster_txt, gid, w_1000);
                }

                out.push(ShapedGlyph {
                    font_idx: f_idx,
                    gid,
                    w_1000,
                    shaped_adv_1000,
                    x_off_1000,
                    y_off_pt,
                    adv_pt,
                });
            }
        }

        out
    }
}