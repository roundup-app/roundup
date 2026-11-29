-- HU3: the lease an Extension holds on a Todo it owns. `hold` never returns once its row is gone.
-- `idle_ms` is roundup's own running time since the last renewal, never a wall-clock deadline.
CREATE TABLE IF NOT EXISTS todo_lease (
    hold INTEGER PRIMARY KEY AUTOINCREMENT,
    todo INTEGER NOT NULL UNIQUE REFERENCES todos(id) ON DELETE CASCADE,
    holder TEXT NOT NULL,
    handed_by TEXT NOT NULL,
    idle_ms INTEGER NOT NULL DEFAULT 0
);
