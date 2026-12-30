use crate::models::diagnostic::DiagnosticStatus;
use crate::models::report::DiagnosticReport;
use printpdf::*;
use std::io::BufWriter;

// Alias to avoid conflict with printpdf::Color
use rust_xlsxwriter::Color as XlsxColor;
use rust_xlsxwriter::{Format, FormatAlign, FormatBorder, Workbook};

// ═══════════════════════════════════════════════════════════════════
// Theme colors (XLSX hex values)
// ═══════════════════════════════════════════════════════════════════

const XLSX_BLUE: u32 = 0x2158DF;
const XLSX_BG_DARK: u32 = 0x132039;
const XLSX_GREEN: u32 = 0x067451;
const XLSX_AMBER: u32 = 0xA35705;
const XLSX_RED: u32 = 0xC22C45;
const XLSX_GRAY: u32 = 0x888888;

fn status_label(s: &DiagnosticStatus) -> &'static str {
    match s {
        DiagnosticStatus::Pass => "PASS",
        DiagnosticStatus::Warning => "WARNING",
        DiagnosticStatus::Fail => "FAIL",
        DiagnosticStatus::Error => "ERROR",
        DiagnosticStatus::Skipped => "SKIPPED",
        DiagnosticStatus::Running => "RUNNING",
    }
}

// ═══════════════════════════════════════════════════════════════════
// Font bytes embedded at compile time
// ═══════════════════════════════════════════════════════════════════

const INTER_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const INTER_BOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-Bold.ttf");

// ═══════════════════════════════════════════════════════════════════
// PDF helpers (using printpdf::Color)
// ═══════════════════════════════════════════════════════════════════

fn pdf_rgb(r: f32, g: f32, b: f32) -> Color {
    Color::Rgb(Rgb::new(r, g, b, None))
}

fn pdf_blue() -> Color {
    pdf_rgb(0.13, 0.345, 0.875)
}

fn pdf_gray() -> Color {
    pdf_rgb(0.5, 0.5, 0.5)
}

fn pdf_dark_text() -> Color {
    pdf_rgb(0.2, 0.2, 0.25)
}

fn pdf_body_text() -> Color {
    pdf_rgb(0.3, 0.3, 0.3)
}

fn pdf_muted_text() -> Color {
    pdf_rgb(0.4, 0.4, 0.45)
}

fn pdf_cell_text() -> Color {
    pdf_rgb(0.25, 0.25, 0.3)
}

fn pdf_status_color(status: &DiagnosticStatus) -> Color {
    match status {
        DiagnosticStatus::Pass => pdf_rgb(0.03, 0.45, 0.32),
        DiagnosticStatus::Warning => pdf_rgb(0.64, 0.34, 0.02),
        DiagnosticStatus::Fail | DiagnosticStatus::Error => pdf_rgb(0.76, 0.17, 0.27),
        _ => pdf_gray(),
    }
}

fn xlsx_status_color(status: &DiagnosticStatus) -> XlsxColor {
    match status {
        DiagnosticStatus::Pass => XlsxColor::RGB(XLSX_GREEN),
        DiagnosticStatus::Warning => XlsxColor::RGB(XLSX_AMBER),
        DiagnosticStatus::Fail | DiagnosticStatus::Error => XlsxColor::RGB(XLSX_RED),
        _ => XlsxColor::RGB(XLSX_GRAY),
    }
}

// ═══════════════════════════════════════════════════════════════════
// PDF generation
// ═══════════════════════════════════════════════════════════════════

struct PdfBuilder {
    doc: PdfDocumentReference,
    current_page: PdfPageIndex,
    current_layer: PdfLayerIndex,
    y: Mm,
    page_num: usize,
    font_regular: IndirectFontRef,
    font_bold: IndirectFontRef,
    version: String,
}

const PAGE_W: Mm = Mm(215.9); // US Letter
const PAGE_H: Mm = Mm(279.4);
const MARGIN_LEFT: Mm = Mm(20.0);
const MARGIN_RIGHT: Mm = Mm(20.0);
const MARGIN_TOP: Mm = Mm(20.0);
const MARGIN_BOTTOM: Mm = Mm(25.0);
const CONTENT_W: f32 = 175.9; // PAGE_W - MARGIN_LEFT - MARGIN_RIGHT

impl PdfBuilder {
    fn new(version: &str) -> Result<Self, String> {
        let (doc, page, layer) =
            PdfDocument::new("GP/MEDIC Diagnostic Report", PAGE_W, PAGE_H, "Layer 1");

        let font_regular = doc
            .add_external_font(std::io::Cursor::new(INTER_REGULAR))
            .or_else(|_| doc.add_builtin_font(BuiltinFont::Helvetica))
            .map_err(|e| format!("Cannot load PDF body font ({e})."))?;
        let font_bold = doc
            .add_external_font(std::io::Cursor::new(INTER_BOLD))
            .or_else(|_| doc.add_builtin_font(BuiltinFont::HelveticaBold))
            .map_err(|e| format!("Cannot load PDF heading font ({e})."))?;

        Ok(PdfBuilder {
            doc,
            current_page: page,
            current_layer: layer,
            y: Mm(PAGE_H.0 - MARGIN_TOP.0),
            page_num: 1,
            font_regular,
            font_bold,
            version: version.to_string(),
        })
    }

    fn layer(&self) -> PdfLayerReference {
        self.doc
            .get_page(self.current_page)
            .get_layer(self.current_layer)
    }

    fn check_page_break(&mut self, needed: f32) {
        if self.y.0 - needed < MARGIN_BOTTOM.0 {
            self.new_page();
        }
    }

    fn new_page(&mut self) {
        self.add_footer();
        let (page, layer) = self.doc.add_page(PAGE_W, PAGE_H, "Layer 1");
        self.current_page = page;
        self.current_layer = layer;
        self.page_num += 1;
        self.y = Mm(PAGE_H.0 - MARGIN_TOP.0);
    }

    fn add_footer(&self) {
        let layer = self.layer();
        let text = format!("GP/MEDIC v{} | Page {}", self.version, self.page_num);
        layer.set_fill_color(pdf_gray());
        layer.use_text(text, 8.0, Mm(MARGIN_LEFT.0), Mm(10.0), &self.font_regular);
    }

    fn add_header(&mut self, report: &DiagnosticReport) {
        let layer = self.layer();

        // Title
        layer.set_fill_color(pdf_blue());
        layer.use_text(
            "GP/MEDIC DIAGNOSTIC REPORT",
            18.0,
            MARGIN_LEFT,
            self.y,
            &self.font_bold,
        );
        self.y.0 -= 8.0;

        // Blue horizontal rule
        let line = Line {
            points: vec![
                (Point::new(MARGIN_LEFT, self.y), false),
                (Point::new(Mm(PAGE_W.0 - MARGIN_RIGHT.0), self.y), false),
            ],
            is_closed: false,
        };
        layer.set_outline_color(pdf_blue());
        layer.set_outline_thickness(1.5);
        layer.add_line(line);
        self.y.0 -= 7.0;

        // Metadata lines
        layer.set_fill_color(pdf_body_text());
        let meta_lines = [
            format!("Hostname: {}", report.hostname),
            format!("Generated: {}", report.generated_at),
            format!("Version: GP/MEDIC v{}", report.gp_medic_version),
        ];
        for line_text in &meta_lines {
            layer.use_text(
                line_text.clone(),
                10.0,
                MARGIN_LEFT,
                self.y,
                &self.font_regular,
            );
            self.y.0 -= 5.0;
        }
        if let Some(ref ctx) = report.vpn_context {
            layer.use_text(
                format!("VPN Context: {}", ctx),
                10.0,
                MARGIN_LEFT,
                self.y,
                &self.font_regular,
            );
            self.y.0 -= 5.0;
        }
        self.y.0 -= 6.0;
    }

    fn add_summary_table(&mut self, report: &DiagnosticReport) {
        self.add_section_header("Executive Summary");

        let summaries = build_summary_rows(report);
        if summaries.is_empty() {
            self.add_text_line("No diagnostics have been run.", 10.0, false);
            return;
        }

        // Table header
        self.check_page_break(8.0);
        let layer = self.layer();
        layer.set_fill_color(pdf_dark_text());
        layer.use_text("Diagnostic", 9.0, MARGIN_LEFT, self.y, &self.font_bold);
        layer.use_text(
            "Status",
            9.0,
            Mm(MARGIN_LEFT.0 + 55.0),
            self.y,
            &self.font_bold,
        );
        layer.use_text(
            "Key Finding",
            9.0,
            Mm(MARGIN_LEFT.0 + 82.0),
            self.y,
            &self.font_bold,
        );
        self.y.0 -= 5.5;

        for (name, status, finding) in &summaries {
            self.check_page_break(6.0);
            let layer = self.layer();
            layer.set_fill_color(pdf_body_text());
            layer.use_text(name.clone(), 9.0, MARGIN_LEFT, self.y, &self.font_regular);

            layer.set_fill_color(pdf_status_color(status));
            layer.use_text(
                status_label(status),
                9.0,
                Mm(MARGIN_LEFT.0 + 55.0),
                self.y,
                &self.font_bold,
            );

            layer.set_fill_color(pdf_body_text());
            let finding_truncated = fit_text(finding, 56);
            layer.use_text(
                finding_truncated,
                8.0,
                Mm(MARGIN_LEFT.0 + 82.0),
                self.y,
                &self.font_regular,
            );
            self.y.0 -= 5.5;
        }
        self.y.0 -= 4.0;
    }

    fn add_section_header(&mut self, title: &str) {
        self.check_page_break(14.0);
        let layer = self.layer();
        // Blue accent bar
        let bar = Line {
            points: vec![
                (Point::new(MARGIN_LEFT, Mm(self.y.0 + 1.0)), false),
                (
                    Point::new(Mm(MARGIN_LEFT.0 + 3.0), Mm(self.y.0 + 1.0)),
                    false,
                ),
            ],
            is_closed: false,
        };
        layer.set_outline_color(pdf_blue());
        layer.set_outline_thickness(8.0);
        layer.add_line(bar);

        layer.set_fill_color(pdf_rgb(0.15, 0.15, 0.2));
        layer.use_text(
            title,
            13.0,
            Mm(MARGIN_LEFT.0 + 6.0),
            self.y,
            &self.font_bold,
        );
        self.y.0 -= 8.0;
    }

    fn add_table(&mut self, headers: &[&str], rows: &[Vec<String>]) {
        if rows.is_empty() {
            return;
        }

        let col_count = headers.len();
        let col_w = CONTENT_W / col_count as f32;

        // Header row
        self.check_page_break(6.0);
        let layer = self.layer();
        layer.set_fill_color(pdf_dark_text());
        for (i, hdr) in headers.iter().enumerate() {
            layer.use_text(
                hdr.to_string(),
                8.0,
                Mm(MARGIN_LEFT.0 + (i as f32 * col_w)),
                self.y,
                &self.font_bold,
            );
        }
        self.y.0 -= 5.0;

        // Data rows
        for (ri, row) in rows.iter().enumerate() {
            self.check_page_break(5.5);
            let layer = self.layer();
            // Alternating row background
            if ri % 2 == 0 {
                let alt_color = pdf_rgb(0.95, 0.96, 0.97);
                layer.set_fill_color(alt_color);
                let rect = Line {
                    points: vec![
                        (Point::new(MARGIN_LEFT, Mm(self.y.0 + 3.0)), false),
                        (
                            Point::new(Mm(PAGE_W.0 - MARGIN_RIGHT.0), Mm(self.y.0 + 3.0)),
                            false,
                        ),
                        (
                            Point::new(Mm(PAGE_W.0 - MARGIN_RIGHT.0), Mm(self.y.0 - 2.0)),
                            false,
                        ),
                        (Point::new(MARGIN_LEFT, Mm(self.y.0 - 2.0)), false),
                    ],
                    is_closed: true,
                };
                layer.set_outline_thickness(0.0);
                layer.set_outline_color(pdf_rgb(0.95, 0.96, 0.97));
                layer.add_line(rect);
            }

            layer.set_fill_color(pdf_cell_text());
            for (ci, cell) in row.iter().enumerate() {
                let truncated = fit_text(cell, ((col_w - 2.0) / 1.65) as usize);
                layer.use_text(
                    truncated,
                    8.0,
                    Mm(MARGIN_LEFT.0 + (ci as f32 * col_w)),
                    self.y,
                    &self.font_regular,
                );
            }
            self.y.0 -= 5.0;
        }
        self.y.0 -= 3.0;
    }

    fn add_text_line(&mut self, text: &str, size: f32, bold: bool) {
        self.check_page_break(5.0);
        let layer = self.layer();
        layer.set_fill_color(pdf_body_text());
        let font = if bold {
            &self.font_bold
        } else {
            &self.font_regular
        };
        layer.use_text(
            fit_text(text, (850.0 / size) as usize),
            size,
            MARGIN_LEFT,
            self.y,
            font,
        );
        self.y.0 -= (size / 2.0) + 1.5;
    }

    fn add_key_value(&mut self, key: &str, value: &str) {
        self.check_page_break(5.0);
        let layer = self.layer();
        layer.set_fill_color(pdf_muted_text());
        layer.use_text(key.to_string(), 9.0, MARGIN_LEFT, self.y, &self.font_bold);
        layer.set_fill_color(pdf_cell_text());
        layer.use_text(
            fit_text(value, 68),
            9.0,
            Mm(MARGIN_LEFT.0 + 50.0),
            self.y,
            &self.font_regular,
        );
        self.y.0 -= 5.0;
    }
}

// Byte offsets can split localized Windows interface names and certificate subjects.
fn fit_text(value: &str, limit: usize) -> String {
    if limit == 0 {
        return String::new();
    }
    let mut chars = value.chars().map(|c| if c.is_control() { ' ' } else { c });
    let mut line: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        line.pop();
        line.push('…');
    }
    line
}

fn dns_status(dns: &crate::models::diagnostic::DnsAnalysisResult) -> DiagnosticStatus {
    let any = |status| dns.queries.iter().any(|q| q.status == status);
    if dns.queries.is_empty() || any(DiagnosticStatus::Error) {
        DiagnosticStatus::Error
    } else if any(DiagnosticStatus::Fail) {
        DiagnosticStatus::Fail
    } else if dns.dns_leak_detected
        || !dns.mismatches.is_empty()
        || dns
            .queries
            .iter()
            .any(|q| q.status != DiagnosticStatus::Pass || q.answers.is_empty())
    {
        DiagnosticStatus::Warning
    } else {
        DiagnosticStatus::Pass
    }
}

fn build_summary_rows(report: &DiagnosticReport) -> Vec<(String, DiagnosticStatus, String)> {
    let mut rows = Vec::new();

    if let Some(ref results) = report.latency {
        if !results.is_empty() {
            let worst = results
                .iter()
                .max_by_key(|r| match r.status {
                    DiagnosticStatus::Error => 4,
                    DiagnosticStatus::Fail => 3,
                    DiagnosticStatus::Warning => 2,
                    _ => 1,
                })
                .unwrap();
            rows.push((
                "Latency Profiler".into(),
                worst.status.clone(),
                if worst.packets_sent == 0 {
                    format!("Probe unavailable for {}", worst.target.label)
                } else if worst.packets_received == 0 {
                    format!("No ICMP replies from {}", worst.target.label)
                } else {
                    format!(
                        "{} · {:.1} ms mean, {:.1}% loss",
                        worst.target.label, worst.avg_ms, worst.packet_loss_pct
                    )
                },
            ));
        }
    }

    if let Some(ref dns) = report.dns {
        rows.push((
            "DNS Analyzer".into(),
            dns_status(dns),
            format!(
                "{} queries, {} without answers, {} differences",
                dns.queries.len(),
                dns.queries.iter().filter(|q| q.answers.is_empty()).count(),
                dns.mismatches.len()
            ),
        ));
    }

    if let Some(ref routes) = report.routes {
        let status = if routes.routes.is_empty() {
            DiagnosticStatus::Error
        } else if routes.conflicts.is_empty() {
            DiagnosticStatus::Pass
        } else {
            DiagnosticStatus::Warning
        };
        rows.push((
            "Route Inspector".into(),
            status,
            format!(
                "{} routes ({} GP), {} conflicts",
                routes.routes.len(),
                routes.gp_route_count,
                routes.conflicts.len()
            ),
        ));
    }

    if let Some(ref mtu) = report.mtu {
        rows.push((
            "MTU Discovery".into(),
            mtu.status.clone(),
            format!(
                "Discovered: {}, System: {}, Frag: {}",
                mtu.discovered_mtu,
                mtu.system_mtu,
                if mtu.fragmentation_detected {
                    "Yes"
                } else {
                    "No"
                }
            ),
        ));
    }

    if let Some(ref cert) = report.certificates {
        rows.push((
            "Certificate Validator".into(),
            cert.status.clone(),
            format!(
                "{} chain={} host={}",
                cert.target,
                if cert.chain_valid { "valid" } else { "INVALID" },
                if cert.hostname_match {
                    "match"
                } else {
                    "MISMATCH"
                }
            ),
        ));
    }

    if let Some(ref wfp) = report.wfp {
        let status = if wfp.total_filters == 0 {
            DiagnosticStatus::Error
        } else if wfp.gp_filters.is_empty() {
            DiagnosticStatus::Warning
        } else {
            DiagnosticStatus::Pass
        };
        rows.push((
            "WFP Filters".into(),
            status,
            format!(
                "{} total, {} GP, {} blocking",
                wfp.total_filters,
                wfp.gp_filters.len(),
                wfp.blocking_filters.len()
            ),
        ));
    }

    if let Some(ref proxy) = report.proxy {
        let has_proxy = proxy.winhttp.proxy_server.is_some()
            || proxy.wininet.pac_url.is_some()
            || proxy.wininet.auto_detect
            || proxy.wininet.enabled
            || proxy.env_vars.https_proxy.is_some();
        let status = if proxy.warnings.is_empty() {
            DiagnosticStatus::Pass
        } else {
            DiagnosticStatus::Warning
        };
        rows.push((
            "Proxy / PAC".into(),
            status,
            format!(
                "Configured: {}, Warnings: {}",
                if has_proxy { "Yes" } else { "No" },
                proxy.warnings.len()
            ),
        ));
    }

    if let Some(ref nics) = report.nic_power {
        let warn_count = nics.iter().filter(|n| n.warning.is_some()).count();
        let status = if nics.is_empty() {
            DiagnosticStatus::Error
        } else if warn_count > 0 {
            DiagnosticStatus::Warning
        } else {
            DiagnosticStatus::Pass
        };
        rows.push((
            "NIC Power".into(),
            status,
            format!("{} adapters, {} to review", nics.len(), warn_count),
        ));
    }

    if let Some(ref pangp) = report.pangp_adapter {
        let status = if !pangp.found || pangp.device_error_code.is_some_and(|code| code != 0) {
            DiagnosticStatus::Fail
        } else if pangp.warnings.is_empty() {
            DiagnosticStatus::Pass
        } else {
            DiagnosticStatus::Warning
        };
        rows.push((
            "PANGP Adapter".into(),
            status,
            format!("Found: {}, Status: {}", pangp.found, pangp.status),
        ));
    }

    if let Some(ref cg) = report.credential_guard {
        // Credential Guard presence is inventory, not a demonstrated conflict.
        let status = DiagnosticStatus::Pass;
        rows.push((
            "Credential Guard".into(),
            status,
            format!(
                "CG: {}, VBS: {}",
                if cg.credential_guard_enabled {
                    "On"
                } else {
                    "Off"
                },
                if cg.virtualization_based_security {
                    "On"
                } else {
                    "Off"
                }
            ),
        ));
    }

    if let Some(ref fw) = report.firewall {
        let status = if !fw.blocking_rules.is_empty() {
            DiagnosticStatus::Warning
        } else {
            DiagnosticStatus::Pass
        };
        rows.push((
            "Firewall".into(),
            status,
            format!(
                "Allow rules 443={} ESP={} 4501={}, {} blocks",
                if fw.tcp_443_allowed { "yes" } else { "unseen" },
                if fw.esp_allowed { "yes" } else { "unseen" },
                if fw.udp_4501_allowed { "yes" } else { "unseen" },
                fw.blocking_rules.len()
            ),
        ));
    }

    if let Some(ref clock) = report.clock_skew {
        let status = if clock.skew_seconds.is_none() {
            DiagnosticStatus::Error
        } else if clock.skew_acceptable && !clock.warnings.is_empty() {
            DiagnosticStatus::Warning
        } else if clock.skew_acceptable {
            DiagnosticStatus::Pass
        } else {
            DiagnosticStatus::Fail
        };
        rows.push((
            "Clock Skew".into(),
            status,
            format!(
                "Skew: {}s, Acceptable: {}",
                clock
                    .skew_seconds
                    .map_or("N/A".into(), |s| format!("{:.1}", s)),
                if clock.skew_acceptable { "Yes" } else { "No" }
            ),
        ));
    }

    if let Some(ref vpns) = report.competing_vpns {
        let status = if vpns.detected.is_empty() && !vpns.warnings.is_empty() {
            DiagnosticStatus::Error
        } else if vpns.detected.is_empty() {
            DiagnosticStatus::Pass
        } else {
            DiagnosticStatus::Warning
        };
        rows.push((
            "Competing VPNs".into(),
            status,
            format!("{} detected", vpns.detected.len()),
        ));
    }

    rows
}

pub fn generate_pdf(report: &DiagnosticReport) -> Result<Vec<u8>, String> {
    let mut pdf = PdfBuilder::new(&report.gp_medic_version)?;

    pdf.add_header(report);
    pdf.add_summary_table(report);

    // --- Per-diagnostic sections ---

    if let Some(ref results) = report.latency {
        if !results.is_empty() {
            pdf.add_section_header("Latency Profiler");
            let headers = &[
                "Target", "Avg", "Min", "Max", "P95", "Jitter", "Loss%", "Status",
            ];
            let rows: Vec<Vec<String>> = results
                .iter()
                .map(|r| {
                    if r.packets_received == 0 {
                        let mut row = vec!["N/A".to_string(); headers.len()];
                        row[0] = r.target.label.clone();
                        if r.packets_sent > 0 {
                            row[6] = "100".into();
                        }
                        row[7] = status_label(&r.status).into();
                        return row;
                    }
                    vec![
                        r.target.label.clone(),
                        format!("{:.1}", r.avg_ms),
                        format!("{:.1}", r.min_ms),
                        format!("{:.1}", r.max_ms),
                        format!("{:.1}", r.p95_ms),
                        format!("{:.1}", r.jitter_ms),
                        format!("{:.1}", r.packet_loss_pct),
                        status_label(&r.status).to_string(),
                    ]
                })
                .collect();
            pdf.add_table(headers, &rows);
        }
    }

    if let Some(ref dns) = report.dns {
        pdf.add_section_header("DNS Analysis");
        pdf.add_key_value(
            "DNS traffic path",
            if dns.dns_leak_detected {
                "Review source evidence"
            } else {
                "Not observed by resolver tests"
            },
        );
        pdf.add_key_value("NRPT Rules:", &dns.nrpt_rules.len().to_string());
        pdf.add_key_value("Mismatches:", &dns.mismatches.len().to_string());

        if !dns.queries.is_empty() {
            let headers = &["Domain", "Resolver", "Answers", "Latency", "Status"];
            let rows: Vec<Vec<String>> = dns
                .queries
                .iter()
                .map(|q| {
                    vec![
                        q.query_name.clone(),
                        q.resolver.clone(),
                        q.error.clone().unwrap_or_else(|| q.answers.join(", ")),
                        format!("{:.1}ms", q.latency_ms),
                        status_label(&q.status).to_string(),
                    ]
                })
                .collect();
            pdf.add_table(headers, &rows);
        }
    }

    if let Some(ref routes) = report.routes {
        pdf.add_section_header("Route Inspector");
        pdf.add_key_value("Total Routes:", &routes.routes.len().to_string());
        pdf.add_key_value("GP Routes:", &routes.gp_route_count.to_string());
        pdf.add_key_value("Conflicts:", &routes.conflicts.len().to_string());
        pdf.add_key_value(
            "Default Gateway:",
            routes.default_gateway.as_deref().unwrap_or("N/A"),
        );

        let headers = &[
            "Destination",
            "Netmask",
            "Gateway",
            "Interface",
            "Metric",
            "GP",
        ];
        let rows: Vec<Vec<String>> = routes
            .routes
            .iter()
            .map(|r| {
                vec![
                    r.destination.clone(),
                    r.netmask.clone(),
                    r.gateway.clone(),
                    r.interface_name.clone().unwrap_or_default(),
                    r.metric.to_string(),
                    if r.is_gp_route { "Yes" } else { "No" }.to_string(),
                ]
            })
            .collect();
        pdf.add_table(headers, &rows);
    }

    if let Some(ref mtu) = report.mtu {
        pdf.add_section_header("MTU Discovery");
        pdf.add_key_value("Target:", &mtu.target);
        pdf.add_key_value("Interface:", &mtu.interface_name);
        pdf.add_key_value("Discovered MTU:", &mtu.discovered_mtu.to_string());
        pdf.add_key_value("System MTU:", &mtu.system_mtu.to_string());
        pdf.add_key_value("Recommended:", &mtu.recommended_mtu.to_string());
        pdf.add_key_value(
            "Fragmentation:",
            if mtu.fragmentation_detected {
                "Detected"
            } else {
                "None"
            },
        );

        if !mtu.test_log.is_empty() {
            let headers = &["Size", "Success", "Latency"];
            let rows: Vec<Vec<String>> = mtu
                .test_log
                .iter()
                .map(|p| {
                    vec![
                        p.size.to_string(),
                        if p.success { "Yes" } else { "No" }.to_string(),
                        p.latency_ms.map_or("N/A".into(), |l| format!("{:.1}ms", l)),
                    ]
                })
                .collect();
            pdf.add_table(headers, &rows);
        }
    }

    if let Some(ref cert) = report.certificates {
        pdf.add_section_header("Certificate Validation");
        pdf.add_key_value("Target:", &format!("{}:{}", cert.target, cert.port));
        pdf.add_key_value("Chain Valid:", if cert.chain_valid { "Yes" } else { "No" });
        pdf.add_key_value(
            "Hostname Match:",
            if cert.hostname_match { "Yes" } else { "No" },
        );
        pdf.add_key_value("TLS Version:", &cert.tls_version);
        pdf.add_key_value("Bulk cipher", &cert.cipher_suite);
        pdf.add_key_value(
            "Revocation",
            cert.revocation_status.as_deref().unwrap_or("Not checked"),
        );
        for warning in &cert.warnings {
            pdf.add_text_line(warning, 8.0, false);
        }

        if !cert.chain.is_empty() {
            let headers = &["Subject", "Issuer", "Expires", "Days Left"];
            let rows: Vec<Vec<String>> = cert
                .chain
                .iter()
                .map(|c| {
                    vec![
                        c.subject.clone(),
                        c.issuer.clone(),
                        c.not_after.clone(),
                        c.days_until_expiry.to_string(),
                    ]
                })
                .collect();
            pdf.add_table(headers, &rows);
        }
    }

    // Extended diagnostics section
    let has_extended = report.wfp.is_some()
        || report.proxy.is_some()
        || report.nic_power.is_some()
        || report.pangp_adapter.is_some()
        || report.credential_guard.is_some()
        || report.firewall.is_some()
        || report.clock_skew.is_some()
        || report.competing_vpns.is_some();

    if has_extended {
        pdf.add_section_header("Extended Diagnostics");

        if let Some(ref wfp) = report.wfp {
            pdf.add_text_line(
                &format!(
                    "WFP: {} total filters, {} GP, {} blocking",
                    wfp.total_filters,
                    wfp.gp_filters.len(),
                    wfp.blocking_filters.len()
                ),
                9.0,
                false,
            );
        }
        if let Some(ref proxy) = report.proxy {
            let proxy_str = proxy
                .winhttp
                .proxy_server
                .as_deref()
                .or(proxy.wininet.proxy_server.as_deref())
                .unwrap_or("None");
            pdf.add_text_line(&format!("Proxy: {}", proxy_str), 9.0, false);
        }
        if let Some(ref fw) = report.firewall {
            pdf.add_text_line(
                &format!(
                    "Allow rules for TCP443={} ESP={} UDP4501={}, {} potential blocks",
                    if fw.tcp_443_allowed { "yes" } else { "unseen" },
                    if fw.esp_allowed { "yes" } else { "unseen" },
                    if fw.udp_4501_allowed { "yes" } else { "unseen" },
                    fw.blocking_rules.len()
                ),
                9.0,
                false,
            );
        }
        if let Some(ref pangp) = report.pangp_adapter {
            pdf.add_text_line(
                &format!(
                    "PANGP Adapter: found={}, status={}",
                    pangp.found, pangp.status
                ),
                9.0,
                false,
            );
        }
        if let Some(ref cg) = report.credential_guard {
            pdf.add_text_line(
                &format!(
                    "Credential Guard: {}, VBS: {}",
                    if cg.credential_guard_enabled {
                        "Enabled"
                    } else {
                        "Disabled"
                    },
                    if cg.virtualization_based_security {
                        "Enabled"
                    } else {
                        "Disabled"
                    }
                ),
                9.0,
                false,
            );
        }
        if let Some(ref clock) = report.clock_skew {
            pdf.add_text_line(
                &format!(
                    "Clock Skew: {}s (acceptable: {})",
                    clock
                        .skew_seconds
                        .map_or("N/A".into(), |s| format!("{:.1}", s)),
                    if clock.skew_acceptable { "Yes" } else { "No" }
                ),
                9.0,
                false,
            );
        }
        if let Some(ref vpns) = report.competing_vpns {
            if vpns.detected.is_empty() {
                pdf.add_text_line("Competing VPNs: None detected", 9.0, false);
            } else {
                for v in &vpns.detected {
                    pdf.add_text_line(
                        &format!(
                            "Competing VPN: {} ({}), conflict: {}",
                            v.name, v.process_name, v.conflict_level
                        ),
                        9.0,
                        false,
                    );
                }
            }
        }
        if let Some(ref nics) = report.nic_power {
            for n in nics {
                pdf.add_text_line(
                    &format!(
                        "NIC: {} | power_off={} | GP={}",
                        n.adapter_name, n.allow_power_off, n.is_gp_adapter
                    ),
                    8.0,
                    false,
                );
            }
        }
    }

    pdf.add_footer();
    let mut buf = Vec::new();
    {
        let mut writer = BufWriter::new(&mut buf);
        pdf.doc
            .save(&mut writer)
            .map_err(|e| format!("PDF save error: {}", e))?;
    }
    Ok(buf)
}

// ═══════════════════════════════════════════════════════════════════
// XLSX generation
// ═══════════════════════════════════════════════════════════════════

pub fn generate_xlsx(report: &DiagnosticReport) -> Result<Vec<u8>, String> {
    let mut workbook = Workbook::new();

    // Shared formats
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

    let bold_fmt = Format::new().set_bold().set_font_size(10);

    let meta_label_fmt = Format::new().set_bold().set_font_size(11);
    let meta_value_fmt = Format::new().set_font_size(11);

    // ═══ Summary Sheet ═══
    let summary = workbook.add_worksheet();
    summary.set_name("Summary").map_err(|e| e.to_string())?;
    summary
        .write_with_format(0, 0, "GP/MEDIC Diagnostic Report", &title_fmt)
        .map_err(|e| e.to_string())?;

    let meta_rows: Vec<(&str, String)> = vec![
        ("Hostname:", report.hostname.clone()),
        ("Generated:", report.generated_at.clone()),
        ("Version:", format!("GP/MEDIC v{}", report.gp_medic_version)),
        (
            "VPN Context:",
            report.vpn_context.clone().unwrap_or_else(|| "N/A".into()),
        ),
    ];
    for (i, (label, value)) in meta_rows.iter().enumerate() {
        let row = (i + 2) as u32;
        summary
            .write_with_format(row, 0, *label, &meta_label_fmt)
            .map_err(|e| e.to_string())?;
        summary
            .write_with_format(row, 1, value.as_str(), &meta_value_fmt)
            .map_err(|e| e.to_string())?;
    }

    // Summary table
    let summary_data = build_summary_rows(report);
    if !summary_data.is_empty() {
        let start_row: u32 = 8;
        let cols = ["Diagnostic", "Status", "Key Finding"];
        for (ci, col) in cols.iter().enumerate() {
            summary
                .write_with_format(start_row, ci as u16, *col, &header_fmt)
                .map_err(|e| e.to_string())?;
        }
        for (ri, (name, status, finding)) in summary_data.iter().enumerate() {
            let row = start_row + 1 + ri as u32;
            summary
                .write_with_format(row, 0, name.as_str(), &cell_fmt)
                .map_err(|e| e.to_string())?;
            let status_fmt = Format::new()
                .set_bold()
                .set_font_color(xlsx_status_color(status))
                .set_border(FormatBorder::Thin)
                .set_align(FormatAlign::Center);
            summary
                .write_with_format(row, 1, status_label(status), &status_fmt)
                .map_err(|e| e.to_string())?;
            summary
                .write_with_format(row, 2, finding.as_str(), &cell_fmt)
                .map_err(|e| e.to_string())?;
        }
        summary.set_column_width(0, 22).map_err(|e| e.to_string())?;
        summary.set_column_width(1, 28).map_err(|e| e.to_string())?;
        summary.set_column_width(2, 70).map_err(|e| e.to_string())?;
    }

    // ═══ Latency Sheet ═══
    if let Some(ref results) = report.latency {
        if !results.is_empty() {
            let sheet = workbook.add_worksheet();
            sheet.set_name("Latency").map_err(|e| e.to_string())?;
            sheet
                .write_with_format(0, 0, "Latency Profiler Results", &title_fmt)
                .map_err(|e| e.to_string())?;

            let cols = [
                "Target",
                "Avg (ms)",
                "Min (ms)",
                "Max (ms)",
                "Median (ms)",
                "P95 (ms)",
                "P99 (ms)",
                "Jitter (ms)",
                "Loss %",
                "Status",
            ];
            for (ci, col) in cols.iter().enumerate() {
                sheet
                    .write_with_format(2, ci as u16, *col, &header_fmt)
                    .map_err(|e| e.to_string())?;
            }
            for (ri, r) in results.iter().enumerate() {
                let row = 3 + ri as u32;
                sheet
                    .write_with_format(row, 0, r.target.label.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                if r.packets_received > 0 {
                    let values = [
                        r.avg_ms,
                        r.min_ms,
                        r.max_ms,
                        r.median_ms,
                        r.p95_ms,
                        r.p99_ms,
                        r.jitter_ms,
                    ];
                    for (col, value) in values.into_iter().enumerate() {
                        sheet
                            .write_with_format(row, col as u16 + 1, value, &cell_fmt)
                            .map_err(|e| e.to_string())?;
                    }
                }
                if r.packets_sent > 0 {
                    sheet
                        .write_with_format(row, 8, r.packet_loss_pct, &cell_fmt)
                        .map_err(|e| e.to_string())?;
                }
                let sfmt = Format::new()
                    .set_bold()
                    .set_font_color(xlsx_status_color(&r.status))
                    .set_border(FormatBorder::Thin);
                sheet
                    .write_with_format(row, 9, status_label(&r.status), &sfmt)
                    .map_err(|e| e.to_string())?;
            }
            for ci in 0..10u16 {
                sheet
                    .set_column_width(ci, if ci == 0 { 20 } else { 12 })
                    .map_err(|e| e.to_string())?;
            }
        }
    }

    // ═══ DNS Sheet ═══
    if let Some(ref dns) = report.dns {
        let sheet = workbook.add_worksheet();
        sheet.set_name("DNS").map_err(|e| e.to_string())?;
        sheet
            .write_with_format(0, 0, "DNS Analysis", &title_fmt)
            .map_err(|e| e.to_string())?;
        sheet
            .write_with_format(2, 0, "DNS traffic path", &bold_fmt)
            .map_err(|e| e.to_string())?;
        sheet
            .write(
                2,
                1,
                if dns.dns_leak_detected {
                    "Review source evidence"
                } else {
                    "Not observed by resolver tests"
                },
            )
            .map_err(|e| e.to_string())?;

        if !dns.queries.is_empty() {
            let cols = [
                "Domain",
                "Type",
                "Resolver",
                "Answers",
                "Latency (ms)",
                "Status",
                "Group",
                "Query error",
            ];
            let start = 4u32;
            for (ci, col) in cols.iter().enumerate() {
                sheet
                    .write_with_format(start, ci as u16, *col, &header_fmt)
                    .map_err(|e| e.to_string())?;
            }
            for (ri, q) in dns.queries.iter().enumerate() {
                let row = start + 1 + ri as u32;
                sheet
                    .write_with_format(row, 0, q.query_name.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 1, q.record_type.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 2, q.resolver.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 3, q.answers.join(", ").as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 4, q.latency_ms, &cell_fmt)
                    .map_err(|e| e.to_string())?;
                let sfmt = Format::new()
                    .set_bold()
                    .set_font_color(xlsx_status_color(&q.status))
                    .set_border(FormatBorder::Thin);
                sheet
                    .write_with_format(row, 5, status_label(&q.status), &sfmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 6, q.resolver_label.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 7, q.error.as_deref().unwrap_or(""), &cell_fmt)
                    .map_err(|e| e.to_string())?;
            }
            sheet.set_column_width(0, 25).map_err(|e| e.to_string())?;
            sheet.set_column_width(1, 8).map_err(|e| e.to_string())?;
            sheet.set_column_width(2, 18).map_err(|e| e.to_string())?;
            sheet.set_column_width(3, 35).map_err(|e| e.to_string())?;
            sheet.set_column_width(4, 14).map_err(|e| e.to_string())?;
            sheet.set_column_width(5, 12).map_err(|e| e.to_string())?;
            sheet.set_column_width(6, 16).map_err(|e| e.to_string())?;
            sheet.set_column_width(7, 65).map_err(|e| e.to_string())?;
        }

        if !dns.mismatches.is_empty() {
            let offset = 4 + dns.queries.len() as u32 + 3;
            sheet
                .write_with_format(offset, 0, "DNS Mismatches", &bold_fmt)
                .map_err(|e| e.to_string())?;
            let cols = ["Domain", "GP Result", "System Result", "Severity"];
            for (ci, col) in cols.iter().enumerate() {
                sheet
                    .write_with_format(offset + 1, ci as u16, *col, &header_fmt)
                    .map_err(|e| e.to_string())?;
            }
            for (ri, m) in dns.mismatches.iter().enumerate() {
                let row = offset + 2 + ri as u32;
                sheet
                    .write_with_format(row, 0, m.domain.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 1, m.gp_result.join(", ").as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 2, m.system_result.join(", ").as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                let sfmt = Format::new()
                    .set_bold()
                    .set_font_color(xlsx_status_color(&m.severity))
                    .set_border(FormatBorder::Thin);
                sheet
                    .write_with_format(row, 3, status_label(&m.severity), &sfmt)
                    .map_err(|e| e.to_string())?;
            }
        }
    }

    // ═══ Routes Sheet ═══
    if let Some(ref routes) = report.routes {
        let sheet = workbook.add_worksheet();
        sheet.set_name("Routes").map_err(|e| e.to_string())?;
        sheet
            .write_with_format(0, 0, "Route Analysis", &title_fmt)
            .map_err(|e| e.to_string())?;

        sheet
            .write_with_format(2, 0, "Total Routes:", &bold_fmt)
            .map_err(|e| e.to_string())?;
        sheet
            .write(2, 1, routes.routes.len() as f64)
            .map_err(|e| e.to_string())?;
        sheet
            .write_with_format(3, 0, "GP Routes:", &bold_fmt)
            .map_err(|e| e.to_string())?;
        sheet
            .write(3, 1, routes.gp_route_count as f64)
            .map_err(|e| e.to_string())?;
        sheet
            .write_with_format(4, 0, "Conflicts:", &bold_fmt)
            .map_err(|e| e.to_string())?;
        sheet
            .write(4, 1, routes.conflicts.len() as f64)
            .map_err(|e| e.to_string())?;

        let cols = [
            "Destination",
            "Netmask",
            "Gateway",
            "Interface",
            "Metric",
            "GP Route",
        ];
        let start = 6u32;
        for (ci, col) in cols.iter().enumerate() {
            sheet
                .write_with_format(start, ci as u16, *col, &header_fmt)
                .map_err(|e| e.to_string())?;
        }
        for (ri, r) in routes.routes.iter().enumerate() {
            let row = start + 1 + ri as u32;
            sheet
                .write_with_format(row, 0, r.destination.as_str(), &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_with_format(row, 1, r.netmask.as_str(), &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_with_format(row, 2, r.gateway.as_str(), &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_with_format(row, 3, r.interface_name.as_deref().unwrap_or(""), &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_with_format(row, 4, r.metric as f64, &cell_fmt)
                .map_err(|e| e.to_string())?;
            let gp_fmt = if r.is_gp_route {
                Format::new()
                    .set_bold()
                    .set_font_color(XlsxColor::RGB(XLSX_BLUE))
                    .set_border(FormatBorder::Thin)
            } else {
                cell_fmt.clone()
            };
            sheet
                .write_with_format(row, 5, if r.is_gp_route { "Yes" } else { "No" }, &gp_fmt)
                .map_err(|e| e.to_string())?;
        }
        for ci in 0..6u16 {
            sheet
                .set_column_width(ci, if ci < 4 { 18 } else { 10 })
                .map_err(|e| e.to_string())?;
        }

        if !routes.conflicts.is_empty() {
            let offset = start + 1 + routes.routes.len() as u32 + 2;
            sheet
                .write_with_format(offset, 0, "Route Conflicts", &bold_fmt)
                .map_err(|e| e.to_string())?;
            let cols = ["Destination", "Description"];
            for (ci, col) in cols.iter().enumerate() {
                sheet
                    .write_with_format(offset + 1, ci as u16, *col, &header_fmt)
                    .map_err(|e| e.to_string())?;
            }
            for (ri, c) in routes.conflicts.iter().enumerate() {
                let row = offset + 2 + ri as u32;
                sheet
                    .write_with_format(row, 0, c.destination.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 1, c.description.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
            }
        }
    }

    // ═══ MTU Sheet ═══
    if let Some(ref mtu) = report.mtu {
        let sheet = workbook.add_worksheet();
        sheet.set_name("MTU").map_err(|e| e.to_string())?;
        sheet
            .write_with_format(0, 0, "MTU Discovery", &title_fmt)
            .map_err(|e| e.to_string())?;

        let kv: Vec<(&str, String)> = vec![
            ("Target:", mtu.target.clone()),
            ("Interface:", mtu.interface_name.clone()),
            ("Discovered MTU:", mtu.discovered_mtu.to_string()),
            ("System MTU:", mtu.system_mtu.to_string()),
            ("Recommended:", mtu.recommended_mtu.to_string()),
            (
                "Fragmentation:",
                if mtu.fragmentation_detected {
                    "Detected"
                } else {
                    "None"
                }
                .into(),
            ),
            ("Status:", status_label(&mtu.status).into()),
        ];
        for (i, (k, v)) in kv.iter().enumerate() {
            let row = 2 + i as u32;
            sheet
                .write_with_format(row, 0, *k, &bold_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_with_format(row, 1, v.as_str(), &cell_fmt)
                .map_err(|e| e.to_string())?;
        }

        if !mtu.test_log.is_empty() {
            let start = 2 + kv.len() as u32 + 1;
            let cols = ["Size", "Success", "Latency (ms)"];
            for (ci, col) in cols.iter().enumerate() {
                sheet
                    .write_with_format(start, ci as u16, *col, &header_fmt)
                    .map_err(|e| e.to_string())?;
            }
            for (ri, p) in mtu.test_log.iter().enumerate() {
                let row = start + 1 + ri as u32;
                sheet
                    .write_with_format(row, 0, p.size as f64, &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 1, if p.success { "Yes" } else { "No" }, &cell_fmt)
                    .map_err(|e| e.to_string())?;
                let latency_str = p
                    .latency_ms
                    .map_or("N/A".to_string(), |l| format!("{:.1}", l));
                sheet
                    .write_with_format(row, 2, latency_str.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
            }
        }
        sheet.set_column_width(0, 18).map_err(|e| e.to_string())?;
        sheet.set_column_width(1, 18).map_err(|e| e.to_string())?;
        sheet.set_column_width(2, 14).map_err(|e| e.to_string())?;
    }

    // ═══ Certificates Sheet ═══
    if let Some(ref cert) = report.certificates {
        let sheet = workbook.add_worksheet();
        sheet.set_name("Certificates").map_err(|e| e.to_string())?;
        sheet
            .write_with_format(0, 0, "Certificate Validation", &title_fmt)
            .map_err(|e| e.to_string())?;

        let kv: Vec<(&str, String)> = vec![
            ("Target:", format!("{}:{}", cert.target, cert.port)),
            (
                "Chain Valid:",
                if cert.chain_valid { "Yes" } else { "No" }.into(),
            ),
            (
                "Hostname Match:",
                if cert.hostname_match { "Yes" } else { "No" }.into(),
            ),
            ("TLS Version:", cert.tls_version.clone()),
            ("Bulk cipher", cert.cipher_suite.clone()),
            (
                "Revocation",
                cert.revocation_status
                    .clone()
                    .unwrap_or_else(|| "Not checked".into()),
            ),
            ("Warnings", cert.warnings.join(" · ")),
            ("Status:", status_label(&cert.status).into()),
        ];
        for (i, (k, v)) in kv.iter().enumerate() {
            let row = 2 + i as u32;
            sheet
                .write_with_format(row, 0, *k, &bold_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_with_format(row, 1, v.as_str(), &cell_fmt)
                .map_err(|e| e.to_string())?;
        }

        if !cert.chain.is_empty() {
            let start = 2 + kv.len() as u32 + 1;
            let cols = [
                "Subject",
                "Issuer",
                "Not Before",
                "Not After",
                "Days Left",
                "Expired",
                "Self-Signed",
            ];
            for (ci, col) in cols.iter().enumerate() {
                sheet
                    .write_with_format(start, ci as u16, *col, &header_fmt)
                    .map_err(|e| e.to_string())?;
            }
            for (ri, c) in cert.chain.iter().enumerate() {
                let row = start + 1 + ri as u32;
                sheet
                    .write_with_format(row, 0, c.subject.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 1, c.issuer.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 2, c.not_before.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 3, c.not_after.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 4, c.days_until_expiry as f64, &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 5, if c.is_expired { "Yes" } else { "No" }, &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(
                        row,
                        6,
                        if c.is_self_signed { "Yes" } else { "No" },
                        &cell_fmt,
                    )
                    .map_err(|e| e.to_string())?;
            }
            for ci in 0..7u16 {
                sheet
                    .set_column_width(ci, if ci < 2 { 30 } else { 16 })
                    .map_err(|e| e.to_string())?;
            }
        }
    }

    // ═══ Extended Sheet ═══
    let has_extended = report.wfp.is_some()
        || report.proxy.is_some()
        || report.nic_power.is_some()
        || report.pangp_adapter.is_some()
        || report.credential_guard.is_some()
        || report.firewall.is_some()
        || report.clock_skew.is_some()
        || report.competing_vpns.is_some();

    if has_extended {
        let sheet = workbook.add_worksheet();
        sheet.set_name("Extended").map_err(|e| e.to_string())?;
        sheet
            .write_with_format(0, 0, "Extended Diagnostics", &title_fmt)
            .map_err(|e| e.to_string())?;

        let mut row: u32 = 2;

        if let Some(ref wfp) = report.wfp {
            sheet
                .write_with_format(row, 0, "WFP Filter Analysis", &bold_fmt)
                .map_err(|e| e.to_string())?;
            row += 1;
            sheet
                .write_with_format(row, 0, "Total Filters:", &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write(row, 1, wfp.total_filters as f64)
                .map_err(|e| e.to_string())?;
            row += 1;
            sheet
                .write_with_format(row, 0, "GP Filters:", &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write(row, 1, wfp.gp_filters.len() as f64)
                .map_err(|e| e.to_string())?;
            row += 1;
            sheet
                .write_with_format(row, 0, "Blocking Filters:", &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write(row, 1, wfp.blocking_filters.len() as f64)
                .map_err(|e| e.to_string())?;
            row += 2;
        }

        if let Some(ref proxy) = report.proxy {
            sheet
                .write_with_format(row, 0, "Proxy / PAC Configuration", &bold_fmt)
                .map_err(|e| e.to_string())?;
            row += 1;
            sheet
                .write_with_format(row, 0, "WinHTTP Proxy:", &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write(
                    row,
                    1,
                    proxy.winhttp.proxy_server.as_deref().unwrap_or("None"),
                )
                .map_err(|e| e.to_string())?;
            row += 1;
            sheet
                .write_with_format(row, 0, "WinINET Proxy:", &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write(
                    row,
                    1,
                    proxy.wininet.proxy_server.as_deref().unwrap_or("None"),
                )
                .map_err(|e| e.to_string())?;
            row += 1;
            sheet
                .write_with_format(row, 0, "WinINET Enabled:", &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write(row, 1, if proxy.wininet.enabled { "Yes" } else { "No" })
                .map_err(|e| e.to_string())?;
            row += 2;
        }

        if let Some(ref fw) = report.firewall {
            sheet
                .write_with_format(row, 0, "Firewall Analysis", &bold_fmt)
                .map_err(|e| e.to_string())?;
            row += 1;
            let checks = [
                ("TCP 443:", fw.tcp_443_allowed),
                ("UDP 4501:", fw.udp_4501_allowed),
                ("ESP:", fw.esp_allowed),
            ];
            for (label, allowed) in &checks {
                sheet
                    .write_with_format(row, 0, *label, &cell_fmt)
                    .map_err(|e| e.to_string())?;
                let sfmt = Format::new()
                    .set_bold()
                    .set_font_color(XlsxColor::RGB(XLSX_BG_DARK))
                    .set_border(FormatBorder::Thin);
                sheet
                    .write_with_format(
                        row,
                        1,
                        if *allowed {
                            "Allow rule found"
                        } else {
                            "No allow rule found"
                        },
                        &sfmt,
                    )
                    .map_err(|e| e.to_string())?;
                row += 1;
            }
            sheet
                .write_with_format(row, 0, "GP Rules:", &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write(row, 1, fw.gp_rules.len() as f64)
                .map_err(|e| e.to_string())?;
            row += 1;
            sheet
                .write_with_format(row, 0, "Blocking Rules:", &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write(row, 1, fw.blocking_rules.len() as f64)
                .map_err(|e| e.to_string())?;
            row += 2;
        }

        if let Some(ref nics) = report.nic_power {
            sheet
                .write_with_format(row, 0, "NIC Power Management", &bold_fmt)
                .map_err(|e| e.to_string())?;
            row += 1;
            let cols = ["Adapter", "Power Off", "GP Adapter", "Warning"];
            for (ci, col) in cols.iter().enumerate() {
                sheet
                    .write_with_format(row, ci as u16, *col, &header_fmt)
                    .map_err(|e| e.to_string())?;
            }
            row += 1;
            for n in nics {
                sheet
                    .write_with_format(row, 0, n.adapter_name.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(
                        row,
                        1,
                        if n.allow_power_off { "Yes" } else { "No" },
                        &cell_fmt,
                    )
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(
                        row,
                        2,
                        if n.is_gp_adapter { "Yes" } else { "No" },
                        &cell_fmt,
                    )
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 3, n.warning.as_deref().unwrap_or(""), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                row += 1;
            }
            row += 1;
        }

        if let Some(ref pangp) = report.pangp_adapter {
            sheet
                .write_with_format(row, 0, "PANGP Adapter", &bold_fmt)
                .map_err(|e| e.to_string())?;
            row += 1;
            let kv_items: Vec<(&str, String)> = vec![
                ("Found:", if pangp.found { "Yes" } else { "No" }.into()),
                ("Name:", pangp.name.clone()),
                ("Status:", pangp.status.clone()),
                (
                    "Driver Version:",
                    pangp.driver_version.clone().unwrap_or_else(|| "N/A".into()),
                ),
                (
                    "MAC Address:",
                    pangp.mac_address.clone().unwrap_or_else(|| "N/A".into()),
                ),
                ("MTU:", pangp.mtu.map_or("N/A".into(), |m| m.to_string())),
            ];
            for (k, v) in &kv_items {
                sheet
                    .write_with_format(row, 0, *k, &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 1, v.as_str(), &cell_fmt)
                    .map_err(|e| e.to_string())?;
                row += 1;
            }
            row += 1;
        }

        if let Some(ref cg) = report.credential_guard {
            sheet
                .write_with_format(row, 0, "Credential Guard", &bold_fmt)
                .map_err(|e| e.to_string())?;
            row += 1;
            let items = [
                ("Credential Guard:", cg.credential_guard_enabled),
                ("Device Guard:", cg.device_guard_enabled),
                ("VBS:", cg.virtualization_based_security),
                ("Windows Hello:", cg.windows_hello_configured),
            ];
            for (k, v) in &items {
                sheet
                    .write_with_format(row, 0, *k, &cell_fmt)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_with_format(row, 1, if *v { "Enabled" } else { "Disabled" }, &cell_fmt)
                    .map_err(|e| e.to_string())?;
                row += 1;
            }
            row += 1;
        }

        if let Some(ref clock) = report.clock_skew {
            sheet
                .write_with_format(row, 0, "Clock Skew", &bold_fmt)
                .map_err(|e| e.to_string())?;
            row += 1;
            sheet
                .write_with_format(row, 0, "Local Time:", &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write(row, 1, clock.local_time.as_str())
                .map_err(|e| e.to_string())?;
            row += 1;
            sheet
                .write_with_format(row, 0, "NTP Server:", &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write(row, 1, clock.ntp_server.as_str())
                .map_err(|e| e.to_string())?;
            row += 1;
            sheet
                .write_with_format(row, 0, "Skew (seconds):", &cell_fmt)
                .map_err(|e| e.to_string())?;
            let skew_str = clock
                .skew_seconds
                .map_or("N/A".to_string(), |s| format!("{:.2}", s));
            sheet
                .write(row, 1, skew_str.as_str())
                .map_err(|e| e.to_string())?;
            row += 1;
            sheet
                .write_with_format(row, 0, "Acceptable:", &cell_fmt)
                .map_err(|e| e.to_string())?;
            let sfmt = Format::new()
                .set_bold()
                .set_font_color(if clock.skew_acceptable {
                    XlsxColor::RGB(XLSX_GREEN)
                } else {
                    XlsxColor::RGB(XLSX_RED)
                });
            sheet
                .write_with_format(
                    row,
                    1,
                    if clock.skew_acceptable { "Yes" } else { "No" },
                    &sfmt,
                )
                .map_err(|e| e.to_string())?;
            row += 2;
        }

        if let Some(ref vpns) = report.competing_vpns {
            sheet
                .write_with_format(row, 0, "Competing VPNs", &bold_fmt)
                .map_err(|e| e.to_string())?;
            row += 1;
            if vpns.detected.is_empty() {
                sheet
                    .write(row, 0, "No competing VPNs detected")
                    .map_err(|e| e.to_string())?;
            } else {
                let cols = ["Name", "Process", "Running", "Conflict Level"];
                for (ci, col) in cols.iter().enumerate() {
                    sheet
                        .write_with_format(row, ci as u16, *col, &header_fmt)
                        .map_err(|e| e.to_string())?;
                }
                row += 1;
                for v in &vpns.detected {
                    sheet
                        .write_with_format(row, 0, v.name.as_str(), &cell_fmt)
                        .map_err(|e| e.to_string())?;
                    sheet
                        .write_with_format(row, 1, v.process_name.as_str(), &cell_fmt)
                        .map_err(|e| e.to_string())?;
                    sheet
                        .write_with_format(row, 2, if v.running { "Yes" } else { "No" }, &cell_fmt)
                        .map_err(|e| e.to_string())?;
                    sheet
                        .write_with_format(row, 3, v.conflict_level.as_str(), &cell_fmt)
                        .map_err(|e| e.to_string())?;
                    row += 1;
                }
            }
        }

        sheet.set_column_width(0, 22).map_err(|e| e.to_string())?;
        sheet.set_column_width(1, 30).map_err(|e| e.to_string())?;
        sheet.set_column_width(2, 14).map_err(|e| e.to_string())?;
        sheet.set_column_width(3, 30).map_err(|e| e.to_string())?;
    }

    let buf = workbook
        .save_to_buffer()
        .map_err(|e| format!("XLSX save error: {}", e))?;
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_text_is_unicode_safe() {
        assert_eq!(fit_text("ééé日", 3), "éé…");
        assert_eq!(fit_text("漢字", 2), "漢字");
        assert_eq!(fit_text("a\nb", 4), "a b");
        assert_eq!(fit_text("résumé", 0), "");
    }

    #[test]
    fn reports_reflect_failed_queries_without_claiming_a_dns_leak() {
        let report: DiagnosticReport = serde_json::from_value(serde_json::json!({
            "hostname": "poste-é",
            "generated_at": "2026-01-01T00:00:00Z",
            "gp_medic_version": env!("CARGO_PKG_VERSION"),
            "dns": {
                "queries": [{
                    "query_name": "portal.example.test",
                    "record_type": "A",
                    "resolver": "Windows default",
                    "resolver_label": "System DNS",
                    "answers": [],
                    "latency_ms": 2.5,
                    "status": "fail",
                    "error": "Résolution impossible".repeat(3),
                    "vpn_context": "unknown",
                    "timestamp": "2026-01-01T00:00:00Z"
                }],
                "dns_leak_detected": false, "nrpt_rules": [], "mismatches": []
            }
        }))
        .unwrap();
        let summary = build_summary_rows(&report);
        assert_eq!(summary[0].1, DiagnosticStatus::Fail);
        assert!(!summary[0].2.contains("Leak"));
        assert!(generate_pdf(&report).unwrap().starts_with(b"%PDF"));
        assert!(generate_xlsx(&report).unwrap().starts_with(b"PK"));
    }
}
