-- U3802: the Engine a node starts and a Role's starts use; null keeps the current Adapter.
ALTER TABLE nodes ADD COLUMN engine TEXT;
ALTER TABLE role_models ADD COLUMN engine TEXT;
