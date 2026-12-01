-- The brief owed to each lead assignment: the issue sent to the lead thread
-- as a turn, so it starts work. Written in the transaction that opens the
-- assignment; one that ends it while still owed drops it. The relay in
-- nessa-server sends it once, under a request id named by the assignment,
-- and ends a lead whose conversation is gone
-- (docs/state/services/gateway/issue-lead-brief.md). Applied on every open,
-- so a file made before briefs is brought to this shape in place.
CREATE TABLE IF NOT EXISTS issue_lead_briefs (
    assignment_id INTEGER PRIMARY KEY NOT NULL,
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    issue TEXT NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
    thread TEXT NOT NULL CHECK (length(thread) BETWEEN 1 AND 256),
    state TEXT NOT NULL CHECK (state IN ('owed', 'sent', 'dropped')),
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    generation INTEGER NOT NULL DEFAULT 0 CHECK (generation >= 0),
    next_attempt_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS briefs_due ON issue_lead_briefs (next_attempt_at) WHERE state = 'owed';
