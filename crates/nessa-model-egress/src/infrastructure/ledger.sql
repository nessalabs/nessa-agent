CREATE TABLE model_usage(
  request_id text PRIMARY KEY,
  seq bigint NOT NULL UNIQUE,
  store_incarnation text NOT NULL, conversation_id text NOT NULL, turn_id text NOT NULL, run_epoch bigint NOT NULL,
  provider_request_id text,
  organization_id text NOT NULL, owning_group_id text NOT NULL,
  initiator_id text NOT NULL, origin_kind text NOT NULL,
  payer_kind text NOT NULL, payer_id text NOT NULL, payer_fallback boolean NOT NULL,
  provider text NOT NULL, model text NOT NULL,
  uncached_input bigint, output bigint, reasoning bigint, cache_read bigint,
  cache_write_5m bigint, cache_write_30m bigint, cache_write_1h bigint, cache_write_12h bigint,
  unsplit_input bigint, unsplit_ceiling text CHECK (unsplit_ceiling IN ('uncached','cache_write_5m','cache_write_30m','cache_write_1h','cache_write_12h')),
  server_tool_uses bigint,
  cost_micros bigint NOT NULL CHECK (cost_micros >= 0), reserved_micros bigint NOT NULL CHECK (reserved_micros >= 0), price_version text NOT NULL,
  outcome text NOT NULL CHECK (outcome IN ('settled','forfeit','refused_budget','refused_key_removed','provider_refused')),
  admitted_at_ms bigint NOT NULL, settled_at_ms bigint);
CREATE INDEX model_usage_organization ON model_usage(organization_id, admitted_at_ms);
CREATE INDEX model_usage_group ON model_usage(owning_group_id, admitted_at_ms);
CREATE INDEX model_usage_initiator ON model_usage(initiator_id, admitted_at_ms);
CREATE INDEX model_usage_payer ON model_usage(payer_kind, payer_id, admitted_at_ms);
CREATE INDEX model_usage_turn ON model_usage(store_incarnation, conversation_id, turn_id);
CREATE TABLE egress_holder(singleton boolean PRIMARY KEY CHECK (singleton), holder text NOT NULL, until_ms bigint NOT NULL);
INSERT INTO egress_holder(singleton, holder, until_ms) VALUES (true, '', 0);
CREATE TABLE ledger_sequence(singleton boolean PRIMARY KEY CHECK (singleton), seq bigint NOT NULL);
INSERT INTO ledger_sequence(singleton, seq) VALUES (true, 0);
CREATE TABLE cost_limits(
  scope_kind text NOT NULL, scope_id text NOT NULL, period_kind text NOT NULL,
  limit_micros bigint NOT NULL CHECK (limit_micros >= 0), set_by text NOT NULL, set_at_ms bigint NOT NULL,
  revision bigint NOT NULL,
  PRIMARY KEY (scope_kind, scope_id, period_kind));
CREATE TABLE limits_revision(singleton boolean PRIMARY KEY CHECK (singleton), revision bigint NOT NULL);
INSERT INTO limits_revision(singleton, revision) VALUES (true, 0);
CREATE TABLE limit_requests(request_id text PRIMARY KEY, revision bigint NOT NULL, command text NOT NULL);
CREATE TABLE budget_accounts(
  scope_kind text NOT NULL, scope_id text NOT NULL, period_kind text NOT NULL, period_start bigint NOT NULL,
  settled_micros bigint NOT NULL, reserved_micros bigint NOT NULL CHECK (reserved_micros >= 0), version bigint NOT NULL,
  PRIMARY KEY (scope_kind, scope_id, period_kind, period_start));
CREATE TABLE budget_permits(
  request_id text PRIMARY KEY, seq bigint NOT NULL UNIQUE, accounts text NOT NULL, reserved_micros bigint NOT NULL,
  admitted_at_ms bigint NOT NULL, holder text NOT NULL, claim text NOT NULL);
CREATE TABLE budget_refusals(
  store_incarnation text NOT NULL, conversation_id text NOT NULL, turn_id text NOT NULL,
  scope_kind text NOT NULL, scope_id text NOT NULL, period_kind text NOT NULL, period_end_ms bigint NOT NULL, at_ms bigint NOT NULL,
  PRIMARY KEY (store_incarnation, conversation_id, turn_id));
CREATE TABLE turn_revocations(
  store_incarnation text NOT NULL, conversation_id text NOT NULL, turn_id text NOT NULL, run_epoch bigint NOT NULL, at_ms bigint NOT NULL,
  PRIMARY KEY (store_incarnation, conversation_id, turn_id, run_epoch));
CREATE TABLE provider_days(
  organization_id text NOT NULL, payer_kind text NOT NULL, payer_id text NOT NULL, provider text NOT NULL, day text NOT NULL,
  provider_micros bigint NOT NULL CHECK (provider_micros >= 0), ledger_micros bigint NOT NULL CHECK (ledger_micros >= 0),
  unattributed_micros bigint NOT NULL CHECK (unattributed_micros >= 0),
  carried_micros bigint NOT NULL CHECK (carried_micros >= 0 AND carried_micros <= ledger_micros), checked_at_ms bigint NOT NULL,
  PRIMARY KEY (organization_id, payer_kind, payer_id, provider, day));
