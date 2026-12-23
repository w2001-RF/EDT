//! "Exporter PDF": one week on an A4 landscape page. A minimal PDF writer
//! (built-in Helvetica, WinAnsi encoding) is enough for a grid of text and
//! avoids a heavy dependency. Latin text only: the export is in French.

use crate::viewmodel::{CellState, WeekView};
use std::fmt::Write as _;

const W: f32 = 842.0;
const H: f32 = 595.0;
const MARGIN: f32 = 36.0;
const NAVY: &str = "0.043 0.129 0.522";
const MUTED: &str = "0.357 0.392 0.439";

/// The week as a PDF document.
pub fn week_pdf(week: &WeekView, footer: &str) -> Vec<u8> {
    let mut c = String::new();
    text(
        &mut c,
        "F2",
        18.0,
        MARGIN,
        H - MARGIN - 18.0,
        NAVY,
        &week.title,
    );
    text(
        &mut c,
        "F1",
        11.0,
        MARGIN,
        H - MARGIN - 38.0,
        MUTED,
        &week.summary,
    );

    let top = H - MARGIN - 60.0;
    let time_w = 48.0;
    let days = week.days.len().max(1) as f32;
    let col_w = (W - 2.0 * MARGIN - time_w) / days;
    let head_h = 18.0;
    let rows = week.rows.len().max(1) as f32;
    let row_h = ((top - head_h - MARGIN - 24.0) / rows).min(52.0);

    for (d, day) in week.days.iter().enumerate() {
        let x = MARGIN + time_w + d as f32 * col_w;
        text(&mut c, "F2", 10.0, x + 4.0, top - 13.0, NAVY, day);
    }
    for (r, row) in week.rows.iter().enumerate() {
        let y = top - head_h - (r as f32 + 1.0) * row_h;
        if let Some(time) = week.times.get(r) {
            text(&mut c, "F1", 9.0, MARGIN, y + row_h - 13.0, MUTED, time);
        }
        for (d, cell) in row.iter().enumerate() {
            let x = MARGIN + time_w + d as f32 * col_w;
            let fill = match cell.state {
                CellState::Busy => "0.878 0.918 0.984",
                CellState::Free => "1 1 1",
                CellState::Closed => "0.945 0.949 0.957",
            };
            let _ = writeln!(
                c,
                "{fill} rg 0.890 0.898 0.910 RG 0.5 w {:.1} {:.1} {:.1} {:.1} re B",
                x + 2.0,
                y + 2.0,
                col_w - 4.0,
                row_h - 4.0
            );
            if !cell.text.is_empty() {
                let max_chars = ((col_w - 12.0) / (9.0 * 0.5)) as usize;
                let t = truncate(&cell.text, max_chars);
                text(&mut c, "F1", 9.0, x + 7.0, y + row_h - 15.0, NAVY, &t);
            }
        }
    }
    text(&mut c, "F1", 8.0, MARGIN, MARGIN - 12.0, MUTED, footer);
    document(&c)
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let cut: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}

fn text(c: &mut String, font: &str, size: f32, x: f32, y: f32, color: &str, s: &str) {
    let _ = writeln!(
        c,
        "BT /{font} {size} Tf {color} rg {x:.1} {y:.1} Td ({}) Tj ET",
        escape(s)
    );
}

/// PDF string literal in WinAnsi (Windows-1252) encoding.
fn escape(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        let byte: u32 = match ch {
            '(' | ')' | '\\' => {
                out.push('\\');
                ch as u32
            }
            ' '..='~' => ch as u32,
            '\u{a0}'..='\u{ff}' => ch as u32,
            '€' => 0x80,
            '…' => 0x85,
            '’' => 0x92,
            '–' => 0x96,
            '—' => 0x97,
            'œ' => 0x9c,
            'Œ' => 0x8c,
            _ => '?' as u32,
        };
        if byte < 0x80 {
            out.push(char::from_u32(byte).unwrap_or('?'));
        } else {
            let _ = write!(out, "\\{byte:03o}");
        }
    }
    out
}

/// Wraps a content stream into a one-page document.
fn document(content: &str) -> Vec<u8> {
    let font = |name: &str| {
        format!("<< /Type /Font /Subtype /Type1 /BaseFont /{name} /Encoding /WinAnsiEncoding >>")
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}endstream",
            content.len()
        ),
        font("Helvetica"),
        font("Helvetica-Bold"),
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let xref = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for o in offsets {
        let _ = writeln!(out, "{o:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    );
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewmodel::Cell;

    #[test]
    fn writes_a_valid_one_page_document() {
        let week = WeekView {
            title: "M. Alami — semaine type".into(),
            summary: "22 h / 44 h · 2 trous".into(),
            days: vec!["Lun".into(), "Mar".into()],
            times: vec!["08:00".into()],
            rows: vec![vec![
                Cell {
                    text: "1AC-A · S12 (labo)".into(),
                    state: CellState::Busy,
                },
                Cell {
                    text: String::new(),
                    state: CellState::Closed,
                },
            ]],
        };
        let pdf = week_pdf(&week, "École Plus · v3");
        let text = String::from_utf8(pdf).expect("ASCII only: accents are escaped");
        assert!(text.starts_with("%PDF-1.4") && text.ends_with("%%EOF\n"));
        // — is 0x97 and · is 0xB7 in WinAnsi; parentheses are escaped.
        assert!(text.contains("(M. Alami \\227 semaine type) Tj"));
        assert!(text.contains("(1AC-A \\267 S12 \\(labo\\)) Tj"));
        assert!(text.contains("(\\311cole Plus \\267 v3) Tj"));
        // The xref offsets point at the objects.
        let xref = text.rfind("startxref\n").unwrap();
        let at: usize = text[xref + 10..].lines().next().unwrap().parse().unwrap();
        assert!(text[at..].starts_with("xref\n0 7\n"));
        for line in text[at..].lines().skip(3).take(6) {
            let offset: usize = line[..10].parse().unwrap();
            assert!(text[offset..].split_whitespace().nth(1) == Some("0"));
            assert!(text[offset..].contains(" obj"));
        }
        assert!(escape("نص").contains('?'), "no Arabic glyphs in Helvetica");
    }
}
