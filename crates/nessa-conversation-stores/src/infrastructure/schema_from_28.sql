CREATE TABLE conversation_steers (
    steer_id TEXT PRIMARY KEY NOT NULL,
    org_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL,
    chat_title TEXT NOT NULL,
    turn_id TEXT NOT NULL,
    turn_number INTEGER NOT NULL CHECK (turn_number >= 0),
    kind TEXT NOT NULL CHECK (kind IN ('steered', 'stopped', 'refused', 'other_answer', 'changed_plan', 'undone')),
    origin_kind TEXT NOT NULL CHECK (origin_kind IN ('person', 'grant', 'agent', 'workflow', 'event', 'decision_helper', 'auto_pick', 'app', 'plugin', 'nudge', 'internal')),
    origin_detail TEXT,
    words TEXT,
    before_text TEXT NOT NULL,
    target_text TEXT,
    after_text TEXT,
    at_ms INTEGER NOT NULL CHECK (at_ms >= 0),
    sent_at_ms INTEGER CHECK (sent_at_ms IS NULL OR sent_at_ms >= 0),
    evaluated_at_ms INTEGER CHECK (evaluated_at_ms IS NULL OR evaluated_at_ms >= 0)
) STRICT;
CREATE INDEX conversation_steers_by_owner
    ON conversation_steers (org_id, owner_id, at_ms DESC, steer_id DESC);
CREATE INDEX conversation_steers_by_project
    ON conversation_steers (org_id, project_id, at_ms DESC, steer_id DESC);
CREATE INDEX conversation_steers_by_conversation
    ON conversation_steers (conversation_id, at_ms DESC, steer_id DESC);

CREATE TABLE steer_send_requests (
    request_id TEXT NOT NULL,
    org_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    started_conversation_id TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0),
    PRIMARY KEY (org_id, owner_id, request_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE project_rule_uses (
    use_id TEXT PRIMARY KEY NOT NULL,
    org_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL,
    turn_number INTEGER NOT NULL CHECK (turn_number >= 0),
    turn_id TEXT NOT NULL,
    tool_call_id TEXT,
    rule_id TEXT NOT NULL,
    rule_rev INTEGER NOT NULL CHECK (rule_rev >= 1),
    state TEXT NOT NULL CHECK (state IN ('followed', 'corrected')),
    source TEXT NOT NULL CHECK (source IN ('turn', 'ask_owner', 'helper', 'steer')),
    note TEXT NOT NULL,
    at_ms INTEGER NOT NULL CHECK (at_ms >= 0)
) STRICT;
CREATE INDEX project_rule_uses_by_conversation
    ON project_rule_uses (conversation_id, rule_id, at_ms ASC);
CREATE INDEX project_rule_uses_by_project_rule
    ON project_rule_uses (org_id, project_id, rule_id);

PRAGMA user_version = 29;
