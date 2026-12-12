use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use contracts::share::{KnockState, ProveParams};

use super::sshsig::{self, Ed25519Key};
use super::*;

const OWNER: &str = "nodekey:owner";
const GUEST: &str = "nodekey:alex";
const WS: &str = "ws-1";

struct Listed(Result<Vec<String>, String>);

impl GithubKeys for Listed {
    fn keys(&self, _login: &str) -> Result<Vec<String>, String> {
        self.0.clone()
    }
}

struct Signer {
    seed: [u8; 32],
    public: Ed25519Key,
}

fn key(seed: u8) -> Signer {
    let seed = [seed; 32];
    let (public, _) = sshsig::sign(&seed, NAMESPACE, b"");
    Signer { seed, public }
}

fn listing(key: &Signer) -> Vec<String> {
    vec![key.public.to_openssh()]
}

fn share(github: Result<Vec<String>, String>) -> (Share, Arc<AtomicI64>) {
    let now = Arc::new(AtomicI64::new(1_000));
    let clock = Arc::clone(&now);
    let share = Share::new(
        OWNER.into(),
        Arc::new(move || clock.load(Ordering::SeqCst)),
        Arc::new(Listed(github)),
    );
    (share, now)
}

fn link_id(share: &Share) -> String {
    share
        .start(WS)
        .unwrap()
        .address
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn sign(key: &Signer, message: &[u8]) -> String {
    sshsig::sign(&key.seed, NAMESPACE, message).1
}

fn prove_with(share: &Share, signer: &Signer, knock: &str, link: &str, nonce: &str) -> ProveParams {
    let message = share.signed_message(WS, link, GUEST, "alex", nonce);
    ProveParams {
        knock: knock.into(),
        login: "alex".into(),
        signature: sign(signer, &message),
    }
}

fn knocked(share: &Share) -> (String, String, String) {
    let link = link_id(share);
    let challenge = share.knock(&link, GUEST, GUEST).unwrap();
    (link, challenge.knock, challenge.nonce)
}

#[test]
fn sh5_a_dead_link_takes_no_knock() {
    let (share, now) = share(Ok(vec![]));
    let link = link_id(&share);
    let challenge = share.knock(&link, GUEST, GUEST).unwrap();
    assert_eq!(challenge.nonce.len(), 64);
    assert_eq!(share.knocks(WS).len(), 1);

    now.store(1_000 + LINK_DAYS_MS - 1, Ordering::SeqCst);
    share.knock(&link, GUEST, GUEST).unwrap();

    now.store(1_000 + LINK_DAYS_MS, Ordering::SeqCst);
    assert_eq!(
        share.knock(&link, GUEST, GUEST),
        Err(ShareError::LinkClosed)
    );

    now.store(1_000, Ordering::SeqCst);
    share.revoke(WS);
    assert_eq!(
        share.knock(&link, GUEST, GUEST),
        Err(ShareError::LinkClosed)
    );
    assert_eq!(share.knocks(WS).len(), 2);

    let fresh = link_id(&share);
    assert_ne!(fresh, link);
    share.stop(WS);
    assert_eq!(
        share.knock(&fresh, GUEST, GUEST),
        Err(ShareError::LinkClosed)
    );
}

#[test]
fn sh5_the_queue_holds_twenty_knocks() {
    let (share, _) = share(Ok(vec![]));
    let link = link_id(&share);
    for _ in 0..QUEUE_MAX {
        share.knock(&link, GUEST, GUEST).unwrap();
    }
    assert_eq!(share.knock(&link, GUEST, GUEST), Err(ShareError::QueueFull));
    assert_eq!(share.knocks(WS).len(), QUEUE_MAX);
}

#[test]
fn sh5_accept_refuses_a_knock_of_a_dead_link() {
    let alex = key(1);
    let (share, _) = share(Ok(listing(&alex)));
    let (link, knock, nonce) = knocked(&share);
    share
        .prove(GUEST, &prove_with(&share, &alex, &knock, &link, &nonce))
        .unwrap();
    share.revoke(WS);
    let attested = Attestation(());
    assert_eq!(share.accept(&attested, &knock), Err(ShareError::LinkClosed));
    assert!(share.guests(WS).is_empty());
}

#[test]
fn sh6_an_unlisted_key_is_refused() {
    let (alex, other) = (key(1), key(2));
    let (share, _) = share(Ok(listing(&other)));
    let (link, knock, nonce) = knocked(&share);
    let err = share
        .prove(GUEST, &prove_with(&share, &alex, &knock, &link, &nonce))
        .unwrap_err();
    let fingerprint = alex.public.fingerprint();
    assert_eq!(
        err,
        ShareError::KeyNotListed {
            login: "alex".into(),
            key: fingerprint
        }
    );
    assert_eq!(
        share.knocks(WS).first().map(|k| k.state),
        Some(KnockState::Proving)
    );
}

#[test]
fn sh6_a_listed_key_proves_the_login() {
    let alex = key(1);
    let (share, _) = share(Ok(listing(&alex)));
    let (link, knock, nonce) = knocked(&share);
    let proven = share
        .prove(GUEST, &prove_with(&share, &alex, &knock, &link, &nonce))
        .unwrap();
    assert_eq!(proven.login.as_deref(), Some("alex"));
    assert_eq!(proven.state, KnockState::Waiting);
}

#[test]
fn sh6_an_unreachable_github_refuses() {
    let alex = key(1);
    let (share, _) = share(Err("no network".into()));
    let (link, knock, nonce) = knocked(&share);
    let err = share
        .prove(GUEST, &prove_with(&share, &alex, &knock, &link, &nonce))
        .unwrap_err();
    assert_eq!(err, ShareError::GithubUnreachable("no network".into()));
    assert_eq!(
        share.knocks(WS).first().map(|k| k.state),
        Some(KnockState::Proving)
    );
}

#[test]
fn sh7_a_nonce_proves_once() {
    let alex = key(1);
    let (share, _) = share(Ok(listing(&alex)));
    let (link, knock, nonce) = knocked(&share);
    let params = prove_with(&share, &alex, &knock, &link, &nonce);
    share.prove(GUEST, &params).unwrap();
    assert_eq!(share.prove(GUEST, &params), Err(ShareError::NotProving));
}

#[test]
fn sh7_a_nonce_expires_after_five_minutes() {
    let alex = key(1);
    let (share, now) = share(Ok(listing(&alex)));
    let (link, knock, nonce) = knocked(&share);
    let params = prove_with(&share, &alex, &knock, &link, &nonce);
    now.store(1_000 + NONCE_MS, Ordering::SeqCst);
    assert_eq!(share.prove(GUEST, &params), Err(ShareError::NonceExpired));
    now.store(1_000 + NONCE_MS - 1, Ordering::SeqCst);
    share.prove(GUEST, &params).unwrap();
}

#[test]
fn sh7_a_nonce_serves_only_its_own_knock() {
    let alex = key(1);
    let (share, _) = share(Ok(listing(&alex)));
    let (link, first, first_nonce) = knocked(&share);
    let second = share.knock(&link, GUEST, GUEST).unwrap();
    let params = prove_with(&share, &alex, &second.knock, &link, &first_nonce);
    assert_eq!(share.prove(GUEST, &params), Err(ShareError::BadSignature));
    share
        .prove(
            GUEST,
            &prove_with(&share, &alex, &first, &link, &first_nonce),
        )
        .unwrap();
}

#[test]
fn sh8_a_signature_naming_another_nodekey_is_refused() {
    let alex = key(1);
    let (share, _) = share(Ok(listing(&alex)));
    let (link, knock, nonce) = knocked(&share);
    let params = prove_with(&share, &alex, &knock, &link, &nonce);
    assert_eq!(
        share.prove("nodekey:attacker", &params),
        Err(ShareError::OtherNodekey)
    );
    assert_eq!(
        share.knock(&link, "nodekey:attacker", GUEST),
        Err(ShareError::OtherNodekey)
    );
    let message = share.signed_message(WS, &link, "nodekey:attacker", "alex", &nonce);
    let named_other = ProveParams {
        signature: sign(&alex, &message),
        ..params
    };
    assert_eq!(
        share.prove(GUEST, &named_other),
        Err(ShareError::BadSignature)
    );
}

#[test]
fn sh8_a_signature_over_another_field_is_refused() {
    let alex = key(1);
    let (share, _) = share(Ok(listing(&alex)));
    let (link, knock, nonce) = knocked(&share);
    let other_ws = share.signed_message("ws-2", &link, GUEST, "alex", &nonce);
    let other_link = share.signed_message(WS, "00", GUEST, "alex", &nonce);
    let other_login = share.signed_message(WS, &link, GUEST, "bob", &nonce);
    let other_nonce = share.signed_message(WS, &link, GUEST, "alex", "00");
    let wrong_owner = { elsewhere().signed_message(WS, &link, GUEST, "alex", &nonce) };
    for message in [other_ws, other_link, other_login, other_nonce, wrong_owner] {
        let params = ProveParams {
            knock: knock.clone(),
            login: "alex".into(),
            signature: sign(&alex, &message),
        };
        assert_eq!(share.prove(GUEST, &params), Err(ShareError::BadSignature));
    }
    assert_eq!(
        share.knocks(WS).first().map(|k| k.state),
        Some(KnockState::Proving)
    );
}

fn elsewhere() -> Share {
    Share::new(
        "nodekey:other-owner".into(),
        Arc::new(|| 0),
        Arc::new(Listed(Ok(vec![]))),
    )
}

#[test]
fn sh9_both_sides_compute_the_same_words() {
    let alex = key(1);
    let (owner, _) = share(Ok(listing(&alex)));
    let (link, knock, nonce) = knocked(&owner);
    let proven = owner
        .prove(GUEST, &prove_with(&owner, &alex, &knock, &link, &nonce))
        .unwrap();
    let (guest_side, _) = share(Ok(vec![]));
    let message = guest_side.signed_message(WS, &link, GUEST, "alex", &nonce);
    let words = words::of(&message);
    assert_eq!(proven.words, Some(words.clone()));
    assert_eq!(words.len(), 4);
    let list = bip39::Language::English.word_list();
    assert!(words.iter().all(|w| list.contains(&w.as_str())));
    assert_eq!(
        owner.knocks(WS).first().and_then(|k| k.words.clone()),
        Some(words)
    );
}

#[test]
fn sh9_a_differing_field_changes_the_words() {
    let (share, _) = share(Ok(vec![]));
    let base = words::of(&share.signed_message(WS, "aa", GUEST, "alex", "n1"));
    for message in [
        share.signed_message("ws-2", "aa", GUEST, "alex", "n1"),
        share.signed_message(WS, "ab", GUEST, "alex", "n1"),
        share.signed_message(WS, "aa", "nodekey:bob", "alex", "n1"),
        share.signed_message(WS, "aa", GUEST, "bob", "n1"),
        share.signed_message(WS, "aa", GUEST, "alex", "n2"),
        elsewhere().signed_message(WS, "aa", GUEST, "alex", "n1"),
    ] {
        assert_ne!(words::of(&message), base);
    }
}

#[test]
fn sh9_share_accept_is_attested() {
    let alex = key(1);
    let (share, _) = share(Ok(listing(&alex)));
    let (link, knock, nonce) = knocked(&share);
    assert_eq!(
        share.accept(&Attestation(()), &knock),
        Err(ShareError::NotProven)
    );
    share
        .prove(GUEST, &prove_with(&share, &alex, &knock, &link, &nonce))
        .unwrap();
    let (events, _) = tokio::sync::mpsc::unbounded_channel();
    let mut conn = Conn {
        attested: false,
        settings_granted: false,
        guest: None,
        actor: crate::Actor::user(),
        peer: None,
        events,
        output: None,
    };
    assert!(matches!(
        Attestation::of(&conn),
        Err(ShareError::NotAttested)
    ));
    conn.attested = true;
    let attested = Attestation::of(&conn).unwrap();
    let guest = share.accept(&attested, &knock).unwrap();
    assert_eq!(guest.login, "alex");
    assert_eq!(guest.nodekey, GUEST);
    assert_eq!(share.guests(WS), vec![guest]);
}

fn broken_random(_: &mut [u8]) -> Result<(), getrandom::Error> {
    Err(getrandom::Error::UNSUPPORTED)
}

#[test]
fn sh20_a_failed_random_source_fails_share_start() {
    let (mut share, _) = share(Ok(vec![]));
    share.random = broken_random;
    assert_eq!(share.start(WS), Err(ShareError::RandomSource));
    assert!(share.state.lock().links.is_empty());
}

#[test]
fn sh20_a_failed_random_source_fails_share_knock() {
    let (mut share, _) = share(Ok(vec![]));
    let link = link_id(&share);
    share.random = broken_random;
    assert_eq!(
        share.knock(&link, GUEST, GUEST),
        Err(ShareError::RandomSource)
    );
    assert!(share.knocks(WS).is_empty());
}
