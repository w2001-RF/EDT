//! "Importer Excel": the workbook is read and cleaned by the same code as
//! the command line (`edt-data check FILE --json OUT`, python/data-pipelines),
//! then sent to the active service like any other import.

use edt_domain::SchoolData;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Reads `workbook` with `command` (e.g. `uv run --project … edt-data`).
/// The error is the cleaning report, shown as is.
pub async fn read_workbook(command: &[String], workbook: &Path) -> Result<SchoolData, String> {
    let (program, args) = command
        .split_first()
        .ok_or("import_command est vide dans la configuration")?;
    let out = temp_json();
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args)
        .arg("check")
        .arg(workbook)
        .arg("--json")
        .arg(&out)
        .env("PYTHONIOENCODING", "utf-8")
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashing up
    let result = cmd.output().await.map_err(|e| {
        format!(
            "impossible de lancer « {program} » ({e}). L'import Excel utilise \
             python/data-pipelines : installez uv, ou réglez import_command."
        )
    })?;
    let report = String::from_utf8_lossy(&result.stdout).trim().to_owned();
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr).trim().to_owned();
        let _ = tokio::fs::remove_file(&out).await;
        return Err(if report.is_empty() { stderr } else { report });
    }
    let json = tokio::fs::read(&out)
        .await
        .map_err(|e| format!("{}: {e}", out.display()))?;
    let _ = tokio::fs::remove_file(&out).await;
    serde_json::from_slice(&json).map_err(|e| format!("classeur nettoyé illisible : {e}"))
}

fn temp_json() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    std::env::temp_dir().join(format!("edt-import-{}-{nanos}.json", std::process::id()))
}
