//! Original program completion, independent of its output.

use super::*;

/// How long `kill` waits for the core to report the program gone.
const KILL_WAIT: Duration = Duration::from_secs(10);

impl Terminals {
    /// Wait for the original program to end, independently of PTY EOF and `terminal.exited`.
    /// Unknown (including malformed) or already-ended Terminals complete immediately. Completion
    /// is retained for late callers; concurrent callers and cancellation cannot consume it.
    /// As with `program_ended`, a failure to observe the child is treated as ended.
    pub async fn wait_program_ended(&self, id: &str) {
        let ended = parse_terminal_number(id).ok().and_then(|number| {
            let table = self.shared.table().ok()?;
            table.get(&number)?;
            self.shared
                .program_ends
                .locked("terminal program ends lock")
                .ok()?
                .get(&number)
                .cloned()
        });
        let Some(mut ended) = ended else {
            return;
        };
        // A reaper that closed without publishing has ended the program all the same.
        let _ = ended.wait_for(|ended| *ended).await;
    }

    /// Stop a running Terminal's program (SIGHUP, then SIGKILL if it lingers) and return once it is
    /// stopped. It stays listed as exited once `terminal.exited` is emitted. `NOT_FOUND` as for
    /// [`Terminals::write`], including a program that ended just before this call.
    pub async fn kill(&self, id: &str) -> Result<(), RpcError> {
        Ok(self.kill_in(id).await?)
    }

    pub(super) async fn kill_in(&self, id: &str) -> Result<(), Error> {
        self.kill_within(id, KILL_WAIT).await
    }

    async fn kill_within(&self, id: &str, wait: Duration) -> Result<(), Error> {
        let handle = self.running(id)?;
        // X9: a program that has ended is gone, whether or not its exit has been reported yet.
        if *handle.ended.borrow() {
            return Err(Error::not_found(format!("running terminal {id}")));
        }
        let number = parse_terminal_number(id)?;
        self.shared.mark_stopping(number, true);
        match handle
            .conn()?
            .call(
                "terminal.kill",
                serde_json::json!({"terminal": handle.core_id}),
            )
            .await
        {
            Ok(_) => {}
            Err(herdr::Error::Rpc(err)) if err.kind == "not_found" => {
                return Err(Error::not_found("running terminal"));
            }
            Err(err) => {
                self.shared.mark_stopping(number, false);
                return Err(Error::core(&err));
            }
        }
        let mut ended = handle.ended.clone();
        match tokio::time::timeout(wait, ended.wait_for(|ended| *ended)).await {
            Ok(result) => {
                result.map_err(Error::internal)?;
                Ok(())
            }
            Err(_) => {
                // TK9257: a program still flooding must not keep its feed from yielding.
                self.shared.mark_stopping(number, false);
                Err(Error::internal("the program did not stop"))
            }
        }
    }

    /// TK9257: `kill` with a shortened wait.
    #[cfg(feature = "test-support")]
    pub async fn kill_within_for_test(&self, id: &str, wait: Duration) -> Result<(), RpcError> {
        Ok(self.kill_within(id, wait).await?)
    }

    /// TK9257: whether the Terminal's feed is marked stopping.
    #[cfg(feature = "test-support")]
    pub fn is_stopping_for_test(&self, id: &str) -> bool {
        parse_terminal_number(id).is_ok_and(|number| self.shared.is_stopping(number))
    }

    /// Whether Terminal `id`'s program has ended, which can be before the Terminal is exited: a
    /// descendant holding the PTY open delays `terminal.exited` on Linux. An unknown Terminal has
    /// no program running either.
    pub async fn program_ended(&self, id: &str) -> bool {
        match self.running(id) {
            Ok(handle) => *handle.ended.borrow(),
            Err(_) => true,
        }
    }
}
