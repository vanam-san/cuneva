//! Portable backups: the `.cunevabak` file (PROJECT_SHEET §5, Phase 4).
//!
//! A backup is a ZIP with exactly two entries: `manifest.json` and `data.sqlite`, a consistent
//! snapshot made with `VACUUM INTO`. The admin password is never in it: it lives in
//! `access.json`, outside the data file.
//!
//! - [`write_backup`] makes a backup file from the live connection.
//! - [`stage`] copies a backup into a private work folder and validates every part of it.
//! - [`restore`] makes a safety backup and swaps the staged data in, rolling back on failure.
//!
//! Nothing here touches the platform: the commands open the user's file (a `content://` URI on
//! Android) and hand these functions an ordinary reader or path.

pub mod crypt;
pub mod store;

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::access::{AccessStatus, Vault, verifier};
use crate::database::repo::meta;
use crate::database::{Database, migrations};
use crate::error::{AppError, AppResult};
use crate::ids::new_id;
use store::{BackupStore, Kind, LocalBackup};

pub const FORMAT: &str = "cuneva-backup";
pub const FORMAT_VERSION: u32 = 1;
pub const EXTENSION: &str = "cunevabak";
pub const MANIFEST_ENTRY: &str = "manifest.json";
pub const DATA_ENTRY: &str = "data.sqlite";

/// Largest backup file that is read (1 GiB).
pub const MAX_BACKUP_BYTES: u64 = 1 << 30;
/// Largest data file a backup may unpack to (2 GiB), so a small crafted ZIP cannot fill the
/// device.
pub const MAX_DATA_BYTES: u64 = 2 << 30;
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;

/// Tables every data file of schema version 1 has. A SQLite file without them is not a
/// Cuneva backup.
pub const REQUIRED_TABLES: &[&str] = &[
    "meta",
    "settings",
    "currencies",
    "exchange_rates",
    "accounts",
    "category_groups",
    "categories",
    "payees",
    "tags",
    "transaction_tags",
    "transactions",
    "budget_months",
    "rules",
    "schedules",
    "import_batches",
    "audit_log",
    "ledger_edits",
];

/// `manifest.json`, exactly as PROJECT_SHEET §5 describes it (snake_case keys).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub format_version: u32,
    pub app_version: String,
    pub schema_version: i64,
    pub db_id: String,
    pub created_at: String,
    pub platform: String,
    /// Lowercase hex SHA-256 of `data.sqlite`.
    pub sha256: String,
}

/// What the UI shows about a backup before it is restored, or after it was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSummary {
    pub app_version: String,
    pub schema_version: i64,
    pub db_id: String,
    pub created_at: String,
    pub platform: String,
    pub accounts: i64,
    pub transactions: i64,
    /// Size of the backup file.
    pub size_bytes: u64,
    /// The file is encrypted with a backup password.
    pub encrypted: bool,
}

fn not_a_backup(why: &str) -> AppError {
    log::warn!("not a usable backup: {why}");
    AppError::NotABackup(why.into())
}

fn newer_backup() -> AppError {
    AppError::Invalid(
        "this backup was made by a newer version of Cuneva; update the app first".into(),
    )
}

/// A private folder for one export or restore, removed when dropped.
pub struct WorkDir(PathBuf);

impl WorkDir {
    pub const PREFIX: &'static str = "work-";

    pub fn new(parent: &Path) -> AppResult<Self> {
        let path = parent.join(format!("{}{}", Self::PREFIX, new_id()));
        fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0)
            && e.kind() != io::ErrorKind::NotFound
        {
            log::warn!("could not remove {}: {e}", self.0.display());
        }
    }
}

fn check_integrity(conn: &Connection) -> AppResult<()> {
    let result: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if result != "ok" {
        return Err(not_a_backup(&format!("integrity check: {result}")));
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(64), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// Copy `input` to `out`, at most `limit` bytes, returning the SHA-256 and the length.
/// More than `limit` bytes is an error.
fn copy_hashed(
    input: &mut impl Read,
    out: &mut impl Write,
    limit: u64,
) -> AppResult<(String, u64)> {
    let mut hasher = Sha256::new();
    let mut limited = input.take(limit + 1);
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = limited.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > limit {
            return Err(AppError::Invalid(format!(
                "the file is larger than {} MiB",
                limit >> 20
            )));
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n])?;
    }
    Ok((hex(&hasher.finalize()), total))
}

pub(crate) fn counts(conn: &Connection) -> AppResult<(i64, i64)> {
    Ok(conn.query_row(
        "SELECT (SELECT count(*) FROM accounts), (SELECT count(*) FROM transactions WHERE parent_id IS NULL)",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

fn summary_of(
    manifest: &Manifest,
    conn: &Connection,
    size_bytes: u64,
    encrypted: bool,
) -> AppResult<BackupSummary> {
    let (accounts, transactions) = counts(conn)?;
    Ok(BackupSummary {
        app_version: manifest.app_version.clone(),
        schema_version: manifest.schema_version,
        db_id: manifest.db_id.clone(),
        created_at: manifest.created_at.clone(),
        platform: manifest.platform.clone(),
        accounts,
        transactions,
        size_bytes,
        encrypted,
    })
}

/// Make a backup of `conn` at `out` (a local path), using `work` for the snapshot.
/// The file appears at `out` only once it is complete.
pub fn write_backup(
    conn: &Connection,
    work: &Path,
    out: &Path,
    app_version: &str,
    platform: &str,
) -> AppResult<(Manifest, BackupSummary)> {
    let snapshot = work.join(format!("snapshot-{}.sqlite", new_id()));
    let target = snapshot
        .to_str()
        .ok_or_else(|| AppError::Invalid("the backup folder path is not valid text".into()))?;
    conn.execute("VACUUM INTO ?1", [target])?;

    let result = (|| {
        let (manifest, copy) = {
            let copy = Connection::open(&snapshot)?;
            check_integrity(&copy)?;
            let info = meta::info(&copy)?;
            let created_at: String =
                copy.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |r| {
                    r.get(0)
                })?;
            let (sha256, _) =
                copy_hashed(&mut File::open(&snapshot)?, &mut io::sink(), MAX_DATA_BYTES)?;
            let manifest = Manifest {
                format: FORMAT.into(),
                format_version: FORMAT_VERSION,
                app_version: app_version.into(),
                schema_version: info.schema_version,
                db_id: info.db_id,
                created_at,
                platform: platform.into(),
                sha256,
            };
            (manifest, copy)
        };

        let partial = out.with_extension(format!("{EXTENSION}.partial"));
        {
            let file = File::create(&partial)?;
            let mut zip = ZipWriter::new(file);
            let options =
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            let json = serde_json::to_vec_pretty(&manifest)
                .map_err(|e| AppError::Invalid(format!("manifest encoding: {e}")))?;
            zip.start_file(MANIFEST_ENTRY, options).map_err(zip_error)?;
            zip.write_all(&json)?;
            zip.start_file(DATA_ENTRY, options).map_err(zip_error)?;
            io::copy(&mut File::open(&snapshot)?, &mut zip)?;
            let file = zip.finish().map_err(zip_error)?;
            file.sync_all()?;
        }
        fs::rename(&partial, out)?;
        let size = fs::metadata(out)?.len();
        let summary = summary_of(&manifest, &copy, size, false)?;
        Ok((manifest, summary))
    })();
    if let Err(e) = fs::remove_file(&snapshot) {
        log::warn!("could not remove the backup snapshot: {e}");
    }
    result
}

fn zip_error(e: zip::result::ZipError) -> AppError {
    match e {
        zip::result::ZipError::Io(e) => AppError::Io(e),
        other => AppError::Invalid(format!("backup file: {other}")),
    }
}

/// A backup copied into a work folder and fully validated, ready to restore.
pub struct Staged {
    pub manifest: Manifest,
    pub summary: BackupSummary,
    data_path: PathBuf,
    _work: WorkDir,
}

impl Staged {
    pub fn data_path(&self) -> &Path {
        &self.data_path
    }
}

/// Copy a backup from `input` into a new work folder under `parent` and validate it: the
/// encryption (with `backup_password`, when the file is encrypted), the format, the entries,
/// the checksum, the SQLite integrity check, the required tables, the schema version and the
/// data file's identity.
pub fn stage(
    input: &mut impl Read,
    parent: &Path,
    backup_password: Option<&str>,
) -> AppResult<Staged> {
    let work = WorkDir::new(parent)?;
    let raw_path = work.path().join("backup.in");
    let zip_path = work.path().join("backup.zip");
    let (_, size_bytes) = {
        let mut out = File::create(&raw_path)?;
        let copied = copy_hashed(input, &mut out, MAX_BACKUP_BYTES)?;
        out.sync_all()?;
        copied
    };
    let encrypted = crypt::file_is_encrypted(&raw_path)?;
    if encrypted {
        let password = backup_password.ok_or(AppError::BackupPasswordNeeded)?;
        let mut out = File::create(&zip_path)?;
        crypt::decrypt(
            &mut io::BufReader::new(File::open(&raw_path)?),
            &mut out,
            password,
            MAX_BACKUP_BYTES,
        )?;
        out.sync_all()?;
        fs::remove_file(&raw_path)?;
    } else {
        fs::rename(&raw_path, &zip_path)?;
    }

    let mut archive = ZipArchive::new(File::open(&zip_path)?)
        .map_err(|e| not_a_backup(&format!("not a readable ZIP file: {e}")))?;
    let mut names: Vec<String> = archive
        .file_names()
        .map(|n| n.map(|n| n.into_owned()))
        .collect::<Result<_, _>>()
        .map_err(|e| not_a_backup(&format!("entry names: {e}")))?;
    names.sort_unstable();
    if names != [DATA_ENTRY, MANIFEST_ENTRY] {
        return Err(not_a_backup("unexpected contents"));
    }

    let manifest: Manifest = {
        let entry = archive
            .by_name(MANIFEST_ENTRY)
            .map_err(|e| not_a_backup(&format!("manifest: {e}")))?;
        let mut bytes = Vec::new();
        entry
            .take(MAX_MANIFEST_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| not_a_backup(&format!("manifest: {e}")))?;
        if bytes.len() as u64 > MAX_MANIFEST_BYTES {
            return Err(not_a_backup("manifest too large"));
        }
        serde_json::from_slice(&bytes).map_err(|_| not_a_backup("unreadable manifest"))?
    };
    if manifest.format != FORMAT {
        return Err(not_a_backup("unknown format"));
    }
    if manifest.format_version > FORMAT_VERSION
        || manifest.schema_version > migrations::latest_version()
    {
        return Err(newer_backup());
    }
    if manifest.format_version != FORMAT_VERSION || manifest.schema_version < 1 {
        return Err(not_a_backup("unknown format version"));
    }

    let data_path = work.path().join(DATA_ENTRY);
    let sha256 = {
        let mut entry = archive
            .by_name(DATA_ENTRY)
            .map_err(|e| not_a_backup(&format!("data: {e}")))?;
        let mut out = File::create(&data_path)?;
        let (sha256, _) =
            copy_hashed(&mut entry, &mut out, MAX_DATA_BYTES).map_err(|e| match e {
                AppError::Io(e) => not_a_backup(&format!("data: {e}")),
                other => other,
            })?;
        out.sync_all()?;
        sha256
    };
    drop(archive);
    fs::remove_file(&zip_path)?;
    if !sha256.eq_ignore_ascii_case(&manifest.sha256) {
        return Err(not_a_backup("the checksum does not match"));
    }

    let summary = {
        let conn = Connection::open(&data_path).map_err(|_| not_a_backup("not a SQLite file"))?;
        check_data(&conn, &manifest).map_err(|e| match e {
            AppError::Database(e) => not_a_backup(&e.to_string()),
            other => other,
        })?;
        summary_of(&manifest, &conn, size_bytes, encrypted)?
    };
    Ok(Staged {
        manifest,
        summary,
        data_path,
        _work: work,
    })
}

fn check_data(conn: &Connection, manifest: &Manifest) -> AppResult<()> {
    check_integrity(conn)?;
    for table in REQUIRED_TABLES {
        let found: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [table],
            |r| r.get(0),
        )?;
        if found != 1 {
            return Err(not_a_backup("the data file is not a Cuneva ledger"));
        }
    }
    let version = migrations::current_version(conn)?;
    if version > migrations::latest_version() {
        return Err(newer_backup());
    }
    if version != manifest.schema_version {
        return Err(not_a_backup(
            "the schema version does not match the manifest",
        ));
    }
    let info = meta::info(conn).map_err(|_| not_a_backup("the data file has no description"))?;
    if info.db_id != manifest.db_id {
        return Err(not_a_backup("the data file does not match the manifest"));
    }
    let fk_problems: i64 =
        conn.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })?;
    if fk_problems > 0 {
        return Err(not_a_backup("broken references in the data"));
    }
    Ok(())
}

/// Replace the live data with a staged backup: a safety backup of the current data first
/// (when it holds any accounts or transactions), then an atomic swap that rolls back on
/// failure. The caller has already checked the admin password or the setup state.
///
/// Returns the safety backup, if one was made.
pub fn restore(
    db: &Database,
    store: &BackupStore,
    staged: &Staged,
    now_ms: u64,
) -> AppResult<Option<LocalBackup>> {
    restore_with(db, store, staged, now_ms, |_| Ok(()))
}

/// [`restore`] with a check on the reopened data before it is accepted (tests inject failures).
pub fn restore_with(
    db: &Database,
    store: &BackupStore,
    staged: &Staged,
    now_ms: u64,
    check: impl FnOnce(&Connection) -> AppResult<()>,
) -> AppResult<Option<LocalBackup>> {
    let safety = {
        let conn = db.conn()?;
        if meta::has_user_data(&conn)? {
            Some(store.create(&conn, Kind::Safety, now_ms)?)
        } else {
            None
        }
    };
    db.replace_with(staged.data_path(), check)?;
    let detail = format!(
        "backup of {} made {} by app {}{}",
        staged.manifest.db_id,
        staged.manifest.created_at,
        staged.manifest.app_version,
        safety
            .as_ref()
            .map(|s| format!("; safety backup {}", s.id))
            .unwrap_or_default()
    );
    if let Err(e) = db
        .conn()
        .and_then(|c| meta::audit(&c, "backup_restored", &detail))
    {
        log::warn!("audit log: {e}");
    }
    log::info!("restored {detail}");
    Ok(safety)
}

/// Restore on an existing install (PROJECT_SHEET §5): the current admin password is asked
/// again and stays unchanged. An encrypted backup also needs its backup password.
pub fn restore_existing(
    vault: &Vault,
    store: &BackupStore,
    input: &mut impl Read,
    password: &str,
    backup_password: Option<&str>,
    now_ms: u64,
) -> AppResult<BackupSummary> {
    vault.access().confirm_password(password)?;
    let staged = stage(input, store.root(), backup_password)?;
    restore(vault.database(), store, &staged, now_ms)?;
    Ok(staged.summary.clone())
}

/// Restore on a fresh install (no admin password yet): the backup holds no password, so a new
/// one is set before the restored data opens. This is how a forgotten password is reset. With no
/// new password (`None`) the restored data opens without one (D26).
pub fn restore_fresh(
    vault: &Vault,
    store: &BackupStore,
    input: &mut impl Read,
    new_password: Option<&str>,
    backup_password: Option<&str>,
    now_ms: u64,
) -> AppResult<AccessStatus> {
    vault.require_setup()?;
    // Check the password first, so a refused one changes nothing.
    if let Some(new_password) = new_password {
        verifier::check_new_password(new_password)?;
    }
    let staged = stage(input, store.root(), backup_password)?;
    restore(vault.database(), store, &staged, now_ms)?;
    let (status, event) = match new_password {
        Some(p) => (vault.access().setup(p)?, "admin_password_created"),
        None => (
            vault.access().setup_without_password()?,
            "admin_password_skipped",
        ),
    };
    if let Err(e) = vault
        .conn()
        .and_then(|c| meta::audit(&c, event, "after a restore"))
    {
        log::warn!("audit log: {e}");
    }
    Ok(status)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::database::repo::transactions::tests::{account, category, m, plain, transfer};
    use crate::database::repo::{balances, budget, currencies, transactions};
    use crate::database::{DB_FILE_NAME, test_conn};
    use crate::models::{BudgetEntry, ExchangeRateInput, SplitInput};
    use crate::money::Rate;
    use std::io::Cursor;

    /// A small ledger with every kind of row a backup must carry: accounts in two
    /// currencies, a plain transaction, a split, a transfer, a budget entry and a rate.
    pub(crate) fn fill(conn: &mut Connection) {
        let cash = account(conn, "Cash", "INR", true);
        let bank = account(conn, "Bank", "INR", true);
        let usd = account(conn, "Dollars", "USD", false);
        let food = category(conn, 0);
        let rent = category(conn, 1);
        let mut lunch = plain(&cash, "2026-03-02", -45_050);
        lunch.category_id = Some(food.clone());
        lunch.notes = "Lunch ₹ é 漢".into();
        transactions::create(conn, &lunch).unwrap();
        let mut split = plain(&bank, "2026-03-03", -100_000);
        split.splits = vec![
            SplitInput {
                amount: m(-60_000),
                category_id: Some(food.clone()),
                payee_id: None,
                notes: String::new(),
            },
            SplitInput {
                amount: m(-40_000),
                category_id: Some(rent.clone()),
                payee_id: None,
                notes: String::new(),
            },
        ];
        transactions::create(conn, &split).unwrap();
        transactions::create(conn, &plain(&bank, "2026-03-01", 5_000_000)).unwrap();
        transactions::create_transfer(conn, &transfer(&bank, &cash, 200_000)).unwrap();
        transactions::create(conn, &plain(&usd, "2026-03-04", 12_345)).unwrap();
        budget::set(
            conn,
            &BudgetEntry {
                month: "2026-03".into(),
                category_id: food,
                assigned: m(800_000),
                rollover: true,
            },
        )
        .unwrap();
        currencies::set_rate(
            conn,
            &ExchangeRateInput {
                from_currency: "USD".into(),
                to_currency: None,
                date: "2026-03-01".into(),
                rate: Rate::parse("83.20").unwrap(),
            },
        )
        .unwrap();
    }

    /// Everything a restore must keep, in a comparable form.
    pub(crate) fn fingerprint(conn: &Connection) -> String {
        let mut out = String::new();
        for table in REQUIRED_TABLES {
            let n: i64 = conn
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            out.push_str(&format!("{table}={n};"));
        }
        out.push_str(&format!("{:?}", balances::accounts(conn, None).unwrap()));
        out.push_str(&format!("{:?}", balances::totals(conn, None).unwrap()));
        out.push_str(&format!("{:?}", budget::month(conn, "2026-03").unwrap()));
        let notes: String = conn
            .query_row(
                "SELECT coalesce(group_concat(notes, '|'), '') FROM (SELECT notes FROM transactions ORDER BY id)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        out.push_str(&notes);
        out.push_str(&meta::info(conn).unwrap().db_id);
        out
    }

    fn backup_bytes(conn: &Connection) -> Vec<u8> {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("b.cunevabak");
        write_backup(conn, dir.path(), &out, "0.1.0", "test").unwrap();
        fs::read(out).unwrap()
    }

    fn stage_bytes(bytes: &[u8]) -> AppResult<Staged> {
        let dir = tempfile::tempdir().unwrap();
        let staged = stage(&mut Cursor::new(bytes), dir.path(), None);
        // Keep the folder alive as long as the staged copy.
        std::mem::forget(dir);
        staged
    }

    fn error_text<T>(r: AppResult<T>) -> String {
        match r {
            Ok(_) => panic!("expected an error"),
            // The user-facing sentence and the logged detail.
            Err(e) => format!("{e} {e:?}"),
        }
    }

    /// Rebuild a ZIP from a backup with `edit` applied to its entries.
    fn rezip(bytes: &[u8], edit: impl Fn(&str, Vec<u8>) -> Option<(String, Vec<u8>)>) -> Vec<u8> {
        let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut out = ZipWriter::new(Cursor::new(Vec::new()));
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).unwrap();
            let name = entry.name().unwrap().to_string();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            if let Some((name, data)) = edit(&name, data) {
                out.start_file(name, SimpleFileOptions::default()).unwrap();
                out.write_all(&data).unwrap();
            }
        }
        out.finish().unwrap().into_inner()
    }

    fn edit_manifest(bytes: &[u8], edit: impl Fn(&mut serde_json::Value)) -> Vec<u8> {
        rezip(bytes, |name, data| {
            if name == MANIFEST_ENTRY {
                let mut v: serde_json::Value = serde_json::from_slice(&data).unwrap();
                edit(&mut v);
                Some((name.into(), serde_json::to_vec(&v).unwrap()))
            } else {
                Some((name.into(), data))
            }
        })
    }

    #[test]
    fn round_trip_is_lossless() {
        let mut conn = test_conn();
        fill(&mut conn);
        let bytes = backup_bytes(&conn);

        let staged = stage_bytes(&bytes).unwrap();
        assert_eq!(staged.manifest.format, FORMAT);
        assert_eq!(staged.manifest.format_version, 1);
        assert_eq!(staged.manifest.schema_version, migrations::latest_version());
        assert_eq!(staged.manifest.sha256.len(), 64);
        assert_eq!(staged.summary.accounts, 3);
        assert_eq!(
            staged.summary.transactions, 6,
            "plain 3 + split 1 (its parts not counted) + transfer 2"
        );
        assert_eq!(staged.summary.size_bytes, bytes.len() as u64);

        let restored = Connection::open(staged.data_path()).unwrap();
        assert_eq!(fingerprint(&restored), fingerprint(&conn));
        let mode: String = restored
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_ne!(mode, "wal", "a snapshot needs no -wal file");
    }

    #[test]
    fn manifest_has_the_documented_keys() {
        let conn = test_conn();
        let bytes = backup_bytes(&conn);
        let mut archive = ZipArchive::new(Cursor::new(&bytes)).unwrap();
        assert_eq!(archive.len(), 2);
        let mut json = String::new();
        archive
            .by_name(MANIFEST_ENTRY)
            .unwrap()
            .read_to_string(&mut json)
            .unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let mut keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "app_version",
                "created_at",
                "db_id",
                "format",
                "format_version",
                "platform",
                "schema_version",
                "sha256"
            ]
        );
        assert!(
            !json.to_lowercase().contains("argon2"),
            "no password material"
        );
    }

    #[test]
    fn rejects_a_file_that_is_not_a_zip() {
        let text = error_text(stage_bytes(b"hello, this is not a zip file"));
        assert!(text.contains("not a Cuneva backup"), "{text}");
    }

    #[test]
    fn rejects_a_truncated_file() {
        let bytes = backup_bytes(&test_conn());
        for cut in [10, bytes.len() / 2, bytes.len() - 10] {
            let text = error_text(stage_bytes(&bytes[..cut]));
            assert!(text.contains("not a Cuneva backup"), "cut {cut}: {text}");
        }
    }

    #[test]
    fn rejects_a_bad_checksum() {
        let bytes = backup_bytes(&test_conn());
        let bad = edit_manifest(&bytes, |v| v["sha256"] = "00".repeat(32).into());
        assert!(error_text(stage_bytes(&bad)).contains("checksum"));
    }

    #[test]
    fn rejects_changed_data() {
        let bytes = backup_bytes(&test_conn());
        let bad = rezip(&bytes, |name, mut data| {
            if name == DATA_ENTRY {
                let last = data.len() - 1;
                data[last] ^= 0xff;
            }
            Some((name.into(), data))
        });
        assert!(error_text(stage_bytes(&bad)).contains("checksum"));
    }

    #[test]
    fn rejects_a_foreign_sqlite_file() {
        let bytes = backup_bytes(&test_conn());
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join("other.sqlite");
        {
            let c = Connection::open(&other).unwrap();
            c.execute_batch(
                "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT); PRAGMA user_version = 1;",
            )
            .unwrap();
        }
        let foreign = fs::read(&other).unwrap();
        let mut hasher = Sha256::new();
        hasher.update(&foreign);
        let sha = hex(&hasher.finalize());
        let swapped = rezip(&bytes, |name, data| {
            if name == DATA_ENTRY {
                Some((name.into(), foreign.clone()))
            } else {
                let mut v: serde_json::Value = serde_json::from_slice(&data).unwrap();
                v["sha256"] = sha.clone().into();
                Some((name.into(), serde_json::to_vec(&v).unwrap()))
            }
        });
        let text = error_text(stage_bytes(&swapped));
        assert!(text.contains("not a Cuneva ledger"), "{text}");
    }

    #[test]
    fn rejects_a_newer_schema_or_format() {
        let bytes = backup_bytes(&test_conn());
        let newer = edit_manifest(&bytes, |v| {
            v["schema_version"] = (migrations::latest_version() + 1).into()
        });
        assert!(error_text(stage_bytes(&newer)).contains("update the app first"));
        let newer = edit_manifest(&bytes, |v| v["format_version"] = 2.into());
        assert!(error_text(stage_bytes(&newer)).contains("update the app first"));
        let other = edit_manifest(&bytes, |v| v["format"] = "something-else".into());
        assert!(error_text(stage_bytes(&other)).contains("unknown format"));
    }

    #[test]
    fn rejects_unexpected_entries() {
        let bytes = backup_bytes(&test_conn());
        let extra = rezip(&bytes, |name, data| {
            Some((
                if name == DATA_ENTRY {
                    "../data.sqlite".into()
                } else {
                    name.into()
                },
                data,
            ))
        });
        assert!(error_text(stage_bytes(&extra)).contains("unexpected contents"));
        let missing = rezip(&bytes, |name, data| {
            (name == MANIFEST_ENTRY).then(|| (name.into(), data))
        });
        assert!(error_text(stage_bytes(&missing)).contains("unexpected contents"));
    }

    #[test]
    fn rejects_a_mismatched_db_id() {
        let bytes = backup_bytes(&test_conn());
        let bad = edit_manifest(&bytes, |v| v["db_id"] = new_id().into());
        assert!(error_text(stage_bytes(&bad)).contains("does not match the manifest"));
    }

    #[test]
    fn staging_folder_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = backup_bytes(&test_conn());
        {
            let staged = stage(&mut Cursor::new(&bytes), dir.path(), None).unwrap();
            assert!(staged.data_path().exists());
        }
        let _ = stage(&mut Cursor::new(b"junk"), dir.path(), None);
        assert_eq!(
            fs::read_dir(dir.path()).unwrap().count(),
            0,
            "no work folders left"
        );
    }

    fn file_db(dir: &Path) -> Database {
        Database::open(&dir.join(DB_FILE_NAME)).unwrap()
    }

    #[test]
    fn restore_replaces_data_and_keeps_a_safety_backup() {
        let source_dir = tempfile::tempdir().unwrap();
        let source = file_db(source_dir.path());
        fill(&mut source.conn().unwrap());
        let expected = fingerprint(&source.conn().unwrap());
        let bytes = backup_bytes(&source.conn().unwrap());

        let dir = tempfile::tempdir().unwrap();
        let db = file_db(dir.path());
        let store = BackupStore::open(&dir.path().join("backups")).unwrap();
        account(&db.conn().unwrap(), "Old wallet", "INR", true);
        let before = fingerprint(&db.conn().unwrap());

        let staged = stage(&mut Cursor::new(&bytes), store.root(), None).unwrap();
        let safety = restore(&db, &store, &staged, 1_000)
            .unwrap()
            .expect("safety backup");
        assert_eq!(safety.kind, Kind::Safety);

        let conn = db.conn().unwrap();
        let after = fingerprint(&conn);
        // The restore adds one audit row; compare everything else.
        assert_eq!(after.replace("audit_log=1;", "audit_log=0;"), expected);
        drop(conn);

        // The safety backup holds the data from before the restore.
        let safety_path = store.path_of(&safety.id).unwrap();
        let old = stage(&mut File::open(safety_path).unwrap(), store.root(), None).unwrap();
        assert_eq!(
            fingerprint(&Connection::open(old.data_path()).unwrap()),
            before
        );

        // It survives a reopen.
        drop(db);
        let reopened = file_db(dir.path());
        assert_eq!(fingerprint(&reopened.conn().unwrap()), after);
        assert!(
            !dir.path()
                .join(format!("{DB_FILE_NAME}{}", crate::database::RESTORE_ASIDE))
                .exists()
        );
    }

    #[test]
    fn a_failed_restore_keeps_the_original_data() {
        let source = test_conn();
        let bytes = backup_bytes(&source);

        let dir = tempfile::tempdir().unwrap();
        let db = file_db(dir.path());
        let store = BackupStore::open(&dir.path().join("backups")).unwrap();
        fill(&mut db.conn().unwrap());
        let before = fingerprint(&db.conn().unwrap());

        let staged = stage(&mut Cursor::new(&bytes), store.root(), None).unwrap();
        let failed = restore_with(&db, &store, &staged, 1_000, |_| {
            Err(AppError::Invalid("injected failure after the swap".into()))
        });
        assert!(error_text(failed).contains("injected failure"));
        assert_eq!(
            fingerprint(&db.conn().unwrap()),
            before,
            "original data in use"
        );
        let new_account = account(&db.conn().unwrap(), "New", "INR", true);
        transactions::create(
            &mut db.conn().unwrap(),
            &plain(&new_account, "2026-04-01", 1),
        )
        .unwrap();

        drop(db);
        let reopened = file_db(dir.path());
        assert!(
            fingerprint(&reopened.conn().unwrap()).contains("accounts=4;"),
            "and still writable"
        );
    }

    #[test]
    fn interrupted_restore_is_recovered_at_startup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(DB_FILE_NAME);
        let before = {
            let db = file_db(dir.path());
            fill(&mut db.conn().unwrap());
            fingerprint(&db.conn().unwrap())
        };
        // A crash between moving the data aside and moving the backup in.
        let aside = dir
            .path()
            .join(format!("{DB_FILE_NAME}{}", crate::database::RESTORE_ASIDE));
        fs::rename(&path, &aside).unwrap();
        let db = file_db(dir.path());
        assert_eq!(fingerprint(&db.conn().unwrap()), before);
        assert!(!aside.exists());
    }

    const OLD_PW: &str = "old password one";
    const NEW_PW: &str = "new password two";

    /// A file-backed vault in `dir` with fast password hashing.
    fn vault(dir: &Path, clock: &crate::access::tests::TestClock) -> Vault {
        Vault::new(file_db(dir), crate::access::tests::open(dir, clock))
    }

    /// Setup can run on a device that has records but no access file. They are replaced, so the
    /// safety backup is the only way back.
    #[test]
    fn a_restore_during_setup_keeps_a_safety_backup_of_existing_records() {
        let other = test_conn();
        let bytes = backup_bytes(&other);
        let dir = tempfile::tempdir().unwrap();
        let clock = crate::access::tests::TestClock::new();
        let device = vault(dir.path(), &clock);
        let store = BackupStore::open(&dir.path().join("backups")).unwrap();
        fill(&mut device.database().conn().unwrap());
        let before = fingerprint(&device.database().conn().unwrap());

        restore_fresh(
            &device,
            &store,
            &mut Cursor::new(&bytes),
            Some(NEW_PW),
            None,
            1,
        )
        .unwrap();
        assert!(!meta::has_user_data(&device.conn().unwrap()).unwrap());

        let kept = store.list().unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].kind, Kind::Safety);
        let mut file = fs::File::open(store.path_of(&kept[0].id).unwrap()).unwrap();
        let staged = stage(&mut file, store.root(), None).unwrap();
        let saved = Connection::open(staged.data_path()).unwrap();
        assert_eq!(fingerprint(&saved), before);
    }

    /// An antivirus or sync program can hold a file, so Windows refuses to rename it; on Linux the
    /// staged file is removed instead. Either way the original records must still be there.
    #[test]
    fn a_failed_swap_keeps_the_original_data() {
        let bytes = backup_bytes(&test_conn());
        let dir = tempfile::tempdir().unwrap();
        let db = file_db(dir.path());
        let store = BackupStore::open(&dir.path().join("backups")).unwrap();
        fill(&mut db.conn().unwrap());
        let before = fingerprint(&db.conn().unwrap());

        #[cfg(windows)]
        for (now, lock_live) in [(1, true), (2, false)] {
            use std::os::windows::fs::OpenOptionsExt;
            let staged = stage(&mut Cursor::new(&bytes), store.root(), None).unwrap();
            let live = dir.path().join(DB_FILE_NAME);
            let target = if lock_live {
                live.as_path()
            } else {
                staged.data_path()
            };
            // Others may read and write but not delete or rename.
            let _held = fs::OpenOptions::new()
                .read(true)
                .share_mode(3)
                .open(target)
                .unwrap();
            assert!(restore(&db, &store, &staged, now).is_err());
            assert_eq!(fingerprint(&db.conn().unwrap()), before);
        }
        #[cfg(not(windows))]
        {
            let staged = stage(&mut Cursor::new(&bytes), store.root(), None).unwrap();
            fs::remove_file(staged.data_path()).unwrap();
            assert!(restore(&db, &store, &staged, 1).is_err());
            assert_eq!(fingerprint(&db.conn().unwrap()), before);
        }
    }

    #[test]
    fn fresh_install_restore_sets_a_new_password() {
        // Device A: data and an admin password.
        let a_dir = tempfile::tempdir().unwrap();
        let clock = crate::access::tests::TestClock::new();
        let a = vault(a_dir.path(), &clock);
        a.access().setup(OLD_PW).unwrap();
        fill(&mut a.conn().unwrap());
        let expected = fingerprint(&a.conn().unwrap());
        let bytes = backup_bytes(&a.conn().unwrap());

        // Device B: a fresh install.
        let b_dir = tempfile::tempdir().unwrap();
        let b = vault(b_dir.path(), &clock);
        let store = BackupStore::open(&b_dir.path().join("backups")).unwrap();
        assert!(matches!(b.conn(), Err(AppError::Locked)));

        // A short password is refused before anything changes.
        let short = restore_fresh(&b, &store, &mut Cursor::new(&bytes), Some("short"), None, 1);
        assert!(error_text(short).contains("at least"));
        assert!(b.access().needs_setup().unwrap());

        let status =
            restore_fresh(&b, &store, &mut Cursor::new(&bytes), Some(NEW_PW), None, 1).unwrap();
        assert_eq!(status.state, crate::access::LockState::Unlocked);
        let got = fingerprint(&b.conn().unwrap());
        assert_eq!(
            got.replace("audit_log=2;", "audit_log=0;"),
            expected,
            "restored + password audit rows"
        );

        // The new password works after a restart; the old one never does.
        drop(b);
        let b = vault(b_dir.path(), &clock);
        assert!(matches!(
            b.access().unlock(OLD_PW),
            Err(AppError::WrongPassword)
        ));
        b.access().unlock(NEW_PW).unwrap();
        assert!(b.conn().is_ok());

        // Once set up, the fresh-install path is closed.
        let again = restore_fresh(&b, &store, &mut Cursor::new(&bytes), Some(NEW_PW), None, 2);
        assert!(error_text(again).contains("already complete"));
    }

    #[test]
    fn fresh_install_restore_without_a_password_opens_and_stays_open() {
        let a_dir = tempfile::tempdir().unwrap();
        let clock = crate::access::tests::TestClock::new();
        let a = vault(a_dir.path(), &clock);
        a.access().setup(OLD_PW).unwrap();
        fill(&mut a.conn().unwrap());
        let expected = fingerprint(&a.conn().unwrap());
        let bytes = backup_bytes(&a.conn().unwrap());

        let b_dir = tempfile::tempdir().unwrap();
        let b = vault(b_dir.path(), &clock);
        let store = BackupStore::open(&b_dir.path().join("backups")).unwrap();
        let status = restore_fresh(&b, &store, &mut Cursor::new(&bytes), None, None, 1).unwrap();
        assert!(!status.has_password);
        let got = fingerprint(&b.conn().unwrap());
        assert_eq!(got.replace("audit_log=2;", "audit_log=0;"), expected);

        // No password: a restart opens the data straight away, and an existing-install restore
        // asks for none.
        drop(b);
        let b = vault(b_dir.path(), &clock);
        assert!(b.conn().is_ok());
        restore_existing(&b, &store, &mut Cursor::new(&bytes), "", None, 2).unwrap();
        assert!(b.conn().is_ok());
    }

    #[test]
    fn existing_install_restore_needs_the_current_password() {
        let dir = tempfile::tempdir().unwrap();
        let clock = crate::access::tests::TestClock::new();
        let v = vault(dir.path(), &clock);
        let store = BackupStore::open(&dir.path().join("backups")).unwrap();
        v.access().setup(OLD_PW).unwrap();
        let mut source = test_conn();
        fill(&mut source);
        let bytes = backup_bytes(&source);

        let wrong = restore_existing(&v, &store, &mut Cursor::new(&bytes), NEW_PW, None, 1);
        assert!(matches!(wrong, Err(AppError::WrongPassword)));
        assert_eq!(
            v.access().status().unwrap().failed_attempts,
            1,
            "counted like an unlock"
        );
        assert!(
            !meta::has_user_data(&v.conn().unwrap()).unwrap(),
            "nothing restored"
        );

        v.access().lock().unwrap();
        let locked = restore_existing(&v, &store, &mut Cursor::new(&bytes), OLD_PW, None, 1);
        assert!(matches!(locked, Err(AppError::Locked)));

        v.access().unlock(OLD_PW).unwrap();
        let summary =
            restore_existing(&v, &store, &mut Cursor::new(&bytes), OLD_PW, None, 1).unwrap();
        assert_eq!((summary.accounts, summary.transactions), (3, 6));
        assert!(meta::has_user_data(&v.conn().unwrap()).unwrap());
        // The password is unchanged.
        v.access().lock().unwrap();
        v.access().unlock(OLD_PW).unwrap();
    }

    /// The golden fixtures: backups made in the Linux test container, committed, and restored
    /// by every later build (PROJECT_SHEET §5). One per schema version; an older one is never
    /// regenerated. `golden-v1` is schema 1 (Phase 4) and is restored, then migrated.
    pub(crate) const GOLDEN: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/golden-v1.cunevabak"
    );
    /// Schema 2 (Phase 5): `fill` plus an imported bank statement (an import batch, import
    /// references and a saved CSV mapping). Regenerate only for a new schema version:
    /// `cargo test -- --ignored make_golden_fixture`.
    pub(crate) const GOLDEN_V2: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/golden-v2.cunevabak"
    );
    const GOLDEN_V2_STATEMENT: &[u8] = include_bytes!("../../tests/fixtures/import/in-bank.csv");
    /// Schema 3 (Phase 7): everything in `golden-v2` plus a transfer between currencies (its
    /// receiving side carries the amount sent and the rate) and a later USD rate. Written by
    /// `make_golden_fixture`; `golden-v2` is no longer regenerated.
    pub(crate) const GOLDEN_V3: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/golden-v3.cunevabak"
    );

    fn bank_id(conn: &Connection) -> String {
        conn.query_row("SELECT id FROM accounts WHERE name = 'Bank'", [], |r| {
            r.get(0)
        })
        .unwrap()
    }

    #[test]
    #[ignore = "writes the committed golden fixture for the current schema"]
    fn make_golden_fixture() {
        use crate::import::{ImportOptions, ledger};
        let dir = tempfile::tempdir().unwrap();
        let mut conn = Connection::open(dir.path().join("golden.db")).unwrap();
        crate::database::configure(&conn).unwrap();
        crate::database::prepare(&mut conn, "linux").unwrap();
        fill(&mut conn);
        let bank = bank_id(&conn);
        let options = ImportOptions::default();
        let preview =
            ledger::preview(&conn, &bank, "in-bank.csv", GOLDEN_V2_STATEMENT, &options).unwrap();
        let include: Vec<usize> = preview
            .rows
            .iter()
            .filter(|r| r.include)
            .map(|r| r.index)
            .collect();
        ledger::commit(
            &mut conn,
            &bank,
            "in-bank.csv",
            GOLDEN_V2_STATEMENT,
            &options,
            &include,
        )
        .unwrap();
        // Schema 3: a transfer between currencies and a rate that changes later.
        let dollars: String = conn
            .query_row("SELECT id FROM accounts WHERE name = 'Dollars'", [], |r| {
                r.get(0)
            })
            .unwrap();
        let mut fx = transfer(&dollars, &bank, 2_000);
        fx.date = "2026-03-05".into();
        fx.rate = Some(Rate::parse("83.20").unwrap());
        transactions::create_transfer(&mut conn, &fx).unwrap();
        currencies::set_rate(
            &mut conn,
            &ExchangeRateInput {
                from_currency: "USD".into(),
                to_currency: None,
                date: "2026-04-01".into(),
                rate: Rate::parse("84.10").unwrap(),
            },
        )
        .unwrap();
        let out = Path::new(GOLDEN_V3);
        fs::create_dir_all(out.parent().unwrap()).unwrap();
        let _ = fs::remove_file(out);
        write_backup(&conn, dir.path(), out, "0.1.0", "linux").unwrap();
    }

    #[test]
    fn golden_v3_fixture_restores() {
        let bytes = fs::read(GOLDEN_V3).expect("tests/fixtures/golden-v3.cunevabak is committed");
        let staged = stage_bytes(&bytes).unwrap();
        assert_eq!(staged.manifest.platform, "linux");
        assert_eq!(staged.manifest.schema_version, 3);
        assert_eq!(
            (staged.summary.accounts, staged.summary.transactions),
            (3, 14)
        );
        let dir = tempfile::tempdir().unwrap();
        let db = file_db(dir.path());
        let store = BackupStore::open(&dir.path().join("backups")).unwrap();
        restore(&db, &store, &staged, 1).unwrap();
        let conn = db.conn().unwrap();
        let bank = bank_id(&conn);
        let balance = balances::accounts(&conn, None)
            .unwrap()
            .into_iter()
            .find(|b| b.account_id == bank)
            .unwrap()
            .balance
            .minor();
        // golden-v2's Bank balance plus $20.00 × 83.20 = ₹1,664.00 received.
        assert_eq!(
            balance,
            5_000_000 - 100_000 - 200_000 + 12_531_275 - 805_500 + 166_400
        );
        let (amount, currency, rate): (i64, String, String) = conn
            .query_row(
                "SELECT original_amount, original_currency, fx_rate FROM transactions
                  WHERE account_id = ?1 AND transfer_id IS NOT NULL AND original_currency IS NOT NULL",
                [&bank],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(
            (amount, currency.as_str(), rate.as_str()),
            (2_000, "USD", "83.2")
        );
        assert_eq!(currencies::list_rates(&conn, Some("USD")).unwrap().len(), 2);
        assert!(transactions::violations(&conn).unwrap().is_empty());
    }

    #[test]
    fn golden_v2_fixture_restores() {
        use crate::import::{ImportOptions, ledger};
        let bytes = fs::read(GOLDEN_V2).expect("tests/fixtures/golden-v2.cunevabak is committed");
        let staged = stage_bytes(&bytes).unwrap();
        assert_eq!(staged.manifest.platform, "linux");
        assert_eq!(staged.manifest.schema_version, 2);
        assert_eq!(
            (staged.summary.accounts, staged.summary.transactions),
            (3, 12)
        );
        let dir = tempfile::tempdir().unwrap();
        let db = file_db(dir.path());
        let store = BackupStore::open(&dir.path().join("backups")).unwrap();
        restore(&db, &store, &staged, 1).unwrap();
        let conn = db.conn().unwrap();
        let bank = bank_id(&conn);
        let balance = balances::accounts(&conn, None)
            .unwrap()
            .into_iter()
            .find(|b| b.account_id == bank)
            .unwrap()
            .balance
            .minor();
        // `fill`'s Bank balance plus the statement: in 1,25,312.75, out 8,055.00.
        assert_eq!(
            balance,
            5_000_000 - 100_000 - 200_000 + 12_531_275 - 805_500
        );
        let (batches, refs, mappings): (i64, i64, i64) = conn
            .query_row(
                "SELECT (SELECT count(*) FROM import_batches WHERE row_count = 6),
                        (SELECT count(DISTINCT import_ref) FROM transactions),
                        (SELECT count(*) FROM import_mappings)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!((batches, refs, mappings), (1, 6, 1));
        // The restored file still recognises the statement as imported.
        let again = ledger::preview(
            &conn,
            &bank,
            "in-bank.csv",
            GOLDEN_V2_STATEMENT,
            &ImportOptions::default(),
        )
        .unwrap();
        assert_eq!((again.new_count, again.duplicate_count), (0, 6));
        assert!(transactions::violations(&conn).unwrap().is_empty());
    }

    #[test]
    fn golden_fixture_restores() {
        let bytes = fs::read(GOLDEN).expect("tests/fixtures/golden-v1.cunevabak is committed");
        let staged = stage_bytes(&bytes).unwrap();
        assert_eq!(staged.manifest.platform, "linux");
        assert_eq!(staged.manifest.schema_version, 1);
        assert_eq!(
            (staged.summary.accounts, staged.summary.transactions),
            (3, 6)
        );

        // Restored over a fresh install, it holds exactly what `fill` wrote.
        let dir = tempfile::tempdir().unwrap();
        let db = file_db(dir.path());
        let store = BackupStore::open(&dir.path().join("backups")).unwrap();
        assert!(
            restore(&db, &store, &staged, 1).unwrap().is_none(),
            "nothing to keep on a fresh install"
        );
        let conn = db.conn().unwrap();
        let balances = balances::accounts(&conn, None).unwrap();
        let by_name = |name: &str| -> i64 {
            let id: String = conn
                .query_row("SELECT id FROM accounts WHERE name = ?1", [name], |r| {
                    r.get(0)
                })
                .unwrap();
            balances
                .iter()
                .find(|b| b.account_id == id)
                .unwrap()
                .balance
                .minor()
        };
        assert_eq!(by_name("Cash"), -45_050 + 200_000);
        assert_eq!(by_name("Bank"), 5_000_000 - 100_000 - 200_000);
        assert_eq!(by_name("Dollars"), 12_345);
        let notes: String = conn
            .query_row(
                "SELECT notes FROM transactions WHERE amount = -45050",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(notes, "Lunch ₹ é 漢");
        assert!(transactions::violations(&conn).unwrap().is_empty());
    }

    /// The encrypted golden fixture: the golden backup above, sealed with the production
    /// Argon2id cost to the key of `GOLDEN_PASSWORD` (a test value, committed on purpose).
    /// Regenerate with `cargo test -- --ignored make_golden_encrypted_fixture`.
    const GOLDEN_ENCRYPTED: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/golden-v1-encrypted.cunevabak"
    );
    const GOLDEN_PASSWORD: &str = "golden backup password";

    #[test]
    #[ignore = "writes the committed encrypted golden fixture"]
    fn make_golden_encrypted_fixture() {
        let key = crypt::new_key(GOLDEN_PASSWORD, verifier::Cost::DEFAULT).unwrap();
        let _ = fs::remove_file(GOLDEN_ENCRYPTED);
        crypt::encrypt_file(Path::new(GOLDEN), Path::new(GOLDEN_ENCRYPTED), &key).unwrap();
    }

    #[test]
    fn encrypted_golden_fixture_opens_only_with_its_password() {
        let sealed = fs::read(GOLDEN_ENCRYPTED)
            .expect("tests/fixtures/golden-v1-encrypted.cunevabak is committed");
        assert!(crypt::is_encrypted(&sealed));
        let dir = tempfile::tempdir().unwrap();
        let stage_with = |pw: Option<&str>| stage(&mut Cursor::new(&sealed), dir.path(), pw);
        assert!(matches!(
            stage_with(None),
            Err(AppError::BackupPasswordNeeded)
        ));
        assert!(matches!(
            stage_with(Some("golden backup passwore")),
            Err(AppError::WrongBackupPassword)
        ));

        // The plaintext is exactly the unencrypted golden backup.
        let mut plain = Vec::new();
        crypt::decrypt(
            &mut Cursor::new(&sealed),
            &mut plain,
            GOLDEN_PASSWORD,
            MAX_BACKUP_BYTES,
        )
        .unwrap();
        assert_eq!(plain, fs::read(GOLDEN).unwrap());

        let staged = stage_with(Some(GOLDEN_PASSWORD)).unwrap();
        assert!(staged.summary.encrypted);
        assert_eq!(staged.summary.size_bytes, sealed.len() as u64);
        assert_eq!(
            (staged.summary.accounts, staged.summary.transactions),
            (3, 6)
        );
    }

    #[test]
    fn an_encrypted_restore_on_a_fresh_install_needs_the_backup_password() {
        let dir = tempfile::tempdir().unwrap();
        let clock = crate::access::tests::TestClock::new();
        let b = vault(dir.path(), &clock);
        let store = BackupStore::open(&dir.path().join("backups")).unwrap();
        let sealed = fs::read(GOLDEN_ENCRYPTED).unwrap();
        let none = restore_fresh(&b, &store, &mut Cursor::new(&sealed), Some(NEW_PW), None, 1);
        assert!(matches!(none, Err(AppError::BackupPasswordNeeded)));
        let wrong = restore_fresh(
            &b,
            &store,
            &mut Cursor::new(&sealed),
            Some(NEW_PW),
            Some("wrong one!"),
            1,
        );
        assert!(matches!(wrong, Err(AppError::WrongBackupPassword)));
        assert!(b.access().needs_setup().unwrap(), "nothing changed");
        restore_fresh(
            &b,
            &store,
            &mut Cursor::new(&sealed),
            Some(NEW_PW),
            Some(GOLDEN_PASSWORD),
            1,
        )
        .unwrap();
        let accounts: i64 = b
            .conn()
            .unwrap()
            .query_row("SELECT count(*) FROM accounts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(accounts, 3);
    }
}
