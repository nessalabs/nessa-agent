PRAGMA user_version = 3;

ALTER TABLE services
ADD COLUMN started_at_ms INTEGER NOT NULL DEFAULT 0 CHECK (started_at_ms >= 0);

UPDATE services
SET started_at_ms = COALESCE(
    (
        SELECT max(journal.at_ms) FROM journal
        WHERE journal.service = services.id
            AND json_extract(journal.what, '$.kind') = 'startAsked'
    ),
    0
);
