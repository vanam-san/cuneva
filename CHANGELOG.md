# Changelog

All notable changes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

Cuneva started from [tauri-vue-starter](https://github.com/vanam-san/tauri-vue-starter) v1.1.0;
that project's history is in its own changelog.

## [Unreleased]

### Added

- First Cuneva build: the app shell from tauri-vue-starter under the Cuneva name, for Android
  phones and tablets.
- Navigation for Cuneva: Dashboard, Transactions, Accounts, Budget and Reports, with Schedules,
  Rules, Categories, Payees, Import, Backup and Settings under More. Sections still being built say
  which phase brings them.
- First-run setup: choose a base currency and an admin password (restoring a backup comes later).
- App lock: an unlock screen that makes each try wait after repeated wrong passwords, automatic
  locking when idle and when you switch to another app, a Lock now button, and a way to change
  the password in Settings → Security.

### Removed

- The starter's sample pages (charts gallery, calendar, kanban, chat, media, editors, maps, file
  manager, demo sign-in and native playground) and their demo data.

### Security

- The app no longer loads map tiles or any other remote content, and its permissions are limited
  to opening and saving files you choose.
- Your records can only be read after the admin password is entered. The password is kept on
  this device only and is never written into your data file or a backup.
