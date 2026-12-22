CREATE TABLE decision_follow_ups (
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    execution TEXT NOT NULL,
    ask_id TEXT NOT NULL,
    PRIMARY KEY (conversation_id, execution, ask_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE helper_settings_next (
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    rev INTEGER NOT NULL DEFAULT 1 CHECK (rev >= 1),
    screen INTEGER NOT NULL DEFAULT 1 CHECK (screen IN (0, 1)),
    send_back INTEGER NOT NULL DEFAULT 0 CHECK (send_back IN (0, 1)),
    easy_choices TEXT NOT NULL DEFAULT 'wait' CHECK (easy_choices IN ('you', 'wait', 'helper')),
    easy_after_seconds INTEGER NOT NULL DEFAULT 300 CHECK (easy_after_seconds BETWEEN 60 AND 86400),
    ask_why INTEGER NOT NULL DEFAULT 1 CHECK (ask_why IN (0, 1)),
    rule_questions INTEGER NOT NULL DEFAULT 1 CHECK (rule_questions IN (0, 1)),
    agent TEXT CHECK (agent IS NULL OR (length(agent) > 0 AND length(CAST(agent AS BLOB)) <= 64)),
    model TEXT CHECK (model IS NULL OR (length(model) > 0 AND length(CAST(model AS BLOB)) <= 128)),
    PRIMARY KEY (organization_id, owner_id, project_id)
) STRICT, WITHOUT ROWID;
INSERT INTO helper_settings_next (
    organization_id, owner_id, project_id, rev, screen, send_back, ask_why, rule_questions,
    agent, model, easy_choices, easy_after_seconds
)
SELECT
    h.organization_id, h.owner_id, h.project_id, h.rev, h.screen, h.send_back, h.ask_why,
    h.rule_questions, h.agent, h.model,
    CASE d.auto_pick WHEN 0 THEN 'you' ELSE 'wait' END,
    coalesce(d.auto_pick_after_seconds, 300)
FROM helper_settings AS h
LEFT JOIN decision_settings AS d
    ON d.organization = h.organization_id AND d.owner = h.owner_id;
INSERT OR IGNORE INTO helper_settings_next (
    organization_id, owner_id, project_id, easy_choices, easy_after_seconds
)
SELECT
    organization, owner, '',
    CASE auto_pick WHEN 0 THEN 'you' ELSE 'wait' END,
    auto_pick_after_seconds
FROM decision_settings;
DROP TABLE helper_settings;
ALTER TABLE helper_settings_next RENAME TO helper_settings;
DROP TABLE decision_settings;

PRAGMA user_version = 26;
