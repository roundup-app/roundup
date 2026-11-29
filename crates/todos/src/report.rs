//! HU12b: the writes a CI report makes, all on one connection under one transaction, so a
//! coordinator can commit them together with the Pad write and the Mark that go with them.
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

use contracts::todo::{Question, TodoId};
use contracts::{Actor, EventData, Verb};
use rpc::{Ctx, OpenError};
use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::error::Error;
use crate::lease::Lease;
use crate::question::Notice;
use crate::store::{Store, item, values};

/// A connection of its own to the Project database, for the apply of CI reports.
pub struct Reports {
    store: Mutex<Store>,
    told: Mutex<Vec<Notice>>,
}

/// What a report's apply may do inside its transaction; events and Touches follow the commit.
pub struct Writer<'a> {
    store: &'a Store,
    ctx: &'a Ctx,
    wrote: BTreeSet<u32>,
    commented: BTreeSet<u32>,
    told: Vec<Notice>,
}

impl Reports {
    /// `dir` is the Project's data folder (N1).
    pub fn open(dir: &Path) -> Result<Self, OpenError> {
        Ok(Self {
            store: Mutex::new(Store::open(dir)?),
            told: Mutex::new(Vec::new()),
        })
    }

    /// HU27: what the reports applied since the last call owe Extensions; each is owed only once its report committed.
    pub fn take_told(&self) -> Vec<Notice> {
        self.told
            .lock()
            .map(|mut told| std::mem::take(&mut *told))
            .unwrap_or_default()
    }

    /// Runs `work` in one write transaction on this connection: what it writes through the
    /// `Writer` and `Writer::db` commits together or not at all, then its events go out.
    pub fn atomically<T>(
        &self,
        ctx: &Ctx,
        work: impl FnOnce(&mut Writer<'_>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let store = self
            .store
            .lock()
            .map_err(|_| Error::internal("report store poisoned"))?;
        let tx = Transaction::new_unchecked(&store.db, TransactionBehavior::Immediate)?;
        let mut writer = Writer {
            store: &store,
            ctx,
            wrote: BTreeSet::new(),
            commented: BTreeSet::new(),
            told: Vec::new(),
        };
        let out = work(&mut writer)?;
        tx.commit()?;
        if let Ok(mut told) = self.told.lock() {
            told.append(&mut writer.told);
        }
        for id in writer.wrote {
            ctx.touch(Verb::Wrote, &item(id))?;
            ctx.emit(EventData::TodoUpdated(store.get(id)?.into()));
        }
        for id in writer.commented {
            ctx.emit(EventData::TodoCommented(TodoId { id }));
        }
        Ok(out)
    }
}

impl Writer<'_> {
    /// The transaction's connection, for the writes of other stores.
    pub fn db(&self) -> &Connection {
        &self.store.db
    }

    pub fn exists(&self, todo: u32) -> Result<bool, Error> {
        match self.store.get(todo) {
            Ok(_) => Ok(true),
            Err(Error::NotFound(_)) => Ok(false),
            Err(err) => Err(err),
        }
    }

    /// The hold the Todo's owner has now, if its owner holds one.
    pub fn lease(&self, todo: u32) -> Result<Option<Lease>, Error> {
        self.store.lease(todo)
    }

    /// A report of the current hold renews its lease (HU3).
    pub fn renew(&self, todo: u32) -> Result<(), Error> {
        self.store.set_idle(todo, 0)
    }

    /// The Todo's change counter: the last History Change's number, 0 for none.
    pub fn change(&self, todo: u32) -> Result<u32, Error> {
        Ok(self.db().query_row(
            "SELECT COALESCE(MAX(seq), 0) FROM changes WHERE todo = ?1",
            [todo],
            |row| row.get(0),
        )?)
    }

    /// One History Change: the Todo's title, body and done flag.
    pub fn write(&mut self, todo: u32, title: &str, body: &str, done: bool) -> Result<(), Error> {
        let before = values(&self.store.get(todo)?);
        self.db().execute(
            "UPDATE todos SET title = ?2, body = ?3, done = ?4 WHERE id = ?1",
            rusqlite::params![todo, title, body, done],
        )?;
        self.store.record_change(
            todo,
            Some(before),
            self.ctx.touches.sequence()?,
            &self.ctx.actor,
        )?;
        self.wrote.insert(todo);
        Ok(())
    }

    pub fn finish(&mut self, todo: u32) -> Result<(), Error> {
        let current = self.store.get(todo)?;
        self.write(todo, &current.title, &current.body, true)
    }

    /// The user becomes the owner, which ends the hold and closes any open question.
    pub fn hand_to_user(&mut self, todo: u32) -> Result<(), Error> {
        self.store.set_owner_in(
            todo,
            Some(&Actor::user()),
            None,
            self.ctx.touches.sequence()?,
            &self.ctx.actor,
        )?;
        self.wrote.insert(todo);
        Ok(())
    }

    /// HU27: the lease's holder hears that a step of its hold is ready to land.
    pub fn tell_ready(&mut self, lease: &Lease, change: &contracts::extension::ReadyChange) {
        self.told.push(Notice {
            holder: lease.holder.clone(),
            todo: lease.todo,
            hold: lease.hold,
            event: contracts::extension::TodoEvent::Ready,
            answer: None,
            ready: Some(change.clone()),
        });
    }

    /// A line on the Todo's thread by `author`.
    pub fn say(&mut self, todo: u32, author: &Actor, text: &str) -> Result<u32, Error> {
        let comment = self.store.add_comment(todo, author, text)?;
        self.commented.insert(todo);
        Ok(comment)
    }

    /// HU5: the holder asks; the user becomes the owner and the question opens.
    pub fn ask(&mut self, lease: &Lease, text: &str, choices: &[String]) -> Result<(), Error> {
        self.hand_to_user(lease.todo)?;
        let comment = self.say(lease.todo, &lease.holder, text)?;
        self.store.put_question(
            comment,
            lease.todo,
            &lease.holder,
            lease.hold,
            &Question {
                choices: choices.to_vec(),
                facts: Vec::new(),
                open: true,
            },
        )
    }
}
