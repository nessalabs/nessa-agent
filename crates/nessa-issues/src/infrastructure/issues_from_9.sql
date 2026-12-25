ALTER TABLE issues ADD COLUMN asked BLOB CHECK (asked IS NULL OR length(asked) = 32);
ALTER TABLE entries ADD COLUMN asked BLOB CHECK (asked IS NULL OR length(asked) = 32);
PRAGMA user_version = 10;
