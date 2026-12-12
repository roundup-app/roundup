-- SH2: a Todo's Revision counts its Changes, kept by trigger so reads never scan `changes`.
ALTER TABLE todos ADD COLUMN revision INTEGER NOT NULL DEFAULT 0;
UPDATE todos SET revision = (SELECT COUNT(*) FROM changes WHERE changes.todo = todos.id);
CREATE TRIGGER changes_count_revision AFTER INSERT ON changes
BEGIN
    UPDATE todos SET revision = revision + 1 WHERE id = NEW.todo;
END;
