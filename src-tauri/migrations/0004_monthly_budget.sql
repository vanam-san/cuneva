-- Cuneva schema 4: an optional overall monthly budget (PROJECT_SHEET D27).
--
-- One amount, in minor units of the base currency, applies from `from_month` until a later row
-- changes it. An amount of 0 turns the monthly budget off from that month. Each month's money is
-- the amount plus what was left the month before; an overspend is not carried. The maths is in
-- `services::budget::monthly`; nothing here depends on the envelope budget (`budget_months`).

CREATE TABLE monthly_budget (
    from_month TEXT PRIMARY KEY NOT NULL CHECK (date(from_month || '-01') = from_month || '-01'),
    amount     INTEGER NOT NULL CHECK (amount >= 0),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) WITHOUT ROWID;
