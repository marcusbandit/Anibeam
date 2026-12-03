//! The `.torrent` of each file the library holds (#1615), kept in the data
//! folder under its info hash. A torrent client lets a torrent go once the
//! person removes it, and with it the metadata only the swarm can give back.
//! Kept here, a room's Get media still hands the member the host's own torrent
//! (`playback::room::media`), and the host can seed its file from it.
//!
//! A torrent is kept once origins (`origins::record_from`) knows a library
//! file came from it and the client still lists it finished. A private
//! torrent is never kept: its trackers carry the person's passkey, and it is
//! not the host's to hand on. A kept torrent goes once no library file names
//! its hash. Nothing here polls; it runs where origins read the client.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use anibeam_contract::*;
use anibeam_foundation::paths::CorePaths;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_releases::stats;

use crate::qbt::QbtClient;

/// Hashes found private in this run, so each is exported once and no more.
static REFUSED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

fn hex(hash: &stats::Hash) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// Where the torrent `hash` is kept. None for anything that is not a hex info
/// hash, so no name ever reaches the path.
pub fn path(paths: &CorePaths, hash: &str) -> Option<PathBuf> {
    let ok = hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then(|| {
        paths
            .torrents_dir()
            .join(format!("{}.torrent", hash.to_ascii_lowercase()))
    })
}

/// Whether `hash` was found private once: a marker beside the kept torrents
/// says so for as long as a library file names it, so a room never offers it.
pub fn known_private(paths: &CorePaths, hash: &str) -> bool {
    path(paths, hash).is_some_and(|p| p.with_extension("private").exists())
}

/// Marks `hash` private, so a room never offers it by its hash either.
pub fn mark_private(paths: &CorePaths, hash: &str) {
    if let Some(p) = path(paths, hash) {
        let marker = p.with_extension("private");
        let _ =
            std::fs::create_dir_all(paths.torrents_dir()).and_then(|_| std::fs::write(marker, b""));
    }
}

/// The kept `.torrent` of `hash`, when there is one and it is still that torrent.
pub fn read(services: &Services, hash: &str) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path(&services.paths, hash)?).ok()?;
    let same = stats::info_hash(&bytes).is_ok_and(|h| hex(&h).eq_ignore_ascii_case(hash));
    (same && !is_private(&bytes)).then_some(bytes)
}

/// Whether `.torrent` bytes say private (BEP 27). The flag lives in the info
/// dictionary; a name that happened to spell it reads private too, which only
/// ever keeps a torrent back.
pub fn is_private(bytes: &[u8]) -> bool {
    let Some(at) = bytes.windows(6).position(|w| w == b"4:info") else {
        return true;
    };
    bytes[at..].windows(12).any(|w| w == b"7:privatei1e")
}

/// The magnet another peer needs for the kept torrent: its hash, `name` and
/// its public trackers. A torrent with no tracker gives a magnet of the hash
/// and name alone, found over DHT or from a peer handed over.
pub fn magnet(bytes: &[u8], hash: &str, name: &str) -> Option<String> {
    let trackers = stats::torrent_facts(bytes)
        .map(|(_, t)| t)
        .unwrap_or_default();
    anibeam_foundation::magnet::from_parts(hash, name, &trackers)
}

/// Exports `hash` from the client and keeps it, unless it is private or
/// already kept. True when it is kept now.
pub async fn keep(services: &Services, client: &QbtClient, hash: &str) -> bool {
    let Some(to) = path(&services.paths, hash) else {
        return false;
    };
    let hash = hash.to_ascii_lowercase();
    if to.exists() {
        return true;
    }
    if recover(&REFUSED).contains(&hash) {
        return false;
    }
    let bytes = match client.export(&hash).await {
        Ok(Some(b)) => b,
        Ok(None) => return false,
        Err(e) => {
            tracing::debug!("torrent {hash} not exported to keep: {e}");
            return false;
        }
    };
    let same = stats::info_hash(&bytes).is_ok_and(|h| hex(&h) == hash);
    if !same || is_private(&bytes) {
        if same {
            mark_private(&services.paths, &hash);
        }
        recover(&REFUSED).insert(hash);
        return false;
    }
    let dir = services.paths.torrents_dir();
    let tmp = dir.join(format!(".{hash}.part"));
    let written = std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(&tmp, &bytes))
        .and_then(|_| std::fs::rename(&tmp, &to));
    match written {
        Ok(()) => true,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            tracing::warn!("torrent {hash} not kept: {e}");
            false
        }
    }
}

/// Keeps every finished torrent in `torrents` that a library file came from
/// and that is not kept yet, then lets go of the kept ones no file names any
/// more. Returns how many it kept.
pub async fn sync(services: &Services, client: Option<&QbtClient>, torrents: &[Torrent]) -> u64 {
    let named: HashSet<String> = match services.store.read(|c| {
        let mut stmt = c.prepare("SELECT DISTINCT info_hash FROM file_origins")?;
        let hashes = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<HashSet<_>, _>>()?;
        Ok(hashes)
    }) {
        Ok(h) => h.into_iter().map(|h| h.to_ascii_lowercase()).collect(),
        Err(e) => {
            tracing::debug!("kept torrents not read: {e}");
            return 0;
        }
    };
    let mut count = 0;
    if let Some(client) = client {
        for t in torrents.iter().filter(|t| t.progress >= 1.0) {
            let hash = t.hash.to_ascii_lowercase();
            let missing = path(&services.paths, &hash).is_some_and(|p| !p.exists())
                && !known_private(&services.paths, &hash);
            if named.contains(&hash) && missing && keep(services, client, &hash).await {
                count += 1;
            }
        }
    }
    let dir = services.paths.torrents_dir();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(stem) = name
                .strip_suffix(".torrent")
                .or_else(|| name.strip_suffix(".private"))
            else {
                continue;
            };
            if !named.contains(&stem.to_ascii_lowercase())
                && let Err(e) = std::fs::remove_file(entry.path())
            {
                tracing::debug!("kept torrent {name} not removed: {e}");
            }
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-file torrent with `extra` inside its info dictionary.
    fn torrent(extra: &str) -> Vec<u8> {
        format!(
            "d8:announce32:udp://tracker.example:1/announce4:infod6:lengthi1e4:name5:a.mkv\
             12:piece lengthi16384e6:pieces20:aaaaaaaaaaaaaaaaaaaa{extra}ee"
        )
        .into_bytes()
    }

    #[test]
    fn a_private_torrent_reads_private() {
        assert!(!is_private(&torrent("")));
        assert!(is_private(&torrent("7:privatei1e")));
        assert!(is_private(b"not a torrent"));
    }

    #[test]
    fn the_magnet_carries_the_public_trackers() {
        let bytes = torrent("");
        let hash = hex(&stats::info_hash(&bytes).unwrap());
        let m = magnet(&bytes, &hash, "a.mkv").unwrap();
        assert_eq!(
            m,
            format!(
                "magnet:?xt=urn:btih:{hash}&dn=a.mkv&tr=udp%3A%2F%2Ftracker.example%3A1%2Fannounce"
            )
        );
    }

    #[test]
    fn only_a_hex_hash_names_a_path() {
        let paths = CorePaths::under(std::path::Path::new("/root"));
        assert!(path(&paths, "../../etc/passwd").is_none());
        let p = path(&paths, &"A".repeat(40)).unwrap();
        assert!(p.ends_with(format!("{}.torrent", "a".repeat(40))));
    }

    fn origin(running: &anibeam_foundation::testing::Running, hash: &str) {
        let hash = hash.to_string();
        running
            .services
            .store
            .write(move |c| {
                c.execute(
                    "INSERT INTO file_origins (path, info_hash, torrent_name, recorded_at)
                     VALUES ('/lib/a.mkv', ?1, 'a.mkv', 0)",
                    [hash],
                )?;
                Ok(())
            })
            .unwrap();
    }

    fn finished(hash: &str) -> Torrent {
        let mut t = crate::qbt::tests_torrent();
        t.progress = 1.0;
        t.hash = hash.to_uppercase();
        t
    }

    /// A torrent a library file came from is kept while the client has it, and
    /// goes once no file names it. A private one is never kept, and is marked so
    /// a room never offers it.
    #[test]
    fn a_torrent_is_kept_while_a_file_names_it() {
        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let running = anibeam_foundation::testing::Running::open(dir.path(), http.clone());
        let services = &running.services;
        let client = QbtClient::new("http://localhost:9090", "me", "pw", http.clone());

        let public = torrent("");
        let hash = hex(&stats::info_hash(&public).unwrap());
        origin(&running, &hash);
        http.push_for("torrents/export", 200, public.clone());
        let kept = services
            .handle
            .block_on(sync(services, Some(&client), &[finished(&hash)]));
        assert_eq!(kept, 1);
        assert_eq!(read(services, &hash), Some(public));

        // Already kept: the client is not asked again
        let asked = http.requests().len();
        services
            .handle
            .block_on(sync(services, Some(&client), &[finished(&hash)]));
        assert_eq!(http.requests().len(), asked);

        services
            .store
            .write(|c| {
                c.execute("DELETE FROM file_origins", [])?;
                Ok(())
            })
            .unwrap();
        services.handle.block_on(sync(services, Some(&client), &[]));
        assert_eq!(read(services, &hash), None);

        let private = torrent("7:privatei1e");
        let hash = hex(&stats::info_hash(&private).unwrap());
        origin(&running, &hash);
        http.push_for("torrents/export", 200, private);
        let kept = services
            .handle
            .block_on(sync(services, Some(&client), &[finished(&hash)]));
        assert_eq!(kept, 0);
        assert_eq!(read(services, &hash), None);
        assert!(known_private(&services.paths, &hash));
    }
}
