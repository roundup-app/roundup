//! HU5: the Todo's holder asks the user on the Todo's thread, and the user's answer returns the Todo.
use contracts::extension::TodoEvent;
use contracts::todo::{AnswerParams, AskParams, Comment, Fact, MAX_FACTS, Question, TodoId};
use contracts::{Actor, ActorKind, EventData, Verb};
use rpc::Ctx;
use rusqlite::{OptionalExtension, params};

use super::{Todos, item};
use crate::error::Error;
use crate::store::{Store, creator_json, parse_creator};

/// What the Daemon tells an Extension after a call: `holder` hears `event` about `todo`'s `hold`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub holder: Actor,
    pub todo: u32,
    pub hold: u64,
    pub event: TodoEvent,
    pub answer: Option<String>,
    pub ready: Option<contracts::extension::ReadyChange>,
}

/// The open question of a Todo and who asked it.
pub(crate) struct Open {
    pub(crate) asker: Actor,
    pub(crate) hold: u64,
    choices: Vec<String>,
}

impl Store {
    /// The Todo's open question, if any.
    pub(crate) fn open_question(&self, todo: u32) -> Result<Option<Open>, Error> {
        let row = self
            .db
            .query_row(
                "SELECT asker, hold, choices FROM todo_question WHERE todo = ?1 AND open = 1",
                [todo],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()?;
        row.map(|(asker, hold, choices)| {
            Ok(Open {
                asker: parse_creator(&asker)?,
                hold: u64::try_from(hold).unwrap_or(0),
                choices: serde_json::from_str(&choices)?,
            })
        })
        .transpose()
    }

    /// QuestionMeansYou: any owner change closes the Todo's question.
    pub(crate) fn close_question(&self, todo: u32) -> Result<(), Error> {
        self.db.execute(
            "UPDATE todo_question SET open = 0 WHERE todo = ?1 AND open = 1",
            [todo],
        )?;
        Ok(())
    }

    pub(crate) fn put_question(
        &self,
        comment: u32,
        todo: u32,
        asker: &Actor,
        hold: u64,
        question: &Question,
    ) -> Result<(), Error> {
        self.db.execute(
            "INSERT INTO todo_question(comment, todo, asker, hold, choices, facts) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                comment,
                todo,
                creator_json(asker)?,
                i64::try_from(hold).unwrap_or(i64::MAX),
                serde_json::to_string(&question.choices)?,
                serde_json::to_string(&question.facts)?,
            ],
        )?;
        Ok(())
    }

    /// The comments with the question each one posted.
    pub(crate) fn with_questions(&self, comments: Vec<Comment>) -> Result<Vec<Comment>, Error> {
        comments
            .into_iter()
            .map(|mut comment| {
                let row = self
                    .db
                    .query_row(
                        "SELECT choices, facts, open FROM todo_question WHERE comment = ?1",
                        [comment.id],
                        |r| {
                            Ok((
                                r.get::<_, String>(0)?,
                                r.get::<_, String>(1)?,
                                r.get::<_, bool>(2)?,
                            ))
                        },
                    )
                    .optional()?;
                if let Some((choices, facts, open)) = row {
                    comment.question = Some(Question {
                        choices: serde_json::from_str(&choices)?,
                        facts: serde_json::from_str(&facts)?,
                        open,
                    });
                }
                Ok(comment)
            })
            .collect()
    }
}

impl Todos {
    /// HU5: only the Extension that holds the Todo asks. The comment is posted, the user becomes the owner and the lease ends.
    pub(crate) async fn ask(&self, ctx: &Ctx, p: AskParams) -> Result<Comment, Error> {
        let text = p.text.trim();
        let invalid = |why: &str| Error::InvalidParams(why.into());
        if text.is_empty() {
            return Err(invalid("a question needs a text"));
        }
        let choices = p.choices.unwrap_or_default();
        if choices.iter().any(|choice| choice.trim().is_empty()) {
            return Err(invalid("a choice needs a text"));
        }
        let facts: Vec<Fact> = p.facts.unwrap_or_default();
        if facts.len() > MAX_FACTS {
            return Err(invalid(&format!(
                "a question holds at most {MAX_FACTS} facts"
            )));
        }
        let store = self.store()?;
        let lease = store
            .lease(p.id)?
            .filter(|lease| lease.holder == ctx.actor)
            .ok_or_else(|| Error::Forbidden(format!("only the holder of todo {} may ask", p.id)))?;
        store.set_owner(
            p.id,
            Some(&Actor::user()),
            None,
            ctx.touches.sequence()?,
            &ctx.actor,
        )?;
        let id = store.add_comment(p.id, &ctx.actor, text)?;
        store.put_question(
            id,
            p.id,
            &lease.holder,
            lease.hold,
            &Question {
                choices,
                facts,
                open: true,
            },
        )?;
        let todo = store.get(p.id)?;
        ctx.touch(Verb::Wrote, &item(p.id))?;
        ctx.emit(EventData::TodoUpdated(todo.into()));
        ctx.emit(EventData::TodoCommented(TodoId { id: p.id }));
        last_comment(&store, p.id)
    }

    /// HU5: the user's `todo.answer`; HU102: the Extension that asked the open question may relay the user's text for that one question.
    pub(crate) async fn answer(&self, ctx: &Ctx, p: AnswerParams) -> Result<Comment, Error> {
        let user = ctx.actor.kind == ActorKind::User || ctx.actor == Actor::daemon();
        let asker = ctx.actor.kind == ActorKind::Ext
            && self
                .store()?
                .open_question(p.id)?
                .is_some_and(|open| open.asker == ctx.actor);
        if !user && !asker {
            return Err(Error::Forbidden("only the user answers a question".into()));
        }
        let text = match (p.text, p.choice) {
            (Some(text), None) => text,
            (None, Some(choice)) => {
                let open = self.open_of(p.id)?;
                if !open.choices.contains(&choice) {
                    return Err(Error::InvalidParams(format!(
                        "{choice:?} is not a choice of the question"
                    )));
                }
                choice
            }
            _ => {
                return Err(Error::InvalidParams(
                    "an answer is a text or a choice, one of them".into(),
                ));
            }
        };
        self.close_with(ctx, p.id, text.trim())
    }

    fn open_of(&self, id: u32) -> Result<Open, Error> {
        self.store()?
            .open_question(id)?
            .ok_or_else(|| Error::Conflict(format!("todo {id} has no open question")))
    }

    /// Posts `text` as the user's answer and returns the Todo to the asking Extension on a new hold.
    pub(super) fn close_with(&self, ctx: &Ctx, id: u32, text: &str) -> Result<Comment, Error> {
        if text.is_empty() {
            return Err(Error::InvalidParams("an answer needs a text".into()));
        }
        let open = self.open_of(id)?;
        let store = self.store()?;
        let user = Actor::user();
        let todo = store.set_owner(id, Some(&open.asker), None, ctx.touches.sequence()?, &user)?;
        store.add_comment(id, &user, text)?;
        let hold = store.lease(id)?.map_or(0, |lease| lease.hold);
        self.notify(Notice {
            holder: open.asker,
            todo: id,
            hold,
            event: TodoEvent::Answered,
            answer: Some(text.to_owned()),
            ready: None,
        })?;
        ctx.touch(Verb::Wrote, &item(id))?;
        ctx.emit(EventData::TodoUpdated(todo.into()));
        ctx.emit(EventData::TodoCommented(TodoId { id }));
        last_comment(&store, id)
    }

    /// Whether the Todo has an open question.
    pub(super) fn is_asked(&self, id: u32) -> Result<bool, Error> {
        Ok(self.store()?.open_question(id)?.is_some())
    }

    /// HU4: the notices the calls since the last drain owe Extensions.
    pub fn take_notices(&self) -> Vec<Notice> {
        self.notices
            .lock()
            .map(|mut notices| std::mem::take(&mut *notices))
            .unwrap_or_default()
    }

    pub(super) fn notify(&self, notice: Notice) -> Result<(), Error> {
        self.notices
            .lock()
            .map_err(|_| Error::internal("poisoned"))?
            .push(notice);
        Ok(())
    }
}

fn last_comment(store: &Store, id: u32) -> Result<Comment, Error> {
    store
        .comments(id)?
        .pop()
        .ok_or_else(|| Error::internal("a comment was just added"))
}
