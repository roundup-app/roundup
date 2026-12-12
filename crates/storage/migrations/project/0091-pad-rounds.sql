-- P18: each text a Pad replaces, with its Revision and writing Actor, keyed by creation so a
-- rename keeps it. `pads.written_by` is the Actor of the live text; NULL is the creator.
ALTER TABLE pads ADD COLUMN written_by TEXT;
CREATE TABLE pad_rounds (
    incarnation INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    text TEXT NOT NULL,
    written_by TEXT,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (incarnation, revision)
) WITHOUT ROWID;
