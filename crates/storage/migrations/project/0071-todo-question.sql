-- HU5: the question a Todo's holder asked on its thread. The question is a comment; this row adds its
-- choices and facts and says whether it is still open. `hold` is the hold the asking ended.
CREATE TABLE IF NOT EXISTS todo_question (
    comment INTEGER PRIMARY KEY REFERENCES comments(id) ON DELETE CASCADE,
    todo INTEGER NOT NULL REFERENCES todos(id) ON DELETE CASCADE,
    asker TEXT NOT NULL,
    hold INTEGER NOT NULL,
    choices TEXT NOT NULL,
    facts TEXT NOT NULL,
    open INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX IF NOT EXISTS todo_question_todo ON todo_question(todo, open);
