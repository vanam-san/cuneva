---
title: Import and export
description: Bring in bank statements, and save your records as CSV, Excel or JSON.
---

Cuneva never connects to your bank. Download a statement from your bank and import the file.

<div class="shots">

![The Import page: choose an account, then a statement file](../../../../../docs/screenshots/phone-import.png)

</div>

## Import a statement

Cuneva reads **CSV**, **OFX/QFX**, **QIF**, **CAMT.053** and **MT940** files.

1. Open **Import**, choose the account, then **Choose a statement file**.
2. Check what Cuneva found. For a CSV file, choose which column holds what; Cuneva remembers this
   for the account. If the dates or signs look wrong, change them and the preview updates.
3. Look through the rows. Ones you already have are marked **Already imported** or **Possible
   duplicate**.
4. Import. Your [rules](/cuneva/guide/rules/) fill in payees and categories.

If something went wrong, you can undo the whole import.

## Use your own spreadsheet

Tap **Save the CSV template**, fill it in with a spreadsheet app, save it as CSV and import it.
Write dates as `2026-01-31`, and money out as a negative amount. The template also has columns for
category, tags and cleared status.

## Export transactions

On **Transactions**, tap **Export** to save what is shown as CSV, Excel or JSON. A CSV file exported
from Cuneva can be imported again, but transfers and splits are skipped.

:::note
To move everything to another phone, use a [backup](/cuneva/guide/backups/), not an export.
:::

Exported files are not encrypted, so anyone who has one can read it.
