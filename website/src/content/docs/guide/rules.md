---
title: Rules
description: Fill in payees, categories and tags automatically.
---

A rule fills in part of a transaction for you, both when you add one and when you import a
statement. For example: *when the payee contains "swiggy", set the category to Food*.

<div class="shots">

![A list of rules, each with a switch and buttons to move, apply, edit and delete it](../../../../../docs/screenshots/phone-rules.png)

</div>

## Add a rule

Open **Rules** and tap **Add rule**.

1. Under **When**, add one or more conditions on the payee, notes, amount or account.
2. Under **Then set**, choose a payee, a category, tags, or any mix of them.
3. Check how many past transactions it matches, then save.

You can also apply a rule to past transactions. Cuneva shows what would change first.

## How rules work together

- Rules run from the top of the list. The first one that sets a payee wins, then the first that sets
  a category. Tags from every matching rule are added.
- Rules never overwrite what you chose; they fill in only what is empty.
- If no rule sets a category, the payee's usual category is used.
