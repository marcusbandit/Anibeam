//! Casting: an episode played on a Chromecast or a DLNA TV, with the phone or the desktop as
//! the remote. The receiver fetches the episode from a small server here. Nothing is
//! re-encoded: a Matroska file is cut into HLS over fragmented MP4 as it is asked for
//! (`anibeam_remux`), and an episode another Anibeam holds comes from it cut the same way.
//! Only what the TV cannot decode comes converted, from a machine that can.
//!
//! `link` is the state the shells show (#1977): the linked TV, the episode on it, and the
//! playback session around it. `tv` is one device and what plays on it, `castv2` and `dlna`
//! speak to it, `server` is what it fetches from and `relay` what comes from another machine.
//! A DLNA TV gets the file as it is, which most take, and the same fragments as one
//! progressive stream when it refuses.
//!
//! `CastStart` and `CastStartStream` are for a shell that runs the playback session itself
//! and ticks it with `CastChanged`.

#[cfg(feature = "cast")]
pub mod castv2;
#[cfg(feature = "cast")]
pub mod discover;
#[cfg(feature = "cast")]
pub mod dlna;
#[cfg(feature = "cast")]
mod link;
#[cfg(feature = "cast")]
pub mod relay;
#[cfg(feature = "cast")]
pub mod server;
#[cfg(feature = "cast")]
mod tv;

use crate::Playback;
use anibeam_contract::*;

#[derive(Default)]
pub struct Cast {
    #[cfg(feature = "cast")]
    inner: std::sync::Arc<tv::Inner>,
}

/// Takes the picture off the TV, as nothing feeds it any more.
pub fn shutdown(playback: &std::sync::Arc<Playback>) {
    #[cfg(feature = "cast")]
    if tv::is_linked(playback) {
        link::end(playback);
        // The word has to go out before the runtime it goes out on ends.
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    #[cfg(not(feature = "cast"))]
    let _ = playback;
}

/// Every `Cast*` call.
pub fn call(playback: &std::sync::Arc<Playback>, call: Call) -> Result<Reply, CoreError> {
    #[cfg(feature = "cast")]
    {
        answer(playback, call)
    }
    #[cfg(not(feature = "cast"))]
    {
        let _ = playback;
        match call {
            Call::CastDevices => Ok(Reply::CastDevices {
                devices: Vec::new(),
            }),
            Call::CastStatus => Ok(Reply::CastState { state: None }),
            Call::GetCastLink => Ok(Reply::CastLink { link: None }),
            _ => Err(CoreError::invalid(
                "cast",
                anibeam_contract::i18n::tr("core-cast-not-built", &[]),
            )),
        }
    }
}

#[cfg(feature = "cast")]
fn answer(playback: &std::sync::Arc<Playback>, call: Call) -> Result<Reply, CoreError> {
    use anibeam_remux::Subs;
    use tv::{About, Ask, Move, Source};

    let play = |device: String, ask: Ask| {
        let found = tv::find_device(&tv::inner(playback), &device)?;
        link::hand_over(playback, &device);
        let (_, state) = tv::play(playback, found, ask)?;
        Ok(Reply::CastState { state: Some(state) })
    };
    let act = |m: Move| tv::act(playback, m).map(|()| Reply::Ok);
    match call {
        Call::CastDevices => Ok(Reply::CastDevices {
            devices: tv::look(playback),
        }),
        Call::CastStatus => Ok(Reply::CastState {
            state: tv::state(playback),
        }),
        Call::CastStart {
            device,
            file,
            start,
            audio_track,
            subtitle,
        } => {
            let path: String = playback.services.store.read(|c| {
                c.query_row("SELECT path FROM files WHERE id = ?1", [file as i64], |r| {
                    r.get(0)
                })
                .map_err(|_| CoreError::NotFound {
                    what: Entity::File,
                    id: file,
                })
            })?;
            let path = std::path::PathBuf::from(path);
            if matches!(subtitle, CastSubtitle::Track { .. }) && !tv::is_matroska(&path) {
                return Err(CoreError::invalid(
                    "subtitle",
                    anibeam_contract::i18n::tr("core-cast-subtitles-inside", &[]),
                ));
            }
            let title = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            play(
                device,
                Ask {
                    file,
                    source: Source::Here {
                        path,
                        audio: audio_track,
                        subtitle: match subtitle {
                            CastSubtitle::None => None,
                            CastSubtitle::Track { number } => Some(Subs::Track(number)),
                            CastSubtitle::File { path } => Some(Subs::File(path.into())),
                        },
                    },
                    about: About {
                        title,
                        ..About::default()
                    },
                    start,
                    duration: 0.0,
                    paused: false,
                },
            )
        }
        Call::CastStartStream {
            device,
            url,
            title,
            start,
            duration,
        } => play(
            device,
            Ask {
                file: 0,
                source: Source::There {
                    original: original(&url),
                    converted: url,
                },
                about: About {
                    title,
                    ..About::default()
                },
                start,
                duration,
                paused: false,
            },
        ),
        Call::CastPlay => act(Move::Play),
        Call::CastPause => act(Move::Pause),
        Call::CastSeek { to } => act(Move::Seek(to)),
        Call::CastStop => {
            link::end(playback);
            Ok(Reply::Ok)
        }
        call => link::call(playback, call),
    }
}

/// Where the same machine serves as it is what it converts at `url`: the same file, the same
/// tracks.
#[cfg(feature = "cast")]
fn original(url: &str) -> Option<String> {
    let (file, rest) = url.split_once("/hls/")?;
    let query = rest.split_once('?').map_or("", |(_, q)| q);
    let place = |key: &str| {
        query
            .split('&')
            .find_map(|p| p.strip_prefix(key)?.strip_prefix('='))
            .and_then(|v| v.parse().ok())
    };
    let own = anibeam_host_api::file_path(0);
    let path = anibeam_host_api::cast_path(0, place("audio"), place("burn"));
    Some(format!("{file}{}", &path[own.len()..]))
}

#[cfg(all(test, feature = "cast"))]
mod tests {
    #[test]
    fn the_original_of_a_conversion_is_the_same_file_and_tracks() {
        let at = "http://198.51.100.7:8790/t/abc/api/v1/files/7";
        assert_eq!(
            super::original(&format!("{at}/hls/1080/index.m3u8?audio=1&burn=0")),
            Some(format!("{at}/cast/index.m3u8?audio=1&subs=0"))
        );
        assert_eq!(super::original("http://198.51.100.7/list.m3u8"), None);
    }
}
