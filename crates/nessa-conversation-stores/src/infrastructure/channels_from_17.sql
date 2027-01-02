CREATE TABLE tool_ways (
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    channel TEXT NOT NULL,
    tool TEXT NOT NULL CHECK (tool IN ('services', 'keys', 'database', 'api')),
    way TEXT NOT NULL CHECK (way IN ('helps', 'always', 'off')),
    PRIMARY KEY (organization_id, owner_id, channel, tool)
) STRICT, WITHOUT ROWID;
CREATE TABLE tool_suggesters (
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    suggests INTEGER NOT NULL CHECK (suggests IN (0, 1)),
    PRIMARY KEY (organization_id, owner_id)
) STRICT, WITHOUT ROWID;
CREATE TABLE tool_suggestions (
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    channel TEXT NOT NULL,
    view TEXT NOT NULL CHECK (length(view) = 32),
    tools TEXT NOT NULL,
    stands TEXT NOT NULL CHECK (stands IN ('showing', 'open', 'added', 'not_now')),
    PRIMARY KEY (organization_id, owner_id, channel)
) STRICT, WITHOUT ROWID;
PRAGMA user_version = 18;
