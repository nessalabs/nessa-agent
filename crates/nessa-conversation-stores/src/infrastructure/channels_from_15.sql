ALTER TABLE conversation_reply_styles ADD COLUMN saved TEXT CHECK (saved IS NULL OR (length(saved) > 0 AND length(CAST(saved AS BLOB)) <= 8192));
PRAGMA user_version = 16;
