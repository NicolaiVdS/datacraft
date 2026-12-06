//! Salvage flow state on the app shell (phase 112, step 112.3; roadmap §10).
//!
//! Split from `app.rs` for the file-size gate. The flow is path-based: the
//! Backstage picks the damaged file and the rescued copy, the bus carries
//! `SalvageDatabase`, and the window renders the returned report.

use datacraft_core::command::Command;
use datacraft_core::event::Event;

use crate::app::App;

impl App {
    /// Runs one salvage through the bus and opens the report window.
    pub fn run_salvage(&mut self, path: std::path::PathBuf, target: Option<std::path::PathBuf>) {
        self.tools.salvage_report = None;
        self.tools.salvage_error = None;
        self.tools.salvage_window_open = true;
        let events = self.dispatch(Command::SalvageDatabase(
            datacraft_core::command::SalvageRequest { path, target },
        ));
        for event in events {
            match event {
                Event::DatabaseSalvaged(report) => self.tools.salvage_report = Some(report),
                Event::Failed { code, reason } => {
                    self.tools.salvage_error =
                        Some(crate::failure_text::failure_text(code, &reason))
                }
                _ => {}
            }
        }
    }

    /// Cached salvage report (the window renders it).
    pub fn salvage_report(&self) -> Option<&datacraft_core::salvage::SalvageReport> {
        self.tools.salvage_report.as_ref()
    }

    /// Reason of the last failed salvage run.
    pub fn salvage_error(&self) -> Option<&str> {
        self.tools.salvage_error.as_deref()
    }

    /// Whether the salvage report window is open.
    pub fn salvage_window_open(&self) -> bool {
        self.tools.salvage_window_open
    }

    /// Closes the salvage report window.
    pub fn close_salvage_window(&mut self) {
        self.tools.salvage_window_open = false;
    }
}
