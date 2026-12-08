//! TL8932d: the live Terminals in a flat array, addressed by a slot handle.
//!
//! A task that outlives its lookups holds the [`Slot`] it was given when its Terminal opened, and
//! indexes the array with it. A slot freed by `remove` is reused by a later Terminal under a new
//! generation, so the old handle is refused instead of reaching the newcomer.

/// Where a Terminal sits in a [`Table`], and which occupant of that place it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    index: u32,
    generation: u32,
}

impl Slot {
    /// A handle no Terminal holds, for a test that feeds a Terminal the table does not list.
    #[cfg(test)]
    pub(crate) fn dangling() -> Self {
        Self {
            index: u32::MAX,
            generation: 0,
        }
    }
}

struct Cell<T> {
    generation: u32,
    live: Option<(u64, T)>,
}

pub(crate) struct Table<T> {
    cells: Vec<Cell<T>>,
    #[cfg(test)]
    lookups: std::sync::atomic::AtomicUsize,
}

impl<T> Default for Table<T> {
    fn default() -> Self {
        Self {
            cells: Vec::new(),
            #[cfg(test)]
            lookups: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

impl<T> Table<T> {
    pub(crate) fn insert(&mut self, number: u64, value: T) -> Slot {
        let taken = self.slot(number).map(|found| found.index as usize);
        let at = taken.or_else(|| self.cells.iter().position(|cell| cell.live.is_none()));
        if let Some((index, cell)) = at.and_then(|at| Some((at, self.cells.get_mut(at)?))) {
            if taken.is_none() {
                cell.generation = cell.generation.wrapping_add(1);
            }
            cell.live = Some((number, value));
            return Slot {
                index: index as u32,
                generation: cell.generation,
            };
        }
        self.cells.push(Cell {
            generation: 0,
            live: Some((number, value)),
        });
        Slot {
            index: self.cells.len() as u32 - 1,
            generation: 0,
        }
    }

    /// The slot of Terminal `number`, for the one lookup an RPC's string id needs.
    pub(crate) fn slot(&self, number: u64) -> Option<Slot> {
        #[cfg(test)]
        self.lookups
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.cells.iter().enumerate().find_map(|(index, cell)| {
            let (live, _) = cell.live.as_ref()?;
            (*live == number).then_some(Slot {
                index: index as u32,
                generation: cell.generation,
            })
        })
    }

    pub(crate) fn at(&self, slot: Slot) -> Option<&T> {
        let cell = self.cells.get(slot.index as usize)?;
        (cell.generation == slot.generation)
            .then(|| cell.live.as_ref().map(|(_, value)| value))
            .flatten()
    }

    pub(crate) fn at_mut(&mut self, slot: Slot) -> Option<&mut T> {
        let cell = self.cells.get_mut(slot.index as usize)?;
        (cell.generation == slot.generation)
            .then(|| cell.live.as_mut().map(|(_, value)| value))
            .flatten()
    }

    pub(crate) fn get(&self, number: &u64) -> Option<&T> {
        self.at(self.slot(*number)?)
    }

    pub(crate) fn get_mut(&mut self, number: &u64) -> Option<&mut T> {
        let slot = self.slot(*number)?;
        self.at_mut(slot)
    }

    pub(crate) fn remove(&mut self, number: &u64) -> Option<T> {
        let slot = self.slot(*number)?;
        self.cells
            .get_mut(slot.index as usize)?
            .live
            .take()
            .map(|(_, value)| value)
    }

    /// The Terminals in number order; the cold paths (listing, claiming) read them so.
    pub(crate) fn iter(&self) -> std::vec::IntoIter<(&u64, &T)> {
        let mut live: Vec<_> = self
            .cells
            .iter()
            .filter_map(|cell| cell.live.as_ref().map(|(number, value)| (number, value)))
            .collect();
        live.sort_by_key(|(number, _)| **number);
        live.into_iter()
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &T> {
        self.iter().map(|(_, value)| value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tl8932d_slot_handles_address_live_terminals() {
        let mut table = Table::default();
        let slots: Vec<Slot> = (1..=10).map(|n| table.insert(n, n * 100)).collect();
        for (n, slot) in (1..=10).zip(&slots) {
            assert_eq!(table.at(*slot), Some(&(n * 100)));
        }
        let closed = slots[3];
        assert_eq!(table.remove(&4), Some(400));
        assert_eq!(
            table.at(closed),
            None,
            "a closed Terminal's handle is refused"
        );
        let reused = table.insert(11, 1100);
        assert_eq!(reused.index, closed.index, "the freed slot is reused");
        assert_eq!(
            table.at(closed),
            None,
            "the old handle does not reach the newcomer"
        );
        assert_eq!(table.at(reused), Some(&1100));
        assert_eq!(
            table.iter().map(|(number, _)| *number).collect::<Vec<_>>(),
            [1, 2, 3, 5, 6, 7, 8, 9, 10, 11]
        );
    }

    #[tokio::test]
    async fn tl9170a_tasks_hold_the_slot_handle() {
        let dir = tempfile::tempdir().unwrap();
        let terminals = crate::Terminals::open(dir.path(), rpc::Bus::new()).unwrap();
        let ids: Vec<String> = (0..16)
            .map(|n| terminals.open_read_only(&n.to_string(), 80, 24).unwrap())
            .collect();
        let target = ids[11].clone();
        let number: u64 = target.parse().unwrap();
        let (slot, screen, output) = grab(&terminals, number);
        let mut queued = make_writable(&terminals, number).await;
        let before = lookups(&terminals);
        for n in 0..1000 {
            let chunk = format!("chunk {n}\r\n");
            crate::stream::publish(
                &terminals.shared,
                number,
                slot,
                chunk.as_bytes(),
                &std::sync::OnceLock::new(),
                &screen,
                &output,
            )
            .unwrap();
        }
        assert_eq!(
            lookups(&terminals) - before,
            0,
            "the output task re-looked-up"
        );
        let log = screen.lock().unwrap().log.clone();
        let tail = log.lock().unwrap().raw(0).unwrap();
        assert!(String::from_utf8_lossy(&tail).contains("chunk 999"));

        let mut typed = Vec::new();
        for n in 0..1000u32 {
            let key = [b'a' + (n % 26) as u8];
            terminals.write_at(&target, &key, 0.0).unwrap();
            let Ok(crate::Input::Bytes(bytes, _)) = queued.try_recv() else {
                panic!("key {n} was not queued for the addressed Terminal")
            };
            typed.extend_from_slice(&bytes);
        }
        assert!(
            lookups(&terminals) - before <= 1,
            "the input task re-looked-up"
        );
        let expected: Vec<u8> = (0..1000u32).map(|n| b'a' + (n % 26) as u8).collect();
        assert_eq!(typed, expected);
    }

    #[tokio::test]
    async fn tl9170b_held_handle_is_refused_after_reuse() {
        let dir = tempfile::tempdir().unwrap();
        let terminals = crate::Terminals::open(dir.path(), rpc::Bus::new()).unwrap();
        let old = terminals.open_read_only("old", 80, 24).unwrap();
        let old_number: u64 = old.parse().unwrap();
        let (slot, screen, output) = grab(&terminals, old_number);
        let mut old_queued = make_writable(&terminals, old_number).await;
        terminals.write_at(&old, b"k", 0.0).unwrap();
        assert!(old_queued.try_recv().is_ok());
        terminals.shared.table().unwrap().remove(&old_number);
        let fresh = terminals.open_read_only("new", 80, 24).unwrap();
        let fresh_number: u64 = fresh.parse().unwrap();
        let (fresh_slot, ..) = grab(&terminals, fresh_number);
        assert_eq!(fresh_slot.index, slot.index, "the freed slot is reused");
        let mut fresh_queued = make_writable(&terminals, fresh_number).await;

        let mut events = terminals.subscribe_in(&fresh).unwrap();
        crate::stream::publish(
            &terminals.shared,
            old_number,
            slot,
            b"\x1b]0;stale\x07",
            &std::sync::OnceLock::new(),
            &screen,
            &output,
        )
        .unwrap();
        assert!(
            events.try_recv().is_err(),
            "the newcomer saw the old chunk's title"
        );
        assert_eq!(
            terminals
                .shared
                .table()
                .unwrap()
                .at(fresh_slot)
                .unwrap()
                .info
                .title,
            None
        );
        let refused = terminals.write_to(slot, &old, b"k", 0.0).unwrap_err();
        assert!(refused.to_string().contains("running terminal"));
        let refused = terminals.write_at(&old, b"k", 0.0).unwrap_err();
        assert!(refused.to_string().contains("running terminal"));
        assert!(
            fresh_queued.try_recv().is_err(),
            "the newcomer got a stale key"
        );
        terminals.write_at(&fresh, b"n", 0.0).unwrap();
        assert!(fresh_queued.try_recv().is_ok());
    }

    /// Give Terminal `number` a program handle whose queued input the test reads back.
    async fn make_writable(
        terminals: &crate::Terminals,
        number: u64,
    ) -> tokio::sync::mpsc::Receiver<crate::Input> {
        use std::sync::{Arc, Mutex};
        let conn = Arc::new(
            crate::host::tests::fake_core(Vec::new(), serde_json::json!({"exit_code": 0})).await,
        );
        let stream = conn.attach("t", 80, 24, 0).await.unwrap();
        let (input, queued) = tokio::sync::mpsc::channel(crate::WRITE_BACKLOG);
        let (_ended, program_ended) = tokio::sync::watch::channel(false);
        let mut table = terminals.shared.table().unwrap();
        let entry = table.get_mut(&number).unwrap();
        entry.read_only = false;
        entry.handle = Some(Arc::new(crate::Handle {
            link: Arc::new(Mutex::new(crate::Link {
                conn: Arc::clone(&conn),
                tx: stream.sender(),
            })),
            core_id: "t".to_owned(),
            machine: None,
            input,
            ended: program_ended,
            recorder: Arc::new(std::sync::OnceLock::new()),
        }));
        queued
    }

    type Grabbed = (
        Slot,
        std::sync::Arc<std::sync::Mutex<crate::ScreenState>>,
        tokio::sync::broadcast::Sender<crate::Chunk>,
    );

    fn grab(terminals: &crate::Terminals, number: u64) -> Grabbed {
        let table = terminals.shared.table().unwrap();
        let slot = table.slot(number).unwrap();
        let entry = table.at(slot).unwrap();
        (
            slot,
            std::sync::Arc::clone(&entry.screen),
            entry.output.clone().unwrap(),
        )
    }

    fn lookups(terminals: &crate::Terminals) -> usize {
        let table = terminals.shared.table().unwrap();
        table.lookups.load(std::sync::atomic::Ordering::Relaxed)
    }
}
