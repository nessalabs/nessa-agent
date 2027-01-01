PRAGMA user_version = 3;

ALTER TABLE definitions ADD COLUMN look TEXT;
ALTER TABLE changes ADD COLUMN was_look TEXT;
ALTER TABLE changes ADD COLUMN look TEXT;
ALTER TABLE changes ADD COLUMN came_from TEXT;
