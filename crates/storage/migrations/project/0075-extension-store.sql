-- EP23: an Extension's `$.store`, per Extension folder, kept across a restart.
CREATE TABLE IF NOT EXISTS extension_store (
    dir TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (dir, key)
) WITHOUT ROWID;
