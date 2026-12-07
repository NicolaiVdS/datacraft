//! UI-owned print host (phase 150, step 150.6; ADR-11, item M178).
//!
//! The core renders the paginated page model to a temporary PDF and
//! reports it with [`PrintJob`]; this seam submits that file to the
//! platform spooler. It stays in the UI crate: the core is platform-pure
//! and headless compositions simply have no host (a precise refusal).

use datacraft_core::pdf::PrintJob;

/// Submits a rendered report to a printer.
pub trait PrintHost {
    /// Hands the temporary PDF to the platform spooler; the file is the
    /// host's to print and may be removed afterwards.
    fn submit(&self, job: &PrintJob) -> Result<(), String>;
}

/// The platform host: `Start-Process -Verb Print` on Windows, `lp` on
/// macOS and Linux. A missing command or a non-zero exit is a precise
/// failure, never a silent no-op.
pub struct PlatformPrintHost;

impl PrintHost for PlatformPrintHost {
    fn submit(&self, job: &PrintJob) -> Result<(), String> {
        #[cfg(target_os = "windows")]
        {
            let path = job.path.to_string_lossy().replace('\'', "''");
            let script = format!("Start-Process -FilePath '{path}' -Verb Print");
            let output = std::process::Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .output()
                .map_err(|error| format!("the print host could not run: {error}"))?;
            if output.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "the print host answered {}: {}",
                    output.status,
                    String::from_utf8_lossy(&output.stderr).trim()
                ))
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let output = std::process::Command::new("lp")
                .arg(&job.path)
                .output()
                .map_err(|error| format!("the print host could not run `lp`: {error}"))?;
            if output.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "`lp` answered {}: {}",
                    output.status,
                    String::from_utf8_lossy(&output.stderr).trim()
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A job pointing at a missing file still reaches the host; the
    /// platform command's own failure is the precise answer (no panic,
    /// no silent success).
    #[test]
    fn a_missing_spool_target_answers_an_error() {
        let job = PrintJob {
            report: "Weekly".into(),
            path: std::env::temp_dir().join("datacraft-no-such-print-job.pdf"),
            pages: 1,
        };
        let _ = std::fs::remove_file(&job.path);
        let result = PlatformPrintHost.submit(&job);
        assert!(result.is_err(), "a missing file must not report success");
    }
}
