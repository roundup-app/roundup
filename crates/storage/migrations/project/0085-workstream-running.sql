-- TR8929d: the Workstreams the Queue last counted as running, kept with the Rail so a pass compares against a flag in the record, not a set in memory.
CREATE TABLE workstream_running (workstream INTEGER PRIMARY KEY NOT NULL);
