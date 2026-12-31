ALTER TABLE channels ADD COLUMN own_branches INTEGER NOT NULL DEFAULT 1 CHECK (own_branches IN (0, 1));
PRAGMA user_version = 17;
