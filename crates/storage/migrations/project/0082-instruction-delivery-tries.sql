-- R8883a: tries a write of the instruction has had.
ALTER TABLE instruction_deliveries ADD COLUMN tries INTEGER NOT NULL DEFAULT 0;
