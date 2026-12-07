//! The qbittorrent-nox a Linux build fetches the first time Anibeam's own client is needed
//! (#1726). The AppImage, the .deb and the .rpm used to carry it for everyone, about 30 MB
//! of every download, for a client many people never run. It is the fully static build from
//! userdocs' qbittorrent-nox-static, pinned here by release, size and sha256, and kept under
//! the data directory once it checks out. The Mac app and the Windows install still carry
//! theirs: those are built from source against the app's own Qt, and there is no pinned
//! build of theirs to fetch.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anibeam_contract::i18n::tr;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

/// One pinned build: where it comes from and what it has to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pin {
    /// The release it comes from. It names the folder the build is kept in, so a new pin
    /// fetches a copy of its own.
    pub tag: &'static str,
    pub url: &'static str,
    pub size: u64,
    /// Lowercase hex.
    pub sha256: &'static str,
}

/// The build this system fetches, when there is one. The x86_64 pin is the one
/// `apps/desktop/packaging/linux/appimage.sh` carried before #1726.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const PINNED: Option<Pin> = Some(Pin {
    tag: "release-5.2.4_v2.0.15",
    url: "https://github.com/userdocs/qbittorrent-nox-static/releases/download/release-5.2.4_v2.0.15/x86_64-qbittorrent-nox",
    size: 67_438_144,
    sha256: "14d29323f1c12c1e8892ac69496f8b51ddebb74b4b590fc13e343aa213fecaf4",
});
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
pub const PINNED: Option<Pin> = None;

/// How long the server gets to answer, and then to send each next piece.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
pub const READ_TIMEOUT: Duration = Duration::from_secs(60);

/// The folder every fetched build sits in: `<data>/qbittorrent-nox`.
fn home(data_dir: &Path) -> PathBuf {
    data_dir.join("qbittorrent-nox")
}

/// Where `pin` is kept once fetched: `<data>/qbittorrent-nox/<tag>/qbittorrent-nox`. The
/// file keeps the program's own name, so a process list still says qbittorrent-nox.
pub fn path(data_dir: &Path, pin: &Pin) -> PathBuf {
    home(data_dir).join(pin.tag).join("qbittorrent-nox")
}

/// The fetched build of `pin`, when it is on disk whole. A file only lands at its path
/// once its hash checked out, so the size is all that is read again.
pub fn present(data_dir: &Path, pin: &Pin) -> Option<PathBuf> {
    let path = path(data_dir, pin);
    let meta = std::fs::metadata(&path).ok()?;
    (meta.is_file() && meta.len() == pin.size).then_some(path)
}

/// Whether `binary` is a build fetched here. The static build carries its own OpenSSL,
/// which cannot read the crypto-policies config Fedora keeps in /etc/ssl/openssl.cnf: Qt
/// then has no TLS backend and the Web UI crashes on its first connection. A fetched build
/// is started with that config left out (`managed::spawn`), as the AppImage's launcher did.
pub fn is_fetched(binary: &Path, data_dir: &Path) -> bool {
    binary.starts_with(home(data_dir))
}

/// Downloads `pin` with `client` beside where it is kept, checks its size and sha256,
/// marks it executable and moves it into place, then clears out what an older pin left.
/// `progress` hears the bytes so far and the whole, about once a percent. An error is a
/// sentence for a person, and a download that fails or is dropped leaves nothing behind.
pub async fn fetch(
    client: &reqwest::Client,
    data_dir: &Path,
    pin: &Pin,
    mut progress: impl FnMut(u64, u64) + Send,
) -> Result<PathBuf, String> {
    let to = path(data_dir, pin);
    let dir = to.parent().unwrap_or(data_dir).to_path_buf();
    tokio::fs::create_dir_all(&dir).await.map_err(|e| {
        tr(
            "core-update-cannot-make",
            &[
                ("path", dir.display().to_string().into()),
                ("error", e.to_string().into()),
            ],
        )
    })?;
    // Two cores on one data directory (the window and `anibeam serve`) may fetch at once;
    // each writes a file of its own, and the second rename puts the same bytes in place.
    let part = dir.join(format!("qbittorrent-nox.{}.part", std::process::id()));
    let _leftover = Leftover(&part);
    let mut res = client
        .get(pin.url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| {
            tr(
                "core-update-did-not-start",
                &[("error", anibeam_net::error_shown(e).into())],
            )
        })?;
    let mut file = tokio::fs::File::create(&part)
        .await
        .map_err(|e| cannot_write(&part, e))?;
    let mut hash = Sha256::new();
    let mut got = 0u64;
    let mut told = u64::MAX;
    progress(0, pin.size);
    while let Some(chunk) = res.chunk().await.map_err(|e| {
        tr(
            "core-update-stopped",
            &[("error", anibeam_net::error_shown(e).into())],
        )
    })? {
        got += chunk.len() as u64;
        // More than the pin's size is not the pinned file, however it ends
        if got > pin.size {
            return Err(tr("core-update-checksum", &[]));
        }
        file.write_all(&chunk)
            .await
            .map_err(|e| cannot_write(&part, e))?;
        hash.update(&chunk);
        let pct = got * 100 / pin.size.max(1);
        if pct != told {
            told = pct;
            progress(got, pin.size);
        }
    }
    file.flush().await.map_err(|e| cannot_write(&part, e))?;
    drop(file);
    if got != pin.size {
        return Err(tr(
            "core-update-ended-early",
            &[
                ("got", got.to_string().into()),
                ("size", pin.size.to_string().into()),
            ],
        ));
    }
    if !hex(&hash.finalize()).eq_ignore_ascii_case(pin.sha256) {
        return Err(tr("core-update-checksum", &[]));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755))
            .await
            .map_err(|e| cannot_write(&part, e))?;
    }
    tokio::fs::rename(&part, &to).await.map_err(|e| {
        tr(
            "core-update-cannot-move",
            &[("error", e.to_string().into())],
        )
    })?;
    forget_older(data_dir, pin);
    Ok(to)
}

/// Removes the builds of every other pin. One still running keeps running: the file goes,
/// the process does not.
fn forget_older(data_dir: &Path, pin: &Pin) {
    let Ok(entries) = std::fs::read_dir(home(data_dir)) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name() != pin.tag && entry.path().is_dir() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn cannot_write(part: &Path, e: std::io::Error) -> String {
    tr(
        "core-update-cannot-write",
        &[
            ("path", part.display().to_string().into()),
            ("error", e.to_string().into()),
        ],
    )
}

/// Removes the file at its path when dropped, so a download that fails, or a job dropped
/// partway, leaves no part file. Once it is renamed into place there is nothing to remove.
struct Leftover<'a>(&'a Path);

impl Drop for Leftover<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0);
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A one-file HTTP server on loopback for the tests here and in the crate: every request
/// gets `body` back with a 200, or a 404 when `body` is `None`.
#[cfg(test)]
pub(crate) mod fake {
    use std::net::SocketAddr;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    pub(crate) struct Server {
        pub(crate) addr: SocketAddr,
        pub(crate) hits: Arc<AtomicUsize>,
    }

    impl Server {
        pub(crate) fn url(&self, path: &str) -> String {
            format!("http://{}/{path}", self.addr)
        }

        pub(crate) fn hits(&self) -> usize {
            self.hits.load(Ordering::SeqCst)
        }
    }

    /// Serves on `handle`'s runtime until the test ends.
    pub(crate) fn serve(handle: &tokio::runtime::Handle, body: Option<Vec<u8>>) -> Server {
        let listener = handle
            .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let counted = hits.clone();
        let body = Arc::new(body);
        handle.spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                counted.fetch_add(1, Ordering::SeqCst);
                let body = body.clone();
                tokio::spawn(async move {
                    // The request line and headers; a GET carries no body
                    let mut seen = Vec::new();
                    let mut buf = [0u8; 1024];
                    while !seen.windows(4).any(|w| w == b"\r\n\r\n") {
                        match socket.read(&mut buf).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => seen.extend_from_slice(&buf[..n]),
                        }
                    }
                    let head = match body.as_ref() {
                        Some(b) => format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            b.len()
                        ),
                        None => {
                            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                                .to_string()
                        }
                    };
                    let _ = socket.write_all(head.as_bytes()).await;
                    if let Some(b) = body.as_ref() {
                        let _ = socket.write_all(b).await;
                    }
                    let _ = socket.shutdown().await;
                });
            }
        });
        Server { addr, hits }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leak(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }

    fn pin_for(server: &fake::Server, body: &[u8], tag: &'static str) -> Pin {
        Pin {
            tag,
            url: leak(server.url("qbittorrent-nox")),
            size: body.len() as u64,
            sha256: leak(hex(&Sha256::digest(body))),
        }
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap()
    }

    fn client() -> reqwest::Client {
        anibeam_net::download_client(CONNECT_TIMEOUT, READ_TIMEOUT).unwrap()
    }

    /// The pinned file comes down whole, lands executable at its own path, and progress
    /// runs from nothing to the whole. A build an older pin left is cleared away.
    #[test]
    fn the_pinned_build_is_fetched_checked_and_kept() {
        let rt = runtime();
        let data = tempfile::tempdir().unwrap();
        let body: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let server = fake::serve(rt.handle(), Some(body.clone()));
        let pin = pin_for(&server, &body, "release-new");
        let older = data.path().join("qbittorrent-nox/release-old");
        std::fs::create_dir_all(&older).unwrap();
        std::fs::write(older.join("qbittorrent-nox"), b"old").unwrap();
        assert_eq!(present(data.path(), &pin), None);

        let mut heard = Vec::new();
        let got = rt
            .block_on(fetch(&client(), data.path(), &pin, |done, total| {
                heard.push((done, total))
            }))
            .unwrap();
        assert_eq!(got, path(data.path(), &pin));
        assert_eq!(std::fs::read(&got).unwrap(), body);
        assert_eq!(present(data.path(), &pin), Some(got.clone()));
        assert!(is_fetched(&got, data.path()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&got).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755);
        }
        assert_eq!(heard.first(), Some(&(0, body.len() as u64)));
        assert_eq!(heard.last(), Some(&(body.len() as u64, body.len() as u64)));
        assert!(!older.exists(), "an older pin's build was left behind");
        let left: Vec<_> = std::fs::read_dir(got.parent().unwrap())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(left, vec![std::ffi::OsString::from("qbittorrent-nox")]);
    }

    /// A file that is not the pinned one, by hash or by size, is refused, and nothing of it
    /// stays on disk: no build, no part file.
    #[test]
    fn a_file_that_does_not_match_the_pin_is_refused_and_removed() {
        let rt = runtime();
        let data = tempfile::tempdir().unwrap();
        let body = b"#!/bin/sh\necho not the pinned build\n".to_vec();
        let server = fake::serve(rt.handle(), Some(body.clone()));
        let mut pin = pin_for(&server, &body, "release-x");
        pin.sha256 = leak("0".repeat(64));
        let err = rt
            .block_on(fetch(&client(), data.path(), &pin, |_, _| {}))
            .unwrap_err();
        assert_eq!(err, tr("core-update-checksum", &[]));
        let dir = path(data.path(), &pin).parent().unwrap().to_path_buf();
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            0,
            "a file was left"
        );
        assert_eq!(present(data.path(), &pin), None);

        // Longer than the pin says: refused before it is all written
        let mut short = pin_for(&server, &body, "release-x");
        short.size -= 1;
        let err = rt
            .block_on(fetch(&client(), data.path(), &short, |_, _| {}))
            .unwrap_err();
        assert_eq!(err, tr("core-update-checksum", &[]));
        // Shorter than the pin says: ended early
        let mut long = pin_for(&server, &body, "release-x");
        long.size += 1;
        let err = rt
            .block_on(fetch(&client(), data.path(), &long, |_, _| {}))
            .unwrap_err();
        assert!(err.contains(&body.len().to_string()), "{err}");
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            0,
            "a file was left"
        );
        assert_eq!(server.hits(), 3);
    }

    /// A server that has no such file says so in the error, and nothing is written.
    #[test]
    fn a_missing_file_is_an_error_that_writes_nothing() {
        let rt = runtime();
        let data = tempfile::tempdir().unwrap();
        let server = fake::serve(rt.handle(), None);
        let pin = pin_for(&server, b"x", "release-x");
        let err = rt
            .block_on(fetch(&client(), data.path(), &pin, |_, _| {}))
            .unwrap_err();
        assert!(err.contains("404"), "{err}");
        let dir = path(data.path(), &pin).parent().unwrap().to_path_buf();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    }

    /// The pin names the build the AppImage carried, at the size GitHub lists for it.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn the_x86_64_pin_is_the_static_build() {
        let pin = PINNED.unwrap();
        assert!(
            pin.url
                .ends_with(&format!("/{}/x86_64-qbittorrent-nox", pin.tag))
        );
        assert!(
            pin.url
                .starts_with("https://github.com/userdocs/qbittorrent-nox-static/")
        );
        assert_eq!(pin.sha256.len(), 64);
        assert!(
            pin.sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
    }
}
