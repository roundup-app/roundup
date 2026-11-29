-- HU14: a CI Agent's Rail node keeps the hold, Todo and place its reports name; GitHub's run
-- keeps the repo and branch its start named.
ALTER TABLE nodes ADD COLUMN ci TEXT;
ALTER TABLE ci_run ADD COLUMN repo TEXT NOT NULL DEFAULT '';
ALTER TABLE ci_run ADD COLUMN branch TEXT NOT NULL DEFAULT '';
