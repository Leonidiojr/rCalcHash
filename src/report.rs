//! Relatório em PDF com as informações dos arquivos e o cálculo de hash.
//!
//! Gerador de PDF mínimo e próprio: fontes padrão do PDF (Helvetica / Courier,
//! codificação WinAnsi, que cobre os acentos do português), retângulos, linhas
//! e imagens RGBA (ícones) com canal alfa via /SMask.

use crate::fileinfo::FileDetails;

pub type Rgb = (u8, u8, u8);

#[derive(Clone)]
pub struct Icon {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

pub struct ReportFile {
    pub index: usize,
    pub info: FileDetails,
    pub icon: Option<Icon>,
    pub size_text: String,
    pub status: String,
    /// tempo gasto no cálculo ("4.21 s"); None = não calculado
    pub elapsed: Option<String>,
    pub hash: Option<String>,
    pub compare: String,
    pub compare_color: Option<Rgb>,
    pub note: String,
    pub note_alert: bool,
    pub txt: String,
}

pub struct Report {
    pub app_name: String,
    pub version: String,
    pub algo: String,
    pub generated: String,
    pub app_icon: Icon,
    /// Linhas do quadro de resumo (rótulo, valor)
    pub summary: Vec<(String, String)>,
    pub files: Vec<ReportFile>,
}

// ---------------------------------------------------------------------------
// Página e medidas (pontos; A4)
// ---------------------------------------------------------------------------

const PW: f32 = 595.28;
const PH: f32 = 841.89;
const M: f32 = 42.0;
const FOOTER: f32 = 44.0;
const CW: f32 = PW - 2.0 * M;

const ACCENT: Rgb = (37, 99, 205);
const TEXT: Rgb = (30, 34, 40);
const GRAY: Rgb = (105, 112, 122);
const BAND: Rgb = (240, 244, 250);
const BORDER: Rgb = (200, 210, 225);
const RED: Rgb = (200, 45, 45);

#[derive(Clone, Copy)]
enum Font {
    Regular,
    Bold,
    Mono,
}

impl Font {
    fn res(self) -> &'static str {
        match self {
            Font::Regular => "F1",
            Font::Bold => "F2",
            Font::Mono => "F3",
        }
    }
}

// Larguras (1/1000 em) dos caracteres 32..=126
const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556,
    556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334,
    260, 334, 584,
];
const HELV_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611,
    556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389,
    280, 389, 584,
];

/// Letra acentuada -> letra base (mesma largura na Helvetica)
fn fold(c: char) -> char {
    match c {
        'À'..='Å' => 'A',
        'Ç' => 'C',
        'È'..='Ë' => 'E',
        'Ì'..='Ï' => 'I',
        'Ñ' => 'N',
        'Ò'..='Ö' => 'O',
        'Ù'..='Ü' => 'U',
        'Ý' => 'Y',
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        'ý' | 'ÿ' => 'y',
        _ => c,
    }
}

fn char_w(c: char, font: Font) -> f32 {
    let table = match font {
        Font::Mono => return 600.0,
        Font::Regular => &HELV,
        Font::Bold => &HELV_BOLD,
    };
    match c {
        '—' | '…' => 1000.0,
        '–' => 556.0,
        '•' => 350.0,
        'º' | 'ª' => 370.0,
        _ => {
            let f = fold(c) as u32;
            if (32..=126).contains(&f) { table[(f - 32) as usize] as f32 } else { 556.0 }
        }
    }
}

fn text_w(s: &str, font: Font, size: f32) -> f32 {
    s.chars().map(|c| char_w(c, font)).sum::<f32>() * size / 1000.0
}

/// Quebra o texto em linhas que cabem em `max` pontos. Palavras longas (caminhos)
/// são quebradas de preferência depois de uma barra.
fn wrap(s: &str, font: Font, size: f32, max: f32) -> Vec<String> {
    let fits = |t: &str| text_w(t, font, size) <= max;
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if fits(&cand) {
                line = cand;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            let mut cur = String::new();
            for ch in word.chars() {
                cur.push(ch);
                if !fits(&cur) && cur.chars().count() > 1 {
                    let last = cur.pop().unwrap();
                    let cut = cur.rfind(['\\', '/']).map(|p| p + 1).filter(|&p| p < cur.len());
                    match cut {
                        Some(p) => {
                            let rest = cur.split_off(p);
                            lines.push(std::mem::replace(&mut cur, rest));
                        }
                        None => lines.push(std::mem::take(&mut cur)),
                    }
                    cur.push(last);
                }
            }
            line = cur;
        }
        lines.push(line);
    }
    lines
}

/// Texto -> bytes WinAnsi (cp1252) escapados para string literal do PDF
fn pdf_string(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        let b = match c {
            '\u{20}'..='\u{7e}' | '\u{a0}'..='\u{ff}' => c as u32 as u8,
            '€' => 0x80,
            '…' => 0x85,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            '\t' => b' ',
            _ => b'?',
        };
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out
}

fn rgb(c: Rgb) -> String {
    format!("{:.3} {:.3} {:.3}", c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0)
}

// ---------------------------------------------------------------------------
// Desenho das páginas (coordenadas y medidas a partir do topo)
// ---------------------------------------------------------------------------

struct Doc<'a> {
    pages: Vec<Vec<u8>>,
    y: f32,
    images: Vec<&'a Icon>,
    report: &'a Report,
}

impl<'a> Doc<'a> {
    fn out(&mut self) -> &mut Vec<u8> {
        self.pages.last_mut().expect("página")
    }

    fn op(&mut self, s: String) {
        let o = self.out();
        o.extend_from_slice(s.as_bytes());
        o.push(b'\n');
    }

    fn text(&mut self, x: f32, baseline: f32, font: Font, size: f32, color: Rgb, s: &str) {
        let mut b = format!("BT {} rg /{} {size} Tf {x:.2} {:.2} Td (", rgb(color), font.res(), PH - baseline).into_bytes();
        b.extend(pdf_string(s));
        b.extend_from_slice(b") Tj ET\n");
        self.out().extend(b);
    }

    fn text_right(&mut self, right: f32, baseline: f32, font: Font, size: f32, color: Rgb, s: &str) {
        let x = right - text_w(s, font, size);
        self.text(x, baseline, font, size, color, s);
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, fill: Option<Rgb>, stroke: Option<Rgb>) {
        let paint = match (fill, stroke) {
            (Some(_), Some(_)) => "B",
            (Some(_), None) => "f",
            (None, Some(_)) => "S",
            (None, None) => return,
        };
        let mut s = String::from("q 0.7 w ");
        if let Some(f) = fill {
            s += &format!("{} rg ", rgb(f));
        }
        if let Some(st) = stroke {
            s += &format!("{} RG ", rgb(st));
        }
        s += &format!("{x:.2} {:.2} {w:.2} {h:.2} re {paint} Q", PH - y - h);
        self.op(s);
    }

    fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: Rgb, width: f32) {
        self.op(format!(
            "q {} RG {width} w {x1:.2} {:.2} m {x2:.2} {:.2} l S Q",
            rgb(color),
            PH - y1,
            PH - y2
        ));
    }

    fn image(&mut self, icon: &'a Icon, x: f32, y: f32, w: f32, h: f32) {
        let idx = match self.images.iter().position(|i| std::ptr::eq(*i, icon)) {
            Some(i) => i,
            None => {
                self.images.push(icon);
                self.images.len() - 1
            }
        };
        self.op(format!("q {w:.2} 0 0 {h:.2} {x:.2} {:.2} cm /Im{idx} Do Q", PH - y - h));
    }

    fn new_page(&mut self) {
        let r = self.report;
        let first = self.pages.is_empty();
        self.pages.push(Vec::new());
        if first {
            self.image(&r.app_icon, M, M, 46.0, 46.0);
            self.text(M + 58.0, M + 21.0, Font::Bold, 20.0, ACCENT, "Relatório de Hash");
            self.text(M + 58.0, M + 38.0, Font::Regular, 10.0, GRAY, &format!("{} — versão {}", r.app_name, r.version));
            self.text_right(PW - M, M + 21.0, Font::Regular, 9.0, GRAY, "Gerado em");
            self.text_right(PW - M, M + 36.0, Font::Bold, 10.0, TEXT, &r.generated);
            self.line(M, M + 56.0, PW - M, M + 56.0, ACCENT, 1.5);
            self.y = M + 70.0;
        } else {
            self.image(&r.app_icon, M, M, 18.0, 18.0);
            self.text(M + 25.0, M + 13.0, Font::Bold, 11.0, ACCENT, "Relatório de Hash");
            self.text_right(PW - M, M + 13.0, Font::Regular, 9.0, GRAY, &format!("Algoritmo: {}", r.algo));
            self.line(M, M + 25.0, PW - M, M + 25.0, BORDER, 0.8);
            self.y = M + 38.0;
        }
    }

    fn ensure(&mut self, h: f32) {
        if self.y + h > PH - FOOTER - 8.0 {
            self.new_page();
        }
    }

    fn summary_box(&mut self) {
        let r = self.report;
        let (pad, key_w, size, lh) = (10.0, 105.0, 9.5, 14.0);
        let val_w = CW - 2.0 * pad - key_w;
        let rows: Vec<(&str, Vec<String>)> =
            r.summary.iter().map(|(k, v)| (k.as_str(), wrap(v, Font::Regular, size, val_w))).collect();
        let h = rows.iter().map(|(_, l)| l.len() as f32 * lh).sum::<f32>() + 2.0 * pad - 3.0;
        self.ensure(h);
        let top = self.y;
        self.rect(M, top, CW, h, Some(BAND), Some(BORDER));
        self.rect(M, top, 3.0, h, Some(ACCENT), None);
        let mut base = top + pad + 8.0;
        for (k, lines) in rows {
            self.text(M + pad + 2.0, base, Font::Bold, size, GRAY, k);
            for l in lines {
                self.text(M + pad + key_w, base, Font::Regular, size, TEXT, &l);
                base += lh;
            }
        }
        self.y = top + h + 18.0;
    }

    fn file_block(&mut self, f: &'a ReportFile) {
        let algo = &self.report.algo;
        let (pad, key_w, size, lh, mono_lh) = (10.0, 105.0, 9.0, 12.5, 12.0);
        let val_w = CW - 2.0 * pad - key_w;

        // Cabeçalho: ícone + número + nome
        let icon_sz = 32.0;
        let name_x = M + pad + icon_sz + 10.0;
        let name_lines = wrap(&f.info.name, Font::Bold, 12.0, PW - M - pad - name_x);
        let header_h = (31.0 + (name_lines.len() as f32 - 1.0) * 15.0 + 13.0).max(icon_sz + 14.0);

        struct Row {
            key: String,
            lines: Vec<String>,
            font: Font,
            color: Rgb,
            lh: f32,
        }
        let mut rows: Vec<Row> = Vec::new();
        let mut add = |key: &str, val: &str, color: Rgb| {
            rows.push(Row { key: key.into(), lines: wrap(val, Font::Regular, size, val_w), font: Font::Regular, color, lh });
        };
        add("Pasta:", &f.info.folder, TEXT);
        add("Tipo:", &format!("{} ({})", f.info.type_name, f.info.extension), TEXT);
        add("Tamanho:", &f.size_text, TEXT);
        add("Criado em:", &f.info.created, TEXT);
        add("Modificado em:", &f.info.modified, TEXT);
        add("Acessado em:", &f.info.accessed, TEXT);
        add("Atributos:", &f.info.attributes, TEXT);
        add("Situação:", &f.status, TEXT);
        if let Some(t) = &f.elapsed {
            add("Tempo de cálculo:", t, TEXT);
        }
        add("Comparação:", if f.compare.is_empty() { "—" } else { &f.compare }, f.compare_color.unwrap_or(TEXT));
        add("Arquivo .txt:", &f.txt, TEXT);
        if !f.note.is_empty() {
            add("Observação:", &f.note, if f.note_alert { RED } else { TEXT });
        }
        if let Some(err) = &f.info.error {
            add("Erro:", err, RED);
        }
        let hash_key = format!("Hash {algo}:");
        match &f.hash {
            Some(h) => {
                // divide o hash em linhas de tamanho igual que caibam na coluna
                let per_line = ((val_w / (0.6 * size)).floor() as usize).max(8);
                let n = h.len().div_ceil(per_line).max(1);
                let chunk = h.len().div_ceil(n).max(1);
                let lines = h.as_bytes().chunks(chunk).map(|c| String::from_utf8_lossy(c).into_owned()).collect();
                rows.push(Row { key: hash_key, lines, font: Font::Mono, color: TEXT, lh: mono_lh });
            }
            None => add(&hash_key, "Ainda não calculado.", GRAY),
        }

        let body_h: f32 = rows.iter().map(|r| r.lines.len() as f32 * r.lh).sum::<f32>() + 2.0 * pad - 2.0;
        let total = header_h + body_h;
        self.ensure(total);
        let top = self.y;

        self.rect(M, top, CW, total, None, Some(BORDER));
        self.rect(M, top, CW, header_h, Some(BAND), Some(BORDER));
        let icon_y = top + (header_h - icon_sz) / 2.0;
        match &f.icon {
            Some(icon) => self.image(icon, M + pad, icon_y, icon_sz, icon_sz),
            None => {
                self.rect(M + pad + 4.0, icon_y, icon_sz - 8.0, icon_sz, Some((255, 255, 255)), Some(GRAY));
            }
        }
        self.text(name_x, top + 16.0, Font::Bold, 8.5, ACCENT, &format!("ARQUIVO #{}", f.index));
        let mut base = top + 31.0;
        for l in &name_lines {
            self.text(name_x, base, Font::Bold, 12.0, TEXT, l);
            base += 15.0;
        }

        let mut base = top + header_h + pad + 7.0;
        for r in &rows {
            if matches!(r.font, Font::Mono) {
                // fundo destacado para o hash
                let h = r.lines.len() as f32 * r.lh + 4.0;
                self.rect(M + pad + key_w - 4.0, base - 10.0, val_w + 4.0, h, Some((246, 248, 252)), None);
            }
            self.text(M + pad, base, Font::Bold, size, GRAY, &r.key);
            for l in &r.lines {
                self.text(M + pad + key_w, base, r.font, size, r.color, l);
                base += r.lh;
            }
        }
        self.y = top + total + 14.0;
    }

    fn footers(&mut self) {
        let n = self.pages.len();
        let left = format!("{} — relatório gerado em {}", self.report.app_name, self.report.generated);
        for i in 0..n {
            let saved = std::mem::take(&mut self.pages);
            self.pages = vec![Vec::new()];
            self.line(M, PH - 32.0, PW - M, PH - 32.0, BORDER, 0.6);
            self.text(M, PH - 20.0, Font::Regular, 8.0, GRAY, &left);
            self.text_right(PW - M, PH - 20.0, Font::Regular, 8.0, GRAY, &format!("Página {} de {n}", i + 1));
            let footer = self.pages.pop().unwrap();
            self.pages = saved;
            self.pages[i].extend(footer);
        }
    }
}

// ---------------------------------------------------------------------------
// Montagem do arquivo PDF
// ---------------------------------------------------------------------------

fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let z = deflate(data);
    let mut o = format!("<< {dict} /Filter /FlateDecode /Length {} >>\nstream\n", z.len()).into_bytes();
    o.extend(z);
    o.extend_from_slice(b"\nendstream");
    o
}

pub fn build_pdf(r: &Report) -> Vec<u8> {
    let mut d = Doc { pages: Vec::new(), y: 0.0, images: Vec::new(), report: r };
    d.new_page();
    d.summary_box();
    if r.files.is_empty() {
        d.text(M, d.y + 10.0, Font::Regular, 10.0, GRAY, "Nenhum arquivo na lista.");
    }
    for f in &r.files {
        d.file_block(f);
    }
    d.footers();

    // Objetos: 1 = catálogo, 2 = árvore de páginas, depois fontes, imagens, recursos, páginas
    let mut objs: Vec<Vec<u8>> = vec![b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(), Vec::new()];
    let add = |objs: &mut Vec<Vec<u8>>, body: Vec<u8>| {
        objs.push(body);
        objs.len()
    };
    let fonts: Vec<usize> = ["Helvetica", "Helvetica-Bold", "Courier"]
        .iter()
        .map(|f| {
            add(&mut objs, format!("<< /Type /Font /Subtype /Type1 /BaseFont /{f} /Encoding /WinAnsiEncoding >>").into_bytes())
        })
        .collect();

    let mut xobjects = String::new();
    for (i, img) in d.images.iter().enumerate() {
        let mut rgb_px = Vec::with_capacity(img.w * img.h * 3);
        let mut alpha = Vec::with_capacity(img.w * img.h);
        for p in img.rgba.chunks_exact(4) {
            rgb_px.extend_from_slice(&p[..3]);
            alpha.push(p[3]);
        }
        let (w, h) = (img.w, img.h);
        let mask = add(
            &mut objs,
            stream(&format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray /BitsPerComponent 8"), &alpha),
        );
        let id = add(
            &mut objs,
            stream(
                &format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask {mask} 0 R"),
                &rgb_px,
            ),
        );
        xobjects += &format!("/Im{i} {id} 0 R ");
    }
    let resources = add(
        &mut objs,
        format!(
            "<< /Font << /F1 {} 0 R /F2 {} 0 R /F3 {} 0 R >> /XObject << {xobjects}>> >>",
            fonts[0], fonts[1], fonts[2]
        )
        .into_bytes(),
    );

    let mut kids = String::new();
    for content in &d.pages {
        let c = add(&mut objs, stream("", content));
        let p = add(
            &mut objs,
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PW} {PH}] /Resources {resources} 0 R /Contents {c} 0 R >>")
                .into_bytes(),
        );
        kids += &format!("{p} 0 R ");
    }
    objs[1] = format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", d.pages.len()).into_bytes();

    let mut info = b"<< /Title (".to_vec();
    info.extend(pdf_string("Relatório de Hash"));
    info.extend_from_slice(b") /Creator (");
    info.extend(pdf_string(&r.app_name));
    info.extend_from_slice(b") /Producer (");
    info.extend(pdf_string(&r.app_name));
    info.extend_from_slice(format!(") /CreationDate (D:{}) >>", chrono::Local::now().format("%Y%m%d%H%M%S")).as_bytes());
    let info_id = add(&mut objs, info);

    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objs.len());
    for (i, body) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {} /Root 1 0 R /Info {info_id} 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_breaks_long_paths_after_slash() {
        let lines = wrap(r"C:\Pasta muito longa\subpasta\outra\arquivo.bin", Font::Regular, 9.0, 80.0);
        assert!(lines.len() > 1);
        for l in &lines {
            assert!(text_w(l, Font::Regular, 9.0) <= 80.0, "{l}");
        }
        assert_eq!(lines.concat().replace(' ', ""), r"C:\Pastamuitolonga\subpasta\outra\arquivo.bin");
    }

    #[test]
    fn winansi_accents_and_escape() {
        assert_eq!(pdf_string("ção (x)"), vec![0xE7, 0xE3, b'o', b' ', b'\\', b'(', b'x', b'\\', b')']);
        assert_eq!(pdf_string("a—b"), vec![b'a', 0x97, b'b']);
    }
}
