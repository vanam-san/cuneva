# Security Policy

## Supported versions

Cuneva is a starter template. Security fixes are made on the `master` branch and
shipped in the next release. Only the latest release receives fixes.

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
3. Describe the issue, the affected version, the Android version and device, the steps to
   reproduce it and the impact you expect.

Direct link: <https://github.com/vanam-san/cuneva/security/advisories/new>

What to expect:

- An acknowledgement within 7 days.
- An assessment and, where the report is confirmed, a fix plan or mitigation.
- Credit in the advisory and changelog, unless you prefer to stay anonymous.

Please give us reasonable time to release a fix before disclosing the issue publicly.

## Security model

When you build on this template, keep these properties in mind:

- **Tauri capabilities follow least privilege.** Commands and plugins are only callable from
  windows whose capability files in `src-tauri/capabilities/` grant them. Review those files when
  you add commands or plugins.
- **File-system access is scoped.** Do not widen the scopes beyond what your app needs.
- **SQLite uses parameterized queries.** Never build SQL from user input by string concatenation.
- **User-supplied Markdown and HTML are sanitised** before rendering. Keep it that way if you
  change the editors.
- **The admin password is an app lock, not encryption.** It is verified with Argon2id against a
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
- **No secrets belong in the repository.** Signing keys and credentials must come from CI secrets
  or local files that `.gitignore` excludes.
