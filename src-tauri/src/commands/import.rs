//! Statement import and transaction export commands (Phase 5).
//!
//! Files arrive as the location a system dialog returned (a `content://` URI on Android) and
//! are opened in Rust through the fs plugin, like backups: file contents never cross the IPC
//! bridge, and only locations from a picker are accepted (`backup::check_location`).

use std::io::{Read, Write};

use tauri::{AppHandle, State};

use super::backup::open_location;
use crate::access::Vault;
use crate::error::{AppError, AppResult};
use crate::export::{self, ExportFormat};
use crate::import::ledger::{self, ImportBatch, ImportPreview, ImportResult, UndoResult};
use crate::import::rates::{self, RateImportOptions, RateImportPreview, RateImportResult};
use crate::import::{ImportOptions, MAX_FILE_BYTES};
use crate::models::TransactionFilter;

type V<'a> = State<'a, Vault>;

fn read_file(app: &AppHandle, location: &str) -> AppResult<Vec<u8>> {
    let file = open_location(app, location, false)?;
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
    let mut out = open_location(&app, &target, true)?;
    out.write_all(&bytes)?;
    out.flush()?;
    // Some document providers hand out descriptors that cannot be synced; the data is written.
    if let Err(e) = out.sync_all() {
        log::debug!("sync after export: {e}");
    }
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
    let mut out = open_location(&app, &target, true)?;
    out.write_all(&crate::import::csv::template())?;
    out.flush()?;
    if let Err(e) = out.sync_all() {
        log::debug!("sync after template: {e}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
