//! The code two Anibeams compare when they pair (#557).
//!
//! A code made only from the two public keys would not stop a device in the
//! middle: it sees both keys first, so it could try keys of its own offline
//! until its two codes match. So the device asking commits to a random nonce
//! before it hears the host's, and reveals it only after:
//!
//! 1. the device sends [`commit`] of its nonce ([`crate::PAIR_START`]);
//! 2. the host answers with a nonce of its own ([`crate::PairStarted`]);
//! 3. the device reveals its nonce ([`crate::PAIR_REVEAL`]), which the host
//!    checks against the commit;
//! 4. both show [`code`] of both keys and both nonces.
//!
//! A device in the middle has to fix its side towards the host before it
//! learns the host's nonce, and its side towards the device before it learns
//! the device's, so it can match the two codes only by luck: one in a
//! million per try, and the host makes each try wait longer than the last
//! (`anibeam_host::pairing`), since a device in the middle learns the host's
//! code before the person sees it.

use sha2::{Digest, Sha256};

use crate::proof::{hex, unhex};

/// How many digits the code has.
pub const DIGITS: u32 = 6;

/// A fresh random nonce, in hex, from 32 random bytes.
pub fn nonce(random: [u8; 32]) -> String {
    hex(&random)
}

/// What the device sends first: a hash of its key, the host's key and its
/// nonce, in hex.
pub fn commit(device_key: &str, host_key: &str, device_nonce: &str) -> String {
    let mut h = Sha256::new();
    h.update(b"anibeam-pair-commit v1\n");
    for part in [device_key, host_key, device_nonce] {
        h.update(part.to_ascii_lowercase().as_bytes());
        h.update(b"\n");
    }
    hex(&h.finalize())
}

/// Whether `device_nonce` is the one `commit` was made of.
pub fn opens(commit_hex: &str, device_key: &str, host_key: &str, device_nonce: &str) -> bool {
    let Some(want) = unhex::<32>(commit_hex) else {
        return false;
    };
    let Some(got) = unhex::<32>(&commit(device_key, host_key, device_nonce)) else {
        return false;
    };
    // Both are public by the time this runs; a plain compare leaks nothing.
    want == got
}

/// The six digits both sides show, made of both keys and both nonces.
pub fn code(device_key: &str, host_key: &str, device_nonce: &str, host_nonce: &str) -> String {
    let mut h = Sha256::new();
    h.update(b"anibeam-pair-code v1\n");
    for part in [device_key, host_key, device_nonce, host_nonce] {
        h.update(part.to_ascii_lowercase().as_bytes());
        h.update(b"\n");
    }
    let digest = h.finalize();
    let mut first = [0u8; 8];
    first.copy_from_slice(&digest[..8]);
    let n = u64::from_be_bytes(first) % 10u64.pow(DIGITS);
    format!("{n:06}")
}

/// Whether `text` is a nonce this scheme reads: 32 bytes of hex.
pub fn is_nonce(text: &str) -> bool {
    unhex::<32>(text).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proof::DeviceKey;

    #[test]
    fn both_sides_get_the_same_six_digits_and_any_change_moves_them() {
        let phone = DeviceKey::from_seed([7; 32]).public();
        let host = DeviceKey::from_seed([9; 32]).public();
        let (dn, hn) = (nonce([1; 32]), nonce([2; 32]));
        let c = code(&phone, &host, &dn, &hn);
        assert_eq!(c.len(), 6);
        assert!(c.bytes().all(|b| b.is_ascii_digit()));
        assert_eq!(c, code(&phone.to_uppercase(), &host, &dn, &hn));
        let other = DeviceKey::from_seed([8; 32]).public();
        assert_ne!(c, code(&other, &host, &dn, &hn));
        assert_ne!(c, code(&phone, &host, &nonce([3; 32]), &hn));
        assert_ne!(c, code(&phone, &host, &dn, &nonce([3; 32])));
    }

    #[test]
    fn a_commit_opens_only_with_its_own_nonce_keys_and_host() {
        let phone = DeviceKey::from_seed([7; 32]).public();
        let host = DeviceKey::from_seed([9; 32]).public();
        let dn = nonce([1; 32]);
        let c = commit(&phone, &host, &dn);
        assert!(opens(&c, &phone, &host, &dn));
        assert!(!opens(&c, &phone, &host, &nonce([2; 32])));
        let other = DeviceKey::from_seed([8; 32]).public();
        assert!(!opens(&c, &other, &host, &dn));
        assert!(!opens(&c, &phone, &other, &dn));
        assert!(!opens("not hex", &phone, &host, &dn));
        assert!(is_nonce(&dn));
        assert!(!is_nonce("abc"));
    }

    #[test]
    fn names_survive_the_query() {
        let name = "Pixel 10 Pro & co=1 ✓";
        let q = crate::pair_start_query("ab", name);
        let query = q.split_once('?').unwrap().1;
        assert_eq!(crate::query_value(query, "name").as_deref(), Some(name));
        assert_eq!(crate::query_value(query, "commit").as_deref(), Some("ab"));
        assert_eq!(crate::query_value(query, "nope"), None);
        assert_eq!(crate::query_value("name=%zz", "name"), None);
    }
}
