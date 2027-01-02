# Privacy

Cuneva keeps your records on your device and sends them nowhere. There is no account, no server, no
advertising, no analytics and no crash reporting to us, so the people who make Cuneva receive nothing
about you or how you use it. On Windows, a Microsoft component that Cuneva needs can send Microsoft
[its own diagnostic data](#windows-and-webview2).

This page describes the released apps for Android, Windows and Linux. The [website](#the-website) is separate.

## What is stored on your device

All of it is in Cuneva's own storage. On Android other apps cannot read it. On a computer it is a folder
of your user account (`%APPDATA%\dev.vanam.cuneva` on Windows, `~/.local/share/dev.vanam.cuneva` on
Linux), which other programs you run can read:

| What | Why |
|---|---|
| Accounts, transactions, budgets, payees, tags, schedules, rules, dashboards and settings | The records you enter or import, in one SQLite data file |
| A check value for the admin password, if you set one, and the auto-lock settings | To unlock the app. The password itself is not stored |
| Automatic and safety backups | So you can go back. Automatic ones are made only if you switch them on |
| The times and texts of upcoming reminders | So reminders still appear after a restart. They have no names or amounts unless you choose **Show details** |
| Technical log messages | To find the cause of a problem. They stay on the device |

The Windows and Linux apps also keep a log and display settings in your account's folders for local app
data.

The data file itself is **not encrypted** by Cuneva. The admin password locks the app; it does not
encrypt the data. Keep your device's own screen lock on.

## What leaves your device

Only files you save yourself: a backup, or an export of transactions, a report or a chart. You
choose where each one goes. A backup can be encrypted with a backup password; exports are plain
files that anyone who has them can read. If you save a file to a cloud drive, that service's own
privacy terms apply to it.

Android's cloud backup and device-to-device transfer are switched off for Cuneva.

## Permissions

On Android:

| Permission | Used for |
|---|---|
| Notifications | Reminders about bills, overdue items and budgets. You can refuse it: Android 13 and newer ask you first, older versions let you switch it off |
| Run at startup | Setting your reminders again after the device restarts |
| Keep the device awake | Added by the notification library, to deliver a reminder on time |

The released Android app has **no internet permission**. It cannot see your contacts, location, camera,
microphone or messages. It opens only the files you pick.

On Windows and Linux there are no such permissions: the app runs with the rights of your user account.
It still opens only the files you pick, and Cuneva itself makes no network connections. Its pages are
drawn by a component of the system (WebView2 on Windows, WebKitGTK on Linux), which Microsoft or your
distribution updates.

### Windows and WebView2

WebView2 is part of Windows and made by Microsoft. It can send Microsoft diagnostic data and, if it
crashes, a crash report, which may hold parts of what was on the screen. Cuneva does not send or see
any of it, and cannot switch all of it off. To limit it, use **Settings › Privacy & security ›
Diagnostics & feedback** in Windows; Microsoft collects some required data whatever you choose. See
[Microsoft's description](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-privacy).
If WebView2 is missing, the Windows installer downloads it from Microsoft.

Test builds made by developers (their file names end in `_debug`) do have the internet permission,
to load the app from a development computer.

## Deleting your data

**Settings › Data › Erase everything** in Cuneva explains the steps. Clearing the app's storage in
Android, or uninstalling Cuneva there, deletes everything it holds, including the backups inside the
app. On a computer, uninstalling can leave the data folder behind: delete it yourself to erase the
records. On Windows, delete `%LOCALAPPDATA%\dev.vanam.cuneva` too; it holds the log and display
settings.
Files you saved elsewhere stay until you delete them.

## The website

This part is about the website, <https://vanam-san.github.io/cuneva/>, not the app. The website
counts visits with [Umami](https://umami.is/), running on a server of the maintainer
(`analytics.vanam.dev`). It records the page, the site that linked to it, and the browser,
operating system, device type, screen size, language and country. It sets no cookies, and does
nothing if your browser sends **Do Not Track**.

GitHub Pages hosts the website, so GitHub's privacy statement (below) applies to it too.

## GitHub

If you download Cuneva from GitHub, or open an issue there,
[GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement)
applies. Issues are public, so please leave out real names, amounts, account numbers and backup
files.

## Changes and questions

Changes to this page are recorded in the repository's history. For a question, see
[Getting help](SUPPORT.md); for a possible privacy or security problem, use the
[security policy](SECURITY.md).
