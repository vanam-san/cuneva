---
title: Install Cuneva
description: Download, install, check and update Cuneva on Android, Windows or Linux.
---

## Android

You need a phone or tablet with **Android 7.0 or newer** and a 64-bit ARM processor. Nearly all
current devices have one.

1. On your device, open the [latest release](https://github.com/vanam-san/cuneva/releases/latest)
   and download the file ending in `_arm64-v8a.apk`.
2. Open the file. Android asks once whether your browser may install apps; allow it.
3. Open Cuneva and follow [First start](/cuneva/guide/first-start/).

## Windows and Linux

Cuneva runs on computers from **version 1.10.0**. You need a 64-bit Intel or AMD computer. From the
[latest release](https://github.com/vanam-san/cuneva/releases/latest), download the file for it:

| Your computer | File ending in | How to install |
|---|---|---|
| Windows 10 or 11 | `_x64_unsigned-setup.exe` | Open it. No administrator rights are needed |
| Debian, Ubuntu, Mint | `_amd64_unsigned.deb` | Open it with your software app, or `sudo apt install ./<file>` |
| Fedora, openSUSE | `_x86_64_unsigned.rpm` | Open it with your software app, or `sudo dnf install ./<file>` (Fedora) |
| Other Linux | `_amd64_unsigned.AppImage` | Make the file executable, then open it |

The files are not code-signed yet, so Windows may show **Windows protected your PC**.
[Check the download](#check-a-download), then choose **More info › Run anyway**.

Your phone and your computer do not share records by themselves. To move them, see
[Move to another device](/cuneva/guide/backups/#restore-on-another-device-or-a-fresh-install).

## Update

Install the newer version over the old one. On Linux, replace an AppImage with the newer file. Your records stay. The
[changelog](/cuneva/changelog/) lists what is new.

:::caution
Do not uninstall Cuneva to update it. On Android, uninstalling deletes your records and the
backups kept inside the app. [Export a backup](/cuneva/guide/backups/#save-a-backup-file) first if you need to
uninstall.
:::

## Check a download

Each release has a `SHA256SUMS.txt` file. The SHA-256 checksum of the file you downloaded should
match the one listed there.
