use super::*;

pub(super) struct ScreenState {
    pub(super) parser: ScreenParser,
    pub(super) after: u64,
    /// X13: the last megabyte of output. Its own lock, taken after the parse and never while one waits on this one.
    pub(super) log: Arc<Mutex<output::Log>>,
    /// X16: where each reader's next `terminal.read` begins; it ends with the Terminal.
    pub(super) cursors: std::collections::HashMap<String, u64>,
    pub(super) snapshot_available: bool,
    pub(super) scrollback_rows: usize,
    pub(super) cols: u16,
    pub(super) rows: u16,
    /// X17: the program turned on mode 2031 and gets a notice when the scheme changes.
    pub(super) scheme_notices: bool,
    /// PS1–PS6: the records the program's reports made.
    pub(super) status: status::Mirror,
}

pub(super) enum ScreenParser {
    Pending,
    Active(Box<vt100::Parser<Seen>>),
    Failed,
}

impl ScreenState {
    /// A fresh mirror of a `cols` x `rows` Terminal, its log and counters at zero.
    pub(super) fn new(cols: u16, rows: u16) -> Self {
        let snapshot_available = snapshot_size_supported(cols, rows);
        let scrollback_rows = if snapshot_available {
            SNAPSHOT_SCROLLBACK.min(SNAPSHOT_MAX_HISTORY_CELLS / usize::from(cols))
        } else {
            0
        };
        Self {
            parser: ScreenParser::Pending,
            after: 0,
            log: Arc::default(),
            cursors: Default::default(),
            snapshot_available,
            scrollback_rows,
            cols,
            rows,
            scheme_notices: false,
            status: Default::default(),
        }
    }

    pub(super) fn ensure_parser(&mut self) -> Option<&mut vt100::Parser<Seen>> {
        if matches!(&self.parser, ScreenParser::Pending) {
            let (rows, cols, scrollback) = if self.snapshot_available {
                (self.rows, self.cols, self.scrollback_rows)
            } else {
                (TITLE_ROWS, TITLE_COLS, 0)
            };
            self.parser = ScreenParser::Active(Box::new(vt100::Parser::new_with_callbacks(
                rows,
                cols,
                scrollback,
                Seen::default(),
            )));
        }
        match &mut self.parser {
            ScreenParser::Active(parser) => Some(parser),
            ScreenParser::Pending | ScreenParser::Failed => None,
        }
    }
}

/// State shared with each Terminal's reader thread.
#[derive(Default)]
pub(super) struct Seen {
    pub(super) titles: Vec<String>,
    pub(super) requests: Vec<scheme::Request>,
}

impl vt100::Callbacks for Seen {
    fn set_window_title(&mut self, _: &mut vt100::Screen, title: &[u8]) {
        self.titles
            .push(String::from_utf8_lossy(title).into_owned());
    }

    fn unhandled_csi(
        &mut self,
        _: &mut vt100::Screen,
        first: Option<u8>,
        second: Option<u8>,
        params: &[&[u16]],
        last: char,
    ) {
        self.requests
            .extend(scheme::from_csi(first, second, params, last));
    }

    /// vt100 splits an OSC on every `;` and only reports a title that is a single piece, so a
    /// title containing `;` arrives here and would otherwise be dropped.
    fn unhandled_osc(&mut self, _: &mut vt100::Screen, params: &[&[u8]]) {
        if let [b"0" | b"2", pieces @ ..] = params {
            self.titles
                .push(String::from_utf8_lossy(&pieces.join(&b';')).into_owned());
        }
        self.requests.extend(scheme::from_osc(params));
    }
}

pub(super) fn formatted_snapshot(screen: &vt100::Screen) -> Result<Vec<u8>, Error> {
    let visible = screen.state_formatted();
    let alternate = screen.alternate_screen();
    let prefix = if alternate {
        b"\x1b[?1049h".as_slice()
    } else {
        &[]
    };
    if prefix.len() + visible.len() > SNAPSHOT_MAX_BYTES {
        return Err(Error::conflict(
            "terminal visible screen exceeds snapshot limit",
        ));
    }

    let mut history = Vec::new();
    if !alternate {
        let mut prior = screen.clone();
        prior.set_scrollback(SNAPSHOT_SCROLLBACK);
        let count = prior.scrollback();
        let (_, cols) = prior.size();
        for offset in (1..=count).rev() {
            prior.set_scrollback(offset);
            let row = prior.rows(0, cols).next().unwrap_or_default();
            let mut line = row.into_bytes();
            line.extend_from_slice(b"\r\n");
            history.push(line);
        }
    }
    let mut total = prefix.len() + visible.len() + history.iter().map(Vec::len).sum::<usize>();
    while total > SNAPSHOT_MAX_BYTES {
        total -= history.remove(0).len();
    }
    let mut data = Vec::with_capacity(total);
    data.extend_from_slice(prefix);
    for line in history {
        data.extend_from_slice(&line);
    }
    data.extend_from_slice(&visible);
    Ok(data)
}

pub(super) fn snapshot_size_supported(cols: u16, rows: u16) -> bool {
    u32::from(cols) * u32::from(rows) <= SNAPSHOT_MAX_CELLS
}

impl Terminals {
    /// Z3788a: bounded raw output for the original Terminal, at one authoritative cut.
    pub fn catch_up(
        &self,
        params: &contracts::terminal::CatchUpParams,
    ) -> Result<contracts::terminal::CatchUp, RpcError> {
        Ok(self.catch_up_in(params)?)
    }

    fn catch_up_in(
        &self,
        params: &contracts::terminal::CatchUpParams,
    ) -> Result<contracts::terminal::CatchUp, Error> {
        use contracts::terminal::CatchUp;
        let number = parse_terminal_number(&params.id)?;
        let table = self.shared.table()?;
        let entry = table
            .get(&number)
            .ok_or_else(|| Error::not_found(format!("terminal {}", params.id)))?;
        if entry.info.incarnation != params.incarnation {
            return Err(Error::conflict(
                "original Terminal is no longer available in this Project",
            ));
        }
        let log = Arc::clone(&entry.screen.locked("terminal screen lock")?.log);
        let id = entry.info.id.clone();
        let incarnation = entry.info.incarnation.clone();
        drop(table);
        let log = log.locked("terminal log lock")?;
        let data = log.raw(params.after)?;
        let after = log.end();
        if params.after < log.start() {
            return Ok(CatchUp::Gap {
                id,
                incarnation,
                from: log.start(),
                after,
            });
        }
        Ok(CatchUp::Contiguous {
            id,
            incarnation,
            from: params.after,
            after,
            data: STANDARD.encode(data),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contracts::terminal::{CatchUp, CatchUpParams};

    /// A seeded session: colours, cursor moves, a resize and an alternate screen.
    fn session() -> Vec<Vec<u8>> {
        let mut seed = 0x8932_u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as u8
        };
        let mut chunks = Vec::new();
        for line in 0..40 {
            let word: String = (0..8).map(|_| char::from(b'a' + next() % 26)).collect();
            chunks.push(format!("\x1b[3{}m{line} {word}\x1b[0m\r\n", next() % 8).into_bytes());
        }
        chunks.push(b"\x1b[2;5H\x1b[1;4;32mmoved\x1b[0m\x1b[K".to_vec());
        chunks.push(b"\x1b[8;30;100t".to_vec());
        chunks.push(b"\x1b[?1049h\x1b[2J\x1b[Halternate \xe2\x9c\x93\x1b[?1049l".to_vec());
        chunks.push((0..64).map(|_| next()).collect());
        chunks
    }

    #[test]
    fn tl8932e_catch_up_matches_the_recorded_reply() {
        let dir = tempfile::tempdir().unwrap();
        let terminals = Terminals::open(dir.path(), rpc::Bus::new()).unwrap();
        let id = terminals.open_read_only("8932", 80, 24).unwrap();
        for chunk in session() {
            terminals.append(&id, &chunk).unwrap();
        }
        let incarnation = futures_lite_block(terminals.list()).remove(0).incarnation;
        let reply = terminals
            .catch_up(&CatchUpParams {
                id,
                incarnation,
                after: 0,
            })
            .unwrap();
        let CatchUp::Contiguous {
            from, after, data, ..
        } = reply
        else {
            panic!("a gap")
        };
        let recorded: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/tl8932e_reply.json")).unwrap();
        assert_eq!(
            serde_json::json!({"from": from, "after": after, "data": data}),
            recorded
        );
    }

    fn futures_lite_block<T>(future: impl std::future::Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(future)
    }
}
