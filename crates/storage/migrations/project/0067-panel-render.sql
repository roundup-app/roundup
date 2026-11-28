-- EP8: the counter of an Extension's panel renders. AUTOINCREMENT keeps a number from returning
-- after its row is pruned, so a render id is never minted twice across restarts.
CREATE TABLE IF NOT EXISTS panel_render (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    folder TEXT NOT NULL
);
