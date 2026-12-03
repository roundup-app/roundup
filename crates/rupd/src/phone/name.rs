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

#[cfg(test)]
mod tests {
    use super::{host_name, host_of};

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
