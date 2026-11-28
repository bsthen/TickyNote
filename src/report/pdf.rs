//! Pure-Rust PDF 1.4 multi-page serializer using FlateDecode RGB XObjects.

pub const PAGE_W: u32 = 1240;
pub const PAGE_H: u32 = 1754;
const PDF_PT_W: f32 = 595.28;
const PDF_PT_H: f32 = 841.89;

pub fn assemble_pdf(flate_pages: &[Vec<u8>]) -> Vec<u8> {
    let n = flate_pages.len();
    let total_objs = 2 + n * 3;
    let mut out = Vec::with_capacity(flate_pages.iter().map(|p| p.len()).sum::<usize>() + 2048);
    let mut offsets = vec![0usize; total_objs + 1];

    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    offsets[1] = out.len();
    out.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    offsets[2] = out.len();
    let kids: String = (0..n)
        .map(|i| format!("{} 0 R", 3 + i * 3))
        .collect::<Vec<_>>()
        .join(" ");
    let pages_obj = format!("2 0 obj\n<< /Type /Pages /Kids [{kids}] /Count {n} >>\nendobj\n");
    out.extend_from_slice(pages_obj.as_bytes());

    for (i, img_stream) in flate_pages.iter().enumerate() {
        let page_id = 3 + i * 3;
        let cont_id = 4 + i * 3;
        let img_id = 5 + i * 3;

        offsets[page_id] = out.len();
        let page_str = format!(
            "{page_id} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PDF_PT_W:.2} {PDF_PT_H:.2}] /Resources << /XObject << /Im0 {img_id} 0 R >> >> /Contents {cont_id} 0 R >>\nendobj\n"
        );
        out.extend_from_slice(page_str.as_bytes());

        let stream_body = format!("q {PDF_PT_W:.2} 0 0 {PDF_PT_H:.2} 0 0 cm /Im0 Do Q\n");
        offsets[cont_id] = out.len();
        let cont_str = format!(
            "{cont_id} 0 obj\n<< /Length {} >>\nstream\n{stream_body}endstream\nendobj\n",
            stream_body.len()
        );
        out.extend_from_slice(cont_str.as_bytes());

        offsets[img_id] = out.len();
        let img_header = format!(
            "{img_id} 0 obj\n<< /Type /XObject /Subtype /Image /Width {PAGE_W} /Height {PAGE_H} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
            img_stream.len()
        );
        out.extend_from_slice(img_header.as_bytes());
        out.extend_from_slice(img_stream);
        out.extend_from_slice(b"\nendstream\nendobj\n");
    }

    let xref_pos = out.len();
    let xref_head = format!("xref\n0 {}\n0000000000 65535 f \n", total_objs + 1);
    out.extend_from_slice(xref_head.as_bytes());
    for off in offsets.iter().skip(1) {
        let line = format!("{off:010} 00000 n \n");
        out.extend_from_slice(line.as_bytes());
    }

    let trailer = format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
        total_objs + 1
    );
    out.extend_from_slice(trailer.as_bytes());
    out
}