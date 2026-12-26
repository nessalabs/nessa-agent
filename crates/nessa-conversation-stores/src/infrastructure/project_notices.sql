CREATE TABLE project_notices (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    watcher TEXT NOT NULL,
    chat TEXT NOT NULL,
    execution TEXT NOT NULL,
    organization_id TEXT NOT NULL,
    principal_id TEXT NOT NULL,
    surface_id TEXT NOT NULL,
    action_id TEXT NOT NULL,
    delivery TEXT,
    UNIQUE (watcher, chat, execution)
) STRICT;
CREATE INDEX project_notices_chat ON project_notices (chat);
PRAGMA user_version = 1;
