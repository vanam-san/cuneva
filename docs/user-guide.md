# Cuneva user guide

Cuneva is an expense tracker and budget for Android phones and tablets. Everything stays on your
device: there is no account, no server and no internet connection. This guide covers the first
start, backups, restoring and what to do if you forget a password.

## First start

1. Open Cuneva. Choose **Start fresh**, or **Restore from a backup** if you already have a
   `.cunevabak` file (see [Restore on a new phone or a fresh install](#restore-on-a-new-phone-or-a-fresh-install)).
2. Pick your base currency. INR is the default. You can switch on more currencies later in
   **Settings › Currency**.
3. Choose an **admin password**, or skip it. With a password, Cuneva asks for it each time the app
   is locked. Without one the app never locks, so anyone who can open your phone can open Cuneva.
   You can set, change or remove the password later in **Settings › Security**.

The admin password locks the app. It does not encrypt your data, and it is never saved in a
backup.

### Locking

With an admin password, Cuneva locks itself after 5 minutes without use, and 30 seconds after you leave the app. You can
change both in **Settings › Security**, which is also where you change the admin password if you
know the current one.

## Day to day

- **Accounts:** add your cash, bank accounts and cards. Balances and net worth are shown per
  currency.
- **Transactions:** tap **+** to record an expense, income or transfer. A transaction can be split
  across categories. Search and filters are at the top of the list.
- **Budget:** give each category an amount every month. Money you don't spend can roll over.
  You can also set one **monthly budget** for all your spending: what you don't spend is added to
  the next month, and an overspend is not carried. A category you haven't given money to is never
  shown as overspent.
- **Schedules:** recurring bills and income. Cuneva can remind you before a bill is due and when
  one is overdue. Reminders are private on the lock screen unless you choose **Show details**, and
  they come back after the phone restarts.
- **Rules:** fill in the category or payee of new transactions automatically.
- **Import:** bring in bank statements (CSV, OFX/QFX, QIF, CAMT.053, MT940). You see a preview first,
  and you can undo an import.
- **Reports:** spending by category, income against expense, cash flow and net worth. Save a chart
  as PNG, or its figures as CSV or Excel.
- **Visualizations:** ten more charts of the same money, for any period and one account or all.
- **Dashboard:** choose what you see first.
  - Tap **Edit** to move, remove or change items, and **Add** to pick more. Each chart can have its
    own title, period and account, so you can add the same chart once for each account.
  - **Add** on a chart in Visualizations or Reports puts it on a dashboard too.
  - The **⋮** menu makes a new dashboard, or renames, duplicates, resets or deletes this one.
    Your dashboards are part of your backups.

To open the menu, swipe right anywhere on the screen, or tap **More**. Swipe left to close it. Start
the swipe a little way in: the very edge of the screen is Android's Back gesture.

## Backups

Your records exist only on this device. If the phone is lost, broken or reset, or if Cuneva is
uninstalled, they are gone unless you have a backup file saved somewhere else.

### Save a backup file

1. Open **Backup** and tap **Export backup**.
2. The first time, Cuneva asks whether to encrypt your backups:
   - **Set a backup password** (recommended): nobody can read the file without it. Write the
     password down somewhere safe. **It cannot be recovered**, and without it the backup cannot
     be opened.
   - **Continue without encryption**: anyone who has the file can read your records.
3. Android asks where to save the file. Choose a place outside the phone, such as Google Drive, or
   copy the file to a computer afterwards. The file is called
   `Cuneva_backup_<date>_<time>.cunevabak`.

You can switch encryption on or off, or change the backup password, under **Backup › Backup
settings**. Backups you already made keep the password they were made with.

### Automatic backups on this device

Switch on **Automatic daily backups** under **Backup › Backup settings**. Cuneva then makes one
backup each day you unlock it and keeps the newest 7. Before every restore it also keeps a safety
backup of what it is about to replace (the newest 3).

These backups live inside the app. **They are deleted if Cuneva is uninstalled or its storage is
cleared**, so they do not replace a backup file saved elsewhere. Under **Backups on this device**
you can restore one or tap **Save a copy** to save it as a file.

## Restore

A restore **replaces** everything in Cuneva with the contents of the backup. It does not merge
the two. Records you made after the backup was taken are lost, so Cuneva makes a safety backup
first.

### Restore inside the app

1. Open **Backup** and tap **Choose a backup file** under **Restore from a file**.
2. Pick the `.cunevabak` file. If it is encrypted, enter its backup password.
3. Check what the backup holds (accounts and transactions), enter your admin password if you have
   one, and confirm.

Cuneva restarts and tells you what it restored.

### Restore on a new phone or a fresh install

1. Install Cuneva and open it.
2. Choose **Restore from a backup**, then **Choose a backup file**, and pick the file.
3. If it is encrypted, enter its backup password. Cuneva shows what the backup holds.
4. Tap **Next** and choose a **new admin password**, or skip it. Backups never hold the admin
   password.

A backup made on any Android device restores on any other, phone or tablet.

## Forgotten passwords

### The admin password

There is no way to unlock Cuneva without the admin password, and no reset by email, because there
is no account. What you can do:

1. If you have a backup file saved outside the app, open Android **Settings › Apps › Cuneva ›
   Storage** and tap **Clear storage** (or uninstall and reinstall Cuneva).
2. Open Cuneva and follow [Restore on a new phone or a fresh install](#restore-on-a-new-phone-or-a-fresh-install).
   You can choose a new admin password at the end.

Records made after that backup, and the automatic backups inside the app, are lost. If you have no
backup file, clearing the storage starts Cuneva empty.

The same steps are described in **Settings › Data › Erase everything**.

### The backup password

A backup password cannot be recovered or reset. Encrypted backups made with it cannot be opened
without it. If you still know your admin password, open Cuneva, set a new backup password under
**Backup › Backup settings** and export a new backup straight away.

## Privacy

- Cuneva has no internet permission in its release build and makes no network requests.
- Android's cloud backup and device-to-device transfer are switched off for Cuneva, so your
  records only leave the phone in a backup file you save yourself.
- Reminder alerts are kept in a small file inside the app with their times and text. Names and
  amounts are in it only if you chose **Show details**.

[Privacy](../PRIVACY.md) has the full list of what is stored and which permissions are used.

## Common questions

**Can I use Cuneva on two devices at once?** Not with shared records. You can move everything to
another device with a backup, but a restore replaces what is there; it does not merge.

**Can Cuneva read my bank account or messages?** No. Download a statement from your bank and bring
it in with **Import**.

**Why does a chart say an amount has no exchange rate?** It is in a currency with no rate saved on
or before its date, so it is left out of the totals. Add a rate in **Settings › Currency**.

**A chart on my dashboard says its account was deleted.** Tap **Choose another account**, or
remove the chart with **Edit**.

**The menu does not open when I swipe.** Swipe quickly, and start a little way in from the edge. A
slow drag on a chart shows its values instead. The **More** button always works.

**Is there an iPhone or desktop version?** No, Cuneva is for Android only.

**How do I get my records out?** **Export** on the Transactions page saves CSV, Excel or JSON.
