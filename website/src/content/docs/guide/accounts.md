---
title: Accounts
description: Add cash, bank accounts, cards and loans, and check them against your bank statement.
---

An account is anywhere you keep or owe money. **Accounts** shows each balance and your net worth:
what you have minus what you owe.

<div class="shots">

![Accounts with their balances, and the net worth](../../../../../docs/screenshots/phone-accounts.png)
![One account with its balance, cleared balance and opening balance](../../../../../docs/screenshots/phone-account.png)

</div>

## Add an account

Tap **Add account** and choose a name, a type, a currency, and the balance on the day you start.

- **In the budget:** on for the accounts you spend from. Accounts outside the budget, such as loans
  and investments, count only in net worth.
- An account you no longer use can be archived. Its history stays.

## Cleared transactions

Each transaction has a status:

| Status | Meaning |
|---|---|
| **Cleared** | Your bank has it. Transactions you add start with this status |
| **Not cleared** | Your bank has not shown it yet, such as a card payment still pending |
| **Reconciled** | Checked against a statement and locked |

An account shows its balance and its **cleared balance**, which leaves out what is not cleared.
Transactions posted from a [schedule](/cuneva/guide/schedules/) start as not cleared.

## Reconcile with a statement

Reconciling checks that Cuneva and your bank agree.

1. Open the account and tap **Reconcile**.
2. Enter the statement's date and its closing balance.
3. When the cleared balance on that date matches, every cleared transaction up to it is locked as
   reconciled.

<div class="shots">

![Reconciling: the statement date and its closing balance](../../../../../docs/screenshots/phone-reconcile.png)

</div>

If they do not match, look for a missing or repeated transaction, or one marked cleared that your
bank has not processed yet.
