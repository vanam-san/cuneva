# Changelog

All notable changes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

Cuneva started from [tauri-vue-starter](https://github.com/vanam-san/tauri-vue-starter) v1.1.0;
that project's history is in its own changelog.

## [Unreleased]

## [1.10.2] - 2027-01-02

### Fixed

- On Windows and Linux, a chart or report CSV that fails to save no longer damages the older file it
  was replacing.

## [1.10.1] - 2027-01-02

### Fixed

- On Windows and Linux, a backup, transaction export or Excel report that fails to save no longer
  damages the older file it was replacing.

## [1.10.0] - 2027-01-02

### Added

- Cuneva for Windows and Linux, with the same features as on Android except notifications.
- Backups move between Android, Windows and Linux: save one on any device and restore it on another.

### Changed

- Restoring a backup now warns clearly that everything on the device is replaced, and asks you to
  tick that you understand.

### Fixed

- The clock and notification icons at the top of the screen stay visible when the theme in Cuneva
  differs from the phone's theme.

## [1.9.0] - 2026-12-26

### Added

- Default account: choose the account new transactions start on, in Settings › General.

### Fixed

- The Motion setting no longer runs past the edge of its card on tablets.

## [1.8.0] - 2026-12-25

### Added

- Emergency fund / runway: a new account type for money you keep aside. It counts in your net worth
  but never in To budget.

### Changed

- Transactions posted from a schedule start as Cleared too.
- Spending in Reports shows every category as its own bar, with its amount, instead of grouping the
  smaller ones as "Everything else".
- Income, expense and net in Reports and Visualizations are listed in rows on a phone.
- The To budget card no longer says "Money without a job yet".

### Fixed

- Long category, account and payee names no longer push rows and forms past the edge of the screen.
- Large amounts show in full in Reports, Budget, Accounts and on dashboards.
- The figures that pop up on a chart no longer cover the buttons and menu, and now go away by
  themselves, or when you tap elsewhere or scroll.
- Transfers in the transactions list no longer start their second line with a stray dot.

## [1.7.0] - 2026-12-24

### Changed

- New transactions you add start as Cleared; choose Not cleared for one your bank has not shown yet.

### Fixed

- The title of the Filters panel on Transactions no longer sits under the phone's status bar.

## [1.6.0] - 2026-12-23

### Added

- Make your own dashboards: up to 10, each with the figures and charts you choose, in your order.
  Any chart from Visualizations and Reports can be added, as often as you like, with its own
  title, period and account.
- Swipe right anywhere to open the menu, and left to close it.

### Changed

- Charts use the full width of the screen on phones; tablets show them in two columns.

### Fixed

- The Spending by group chart is no longer cut off on the right.
- The names above the This month so far chart no longer overlap it on narrow screens.

## [1.5.0] - 2026-12-21

### Changed

- Payee suggestions and every drop-down open as a short, scrollable list next to the field
  instead of Android's system popup, so the field and keyboard stay in view while you type.

## [1.4.0] - 2026-12-20

### Added

- The admin password is optional: skip it at setup, set it later or remove it in Settings → Security.
- Set an optional monthly budget on the Budget page: one amount for all your spending each
  month, with what you did not spend added to the next month. An overspend is not carried.
- The Visualizations page has a Monthly budget chart for the last 12 months, and the "This month
  so far" charts on Visualizations and the dashboard show your monthly budget as a line.

### Changed

- A category with no money assigned is no longer shown as overspent when you spend from it; that
  spending comes out of next month's To budget instead.

## [1.3.0] - 2026-12-20

### Added

- Save a CSV template from the Import page, fill it in a spreadsheet and import it.
- CSV imports can set each row's category, tags and cleared state.
- A CSV exported from Cuneva imports back into its account; transfers and splits are skipped.
- A Visualizations page draws where your money went (income flowing into spending), a daily
  spending calendar, this month against last month, spending by group, payee, tag and weekday,
  income sources and account balances, for any period and one account or all.
- The dashboard shows this month's running spending against last month, and spending by category.

### Changed

- Cuneva has its own app icon, a clay tablet with cuneiform wedges, instead of the default one.

### Fixed

- Deleting a transaction from its edit screen no longer freezes the app: the "Delete this
  transaction?" question now shows on top instead of hidden behind the edit screen.
- Transactions, and an account's transaction list, open on your newest transactions again
  instead of the oldest ones.

## [1.2.2] - 2026-12-20

### Fixed

- No app changes. The release downloads build again; version 1.2.1 never produced any.

## [1.2.1] - 2026-12-20

### Changed

- No app changes. Release downloads are now checked to be signed with Cuneva's release key, not
  a debug key, before they are published.

## [1.2.0] - 2026-12-20

### Added

- First Cuneva build: the app shell from tauri-vue-starter under the Cuneva name, for Android
  phones and tablets.
- Navigation for Cuneva: Dashboard, Transactions, Accounts, Budget and Reports, with Schedules,
  Rules, Categories, Payees, Import, Backup and Settings under More.
- First-run setup: choose a base currency and an admin password, or restore a backup and set a
  new password (this is also how a forgotten password is reset).
- App lock: an unlock screen that makes each try wait after repeated wrong passwords, automatic
  locking when idle and when you switch to another app, a Lock now button, and a way to change
  the password in Settings → Security.
- Backups: export all your records to one `.cunevabak` file in a place you choose, and restore it
  on any Android device. Restoring asks for the admin password and keeps a safety copy of the
  records it replaces.
- Encrypted backups: set a backup password once, then a switch makes every backup encrypted or
  not. An encrypted backup opens only with that password.
- Optional automatic daily backups on the device (the newest 7 are kept), and a reminder to export
  a copy elsewhere because uninstalling the app deletes them.
- Accounts: a list with your net worth, a page for each account with its balance and
  transactions, archiving, and reconciling against a bank statement balance.
- Transactions: a fast list that stays smooth with thousands of entries (two columns on tablets),
  day, week and month views, search and filters, and editing or deleting many at once.
- Quick add: a + button with a large amount pad; picking a payee fills in its usual category.
- Transfers between accounts and transactions split across several categories.
- Categories, payees and tags can be added, renamed, hidden or deleted, and two payees can be
  merged into one.
- Import bank statements in CSV, OFX/QFX, QIF, CAMT.053 and MT940, including European and Indian
  number and date formats. You see every row before importing, already imported rows are
  skipped, and an import can be undone.
- Export your transactions to CSV, Excel (XLSX) or JSON.
- Rules: fill in the payee, category and tags of new and imported transactions, such as
  "payee contains swiggy → Food". Rules never replace what you chose, can be reordered, show how
  many past transactions they match, and can be applied to past transactions after a safety backup.
- Schedules for bills, income and transfers that repeat: monthly on the 31st or the last day,
  weekly, yearly and more, with an optional move off weekends and an end after a number of payments.
- An upcoming list on the Dashboard and the Schedules page: post an item after checking its amount
  and date, or skip it. Overdue items show a banner.
- Auto-post: chosen schedules are added when you open the app on or after their date. Nothing is
  posted if the phone's clock was set back, and after a long time away the app asks first.
- Alerts on the phone before a bill is due and when one is overdue. They show no names or amounts
  unless you choose that in Settings → Notifications, and come back after the phone restarts, even
  before you open the app.
- Budget: give each category money for the month and see what is assigned, spent and left, and
  what is still "To budget". Leftovers can roll over to next month, overspending is flagged, and
  last month's amounts can be copied in one tap.
- Other currencies: switch them on in Settings → Currency and keep a dated history of exchange
  rates, typed in or loaded from a downloaded RBI or ECB rate file.
- Transactions paid in another currency: enter the amount and the rate (filled in from your saved
  rates) and see the rupee amount as you type. Accounts in other currencies, and transfers
  between currencies with the rate or the amount received.
- Budget, reports and net worth in rupees, at the rate in effect on each date. Amounts with no
  rate are left out and counted, with a link to add one.
- Rupee amounts shown the Indian way, such as ₹1,23,456.78.
- Reports: spending by category, income against expense, cash flow, net worth and category trends,
  with PNG, CSV and Excel export (the view on screen, with amounts as numbers and dates as dates).
- A real Dashboard: money to budget, net worth, this month's income and spending, categories that
  are nearly or over spent, upcoming items and recent transactions.
- Budget alerts when a category reaches 80% and 100% of its money for the month, private unless
  you choose details.
- Settings → Data: where your records are kept, links to backup and export, and how to erase
  everything.

### Removed

- The starter's sample pages (charts gallery, calendar, kanban, chat, media, editors, maps, file
  manager, demo sign-in and native playground) and their demo data.

### Security

- The app no longer loads map tiles or any other remote content, and its permissions are limited
  to opening and saving files you choose.
- Your records are never copied to Android's cloud backup or moved to a new phone by Android's
  transfer tool; use Cuneva's own backup for that. The app has no internet permission.
- Your records can only be read after the admin password is entered. The password is kept on
  this device only and is never written into your data file or a backup.
