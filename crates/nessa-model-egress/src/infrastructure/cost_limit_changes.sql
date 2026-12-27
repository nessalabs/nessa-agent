CREATE TABLE IF NOT EXISTS cost_limit_changes(
  revision bigint PRIMARY KEY CHECK (revision > 0),
  request_id text NOT NULL UNIQUE CHECK (length(request_id) > 0),
  scope_kind text NOT NULL CHECK (scope_kind IN ('organization', 'team', 'person')),
  scope_id text NOT NULL,
  period_kind text NOT NULL CHECK (period_kind IN ('day', 'month')),
  before_limit_micros bigint CHECK (before_limit_micros IS NULL OR before_limit_micros >= 0),
  before_set_by text CHECK (before_set_by IS NULL OR length(before_set_by) > 0),
  before_set_at_ms bigint CHECK (before_set_at_ms IS NULL OR before_set_at_ms >= 0),
  before_revision bigint CHECK (before_revision IS NULL OR (before_revision > 0 AND before_revision < revision)),
  after_limit_micros bigint CHECK (after_limit_micros IS NULL OR after_limit_micros >= 0),
  changed_by text NOT NULL CHECK (length(changed_by) > 0),
  acting_for text CHECK (acting_for IS NULL OR length(acting_for) > 0),
  changed_at_ms bigint NOT NULL CHECK (changed_at_ms >= 0),
  CHECK (before_limit_micros IS NOT NULL OR after_limit_micros IS NOT NULL),
  CHECK ((before_limit_micros IS NULL) = (before_set_by IS NULL)),
  CHECK ((before_limit_micros IS NULL) = (before_set_at_ms IS NULL)),
  CHECK ((before_limit_micros IS NULL) = (before_revision IS NULL))
);
CREATE INDEX IF NOT EXISTS cost_limit_changes_target
  ON cost_limit_changes(scope_kind, scope_id, period_kind, revision);
