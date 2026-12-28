CREATE TABLE channel_step_agents (
    channel TEXT NOT NULL,
    step TEXT NOT NULL CHECK (step IN ('planning', 'plan_review', 'work', 'work_review', 'docs')),
    agent TEXT NOT NULL CHECK (length(agent) > 0),
    model TEXT NOT NULL CHECK (length(model) > 0),
    effort TEXT CHECK (effort IS NULL OR length(effort) > 0),
    PRIMARY KEY (channel, step)
) STRICT, WITHOUT ROWID;
ALTER TABLE conversation_reply_styles ADD COLUMN steps TEXT CHECK (steps IS NULL OR (length(steps) > 0 AND length(CAST(steps AS BLOB)) <= 8192));
ALTER TABLE conversation_reply_styles ADD COLUMN effort TEXT CHECK (effort IS NULL OR length(effort) > 0);
DROP TABLE IF EXISTS default_coordinators;
DROP TABLE IF EXISTS default_coordinator_replacements;
PRAGMA user_version = 15;
