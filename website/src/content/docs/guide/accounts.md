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

## Emergency fund

Choose the type **Emergency fund / runway** for money you keep for bad times. It counts in your net
worth, but never in **To budget**, so you cannot spend it by accident when you plan the month.

<div class="shots">

![Accounts with an emergency fund listed under Off-budget](../../../../../docs/screenshots/phone-emergency-fund.png)

</div>

- **Already saving in another account?** Open it, tap **Edit** and change its type. Its balance then
  leaves **To budget**.
- **Adding to the fund:** make a transfer from an account in the budget. That money leaves the
  budget, so give the transfer a category, such as one for savings.

## Cleared transactions

Each transaction has a status:

| Status | Meaning |
|---|---|
| **Cleared** | Your bank has it. Every new transaction starts with this status |
| **Not cleared** | Your bank has not shown it yet, such as a card payment still pending |
| **Reconciled** | Checked against a statement and locked |

An account shows its balance and its **cleared balance**, which leaves out what is not cleared.
Transactions posted from a [schedule](/cuneva/guide/schedules/) start as cleared too. If your bank
has not taken a payment yet, open it and choose **Not cleared**.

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
