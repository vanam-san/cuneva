//! Admin access: the app lock (PROJECT_SHEET §4 and §6, Phase 3).
//!
//! - [`Access`] holds the lock state in Rust and the device-local `access.json` (verifier, failed
//!   tries, auto-lock settings).
//! - [`Vault`] pairs the database with the lock. Data commands get a connection only through
//!   [`Vault::conn`], which refuses with [`AppError::Locked`] unless the app is unlocked, so no
//!   command can reach the data while the app is locked.
//!
//! The lock is not encryption: anyone with the data file can read it (PROJECT_SHEET §6).

pub mod store;
pub mod verifier;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use serde::Serialize;

use crate::database::Database;
use crate::error::{AppError, AppResult};
use store::{AccessFile, AutoLock, Loaded};
use verifier::{Cost, Verdict};

/// Wrong passwords allowed before each try has to wait.
pub const FREE_ATTEMPTS: u32 = 4;
/// Wait after the first failure past the free ones; doubles with each further failure.
pub const FIRST_WAIT_SECONDS: u64 = 30;
/// Longest wait between tries.
pub const MAX_WAIT_SECONDS: u64 = 15 * 60;

/// Seconds the next try has to wait after `failures` wrong passwords in a row:
/// none for the first four, then 30 s, 60 s, 120 s … up to 15 minutes.
pub fn wait_after(failures: u32) -> u64 {
    if failures <= FREE_ATTEMPTS {
        return 0;
    }
    let doublings = (failures - FREE_ATTEMPTS - 1).min(16);
    (FIRST_WAIT_SECONDS << doublings).min(MAX_WAIT_SECONDS)
}

/// Wall-clock milliseconds since the Unix epoch. Replaceable in tests. A wall clock (not a
/// monotonic one) is used on purpose: the retry wait survives a restart, and idle time keeps
/// counting while the phone sleeps.
pub trait Clock: Send + Sync {
    fn now_ms(&self) -> u64;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LockState {
    NeedsSetup,
    Locked,
    Unlocked,
}

/// What the frontend needs to route and to show the unlock screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessStatus {
    pub state: LockState,
    /// Seconds before the next password is checked (0 = now).
    pub retry_after_seconds: u64,
    pub failed_attempts: u32,
    pub auto_lock: AutoLock,
    /// An unreadable access file was moved aside at startup, so setup runs again.
    pub damaged_file_moved: bool,
}

struct Inner {
    file: Option<AccessFile>,
    unlocked: bool,
    last_activity_ms: u64,
    damaged_file_moved: bool,
}

pub struct Access {
    path: PathBuf,
    cost: Cost,
    clock: Box<dyn Clock>,
    inner: Mutex<Inner>,
}

impl Access {
    /// Open the access file at `path`. The app always starts locked (or in setup).
    pub fn open(path: &Path) -> AppResult<Self> {
        Self::open_with(path, Cost::DEFAULT, Box::new(SystemClock))
    }

    pub fn open_with(path: &Path, cost: Cost, clock: Box<dyn Clock>) -> AppResult<Self> {
        let now = clock.now_ms();
        let (file, damaged_file_moved) = match store::load(path, now)? {
            Loaded::Missing => (None, false),
            Loaded::Ok(f) => (Some(f), false),
            Loaded::MovedAside(aside) => {
                log::warn!(
                    "setup runs again; the unreadable access file is kept at {}",
                    aside.display()
                );
                (None, true)
            }
        };
        Ok(Self {
            path: path.to_path_buf(),
            cost,
            clock,
            inner: Mutex::new(Inner {
                file,
                unlocked: false,
                last_activity_ms: now,
                damaged_file_moved,
            }),
        })
    }

    fn inner(&self) -> AppResult<MutexGuard<'_, Inner>> {
        self.inner
            .lock()
            .map_err(|_| AppError::Invalid("access state lock poisoned".into()))
    }

    /// Lock the app if it has been idle longer than the auto-lock allows.
    fn expire_idle(&self, inner: &mut Inner, now: u64) {
        let Some(file) = &inner.file else { return };
        let idle = u64::from(file.auto_lock.idle_minutes) * 60_000;
        if inner.unlocked && idle > 0 && now.saturating_sub(inner.last_activity_ms) >= idle {
            inner.unlocked = false;
            log::info!(
                "auto-lock: locked after {} idle minute(s)",
                file.auto_lock.idle_minutes
            );
        }
    }

    fn status_of(&self, inner: &Inner, now: u64) -> AccessStatus {
        let (state, retry_after_seconds, failed_attempts, auto_lock) = match &inner.file {
            None => (LockState::NeedsSetup, 0, 0, AutoLock::default()),
            Some(f) => (
                if inner.unlocked {
                    LockState::Unlocked
                } else {
                    LockState::Locked
                },
                f.retry_after_ms.saturating_sub(now).div_ceil(1000),
                f.failed_attempts,
                f.auto_lock,
            ),
        };
        AccessStatus {
            state,
            retry_after_seconds,
            failed_attempts,
            auto_lock,
            damaged_file_moved: inner.damaged_file_moved,
        }
    }

    pub fn status(&self) -> AppResult<AccessStatus> {
        let now = self.clock.now_ms();
        let mut inner = self.inner()?;
        self.expire_idle(&mut inner, now);
        Ok(self.status_of(&inner, now))
    }

    /// Succeeds only while unlocked, and counts as activity for the idle lock.
    pub fn require_unlocked(&self) -> AppResult<()> {
        let now = self.clock.now_ms();
        let mut inner = self.inner()?;
        self.expire_idle(&mut inner, now);
        if !inner.unlocked {
            return Err(AppError::Locked);
        }
        inner.last_activity_ms = now;
        Ok(())
    }

    pub fn needs_setup(&self) -> AppResult<bool> {
        Ok(self.inner()?.file.is_none())
    }

    /// Create the admin password on a device that has none, and unlock.
    pub fn setup(&self, password: &str) -> AppResult<AccessStatus> {
        verifier::check_new_password(password)?;
        let mut inner = self.inner()?;
        if inner.file.is_some() {
            return Err(AppError::Conflict(
                "an admin password is already set on this device".into(),
            ));
        }
        let file = AccessFile::new(verifier::hash(password, self.cost)?);
        store::save(&self.path, &file)?;
        let now = self.clock.now_ms();
        inner.file = Some(file);
        inner.unlocked = true;
        inner.last_activity_ms = now;
        inner.damaged_file_moved = false;
        log::info!("admin password created");
        Ok(self.status_of(&inner, now))
    }

    /// Check a password, counting a wrong one and enforcing the wait between tries.
    /// On success the stored hash is rebuilt if its cost is out of date.
    fn check_password(&self, inner: &mut Inner, password: &str, now: u64) -> AppResult<()> {
        let file = inner
            .file
            .as_mut()
            .ok_or_else(|| AppError::Invalid("no admin password is set yet".into()))?;
        if now < file.retry_after_ms {
            return Err(AppError::RetryLater(
                (file.retry_after_ms - now).div_ceil(1000),
            ));
        }
        match verifier::verify(password, &file.verifier, self.cost)? {
            Verdict::Wrong => {
                file.failed_attempts = file.failed_attempts.saturating_add(1);
                let wait = wait_after(file.failed_attempts);
                file.retry_after_ms = now + wait * 1000;
                if let Err(e) = store::save(&self.path, file) {
                    log::warn!("could not save the failed-try count: {e}");
                }
                log::info!("wrong admin password (try {})", file.failed_attempts);
                Err(AppError::WrongPassword)
            }
            verdict => {
                let mut changed = file.failed_attempts != 0 || file.retry_after_ms != 0;
                file.failed_attempts = 0;
                file.retry_after_ms = 0;
                if verdict == Verdict::RightNeedsRehash {
                    file.verifier = verifier::hash(password, self.cost)?;
                    changed = true;
                    log::info!("admin password hash rebuilt with the current cost");
                }
                if changed {
                    store::save(&self.path, file)?;
                }
                Ok(())
            }
        }
    }

    pub fn unlock(&self, password: &str) -> AppResult<AccessStatus> {
        let now = self.clock.now_ms();
        let mut inner = self.inner()?;
        if inner.file.is_some() && inner.unlocked {
            self.expire_idle(&mut inner, now);
        }
        if !inner.unlocked {
            self.check_password(&mut inner, password, now)?;
            inner.unlocked = true;
            log::info!("unlocked");
        }
        inner.last_activity_ms = now;
        Ok(self.status_of(&inner, now))
    }

    pub fn lock(&self) -> AppResult<AccessStatus> {
        let now = self.clock.now_ms();
        let mut inner = self.inner()?;
        if inner.unlocked {
            log::info!("locked");
        }
        inner.unlocked = false;
        Ok(self.status_of(&inner, now))
    }

    /// Record activity (the frontend calls this while the user is active).
    pub fn touch(&self) -> AppResult<AccessStatus> {
        self.require_unlocked()?;
        self.status()
    }

    /// Change the admin password. Needs the app unlocked and the current password.
    pub fn change_password(&self, current: &str, new: &str) -> AppResult<AccessStatus> {
        verifier::check_new_password(new)?;
        let now = self.clock.now_ms();
        let mut inner = self.inner()?;
        self.expire_idle(&mut inner, now);
        if !inner.unlocked {
            return Err(AppError::Locked);
        }
        self.check_password(&mut inner, current, now)?;
        let file = inner.file.as_mut().ok_or(AppError::Locked)?;
        let mut next = file.clone();
        next.verifier = verifier::hash(new, self.cost)?;
        // Written to a temporary file and renamed: if this fails, the old password still works.
        store::save(&self.path, &next)?;
        *file = next;
        inner.last_activity_ms = now;
        log::info!("admin password changed");
        Ok(self.status_of(&inner, now))
    }

    /// Ask for the admin password again before a far-reaching action (a restore). Needs the app
    /// unlocked; a wrong password counts and waits exactly as on the unlock screen.
    pub fn confirm_password(&self, password: &str) -> AppResult<()> {
        let now = self.clock.now_ms();
        let mut inner = self.inner()?;
        self.expire_idle(&mut inner, now);
        if !inner.unlocked {
            return Err(AppError::Locked);
        }
        self.check_password(&mut inner, password, now)?;
        inner.last_activity_ms = now;
        Ok(())
    }

    pub fn set_auto_lock(&self, auto_lock: AutoLock) -> AppResult<AccessStatus> {
        auto_lock.check()?;
        let now = self.clock.now_ms();
        let mut inner = self.inner()?;
        self.expire_idle(&mut inner, now);
        if !inner.unlocked {
            return Err(AppError::Locked);
        }
        let file = inner.file.as_mut().ok_or(AppError::Locked)?;
        let mut next = file.clone();
        next.auto_lock = auto_lock;
        store::save(&self.path, &next)?;
        *file = next;
        inner.last_activity_ms = now;
        Ok(self.status_of(&inner, now))
    }
}

/// The data file and the lock, managed together so that data is reachable only when unlocked.
pub struct Vault {
    db: Database,
    access: Access,
}

impl Vault {
    pub fn new(db: Database, access: Access) -> Self {
        Self { db, access }
    }

    pub fn access(&self) -> &Access {
        &self.access
    }

    /// A connection for financial data. Refuses with [`AppError::Locked`] unless unlocked.
    pub fn conn(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.access.require_unlocked()?;
        self.db.conn()
    }

    /// A connection for UI preferences only (the `settings` key-value namespace), which the
    /// lock and setup screens need before unlock (PROJECT_SHEET D11).
    pub fn prefs_conn(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.db.conn()
    }

    /// The database itself, for a restore that swaps the data file. Callers check access first
    /// ([`Access::confirm_password`] or [`Vault::require_setup`]).
    pub fn database(&self) -> &Database {
        &self.db
    }

    /// Succeeds only while no admin password exists (the setup wizard).
    pub fn require_setup(&self) -> AppResult<()> {
        if !self.access.needs_setup()? {
            return Err(AppError::Conflict(
                "setup is already complete on this device".into(),
            ));
        }
        Ok(())
    }

    /// Succeeds while unlocked, or during setup (reading a backup before restoring it).
    pub fn require_unlocked_or_setup(&self) -> AppResult<()> {
        if self.access.needs_setup()? {
            return Ok(());
        }
        self.access.require_unlocked()
    }

    /// A connection for the setup wizard, only while no admin password exists.
    pub fn setup_conn(&self) -> AppResult<MutexGuard<'_, Connection>> {
        if !self.access.needs_setup()? {
            return Err(AppError::Conflict(
                "setup is already complete on this device".into(),
            ));
        }
        self.db.conn()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use crate::access::store::ACCESS_FILE_NAME;
    use crate::access::verifier::TEST_COST;

    #[derive(Clone)]
    pub(crate) struct TestClock(pub Arc<AtomicU64>);

    impl TestClock {
        pub fn new() -> Self {
            Self(Arc::new(AtomicU64::new(1_800_000_000_000)))
        }
        pub fn advance_secs(&self, s: u64) {
            self.0.fetch_add(s * 1000, Ordering::SeqCst);
        }
    }

    impl Clock for TestClock {
        fn now_ms(&self) -> u64 {
            self.0.load(Ordering::SeqCst)
        }
    }

    pub(crate) fn open(dir: &Path, clock: &TestClock) -> Access {
        Access::open_with(
            &dir.join(ACCESS_FILE_NAME),
            TEST_COST,
            Box::new(clock.clone()),
        )
        .unwrap()
    }

    const PW: &str = "correct horse";

    #[test]
    fn wait_schedule() {
        let waits: Vec<u64> = (0..=12).map(wait_after).collect();
        assert_eq!(waits, [0, 0, 0, 0, 0, 30, 60, 120, 240, 480, 900, 900, 900]);
        assert_eq!(wait_after(u32::MAX), MAX_WAIT_SECONDS);
    }

    #[test]
    fn setup_then_lock_and_unlock() {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new();
        let access = open(dir.path(), &clock);
        assert_eq!(access.status().unwrap().state, LockState::NeedsSetup);
        assert!(matches!(access.require_unlocked(), Err(AppError::Locked)));
        assert!(matches!(access.setup("short"), Err(AppError::Invalid(_))));

        let status = access.setup(PW).unwrap();
        assert_eq!(status.state, LockState::Unlocked);
        assert_eq!(status.auto_lock, AutoLock::default());
        access.require_unlocked().unwrap();
        // A second setup is refused, even unlocked.
        assert!(matches!(
            access.setup("another password"),
            Err(AppError::Conflict(_))
        ));

        assert_eq!(access.lock().unwrap().state, LockState::Locked);
        assert!(matches!(access.require_unlocked(), Err(AppError::Locked)));
        assert!(matches!(
            access.unlock("wrong password"),
            Err(AppError::WrongPassword)
        ));
        assert!(matches!(access.require_unlocked(), Err(AppError::Locked)));
        assert_eq!(access.unlock(PW).unwrap().state, LockState::Unlocked);
        access.require_unlocked().unwrap();
    }

    #[test]
    fn the_app_starts_locked_and_keeps_the_password() {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new();
        open(dir.path(), &clock).setup(PW).unwrap();
        let reopened = open(dir.path(), &clock);
        assert_eq!(reopened.status().unwrap().state, LockState::Locked);
        assert!(matches!(reopened.require_unlocked(), Err(AppError::Locked)));
        reopened.unlock(PW).unwrap();
    }

    #[test]
    fn repeated_failures_make_each_try_wait_even_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new();
        let access = open(dir.path(), &clock);
        access.setup(PW).unwrap();
        access.lock().unwrap();
        for _ in 0..4 {
            assert!(matches!(
                access.unlock("nope nope"),
                Err(AppError::WrongPassword)
            ));
            assert_eq!(access.status().unwrap().retry_after_seconds, 0);
        }
        // The fifth failure starts a 30 s wait.
        assert!(matches!(
            access.unlock("nope nope"),
            Err(AppError::WrongPassword)
        ));
        let status = access.status().unwrap();
        assert_eq!(
            (status.failed_attempts, status.retry_after_seconds),
            (5, 30)
        );
        // Even the right password is not checked during the wait.
        assert!(matches!(access.unlock(PW), Err(AppError::RetryLater(30))));

        // Restarting the app does not reset the wait or the count.
        let access = open(dir.path(), &clock);
        clock.advance_secs(10);
        assert!(matches!(access.unlock(PW), Err(AppError::RetryLater(20))));
        clock.advance_secs(20);
        assert!(matches!(
            access.unlock("nope nope"),
            Err(AppError::WrongPassword)
        ));
        assert_eq!(access.status().unwrap().retry_after_seconds, 60);
        clock.advance_secs(60);

        // The right password resets the count.
        access.unlock(PW).unwrap();
        let status = access.status().unwrap();
        assert_eq!((status.failed_attempts, status.retry_after_seconds), (0, 0));
        let reopened = open(dir.path(), &clock);
        assert_eq!(reopened.status().unwrap().failed_attempts, 0);
    }

    #[test]
    fn idle_auto_lock() {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new();
        let access = open(dir.path(), &clock);
        access.setup(PW).unwrap();
        clock.advance_secs(4 * 60 + 59);
        access.require_unlocked().unwrap(); // activity resets the timer
        clock.advance_secs(4 * 60 + 59);
        access.touch().unwrap();
        clock.advance_secs(5 * 60);
        assert!(matches!(access.require_unlocked(), Err(AppError::Locked)));
        assert_eq!(access.status().unwrap().state, LockState::Locked);

        // Idle lock off: no expiry.
        access.unlock(PW).unwrap();
        access
            .set_auto_lock(AutoLock {
                idle_minutes: 0,
                ..AutoLock::default()
            })
            .unwrap();
        clock.advance_secs(24 * 3600);
        access.require_unlocked().unwrap();
    }

    #[test]
    fn auto_lock_settings_persist_and_need_the_app_unlocked() {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new();
        let access = open(dir.path(), &clock);
        access.setup(PW).unwrap();
        let custom = AutoLock {
            idle_minutes: 15,
            lock_on_background: false,
            background_grace_seconds: 0,
        };
        assert!(
            access
                .set_auto_lock(AutoLock {
                    idle_minutes: 10_000,
                    ..custom
                })
                .is_err()
        );
        assert_eq!(access.set_auto_lock(custom).unwrap().auto_lock, custom);
        access.lock().unwrap();
        assert!(matches!(
            access.set_auto_lock(AutoLock::default()),
            Err(AppError::Locked)
        ));
        assert_eq!(open(dir.path(), &clock).status().unwrap().auto_lock, custom);
    }

    #[test]
    fn change_password() {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new();
        let access = open(dir.path(), &clock);
        access.setup(PW).unwrap();
        assert!(matches!(
            access.change_password("wrong password", "new password"),
            Err(AppError::WrongPassword)
        ));
        assert!(matches!(
            access.change_password(PW, "short"),
            Err(AppError::Invalid(_))
        ));
        access.change_password(PW, "new password").unwrap();
        access.lock().unwrap();
        assert!(matches!(access.unlock(PW), Err(AppError::WrongPassword)));
        access.unlock("new password").unwrap();
        access.lock().unwrap();
        assert!(matches!(
            access.change_password("new password", "third password"),
            Err(AppError::Locked)
        ));
        // The new password survives a restart.
        open(dir.path(), &clock).unlock("new password").unwrap();
    }

    #[test]
    fn an_interrupted_password_change_keeps_the_old_password() {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new();
        let access = open(dir.path(), &clock);
        access.setup(PW).unwrap();
        let path = dir.path().join(ACCESS_FILE_NAME);
        let tmp = dir.path().join("access.json.tmp");
        // The write of the new file fails before the rename (like a full disk).
        std::fs::create_dir(&tmp).unwrap();
        assert!(access.change_password(PW, "new password").is_err());
        // Still the old password, in memory and on disk.
        access.lock().unwrap();
        access.unlock(PW).unwrap();
        assert!(path.exists());
        // After a crash, the next start removes the unfinished write and keeps the old file.
        let reopened = open(dir.path(), &clock);
        assert!(!tmp.exists());
        assert!(matches!(
            reopened.unlock("new password"),
            Err(AppError::WrongPassword)
        ));
        reopened.unlock(PW).unwrap();
    }

    #[test]
    fn a_damaged_access_file_brings_back_setup() {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new();
        std::fs::write(dir.path().join(ACCESS_FILE_NAME), b"{ broken").unwrap();
        let access = open(dir.path(), &clock);
        let status = access.status().unwrap();
        assert_eq!(status.state, LockState::NeedsSetup);
        assert!(status.damaged_file_moved);
        assert!(!access.setup(PW).unwrap().damaged_file_moved);
    }

    #[test]
    fn an_outdated_hash_is_rebuilt_on_unlock() {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new();
        open(dir.path(), &clock).setup(PW).unwrap();
        let stronger = Cost {
            memory_kib: 128,
            ..TEST_COST
        };
        let path = dir.path().join(ACCESS_FILE_NAME);
        let access = Access::open_with(&path, stronger, Box::new(clock.clone())).unwrap();
        access.unlock(PW).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("m=128,t=1,p=1"), "{text}");
        access.lock().unwrap();
        access.unlock(PW).unwrap();
    }

    #[test]
    fn the_vault_gates_data_but_not_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new();
        let db = Database::open(&dir.path().join("cuneva.db")).unwrap();
        let vault = Vault::new(db, open(dir.path(), &clock));

        // Before setup: no data, but setup and preferences work.
        assert!(matches!(vault.conn(), Err(AppError::Locked)));
        drop(vault.prefs_conn().unwrap());
        drop(vault.setup_conn().unwrap());

        vault.access().setup(PW).unwrap();
        assert!(matches!(vault.setup_conn(), Err(AppError::Conflict(_))));
        drop(vault.conn().unwrap());

        vault.access().lock().unwrap();
        assert!(matches!(vault.conn(), Err(AppError::Locked)));
        drop(vault.prefs_conn().unwrap());
    }
}
