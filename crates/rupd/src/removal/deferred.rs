//! IA8643d: the stops and deletions a removal runs after its reply.

use contracts::Actor;
use rpc::RpcError;

use super::retained;
use crate::Daemon;

impl Daemon {
    /// IA8643d: stop and delete what a removal left, after its reply when the Daemon can outlive
    /// the request; a failure restores the removal's rows.
    pub(super) async fn finish_deferred(
        &self,
        actor: &Actor,
        operation: &str,
        deferred: agents::Deferred,
    ) {
        let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) else {
            self.restore_after(actor, operation, deferred.finish().await)
                .await;
            return;
        };
        let (actor, operation) = (actor.clone(), operation.to_owned());
        tokio::spawn(async move {
            let finished = deferred.finish().await;
            me.restore_after(&actor, &operation, finished).await;
        });
    }

    async fn restore_after(
        &self,
        actor: &Actor,
        operation: &str,
        finished: Result<(), Vec<(String, RpcError)>>,
    ) {
        let Err(failures) = finished else { return };
        for (id, err) in &failures {
            eprintln!("daemon: removal {operation} of {id} failed after its reply: {err}");
        }
        let restored = match self.agents.rail_deletion(actor, operation) {
            Ok(Some(receipt)) => match retained(&receipt) {
                Ok(deletion) => {
                    let p = contracts::agent::DeletionParams {
                        project: deletion.project.clone(),
                        operation: operation.to_owned(),
                    };
                    self.rail_removal(actor, p, true).await.map(|_| ())
                }
                Err(err) => Err(err),
            },
            Ok(None) => Ok(()),
            Err(err) => Err(err),
        };
        if let Err(err) = restored {
            eprintln!("daemon: could not restore removal {operation}: {err}");
            return;
        }
        // AF8717g: one line, no folder, git or branch word.
        self.bus.emit(
            actor.clone(),
            contracts::EventData::RailRemovalFailed {
                operation: operation.to_owned(),
                ids: failures
                    .into_iter()
                    .map(|(id, _)| id)
                    .filter(|id| !id.is_empty())
                    .collect(),
                text: "Couldn't finish removing it. It is back on the Rail; try again.".to_owned(),
            },
        );
    }
}
