-- HU13: each CI run rupd started, with GitHub's run id once the run's first report names it, and
-- every start or stop rupd owes GitHub. A row of `ci_owed` leaves once its send is done.
CREATE TABLE IF NOT EXISTS ci_run (
    run_key TEXT PRIMARY KEY,
    hold TEXT NOT NULL,
    todo INTEGER NOT NULL,
    run_id TEXT,
    step TEXT NOT NULL DEFAULT '',
    stopped INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS ci_run_hold ON ci_run(hold);

CREATE TABLE IF NOT EXISTS ci_owed (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL CHECK (kind IN ('start', 'stop')),
    hold TEXT NOT NULL,
    run_key TEXT NOT NULL DEFAULT '',
    payload TEXT NOT NULL DEFAULT '',
    pushed INTEGER NOT NULL DEFAULT 0,
    attempts INTEGER NOT NULL DEFAULT 0
);
