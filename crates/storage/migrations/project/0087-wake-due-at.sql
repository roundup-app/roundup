-- B56a, B56c: the due time (Unix ms on the Daemon's clock) for a Wake request's deadline.
ALTER TABLE wakes ADD COLUMN due_at INTEGER;
