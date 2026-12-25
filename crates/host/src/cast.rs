//! The host's episodes for a TV, as they are in the file: the device that casts one passes
//! these playlists and pieces on to it. Nothing is converted, so the picture is the file's
//! own and there is no wait for an encoder (`anibeam_remux` cuts it). `stream` serves the
//! same episode converted, for the TV that cannot decode it.

use std::path::{Path as FilePath, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use anibeam_host_api as wire;
use anibeam_remux::Prepared;
use anibeam_remux::media::segment_named;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};

use super::convert;
use super::server::{Served, error};
use super::stream::{file_of, not_found};
use anibeam_foundation::sync::recover;

/// Episodes kept open at once: the one a TV plays and the one it goes on to.
const OPEN: usize = 3;
/// An episode nobody asked for this long is let go of, with the pieces held for it.
const IDLE: Duration = Duration::from_secs(5 * 60);

/// The episodes TVs play now, the one used last at the end.
#[derive(Clone, Default)]
pub struct Casts(Arc<Mutex<List>>);

#[derive(Default)]
struct List {
    open: Vec<Open>,
    /// `tidy` is on it.
    tidied: bool,
}

/// Filled by the first who asks, while the others wait for it alone.
type Slot = Arc<OnceLock<Result<Arc<Prepared>, String>>>;

struct Open {
    path: PathBuf,
    /// The file's size and time, so one replaced under the same name is opened anew.
    stamp: (u64, Option<SystemTime>),
    query: String,
    slot: Slot,
    used: Instant,
}

/// `audio` and `subs` from the query, the only two it takes, by their place in the file.
fn picks(uri: &Uri) -> (Option<usize>, Option<usize>) {
    let place = |key: &str| {
        uri.query()
            .unwrap_or_default()
            .split('&')
            .filter_map(|p| p.split_once('='))
            .find(|(k, _)| *k == key)
            .and_then(|(_, v)| v.parse().ok())
    };
    (place("audio"), place("subs"))
}

impl Casts {
    /// The episode at `path` with these tracks, opened unless it is.
    fn episode(
        &self,
        path: &FilePath,
        (audio, subs): (Option<usize>, Option<usize>),
    ) -> Result<Arc<Prepared>, String> {
        let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
        let stamp = (meta.len(), meta.modified().ok());
        // The query goes into every name of the playlists, so each asks for the same.
        let path_of = wire::cast_path(0, audio, subs);
        let query = path_of.find('?').map_or("", |at| &path_of[at..]);
        let slot = self.slot(path, stamp, query);
        // Outside the list's lock: a file without an index is read from end to end here, and
        // what other TVs play must go on meanwhile.
        let episode = slot
            .get_or_init(|| Prepared::by_place(path, audio, subs, query).map(Arc::new))
            .clone();
        if episode.is_err() {
            recover(&self.0)
                .open
                .retain(|o| !Arc::ptr_eq(&o.slot, &slot));
        }
        episode
    }

    fn slot(&self, path: &FilePath, stamp: (u64, Option<SystemTime>), query: &str) -> Slot {
        let mut list = recover(&self.0);
        let open = &mut list.open;
        let known = open
            .iter()
            .position(|o| o.path == path && o.stamp == stamp && o.query == query);
        let mut o = match known {
            Some(i) => open.remove(i),
            None => Open {
                path: path.to_path_buf(),
                stamp,
                query: query.to_string(),
                slot: Slot::default(),
                used: Instant::now(),
            },
        };
        o.used = Instant::now();
        let slot = o.slot.clone();
        if open.len() >= OPEN {
            open.remove(0);
        }
        open.push(o);
        if !list.tidied
            && let Ok(rt) = tokio::runtime::Handle::try_current()
        {
            list.tidied = true;
            rt.spawn(tidy(Arc::downgrade(&self.0)));
        }
        slot
    }
}

/// Lets go of the episodes nobody plays any more, until none is left.
async fn tidy(list: std::sync::Weak<Mutex<List>>) {
    loop {
        tokio::time::sleep(IDLE / 5).await;
        let Some(list) = list.upgrade() else { return };
        let mut list = recover(&list);
        list.open.retain(|o| o.used.elapsed() < IDLE);
        if list.open.is_empty() {
            list.tidied = false;
            return;
        }
    }
}

pub async fn piece(
    State(st): State<Arc<Served>>,
    Path((id, name)): Path<(u64, String)>,
    uri: Uri,
) -> Response {
    let Some((path, _)) = file_of(&st, id) else {
        return not_found();
    };
    if name == wire::CAST_STILL {
        return still(&path, &uri).await;
    }
    let casts = st.streams.casts.clone();
    let picks = picks(&uri);
    let answer = tokio::task::spawn_blocking(move || {
        let episode = casts.episode(&path, picks)?;
        let answer = episode.answer(&name);
        Ok::<_, String>((episode, name, answer))
    })
    .await;
    match answer {
        Ok(Ok((episode, name, Some(Ok(answer))))) => {
            if let Some(i) = segment_named(&name) {
                // The next is cut while this one is on its way.
                tokio::task::spawn_blocking(move || episode.segment(i + 1).is_ok());
            }
            (
                [
                    (header::CONTENT_TYPE, answer.mime),
                    (header::CACHE_CONTROL, "no-cache"),
                ],
                Body::from(answer.body),
            )
                .into_response()
        }
        Ok(Ok((_, _, None))) => not_found(),
        // Not a file a TV takes as it is, and the device goes on to the conversion.
        Ok(Err(e)) => error(StatusCode::UNSUPPORTED_MEDIA_TYPE, &e),
        Ok(Ok((_, name, Some(Err(e))))) => {
            tracing::warn!("cast {name}: {e}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "the episode could not be read",
            )
        }
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the episode could not be read",
        ),
    }
}

/// The picture at `?t=` seconds.
pub async fn still(path: &FilePath, uri: &Uri) -> Response {
    let at = uri
        .query()
        .unwrap_or_default()
        .split('&')
        .find_map(|p| p.strip_prefix("t="))
        .and_then(|t| t.parse::<f64>().ok())
        .filter(|t| t.is_finite() && *t >= 0.0)
        .unwrap_or(0.0);
    match convert::still(path, at).await {
        Some(jpeg) => ([(header::CONTENT_TYPE, "image/jpeg")], Body::from(jpeg)).into_response(),
        None => not_found(),
    }
}
