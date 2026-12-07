-- Agent accounts (docs/design/agent-accounts.md). The account registry is the
-- only writer. No secret is kept here: an apiKey account's key is a keychain
-- item the registry names by the account id.
CREATE TABLE agent_accounts (
    agent TEXT NOT NULL,
    id TEXT NOT NULL CHECK (
        id = 'default'
        OR (length(id) = 15 AND substr(id, 1, 5) = 'acct_'
            AND substr(id, 6) NOT GLOB '*[^a-z2-7]*')
    ),
    owner TEXT,
    label TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 40),
    kind TEXT NOT NULL CHECK (kind IN ('default', 'folder', 'apiKey')),
    state TEXT NOT NULL CHECK (state IN ('active', 'removing')),
    revision INTEGER NOT NULL CHECK (revision >= 0),
    PRIMARY KEY (agent, id),
    CHECK ((id = 'default') = (kind = 'default')),
    CHECK ((id = 'default') = (owner IS NULL)),
    CHECK (id <> 'default' OR state = 'active')
) STRICT;

-- An id is never reused, by any agent.
CREATE UNIQUE INDEX agent_accounts_id ON agent_accounts (id) WHERE id <> 'default';

-- A removing row keeps its label taken until it is deleted.
CREATE UNIQUE INDEX agent_accounts_label ON agent_accounts (agent, owner, label)
    WHERE owner IS NOT NULL;

-- Ids an add or a removal used: never handed out again.
CREATE TABLE agent_account_ids_used (
    id TEXT PRIMARY KEY
) STRICT;

CREATE TRIGGER agent_accounts_id_used AFTER INSERT ON agent_accounts
WHEN NEW.id <> 'default'
BEGIN
    INSERT INTO agent_account_ids_used (id) VALUES (NEW.id);
END;

-- A person's own default account per agent. Marking an account removing
-- clears it as anyone's default in the same write.
CREATE TABLE agent_account_defaults (
    owner TEXT NOT NULL,
    agent TEXT NOT NULL,
    account TEXT NOT NULL,
    PRIMARY KEY (owner, agent),
    FOREIGN KEY (agent, account) REFERENCES agent_accounts (agent, id)
) STRICT;

CREATE TRIGGER agent_accounts_removing_clears_defaults AFTER UPDATE OF state ON agent_accounts
WHEN NEW.state = 'removing'
BEGIN
    DELETE FROM agent_account_defaults WHERE agent = NEW.agent AND account = NEW.id;
END;

-- One row per change the registry committed, written in the change's own
-- transaction: who asked, on which surface, and what it was before and
-- after. Rows are only ever added. An add's row keeps the request as it was
-- asked; a retry with the same request id is checked against it.
CREATE TABLE agent_account_changes (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    change TEXT NOT NULL CHECK (change IN ('added', 'renamed', 'defaultChosen')),
    agent TEXT NOT NULL,
    account TEXT NOT NULL,
    principal TEXT NOT NULL,
    role TEXT NOT NULL,
    surface TEXT NOT NULL,
    committed_at_ms INTEGER NOT NULL,
    request_id TEXT,
    kind TEXT CHECK (kind IN ('folder', 'apiKey')),
    label_before TEXT,
    label_after TEXT,
    revision INTEGER,
    default_before TEXT,
    CHECK ((change = 'added') = (request_id IS NOT NULL)),
    CHECK ((change = 'added') = (kind IS NOT NULL)),
    CHECK ((change = 'renamed') = (label_before IS NOT NULL)),
    CHECK ((change = 'renamed') = (revision IS NOT NULL)),
    CHECK ((change = 'defaultChosen') OR (label_after IS NOT NULL)),
    CHECK (change = 'defaultChosen' OR default_before IS NULL)
) STRICT;

-- An add names itself with a request id; a retry finds what it asked.
CREATE UNIQUE INDEX agent_account_changes_request
    ON agent_account_changes (principal, request_id) WHERE change = 'added';

-- One row per process admitted on an account, written at admission before
-- the process starts and deleted when it ends. `process_group` and
-- `process_start` are written together once it is spawned; the child is
-- held until they are. A row from an older `gateway_run` is a process group
-- the start ends before the gateway serves.
CREATE TABLE agent_account_processes (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    agent TEXT NOT NULL,
    account TEXT NOT NULL,
    purpose TEXT NOT NULL CHECK (purpose IN (
        'turn', 'resume', 'read', 'delivery', 'app', 'warmup', 'erase', 'status', 'logout'
    )),
    gateway_run TEXT NOT NULL,
    process_group INTEGER CHECK (process_group > 0),
    process_start INTEGER,
    admitted_at_ms INTEGER NOT NULL,
    FOREIGN KEY (agent, account) REFERENCES agent_accounts (agent, id),
    CHECK ((process_group IS NULL) = (process_start IS NULL))
) STRICT;

PRAGMA user_version = 1;
