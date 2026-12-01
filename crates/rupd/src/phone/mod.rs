//! PH1 to PH7, PH10: the phone server, which answers a phone on the local network over HTTPS only.

mod access;
mod authority;
mod desk;
#[cfg(test)]
mod desk_tests;
mod hidden;
mod hub;
#[cfg(test)]
mod seam_tests;
mod serve;
#[cfg(test)]
mod tests;
pub(crate) mod wire;

pub(crate) use access::{Access, Clock, Ranges};
pub(crate) use authority::Authority;
pub(crate) use desk::Desk;
pub(crate) use hidden::Flags;
pub(crate) use hub::Hub;

use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The port a phone is pointed at.
const PORT: u16 = 7443;

/// Ends its task when dropped.
pub(crate) struct Aborting(pub(crate) tokio::task::JoinHandle<()>);

impl Drop for Aborting {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Starts what tells the hub of list changes, for as long as the server is on.
pub(crate) type Feed = Arc<dyn Fn(Arc<Hub>) -> Aborting + Send + Sync>;

/// PH1: the switch, and the server it keeps open while on.
pub(crate) struct Phone {
    dir: PathBuf,
    bind: SocketAddr,
    ranges: Ranges,
    access: Arc<Access>,
    hub: Arc<Hub>,
    desk: Arc<Desk>,
    flags: Arc<Flags>,
    feed: Feed,
    server: parking_lot::Mutex<Option<(serve::Server, Aborting)>>,
}

impl Phone {
    /// Nothing is opened here: `start` does that when the switch is on.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn with_access(
        dir: &Path,
        bind: SocketAddr,
        ranges: Ranges,
        access: Arc<Access>,
        hub: Arc<Hub>,
        desk: Arc<Desk>,
        flags: Arc<Flags>,
        feed: Feed,
    ) -> Self {
        Self {
            dir: dir.to_owned(),
            bind,
            ranges,
            access,
            hub,
            desk,
            flags,
            feed,
            server: parking_lot::Mutex::new(None),
        }
    }

    /// The server the Daemon runs: its Terminals' output and its bus's Status events, and its
    /// Project's Rail for the page.
    pub(crate) fn of_daemon(
        dir: &Path,
        hidden_file: &Path,
        project: &str,
        live: wire::Live,
    ) -> Self {
        let hub = Hub::new(
            Arc::new(wire::Frames),
            Arc::new(wire::Output14(Arc::clone(&live.terminals))),
        );
        let access = Arc::new(Access::new(Clock::new()));
        let bus = live.bus.clone();
        let announce = bus.clone();
        access.on_change(Arc::new(move || {
            announce.emit(
                contracts::Actor::daemon(),
                contracts::EventData::PhoneChanged,
            );
        }));
        let flags = Arc::new(Flags::open(hidden_file));
        let hidden: desk::Hidden = {
            let flags = Arc::clone(&flags);
            let rail = Arc::clone(&live.rail);
            // A Rail that cannot be read hides everything, since no parent is known.
            Arc::new(move |id| {
                !flags.is_empty() && rail.tree().map_or(true, |tree| flags.covers(&tree, id))
            })
        };
        let desk = Desk::new(
            project,
            Arc::new(live),
            Arc::clone(&hub),
            Arc::clone(&access),
            Arc::clone(&hidden),
        );
        Self::with_access(
            dir,
            SocketAddr::from(([0, 0, 0, 0], PORT)),
            Ranges::private(),
            access,
            hub,
            desk,
            flags,
            wire::status_feed(bus, hidden),
        )
    }

    fn switch_file(&self) -> PathBuf {
        self.dir.join("enabled")
    }

    pub(crate) fn enabled(&self) -> bool {
        self.switch_file().exists()
    }

    /// PH1: listens when the switch was kept on; opens no port otherwise.
    pub(crate) async fn start(&self) -> io::Result<()> {
        if self.enabled() {
            self.listen().await?;
        }
        Ok(())
    }

    /// PH1: the switch on is kept in `dir`, so a restart listens again.
    pub(crate) async fn turn_on(&self) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        self.listen().await?;
        std::fs::write(self.switch_file(), b"")
    }

    /// PH1: closes the port and signs every phone out.
    pub(crate) fn turn_off(&self) -> io::Result<()> {
        match std::fs::remove_file(self.switch_file()) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
            _ => {}
        }
        self.server.lock().take();
        self.access.sign_out_all();
        Ok(())
    }

    async fn listen(&self) -> io::Result<()> {
        if self.server.lock().is_some() {
            return Ok(());
        }
        let authority = Authority::open(&self.dir)?;
        let server = serve::Server::start(
            self.bind,
            &authority,
            serve::Shared {
                access: Arc::clone(&self.access),
                ranges: self.ranges.clone(),
                hub: Arc::clone(&self.hub),
                desk: Arc::clone(&self.desk),
                certificate: authority.der().to_vec(),
            },
        )
        .await?;
        let feed = (self.feed)(Arc::clone(&self.hub));
        *self.server.lock() = Some((server, feed));
        Ok(())
    }

    /// Where the server listens now, when the switch is on.
    pub(crate) fn address(&self) -> Option<SocketAddr> {
        self.server
            .lock()
            .as_ref()
            .map(|(server, _)| server.address())
    }

    pub(crate) fn access(&self) -> &Arc<Access> {
        &self.access
    }

    /// PH2: Add a phone: opens the download window and issues a Sign in code.
    pub(crate) fn add(&self) -> io::Result<contracts::phone::PhoneAdd> {
        let port = self
            .address()
            .ok_or_else(|| io::Error::other("Answer from your phone is off"))?
            .port();
        let host = serve::local_address().map_or_else(
            || "localhost".to_owned(),
            |ip| match ip {
                std::net::IpAddr::V4(v4) => v4.to_string(),
                std::net::IpAddr::V6(v6) => format!("[{v6}]"),
            },
        );
        let fingerprint = self.fingerprint()?;
        self.access.open_download();
        let sign_in_code = self.access.issue_code();
        Ok(contracts::phone::PhoneAdd {
            certificate_url: format!("http://{host}:{port}/roundup.crt"),
            sign_in_url: format!("https://{host}:{port}/signin?code={sign_in_code}"),
            sign_in_code,
            fingerprint,
        })
    }

    /// PH2, PH8: Sign out and Disconnect phone name a phone that is signed in.
    pub(crate) async fn disconnect(&self, id: u32) -> bool {
        if !self.access.phones().iter().any(|phone| phone.id == id) {
            return false;
        }
        self.desk.end(id).await;
        true
    }

    /// PH8: each phone with an Agent's Terminal open.
    pub(crate) fn looking(&self) -> Vec<contracts::phone::PhoneLook> {
        let phones = self.access.phones();
        self.desk
            .looking()
            .into_iter()
            .filter_map(|(id, agent)| {
                let phone = phones.iter().find(|phone| phone.id == id)?;
                Some(contracts::phone::PhoneLook {
                    phone: id,
                    name: phone.label.clone(),
                    agent,
                })
            })
            .collect()
    }

    pub(crate) fn hidden(&self) -> Vec<String> {
        self.flags.list()
    }

    /// PH9: the node and every node under it are hidden, or shown again; a phone viewing one is
    /// disconnected at once.
    pub(crate) async fn set_hidden(&self, node: &str, on: bool) -> io::Result<()> {
        self.flags.set(node, on)?;
        self.desk.end_hidden().await;
        self.access.changed();
        Ok(())
    }

    /// PH2: the SHA-256 fingerprint Settings › Phone shows.
    pub(crate) fn fingerprint(&self) -> io::Result<String> {
        Ok(Authority::open(&self.dir)?.fingerprint())
    }
}

/// A signed-in phone, as Settings › Phone lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedIn {
    pub id: u32,
    pub label: String,
    /// The Agent whose Terminal it has open.
    pub open: Option<contracts::phone::PhoneOpen>,
    pub last_seen: std::time::Duration,
}

impl crate::Daemon {
    pub(crate) fn phone(&self) -> &Arc<Phone> {
        self.phone.get_or_init(|| {
            let global = crate::data::naming_path(&self.data_dir);
            let dir = global.parent().unwrap_or(&self.data_dir).join("phone");
            let name = self.project.file_name().map_or_else(
                || "Project".into(),
                |name| name.to_string_lossy().into_owned(),
            );
            let live = wire::Live {
                rail: Arc::clone(&self.rail),
                terminals: Arc::clone(&self.terminals),
                agents: self.modules.get("agent").cloned(),
                bus: self.bus.clone(),
                touches: Arc::clone(&self.touches),
                project: self.project.clone(),
            };
            let hidden_file = self.data_dir.join("phone-hidden");
            Arc::new(Phone::of_daemon(&dir, &hidden_file, &name, live))
        })
    }

    /// PH1: listens when the owner kept the switch on; with it off, opens no port and starts no task.
    pub async fn start_phone(&self) -> io::Result<()> {
        self.phone().start().await
    }

    /// PH1: Settings › Phone's switch.
    pub async fn set_phone_access(&self, on: bool) -> io::Result<()> {
        if on {
            self.phone().turn_on().await
        } else {
            self.phone().turn_off()
        }
    }

    /// PH2: Add a phone opens; the certificate may be downloaded for 2 minutes.
    pub fn open_phone_download(&self) {
        self.phone().access().open_download();
    }

    /// PH2: a one-time code for the Sign in QR code, good for 2 minutes.
    pub fn phone_sign_in_code(&self) -> String {
        self.phone().access().issue_code()
    }

    /// PH2: the certificate's SHA-256 fingerprint.
    pub fn phone_fingerprint(&self) -> io::Result<String> {
        self.phone().fingerprint()
    }

    /// PH2: where the phone server listens, when it is on.
    pub fn phone_address(&self) -> Option<SocketAddr> {
        self.phone().address()
    }

    /// PH2: every signed-in phone.
    pub fn signed_in_phones(&self) -> Vec<SignedIn> {
        self.phone().access().phones()
    }

    /// PH2: ends that phone's session only.
    pub fn sign_out_phone(&self, id: u32) -> bool {
        self.phone().access().sign_out(id)
    }
}
