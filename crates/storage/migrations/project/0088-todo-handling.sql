-- T9430a: who settles a Todo (unattended, prototype, sandbox or user); NULL is unset.
ALTER TABLE todos ADD COLUMN handling TEXT;
