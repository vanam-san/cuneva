-- 0001: Cuneva ledger schema (PROJECT_SHEET §3).
--
-- Conventions
--   * IDs are UUIDv7 text made by the app, so rows keep their identity across devices.
--   * Dates are `YYYY-MM-DD` text; `date(x) = x` rejects impossible dates such as 2026-02-30.
--   * Timestamps are ISO-8601 UTC strings produced by SQLite itself.
--   * Money is INTEGER minor units (paise, cents) in the row's currency, never REAL.
--   * Exchange rates are exact decimal TEXT; the app converts with round half-even.
--   * The schema version is `PRAGMA user_version`; `meta` does not duplicate it.

-- One row describing this data file.
CREATE TABLE meta (
    id                  INTEGER PRIMARY KEY CHECK (id = 1),
    db_id               TEXT NOT NULL CHECK (length(db_id) = 36),
    created_at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    created_on_platform TEXT NOT NULL CHECK (length(created_on_platform) BETWEEN 1 AND 40)
);

-- User preferences as key/value pairs (theme, layout, start page, auto-lock, ...).
CREATE TABLE settings (
    key        TEXT PRIMARY KEY NOT NULL,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

-- ISO 4217 currencies. Exactly one is the base currency (INR by default); the base is always enabled.
CREATE TABLE currencies (
    code     TEXT PRIMARY KEY NOT NULL CHECK (code GLOB '[A-Z][A-Z][A-Z]'),
    name     TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    symbol   TEXT NOT NULL CHECK (length(symbol) BETWEEN 1 AND 8),
    decimals INTEGER NOT NULL CHECK (decimals BETWEEN 0 AND 4),
    enabled  INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
    is_base  INTEGER NOT NULL DEFAULT 0 CHECK (is_base IN (0, 1)),
    CHECK (is_base = 0 OR enabled = 1)
) WITHOUT ROWID;

CREATE UNIQUE INDEX ux_currencies_one_base ON currencies (is_base) WHERE is_base = 1;

-- Manual rates: 1 unit of from_currency = rate units of to_currency, from `date` on.
CREATE TABLE exchange_rates (
    id            TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    from_currency TEXT NOT NULL REFERENCES currencies (code),
    to_currency   TEXT NOT NULL REFERENCES currencies (code),
    date          TEXT NOT NULL CHECK (date(date) = date),
    rate          TEXT NOT NULL CHECK (length(rate) BETWEEN 1 AND 40 AND rate NOT GLOB '*[^0-9.]*'),
    created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    CHECK (from_currency <> to_currency),
    UNIQUE (from_currency, to_currency, date)
);

CREATE TABLE accounts (
    id              TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    name            TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 100),
    type            TEXT NOT NULL CHECK (type IN ('cash', 'checking', 'savings', 'credit_card',
                                                  'loan', 'investment', 'asset', 'other')),
    currency        TEXT NOT NULL REFERENCES currencies (code),
    on_budget       INTEGER NOT NULL DEFAULT 1 CHECK (on_budget IN (0, 1)),
    opening_balance INTEGER NOT NULL DEFAULT 0,
    opening_date    TEXT NOT NULL CHECK (date(opening_date) = opening_date),
    archived        INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    sort_order      INTEGER NOT NULL DEFAULT 0,
    notes           TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 2000),
    created_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE UNIQUE INDEX ux_accounts_name ON accounts (name COLLATE NOCASE);

CREATE TABLE category_groups (
    id         TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    name       TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 100),
    kind       TEXT NOT NULL CHECK (kind IN ('expense', 'income')),
    hidden     INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE UNIQUE INDEX ux_category_groups_name ON category_groups (name COLLATE NOCASE);

CREATE TABLE categories (
    id         TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    group_id   TEXT NOT NULL REFERENCES category_groups (id) ON DELETE RESTRICT,
    name       TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 100),
    hidden     INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE UNIQUE INDEX ux_categories_name ON categories (group_id, name COLLATE NOCASE);

CREATE TABLE payees (
    id                  TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    name                TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 200),
    default_category_id TEXT REFERENCES categories (id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE UNIQUE INDEX ux_payees_name ON payees (name COLLATE NOCASE);

CREATE TABLE tags (
    id         TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    name       TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 60),
    color      TEXT CHECK (color IS NULL OR color GLOB '#[0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f]'),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE UNIQUE INDEX ux_tags_name ON tags (name COLLATE NOCASE);

-- Recurring transaction templates. `frequency` is typed JSON validated by the app;
-- the date maths and posting arrive in Phase 6.
CREATE TABLE schedules (
    id                  TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    name                TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 100),
    account_id          TEXT NOT NULL REFERENCES accounts (id) ON DELETE RESTRICT,
    transfer_account_id TEXT REFERENCES accounts (id) ON DELETE RESTRICT,
    amount              INTEGER NOT NULL,
    payee_id            TEXT REFERENCES payees (id) ON DELETE SET NULL,
    category_id         TEXT REFERENCES categories (id) ON DELETE SET NULL,
    notes               TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 2000),
    frequency           TEXT NOT NULL CHECK (json_valid(frequency)),
    start_date          TEXT NOT NULL CHECK (date(start_date) = start_date),
    end_date            TEXT CHECK (end_date IS NULL OR (date(end_date) = end_date AND end_date >= start_date)),
    next_date           TEXT CHECK (next_date IS NULL OR date(next_date) = next_date),
    auto_post           INTEGER NOT NULL DEFAULT 0 CHECK (auto_post IN (0, 1)),
    active              INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    CHECK (transfer_account_id IS NULL OR transfer_account_id <> account_id)
);

-- CSV / OFX / QIF import history, used for undo by batch (Phase 5).
CREATE TABLE import_batches (
    id         TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    source     TEXT NOT NULL CHECK (source IN ('csv', 'ofx', 'qif')),
    file_name  TEXT NOT NULL DEFAULT '' CHECK (length(file_name) <= 260),
    row_count  INTEGER NOT NULL DEFAULT 0 CHECK (row_count >= 0),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    undone_at  TEXT
);

-- The ledger.
--   * `amount` is signed minor units in the account's currency.
--   * A transfer is two rows sharing `transfer_id` (a UUID naming the pair).
--   * A split is a parent row (`is_parent = 1`, no category) plus child rows (`parent_id`).
--   * Foreign-currency entry keeps the entered amount, its currency and the rate used.
CREATE TABLE transactions (
    id                TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    account_id        TEXT NOT NULL REFERENCES accounts (id) ON DELETE RESTRICT,
    date              TEXT NOT NULL CHECK (date(date) = date),
    amount            INTEGER NOT NULL,
    payee_id          TEXT REFERENCES payees (id) ON DELETE SET NULL,
    category_id       TEXT REFERENCES categories (id) ON DELETE RESTRICT,
    notes             TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 2000),
    cleared           TEXT NOT NULL DEFAULT 'uncleared'
                      CHECK (cleared IN ('uncleared', 'cleared', 'reconciled')),
    transfer_id       TEXT CHECK (transfer_id IS NULL OR length(transfer_id) = 36),
    parent_id         TEXT REFERENCES transactions (id) ON DELETE CASCADE,
    is_parent         INTEGER NOT NULL DEFAULT 0 CHECK (is_parent IN (0, 1)),
    schedule_id       TEXT REFERENCES schedules (id) ON DELETE SET NULL,
    import_batch_id   TEXT REFERENCES import_batches (id) ON DELETE SET NULL,
    original_amount   INTEGER,
    original_currency TEXT REFERENCES currencies (code),
    fx_rate           TEXT CHECK (fx_rate IS NULL OR (length(fx_rate) BETWEEN 1 AND 40
                                                      AND fx_rate NOT GLOB '*[^0-9.]*')),
    created_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    -- Foreign-currency fields come all together or not at all.
    CHECK ((original_amount IS NULL) = (original_currency IS NULL)
           AND (original_currency IS NULL) = (fx_rate IS NULL)),
    -- A split child is never itself a parent, and a split parent carries no category.
    CHECK (parent_id IS NULL OR is_parent = 0),
    CHECK (is_parent = 0 OR category_id IS NULL),
    -- Transfers are never split.
    CHECK (transfer_id IS NULL OR (is_parent = 0 AND parent_id IS NULL))
);

CREATE INDEX idx_transactions_account_date ON transactions (account_id, date);
CREATE INDEX idx_transactions_date ON transactions (date);
CREATE INDEX idx_transactions_category ON transactions (category_id);
CREATE INDEX idx_transactions_payee ON transactions (payee_id);
CREATE INDEX idx_transactions_parent ON transactions (parent_id) WHERE parent_id IS NOT NULL;
CREATE INDEX idx_transactions_transfer ON transactions (transfer_id) WHERE transfer_id IS NOT NULL;
CREATE INDEX idx_transactions_schedule ON transactions (schedule_id) WHERE schedule_id IS NOT NULL;
CREATE INDEX idx_transactions_batch ON transactions (import_batch_id) WHERE import_batch_id IS NOT NULL;

CREATE TABLE transaction_tags (
    transaction_id TEXT NOT NULL REFERENCES transactions (id) ON DELETE CASCADE,
    tag_id         TEXT NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (transaction_id, tag_id)
) WITHOUT ROWID;

CREATE INDEX idx_transaction_tags_tag ON transaction_tags (tag_id);

-- Envelope budget: the amount assigned to a category in a month, in the base currency.
CREATE TABLE budget_months (
    month       TEXT NOT NULL CHECK (date(month || '-01') = month || '-01'),
    category_id TEXT NOT NULL REFERENCES categories (id) ON DELETE CASCADE,
    assigned    INTEGER NOT NULL DEFAULT 0,
    rollover    INTEGER NOT NULL DEFAULT 1 CHECK (rollover IN (0, 1)),
    updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (month, category_id)
) WITHOUT ROWID;

-- Ordered auto-categorization rules. Conditions and actions are typed JSON validated by the app.
CREATE TABLE rules (
    id         TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    name       TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 100),
    position   INTEGER NOT NULL,
    enabled    INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    match_mode TEXT NOT NULL DEFAULT 'all' CHECK (match_mode IN ('all', 'any')),
    conditions TEXT NOT NULL CHECK (json_valid(conditions) AND json_type(conditions) = 'array'),
    actions    TEXT NOT NULL CHECK (json_valid(actions) AND json_type(actions) = 'array'),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX idx_rules_position ON rules (position);

-- Notable actions: restore, import, bulk edit, password change.
CREATE TABLE audit_log (
    id         TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    action     TEXT NOT NULL CHECK (length(action) BETWEEN 1 AND 60),
    detail     TEXT NOT NULL DEFAULT '' CHECK (length(detail) <= 2000),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX idx_audit_log_created ON audit_log (created_at DESC);

-- ---------------------------------------------------------------------------------------------
-- Ledger integrity (enforced by the database, so a bug or a malformed restored file cannot
-- save an unbalanced ledger).
--
-- Row triggers fire one row at a time, so a split or a transfer is briefly incomplete while it
-- is written. Writers therefore *open* the group first (insert its id into `ledger_edits`),
-- write the rows, then *close* it (delete the id). Closing runs the checks below and aborts if
-- the group is unbalanced. Rows of a split or transfer cannot change while their group is
-- closed. `ledger_edits` is empty whenever no write is in progress; a file where it is not
-- empty is invalid.

CREATE TABLE ledger_edits (
    group_id TEXT PRIMARY KEY NOT NULL
) WITHOUT ROWID;

-- Every problem with a split or transfer, one row per (group, problem).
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
    SELECT a.transfer_id, 'transfer_category'
      FROM transactions a
      JOIN transactions b ON b.transfer_id = a.transfer_id AND b.id > a.id
      JOIN accounts aa ON aa.id = a.account_id
      JOIN accounts ba ON ba.id = b.account_id
     WHERE aa.on_budget = 1 AND ba.on_budget = 1
       AND (a.category_id IS NOT NULL OR b.category_id IS NOT NULL);

CREATE TRIGGER trg_transactions_insert_grouped
BEFORE INSERT ON transactions
WHEN NEW.transfer_id IS NOT NULL OR NEW.parent_id IS NOT NULL OR NEW.is_parent = 1
BEGIN
    SELECT RAISE(ABORT, 'ledger: open the split or transfer before writing it')
     WHERE NOT EXISTS (SELECT 1 FROM ledger_edits
                        WHERE group_id = coalesce(NEW.transfer_id, NEW.parent_id, NEW.id));
END;

CREATE TRIGGER trg_transactions_update_grouped
BEFORE UPDATE ON transactions
WHEN OLD.transfer_id IS NOT NULL OR OLD.parent_id IS NOT NULL OR OLD.is_parent = 1
  OR NEW.transfer_id IS NOT NULL OR NEW.parent_id IS NOT NULL OR NEW.is_parent = 1
BEGIN
    SELECT RAISE(ABORT, 'ledger: open the split or transfer before changing it')
     WHERE (coalesce(OLD.transfer_id, OLD.parent_id, CASE WHEN OLD.is_parent = 1 THEN OLD.id END) IS NOT NULL
            AND NOT EXISTS (SELECT 1 FROM ledger_edits
                             WHERE group_id = coalesce(OLD.transfer_id, OLD.parent_id, OLD.id)))
        OR (coalesce(NEW.transfer_id, NEW.parent_id, CASE WHEN NEW.is_parent = 1 THEN NEW.id END) IS NOT NULL
            AND NOT EXISTS (SELECT 1 FROM ledger_edits
                             WHERE group_id = coalesce(NEW.transfer_id, NEW.parent_id, NEW.id)));
END;

CREATE TRIGGER trg_transactions_delete_grouped
BEFORE DELETE ON transactions
WHEN OLD.transfer_id IS NOT NULL OR OLD.parent_id IS NOT NULL OR OLD.is_parent = 1
BEGIN
    SELECT RAISE(ABORT, 'ledger: open the split or transfer before deleting it')
     WHERE NOT EXISTS (SELECT 1 FROM ledger_edits
                        WHERE group_id = coalesce(OLD.transfer_id, OLD.parent_id, OLD.id));
END;

-- Closing a group checks it.
CREATE TRIGGER trg_ledger_edits_close
BEFORE DELETE ON ledger_edits
BEGIN
    SELECT RAISE(ABORT, 'ledger: the split or transfer does not balance')
     WHERE EXISTS (SELECT 1 FROM ledger_violations WHERE group_id = OLD.group_id);
END;

-- Moving an account on budget must not leave a categorized transfer between two on-budget accounts.
CREATE TRIGGER trg_accounts_on_budget
AFTER UPDATE OF on_budget ON accounts
WHEN NEW.on_budget = 1 AND OLD.on_budget = 0
BEGIN
    SELECT RAISE(ABORT, 'ledger: a transfer between on-budget accounts cannot have a category')
     WHERE EXISTS (SELECT 1 FROM ledger_violations WHERE problem = 'transfer_category');
END;

-- An account's currency is fixed once it has transactions.
CREATE TRIGGER trg_accounts_currency
BEFORE UPDATE OF currency ON accounts
WHEN NEW.currency <> OLD.currency
BEGIN
    SELECT RAISE(ABORT, 'ledger: an account with transactions cannot change currency')
     WHERE EXISTS (SELECT 1 FROM transactions WHERE account_id = OLD.id);
END;

-- The base currency cannot be switched off.
CREATE TRIGGER trg_currencies_base_enabled
BEFORE UPDATE OF enabled ON currencies
WHEN NEW.enabled = 0 AND OLD.is_base = 1
BEGIN
    SELECT RAISE(ABORT, 'currency: the base currency cannot be disabled');
END;

-- ---------------------------------------------------------------------------------------------
-- ISO 4217 currencies in circulation (minor units from the ISO list). Fund codes, precious
-- metals and withdrawn codes are left out; later migrations can add codes.

INSERT INTO currencies (code, name, symbol, decimals) VALUES
    ('AED', 'UAE Dirham', 'د.إ', 2),
    ('AFN', 'Afghani', '؋', 2),
    ('ALL', 'Lek', 'L', 2),
    ('AMD', 'Armenian Dram', '֏', 2),
    ('AOA', 'Kwanza', 'Kz', 2),
    ('ARS', 'Argentine Peso', '$', 2),
    ('AUD', 'Australian Dollar', 'A$', 2),
    ('AWG', 'Aruban Florin', 'ƒ', 2),
    ('AZN', 'Azerbaijan Manat', '₼', 2),
    ('BAM', 'Convertible Mark', 'KM', 2),
    ('BBD', 'Barbados Dollar', '$', 2),
    ('BDT', 'Taka', '৳', 2),
    ('BGN', 'Bulgarian Lev', 'лв', 2),
    ('BHD', 'Bahraini Dinar', 'BD', 3),
    ('BIF', 'Burundi Franc', 'FBu', 0),
    ('BMD', 'Bermudian Dollar', '$', 2),
    ('BND', 'Brunei Dollar', '$', 2),
    ('BOB', 'Boliviano', 'Bs', 2),
    ('BRL', 'Brazilian Real', 'R$', 2),
    ('BSD', 'Bahamian Dollar', '$', 2),
    ('BTN', 'Ngultrum', 'Nu.', 2),
    ('BWP', 'Pula', 'P', 2),
    ('BYN', 'Belarusian Ruble', 'Br', 2),
    ('BZD', 'Belize Dollar', '$', 2),
    ('CAD', 'Canadian Dollar', 'C$', 2),
    ('CDF', 'Congolese Franc', 'FC', 2),
    ('CHF', 'Swiss Franc', 'CHF', 2),
    ('CLP', 'Chilean Peso', '$', 0),
    ('CNY', 'Yuan Renminbi', '¥', 2),
    ('COP', 'Colombian Peso', '$', 2),
    ('CRC', 'Costa Rican Colon', '₡', 2),
    ('CUP', 'Cuban Peso', '$', 2),
    ('CVE', 'Cabo Verde Escudo', 'Esc', 2),
    ('CZK', 'Czech Koruna', 'Kč', 2),
    ('DJF', 'Djibouti Franc', 'Fdj', 0),
    ('DKK', 'Danish Krone', 'kr', 2),
    ('DOP', 'Dominican Peso', 'RD$', 2),
    ('DZD', 'Algerian Dinar', 'DA', 2),
    ('EGP', 'Egyptian Pound', 'E£', 2),
    ('ERN', 'Nakfa', 'Nfk', 2),
    ('ETB', 'Ethiopian Birr', 'Br', 2),
    ('EUR', 'Euro', '€', 2),
    ('FJD', 'Fiji Dollar', '$', 2),
    ('FKP', 'Falkland Islands Pound', '£', 2),
    ('GBP', 'Pound Sterling', '£', 2),
    ('GEL', 'Lari', '₾', 2),
    ('GHS', 'Ghana Cedi', 'GH₵', 2),
    ('GIP', 'Gibraltar Pound', '£', 2),
    ('GMD', 'Dalasi', 'D', 2),
    ('GNF', 'Guinean Franc', 'FG', 0),
    ('GTQ', 'Quetzal', 'Q', 2),
    ('GYD', 'Guyana Dollar', '$', 2),
    ('HKD', 'Hong Kong Dollar', 'HK$', 2),
    ('HNL', 'Lempira', 'L', 2),
    ('HTG', 'Gourde', 'G', 2),
    ('HUF', 'Forint', 'Ft', 2),
    ('IDR', 'Rupiah', 'Rp', 2),
    ('ILS', 'New Israeli Sheqel', '₪', 2),
    ('INR', 'Indian Rupee', '₹', 2),
    ('IQD', 'Iraqi Dinar', 'ID', 3),
    ('IRR', 'Iranian Rial', '﷼', 2),
    ('ISK', 'Iceland Krona', 'kr', 0),
    ('JMD', 'Jamaican Dollar', 'J$', 2),
    ('JOD', 'Jordanian Dinar', 'JD', 3),
    ('JPY', 'Yen', '¥', 0),
    ('KES', 'Kenyan Shilling', 'KSh', 2),
    ('KGS', 'Som', 'сом', 2),
    ('KHR', 'Riel', '៛', 2),
    ('KMF', 'Comorian Franc', 'CF', 0),
    ('KPW', 'North Korean Won', '₩', 2),
    ('KRW', 'Won', '₩', 0),
    ('KWD', 'Kuwaiti Dinar', 'KD', 3),
    ('KYD', 'Cayman Islands Dollar', '$', 2),
    ('KZT', 'Tenge', '₸', 2),
    ('LAK', 'Lao Kip', '₭', 2),
    ('LBP', 'Lebanese Pound', 'LL', 2),
    ('LKR', 'Sri Lanka Rupee', 'Rs', 2),
    ('LRD', 'Liberian Dollar', '$', 2),
    ('LSL', 'Loti', 'L', 2),
    ('LYD', 'Libyan Dinar', 'LD', 3),
    ('MAD', 'Moroccan Dirham', 'DH', 2),
    ('MDL', 'Moldovan Leu', 'L', 2),
    ('MGA', 'Malagasy Ariary', 'Ar', 2),
    ('MKD', 'Denar', 'ден', 2),
    ('MMK', 'Kyat', 'K', 2),
    ('MNT', 'Tugrik', '₮', 2),
    ('MOP', 'Pataca', 'MOP$', 2),
    ('MRU', 'Ouguiya', 'UM', 2),
    ('MUR', 'Mauritius Rupee', 'Rs', 2),
    ('MVR', 'Rufiyaa', 'Rf', 2),
    ('MWK', 'Malawi Kwacha', 'MK', 2),
    ('MXN', 'Mexican Peso', '$', 2),
    ('MYR', 'Malaysian Ringgit', 'RM', 2),
    ('MZN', 'Mozambique Metical', 'MT', 2),
    ('NAD', 'Namibia Dollar', '$', 2),
    ('NGN', 'Naira', '₦', 2),
    ('NIO', 'Cordoba Oro', 'C$', 2),
    ('NOK', 'Norwegian Krone', 'kr', 2),
    ('NPR', 'Nepalese Rupee', 'Rs', 2),
    ('NZD', 'New Zealand Dollar', 'NZ$', 2),
    ('OMR', 'Rial Omani', 'RO', 3),
    ('PAB', 'Balboa', 'B/.', 2),
    ('PEN', 'Sol', 'S/', 2),
    ('PGK', 'Kina', 'K', 2),
    ('PHP', 'Philippine Peso', '₱', 2),
    ('PKR', 'Pakistan Rupee', 'Rs', 2),
    ('PLN', 'Zloty', 'zł', 2),
    ('PYG', 'Guarani', '₲', 0),
    ('QAR', 'Qatari Rial', 'QR', 2),
    ('RON', 'Romanian Leu', 'lei', 2),
    ('RSD', 'Serbian Dinar', 'din', 2),
    ('RUB', 'Russian Ruble', '₽', 2),
    ('RWF', 'Rwanda Franc', 'FRw', 0),
    ('SAR', 'Saudi Riyal', 'SR', 2),
    ('SBD', 'Solomon Islands Dollar', '$', 2),
    ('SCR', 'Seychelles Rupee', 'SR', 2),
    ('SDG', 'Sudanese Pound', 'LS', 2),
    ('SEK', 'Swedish Krona', 'kr', 2),
    ('SGD', 'Singapore Dollar', 'S$', 2),
    ('SHP', 'Saint Helena Pound', '£', 2),
    ('SLE', 'Leone', 'Le', 2),
    ('SOS', 'Somali Shilling', 'Sh', 2),
    ('SRD', 'Surinam Dollar', '$', 2),
    ('SSP', 'South Sudanese Pound', '£', 2),
    ('STN', 'Dobra', 'Db', 2),
    ('SVC', 'El Salvador Colon', '₡', 2),
    ('SYP', 'Syrian Pound', 'LS', 2),
    ('SZL', 'Lilangeni', 'L', 2),
    ('THB', 'Baht', '฿', 2),
    ('TJS', 'Somoni', 'SM', 2),
    ('TMT', 'Turkmenistan New Manat', 'm', 2),
    ('TND', 'Tunisian Dinar', 'DT', 3),
    ('TOP', 'Pa''anga', 'T$', 2),
    ('TRY', 'Turkish Lira', '₺', 2),
    ('TTD', 'Trinidad and Tobago Dollar', 'TT$', 2),
    ('TWD', 'New Taiwan Dollar', 'NT$', 2),
    ('TZS', 'Tanzanian Shilling', 'TSh', 2),
    ('UAH', 'Hryvnia', '₴', 2),
    ('UGX', 'Uganda Shilling', 'USh', 0),
    ('USD', 'US Dollar', '$', 2),
    ('UYU', 'Peso Uruguayo', '$U', 2),
    ('UZS', 'Uzbekistan Sum', 'soʻm', 2),
    ('VES', 'Bolívar Soberano', 'Bs.S', 2),
    ('VND', 'Dong', '₫', 0),
    ('VUV', 'Vatu', 'VT', 0),
    ('WST', 'Tala', 'WS$', 2),
    ('XAF', 'CFA Franc BEAC', 'FCFA', 0),
    ('XCD', 'East Caribbean Dollar', 'EC$', 2),
    ('XCG', 'Caribbean Guilder', 'Cg', 2),
    ('XOF', 'CFA Franc BCEAO', 'CFA', 0),
    ('XPF', 'CFP Franc', 'F', 0),
    ('YER', 'Yemeni Rial', '﷼', 2),
    ('ZAR', 'Rand', 'R', 2),
    ('ZMW', 'Zambian Kwacha', 'ZK', 2),
    ('ZWG', 'Zimbabwe Gold', 'ZiG', 2);

UPDATE currencies SET enabled = 1, is_base = 1 WHERE code = 'INR';
