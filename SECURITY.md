# Security Policy

## Supported versions

Security fixes are made on the `master` branch and shipped in the next release. Only the latest
release receives fixes.

| Version | Supported |
|---|---|
| Latest release / `master` | ✅ |
| Older releases | ❌ |

## Reporting a vulnerability

**Please do not report security vulnerabilities through public issues, discussions or pull
requests.**

Report them privately through GitHub's private vulnerability reporting:

1. Open the repository's **Security** tab.
2. Select **Report a vulnerability**.
3. Describe the issue, the affected version, the system version and device, the steps to
   reproduce it and the impact you expect.

Direct link: <https://github.com/vanam-san/cuneva/security/advisories/new>

If GitHub does not offer that button, open a public issue that says only that you have a security
report and need a private contact. Leave out every detail.

Use invented data in your report. Never send a real backup, data file or password.

What to expect:

- An acknowledgement within 7 days.
- An assessment and, where the report is confirmed, a fix plan or mitigation.
- Credit in the advisory and changelog, unless you prefer to stay anonymous.

Please give us reasonable time to release a fix before disclosing the issue publicly.

### What counts

Reports about these are especially welcome: getting past the app lock, reading an encrypted backup
without its password, records or passwords ending up in logs, notifications or exports they do not
belong in, a crafted import or backup file that does more than fail, and any network request from
the released app.

These are known limits, not vulnerabilities: the data file is not encrypted, and someone with full
control of an unlocked or rooted device can read it (see below).

## Security model

- **Tauri capabilities follow least privilege.** Commands and plugins are only callable from
  windows whose capability files in `src-tauri/capabilities/` grant them. Review those files when
  you add commands or plugins.
- **Files are opened only through a dialog the user answers.** On a computer the commands refuse the
  data folder but do not check again that a path came from a dialog, so the content security policy
  must keep foreign scripts out. `file_save`, where the interface also supplies the content,
  accepts only a location the user has picked in a dialog or dropped on the window, now or earlier.
  The interface has no permission to write files itself. Do not widen the file-system scopes.
- **Nothing is loaded from the network.** The content security policy allows no remote origin, and
  a test fails if one is added.
- **SQLite uses parameterized queries.** Never build SQL from user input by string concatenation.
- **Imported text is shown as text.** The app renders no user-supplied HTML or Markdown.
- **The admin password is optional, and an app lock rather than encryption.** It is verified with Argon2id against a
  hash in `access.json`, which never goes into the data file or a backup. Anyone who has the data
  file or an unencrypted `.cunevabak` backup can read it.
- **Encrypted backups** use a separate backup password: Argon2id → X25519, sealed with
  XChaCha20-Poly1305 (`src-tauri/src/backup/crypt.rs`). Only the public key is stored on the
  device.
- **Android keeps the data on the device.** The manifest turns off Android backup and
  device-to-device transfer for the app's data (`allowBackup=false`, data extraction rules that
  exclude everything), and release builds have no `INTERNET` permission. The boot receiver reads
  only `alerts-plan.json`, which holds the times and the text the notifications show (no names or
  amounts unless the user chose details in Settings → Notifications).
- **On Windows and Linux** the data folder belongs to the user account (on Linux only that account can
  open it). Other programs running as the same user can read it. The commands refuse to read or write
  a picked file inside that folder, and only one copy of the app runs at a time. The packages are not
  code-signed; releases list SHA-256 checksums.
- **No secrets belong in the repository.** Signing keys and credentials must come from CI secrets
  or local files that `.gitignore` excludes.
