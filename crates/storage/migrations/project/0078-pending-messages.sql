-- ES8859a: the push clock and the failure sweep read only `pending` Messages, several times a second.
-- Holding just those rows keeps each read as cheap in a Project with years of delivered Messages as
-- in a new one.
CREATE INDEX IF NOT EXISTS messages_pending ON messages(to_id) WHERE status = 'pending';
