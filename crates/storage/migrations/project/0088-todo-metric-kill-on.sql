-- T9432a: a bet's one-line metric and its kill date (`YYYY-MM-DD`); T9432b: `kill_fired` is the
-- `kill_on` value the Daemon last fired for, so one value fires once across restarts.
ALTER TABLE todos ADD COLUMN metric TEXT;
ALTER TABLE todos ADD COLUMN kill_on TEXT;
ALTER TABLE todos ADD COLUMN kill_fired TEXT;
