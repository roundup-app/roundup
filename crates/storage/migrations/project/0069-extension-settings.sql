-- HU9: an Extension's on or off in this Project, and the values of its declared settings, keyed by
-- the Extension's folder (EP6).
CREATE TABLE IF NOT EXISTS extension_on (
    dir TEXT PRIMARY KEY,
    on_ INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS extension_setting (
    dir TEXT NOT NULL,
    name TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (dir, name)
);
