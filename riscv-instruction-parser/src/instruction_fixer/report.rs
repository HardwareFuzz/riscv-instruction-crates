//! Machine-readable fixer audit writer.
//!
//! API documentation lives in rustdoc. Parser runs therefore persist only the
//! structured JSON audit needed for reproducibility and downstream analysis;
//! they do not generate a parallel Markdown documentation tree.

use super::audit::FixerAuditReport;
use chrono::Local;
use std::{
    fs,
    path::{Path, PathBuf},
};

const FIXER_REPORT_DIR_NAME: &str = "fixer_audit";

/// Paths of the timestamped fixer audit artifacts generated for one parse run.
#[derive(Debug, Clone)]
pub struct GeneratedFixerReportPaths {
    /// Stable audit directory under the parser output root.
    pub output_dir: PathBuf,
    /// Structured JSON containing every fixer step and before/after record.
    pub json_path: PathBuf,
}

/// Write one timestamped JSON fixer audit under `<output_root>/fixer_audit/`.
///
/// The directory name stays stable while the file name carries a timestamp, so
/// repeated runs preserve their independent audit trails.
pub fn write_timestamped_audit_reports(
    report: &FixerAuditReport,
    _input_path: &Path,
    output_root: &Path,
) -> Result<GeneratedFixerReportPaths, Box<dyn std::error::Error>> {
    let timestamp_suffix = Local::now().format("%Y%m%d_%H%M%S_%3f").to_string();
    let output_dir = output_root.join(FIXER_REPORT_DIR_NAME);
    let json_path = output_dir.join(format!("fixer_audit_report_{timestamp_suffix}.json"));

    fs::create_dir_all(&output_dir)?;
    fs::write(&json_path, serde_json::to_string_pretty(report)?)?;

    Ok(GeneratedFixerReportPaths {
        output_dir,
        json_path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn write_timestamped_audit_reports_creates_json_only() -> Result<(), Box<dyn std::error::Error>>
    {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let root = std::env::temp_dir().join(format!(
            "riscv-fixer-report-{}-{}",
            std::process::id(),
            unique_suffix
        ));
        let report = FixerAuditReport {
            total_instructions: 0,
            changed_instructions: 0,
            unchanged_instructions: 0,
            rule_stats: Vec::new(),
            instruction_audits: Vec::new(),
        };

        let paths =
            write_timestamped_audit_reports(&report, Path::new("assets/riscv-unified-db"), &root)?;

        assert_eq!(paths.output_dir, root.join(FIXER_REPORT_DIR_NAME));
        assert!(paths.json_path.exists());
        assert_eq!(fs::read_dir(&paths.output_dir)?.count(), 1);
        assert!(matches!(
            paths.json_path.file_name().and_then(|name| name.to_str()),
            Some(name) if name.starts_with("fixer_audit_report_") && name.ends_with(".json")
        ));

        fs::remove_dir_all(&root)?;
        Ok(())
    }
}
