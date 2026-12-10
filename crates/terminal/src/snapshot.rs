//! `terminal.snapshot`: a Terminal's last screen and the output offset it represents.

use super::*;

impl Terminals {
    /// Return the Terminal's last screen and the output offset represented by it, from one cut.
    pub fn snapshot(&self, id: &str) -> Result<Snapshot, RpcError> {
        Ok(self.snapshot_in(id)?)
    }

    fn snapshot_in(&self, id: &str) -> Result<Snapshot, Error> {
        let screen = self.screen(id)?;
        let mut state = screen.locked("terminal screen lock")?;
        if !state.snapshot_available {
            return Err(Error::conflict(format!(
                "terminal {id} screen is too large to snapshot"
            )));
        }
        let after = Self::settled_after(&state)?;
        let parser = state
            .ensure_parser()
            .ok_or_else(|| Error::internal("terminal screen parser stopped"))?;
        let (rows, cols) = parser.screen().size();
        let data = screen::formatted_snapshot(parser.screen())?;
        let pictures = self.pictures_in(id, &state)?;
        Ok(Snapshot {
            cols,
            rows,
            after,
            data: STANDARD.encode(data),
            pictures,
        })
    }

    /// U5984d: the pictures the retained log references; every other file of the Terminal goes.
    fn pictures_in(
        &self,
        id: &str,
        state: &ScreenState,
    ) -> Result<Option<BTreeMap<String, String>>, Error> {
        // Locked through the sweep, so a cutter's push, which precedes its file write, waits for it.
        // Taken before the log: `publish` logs an OSC before its file leaves this list.
        let unpublished = state.unpublished.locked("terminal picture lock")?;
        let log = state.log.locked("terminal log lock")?;
        let live = pictures::referenced(&log.raw(log.start())?);
        let number = parse_terminal_number(id)?;
        let mut keep: Vec<_> = live.values().cloned().collect();
        keep.extend(unpublished.iter().cloned());
        pictures::sweep(&self.shared.pictures.join(number.to_string()), &keep);
        drop(unpublished);
        Ok((!live.is_empty()).then(|| {
            live.into_iter()
                .map(|(id, path)| (id, path.to_string_lossy().into_owned()))
                .collect()
        }))
    }

    /// U5984d: a removed Terminal's picture files go with it.
    pub(super) fn remove_pictures(&self, number: u64) {
        let _ = std::fs::remove_dir_all(self.shared.pictures.join(number.to_string()));
    }
}
