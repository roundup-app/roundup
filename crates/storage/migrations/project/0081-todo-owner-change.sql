-- RC8901a: a Todo's last owner change (the Change that handed it or moved its owner) is kept on its row.
ALTER TABLE todos ADD COLUMN owner_change_seq INTEGER;
ALTER TABLE todos ADD COLUMN owner_change_at INTEGER;
ALTER TABLE todos ADD COLUMN owner_change_actor TEXT;
ALTER TABLE todos ADD COLUMN owner_change_handed TEXT;
CREATE INDEX todos_owner_change ON todos(owner_change_seq);

CREATE TRIGGER todo_owner_change AFTER INSERT ON changes
WHEN NEW.handed IS NOT NULL
    OR json_extract(NEW.before_values, '$.owner.kind') IS NOT json_extract(NEW.after_values, '$.owner.kind')
    OR json_extract(NEW.before_values, '$.owner.id') IS NOT json_extract(NEW.after_values, '$.owner.id')
    OR json_extract(NEW.before_values, '$.owner.parent') IS NOT json_extract(NEW.after_values, '$.owner.parent')
BEGIN
    UPDATE todos SET owner_change_seq = NEW.seq, owner_change_at = NEW.changed_at,
        owner_change_actor = NEW.actor, owner_change_handed = NEW.handed
    WHERE id = NEW.todo;
END;

UPDATE todos SET owner_change_seq = (SELECT last.seq FROM changes last
    WHERE last.todo = todos.id AND (last.handed IS NOT NULL
        OR json_extract(last.before_values, '$.owner.kind') IS NOT json_extract(last.after_values, '$.owner.kind')
        OR json_extract(last.before_values, '$.owner.id') IS NOT json_extract(last.after_values, '$.owner.id')
        OR json_extract(last.before_values, '$.owner.parent') IS NOT json_extract(last.after_values, '$.owner.parent'))
    ORDER BY last.seq DESC LIMIT 1) WHERE id > 0;
UPDATE todos SET owner_change_at = (SELECT changed_at FROM changes WHERE seq = todos.owner_change_seq) WHERE owner_change_seq IS NOT NULL;
UPDATE todos SET owner_change_actor = (SELECT actor FROM changes WHERE seq = todos.owner_change_seq) WHERE owner_change_seq IS NOT NULL;
UPDATE todos SET owner_change_handed = (SELECT handed FROM changes WHERE seq = todos.owner_change_seq) WHERE owner_change_seq IS NOT NULL;
