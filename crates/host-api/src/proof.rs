//! Proof that a request comes from the device holding a key (#555).
//!
//! Every Anibeam makes an ed25519 key pair once. A host that offers
//! [`crate::FEATURE_PROOF`] says its public key in [`crate::Hello::key`]. A
//! client then signs each request it makes there and sends the proof in
//! [`HEADER`]:
//!
//! ```text
//! anibeam-proof: v1 <client key> <time> <nonce> <signature>
//! ```
//!
//! The key and the signature are lowercase hex. The signature covers
//! [`SCHEME`], the host's key, the time, the nonce, the method and the path
//! with its query, so a proof is good for one request to one host, only
//! around the time it was made, and only once: the host keeps the nonces it
//! has seen for as long as a proof stays fresh. A new scheme gets a new first
//! word, and a host that does not know it treats the proof as unreadable.
//!
//! The body is signed through the path: a client puts its hash in the query
//! ([`with_body`]). A host refuses a body that does not match ([`body_matches`]):
//! off the tailnet every signed body must carry its hash, and on it one that names a
//! hash must match it.
//! The address the client dialled goes in the same way ([`with_address`]), so
//! a request signed for one address and passed on to the host from another is
//! refused there ([`address_matches`]).
//!
//! A client dates its proofs by the host's clock. Off the tailnet anyone on
//! the way could make that clock up and keep the proofs for later, so there a
//! client believes it only when the host signed it together with a nonce the
//! client had just sent ([`DeviceKey::seal_hello`], [`hello_sealed`]).
//!
//! A request without a proof is judged as before, by where it comes from; a
//! proof only adds: a request whose proof does not check out is refused, and
//! one from a key the host paired with is known to be that device.

use std::net::SocketAddr;

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};

/// The request header that carries the proof.
pub const HEADER: &str = "anibeam-proof";
/// The first word of a proof in this version of the scheme.
pub const SCHEME: &str = "v1";
/// How far a proof's time may be from the host's clock, in seconds, either
/// way. A client signs with the host's time from its hello, so only the drift
/// since then counts.
pub const FRESH_FOR: i64 = 300;
/// The longest nonce a host reads.
const NONCE_MAX: usize = 64;

/// This device's key pair.
#[derive(Clone)]
pub struct DeviceKey(SigningKey);

impl DeviceKey {
    /// The key made from 32 random bytes, which are all a device stores.
    pub fn from_seed(seed: [u8; 32]) -> DeviceKey {
        DeviceKey(SigningKey::from_bytes(&seed))
    }

    /// The 32 bytes to store.
    pub fn seed(&self) -> [u8; 32] {
        self.0.to_bytes()
    }

    /// The public key, in hex, as a host stores it once paired.
    pub fn public(&self) -> String {
        hex(self.0.verifying_key().as_bytes())
    }

    /// The [`HEADER`] value for one request to the host whose key is
    /// `host_key`, made at the host's `time`, with a `nonce` used only once.
    pub fn sign(&self, host_key: &str, time: i64, nonce: &str, method: &str, path: &str) -> String {
        let me = self.public();
        let signature = self
            .0
            .sign(&message(host_key, &me, time, nonce, method, path));
        format!(
            "{SCHEME} {me} {time} {nonce} {}",
            hex(&signature.to_bytes())
        )
    }

    /// This host's word that its clock said `now` once a client had sent
    /// `nonce`, for [`crate::Hello::seal`]. None for a nonce it does not read.
    pub fn seal_hello(&self, nonce: &str, now: i64) -> Option<String> {
        is_nonce(nonce)
            .then(|| self.0.sign(&hello_message(&self.public(), nonce, now)))
            .map(|signature| hex(&signature.to_bytes()))
    }
}

/// Whether `seal` is the host with key `host_key` saying that its clock was at
/// `now` after it heard `nonce`.
pub fn hello_sealed(host_key: &str, nonce: &str, now: i64, seal: &str) -> bool {
    let key = unhex::<32>(host_key).and_then(|k| VerifyingKey::from_bytes(&k).ok());
    let (Some(key), Some(seal)) = (key, unhex::<64>(seal)) else {
        return false;
    };
    let message = hello_message(&hex(key.as_bytes()), nonce, now);
    is_nonce(nonce) && key.verify(&message, &Signature::from_bytes(&seal)).is_ok()
}

/// Begins unlike a proof's message, so neither can pass for the other.
fn hello_message(host: &str, nonce: &str, now: i64) -> Vec<u8> {
    format!("anibeam-hello {SCHEME}\n{host}\n{nonce}\n{now}").into_bytes()
}

fn is_nonce(nonce: &str) -> bool {
    !nonce.is_empty()
        && nonce.len() <= NONCE_MAX
        && nonce.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// A proof that checked out.
#[derive(Clone, Debug, PartialEq)]
pub struct Proven {
    /// The client's public key, in hex.
    pub key: String,
    pub time: i64,
    pub nonce: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProofError {
    /// Not a proof this host can read: the wrong number of parts, a scheme
    /// it does not know, a key or signature that is not hex of the right size.
    Unreadable,
    /// Signed by another key, or for another request or host.
    Forged,
    /// Made too far from the host's time.
    Stale,
}

/// Checks the [`HEADER`] value of a `method` request for `path` (with its
/// query) to the host whose key is `host_key`, at the host's time `now`.
/// Whether the nonce was seen before is the host's to check.
pub fn check(
    header: &str,
    host_key: &str,
    method: &str,
    path: &str,
    now: i64,
) -> Result<Proven, ProofError> {
    let parts: Vec<&str> = header.split(' ').collect();
    let [scheme, key, time, nonce, signature] = parts[..] else {
        return Err(ProofError::Unreadable);
    };
    if scheme != SCHEME || !is_nonce(nonce) {
        return Err(ProofError::Unreadable);
    }
    let time: i64 = time.parse().map_err(|_| ProofError::Unreadable)?;
    let public: [u8; 32] = unhex(key).ok_or(ProofError::Unreadable)?;
    let signature: [u8; 64] = unhex(signature).ok_or(ProofError::Unreadable)?;
    let public = VerifyingKey::from_bytes(&public).map_err(|_| ProofError::Unreadable)?;
    public
        .verify(
            &message(host_key, key, time, nonce, method, path),
            &Signature::from_bytes(&signature),
        )
        .map_err(|_| ProofError::Forged)?;
    // `abs_diff`, so a time chosen to overflow a subtraction is only stale.
    if now.abs_diff(time) > FRESH_FOR.unsigned_abs() {
        return Err(ProofError::Stale);
    }
    Ok(Proven {
        // One spelling per key, whatever case the header used.
        key: hex(public.as_bytes()),
        time,
        nonce: nonce.to_string(),
    })
}

fn message(host: &str, me: &str, time: i64, nonce: &str, method: &str, path: &str) -> Vec<u8> {
    format!(
        "anibeam-proof {SCHEME}\n{host}\n{me}\n{time}\n{nonce}\n{}\n{path}",
        method.to_ascii_uppercase()
    )
    .into_bytes()
}

/// The query key that carries the hash of a request's body ([`with_body`]).
const BODY: &str = "body";
/// The query key that carries the address a request was sent to ([`with_address`]).
const ADDRESS: &str = "at";

/// The one value `query` gives `key`, Err when it gives several.
fn only<'a>(query: Option<&'a str>, key: &str) -> Result<Option<&'a str>, ()> {
    let mut values = query
        .unwrap_or_default()
        .split('&')
        .filter_map(|pair| pair.strip_prefix(key)?.strip_prefix('='));
    match (values.next(), values.next()) {
        (value, None) => Ok(value),
        _ => Err(()),
    }
}

fn with_value(path: &str, key: &str, value: &str) -> String {
    let join = if path.contains('?') { '&' } else { '?' };
    format!("{path}{join}{key}={value}")
}

/// `at` as the query holds it: `192.168.1.5-8790`, an IPv6 address without
/// brackets, which some URL readers would rewrite.
fn address_word(at: &SocketAddr) -> String {
    format!("{}-{}", at.ip().to_canonical(), at.port())
}

/// `path` with `at`, the address its request is sent to, in its query. Signed
/// with the rest, it stops a device the client was talked into asking from
/// passing the request on to the host. A host that does not check it reads
/// past it.
pub fn with_address(path: &str, at: &SocketAddr) -> String {
    with_value(path, ADDRESS, &address_word(at))
}

/// Whether the signed `query` was made for the address `at`.
pub fn address_matches(query: Option<&str>, at: &SocketAddr) -> bool {
    only(query, ADDRESS) == Ok(Some(address_word(at).as_str()))
}

fn body_hash(body: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(body))
}

/// `path` with the hash of `body` in its query. The proof signs the path with
/// its query, so signing this path signs the body too: nobody between the two
/// can keep the proof and swap what it asks for. A host that does not check
/// it reads past it.
pub fn with_body(path: &str, body: &[u8]) -> String {
    with_value(path, BODY, &body_hash(body))
}

/// Whether the signed `query` names a body's hash, once or more.
pub fn names_body(query: Option<&str>) -> bool {
    only(query, BODY) != Ok(None)
}

/// Whether `body` is the one the signed `query` was made for. A request with
/// no body needs no hash; one whose hash was given twice says nothing.
pub fn body_matches(query: Option<&str>, body: &[u8]) -> bool {
    match only(query, BODY) {
        Ok(None) => body.is_empty(),
        Ok(Some(hash)) => hash.eq_ignore_ascii_case(&body_hash(body)),
        Err(()) => false,
    }
}

/// Lowercase hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Exactly `N` bytes out of lowercase or uppercase hex, and nothing else.
pub fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn phone() -> DeviceKey {
        DeviceKey::from_seed([7; 32])
    }

    fn host() -> String {
        DeviceKey::from_seed([9; 32]).public()
    }

    #[test]
    fn a_good_proof_names_the_key_that_made_it() {
        let header = phone().sign(&host(), NOW, "n1", "get", "/api/v1/snapshot");
        assert_eq!(
            check(&header, &host(), "GET", "/api/v1/snapshot", NOW + 10),
            Ok(Proven {
                key: phone().public(),
                time: NOW,
                nonce: "n1".into(),
            })
        );
    }

    #[test]
    fn a_signed_path_holds_its_body() {
        let path = with_body("/api/v1/call", b"{\"a\":1}");
        let query = path.split_once('?').map(|(_, q)| q);
        assert!(body_matches(query, b"{\"a\":1}"));
        assert!(!body_matches(query, b"{\"a\":2}"), "a swapped body");
        assert!(!body_matches(query, b""), "a dropped body");
        assert!(!body_matches(None, b"x"), "a body nobody signed");
        assert!(!body_matches(Some("file=7"), b"x"));
        assert!(body_matches(None, b"") && body_matches(Some("file=7"), b""));
        let twice = format!("{}&{}", query.unwrap(), query.unwrap());
        assert!(!body_matches(Some(&twice), b"{\"a\":1}"));
        assert!(with_body("/x?file=7", b"x").starts_with("/x?file=7&body="));
    }

    #[test]
    fn a_signed_path_holds_the_address_it_was_sent_to() {
        let at = |s: &str| s.parse::<SocketAddr>().unwrap();
        let home = at("192.168.1.5:8790");
        let path = with_address("/api/v1/snapshot", &home);
        assert_eq!(path, "/api/v1/snapshot?at=192.168.1.5-8790");
        let query = path.split_once('?').map(|(_, q)| q);
        assert!(address_matches(query, &home));
        assert!(address_matches(query, &at("[::ffff:192.168.1.5]:8790")));
        assert!(!address_matches(query, &at("192.168.1.6:8790")));
        assert!(!address_matches(query, &at("192.168.1.5:8791")));
        assert!(!address_matches(None, &home), "one that names no address");
        let twice = format!("{}&at=192.168.1.6-8790", query.unwrap());
        assert!(!address_matches(Some(&twice), &home));
        // Beside a body's hash, in either order, and for IPv6.
        let six = at("[fd12::5]:8790");
        let path = with_body(&with_address("/x?file=7", &six), b"x");
        assert!(
            path.starts_with("/x?file=7&at=fd12::5-8790&body="),
            "{path}"
        );
        let query = path.split_once('?').map(|(_, q)| q);
        assert!(address_matches(query, &six) && body_matches(query, b"x"));
    }

    #[test]
    fn a_sealed_hello_is_the_hosts_own_word_for_one_nonce_and_time() {
        let host_key = DeviceKey::from_seed([9; 32]);
        let seal = host_key.seal_hello("n1", NOW).unwrap();
        assert!(hello_sealed(&host(), "n1", NOW, &seal));
        assert!(hello_sealed(&host().to_uppercase(), "n1", NOW, &seal));
        assert!(!hello_sealed(&host(), "n1", NOW + 1, &seal), "another time");
        assert!(!hello_sealed(&host(), "n2", NOW, &seal), "an old seal");
        assert!(!hello_sealed(&phone().public(), "n1", NOW, &seal));
        assert!(!hello_sealed(&host(), "n1", NOW, ""));
        for nonce in ["", "a b", "a\nb"] {
            assert_eq!(host_key.seal_hello(nonce, NOW), None, "{nonce:?}");
        }
        assert_eq!(host_key.seal_hello(&"n".repeat(65), NOW), None);
    }

    #[test]
    fn a_proof_under_another_key_is_forged() {
        // The header names the phone's key, but another key signed it.
        let other = DeviceKey::from_seed([8; 32]);
        let signed = other.sign(&host(), NOW, "n1", "GET", "/api/v1/snapshot");
        let signature = signed.rsplit(' ').next().unwrap();
        let header = format!("v1 {} {NOW} n1 {signature}", phone().public());
        assert_eq!(
            check(&header, &host(), "GET", "/api/v1/snapshot", NOW),
            Err(ProofError::Forged)
        );
    }

    #[test]
    fn a_proof_is_good_for_one_request_to_one_host() {
        let header = phone().sign(&host(), NOW, "n1", "GET", "/api/v1/snapshot");
        let other_host = DeviceKey::from_seed([1; 32]).public();
        for (host_key, method, path) in [
            (host(), "GET", "/api/v1/posters/3"),
            (host(), "POST", "/api/v1/snapshot"),
            (host(), "GET", "/api/v1/snapshot?x=1"),
            (other_host, "GET", "/api/v1/snapshot"),
        ] {
            assert_eq!(
                check(&header, &host_key, method, path, NOW),
                Err(ProofError::Forged),
                "{method} {path}"
            );
        }
    }

    #[test]
    fn a_proof_from_too_long_ago_or_ahead_is_stale() {
        let old = phone().sign(&host(), NOW - FRESH_FOR - 1, "n1", "GET", "/");
        assert_eq!(
            check(&old, &host(), "GET", "/", NOW),
            Err(ProofError::Stale)
        );
        let ahead = phone().sign(&host(), NOW + FRESH_FOR + 1, "n1", "GET", "/");
        assert_eq!(
            check(&ahead, &host(), "GET", "/", NOW),
            Err(ProofError::Stale)
        );
        let edge = phone().sign(&host(), NOW - FRESH_FOR, "n1", "GET", "/");
        assert!(check(&edge, &host(), "GET", "/", NOW).is_ok());
        // A time picked to overflow is stale, never a panic or a wrap to fresh.
        for time in [i64::MIN, i64::MAX, NOW - i64::MAX] {
            let far = phone().sign(&host(), time, "n1", "GET", "/");
            assert_eq!(
                check(&far, &host(), "GET", "/", NOW),
                Err(ProofError::Stale),
                "{time}"
            );
        }
    }

    #[test]
    fn a_key_has_one_spelling() {
        let header = phone().sign(&host(), NOW, "n1", "GET", "/");
        let upper = header.replacen(&phone().public(), &phone().public().to_uppercase(), 1);
        assert_eq!(
            check(&upper, &host(), "GET", "/", NOW).map(|p| p.key),
            Err(ProofError::Forged),
            "the signature covers the key as written"
        );
        let proven = check(&header, &host(), "GET", "/", NOW).unwrap();
        assert_eq!(proven.key, phone().public());
    }

    #[test]
    fn what_is_not_a_proof_is_unreadable() {
        let good = phone().sign(&host(), NOW, "n1", "GET", "/");
        let parts: Vec<&str> = good.split(' ').collect();
        let with = |i: usize, v: &str| {
            let mut p = parts.clone();
            p[i] = v;
            p.join(" ")
        };
        for header in [
            String::new(),
            "v1".to_string(),
            with(0, "v2"),
            with(1, "zz"),
            with(2, "soon"),
            with(3, ""),
            with(3, "a-b"),
            with(3, &"n".repeat(65)),
            with(4, "00"),
            format!("{good} extra"),
        ] {
            assert_eq!(
                check(&header, &host(), "GET", "/", NOW),
                Err(ProofError::Unreadable),
                "{header:?}"
            );
        }
    }

    #[test]
    fn hex_goes_both_ways() {
        assert_eq!(hex(&[0, 15, 255]), "000fff");
        assert_eq!(unhex::<3>("000fff"), Some([0, 15, 255]));
        assert_eq!(unhex::<3>("000FFF"), Some([0, 15, 255]));
        assert_eq!(unhex::<3>("000ff"), None);
        assert_eq!(unhex::<3>("000fgf"), None);
        assert_eq!(
            unhex::<3>("+f0fff"),
            None,
            "from_str_radix alone would take a sign"
        );
    }
}
