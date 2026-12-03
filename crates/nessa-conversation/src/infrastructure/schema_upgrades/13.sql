-- Version 13 to 14: `token_usage`, as schema.sql declares it.
CREATE TABLE token_usage (
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL,
    execution_id TEXT NOT NULL,
    prompt_id INTEGER NOT NULL,
    input INTEGER CHECK (input >= 0),
    output INTEGER CHECK (output >= 0),
    reasoning INTEGER CHECK (reasoning >= 0),
    cache_read INTEGER CHECK (cache_read >= 0),
    at_ms INTEGER NOT NULL CHECK (at_ms >= 0),
    CHECK (COALESCE(input, output, reasoning, cache_read) IS NOT NULL),
    PRIMARY KEY (conversation_id, execution_id, prompt_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX token_usage_by_owner ON token_usage (organization_id, owner_kind, owner_id, at_ms);

PRAGMA user_version = 14;
