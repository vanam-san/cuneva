-- Cuneva schema 3 (Phase 7): transfers between currencies are tied together in SQL (D25).
--
-- A transfer between accounts in two currencies keeps the sender's amount on the receiving
-- side (`original_amount`, `original_currency`, `fx_rate`). Until now the ledger check only
-- compared signs and dates for such a pair. It now also refuses:
-- * foreign-currency fields on either side of a transfer between accounts in the same currency;
-- * a receiving side whose `original_currency` is not the other account's currency, or whose
--   `original_amount` is not the amount that left the other account.
-- The rounding (amount received = amount sent × rate, half-even) is checked in Rust when the
-- transfer is written; SQLite has no exact decimal arithmetic.
--
-- Only the `ledger_violations` view changes: no table, column or row is touched. The triggers
-- that read the view pick up the new definition by name.

DROP VIEW ledger_violations;

CREATE VIEW ledger_violations AS
    SELECT p.id AS group_id, 'split_sum' AS problem
      FROM transactions p
     WHERE p.is_parent = 1
       AND p.amount <> (SELECT coalesce(sum(c.amount), 0) FROM transactions c WHERE c.parent_id = p.id)
    UNION ALL
    SELECT p.id, 'split_too_few'
      FROM transactions p
     WHERE p.is_parent = 1
       AND (SELECT count(*) FROM transactions c WHERE c.parent_id = p.id) < 2
    UNION ALL
    SELECT c.parent_id, 'split_child_mismatch'
      FROM transactions c
      JOIN transactions p ON p.id = c.parent_id
     WHERE p.is_parent = 0 OR c.account_id <> p.account_id OR c.date <> p.date
    UNION ALL
    SELECT transfer_id, 'transfer_not_pair'
      FROM transactions
     WHERE transfer_id IS NOT NULL
     GROUP BY transfer_id
    HAVING count(*) <> 2 OR count(DISTINCT account_id) <> 2
    UNION ALL
    SELECT a.transfer_id, 'transfer_mismatch'
      FROM transactions a
      JOIN transactions b ON b.transfer_id = a.transfer_id AND b.id > a.id
      JOIN accounts aa ON aa.id = a.account_id
      JOIN accounts ba ON ba.id = b.account_id
     WHERE a.amount = 0 OR b.amount = 0
        OR (a.amount > 0) = (b.amount > 0)
        OR a.date <> b.date
        OR (aa.currency = ba.currency AND a.amount <> -b.amount)
    UNION ALL
    SELECT a.transfer_id, 'transfer_fx'
      FROM transactions a
      JOIN transactions b ON b.transfer_id = a.transfer_id AND b.id <> a.id
      JOIN accounts aa ON aa.id = a.account_id
      JOIN accounts ba ON ba.id = b.account_id
     WHERE a.original_currency IS NOT NULL
       AND (aa.currency = ba.currency
            OR a.original_currency <> ba.currency
            OR a.original_amount <> -b.amount)
    UNION ALL
    SELECT a.transfer_id, 'transfer_category'
      FROM transactions a
      JOIN transactions b ON b.transfer_id = a.transfer_id AND b.id > a.id
      JOIN accounts aa ON aa.id = a.account_id
      JOIN accounts ba ON ba.id = b.account_id
     WHERE aa.on_budget = 1 AND ba.on_budget = 1
       AND (a.category_id IS NOT NULL OR b.category_id IS NOT NULL);
