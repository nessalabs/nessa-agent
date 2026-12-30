PRAGMA user_version = 2;

ALTER TABLE journal ADD COLUMN service TEXT;

UPDATE journal
SET service = (
    SELECT id FROM services
    WHERE services.chat = journal.chat AND services.name = journal.name
)
WHERE run IS NOT NULL
    AND json_extract(what, '$.kind') <> 'refused'
    AND number > COALESCE(
        (
            SELECT max(gone.number) FROM journal AS gone
            WHERE gone.chat = journal.chat
                AND gone.name = journal.name
                AND json_extract(gone.what, '$.kind') = 'removed'
        ),
        0
    );
