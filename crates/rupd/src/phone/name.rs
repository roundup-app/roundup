//! PH2: the name a phone reaches this Mac by, and the Bonjour record that answers to it.

use std::net::IpAddr;

/// `roundup.<user>.local`, the account name made URL-safe: `saad.shahd` is `saad-shahd`.
pub(crate) fn host_name(account: &str) -> Option<String> {
    let mut slug = String::new();
    for ch in account.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    (!slug.is_empty()).then(|| format!("roundup.{slug}.local"))
}

/// The Mac account that owns `dir`, read from its home path (`/Users/<account>/…`), since the
/// Daemon reads its environment only in `Observers::from_env`.
pub(crate) fn account_of(dir: &std::path::Path) -> Option<String> {
    let mut parts = dir.components().map(|part| part.as_os_str());
    parts.find(|part| *part == "Users" || *part == "home")?;
    Some(parts.next()?.to_string_lossy().into_owned())
}

pub(crate) fn host_of(dir: &std::path::Path) -> Option<String> {
    host_name(&account_of(dir)?)
}

/// Answers for `host` on the local network until dropped. The Mac's own `mDNSResponder` does
/// it, asked through `dns-sd -P`, so no second responder fights it for port 5353.
pub(crate) struct Bonjour(std::process::Child);

impl Bonjour {
    pub(crate) fn publish(host: &str, ip: IpAddr, port: u16) -> std::io::Result<Self> {
        std::process::Command::new("dns-sd")
            .args(["-P", "roundup", "_https._tcp", "local"])
            .arg(port.to_string())
            .arg(host)
            .arg(ip.to_string())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(Self)
    }
}

impl Drop for Bonjour {
    fn drop(&mut self) {
        drop(self.0.kill());
        drop(self.0.wait());
    }
}

/// PH16: how often the Mac's address is looked at.
pub(super) const LOOK: std::time::Duration = std::time::Duration::from_secs(2);

/// PH16: keeps `publish` answering with the address `address` reports now, publishing again
/// when it changes and withdrawing the name while there is none. `None` when `host` is `None`:
/// with the switch off nothing is published or watched.
pub(super) fn follow<G: Send + 'static>(
    host: Option<&str>,
    address: impl Fn() -> Option<IpAddr> + Send + 'static,
    publish: impl Fn(&str, IpAddr) -> Option<G> + Send + 'static,
) -> Option<super::Aborting> {
    let host = host?.to_owned();
    let mut published: Option<(IpAddr, G)> = None;
    Some(super::Aborting(tokio::spawn(async move {
        let mut tick = tokio::time::interval(LOOK);
        loop {
            tick.tick().await;
            let now = address();
            if published.as_ref().map(|(ip, _)| *ip) != now {
                drop(published.take());
                published = now.and_then(|ip| publish(&host, ip).map(|guard| (ip, guard)));
            }
        }
    })))
}

#[cfg(test)]
mod tests {
    use super::{follow, host_name, host_of};
    use std::net::IpAddr;
    use std::sync::{Arc, Mutex};

    type Seen = Arc<Mutex<Vec<IpAddr>>>;

    fn watch(host: Option<&str>) -> (Option<crate::phone::Aborting>, Arc<Mutex<IpAddr>>, Seen) {
        let ip = Arc::new(Mutex::new("192.168.1.5".parse().unwrap()));
        let seen = Seen::default();
        let (now, log) = (Arc::clone(&ip), Arc::clone(&seen));
        let task = follow(
            host,
            move || Some(*now.lock().unwrap()),
            move |_, ip| {
                log.lock().unwrap().push(ip);
                Some(())
            },
        );
        (task, ip, seen)
    }

    async fn pass(seconds: u64) {
        tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
    }

    #[tokio::test(start_paused = true)]
    async fn ph16_an_address_change_republishes_the_name_within_five_seconds() {
        let (_task, ip, seen) = watch(Some("roundup.a.local"));
        pass(1).await;
        let new: IpAddr = "10.0.0.7".parse().unwrap();
        *ip.lock().unwrap() = new;
        pass(5).await;
        assert_eq!(seen.lock().unwrap().last(), Some(&new));
        assert_eq!(seen.lock().unwrap().len(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn ph16_an_unchanged_address_republishes_nothing() {
        let (_task, _ip, seen) = watch(Some("roundup.a.local"));
        pass(30).await;
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn ph16_off_publishes_and_watches_nothing() {
        let (task, _ip, seen) = watch(None);
        pass(30).await;
        assert!(task.is_none());
        assert!(seen.lock().unwrap().is_empty());
    }

    #[test]
    fn ph2_the_name_is_the_account_made_url_safe() {
        assert_eq!(
            host_name("saad.shahd").as_deref(),
            Some("roundup.saad-shahd.local")
        );
        assert_eq!(host_name("Ana_B").as_deref(), Some("roundup.ana-b.local"));
        assert_eq!(host_name("..."), None);
        let home = std::path::Path::new("/Users/saad.shahd/Library/Application Support/x/phone");
        assert_eq!(host_of(home).as_deref(), Some("roundup.saad-shahd.local"));
    }
}
