-- EP16: the Project's program is gone; drop what 0063 added.
ALTER TABLE settings DROP COLUMN program;
ALTER TABLE settings DROP COLUMN program_stopped;
