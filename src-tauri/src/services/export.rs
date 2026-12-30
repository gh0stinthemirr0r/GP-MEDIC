use crate::models::session::*;
use chrono::Utc;
use printpdf::*;
use rust_xlsxwriter::Color as XlsxColor;
use rust_xlsxwriter::{Format, FormatAlign, FormatBorder, Workbook};
use serde_json::Value;
use std::io::BufWriter;

// ═══════════════════════════════════════════════════════════════════
// Shared PDF/XLSX constants
// ═══════════════════════════════════════════════════════════════════

const INTER_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const INTER_BOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-Bold.ttf");

const XLSX_BLUE: u32 = 0x185FC3;
const XLSX_BG_DARK: u32 = 0x163454;
const XLSX_ACCENT: u32 = 0x225B9A;

fn pdf_rgb(r: f32, g: f32, b: f32) -> Color {
    Color::Rgb(Rgb::new(r, g, b, None))
}
fn pdf_blue() -> Color {
    pdf_rgb(0.09, 0.33, 0.72)
}
fn pdf_gray() -> Color {
    pdf_rgb(0.5, 0.5, 0.5)
}
fn pdf_body_text() -> Color {
    pdf_rgb(0.3, 0.3, 0.3)
}
fn pdf_muted_text() -> Color {
    pdf_rgb(0.4, 0.4, 0.45)
}

const PAGE_W: Mm = Mm(215.9);
const PAGE_H: Mm = Mm(279.4);
const MARGIN_LEFT: Mm = Mm(20.0);
const MARGIN_RIGHT: Mm = Mm(20.0);
const MARGIN_TOP: Mm = Mm(20.0);
const MARGIN_BOTTOM: Mm = Mm(25.0);

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn escape_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn clipped(value: &str, budget: usize, suffix: &str) -> String {
    // Keep byte limits strict for spreadsheet cells without splitting UTF-8.
    if value.len() <= budget {
        return value.to_owned();
    }
    let end = value.floor_char_boundary(budget.saturating_sub(suffix.len()));
    format!("{}{suffix}", &value[..end])
}

fn display_data(data: &Value) -> String {
    match data {
        Value::String(note) => note.clone(),
        _ => serde_json::to_string_pretty(data).unwrap_or_default(),
    }
}

// Keep operator notes and descriptions readable even with long, unbroken
// IDs. Count characters rather than UTF-8 bytes and preserve explicit lines.
fn pdf_lines(text: &str, width: usize) -> impl Iterator<Item = &str> {
    text.lines().flat_map(move |line| {
        let mut rest = Some(line);
        std::iter::from_fn(move || {
            let line = rest.take()?;
            let Some((end, _)) = line.char_indices().nth(width) else {
                return Some(line);
            };
            let split = line[..end]
                .rfind(' ')
                .filter(|n| *n > end / 2)
                .map_or(end, |n| n + 1);
            rest = Some(&line[split..]);
            Some(&line[..split])
        })
    })
}

/// Session metadata and event payloads are untrusted, including JSON strings.
pub fn export_session_html(session: &Session, events: &[SessionAttachment]) -> String {
    let name = escape_text(&session.name);
    let mut html = format!(
        r#"<!doctype html>
<html lang="en"><head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>GP/MEDIC · {name}</title>
<style>
  * {{ box-sizing: border-box; }}
  body {{ margin: auto; padding: clamp(16px,4vw,48px); max-width: 980px; background: #f5f8fc; color: #162e4b; font: 15px/1.5 system-ui, sans-serif; overflow-wrap: anywhere; }}
  header {{ display: flex; justify-content: space-between; align-items: baseline; border-bottom: 2px solid #1963ce; padding-bottom: 12px; }}
  strong {{ color: #1758b5; letter-spacing: .06em; }}
  h1 {{ font-size: 28px; line-height: 1.25; }}
  h2 {{ font-size: 19px; margin-top: 30px; }}
  dl, article {{ background: white; border: 1px solid #d7e2ef; border-radius: 8px; padding: 18px; margin: 12px 0; }}
  dl {{ display: grid; grid-template-columns: minmax(90px, 20%) 1fr; gap: 10px; }}
  dt, time, footer, small {{ color: #4c637f; font-size: 13px; }}
  dd {{ margin: 0; white-space: pre-wrap; }}
  article b {{ color: #1458af; margin-right: 18px; }}
  pre {{ white-space: pre-wrap; margin: 12px 0 0; font-size: 13px; }}
  footer {{ margin-top: 28px; border-top: 1px solid #d7e2ef; padding-top: 12px; }}
  @media print {{ body {{ background: white; padding: 0; }} article {{ break-inside: avoid; }} }}
</style></head><body>
<header><strong>GP/MEDIC</strong><small>Session report · v{VERSION}</small></header>
<h1>{name}</h1>
<dl>
  <dt>Ticket</dt><dd>{}</dd>
  <dt>User</dt><dd>{}</dd>
  <dt>Priority</dt><dd>{:?}</dd>
  <dt>Status</dt><dd>{:?}</dd>
  <dt>Created</dt><dd>{}</dd>
  <dt>Description</dt><dd>{}</dd>
</dl>
<h2>Session events ({})</h2>"#,
        escape_text(session.ticket_id.as_deref().unwrap_or("—")),
        escape_text(session.affected_user.as_deref().unwrap_or("—")),
        session.priority,
        session.status,
        session.created_at.format("%Y-%m-%d %H:%M:%S UTC"),
        escape_text(session.description.as_deref().unwrap_or("—")),
        events.len(),
    );

    for event in events {
        html.push_str(&format!(
            r#"
<article>
  <b>{:?}</b><time>{}</time>
  <pre>{}</pre>
</article>"#,
            event.attachment_type,
            event.timestamp.format("%Y-%m-%d %H:%M:%S UTC"),
            escape_text(&display_data(&event.data)),
        ));
    }
    html.push_str(&format!(
        "<footer>Generated by GP/MEDIC · {}</footer></body></html>",
        Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
    ));
    html
}

/// Generate JSON export
pub fn export_session_json(session: &Session, events: &[SessionAttachment]) -> Value {
    serde_json::json!({
        "session": session,
        "events": events,
        "exported_at": Utc::now().to_rfc3339(),
        "application": "GP/MEDIC",
        "gp_medic_version": VERSION,
    })
}

// ═══════════════════════════════════════════════════════════════════
// PDF Session Report
// ═══════════════════════════════════════════════════════════════════

pub fn export_session_pdf(
    session: &Session,
    events: &[SessionAttachment],
) -> Result<Vec<u8>, String> {
    let (doc, page, layer) = PdfDocument::new("GP/MEDIC Session Report", PAGE_W, PAGE_H, "Layer 1");

    let font_regular = doc
        .add_external_font(std::io::Cursor::new(INTER_REGULAR))
        .map_err(|e| format!("Font error: {e}"))?;
    let font_bold = doc
        .add_external_font(std::io::Cursor::new(INTER_BOLD))
        .map_err(|e| format!("Font error: {e}"))?;

    let mut cp = page;
    let mut cl = layer;
    let mut y = Mm(PAGE_H.0 - MARGIN_TOP.0);
    let mut pn: usize = 1;

    // Helper macro to get current layer
    macro_rules! layer {
        () => {
            doc.get_page(cp).get_layer(cl)
        };
    }

    // Helper macro for footer
    macro_rules! footer {
        () => {{
            let l = layer!();
            let text = format!("GP/MEDIC v{VERSION} | Page {}", pn);
            l.set_fill_color(pdf_gray());
            l.use_text(text, 8.0, Mm(MARGIN_LEFT.0), Mm(10.0), &font_regular);
        }};
    }

    // Helper macro for page break check
    macro_rules! check_break {
        ($needed:expr) => {
            if y.0 - $needed < MARGIN_BOTTOM.0 {
                footer!();
                let (p, l) = doc.add_page(PAGE_W, PAGE_H, "Layer 1");
                cp = p;
                cl = l;
                pn += 1;
                y = Mm(PAGE_H.0 - MARGIN_TOP.0);
            }
        };
    }

    // ─── Header ───
    {
        let l = layer!();
        l.set_fill_color(pdf_blue());
        l.use_text("GP/MEDIC SESSION REPORT", 18.0, MARGIN_LEFT, y, &font_bold);
        y.0 -= 8.0;

        let line = Line {
            points: vec![
                (Point::new(MARGIN_LEFT, y), false),
                (Point::new(Mm(PAGE_W.0 - MARGIN_RIGHT.0), y), false),
            ],
            is_closed: false,
        };
        l.set_outline_color(pdf_blue());
        l.set_outline_thickness(1.5);
        l.add_line(line);
        y.0 -= 7.0;

        l.set_fill_color(pdf_body_text());
        let meta = [
            format!("Session: {}", session.name),
            format!("Ticket: {}", session.ticket_id.as_deref().unwrap_or("N/A")),
            format!(
                "User: {}",
                session.affected_user.as_deref().unwrap_or("N/A")
            ),
            format!("Priority: {:?}", session.priority),
            format!("Status: {:?}", session.status),
            format!("Description: {}", session.description.as_deref().unwrap_or("—")),
            format!(
                "Created: {}",
                session.created_at.format("%Y-%m-%d %H:%M:%S UTC")
            ),
        ];
        for line_text in meta.iter().flat_map(|field| pdf_lines(field, 53)) {
            check_break!(5.0);
            let current = layer!();
            current.set_fill_color(pdf_body_text());
            current.use_text(line_text, 9.0, MARGIN_LEFT, y, &font_regular);
            y.0 -= 4.5;
        }
        y.0 -= 6.0;
    }

    // ─── Session Timeline ───
    if !events.is_empty() {
        check_break!(14.0);
        {
            let l = layer!();
            let bar = Line {
                points: vec![
                    (Point::new(MARGIN_LEFT, Mm(y.0 + 1.0)), false),
                    (Point::new(Mm(MARGIN_LEFT.0 + 3.0), Mm(y.0 + 1.0)), false),
                ],
                is_closed: false,
            };
            l.set_outline_color(pdf_blue());
            l.set_outline_thickness(8.0);
            l.add_line(bar);

            l.set_fill_color(pdf_rgb(0.15, 0.15, 0.2));
            l.use_text(
                "Session Timeline",
                13.0,
                Mm(MARGIN_LEFT.0 + 6.0),
                y,
                &font_bold,
            );
            y.0 -= 8.0;
        }

        // Table header
        check_break!(8.0);
        {
            let l = layer!();
            l.set_fill_color(pdf_rgb(0.2, 0.2, 0.25));
            l.use_text("Timestamp (UTC)", 9.0, MARGIN_LEFT, y, &font_bold);
            l.use_text("Type", 9.0, Mm(MARGIN_LEFT.0 + 55.0), y, &font_bold);
            l.use_text("Summary", 9.0, Mm(MARGIN_LEFT.0 + 90.0), y, &font_bold);
            y.0 -= 5.5;
        }

        for event in events {
            check_break!(6.0);
            let l = layer!();
            l.set_fill_color(pdf_muted_text());
            l.use_text(
                event.timestamp.format("%Y-%m-%d %H:%M:%S").to_string(),
                8.0,
                MARGIN_LEFT,
                y,
                &font_regular,
            );

            l.set_fill_color(pdf_rgb(0.12, 0.34, 0.61));
            let type_str = format!("{:?}", event.attachment_type);
            l.use_text(type_str, 8.0, Mm(MARGIN_LEFT.0 + 55.0), y, &font_bold);

            l.set_fill_color(pdf_body_text());
            let summary = display_data(&event.data).split_whitespace().take(30).collect::<Vec<_>>().join(" ");
            let summary = clipped(&summary, 30, "...");
            l.use_text(summary, 7.5, Mm(MARGIN_LEFT.0 + 90.0), y, &font_regular);
            y.0 -= 5.0;
        }
        y.0 -= 4.0;
    }

    // ─── Attachments detail ───
    for event in events {
        check_break!(20.0);
        {
            let l = layer!();
            l.set_fill_color(pdf_rgb(0.12, 0.34, 0.61));
            l.use_text(
                format!(
                    "{:?} — {}",
                    event.attachment_type,
                    event.timestamp.format("%Y-%m-%d %H:%M:%S UTC")
                ),
                9.0,
                MARGIN_LEFT,
                y,
                &font_bold,
            );
            y.0 -= 5.0;
        }

        let data_str = display_data(&event.data);
        // Large recording summaries may contain thousands of log messages.
        // Keep their PDF preview bounded and label the full export option.
        let limit = if matches!(event.attachment_type, AttachmentType::Note) {
            usize::MAX
        } else {
            300
        };
        let mut lines = pdf_lines(&data_str, 70);
        for line_text in lines.by_ref().take(limit) {
            check_break!(4.5);
            let l = layer!();
            l.set_fill_color(pdf_body_text());
            l.use_text(line_text, 7.0, Mm(MARGIN_LEFT.0 + 4.0), y, &font_regular);
            y.0 -= 3.8;
        }
        if lines.next().is_some() {
            check_break!(4.5);
            let l = layer!();
            l.set_fill_color(pdf_gray());
            l.use_text(
                "Preview ends here. Export JSON for the full attachment.",
                7.0,
                Mm(MARGIN_LEFT.0 + 4.0),
                y,
                &font_regular,
            );
            y.0 -= 3.8;
        }
        y.0 -= 4.0;
    }

    footer!();

    let mut buf = Vec::new();
    {
        let mut writer = BufWriter::new(&mut buf);
        doc.save(&mut writer)
            .map_err(|e| format!("PDF save error: {e}"))?;
    }
    Ok(buf)
}

// ═══════════════════════════════════════════════════════════════════
// XLSX Session Export
// ═══════════════════════════════════════════════════════════════════

pub fn export_session_xlsx(
    session: &Session,
    events: &[SessionAttachment],
) -> Result<Vec<u8>, String> {
    let mut workbook = Workbook::new();

    let title_fmt = Format::new()
        .set_font_size(16)
        .set_bold()
        .set_font_color(XlsxColor::RGB(XLSX_BLUE));

    let header_fmt = Format::new()
        .set_bold()
        .set_font_color(XlsxColor::White)
        .set_background_color(XlsxColor::RGB(XLSX_BG_DARK))
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Center);

    let cell_fmt = Format::new()
        .set_border(FormatBorder::Thin)
        .set_font_size(10);

    let bold_fmt = Format::new().set_bold().set_font_size(11);
    let meta_value_fmt = Format::new().set_font_size(11);

    // ═══ Summary Sheet ═══
    let summary = workbook.add_worksheet();
    summary.set_name("Summary").map_err(|e| e.to_string())?;
    summary
        .write_with_format(
            0,
            0,
            format!("GP/MEDIC v{VERSION} Session Report"),
            &title_fmt,
        )
        .map_err(|e| e.to_string())?;

    let meta_rows: Vec<(&str, String)> = vec![
        ("Session:", session.name.clone()),
        (
            "Ticket:",
            session.ticket_id.clone().unwrap_or_else(|| "N/A".into()),
        ),
        (
            "User:",
            session
                .affected_user
                .clone()
                .unwrap_or_else(|| "N/A".into()),
        ),
        ("Priority:", format!("{:?}", session.priority)),
        ("Status:", format!("{:?}", session.status)),
        (
            "Created:",
            session
                .created_at
                .format("%Y-%m-%d %H:%M:%S UTC")
                .to_string(),
        ),
        (
            "Updated:",
            session
                .updated_at
                .format("%Y-%m-%d %H:%M:%S UTC")
                .to_string(),
        ),
    ];
    for (i, (label, value)) in meta_rows.iter().enumerate() {
        let row = (i + 2) as u32;
        summary
            .write_with_format(row, 0, *label, &bold_fmt)
            .map_err(|e| e.to_string())?;
        summary
            .write_with_format(row, 1, value.as_str(), &meta_value_fmt)
            .map_err(|e| e.to_string())?;
    }

    if let Some(ref desc) = session.description {
        let row = (meta_rows.len() + 3) as u32;
        summary
            .write_with_format(row, 0, "Description:", &bold_fmt)
            .map_err(|e| e.to_string())?;
        summary
            .write_with_format(row, 1, desc.as_str(), &meta_value_fmt)
            .map_err(|e| e.to_string())?;
    }

    summary.set_column_width(0, 14).map_err(|e| e.to_string())?;
    summary.set_column_width(1, 50).map_err(|e| e.to_string())?;

    // ═══ Timeline Sheet ═══
    let timeline = workbook.add_worksheet();
    timeline.set_name("Timeline").map_err(|e| e.to_string())?;
    timeline
        .write_with_format(0, 0, "Session Timeline", &title_fmt)
        .map_err(|e| e.to_string())?;

    let cols = ["Timestamp (UTC)", "Type", "Summary"];
    for (ci, col) in cols.iter().enumerate() {
        timeline
            .write_with_format(2, ci as u16, *col, &header_fmt)
            .map_err(|e| e.to_string())?;
    }

    let type_fmt = Format::new()
        .set_bold()
        .set_font_color(XlsxColor::RGB(XLSX_ACCENT))
        .set_border(FormatBorder::Thin)
        .set_font_size(10);

    for (ri, event) in events.iter().enumerate() {
        let row = 3 + ri as u32;
        timeline
            .write_with_format(
                row,
                0,
                event
                    .timestamp
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string()
                    .as_str(),
                &cell_fmt,
            )
            .map_err(|e| e.to_string())?;

        timeline
            .write_with_format(
                row,
                1,
                format!("{:?}", event.attachment_type).as_str(),
                &type_fmt,
            )
            .map_err(|e| e.to_string())?;

        let summary_text = serde_json::to_string(&event.data)
            .unwrap_or_default()
            .chars()
            .take(200)
            .collect::<String>();
        timeline
            .write_with_format(row, 2, summary_text.as_str(), &cell_fmt)
            .map_err(|e| e.to_string())?;
    }

    timeline
        .set_column_width(0, 20)
        .map_err(|e| e.to_string())?;
    timeline
        .set_column_width(1, 22)
        .map_err(|e| e.to_string())?;
    timeline
        .set_column_width(2, 80)
        .map_err(|e| e.to_string())?;

    // ═══ Events (full data) Sheet ═══
    let events_sheet = workbook.add_worksheet();
    events_sheet.set_name("Events").map_err(|e| e.to_string())?;
    events_sheet
        .write_with_format(0, 0, "Event Details", &title_fmt)
        .map_err(|e| e.to_string())?;

    let detail_cols = ["Timestamp (UTC)", "Type", "Attachment data"];
    for (ci, col) in detail_cols.iter().enumerate() {
        events_sheet
            .write_with_format(2, ci as u16, *col, &header_fmt)
            .map_err(|e| e.to_string())?;
    }

    for (ri, event) in events.iter().enumerate() {
        let row = 3 + ri as u32;
        events_sheet
            .write_with_format(
                row,
                0,
                event
                    .timestamp
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string()
                    .as_str(),
                &cell_fmt,
            )
            .map_err(|e| e.to_string())?;

        events_sheet
            .write_with_format(
                row,
                1,
                format!("{:?}", event.attachment_type).as_str(),
                &type_fmt,
            )
            .map_err(|e| e.to_string())?;

        let full_data = display_data(&event.data);
        // XLSX cells have a 32,767 character limit
        let truncated = clipped(&full_data, 32000, "...\n(truncated, export JSON for full data)");
        events_sheet
            .write_with_format(row, 2, truncated.as_str(), &cell_fmt)
            .map_err(|e| e.to_string())?;
    }

    events_sheet
        .set_column_width(0, 20)
        .map_err(|e| e.to_string())?;
    events_sheet
        .set_column_width(1, 22)
        .map_err(|e| e.to_string())?;
    events_sheet
        .set_column_width(2, 100)
        .map_err(|e| e.to_string())?;

    let buf = workbook
        .save_to_buffer()
        .map_err(|e| format!("XLSX save error: {e}"))?;
    Ok(buf)
}

/// Generate plain-text summary for pasting into tickets
pub fn export_session_text(session: &Session, events: &[SessionAttachment]) -> String {
    let mut text = format!(
        "GP/MEDIC v{VERSION} Session Report\n{}\n\nSession: {}\nTicket: {}\nUser: {}\nPriority: {:?}\nStatus: {:?}\nCreated: {}\nDescription: {}\n\n",
        "=".repeat(40),
        session.name,
        session.ticket_id.as_deref().unwrap_or("N/A"),
        session.affected_user.as_deref().unwrap_or("N/A"),
        session.priority,
        session.status,
        session.created_at.format("%Y-%m-%d %H:%M:%S UTC"),
        session.description.as_deref().unwrap_or("—"),
    );

    for event in events {
        text.push_str(&format!(
            "--- {:?} ({}) ---\n{}\n\n",
            event.attachment_type,
            event.timestamp.format("%Y-%m-%d %H:%M:%S UTC"),
            display_data(&event.data),
        ));
    }

    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn report_lines_keep_full_notes_and_explicit_breaks() {
        let note = format!("First line\n\n{}{}\nVerified", "é".repeat(400), "example ticket ".repeat(30));
        let lines = pdf_lines(&note, 70).collect::<Vec<_>>();
        assert_eq!(&lines[..2], &["First line", ""]);
        assert!(lines.iter().all(|line| line.chars().count() <= 70));
        assert_eq!(lines.join(""), note.replace('\n', ""));
        assert_eq!(display_data(&serde_json::json!(note)), note);
    }

    #[test]
    fn clipping_never_splits_a_multibyte_character() {
        let data = format!("{}🌏", "a".repeat(97));
        let text = clipped(&data, 100, "...");
        assert_eq!(text.len(), 100);
        assert!(text.ends_with("..."));
        let large = "患者".repeat(10_000);
        let cell = clipped(&large, 32_000, "...\n(truncated)");
        assert!(cell.len() <= 32_000 && cell.ends_with("(truncated)"));
    }

    #[test]
    fn markup_in_case_or_evidence_is_always_text() {
        let attack = "</title></pre><script>bad()</script><img src=x>";
        let session = Session {
            id: Uuid::new_v4(),
            name: attack.into(),
            ticket_id: Some(attack.into()),
            affected_user: Some(attack.into()),
            description: Some(attack.into()),
            priority: SessionPriority::Medium,
            status: SessionStatus::Created,
            tags: vec![],
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let event = SessionAttachment {
            id: Uuid::new_v4(),
            session_id: session.id,
            attachment_type: AttachmentType::Note,
            data: serde_json::json!(attack),
            timestamp: Utc::now(),
            notes: None,
        };
        let text = export_session_text(&session, std::slice::from_ref(&event));
        assert!(text.contains(&format!("Description: {attack}")));
        assert!(text.contains("Status: Created"));
        assert!(text.contains(&format!("--- Note ({} UTC)", event.timestamp.format("%Y-%m-%d %H:%M:%S"))));
        let html = export_session_html(&session, &[event]);
        assert_eq!(html.matches("&lt;script&gt;").count(), 6);
        assert!(!html.contains("<script>") && !html.contains("<img"));
        assert!(html.contains("default-src 'none'"));
    }

    #[test]
    fn binary_exports_accept_unicode_notes_and_real_fonts() {
        let session = Session {
            id: Uuid::new_v4(),
            name: "Ticket #4 · Réseau".into(),
            ticket_id: None,
            affected_user: None,
            description: None,
            priority: SessionPriority::Low,
            status: SessionStatus::Created,
            tags: vec![],
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let events = [SessionAttachment {
            id: Uuid::new_v4(),
            session_id: session.id,
            attachment_type: AttachmentType::Note,
            data: serde_json::json!("é".repeat(16_500)),
            timestamp: Utc::now(),
            notes: None,
        }];
        let pdf = export_session_pdf(&session, &events).unwrap();
        let xlsx = export_session_xlsx(&session, &events).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(xlsx.starts_with(b"PK"));
    }
}
