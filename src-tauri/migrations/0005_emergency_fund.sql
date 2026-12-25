-- Cuneva schema 5: the "emergency fund / runway" account type (PROJECT_SHEET D30).
--
-- Money set aside for emergencies is never part of the budget, so an account of this type must
-- have `on_budget = 0`. SQLite cannot change a CHECK constraint in place, so `accounts` is rebuilt
-- (the documented 12-step procedure). The runner applies this migration with foreign keys
-- switched off and runs `PRAGMA foreign_key_check` before it commits, so every link survives.
-- `ledger_violations` reads `accounts`, and a trigger reads the view: both are dropped first and
-- put back exactly as they were, as are the index and the triggers on `accounts`.

DROP TRIGGER trg_ledger_edits_close;
DROP VIEW ledger_violations;

CREATE TABLE accounts_new (
    id              TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    name            TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 100),
    type            TEXT NOT NULL CHECK (type IN ('cash', 'checking', 'savings', 'emergency_fund',
                                                  'credit_card', 'loan', 'investment', 'asset', 'other')),
    currency        TEXT NOT NULL REFERENCES currencies (code),
    on_budget       INTEGER NOT NULL DEFAULT 1 CHECK (on_budget IN (0, 1)),
    opening_balance INTEGER NOT NULL DEFAULT 0,
    opening_date    TEXT NOT NULL CHECK (date(opening_date) = opening_date),
    archived        INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    sort_order      INTEGER NOT NULL DEFAULT 0,
    notes           TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 2000),
    created_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    CHECK (type <> 'emergency_fund' OR on_budget = 0)
);
INSERT INTO accounts_new (id, name, type, currency, on_budget, opening_balance, opening_date,
                          archived, sort_order, notes, created_at, updated_at)
    SELECT id, name, type, currency, on_budget, opening_balance, opening_date,
           archived, sort_order, notes, created_at, updated_at FROM accounts;
DROP TABLE accounts;
ALTER TABLE accounts_new RENAME TO accounts;

CREATE UNIQUE INDEX ux_accounts_name ON accounts (name COLLATE NOCASE);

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

CREATE TRIGGER trg_ledger_edits_close
BEFORE DELETE ON ledger_edits
BEGIN
    SELECT RAISE(ABORT, 'ledger: the split or transfer does not balance')
     WHERE EXISTS (SELECT 1 FROM ledger_violations WHERE group_id = OLD.group_id);
END;

CREATE TRIGGER trg_accounts_on_budget
AFTER UPDATE OF on_budget ON accounts
WHEN NEW.on_budget = 1 AND OLD.on_budget = 0
BEGIN
    SELECT RAISE(ABORT, 'ledger: a transfer between on-budget accounts cannot have a category')
     WHERE EXISTS (SELECT 1 FROM ledger_violations WHERE problem = 'transfer_category');
END;

CREATE TRIGGER trg_accounts_currency
BEFORE UPDATE OF currency ON accounts
WHEN NEW.currency <> OLD.currency
BEGIN
    SELECT RAISE(ABORT, 'ledger: an account with transactions cannot change currency')
     WHERE EXISTS (SELECT 1 FROM transactions WHERE account_id = OLD.id);
END;
