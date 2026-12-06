-- A8646a: a parent's latest verdict on each pin fact of this child's reports, as JSON; null before a check.
ALTER TABLE nodes ADD COLUMN pin_checks TEXT;
