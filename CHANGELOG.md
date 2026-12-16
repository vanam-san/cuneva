# Changelog

All notable changes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

Cuneva started from [tauri-vue-starter](https://github.com/vanam-san/tauri-vue-starter) v1.1.0;
that project's history is in its own changelog.

## [Unreleased]

### Added

- First Cuneva build: the app shell from tauri-vue-starter under the Cuneva name, for Windows,
  Linux and Android.
- Navigation for Cuneva: Dashboard, Transactions, Accounts, Budget and Reports, with Schedules,
  Rules, Categories, Payees, Import, Backup and Settings under More. Sections still being built say
  which phase brings them.
- Setup and unlock screens (the app lock itself comes later).

### Removed

- The starter's sample pages (charts gallery, calendar, kanban, chat, media, editors, maps, file
  manager, demo sign-in and native playground) and their demo data.

### Security

- The app no longer loads map tiles or any other remote content, and its permissions are limited
  to opening and saving files you choose.
