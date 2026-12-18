-- The switch of GitHub sources to the built-in GitHub provider
-- (docs/state/services/gateway/provider-cutover.md, ProviderCutover.tla).
-- A project whose source is GitHub is synced by the provider under the
-- registration `00000000-0000-4000-8000-676974687562` ("github" in its last
-- twelve digits), one scope per repository (`repository-<id>`).
--
-- Every legacy mirror becomes a pending adoption at its address: its
-- repository's scope and its number, which GitHub never gives to another
-- issue there. The first put at that address takes the issue's id instead of
-- minting one; the scope's full scan, at its final commit, closes the
-- adoptions it did not claim, keeping the row so the issue still reads as
-- the mirror it was. `item` is how the mirror named its issue, so
-- it still reads as a mirror while it waits. `seen` is the status the legacy
-- sync last saw on GitHub, so an unchanged GitHub state does not move a
-- status the lead set.
CREATE TABLE provider_adoptions (
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    project TEXT NOT NULL,
    registration TEXT NOT NULL CHECK (length(registration) BETWEEN 1 AND 256),
    scope TEXT NOT NULL CHECK (length(scope) BETWEEN 1 AND 2048),
    number INTEGER NOT NULL CHECK (number > 0),
    issue TEXT NOT NULL UNIQUE REFERENCES issues (id) ON DELETE CASCADE,
    item TEXT NOT NULL CHECK (length(item) BETWEEN 1 AND 2048),
    seen TEXT CHECK (seen IN ('open', 'closed')),
    -- Set when its scope's scan closed it unclaimed; it is never claimed then.
    closed_at INTEGER,
    PRIMARY KEY (organization_id, owner_kind, owner_id, project, registration, scope, number)
) STRICT;
INSERT OR IGNORE INTO provider_adoptions (organization_id, owner_kind, owner_id, project, registration,
    scope, number, issue, item, seen)
    SELECT organization_id, owner_kind, owner_id, project, '00000000-0000-4000-8000-676974687562',
        'repository-' || repo_id, number, issue, reference,
        CASE WHEN seen IN ('open', 'closed') THEN seen END
    FROM issue_links WHERE role = 'mirror';
-- A mirror's own GitHub reference is read from its provider link, never
-- stored, so the legacy copy in its linked work goes.
UPDATE issues SET external = (
    SELECT json_group_array(json(each.value)) FROM json_each(issues.external) AS each
    WHERE NOT (json_extract(each.value, '$.source') = 'github'
        AND lower(json_extract(each.value, '$.reference')) IN (
            SELECT lower(reference) FROM issue_links
            WHERE issue = issues.id AND role = 'mirror')))
    WHERE id IN (SELECT issue FROM issue_links WHERE role = 'mirror');
DELETE FROM issue_links WHERE role = 'mirror';
-- The legacy sync's own progress means nothing to the provider. The source
-- version moves on, so nothing begun before the switch can land after it.
UPDATE project_sources SET source_version = source_version + 1, watermark = NULL,
    read_count = 0, scan_on = 0, scan_since = NULL, scan_began = NULL, scan_offset = 0,
    scan_floor = NULL, scan_last = NULL, synced_at = NULL, outcome = NULL, attempted_at = NULL
    WHERE kind = 'github';
PRAGMA user_version = 8;
