ALTER TABLE issues ADD COLUMN created_by_app TEXT
    CHECK (created_by_app IS NULL OR (created_by_kind = 'person' AND length(created_by_app) BETWEEN 1 AND 64));
ALTER TABLE entries ADD COLUMN author_app TEXT
    CHECK (author_app IS NULL OR (author_kind = 'person' AND length(author_app) BETWEEN 1 AND 64));
PRAGMA user_version = 9;
