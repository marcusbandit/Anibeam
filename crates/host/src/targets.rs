//! Where a download goes (#1779): this device, or a host this device reads. A download or
//! a subscription whose first target is a host is handed to that host's own downloads
//! over its call route, the way the phone does it (#733), and the host's client fetches
//! it into its library. Nothing about it passes through anything but the two devices.
//!
//! The target is a list so #1780 can try the next device while one is away or full;
//! today the first is taken, and one that does not answer fails the download.

use std::sync::Arc;
use std::time::Duration;

use anibeam_contract::*;
use anibeam_foundation::jobs::Finished;
use anibeam_host_api as wire;
use anibeam_library::overlay::{self, HostLibrary};

use crate::Host;
use crate::libraries;

/// How long a forwarded download may take: the host waits up to 15 seconds for its own
/// job before it answers that it is still going.
const FORWARD_FOR: Duration = Duration::from_secs(25);

/// The hosts read last, as targets. Starts a read when the last is a minute old.
pub fn list(host: &Arc<Host>) -> Vec<HostTarget> {
    libraries::read(host, false);
    host.libraries
        .libraries()
        .iter()
        .map(|l| HostTarget {
            device: l.name.clone(),
            downloads: l.features.iter().any(|f| f == wire::FEATURE_DOWNLOADS),
            receives: l.features.iter().any(|f| f == wire::FEATURE_RECEIVE),
        })
        .collect()
}

/// The host a target list sends to: its first entry, when that is a host. None for this
/// device.
pub fn first_host(to: &[Target]) -> Option<&str> {
    to.first()
        .filter(|t| t.holder == Holder::Host)
        .map(|t| t.device.as_str())
}

/// The host read under `device` that takes downloads from this device.
fn downloads_host(host: &Host, device: &str) -> Result<HostLibrary, CoreError> {
    let (library, _) = host.libraries.named(device).ok_or_else(|| away(device))?;
    if !library
        .features
        .iter()
        .any(|f| f == wire::FEATURE_DOWNLOADS)
    {
        return Err(CoreError::service(
            "host",
            "no-downloads",
            i18n::tr("core-target-no-downloads", &[("device", device.into())]),
        ));
    }
    Ok(library)
}

/// An error from asking a host, in words that name it. One it did not answer is away;
/// one it answered with is its own trouble (its torrent client, its disk), never this
/// device's, so it is not passed on as if it happened here.
pub(crate) fn from_host(e: CoreError, device: &str) -> CoreError {
    let why = match e {
        CoreError::Service {
            service,
            code,
            message,
        } if service == "host" => match code.as_str() {
            "unreachable" => return away(device),
            "refused" => message,
            _ => return CoreError::service("host", &code, message),
        },
        CoreError::Service { message, .. } => message,
        e => e.to_string(),
    };
    CoreError::service(
        "host",
        "failed-there",
        i18n::tr(
            "core-target-failed",
            &[("device", device.into()), ("error", why.into())],
        ),
    )
}

pub(crate) fn away(device: &str) -> CoreError {
    CoreError::service(
        "host",
        "away",
        i18n::tr("core-target-away", &[("device", device.into())]),
    )
}

/// The host's own id for a series this device names: a host's series by its id here, or
/// one of this device's that the host holds too, found the way the library lays the two
/// over each other. None when the host does not hold it, and the host downloads into a
/// new folder under the show's name.
fn their_series(host: &Host, library: &HostLibrary, series: Option<u64>) -> Option<u64> {
    let id = series?;
    if let Some((index, theirs)) = overlay::split(id) {
        return (index == library.index).then_some(theirs);
    }
    let images = host.services.paths.images_dir();
    let card = host
        .services
        .store
        .read(|c| anibeam_library::cards::cards_for(c, &images, &[id]))
        .ok()?
        .into_iter()
        .next()?;
    library
        .snapshot
        .series
        .iter()
        .find(|s| overlay::same_series(&card, s))
        .map(|s| s.id)
}

/// Hands a download to the host its options name first, as a job here that ends when the
/// host took it: `TorrentsAdded`, with the count it was handed and nothing of where.
pub fn download(
    host: &Arc<Host>,
    items: Vec<Release>,
    name: Option<String>,
    options: DownloadOptions,
) -> Result<u64, CoreError> {
    let device = first_host(&options.to).unwrap_or_default().to_string();
    let library = downloads_host(host, &device)?;
    if items.is_empty() {
        return Err(CoreError::invalid(
            "items",
            i18n::tr("core-downloads-nothing-selected", &[]),
        ));
    }
    // What this device's files are, the host's are not: nothing there is replaced or
    // cancelled, and the host decides for itself whether it rolls.
    let options = DownloadOptions {
        sequential: options.sequential,
        provider: options.provider,
        series: their_series(host, &library, options.series),
        rolling: options.rolling,
        needs_video: options.needs_video,
        ..DownloadOptions::default()
    };
    let count = items.len() as u64;
    let call = Call::DownloadReleasesWith {
        items,
        name,
        options,
    };
    Ok(hand_over(host, library.index, call, count, device))
}

/// The job that sends one download call of `count` items to a host.
fn hand_over(host: &Arc<Host>, index: u16, call: Call, count: u64, device: String) -> u64 {
    let owner = host.clone();
    host.services
        .jobs
        .clone()
        .start(JobKind::Download, move |_| async move {
            libraries::post(&owner, index, &call, FORWARD_FOR)
                .await
                .map_err(|e| from_host(e, &device))?;
            Ok(Finished {
                plain: Some(words!(
                    "core-target-downloads-sent",
                    count = count,
                    device = device.clone()
                )),
                level: Level::Info,
                message: format!("Handed {count} releases to {device}'s downloads"),
                body: EventBody::TorrentsAdded {
                    result: AddedTorrents {
                        count,
                        save_path: String::new(),
                        tags: Vec::new(),
                        hashes: Vec::new(),
                    },
                },
            })
        })
}

/// Hands one film to the host `to` names first, as `download` does: it goes into the
/// host's film folder.
pub fn movie(
    host: &Arc<Host>,
    link: String,
    needs_video: bool,
    to: &[Target],
) -> Result<u64, CoreError> {
    let device = first_host(to).unwrap_or_default().to_string();
    let library = downloads_host(host, &device)?;
    let call = Call::DownloadMovie {
        link,
        needs_video,
        to: Vec::new(),
    };
    Ok(hand_over(host, library.index, call, 1, device))
}

/// Subscribes on the host `to` names first, as `download` does: the host's client follows
/// the feed and its library takes the episodes. Ends in `Subscribed` under the name asked.
#[allow(clippy::too_many_arguments)]
pub fn subscribe(
    host: &Arc<Host>,
    query: String,
    endpoint: String,
    items: Vec<Release>,
    name: Option<String>,
    wire_query: Option<String>,
    series: Option<u64>,
    to: Vec<Target>,
) -> Result<u64, CoreError> {
    let device = first_host(&to).unwrap_or_default().to_string();
    let library = downloads_host(host, &device)?;
    let shown = name.clone().unwrap_or_else(|| query.clone());
    let call = Call::Subscribe {
        query,
        endpoint,
        items,
        name,
        wire_query,
        series: their_series(host, &library, series),
        to: Vec::new(),
    };
    let owner = host.clone();
    Ok(host
        .services
        .jobs
        .clone()
        .start(JobKind::Subscribe, move |_| async move {
            libraries::post(&owner, library.index, &call, FORWARD_FOR)
                .await
                .map_err(|e| from_host(e, &device))?;
            Ok(Finished {
                plain: Some(words!(
                    "core-target-subscribed",
                    name = shown.clone(),
                    device = device.clone()
                )),
                level: Level::Info,
                message: format!("Subscribed to {shown} on {device}"),
                body: EventBody::Subscribed {
                    result: Subscribed {
                        name: shown,
                        feed_url: String::new(),
                        save_path: String::new(),
                        must_contain: String::new(),
                        must_not_contain: String::new(),
                        tags: Vec::new(),
                    },
                },
            })
        }))
}

/// Whether a call would send something on to a host this device reads: a download or a
/// subscription aimed at one. A call that came in over the host API never may.
pub fn aims_at_a_host(call: &Call) -> bool {
    match call {
        Call::DownloadReleasesWith { options, .. } => first_host(&options.to).is_some(),
        Call::Subscribe { to, .. } | Call::DownloadMovie { to, .. } => first_host(to).is_some(),
        Call::SendToHost { .. } | Call::ListTargets => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_host_first_sends_anything_on() {
        assert_eq!(first_host(&[]), None);
        assert_eq!(first_host(&[Target::here(), Target::host("desk")]), None);
        assert_eq!(
            first_host(&[Target::host("desk"), Target::here()]),
            Some("desk")
        );
        let download = |to| Call::DownloadReleasesWith {
            items: Vec::new(),
            name: None,
            options: DownloadOptions {
                to,
                ..DownloadOptions::default()
            },
        };
        assert!(!aims_at_a_host(&download(Vec::new())));
        assert!(aims_at_a_host(&download(vec![Target::host("desk")])));
        assert!(!aims_at_a_host(&Call::About));
        assert!(aims_at_a_host(&Call::DownloadMovie {
            link: String::new(),
            needs_video: false,
            to: vec![Target::host("desk")],
        }));
    }

    #[test]
    fn a_hosts_own_trouble_is_said_as_the_hosts() {
        let code = |service: &str, code: &str| match from_host(
            CoreError::service(service, code, "why"),
            "desk",
        ) {
            CoreError::Service {
                service,
                code,
                message,
            } => (service, code, message),
            e => panic!("{e:?}"),
        };
        // Only a host that did not answer is away: its torrent client being down is not.
        assert_eq!(code("host", "unreachable").1, "away");
        for there in ["unreachable", "not_running", "unauthorized"] {
            let (service, code, message) = code("qBittorrent", there);
            assert_eq!((&*service, &*code), ("host", "failed-there"));
            assert!(message.contains("desk"), "{message}");
        }
        // What the host said in whole sentences stays as it said it.
        assert_eq!(code("host", "conflict").2, "why");
    }
}
