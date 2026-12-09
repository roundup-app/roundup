//! A8666a: the Card asks a row keeps.

use super::*;

impl Rail {
    /// A8666a: replace `id`'s Card asks; a no-op write is skipped so `agents.db` keeps its revision.
    pub fn record_card_asks(
        &mut self,
        id: AgentId,
        asks: &[contracts::agent::CardAsk],
    ) -> Result<bool, StoreError> {
        let json = serde_json::to_string(asks)?;
        let kept: Option<Option<String>> = self
            .db
            .query_row(
                "SELECT card_asks FROM nodes WHERE id = ?",
                params![id.get()],
                |row| row.get(0),
            )
            .optional()?;
        match kept {
            None => Err(StoreError::not_found(GONE_AGENT)),
            Some(Some(kept)) if kept == json => Ok(false),
            Some(_) => {
                self.db.execute(
                    "UPDATE nodes SET card_asks = ? WHERE id = ?",
                    params![json, id.get()],
                )?;
                Ok(true)
            }
        }
    }
}
