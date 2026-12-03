//! Seeding one torrent to a few people only (#1615): a room's host hands a
//! member the episode its own swarm no longer has.
//!
//! Each seed is a librqbit session of its own, apart from the person's torrent
//! client, with no DHT, no trackers and no local discovery, so the torrent is
//! announced nowhere. An allowlist holds the addresses the member was seen at,
//! and librqbit checks it both ways: nobody else can connect in, and the seed
//! connects out to nobody else, peers a member passes on over PeX included.
//! The torrent's bytes are read straight from the library files, never
//! written: a file the seed does not have is left out of the torrent, and
//! nothing on the disk changes.

use std::collections::HashMap;
use std::fs::File;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anibeam_contract::*;
use anibeam_foundation::sync::recover;
use librqbit::storage::{BoxStorageFactory, StorageFactory, TorrentStorage};
use librqbit::{
    AddTorrent, AddTorrentOptions, ListenerMode, ListenerOptions, ManagedTorrentShared, Session,
    SessionOptions, TorrentMetadata,
};

/// How `CoreError::Service` names a seed's failures.
const SERVICE: &str = "Seed";

fn failed(message: impl std::fmt::Display) -> CoreError {
    CoreError::service(SERVICE, "seed", message.to_string())
}

/// A running seed. Dropping it stops the session, on the runtime it started
/// on: the room that holds it may let go of it on any thread.
pub struct Seed {
    /// None once `stop` has stopped it.
    session: Option<Arc<Session>>,
    port: u16,
    runtime: tokio::runtime::Handle,
    dir: PathBuf,
}

impl Seed {
    /// The port the seed listens on, on every address of this machine.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Stops the seed and waits until it has, so its port is free again for a
    /// seed that takes over from it.
    pub async fn stop(mut self) {
        if let Some(session) = self.session.take() {
            session.stop().await;
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}

impl Drop for Seed {
    fn drop(&mut self) {
        let Some(session) = self.session.take() else {
            return;
        };
        let dir = self.dir.clone();
        self.runtime.spawn(async move {
            session.stop().await;
            let _ = std::fs::remove_dir_all(dir);
        });
    }
}

/// What a seed needs: the `.torrent`, where each of its files is in the
/// library (None for one the library does not have), who may connect, and
/// where to reach them.
pub struct Plan {
    pub torrent: Vec<u8>,
    pub files: Vec<Option<PathBuf>>,
    /// The files to seed, None for every one the library has. A file the
    /// library does not have is never seeded.
    pub only: Option<Vec<usize>>,
    /// The file that has to be whole for the seed to be worth anything: every
    /// piece of it, the ones it shares with the files beside it included.
    pub need: Option<usize>,
    /// How long reading the files through may take before the seed gives up.
    pub within: Duration,
    pub allow: Vec<IpAddr>,
    pub peers: Vec<SocketAddr>,
    /// A folder of the seed's own for its allowlist; nothing else goes there.
    pub dir: PathBuf,
    /// The port to listen on, 0 for any: a seed that takes over from another
    /// keeps its port, so the members it seeds to find it where it was.
    pub port: u16,
}

/// Starts a seed and waits until it has read its files through. Fails when no
/// file of the torrent is in the library, or what is there is not the torrent.
pub async fn start(plan: Plan) -> Result<Seed, CoreError> {
    let only: Vec<usize> = plan
        .files
        .iter()
        .enumerate()
        .filter(|(i, p)| p.is_some() && plan.only.as_ref().is_none_or(|o| o.contains(i)))
        .map(|(i, _)| i)
        .collect();
    if only.is_empty() {
        return Err(failed("no file of the torrent is in the library"));
    }
    if plan.allow.is_empty() {
        return Err(failed("nobody to seed to"));
    }
    std::fs::create_dir_all(&plan.dir).map_err(failed)?;
    let list = plan.dir.join("allow.txt");
    std::fs::write(&list, allowlist(&plan.allow)).map_err(failed)?;
    let list_url = url_of(&list)?;
    let session = Session::new_with_opts(
        plan.dir.clone(),
        SessionOptions {
            dht: None,
            disable_trackers: true,
            disable_local_service_discovery: true,
            persistence: None,
            fastresume: false,
            allowlist_url: Some(list_url),
            listen: Some(ListenerOptions {
                mode: ListenerMode::TcpAndUtp,
                listen_addr: (Ipv6Addr::UNSPECIFIED, plan.port).into(),
                enable_upnp_port_forwarding: true,
                ..Default::default()
            }),
            peer_limit: Some(16),
            ..Default::default()
        },
    )
    .await
    .map_err(failed)?;
    let port = session
        .listen_addr()
        .map(|a| a.port())
        .ok_or_else(|| failed("the seed listens nowhere"))?;
    let need = plan.need;
    let within = plan.within;
    let storage = Library {
        files: Arc::new(plan.files),
        open: Arc::default(),
    };
    let checked = async {
        let added = session
            .add_torrent(
                AddTorrent::from_bytes(plan.torrent),
                Some(AddTorrentOptions {
                    only_files: Some(only),
                    disable_trackers: true,
                    trackers: Some(Vec::new()),
                    initial_peers: Some(plan.peers),
                    storage_factory: Some(Box::new(storage)),
                    overwrite: true,
                    ..Default::default()
                }),
            )
            .await
            .map_err(failed)?;
        let torrent = added
            .into_handle()
            .ok_or_else(|| failed("the torrent was not added"))?;
        tokio::time::timeout(within, torrent.wait_until_initialized())
            .await
            .map_err(|_| failed("the files took too long to read"))?
            .map_err(failed)?;
        let stats = torrent.stats();
        if stats.progress_bytes == 0 {
            return Err(failed("the library's files are not this torrent"));
        }
        if let Some(need) = need {
            let whole = torrent
                .with_metadata(|m| m.file_infos.get(need).map(|f| f.len))
                .ok()
                .flatten();
            if whole.is_none() || stats.file_progress.get(need).copied() != whole {
                return Err(failed("the episode's file is not all there to seed"));
            }
        }
        Ok(())
    };
    // Whatever went wrong after the session opened, it closes again
    if let Err(e) = checked.await {
        session.stop().await;
        let _ = std::fs::remove_dir_all(&plan.dir);
        return Err(e);
    }
    Ok(Seed {
        session: Some(session),
        port,
        runtime: tokio::runtime::Handle::current(),
        dir: plan.dir,
    })
}

/// The allowlist librqbit reads: each address, an IPv4 one also as IPv6 maps
/// it, and an IPv6 one as its whole /64, which the member's machine may pick
/// any address of.
fn allowlist(allow: &[IpAddr]) -> String {
    let mut out = String::new();
    for ip in allow {
        match ip {
            IpAddr::V4(v4) => {
                out.push_str(&format!("room:{v4}-{v4}\n"));
                let mapped = v4.to_ipv6_mapped();
                out.push_str(&format!("room:{mapped}-{mapped}\n"));
            }
            IpAddr::V6(v6) => {
                let bits = v6.to_bits();
                let start = Ipv6Addr::from_bits(bits & !((1u128 << 64) - 1));
                let end = Ipv6Addr::from_bits(bits | ((1u128 << 64) - 1));
                out.push_str(&format!("room:{start}-{end}\n"));
            }
        }
    }
    out
}

fn url_of(path: &Path) -> Result<String, CoreError> {
    let absolute = std::path::absolute(path).map_err(failed)?;
    reqwest::Url::from_file_path(&absolute)
        .map(|u| u.to_string())
        .map_err(|_| failed("the allowlist has no file address"))
}

/// Where each file of a torrent is among `have`, the library files that came
/// from it, by index. A file is found by its path inside the torrent ending
/// `have`'s path, and at the size the torrent gives it; else by its name and
/// size alone, for a one-file torrent whose file was moved.
pub fn files_of(torrent: &[u8], have: &[PathBuf]) -> Option<Vec<Option<PathBuf>>> {
    let parsed = librqbit::torrent_from_bytes(torrent).ok()?;
    let one_file = parsed.info.data.files.is_none();
    let info = parsed.info.data.validate().ok()?;
    let mut out = Vec::new();
    let size_of = |p: &Path| std::fs::metadata(p).ok().map(|m| m.len());
    for (i, f) in info.iter_file_details().enumerate() {
        let parts: Vec<String> = f
            .filename
            .iter_components()
            .map(|c| c.into_owned())
            .collect();
        let len = f.len;
        let ends = |p: &Path| {
            let tail: Vec<String> = p
                .components()
                .rev()
                .take(parts.len())
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            tail == parts
        };
        let found = have
            .iter()
            .find(|p| ends(p) && size_of(p) == Some(len))
            .or_else(|| {
                (i == 0 && one_file)
                    .then(|| have.iter().find(|p| size_of(p) == Some(len)))
                    .flatten()
            })
            .cloned();
        out.push(found);
    }
    Some(out)
}

/// Reads a torrent's bytes from the library files where they already are, and
/// writes nothing: the seed has the files whole, so librqbit never asks to.
#[derive(Clone)]
struct Library {
    files: Arc<Vec<Option<PathBuf>>>,
    open: Arc<Mutex<HashMap<usize, Arc<File>>>>,
}

impl Library {
    fn file(&self, id: usize) -> anyhow::Result<Arc<File>> {
        let mut open = recover(&self.open);
        if let Some(f) = open.get(&id) {
            return Ok(f.clone());
        }
        let path = self
            .files
            .get(id)
            .and_then(|p| p.as_ref())
            .ok_or_else(|| anyhow::anyhow!("file {id} is not in the library"))?;
        let f = Arc::new(File::open(path)?);
        open.insert(id, f.clone());
        Ok(f)
    }
}

#[cfg(unix)]
fn read_at(f: &File, buf: &mut [u8], offset: u64) -> std::io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(f, buf, offset)
}

#[cfg(windows)]
fn read_at(f: &File, mut buf: &mut [u8], mut offset: u64) -> std::io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        let n = f.seek_read(buf, offset)?;
        if n == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        buf = &mut buf[n..];
        offset += n as u64;
    }
    Ok(())
}

impl StorageFactory for Library {
    type Storage = Box<dyn TorrentStorage>;

    fn create(
        &self,
        _shared: &ManagedTorrentShared,
        _metadata: &TorrentMetadata,
    ) -> anyhow::Result<Box<dyn TorrentStorage>> {
        Ok(Box::new(self.clone()))
    }

    fn clone_box(&self) -> BoxStorageFactory {
        Box::new(self.clone())
    }
}

impl TorrentStorage for Library {
    fn init(
        &mut self,
        _shared: &ManagedTorrentShared,
        _metadata: &TorrentMetadata,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    fn pread_exact(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        let f = self.file(file_id)?;
        read_at(&f, buf, offset)?;
        Ok(())
    }

    fn pwrite_all(&self, file_id: usize, _offset: u64, _buf: &[u8]) -> anyhow::Result<()> {
        anyhow::bail!("a seed writes nothing (file {file_id})")
    }

    fn remove_file(&self, _file_id: usize, _filename: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn remove_directory_if_empty(&self, _path: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    /// The files are there at their length already; one that is not stays as it is.
    fn ensure_file_length(&self, _file_id: usize, _length: u64) -> anyhow::Result<()> {
        Ok(())
    }

    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        recover(&self.open).clear();
        Ok(Box::new(self.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_allowlist_holds_each_address_and_an_ipv6_one_s_network() {
        let list = allowlist(&[
            "198.51.100.7".parse().unwrap(),
            "2001:db8:1:2:3:4:5:6".parse().unwrap(),
        ]);
        assert_eq!(
            list,
            "room:198.51.100.7-198.51.100.7\n\
             room:::ffff:198.51.100.7-::ffff:198.51.100.7\n\
             room:2001:db8:1:2::-2001:db8:1:2:ffff:ffff:ffff:ffff\n"
        );
    }

    /// The file names of a torrent, in the torrent's own order.
    fn names_of(torrent: &[u8]) -> Vec<String> {
        let parsed = librqbit::torrent_from_bytes(torrent).unwrap();
        let info = parsed.info.data.validate().unwrap();
        info.iter_file_details()
            .map(|f| {
                f.filename
                    .iter_components()
                    .map(|c| c.into_owned())
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .collect()
    }

    /// A batch of three episodes made under `<dir>/made/Show`, then moved into a
    /// library of its own with the torrent's last file gone: the `.torrent` and
    /// the library files, in the torrent's order. The torrent lists the files in
    /// the order the folder walk met them, which differs between file systems,
    /// so the lost file is picked by place, never by name: it then has exactly
    /// one neighbour, the second file, and the first shares no piece with it.
    async fn library(dir: &Path) -> (Vec<u8>, Vec<PathBuf>) {
        let made = dir.join("made").join("Show");
        std::fs::create_dir_all(&made).unwrap();
        for i in 1..=3u8 {
            std::fs::write(made.join(format!("Show - 0{i}.mkv")), vec![i; 50_000]).unwrap();
        }
        let torrent = librqbit::create_torrent(
            &made,
            librqbit::CreateTorrentOptions {
                name: Some("Show"),
                trackers: Vec::new(),
                piece_length: Some(16_384),
            },
            &librqbit::spawn_utils::BlockingSpawner::new(1),
        )
        .await
        .unwrap()
        .as_bytes()
        .unwrap()
        .to_vec();
        let lib = dir.join("lib").join("Shows").join("Show");
        std::fs::create_dir_all(&lib).unwrap();
        let mut have = Vec::new();
        for name in names_of(&torrent).iter().take(2) {
            std::fs::rename(made.join(name), lib.join(name)).unwrap();
            have.push(lib.join(name));
        }
        std::fs::remove_dir_all(dir.join("made")).unwrap();
        (torrent, have)
    }

    fn hash_of(torrent: &[u8]) -> String {
        librqbit::torrent_from_bytes(torrent)
            .unwrap()
            .info_hash
            .as_string()
    }

    /// A member's client: no DHT, no trackers, only the seed's address.
    async fn member(
        dir: &Path,
        torrent: &[u8],
        file: usize,
        seed: SocketAddr,
    ) -> anyhow::Result<PathBuf> {
        let session = Session::new_with_opts(
            dir.join("member"),
            SessionOptions {
                dht: None,
                disable_trackers: true,
                disable_local_service_discovery: true,
                ..Default::default()
            },
        )
        .await?;
        let magnet = format!("magnet:?xt=urn:btih:{}", hash_of(torrent));
        let added = session
            .add_torrent(
                AddTorrent::from_url(&magnet),
                Some(AddTorrentOptions {
                    only_files: Some(vec![file]),
                    initial_peers: Some(vec![seed]),
                    overwrite: true,
                    ..Default::default()
                }),
            )
            .await?;
        let handle = added
            .into_handle()
            .ok_or_else(|| anyhow::anyhow!("not added"))?;
        handle.wait_until_completed().await?;
        Ok(dir
            .join("member")
            .join("Show")
            .join(&names_of(torrent)[file]))
    }

    #[test]
    fn each_torrent_file_is_found_in_the_library_by_its_path_and_size() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let (torrent, have) = rt.block_on(library(dir.path()));
        let files = files_of(&torrent, &have).unwrap();
        let mut found: Vec<Option<PathBuf>> = files.clone();
        found.sort();
        let mut want = vec![None, Some(have[0].clone()), Some(have[1].clone())];
        want.sort();
        assert_eq!(found, want);
        // Each one at its own place in the torrent
        let parsed = librqbit::torrent_from_bytes(&torrent).unwrap();
        let info = parsed.info.data.validate().unwrap();
        for (f, details) in files.iter().zip(info.iter_file_details()) {
            let name: Vec<String> = details
                .filename
                .iter_components()
                .map(|c| c.into_owned())
                .collect();
            if let Some(p) = f {
                assert_eq!(p.file_name().unwrap().to_string_lossy(), name.join("/"));
            }
        }
    }

    /// The member downloads the host's episode from the seed alone, metadata and
    /// all, and the library files stay as they were.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_member_gets_the_episode_from_the_seed() {
        let dir = tempfile::tempdir().unwrap();
        let (torrent, have) = library(dir.path()).await;
        let files = files_of(&torrent, &have).unwrap();
        let first = files
            .iter()
            .position(|f| f.as_ref() == Some(&have[0]))
            .unwrap();
        let seed = start(Plan {
            torrent: torrent.clone(),
            files,
            only: None,
            need: None,
            within: Duration::from_secs(60),
            allow: vec!["127.0.0.1".parse().unwrap()],
            peers: Vec::new(),
            dir: dir.path().join("seed"),
            port: 0,
        })
        .await
        .unwrap();
        let at: SocketAddr = (std::net::Ipv4Addr::LOCALHOST, seed.port()).into();
        let got = tokio::time::timeout(
            Duration::from_secs(60),
            member(dir.path(), &torrent, first, at),
        )
        .await
        .expect("the download finishes")
        .unwrap();
        let kept = std::fs::read(&have[0]).unwrap();
        assert_eq!(kept.len(), 50_000);
        assert_eq!(std::fs::read(got).unwrap(), kept);
        let mut left: Vec<PathBuf> = std::fs::read_dir(have[0].parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        left.sort();
        let mut want = have.clone();
        want.sort();
        assert_eq!(left, want, "the library files stay as they were");
    }

    /// Someone the seed was not told about gets nothing, metadata included.
    #[tokio::test(flavor = "multi_thread")]
    async fn nobody_else_gets_anything() {
        let dir = tempfile::tempdir().unwrap();
        let (torrent, have) = library(dir.path()).await;
        let files = files_of(&torrent, &have).unwrap();
        let first = files
            .iter()
            .position(|f| f.as_ref() == Some(&have[0]))
            .unwrap();
        let seed = start(Plan {
            torrent: torrent.clone(),
            files,
            only: None,
            need: None,
            within: Duration::from_secs(60),
            allow: vec!["192.0.2.1".parse().unwrap()],
            peers: Vec::new(),
            dir: dir.path().join("seed"),
            port: 0,
        })
        .await
        .unwrap();
        let at: SocketAddr = (std::net::Ipv4Addr::LOCALHOST, seed.port()).into();
        let got = tokio::time::timeout(
            Duration::from_secs(15),
            member(dir.path(), &torrent, first, at),
        )
        .await;
        assert!(!matches!(got, Ok(Ok(_))), "the seed turned a stranger away");
    }

    #[test]
    fn nothing_starts_without_a_file_or_someone_to_seed_to() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let (torrent, have) = rt.block_on(library(dir.path()));
        let none = rt.block_on(start(Plan {
            torrent: torrent.clone(),
            files: vec![None, None, None],
            only: None,
            need: None,
            within: Duration::from_secs(60),
            allow: vec!["127.0.0.1".parse().unwrap()],
            peers: Vec::new(),
            dir: dir.path().join("seed"),
            port: 0,
        }));
        assert!(none.is_err());
        let nobody = rt.block_on(start(Plan {
            torrent: torrent.clone(),
            files: files_of(&torrent, &have).unwrap(),
            only: None,
            need: None,
            within: Duration::from_secs(60),
            allow: Vec::new(),
            peers: Vec::new(),
            dir: dir.path().join("seed"),
            port: 0,
        }));
        assert!(nobody.is_err());
    }

    /// An episode that shares a piece with a file the library lost cannot be
    /// handed over whole, so no seed starts for it; one whose neighbours are
    /// there does.
    #[tokio::test(flavor = "multi_thread")]
    async fn an_episode_missing_a_shared_piece_is_not_seeded() {
        let dir = tempfile::tempdir().unwrap();
        let (torrent, have) = library(dir.path()).await;
        let files = files_of(&torrent, &have).unwrap();
        let at = |p: &PathBuf| files.iter().position(|f| f.as_ref() == Some(p)).unwrap();
        let gone = files.iter().position(Option::is_none).unwrap();
        // The episode beside the lost one, and the one beside the episode that stays
        let (beside, whole) = if at(&have[0]).abs_diff(gone) == 1 {
            (at(&have[0]), at(&have[1]))
        } else {
            (at(&have[1]), at(&have[0]))
        };
        let plan = |need: usize, sub: &str| Plan {
            torrent: torrent.clone(),
            files: files.clone(),
            only: None,
            need: Some(need),
            within: Duration::from_secs(60),
            allow: vec!["127.0.0.1".parse().unwrap()],
            peers: Vec::new(),
            dir: dir.path().join(sub),
            port: 0,
        };
        assert!(start(plan(beside, "a")).await.is_err());
        assert!(
            !dir.path().join("a").exists(),
            "a failed seed leaves no folder"
        );
        let seed = start(plan(whole, "b")).await.unwrap();
        assert!(seed.port() > 0);
    }

    /// A seed that takes over from another listens where it did, once the first
    /// has stopped.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_seed_that_takes_over_keeps_the_port() {
        let dir = tempfile::tempdir().unwrap();
        let (torrent, have) = library(dir.path()).await;
        let plan = |port: u16| Plan {
            torrent: torrent.clone(),
            files: files_of(&torrent, &have).unwrap(),
            only: None,
            need: None,
            within: Duration::from_secs(60),
            allow: vec!["127.0.0.1".parse().unwrap()],
            peers: Vec::new(),
            dir: dir.path().join("seed"),
            port,
        };
        let first = start(plan(0)).await.unwrap();
        let port = first.port();
        first.stop().await;
        let second = start(plan(port)).await.unwrap();
        assert_eq!(second.port(), port);
    }
}
