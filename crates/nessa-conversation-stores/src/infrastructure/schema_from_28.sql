-- Version 29: durable verified project-rule citations and corrections.
CREATE TABLE project_rule_uses (
    use_id TEXT PRIMARY KEY NOT NULL, org_id TEXT NOT NULL, project_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL, turn_number INTEGER NOT NULL CHECK (turn_number >= 0),
    turn_id TEXT NOT NULL, tool_call_id TEXT, rule_id TEXT NOT NULL,
    rule_rev INTEGER NOT NULL CHECK (rule_rev >= 1),
    state TEXT NOT NULL CHECK (state IN ('followed', 'corrected')),
    source TEXT NOT NULL CHECK (source IN ('turn', 'ask_owner', 'helper', 'steer')),
    note TEXT NOT NULL, at_ms INTEGER NOT NULL CHECK (at_ms >= 0)
) STRICT;
CREATE INDEX project_rule_uses_by_conversation ON project_rule_uses (org_id, conversation_id, at_ms ASC, use_id ASC);
CREATE INDEX project_rule_uses_by_project_rule ON project_rule_uses (org_id, project_id, rule_id, at_ms ASC, use_id ASC);
PRAGMA user_version = 29;
