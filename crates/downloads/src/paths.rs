//! Where the core's own engine saves what it adds, and the folder names it
//! saves under, as anirss decides both.
//!
//! Each of the three settings is taken from the first place that has it: the
//! core's own blob (`store::settings::DOWNLOAD_PATHS`, its save folder set by
//! `SetSaveFolder` and only for a client that keeps its files here), then, for
//! Anibeam's own qBittorrent, the first library folder (#1005), then anirss's
//! `config.toml` when there is one (read, never written), then qBittorrent's
//! own default save folder, the films' folder being the same, and the tag
//! `Anime`, as anirss's defaults tag.
//!
//! Anibeam's own qBittorrent writes to this machine's disk, so anirss's folders
//! count for it only while they are here: its config may be for a client on another
//! machine (#1193). With the library's drive not connected a new show waits for it, as it does
//! for the drive of a folder picked in Settings, and when qBittorrent's own default is missing
//! the folder Anibeam gives its client takes its place. A drive's mount point that is still
//! there as a plain folder is not the drive (`library::drives`, #1690).

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use anibeam_contract::*;
use anibeam_foundation::paths::{normalise, under};
use anibeam_foundation::services::Services;
use anibeam_foundation::store::settings as kv;
use anibeam_library::drives::{self, Drives, Pick};

use super::home::AnirssHome;
use super::qbt::QbtClient;
use super::settings;

/// The settings blob's key.
pub const KEY: &str = kv::DOWNLOAD_PATHS;

/// anirss's `[qbittorrent].tags` default.
const DEFAULT_TAG: &str = "Anime";

/// The films' folder under a library or picked save folder, the name the library scan reads
/// films from (`library::walk::is_movies_folder_name`).
const MOVIES: &str = "Movies";

/// Where one add or subscription saves, and how it is tagged.
#[derive(Clone, Debug, PartialEq)]
pub struct SavePaths {
    /// Each show's own folder goes under this.
    pub save_base: String,
    /// Films go straight into this, with no folder of their own.
    pub movie_path: String,
    pub tags: Vec<String>,
    /// `save_base` is on a drive that is not connected: nothing new may save there, or it
    /// would land on the system disk under the drive's mount point.
    pub away: bool,
}

impl SavePaths {
    /// The folder a new show's own folder goes under, refused while its drive is out.
    pub fn for_shows(&self) -> Result<&str, CoreError> {
        if self.away {
            return Err(self.unavailable());
        }
        Ok(&self.save_base)
    }

    /// The folder films go into, refused while it is on the drive that is out.
    pub fn for_films(&self) -> Result<&str, CoreError> {
        if self.away && Path::new(&self.movie_path).starts_with(&self.save_base) {
            return Err(self.unavailable());
        }
        Ok(&self.movie_path)
    }

    fn unavailable(&self) -> CoreError {
        CoreError::Unavailable {
            path: self.save_base.clone(),
        }
    }
}

/// What one place says, each field `None` where it says nothing. An empty
/// tag list is a choice of no tags, not silence.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Chosen {
    #[serde(default)]
    pub save_base: Option<String>,
    #[serde(default)]
    pub movie_path: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
}

impl Chosen {
    /// Each field from `self`, else from `other`.
    fn or(self, other: Chosen) -> Chosen {
        let path = |p: Option<String>| p.filter(|p| !p.trim().is_empty());
        Chosen {
            save_base: path(self.save_base).or(path(other.save_base)),
            movie_path: path(self.movie_path).or(path(other.movie_path)),
            tags: self.tags.or(other.tags),
        }
    }
}

/// anirss's `[downloads] save_base`, `movie_path` and `[qbittorrent] tags`,
/// with `~` expanded against `home`, as the anirss Anibeam runs expands them.
/// Nothing when the file is missing or does not read.
pub fn from_anirss_config(path: &Path, home: &AnirssHome) -> Chosen {
    let home = home.dir();
    let Ok(text) = std::fs::read_to_string(path) else {
        return Chosen::default();
    };
    let Ok(doc) = toml::from_str::<toml::Table>(&text) else {
        return Chosen::default();
    };
    let downloads = doc.get("downloads");
    let path_of = |key: &str| {
        downloads
            .and_then(|d| d.get(key))
            .and_then(|v| v.as_str())
            .map(|p| expand_under(p, home.as_deref()))
    };
    let tags = doc
        .get("qbittorrent")
        .and_then(|q| q.get("tags"))
        .and_then(|t| t.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|t| t.as_str().map(str::to_string))
                .collect()
        });
    Chosen {
        save_base: path_of("save_base"),
        movie_path: path_of("movie_path"),
        tags,
    }
}

/// The settings as far as the core can tell without asking the torrent client.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    /// `None` when only the client's own default folder is left.
    pub save_base: Option<String>,
    pub from: SaveFolderFrom,
    /// A bare `Movies` is the folder of that name under the client's own default.
    pub movie_path: Option<String>,
    pub tags: Option<Vec<String>>,
    /// `save_base` is a library folder or a picked one whose drive is not connected.
    pub away: bool,
}

/// How many of a library folder's shows are looked for to tell it from a bare mount point.
const SHOWS_LOOKED_FOR: usize = 20;

/// The library folder new shows go under, and whether its drive is out: the first one that is
/// connected, else the first one scanned on this machine that is gone from the disk or whose
/// drive is. One that came in with an import from another machine was never scanned here.
///
/// The disk decides, not the source's `available` mark, which only a scan updates (#1191); the
/// mark only puts the others first. They are looked at one at a time, so a share that stopped
/// answering holds nothing up while another folder is connected.
fn library_folder(
    services: &Services,
    drives: &Drives,
) -> Result<Option<(String, bool)>, CoreError> {
    let rows: Vec<(String, bool, Vec<String>)> = services.store.read(|c| {
        let mut sources = c.prepare(
            "SELECT id, path, scanned_at IS NOT NULL FROM sources
             ORDER BY available DESC, added_at, id",
        )?;
        let mut shows = c.prepare(
            "SELECT path FROM series WHERE source_id = ?1 AND missing_since IS NULL LIMIT ?2",
        )?;
        let found = sources
            .query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get(2)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        found
            .into_iter()
            .map(|(id, path, scanned)| {
                let held = shows
                    .query_map((id, SHOWS_LOOKED_FOR as i64), |r| r.get(0))?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok((path, scanned, held))
            })
            .collect()
    })?;
    // A drive no scan has seen mounted may have left its mount point as an empty folder, so a
    // folder that held shows must have one of them. One with none is neither connected nor gone:
    // a library whose last show was deleted looks the same, so it is passed over and nothing
    // waits for it. One that cannot be read takes no downloads either.
    let connected = rows.iter().find(|(path, _, held)| {
        std::fs::read_dir(path).is_ok()
            && !drives.source_out(path)
            && (held.is_empty() || held.iter().any(|p| Path::new(p).exists()))
    });
    if let Some((path, ..)) = connected {
        return Ok(Some((path.clone(), false)));
    }
    let gone = rows
        .iter()
        .find(|(path, scanned, _)| *scanned && gone(path, drives));
    Ok(gone.map(|(path, ..)| (path.clone(), true)))
}

/// Whether a library folder is not there, or only the mount point of its drive is.
fn gone(source: &str, drives: &Drives) -> bool {
    !Path::new(source).is_dir() || drives.source_out(source)
}

/// What says whether a folder's drive is connected.
struct Whereabouts {
    /// The library folders scanned on this machine.
    sources: Vec<String>,
    drives: Drives,
    picks: Vec<Pick>,
}

impl Whereabouts {
    fn load(c: &Connection) -> Result<Whereabouts, CoreError> {
        let mut stmt = c.prepare("SELECT path FROM sources WHERE scanned_at IS NOT NULL")?;
        let sources = stmt.query_map([], |r| r.get(0))?;
        Ok(Whereabouts {
            sources: sources.collect::<Result<_, _>>()?,
            drives: Drives::load(c)?,
            picks: drives::picks(c)?,
        })
    }

    /// The library or picked folder that `folder` is in and whose drive is not connected, or
    /// `folder` itself on such a drive: nothing saves there now, and what is saved there cannot
    /// be reached. Paths are compared as written, so no other folder's share is asked.
    fn away(&self, folder: &str) -> Option<String> {
        let source = self.source(folder);
        if let Some(source) = source
            && gone(source, &self.drives)
        {
            return Some(source.clone());
        }
        match self.pick(folder) {
            Some(pick) => pick.out().then(|| pick.folder.clone()),
            None => (source.is_none() && self.drives.out(folder)).then(|| folder.to_string()),
        }
    }

    /// The library folder that `folder` is in.
    fn source(&self, folder: &str) -> Option<&String> {
        self.sources.iter().find(|s| under(folder, s))
    }

    /// The pick that says which drive `folder` is on: the nearest whose mount is known, since
    /// one above it, or a library folder that was beside it, may be on a drive long retired.
    /// None when the library knows better. In a library folder, whose scans know its drive,
    /// only a drive mounted further in is news. Outside one, a library drive mounted or
    /// linked inside the pick is nearer.
    fn pick(&self, folder: &str) -> Option<&Pick> {
        let picks = self.picks.iter().filter(|p| under(folder, &p.folder));
        let known = picks.filter_map(|p| Some((p, Path::new(p.mount.as_deref()?))));
        let (pick, mount) = known.max_by_key(|(p, _)| p.folder.len())?;
        let speaks = match self.source(folder) {
            Some(source) => drives::below(mount, Path::new(source)),
            None => !self.drives.between(&pick.folder, folder),
        };
        speaks.then_some(pick)
    }
}

/// `Whereabouts::away`, off the store as it stands.
pub(crate) fn drive_away(services: &Services, folder: &str) -> Result<Option<String>, CoreError> {
    Ok(services.store.read(Whereabouts::load)?.away(folder))
}

/// Whether `folder` waits only for the drive of a folder picked before, which is not the save
/// folder any more. That drive may be gone for good, and nothing else would say so. One the
/// library is on too comes back, or its library folder is removed.
pub(crate) fn given_up(services: &Services, folder: &str) -> Result<bool, CoreError> {
    let (known, stored) = services.store.read(|c| {
        let stored: Chosen = kv::get_or_default(c, KEY)?;
        Ok((Whereabouts::load(c)?, stored))
    })?;
    let dir = AnirssHome::of(&services.paths).dir();
    let now = stored
        .save_base
        .map(|p| normalise(&expand_under(&p, dir.as_deref())));
    let waits = |p: &Pick| p.out() && now.as_ref() != Some(&p.folder);
    let library = known.source(folder);
    let library = library.is_some_and(|s| gone(s, &known.drives)) || known.drives.out(folder);
    Ok(!library && known.pick(folder).is_some_and(waits))
}

/// What anirss's config says for a client that writes to this machine's disk: a folder that
/// is not here is another machine's, or on a drive that is out. A missing one under the home
/// folder is no exception, as it is for the client's own default (`can_be_made`): two machines
/// may share a user name. The films' folder may still be made inside a save folder that is
/// here; any other missing one becomes `Movies` beside the shows, so films never land loose
/// among them.
fn on_this_machine(config: Chosen, known: &Whereabouts) -> Chosen {
    let here = |p: &str| Path::new(p).is_dir() && known.away(p).is_none();
    let save_base = config.save_base.filter(|p| here(p));
    let films = config.movie_path.filter(|p| !p.trim().is_empty());
    let movie_path = films.map(|films| {
        let at = Path::new(&films);
        match &save_base {
            _ if here(&films) => films,
            Some(base) if at.starts_with(base) && known.away(&films).is_none() => films,
            Some(base) => join(base, MOVIES),
            None => MOVIES.to_string(),
        }
    });
    Chosen {
        save_base,
        movie_path,
        tags: config.tags,
    }
}

/// The blob's folder, then the first library folder for Anibeam's own qBittorrent, then
/// anirss's config. A folder picked here is a path on this machine, so it counts only for a
/// client that keeps its files here (`here`, from `settings::files_here`): one whose drive is
/// known and out is waited for, marked `away`, and any other missing one falls back. The
/// user's own client never gets the library folder: it keeps the folders it had, and they are
/// never looked for here, since even one on a local address may be a tunnel.
///
/// With none of the library's folders connected, the first one scanned here that is gone is
/// still the answer, marked `away`, and adds wait for its drive (`SavePaths::for_shows`).
pub fn planned(
    services: &Services,
    s: &DownloadSettings,
    here: bool,
) -> Result<Planned, CoreError> {
    let (stored, known) = services.store.read(|c| {
        let stored: Chosen = kv::get_or_default(c, KEY)?;
        Ok((stored, Whereabouts::load(c)?))
    })?;
    // A sandbox's `~` is its own home, the one the anirss it runs sees (#637)
    let home = AnirssHome::of(&services.paths);
    let dir = home.dir();
    let stored = Chosen {
        save_base: stored.save_base.map(|p| expand_under(&p, dir.as_deref())),
        movie_path: stored.movie_path.map(|p| expand_under(&p, dir.as_deref())),
        tags: stored.tags,
    };
    let mut config = settings::anirss_config_path(services)
        .map(|p| from_anirss_config(&p, &home))
        .unwrap_or_default();
    let managed = s.torrent_mode == TorrentMode::Managed;

    let picked = stored
        .save_base
        .clone()
        .filter(|p| !p.trim().is_empty() && here)
        .and_then(|p| {
            let out = known.away(&p).is_some();
            (out || Path::new(&p).is_dir()).then_some((p, out))
        });
    let library = if managed && picked.is_none() {
        library_folder(services, &known.drives)?
    } else {
        None
    };
    // Looked for on the disk only when it is needed: it may be on a share that hangs
    if managed && picked.is_none() && library.is_none() {
        config = on_this_machine(config, &known);
    }
    let away = picked
        .as_ref()
        .or(library.as_ref())
        .is_some_and(|(_, out)| *out);
    let (save_base, from) = match (picked, library) {
        (Some((base, _)), _) => (Some(base), SaveFolderFrom::Chosen),
        (None, Some((path, _))) => (Some(path), SaveFolderFrom::Library),
        (None, None) => match config.save_base.clone() {
            Some(base) => (Some(base), SaveFolderFrom::Helper),
            None => (None, SaveFolderFrom::Client),
        },
    };
    // anirss's films' folder goes with its save folder. A folder picked here, or the
    // library, takes the films into a Movies folder under it, the folder the library reads
    // films from, so they never land loose beside the shows. Its tags stand either way.
    let theirs = matches!(from, SaveFolderFrom::Helper | SaveFolderFrom::Client);
    let films = match (&save_base, theirs) {
        (Some(base), false) => Some(join(base, MOVIES)),
        _ => config.movie_path.clone(),
    };
    let rest = Chosen {
        save_base: None,
        ..stored
    }
    .or(Chosen {
        save_base: None,
        movie_path: films,
        tags: config.tags.clone(),
    });
    Ok(Planned {
        save_base,
        from,
        movie_path: rest.movie_path,
        tags: rest.tags,
        away,
    })
}

/// Whether a folder is the root or the home folder. A save folder's own subfolders are what
/// removing a subscription with its files trashes, so neither is ever one.
fn root_or_home(folder: &str) -> bool {
    let at = real(folder);
    let home = std::env::home_dir().map(|h| real(&h.to_string_lossy()));
    at.parent().is_none() || home.as_ref() == Some(&at)
}

/// Saves the folder new shows go under; `None` or an empty one goes back to the default.
/// The rest of the blob stays as it is.
pub fn set_save_folder(services: &Services, folder: Option<&str>) -> Result<(), CoreError> {
    let folder = folder.map(str::trim).filter(|f| !f.is_empty());
    if let Some(f) = folder
        && !Path::new(f).is_absolute()
    {
        return Err(CoreError::invalid(
            "folder",
            anibeam_contract::i18n::tr(
                "core-downloads-save-folder-not-absolute",
                &[("folder", f.into())],
            ),
        ));
    }
    if let Some(f) = folder
        && (!Path::new(f).is_dir() || root_or_home(f))
    {
        return Err(CoreError::invalid(
            "folder",
            anibeam_contract::i18n::tr(
                "core-downloads-save-folder-unusable",
                &[("folder", f.into())],
            ),
        ));
    }
    let picked = folder.map(Pick::of);
    // One picked before the list was kept: its drive is looked up while it may still be there
    let (stored, known) = services.store.read(|c| {
        let stored: Chosen = kv::get_or_default(c, KEY)?;
        Ok((stored, Whereabouts::load(c)?))
    })?;
    let before = stored.save_base.map(|b| normalise(&b));
    let before = before
        .filter(|b| b != "/" && !known.picks.iter().any(|p| p.folder == *b))
        .map(
            |b| match Path::new(&b).is_dir() && known.away(&b).is_none() {
                true => Pick::of(&b),
                false => Pick {
                    folder: b,
                    mount: None,
                },
            },
        );
    services.store.write(move |c| {
        let mut blob: Chosen = kv::get(c, KEY)?.unwrap_or_default();
        let mut picks = drives::picks(c)?;
        blob.save_base = None;
        picks.extend(before);
        if let Some(picked) = picked {
            picks.retain(|p| p.folder != picked.folder);
            blob.save_base = Some(picked.folder.clone());
            picks.push(picked);
        }
        drives::set_picks(c, picks)?;
        kv::set(c, KEY, &blob)
    })
}

/// The three settings as they stand: `planned`, then qBittorrent's default folder, asked
/// only when nothing else names one. Never an error for a drive that is out: removing a
/// subscription, or an add that names its own folder, needs no save folder.
pub async fn resolve(services: &Services, qbt: &QbtClient) -> Result<SavePaths, CoreError> {
    let s = settings::read(services)?;
    let chosen = planned(services, &s, settings::files_here(&s))?;
    if chosen.from == SaveFolderFrom::Chosen
        && !chosen.away
        && let Some(folder) = &chosen.save_base
        && let Some(now) = drives::pick_used(&services.store, folder)?
    {
        let take = move |c: &mut Connection| drives::take_picks(c, &[now]);
        services.store.write_async(take).await?;
    }
    let managed = s.torrent_mode == TorrentMode::Managed;
    let save_base = match chosen.save_base {
        Some(base) => base,
        None => {
            let base = qbt.default_save_path().await?;
            if base.is_empty() {
                return Err(CoreError::invalid(
                    "save_path",
                    anibeam_contract::i18n::tr("core-downloads-no-default-folder", &[]),
                ));
            }
            match AnirssHome::of(&services.paths).save_dir() {
                Some(own) if managed && !can_be_made(services, &base)? => {
                    own.to_string_lossy().into_owned()
                }
                _ => base,
            }
        }
    };
    Ok(SavePaths {
        movie_path: match chosen.movie_path {
            Some(films) if managed && films == MOVIES => join(&save_base, MOVIES),
            Some(films) => films,
            None => save_base.clone(),
        },
        tags: chosen.tags.unwrap_or_else(|| vec![DEFAULT_TAG.to_string()]),
        save_base,
        away: chosen.away,
    })
}

/// Whether the default folder of Anibeam's own qBittorrent is here, or is one qBittorrent may
/// make: under the home folder, as the one Anibeam gives it is. Anywhere else a missing one
/// was a library or picked folder when the client was set up, and may be on a drive that is
/// out, so the folder Anibeam gives its client takes its place.
fn can_be_made(services: &Services, base: &str) -> Result<bool, CoreError> {
    let at = Path::new(base);
    let home = AnirssHome::of(&services.paths).dir();
    let there = at.is_dir() || home.is_some_and(|h| at.starts_with(h));
    Ok(there && drive_away(services, base)?.is_none())
}

/// The folders removing a subscription with its files may trash under: where `saving`
/// saves now, and every folder Anibeam has saved under before for this client (`default` is
/// the managed client's own default folder, whatever new downloads use now), so a
/// subscription made before the save folder moved (the library's turn in #1005, a folder
/// picked, changed or reset) can still be removed with its files. A library show among them is
/// still guarded on its own (`confined`).
pub fn remove_roots(
    services: &Services,
    saving: &SavePaths,
    default: Option<String>,
) -> Result<Vec<String>, CoreError> {
    let s = settings::read(services)?;
    let home = AnirssHome::of(&services.paths);
    let config = settings::anirss_config_path(services)
        .map(|p| from_anirss_config(&p, &home))
        .unwrap_or_default();
    let mut roots = vec![saving.save_base.clone(), saving.movie_path.clone()];
    roots.extend(default);
    roots.extend(config.save_base);
    roots.extend(config.movie_path);
    if s.torrent_mode == TorrentMode::Managed {
        // The managed client's default before #1005, and the library folders since
        roots.extend(home.save_dir().map(|d| d.to_string_lossy().into_owned()));
        let folders: Vec<String> = services.store.read(|c| {
            let mut stmt = c.prepare("SELECT path FROM sources")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
        })?;
        roots.extend(folders);
    }
    let here = settings::files_here(&s);
    if here {
        let picks = services.store.read(drives::picks)?;
        let dir = home.dir();
        roots.extend(
            picks
                .iter()
                .map(|p| expand_under(&p.folder, dir.as_deref())),
        );
    }
    roots.retain(|r| !r.trim().is_empty());
    if here {
        roots.retain(|r| !root_or_home(r));
    }
    roots.dedup();
    Ok(roots)
}

/// A download or subscription name becomes a folder, so it is one plain
/// path component (anirss `validate_name`).
pub(crate) fn validate_name(name: &str) -> Result<String, CoreError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CoreError::invalid(
            "name",
            anibeam_contract::i18n::tr("core-downloads-name-empty", &[]),
        ));
    }
    if name.contains(['/', '\\']) {
        return Err(CoreError::invalid(
            "name",
            anibeam_contract::i18n::tr("core-downloads-name-slash", &[]),
        ));
    }
    // Windows refuses `:` and the rest in a folder name, so a show titled "Show: Subtitle"
    // failed every episode there (#1751)
    let safe;
    let name = if cfg!(windows) {
        safe = windows_safe(name);
        safe.as_str()
    } else {
        name
    };
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.chars().any(|c| (c as u32) < 32 || c as u32 == 127)
    {
        return Err(CoreError::invalid(
            "name",
            anibeam_contract::i18n::tr(
                "core-downloads-name-not-folder",
                &[("name", format!("{name:?}").into())],
            ),
        ));
    }
    Ok(name.to_string())
}

/// `name` as a folder Windows accepts (#1751): `: ` reads as ` - `, a bare `:` as `-`, the
/// other characters Windows refuses (`< > " | ? *`) are dropped, trailing dots and spaces
/// are trimmed, and a reserved device name such as `CON` or `com1.txt` gets a `_`.
pub(crate) fn windows_safe(name: &str) -> String {
    let mut out = name.replace(": ", " - ").replace(':', "-");
    out.retain(|c| !matches!(c, '<' | '>' | '"' | '|' | '?' | '*'));
    let out = out.trim_end_matches(['.', ' ']).trim_start().to_string();
    let stem = out
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem[3..].chars().all(|c| ('1'..='9').contains(&c)));
    if reserved { format!("{out}_") } else { out }
}

/// The folder for releases: the name given, else the show's from the first
/// title (a season pack's without its season), else `fallback`, as anirss names a download or a subscription.
pub(crate) fn name_for(
    name: Option<&str>,
    items: &[Release],
    fallback: &str,
) -> Result<String, CoreError> {
    match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => validate_name(n),
        None => {
            let shown = items
                .first()
                .map(|i| anibeam_releases::titles::folder_name(&i.title))
                .unwrap_or_default();
            validate_name(if shown.is_empty() { fallback } else { &shown })
        }
    }
}

/// `base/name`, as Python's `posixpath.join` makes it: a forward slash on
/// every host, since the path is qBittorrent's and Windows reads it too.
pub fn join(base: &str, name: &str) -> String {
    if name.starts_with('/') || base.is_empty() {
        name.to_string()
    } else if base.ends_with('/') {
        format!("{base}{name}")
    } else {
        format!("{base}/{name}")
    }
}

/// A path as anirss compares them: `~` expanded, `.`, `..` and repeated
/// slashes folded away (Python's `normpath`), and no trailing slash.
pub fn norm(path: &str) -> String {
    let path = expand_home(path);
    if path.is_empty() {
        return ".".to_string();
    }
    let rooted = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            ".." if rooted => {}
            p => parts.push(p),
        }
    }
    let joined = parts.join("/");
    let out = if rooted {
        format!("/{joined}")
    } else if joined.is_empty() {
        ".".to_string()
    } else {
        joined
    };
    out.trim_end_matches('/').to_string()
}

/// `~` and `~/...` under the home folder; anything else as it is. For the
/// paths the torrent client gives back, which are absolute already.
fn expand_home(path: &str) -> String {
    expand_under(path, std::env::home_dir().as_deref())
}

/// `~` and `~/...` under `home`; anything else, or anything with no home, as it is.
fn expand_under(path: &str, home: Option<&Path>) -> String {
    let path = path.trim();
    let rest = match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => rest,
        _ => return path.to_string(),
    };
    match home {
        Some(home) => format!("{}{rest}", home.to_string_lossy()),
        None => path.to_string(),
    }
}

/// Whether `path` lies strictly inside one of `roots`, links resolved where
/// they exist (anirss `_is_inside`).
pub fn inside(path: &str, roots: &[&str]) -> bool {
    let at = real(path);
    roots.iter().filter(|r| !r.trim().is_empty()).any(|root| {
        let root = real(root);
        at != root && at.starts_with(&root)
    })
}

/// The path with links resolved as far as it exists, the rest kept as it
/// reads (Python's `realpath`).
pub fn real(path: &str) -> PathBuf {
    let normed = PathBuf::from(norm(path));
    let mut rest = Vec::new();
    let mut at = normed.as_path();
    loop {
        if let Ok(found) = std::fs::canonicalize(at) {
            return rest.iter().rev().fold(found, |p, part| p.join(part));
        }
        match (at.parent(), at.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                at = parent;
            }
            _ => return normed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_season_pack_lands_in_its_show_folder() {
        let pack: Release = serde_json::from_value(serde_json::json!({
            "title": "[Grp] Some Show S01 [1080p]",
            "link": "magnet:?xt=urn:btih:0000000000000000000000000000000000000002",
            "source": "feed",
        }))
        .unwrap();
        assert_eq!(name_for(None, &[pack], "Downloads").unwrap(), "Some Show");
    }

    #[test]
    fn a_name_is_one_folder() {
        assert_eq!(validate_name("  Show ").unwrap(), "Show");
        for bad in ["", "a/b", "a\\b", "..", "a\nb"] {
            assert!(validate_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_name_becomes_a_folder_windows_accepts() {
        for (name, safe) in [
            (
                "Nia Liston: The Merciless Maiden",
                "Nia Liston - The Merciless Maiden",
            ),
            ("Re:Zero", "Re-Zero"),
            ("Who Is \"It\"? <Part 1> | A*B", "Who Is It Part 1  AB"),
            ("Show...", "Show"),
            ("Show. ", "Show"),
            ("CON", "CON_"),
            ("nul.mkv", "nul.mkv_"),
            ("com1", "com1_"),
            ("COM0", "COM0"),
            ("Console", "Console"),
            ("Plain Show", "Plain Show"),
        ] {
            assert_eq!(windows_safe(name), safe, "{name:?}");
        }
        assert_eq!(windows_safe("???"), "");
    }

    #[test]
    fn only_a_path_strictly_inside_a_root_counts() {
        assert!(inside("/srv/media/Show", &["/srv/media"]));
        assert!(inside("/srv/media/a/../Show", &["/srv/media/"]));
        assert!(!inside("/srv/media", &["/srv/media"]));
        assert!(!inside("/srv/mediaX/Show", &["/srv/media"]));
        assert!(!inside("/srv/media/../etc", &["/srv/media"]));
        assert!(!inside("/srv/media/Show", &[""]));
    }

    #[test]
    fn anirss_config_gives_the_folders_and_tags() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        std::fs::write(
            &p,
            "[qbittorrent]\nurl = \"http://localhost:9090\"\ntags = [\"TV\", \"New\"]\n\n\
             [downloads]\nsave_base = \"/srv/TV\"\nmovie_path = \"~/Films\"\n",
        )
        .unwrap();
        // A sandbox's `~` is the sandbox's home, never the person's own
        let home = AnirssHome::Sandbox(dir.path().join("home"));
        assert_eq!(
            from_anirss_config(&p, &home),
            Chosen {
                save_base: Some("/srv/TV".into()),
                movie_path: Some(dir.path().join("home/Films").to_string_lossy().into_owned()),
                tags: Some(vec!["TV".into(), "New".into()]),
            }
        );
        assert_eq!(
            from_anirss_config(&dir.path().join("missing.toml"), &home),
            Chosen::default()
        );
    }
}
