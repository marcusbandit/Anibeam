//! The encrypted connection off the tailnet (#1811).
//!
//! Tailscale encrypts what crosses the tailnet and vouches for both ends. Anywhere else, a
//! host answers over TLS 1.3, and its identity is its device key, the one [`crate::proof`]
//! signs to and pairing pins ([`crate::pair`]). There is no certificate: the host shows its
//! raw public key (RFC 7250), an ed25519 key, and signs the handshake with it. A client
//! compares that key with the one it expects ([`Pin`]), so a connection reaches the
//! device the phone paired with or none at all. Nothing here is cryptography of its own:
//! rustls does the handshake, the record layer and the signature check.
//!
//! A client that has no key yet, as when it pairs for the first time, takes the first key
//! the host shows ([`Pin::Learn`]) and checks that the hello names the same one. The
//! pairing code is made of that key ([`crate::pair::code`]), so a device in the middle
//! that shows its own key is found out when the two codes differ.
//!
//! An Anibeam from before this speaks plain HTTP. A client never falls back to it off the
//! tailnet: a handshake that finds plain HTTP fails as [`Failure::Plain`].

use std::sync::{Arc, Mutex};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms};
use rustls::pki_types::{
    CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, SubjectPublicKeyInfoDer,
    UnixTime,
};
use rustls::server::AlwaysResolvesServerRawPublicKeys;
use rustls::sign::CertifiedKey;
use rustls::{DigitallySignedStruct, SignatureScheme};

use crate::proof::{DeviceKey, hex, unhex};

/// What an ed25519 SubjectPublicKeyInfo starts with (RFC 8410): the key's 32 bytes follow.
const SPKI_PREFIX: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];
/// What an ed25519 private key in PKCS #8 starts with (RFC 8410): the seed's 32 bytes follow.
const PKCS8_PREFIX: [u8; 16] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
];

/// The one protocol both sides speak inside the connection.
const ALPN: &[u8] = b"http/1.1";

/// The first byte of every TLS handshake record. Anything else on a host's TLS port is a
/// client speaking plain HTTP.
pub const HANDSHAKE: u8 = 0x16;

/// The crypto every connection here uses: rustls' own, over `ring`.
fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// The SubjectPublicKeyInfo of an ed25519 public key.
fn spki(public: &[u8; 32]) -> Vec<u8> {
    [&SPKI_PREFIX[..], public].concat()
}

/// The ed25519 public key a SubjectPublicKeyInfo holds, in hex. None for any other kind of
/// key, or anything that is not one.
fn key_of(spki: &[u8]) -> Option<String> {
    let key = spki.strip_prefix(&SPKI_PREFIX[..])?;
    (key.len() == 32).then(|| hex(key))
}

/// The host's side of every connection: TLS 1.3 only, its device key as its raw public
/// key, and no client certificate, since a client proves itself in each request
/// ([`crate::proof`]).
pub fn server_config(key: &DeviceKey) -> Result<Arc<rustls::ServerConfig>, String> {
    let provider = provider();
    let pkcs8 = [&PKCS8_PREFIX[..], &key.seed()].concat();
    let signer = provider
        .key_provider
        .load_private_key(PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(pkcs8)))
        .map_err(|e| format!("device key: {e}"))?;
    let public = unhex::<32>(&key.public()).ok_or("device key: not 32 bytes")?;
    let shown = CertifiedKey::new(vec![CertificateDer::from(spki(&public))], signer);
    let mut config = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| format!("tls: {e}"))?
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(AlwaysResolvesServerRawPublicKeys::new(Arc::new(
            shown,
        ))));
    config.alpn_protocols = vec![ALPN.to_vec()];
    Ok(Arc::new(config))
}

/// Which host key a client takes.
#[derive(Debug)]
pub enum Pin {
    /// Only this one, in hex: the key the device paired with, or the one its hello just
    /// showed over a connection that took it.
    Key(String),
    /// The first one shown, kept from then on, for a client that has none yet. The hello
    /// over it must name the same key ([`Seen::key`]).
    Learn,
}

/// What the host showed, and why a connection did not go through.
#[derive(Debug, Default)]
pub struct Seen {
    key: Mutex<Option<String>>,
    failure: Mutex<Option<Failure>>,
}

impl Seen {
    /// The key the host showed, in hex, once a handshake took it.
    pub fn key(&self) -> Option<String> {
        lock(&self.key).clone()
    }

    /// Why the last connection failed, until one goes through.
    pub fn failure(&self) -> Option<Failure> {
        lock(&self.failure).clone()
    }

    pub(crate) fn failed(&self, failure: Option<Failure>) {
        *lock(&self.failure) = failure;
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Why a connection to a host off the tailnet did not go through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The host showed another key than the one expected: another machine, or one that
    /// made a new key.
    OtherKey,
    /// Something answered, but not with TLS: an Anibeam from before (#1811), or another
    /// server on the port.
    Plain,
    /// Nothing usable answered: the connection itself failed, in these words.
    Unreachable(std::io::ErrorKind, String),
}

/// A client's side: TLS 1.3, a raw public key, and only the key `pin` allows. `seen` hears
/// which key that was.
pub fn client_config(pin: Pin, seen: Arc<Seen>) -> Arc<rustls::ClientConfig> {
    let provider = provider();
    let verifier = Pinned {
        pin: Mutex::new(pin),
        seen,
        algorithms: provider.signature_verification_algorithms,
    };
    // A fixed list of versions on a provider with TLS 1.3 never fails.
    let mut config = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .expect("TLS 1.3 is in the ring provider")
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    config.alpn_protocols = vec![ALPN.to_vec()];
    Arc::new(config)
}

/// The name a client connects under. Only the key counts, so an address will do.
pub fn server_name(ip: std::net::IpAddr) -> ServerName<'static> {
    ServerName::IpAddress(ip.into())
}

/// The verifier behind [`client_config`].
#[derive(Debug)]
struct Pinned {
    pin: Mutex<Pin>,
    seen: Arc<Seen>,
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let other = || rustls::Error::InvalidCertificate(rustls::CertificateError::NotValidForName);
        let shown = key_of(end_entity).ok_or_else(other)?;
        let mut pin = lock(&self.pin);
        let want = match &*pin {
            Pin::Key(want) => want.to_ascii_lowercase(),
            Pin::Learn => shown.clone(),
        };
        if shown != want {
            return Err(other());
        }
        // Kept, so every later connection of this client goes to the same host.
        *pin = Pin::Key(shown.clone());
        *lock(&self.seen.key) = Some(shown);
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.3 only".into()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        if dss.scheme != SignatureScheme::ED25519 {
            return Err(rustls::Error::PeerMisbehaved(
                rustls::PeerMisbehaved::SignedHandshakeWithUnadvertisedSigScheme,
            ));
        }
        rustls::crypto::verify_tls13_signature_with_raw_key(
            message,
            &SubjectPublicKeyInfoDer::from(cert.as_ref()),
            dss,
            &self.algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED25519]
    }

    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}

/// Why `error`, from a handshake with a host, failed.
pub(crate) fn failure_of(error: &std::io::Error) -> Failure {
    let tls = error
        .get_ref()
        .and_then(|e| e.downcast_ref::<rustls::Error>());
    match tls {
        // What the verifier says of a key it does not take.
        Some(rustls::Error::InvalidCertificate(_)) => Failure::OtherKey,
        // What rustls says of bytes that are no TLS record, such as an HTTP answer.
        Some(rustls::Error::InvalidMessage(_)) => Failure::Plain,
        Some(other) => Failure::Unreachable(std::io::ErrorKind::InvalidData, other.to_string()),
        // A connection closed during the handshake is no sign of an older Anibeam, which
        // answers it with an HTTP 400 (the arm above): a host closes one itself while it
        // stops or is busy, so it is the connection that failed.
        None => Failure::Unreachable(error.kind(), error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_goes_in_and_out_of_its_spki() {
        let key = DeviceKey::from_seed([9; 32]);
        let public = unhex::<32>(&key.public()).unwrap();
        assert_eq!(key_of(&spki(&public)), Some(key.public()));
        assert_eq!(key_of(&spki(&public)[..43]), None);
        let mut rsa = spki(&public);
        rsa[8] = 0x71;
        assert_eq!(key_of(&rsa), None, "another algorithm");
        assert!(server_config(&key).is_ok());
    }

    #[test]
    fn a_connection_closed_in_the_handshake_is_no_older_anibeam() {
        let eof = std::io::Error::from(std::io::ErrorKind::UnexpectedEof);
        assert!(matches!(
            failure_of(&eof),
            Failure::Unreachable(std::io::ErrorKind::UnexpectedEof, _)
        ));
        let http = std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            rustls::Error::InvalidMessage(rustls::InvalidMessage::InvalidContentType),
        );
        assert_eq!(failure_of(&http), Failure::Plain);
    }
}
