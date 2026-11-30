//! Salvage report window (phase 112, step 112.3; roadmap §10).
//!
//! A read-only tool window following the readiness pattern: the flow starts
//! in the Backstage, the bus carries `SalvageDatabase`, and this window
//! renders the report the driver returned — every damaged page with its
//! precise reason, every recovered table with its row count. Nothing is
//! classified or repaired here; the source is already untouched by design.

use eframe::egui;

use datacraft_core::salvage::{PageKind, SalvageReport};

use crate::app::App;
use crate::i18n::{t, tr};
use crate::theme::tokens;

/// Renders the floating salvage window (when open).
pub fn salvage_window(app: &mut App, ui: &mut egui::Ui) {
    if !app.salvage_window_open() {
        return;
    }
    let report = app.salvage_report().cloned();
    let error = app.salvage_error().map(str::to_owned);
    let mut close = false;
    egui::Window::new(t("Salvage database"))
        .id(egui::Id::unique("datacraft.salvage".to_owned()))
        .default_width(560.0)
        .default_pos(crate::tool_window::centered_pos(
            ui.ctx(),
            egui::vec2(560.0, 480.0),
        ))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(t("Close")).clicked() {
                        close = true;
                    }
                });
            });
            ui.separator();
            if let Some(reason) = &error {
                ui.colored_label(tokens(ui.visuals()).danger, reason);
                return;
            }
            let Some(report) = &report else {
                ui.weak(t("No salvage run yet"));
                return;
            };
            egui::ScrollArea::vertical().show(ui, |ui| report_body(ui, report));
        });
    if close {
        app.close_salvage_window();
    }
}

/// The report body: summary, damage list and recovered tables.
fn report_body(ui: &mut egui::Ui, report: &SalvageReport) {
    ui.label(tr(
        "{pages} pages scanned",
        &[("pages", &report.pages_scanned.to_string())],
    ));
    ui.label(tr(
        "{rows} rows recovered",
        &[("rows", &report.recovered_rows.to_string())],
    ));
    match &report.target {
        Some(target) => {
            ui.label(tr(
                "Rescued copy: {path}",
                &[("path", &target.display().to_string())],
            ));
        }
        None => {
            ui.weak(t("Report only — the source was not changed"));
        }
    }
    let findings = report.findings.len() + usize::from(report.findings_truncated);
    egui::CollapsingHeader::new(tr("Damaged pages ({n})", &[("n", &findings.to_string())]))
        .default_open(true)
        .show(ui, |ui| {
            if report.findings.is_empty() {
                ui.weak(t("no damage found"));
                return;
            }
            for finding in &report.findings {
                ui.label(tr(
                    "page {page} ({kind}): {reason}",
                    &[
                        ("page", &finding.page.to_string()),
                        ("kind", kind_label(finding.kind)),
                        ("reason", &finding.reason),
                    ],
                ));
            }
            if report.findings_truncated {
                ui.weak(t("the list is truncated — more damaged pages exist"));
            }
        });
    let tables = report.tables.len();
    egui::CollapsingHeader::new(tr("Recovered tables ({n})", &[("n", &tables.to_string())]))
        .default_open(true)
        .show(ui, |ui| {
            if report.tables.is_empty() {
                ui.weak(t("no table definition could be read"));
                return;
            }
            for table in &report.tables {
                let damaged = if table.damaged_pages.is_empty() {
                    "—".to_owned()
                } else {
                    table
                        .damaged_pages
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                ui.label(tr(
                    "{name}: {rows} rows, damaged pages {pages}",
                    &[
                        ("name", &table.name),
                        ("rows", &table.recovered_rows.to_string()),
                        ("pages", &damaged),
                    ],
                ));
                if table.row_findings_truncated {
                    ui.weak(t("row errors are truncated"));
                }
            }
        });
}

/// Localized page-kind label (the report's own vocabulary, ADR-4).
fn kind_label(kind: PageKind) -> &'static str {
    match kind {
        PageKind::Data => t("data page"),
        PageKind::TableDefinition => t("table definition"),
        PageKind::IndexInterior => t("index interior"),
        PageKind::IndexLeaf => t("index leaf"),
        PageKind::UsageMap => t("usage map"),
        PageKind::AccessStorage => t("access storage"),
        PageKind::Unused => t("unused page"),
        PageKind::Unknown => t("unknown page"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every report kind maps to a non-empty localized label.
    #[test]
    fn every_page_kind_has_a_label() {
        for kind in [
            PageKind::Data,
            PageKind::TableDefinition,
            PageKind::IndexInterior,
            PageKind::IndexLeaf,
            PageKind::UsageMap,
            PageKind::AccessStorage,
            PageKind::Unused,
            PageKind::Unknown,
        ] {
            assert!(!kind_label(kind).is_empty(), "{kind:?} has no label");
        }
    }
}
