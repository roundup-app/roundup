-- A8645e: the pin the parent wrote at spawn, as JSON; null when the spawn carried none.
ALTER TABLE nodes ADD COLUMN pin TEXT;
