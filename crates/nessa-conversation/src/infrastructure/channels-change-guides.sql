-- The guide an agent or the owner wrote for the change of one repository
-- (#1568, docs/design/change-review.md): one a root, latest wins, with the
-- version it was checked against and the conversation that wrote it.
-- Erasing that conversation erases it.
CREATE TABLE change_guides (
    root TEXT PRIMARY KEY NOT NULL,
    version TEXT NOT NULL CHECK (length(version) = 64),
    guide TEXT NOT NULL,
    conversation TEXT NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX change_guides_by_conversation ON change_guides (conversation);
PRAGMA user_version = 10;
