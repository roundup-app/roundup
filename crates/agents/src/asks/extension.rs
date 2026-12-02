//! EP19: an Ask to an Extension's Mode, and the attestation of the call that sent it.
use super::*;

tokio::task_local! {
    static ATTESTED: bool;
}

/// EP19: runs `ask.send` knowing whether its connection is the attested App's.
pub async fn with_attestation<F: std::future::Future>(attested: bool, call: F) -> F::Output {
    ATTESTED.scope(attested, call).await
}

/// EP19: what the Daemon's Extension host offers an Ask.
#[async_trait]
pub trait ExtensionModes: Send + Sync {
    /// Each loaded Extension's Mode as `(Rail node id, name)`.
    fn modes(&self) -> Vec<(String, String)>;
    /// Writes the `ask` frame to the Extension of Mode `mode`; the cause when it cannot.
    async fn deliver(&self, mode: &str, text: &str, item: Option<&str>) -> Result<(), String>;
    /// HU7: answers Todo `todo`'s open question from Extension `mode` with `text`; `Ok(false)` when
    /// that Extension has none open there.
    async fn answer_open(&self, _mode: &str, _todo: &str, _text: &str) -> Result<bool, String> {
        Ok(false)
    }
}

/// Where the Daemon binds its Extension host once it can serve one.
#[derive(Clone, Default)]
pub struct ExtensionSlot(pub(super) Arc<std::sync::OnceLock<Arc<dyn ExtensionModes>>>);

impl ExtensionSlot {
    pub fn bind(&self, modes: Arc<dyn ExtensionModes>) {
        let _ = self.0.set(modes);
    }
}

impl Intake {
    /// Remembers that the `ask.send` now running came on the attested App's connection.
    pub(super) fn note_attestation(&self, id: &str) -> Result<(), RpcError> {
        if ATTESTED.try_with(|attested| *attested).unwrap_or(false) {
            lock(&self.attested, "attested Asks")?.insert(id.to_owned());
        }
        Ok(())
    }

    /// The part for `ask` when its one `@` token names an Extension's Mode, delivered now.
    pub(super) async fn ask_to_extension(
        &self,
        ask: &Ask,
        rail: &[RailNode],
        scope: Option<&tokens::Scope>,
        attested: bool,
    ) -> Result<Option<Part>, RpcError> {
        let Some(host) = self.extensions.0.get() else {
            return Ok(None);
        };
        let Some(mode) = tokens::read_mode(&ask.text, rail, scope, &host.modes()) else {
            return Ok(None);
        };
        Ok(Some(self.send_to_mode(host.as_ref(), mode, attested).await))
    }

    /// A part Placement placed on an Extension: its token and item cut as for a lone `@<name>`, then delivered.
    pub(super) async fn deliver_placed(
        &self,
        part: Part,
        modes: &[(String, String)],
        attested: bool,
    ) -> Part {
        let (Place::Extension { extension, .. }, Some(host)) =
            (&part.placement, self.extensions.0.get())
        else {
            return part;
        };
        let own: Vec<_> = modes
            .iter()
            .filter(|(id, _)| id == extension)
            .cloned()
            .collect();
        let mode = tokens::read_mode(&part.text, &[], None, &own).unwrap_or(tokens::ModeAsk {
            mode: extension.clone(),
            text: part.text.clone(),
            item: None,
        });
        self.send_to_mode(host.as_ref(), mode, attested).await
    }

    async fn send_to_mode(
        &self,
        host: &dyn ExtensionModes,
        mode: tokens::ModeAsk,
        attested: bool,
    ) -> Part {
        let sent = if attested {
            let answered = match mode.item.as_deref() {
                Some(item) => host.answer_open(&mode.mode, item, &mode.text).await,
                None => Ok(false),
            };
            match answered {
                Ok(true) => Ok(()),
                Ok(false) => {
                    host.deliver(&mode.mode, &mode.text, mode.item.as_deref())
                        .await
                }
                Err(cause) => Err(cause),
            }
        } else {
            Err(
                "not attested: only the App's own connection may send an Ask to an Extension"
                    .into(),
            )
        };
        let (state, reason) = match sent {
            Ok(()) => (State::Typed, None),
            Err(cause) => (State::Failed, Some(cause)),
        };
        Part {
            text: mode.text,
            placement: Place::Extension {
                extension: mode.mode,
                item: mode.item,
            },
            state,
            reason,
        }
    }
}
