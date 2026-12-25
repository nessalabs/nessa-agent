CREATE TABLE kept(
    account TEXT PRIMARY KEY,
    value BLOB NOT NULL
) STRICT;
CREATE TABLE people(
    account TEXT NOT NULL,
    person TEXT NOT NULL,
    version INTEGER NOT NULL,
    sealing BLOB NOT NULL,
    signing BLOB NOT NULL,
    approver BLOB,
    approved_version INTEGER,
    approved_sealing BLOB,
    approved_signing BLOB,
    approved_approver BLOB,
    PRIMARY KEY(account, person)
) STRICT;
CREATE TABLE lists(
    account TEXT NOT NULL,
    owner TEXT NOT NULL,
    key TEXT NOT NULL,
    account_key_version INTEGER NOT NULL,
    version INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    signature TEXT NOT NULL,
    PRIMARY KEY(account, owner, key)
) STRICT;
PRAGMA user_version = 1;
