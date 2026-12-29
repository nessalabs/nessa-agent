-- Version 28: which chat a chat is a side chat of.
ALTER TABLE conversations ADD COLUMN side_of TEXT;
CREATE INDEX conversations_by_side_of ON conversations (side_of) WHERE side_of IS NOT NULL;
PRAGMA user_version = 28;
