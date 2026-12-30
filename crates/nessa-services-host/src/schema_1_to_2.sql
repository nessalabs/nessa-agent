PRAGMA user_version = 2;

ALTER TABLE journal ADD COLUMN service TEXT;

WITH removals AS MATERIALIZED (
    SELECT chat, name, max(number) AS last FROM journal
    WHERE json_extract(what, '$.kind') = 'removed'
    GROUP BY chat, name
),
kept AS MATERIALIZED (
    SELECT services.id, services.chat, services.name, COALESCE(removals.last, 0) AS after
    FROM services
    LEFT JOIN removals ON removals.chat = services.chat AND removals.name = services.name
)
UPDATE journal
SET service = kept.id
FROM kept
WHERE journal.chat = kept.chat
    AND journal.name = kept.name
    AND journal.number > kept.after
    AND journal.run IS NOT NULL
    AND json_extract(journal.what, '$.kind') <> 'refused';
