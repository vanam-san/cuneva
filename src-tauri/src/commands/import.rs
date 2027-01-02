//! Statement import and transaction export commands (Phase 5).
//!
//! Files arrive as the location a system dialog returned (a `content://` URI on Android) and
//! are opened in Rust through the fs plugin, like backups: statements and exported transactions
//! never cross the IPC bridge, and only locations from a picker are accepted
//! (`backup::check_location`). Charts are drawn by the interface, which hands over the finished
//! file ([`file_save`]).

use std::borrow::Cow;
use std::io::{Read, Write};
use std::path::Path;

use serde::Deserialize;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, State, Url};
use tauri_plugin_fs::FsExt;

use super::backup::{is_document, open_location, write_out};
use crate::access::Vault;
use crate::error::{AppError, AppResult};
use crate::export::{self, ExportFormat};
use crate::import::ledger::{self, ImportBatch, ImportPreview, ImportResult, UndoResult};
use crate::import::rates::{self, RateImportOptions, RateImportPreview, RateImportResult};
use crate::import::{ImportOptions, MAX_FILE_BYTES};
use crate::models::TransactionFilter;

type V<'a> = State<'a, Vault>;

fn read_file(app: &AppHandle, location: &str) -> AppResult<Vec<u8>> {
    let file = open_location(app, location)?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(AppError::Invalid(
            "the file is larger than 20 MB; split it into smaller statements".into(),
        ));
    }
    Ok(bytes)
}

/// The name to show for a file: the one the UI knows, or the last part of the location.
fn display_name(location: &str, file_name: Option<String>) -> String {
    file_name
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| {
            // A document id such as `raw:/storage/…/April.csv` or `primary:Download/April.csv`
            // keeps its folders once decoded: show only the last part.
            let last = location.rsplit(['/', '\\']).next().unwrap_or("");
            let decoded = last
                .replace("%3A", ":")
                .replace("%2F", "/")
                .replace("%20", " ");
            decoded.rsplit('/').next().unwrap_or("").to_string()
        })
        .chars()
        .take(260)
        .collect()
}

/// Read a statement and show what importing it would do. Nothing is saved.
#[tauri::command(async)]
pub fn import_preview(
    app: AppHandle,
    vault: V<'_>,
    location: String,
    account_id: String,
    options: ImportOptions,
    file_name: Option<String>,
) -> AppResult<ImportPreview> {
    vault.access().require_unlocked()?;
    let bytes = read_file(&app, &location)?;
    let name = display_name(&location, file_name);
    ledger::preview(&*vault.conn()?, &account_id, &name, &bytes, &options)
}

/// Import the chosen lines (indexes from the preview) as one batch that can be undone.
#[tauri::command(async)]
pub fn import_commit(
    app: AppHandle,
    vault: V<'_>,
    location: String,
    account_id: String,
    options: ImportOptions,
    include: Vec<usize>,
    file_name: Option<String>,
) -> AppResult<ImportResult> {
    vault.access().require_unlocked()?;
    let bytes = read_file(&app, &location)?;
    let name = display_name(&location, file_name);
    ledger::commit(
        &mut *vault.conn()?,
        &account_id,
        &name,
        &bytes,
        &options,
        &include,
    )
}

/// Read an exchange-rate file (picked by hand) and show what importing it would do.
#[tauri::command(async)]
pub fn rate_import_preview(
    app: AppHandle,
    vault: V<'_>,
    location: String,
    options: RateImportOptions,
) -> AppResult<RateImportPreview> {
    vault.access().require_unlocked()?;
    let bytes = read_file(&app, &location)?;
    rates::preview(&*vault.conn()?, &bytes, &options)
}

/// Save the new and changed rates from the file in one transaction.
#[tauri::command(async)]
pub fn rate_import_commit(
    app: AppHandle,
    vault: V<'_>,
    location: String,
    options: RateImportOptions,
    file_name: Option<String>,
) -> AppResult<RateImportResult> {
    vault.access().require_unlocked()?;
    let bytes = read_file(&app, &location)?;
    let name = display_name(&location, file_name);
    rates::commit(&mut *vault.conn()?, &bytes, &options, &name)
}

#[tauri::command(async)]
pub fn import_undo(
    vault: V<'_>,
    batch_id: String,
    confirm_reconciled: bool,
) -> AppResult<UndoResult> {
    ledger::undo(&mut *vault.conn()?, &batch_id, confirm_reconciled)
}

#[tauri::command(async)]
pub fn import_batch_list(vault: V<'_>, account_id: Option<String>) -> AppResult<Vec<ImportBatch>> {
    ledger::batches(&*vault.conn()?, account_id.as_deref())
}

/// Write the transactions matching `filter` to `target` (a location from the save dialog).
/// Returns how many transactions were written.
#[tauri::command(async)]
pub fn transaction_export(
    app: AppHandle,
    vault: V<'_>,
    target: String,
    format: ExportFormat,
    filter: TransactionFilter,
) -> AppResult<usize> {
    let (bytes, count) = export::export(&*vault.conn()?, format, &filter)?;
    write_out(&app, &target, |out| out.write_all(&bytes))?;
    if let Err(e) = vault.conn().and_then(|c| {
        crate::database::repo::meta::audit(
            &c,
            "export",
            &format!("{count} transaction(s) as {format:?}"),
        )
    }) {
        log::warn!("audit log: {e}");
    }
    Ok(count)
}

/// Write the CSV import template to `target` (a location from the save dialog). It holds
/// only column names and two example rows, never ledger data.
#[tauri::command(async)]
pub fn import_csv_template(app: AppHandle, target: String) -> AppResult<()> {
    write_out(&app, &target, |out| {
        out.write_all(&crate::import::csv::template())
    })
}

/// Save a file that the interface made: a chart, or the figures behind it. The body is the
/// content. The `target` header is the location from the save dialog, percent-encoded because a
/// header is plain ASCII.
#[tauri::command(async)]
pub fn file_save(app: AppHandle, vault: V<'_>, request: Request<'_>) -> AppResult<()> {
    vault.access().require_unlocked()?;
    let header = request
        .headers()
        .get("target")
        .and_then(|v| v.to_str().ok());
    let target = decode_target(header.unwrap_or_default())?;
    let target = picked(target, cfg!(target_os = "android"), |path| {
        app.fs_scope().is_allowed(path)
    })?;
    let bytes = body_bytes(request.body())?;
    write_out(&app, &target, |out| out.write_all(&bytes))
}

fn decode_target(header: &str) -> AppResult<String> {
    Url::parse(&format!("save:?target={header}"))
        .ok()
        .and_then(|url| {
            url.query_pairs()
                .next()
                .map(|(_, value)| value.into_owned())
        })
        .filter(|target| !target.is_empty())
        .ok_or_else(|| AppError::Invalid("no place to save the file was given".into()))
}

/// The other exports write what Rust made. Here the interface decides the content too, so on a
/// computer the user must have picked the location. Android enforces this itself. Returns where to
/// write: links are followed first, so that the file that was checked is the one that is written.
fn picked(target: String, android: bool, allowed: impl Fn(&Path) -> bool) -> AppResult<String> {
    if is_document(&target, android) {
        return Ok(target);
    }
    let path = Path::new(&target);
    let real = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    real.to_str()
        .filter(|_| allowed(&real))
        .map(str::to_owned)
        .ok_or_else(|| AppError::Invalid("choose the file with the system file picker".into()))
}

/// The bytes of a raw request. Where the web view cannot send those, Tauri sends a JSON list.
fn body_bytes(body: &InvokeBody) -> AppResult<Cow<'_, [u8]>> {
    match body {
        InvokeBody::Raw(bytes) => Ok(Cow::Borrowed(bytes)),
        InvokeBody::Json(json) => Vec::deserialize(json)
            .map(Cow::Owned)
            .map_err(|e| AppError::Invalid(format!("file content: {e}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_file_goes_where_the_dialog_said() {
        // What encodeURIComponent gives for each.
        for (header, target) in [
            (
                "%2Fhome%2Fme%2FMy%20charts%2F%E2%82%B9%20100%25%20%2B%20%231%3F%20%26%20'a'.png",
                "/home/me/My charts/₹ 100% + #1? & 'a'.png",
            ),
            (
                "C%3A%5CUsers%5Cme%5Creport.csv",
                "C:\\Users\\me\\report.csv",
            ),
            (
                "content%3A%2F%2Fx%2Fdocument%2Fmsf%253A21",
                "content://x/document/msf%3A21",
            ),
        ] {
            assert_eq!(decode_target(header).unwrap(), target);
        }
        assert!(decode_target("").is_err());
    }

    #[test]
    fn a_saved_file_needs_a_location_from_the_dialog() {
        let allowed = |path: &Path| path == Path::new("/no/such/folder/chart.png");
        let save = |target: &str, android| picked(target.into(), android, allowed);
        assert!(save("/no/such/folder/chart.png", false).is_ok());
        assert!(save("/no/such/folder/.bashrc", false).is_err());
        assert!(save("content://x/document/1", true).is_ok());
        for path in ["content://x/document/1", "content://[/../../x"] {
            assert!(save(path, false).is_err(), "{path}");
        }
        assert!(save("content://[/../../x", true).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_saved_file_is_checked_where_a_link_leads() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (real, link) = (root.join("real.png"), root.join("link.png"));
        std::fs::write(&real, b"old").unwrap();
        std::os::unix::fs::symlink("real.png", &link).unwrap();
        let target = link.to_str().unwrap();
        let to = picked(target.into(), false, |path| path == real).unwrap();
        assert_eq!(Path::new(&to), real);
        assert!(picked(target.into(), false, |path| path == link).is_err());
    }

    #[test]
    fn a_saved_file_arrives_unchanged() {
        let png = vec![0x89, b'P', b'N', b'G', 0, 255];
        let json = InvokeBody::Json(serde_json::json!(png));
        assert_eq!(*body_bytes(&json).unwrap(), png);
        assert_eq!(*body_bytes(&InvokeBody::Raw(png.clone())).unwrap(), png);
        for bad in [serde_json::json!([256]), serde_json::json!({"a": 1})] {
            assert!(body_bytes(&InvokeBody::Json(bad)).is_err());
        }
    }

    #[test]
    fn display_names() {
        assert_eq!(display_name("/home/me/stmt.csv", None), "stmt.csv");
        assert_eq!(
            display_name(
                "content://com.android.providers.downloads.documents/document/msf%3A21",
                None
            ),
            "msf:21"
        );
        assert_eq!(
            display_name(
                "content://com.android.providers.downloads.documents/document/raw%3A%2Fstorage%2Femulated%2F0%2FDownload%2Fin-bank.csv",
                None
            ),
            "in-bank.csv"
        );
        assert_eq!(
            display_name("content://x/y", Some(" Jan.ofx ".into())),
            "Jan.ofx"
        );
    }
}
