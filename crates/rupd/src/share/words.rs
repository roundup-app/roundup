//! SH9: the Knock words both screens show, from the signed message alone.

use bip39::Language;
use sha2::{Digest, Sha256};

const DOMAIN: &[u8] = b"roundup knock words v1";

/// The first 44 bits of SHA-256 over the domain and the signed message, as 4 words of the BIP-39 English list.
pub fn of(message: &[u8]) -> Vec<String> {
    let mut hash = Sha256::new();
    hash.update(DOMAIN);
    hash.update(message);
    let digest = hash.finalize();
    let head = digest
        .iter()
        .take(6)
        .fold(0u64, |acc, byte| (acc << 8) | u64::from(*byte))
        >> 4;
    let list = Language::English.word_list();
    (0..4)
        .rev()
        .filter_map(|i| list.get(((head >> (11 * i)) & 0x7ff) as usize))
        .map(|word| (*word).to_owned())
        .collect()
}
