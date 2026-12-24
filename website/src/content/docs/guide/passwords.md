---
title: Passwords and locking
description: The app lock, the backup password, and what to do if you forget one.
---

Cuneva has two separate passwords, and both are optional:

| Password | What it does | If you forget it |
|---|---|---|
| **Admin password** | Locks the app. It does not encrypt your data | Restore a backup and choose a new one |
| **Backup password** | Encrypts your backup files | Backups made with it cannot be opened |

## Locking

With an admin password, Cuneva locks itself after 5 minutes without use, and 30 seconds after you
leave the app. You can change both, lock it now, or set, change or remove the password in
**Settings › Security**. Changing or removing it needs the current one.

<div class="shots">

![The lock screen asks for the admin password](../../../../../docs/screenshots/phone-unlock.png)
![Security settings: when Cuneva locks itself](../../../../../docs/screenshots/phone-security.png)

</div>

Without an admin password the app never locks.

## Forgotten passwords

### The admin password

There is no way to unlock Cuneva without the admin password, and no reset by email, because there
is no account. What you can do:

1. If you have a backup file saved outside the app, open Android **Settings › Apps › Cuneva ›
   Storage** and tap **Clear storage** (or uninstall and reinstall Cuneva).
2. Open Cuneva and follow [Restore on a new phone or a fresh install](/cuneva/guide/backups/#restore-on-a-new-phone-or-a-fresh-install).
   You can choose a new admin password at the end.

Records made after that backup, and the automatic backups inside the app, are lost. If you have no
backup file, clearing the storage starts Cuneva empty.

The same steps are described in **Settings › Data › Erase everything**.

### The backup password

A backup password cannot be recovered or reset. Encrypted backups made with it cannot be opened
without it. If you still know your admin password, open Cuneva, set a new backup password under
**Backup › Backup settings** and export a new backup straight away.

