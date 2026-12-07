-- RC8901c: per Door, the weight of its pending Messages, kept by the writes that move a Message, so a Rail read counts nothing.
-- `unquiet` leaves out the pending digests and passive notes that no inbox write carries (DTC2).
CREATE TABLE door_waiting (door TEXT PRIMARY KEY, total INTEGER NOT NULL, unquiet INTEGER NOT NULL);

CREATE TRIGGER door_waiting_insert AFTER INSERT ON messages WHEN NEW.status = 'pending' BEGIN
    INSERT INTO door_waiting(door, total, unquiet) VALUES (NEW.to_id, COALESCE(json_extract(NEW.payload, '$.Digest.stands_for'), 1), (CASE WHEN (json_extract(NEW.payload, '$.Digest') IS NOT NULL OR (NEW.kind = 'note' AND json_extract(NEW.from_actor, '$.kind') = 'ext' AND json_extract(NEW.from_actor, '$.id') = 'rupd' AND (substr(NEW.body, 1, 9) = '[settled]' OR substr(NEW.body, 1, 9) = '[stopped]' OR substr(NEW.body, 1, 11) = '[compacted]'))) AND NOT EXISTS(SELECT 1 FROM message_flight WHERE message_id = NEW.id) THEN 0 ELSE COALESCE(json_extract(NEW.payload, '$.Digest.stands_for'), 1) END))
    ON CONFLICT(door) DO UPDATE SET total = total + excluded.total, unquiet = unquiet + excluded.unquiet;
END;

CREATE TRIGGER door_waiting_delete AFTER DELETE ON messages WHEN OLD.status = 'pending' BEGIN
    INSERT INTO door_waiting(door, total, unquiet) VALUES (OLD.to_id, -COALESCE(json_extract(OLD.payload, '$.Digest.stands_for'), 1), -(CASE WHEN (json_extract(OLD.payload, '$.Digest') IS NOT NULL OR (OLD.kind = 'note' AND json_extract(OLD.from_actor, '$.kind') = 'ext' AND json_extract(OLD.from_actor, '$.id') = 'rupd' AND (substr(OLD.body, 1, 9) = '[settled]' OR substr(OLD.body, 1, 9) = '[stopped]' OR substr(OLD.body, 1, 11) = '[compacted]'))) AND NOT EXISTS(SELECT 1 FROM message_flight WHERE message_id = OLD.id) THEN 0 ELSE COALESCE(json_extract(OLD.payload, '$.Digest.stands_for'), 1) END))
    ON CONFLICT(door) DO UPDATE SET total = total + excluded.total, unquiet = unquiet + excluded.unquiet;
END;

CREATE TRIGGER door_waiting_update AFTER UPDATE ON messages WHEN OLD.status = 'pending' OR NEW.status = 'pending' BEGIN
    INSERT INTO door_waiting(door, total, unquiet) SELECT OLD.to_id, -COALESCE(json_extract(OLD.payload, '$.Digest.stands_for'), 1), -(CASE WHEN (json_extract(OLD.payload, '$.Digest') IS NOT NULL OR (OLD.kind = 'note' AND json_extract(OLD.from_actor, '$.kind') = 'ext' AND json_extract(OLD.from_actor, '$.id') = 'rupd' AND (substr(OLD.body, 1, 9) = '[settled]' OR substr(OLD.body, 1, 9) = '[stopped]' OR substr(OLD.body, 1, 11) = '[compacted]'))) AND NOT EXISTS(SELECT 1 FROM message_flight WHERE message_id = OLD.id) THEN 0 ELSE COALESCE(json_extract(OLD.payload, '$.Digest.stands_for'), 1) END) WHERE OLD.status = 'pending'
    ON CONFLICT(door) DO UPDATE SET total = total + excluded.total, unquiet = unquiet + excluded.unquiet;
    INSERT INTO door_waiting(door, total, unquiet) SELECT NEW.to_id, COALESCE(json_extract(NEW.payload, '$.Digest.stands_for'), 1), CASE WHEN (json_extract(NEW.payload, '$.Digest') IS NOT NULL OR (NEW.kind = 'note' AND json_extract(NEW.from_actor, '$.kind') = 'ext' AND json_extract(NEW.from_actor, '$.id') = 'rupd' AND (substr(NEW.body, 1, 9) = '[settled]' OR substr(NEW.body, 1, 9) = '[stopped]' OR substr(NEW.body, 1, 11) = '[compacted]'))) AND NOT EXISTS(SELECT 1 FROM message_flight WHERE message_id = NEW.id) THEN 0 ELSE COALESCE(json_extract(NEW.payload, '$.Digest.stands_for'), 1) END WHERE NEW.status = 'pending'
    ON CONFLICT(door) DO UPDATE SET total = total + excluded.total, unquiet = unquiet + excluded.unquiet;
END;

CREATE TRIGGER door_waiting_flight_in AFTER INSERT ON message_flight BEGIN
    UPDATE door_waiting SET unquiet = unquiet + (SELECT COALESCE(json_extract(m.payload, '$.Digest.stands_for'), 1) FROM messages m WHERE m.id = NEW.message_id AND m.status = 'pending' AND (json_extract(m.payload, '$.Digest') IS NOT NULL OR (m.kind = 'note' AND json_extract(m.from_actor, '$.kind') = 'ext' AND json_extract(m.from_actor, '$.id') = 'rupd' AND (substr(m.body, 1, 9) = '[settled]' OR substr(m.body, 1, 9) = '[stopped]' OR substr(m.body, 1, 11) = '[compacted]'))))
    WHERE door = (SELECT m.to_id FROM messages m WHERE m.id = NEW.message_id AND m.status = 'pending' AND (json_extract(m.payload, '$.Digest') IS NOT NULL OR (m.kind = 'note' AND json_extract(m.from_actor, '$.kind') = 'ext' AND json_extract(m.from_actor, '$.id') = 'rupd' AND (substr(m.body, 1, 9) = '[settled]' OR substr(m.body, 1, 9) = '[stopped]' OR substr(m.body, 1, 11) = '[compacted]'))));
END;

CREATE TRIGGER door_waiting_flight_out AFTER DELETE ON message_flight BEGIN
    UPDATE door_waiting SET unquiet = unquiet - (SELECT COALESCE(json_extract(m.payload, '$.Digest.stands_for'), 1) FROM messages m WHERE m.id = OLD.message_id AND m.status = 'pending' AND (json_extract(m.payload, '$.Digest') IS NOT NULL OR (m.kind = 'note' AND json_extract(m.from_actor, '$.kind') = 'ext' AND json_extract(m.from_actor, '$.id') = 'rupd' AND (substr(m.body, 1, 9) = '[settled]' OR substr(m.body, 1, 9) = '[stopped]' OR substr(m.body, 1, 11) = '[compacted]'))))
    WHERE door = (SELECT m.to_id FROM messages m WHERE m.id = OLD.message_id AND m.status = 'pending' AND (json_extract(m.payload, '$.Digest') IS NOT NULL OR (m.kind = 'note' AND json_extract(m.from_actor, '$.kind') = 'ext' AND json_extract(m.from_actor, '$.id') = 'rupd' AND (substr(m.body, 1, 9) = '[settled]' OR substr(m.body, 1, 9) = '[stopped]' OR substr(m.body, 1, 11) = '[compacted]'))));
END;

INSERT INTO door_waiting(door, total, unquiet)
SELECT m.to_id, SUM(COALESCE(json_extract(m.payload, '$.Digest.stands_for'), 1)), SUM(CASE WHEN (json_extract(m.payload, '$.Digest') IS NOT NULL OR (m.kind = 'note' AND json_extract(m.from_actor, '$.kind') = 'ext' AND json_extract(m.from_actor, '$.id') = 'rupd' AND (substr(m.body, 1, 9) = '[settled]' OR substr(m.body, 1, 9) = '[stopped]' OR substr(m.body, 1, 11) = '[compacted]'))) AND NOT EXISTS(SELECT 1 FROM message_flight WHERE message_id = m.id) THEN 0 ELSE COALESCE(json_extract(m.payload, '$.Digest.stands_for'), 1) END)
FROM messages m WHERE m.status = 'pending' GROUP BY m.to_id;
