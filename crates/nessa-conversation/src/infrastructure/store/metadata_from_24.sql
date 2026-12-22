ALTER TABLE conversations ADD COLUMN
    role TEXT NOT NULL DEFAULT 'standard' CHECK (role IN ('standard', 'decision_helper'));

CREATE TABLE owner_decisions_next (
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    ask_id TEXT NOT NULL,
    organization_id TEXT NOT NULL DEFAULT '',
    project_id TEXT NOT NULL DEFAULT 'default',
    asked_of TEXT,
    asked_at_ms INTEGER NOT NULL,
    shown_at_ms INTEGER CHECK (shown_at_ms IS NULL OR shown_at_ms >= 0),
    ask TEXT NOT NULL CHECK (length(CAST(ask AS BLOB)) BETWEEN 2 AND 8192),
    outcome TEXT CHECK (outcome IS NULL OR length(CAST(outcome AS BLOB)) BETWEEN 2 AND 8192),
    settled_by_principal TEXT,
    settled_at_ms INTEGER CHECK (settled_at_ms IS NULL OR settled_at_ms >= 0),
    reason TEXT CHECK (reason IS NULL OR length(CAST(reason AS BLOB)) BETWEEN 1 AND 1024),
    explained_at_ms INTEGER CHECK (explained_at_ms IS NULL OR explained_at_ms >= 0),
    changes_json TEXT NOT NULL DEFAULT '[]',
    prediction_json TEXT,
    answer_attempt TEXT,
    auto_pick_paused_at_ms INTEGER CHECK (auto_pick_paused_at_ms IS NULL OR auto_pick_paused_at_ms >= 0),
    call_pause_ended_at_ms INTEGER CHECK (call_pause_ended_at_ms IS NULL OR call_pause_ended_at_ms >= 0),
    screening_deadline_ms INTEGER CHECK (screening_deadline_ms IS NULL OR screening_deadline_ms >= 0),
    screening_stakes TEXT CHECK (screening_stakes IS NULL OR screening_stakes IN ('low', 'medium', 'high')),
    screening_why_you TEXT CHECK (screening_why_you IS NULL OR length(CAST(screening_why_you AS BLOB)) <= 160),
    screening_note TEXT CHECK (screening_note IS NULL OR length(CAST(screening_note AS BLOB)) <= 240),
    surface_cause TEXT CHECK (surface_cause IS NULL OR surface_cause IN ('verdict', 'timeout', 'helper_off', 'turn_ended', 'dispatch_failed')),
    reopened_ask_id TEXT,
    reopened_by TEXT,
    reopened_at_ms INTEGER CHECK (reopened_at_ms IS NULL OR reopened_at_ms >= 0),
    learn_closed_at_ms INTEGER CHECK (learn_closed_at_ms IS NULL OR learn_closed_at_ms >= 0),
    reason_closed_at_ms INTEGER CHECK (reason_closed_at_ms IS NULL OR reason_closed_at_ms >= 0),
    CHECK ((reopened_ask_id IS NULL) = (reopened_by IS NULL) AND (reopened_ask_id IS NULL) = (reopened_at_ms IS NULL)),
    PRIMARY KEY (conversation_id, ask_id)
) STRICT;
INSERT INTO owner_decisions_next (
    rowid,
    conversation_id, ask_id, organization_id, project_id, asked_of, asked_at_ms,
    shown_at_ms, ask, outcome, settled_by_principal, settled_at_ms, reason, explained_at_ms,
    changes_json, prediction_json, answer_attempt, auto_pick_paused_at_ms,
    call_pause_ended_at_ms,
    learn_closed_at_ms, reason_closed_at_ms
)
SELECT
    rowid,
    conversation_id, ask_id, organization_id, project_id, asked_of, asked_at_ms,
    shown_at_ms, ask, outcome, settled_by_principal, settled_at_ms, reason, explained_at_ms,
    changes_json, prediction_json, answer_attempt, auto_pick_paused_at_ms,
    call_pause_ended_at_ms,
    CASE WHEN outcome IS NOT NULL THEN coalesce(settled_at_ms, max(asked_at_ms, 0)) END,
    CASE WHEN reason IS NOT NULL THEN coalesce(explained_at_ms, max(asked_at_ms, 0)) END
FROM owner_decisions;
DROP TABLE owner_decisions;
ALTER TABLE owner_decisions_next RENAME TO owner_decisions;
CREATE INDEX owner_decisions_by_ask ON owner_decisions (ask_id);
CREATE INDEX owner_decisions_project_log ON owner_decisions (organization_id, asked_of, project_id);
CREATE INDEX owner_decisions_screening_due ON owner_decisions (screening_deadline_ms)
    WHERE shown_at_ms IS NULL AND outcome IS NULL AND screening_deadline_ms IS NOT NULL;
CREATE INDEX owner_decisions_learn_owed ON owner_decisions (settled_at_ms)
    WHERE outcome IS NOT NULL AND learn_closed_at_ms IS NULL;
CREATE INDEX owner_decisions_reason_owed ON owner_decisions (explained_at_ms)
    WHERE reason IS NOT NULL AND reason_closed_at_ms IS NULL;

ALTER TABLE helper_settings ADD COLUMN screen INTEGER NOT NULL DEFAULT 1 CHECK (screen IN (0, 1));
ALTER TABLE helper_settings ADD COLUMN send_back INTEGER NOT NULL DEFAULT 0 CHECK (send_back IN (0, 1));
ALTER TABLE helper_settings ADD COLUMN answer INTEGER NOT NULL DEFAULT 0 CHECK (answer IN (0, 1));
ALTER TABLE helper_settings ADD COLUMN agent TEXT CHECK (agent IS NULL OR (length(agent) > 0 AND length(CAST(agent AS BLOB)) <= 64));
ALTER TABLE helper_settings ADD COLUMN model TEXT CHECK (model IS NULL OR (length(model) > 0 AND length(CAST(model AS BLOB)) <= 128));

CREATE TABLE channel_helpers (
    organization_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL UNIQUE REFERENCES conversations (id),
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0),
    PRIMARY KEY (organization_id, project_id, owner_id)
) STRICT;
CREATE INDEX channel_helpers_by_conversation ON channel_helpers (conversation_id);

CREATE TABLE helper_notes (
    organization_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    note_id TEXT NOT NULL,
    text TEXT NOT NULL CHECK (length(text) > 0 AND length(CAST(text AS BLOB)) <= 240),
    source TEXT NOT NULL CHECK (length(source) > 0 AND length(CAST(source AS BLOB)) <= 128),
    topic_key TEXT,
    rule_id TEXT,
    rule_rev INTEGER CHECK (rule_rev IS NULL OR rule_rev >= 1),
    source_ask_id TEXT,
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0),
    updated_at_ms INTEGER NOT NULL CHECK (updated_at_ms >= 0),
    PRIMARY KEY (organization_id, project_id, owner_id, note_id)
) STRICT;
CREATE INDEX helper_notes_by_topic ON helper_notes (organization_id, project_id, owner_id, topic_key)
    WHERE topic_key IS NOT NULL;
CREATE INDEX helper_notes_by_owner_note ON helper_notes (organization_id, owner_id, note_id);

PRAGMA user_version = 25;
