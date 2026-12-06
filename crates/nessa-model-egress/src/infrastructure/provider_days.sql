CREATE TABLE IF NOT EXISTS provider_days(
  organization_id text NOT NULL, payer_kind text NOT NULL, payer_id text NOT NULL, provider text NOT NULL, day text NOT NULL,
  provider_micros bigint NOT NULL CHECK (provider_micros >= 0), ledger_micros bigint NOT NULL CHECK (ledger_micros >= 0),
  unattributed_micros bigint NOT NULL CHECK (unattributed_micros >= 0),
  carried_micros bigint NOT NULL CHECK (carried_micros >= 0 AND carried_micros <= ledger_micros), checked_at_ms bigint NOT NULL,
  PRIMARY KEY (organization_id, payer_kind, payer_id, provider, day));
CREATE TABLE IF NOT EXISTS provider_day_starts(
  organization_id text NOT NULL, payer_kind text NOT NULL, payer_id text NOT NULL, provider text NOT NULL, first_day text NOT NULL,
  PRIMARY KEY (organization_id, payer_kind, payer_id, provider));
