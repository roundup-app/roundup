-- A8645e: the pin a parent wrote for a child's task, as JSON; null when it has none.
ALTER TABLE nodes ADD COLUMN pin TEXT;
