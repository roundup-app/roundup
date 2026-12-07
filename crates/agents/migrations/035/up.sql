-- RS8854: the cause of the Attempt's last end, as JSON {attempt, end}; null before an end.
ALTER TABLE nodes ADD COLUMN run_end TEXT;
