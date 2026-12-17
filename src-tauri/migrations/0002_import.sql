-- Cuneva schema 2 (Phase 5): statement import.
--
-- * `transactions.import_ref`: the bank's own id for an imported row (OFX FITID, CAMT entry
--   reference, MT940 bank reference or a mapped CSV column) or, when the file has none, a
--   content hash. Importing the same row twice is then recognised as a duplicate.
-- * `import_mappings`: the CSV column mapping last used for each account.
-- * `import_batches.source` also accepts CAMT.053 and MT940 statements. SQLite cannot change a
--   CHECK constraint in place, so the table is rebuilt (the documented 12-step procedure). The
--   runner applies this migration with foreign keys switched off and runs
--   `PRAGMA foreign_key_check` before it commits, so the links from `transactions` survive.
-- * The register sorts newest first by (date, id). The date indexes gain `id` so a page is read
--   straight from the index, without sorting rows that share a date.

ALTER TABLE transactions ADD COLUMN import_ref TEXT
    CHECK (import_ref IS NULL OR length(import_ref) BETWEEN 1 AND 200);

CREATE INDEX idx_transactions_import_ref ON transactions (account_id, import_ref)
    WHERE import_ref IS NOT NULL;

DROP INDEX idx_transactions_date;
DROP INDEX idx_transactions_account_date;
CREATE INDEX idx_transactions_date ON transactions (date, id);
CREATE INDEX idx_transactions_account_date ON transactions (account_id, date, id);

CREATE TABLE import_batches_new (
    id         TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    source     TEXT NOT NULL CHECK (source IN ('csv', 'ofx', 'qif', 'camt053', 'mt940')),
    file_name  TEXT NOT NULL DEFAULT '' CHECK (length(file_name) <= 260),
    row_count  INTEGER NOT NULL DEFAULT 0 CHECK (row_count >= 0),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    undone_at  TEXT
);
INSERT INTO import_batches_new (id, account_id, source, file_name, row_count, created_at, undone_at)
    SELECT id, account_id, source, file_name, row_count, created_at, undone_at FROM import_batches;
DROP TABLE import_batches;
ALTER TABLE import_batches_new RENAME TO import_batches;
CREATE INDEX idx_import_batches_account ON import_batches (account_id, created_at DESC);

CREATE TABLE import_mappings (
    account_id TEXT PRIMARY KEY NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    mapping    TEXT NOT NULL CHECK (json_valid(mapping) AND length(mapping) <= 10000),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) WITHOUT ROWID;
