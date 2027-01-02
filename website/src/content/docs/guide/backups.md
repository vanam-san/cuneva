---
title: Backup and restore
description: Save a backup file, switch on automatic backups, and restore on any phone, tablet or computer.
---

Your records exist only on this device. If it is lost, broken or reset, or if Cuneva is
uninstalled, they can be gone unless you have a backup file saved somewhere else.

<div class="shots">

![The Backup page: encryption, automatic backups and Export backup](../../../../../docs/screenshots/phone-backup.png)
![The warning before a restore: everything on this device is replaced, with a box to tick](../../../../../docs/screenshots/phone-restore.png)

</div>

## Save a backup file

1. Open **Backup** and tap **Export backup**.
2. The first time, Cuneva asks whether to encrypt your backups:
   - **Set a backup password** (recommended): nobody can read the file without it. Write the
     password down somewhere safe. **It cannot be recovered**, and without it the backup cannot
     be opened.
   - **Continue without encryption**: anyone who has the file can read your records.
3. Choose where to save the file. Pick a place outside the device, such as a cloud drive, or copy
   the file to another device afterwards. The file is called
   `Cuneva_backup_<date>_<time>.cunevabak`.

If you save over an older backup on a computer, Cuneva replaces it only once the new file is complete.
If the export fails, the older file is unchanged. This needs room for both files for a moment. On
Android the older file is overwritten directly, so save each backup under a new name there.

You can switch encryption on or off, or change the backup password, under **Backup › Backup
settings**. Backups you already made keep the password they were made with.

## Automatic backups on this device

Switch on **Automatic daily backups** under **Backup › Backup settings**. Cuneva then makes one
backup each day you unlock it and keeps the newest 7. Before every restore it also keeps a safety
backup of what it is about to replace (the newest 3).

These backups live inside the app. **They can be deleted when Cuneva is uninstalled or its
storage is cleared**, so they do not replace a backup file saved elsewhere. Under **Backups on this device**
you can restore one or tap **Save a copy** to save it as a file.

## Restore

:::caution
A restore **replaces everything** in Cuneva on that device with the contents of the backup. It does not
merge the two. Records you made after the backup was taken are no longer in the app.
:::

Cuneva warns you first and asks you to tick that you understand. It also keeps a safety backup of what
it replaces, under **Backups on this device**.

### Restore inside the app

1. Open **Backup** and tap **Choose a backup file** under **Restore from a file**.
2. Pick the `.cunevabak` file. If it is encrypted, enter its backup password.
3. Check what the backup holds (accounts and transactions), enter your admin password if you have
   one, tick that everything is replaced, and choose **Replace everything**.

Cuneva restarts and tells you what it restored.

### Restore on another device or a fresh install

1. Install Cuneva and open it.
2. Choose **Restore from a backup**, then **Choose a backup file**, and pick the file.
3. If it is encrypted, enter its backup password. Cuneva shows what the backup holds.
4. Tap **Next** and choose a **new admin password**, or skip it. Backups never hold the admin
   password.

A backup made on Android, Windows or Linux restores on all three. If the app says the backup was made by
a newer version, update Cuneva on that device first.

If the other device already has records in Cuneva, follow
[Restore inside the app](#restore-inside-the-app) there. To use a phone and a computer in turn, always
export from the one you used last: whatever you added on the other since then is replaced.

