//! Drives a TV from a throwaway core, for trying the protocols against a real or a fake
//! receiver (`ANIBEAM_CAST_DEV` in `discover.rs` names one mDNS does not find). Scans a
//! folder, links to the device whose name contains `<device>`, then does what each argument
//! after it says, printing every change with the time since the start.
//!
//! cargo run --example cast_drive --features cast -- <library dir> <device> \
//!     'episode 2 61.5' 'wait 8' pause 'wait 2' play 'seek 100' 'subs 4' 'volume 0.4' stop
//!
//! `episode <n> [from]` plays the nth file, `stream <url> <from> <length>` an episode
//! another machine converts, `subs [id]` and `audio <id>` switch tracks.

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use anibeam_core::{
    Call, CastLink, Core, CorePaths, Direction, Event, EventBody, EventListener, Reply, Sort, Tab,
};

struct Print(mpsc::Sender<()>, Instant);

impl EventListener for Print {
    fn on_event(&self, e: Event) {
        let at = self.1.elapsed().as_secs_f64();
        match e.body {
            EventBody::CastLinkChanged { link, error } => {
                println!(
                    "{at:7.3} {}",
                    link.map_or(format!("no link {error:?}"), said)
                );
            }
            EventBody::CastDevicesChanged { .. } => {
                let _ = self.0.send(());
            }
            _ => {}
        }
    }
}

fn said(l: CastLink) -> String {
    let item = l.item.map_or("nothing".to_string(), |i| {
        format!(
            "{} {} {:?} audio {:?} subs {:?} next {:?}",
            i.series_title, i.code, i.episode_title, i.audio_on, i.subtitle_on, i.next
        )
    });
    let error = l.error.map_or(String::new(), |e| format!(" error: {e}"));
    format!(
        "{:?} {:.2}/{:.0} volume {:?} [{item}]{error}",
        l.state, l.position, l.duration, l.volume
    )
}

fn files(core: &Core) -> Vec<u64> {
    let list = core.call(Call::ListLibrary {
        tab: Tab::All,
        query: String::new(),
        sort: Sort::Alpha,
        direction: Direction::Asc,
        reveal_hidden: false,
    });
    let Ok(Reply::Library { series, .. }) = list else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for s in series {
        if let Ok(Reply::SeriesDetail { detail }) = core.call(Call::GetSeries { series: s.id }) {
            let all = detail.episodes.iter().chain(&detail.unmatched_files);
            out.extend(all.map(|e| e.file));
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (library, want) = (&args[1], args[2].to_lowercase());
    let root = std::env::temp_dir().join(format!("anibeam-cast-drive-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let core = Core::open(CorePaths::under(&root)).expect("core");
    let (tx, rx) = mpsc::channel();
    let start = Instant::now();
    let _printing = core.subscribe(Arc::new(Print(tx, start)));
    core.call(Call::AddSource {
        path: library.clone(),
    })
    .expect("source");
    core.start().expect("start");
    let mut episodes = Vec::new();
    let until = Instant::now() + Duration::from_secs(20);
    while episodes.is_empty() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(200));
        episodes = files(&core);
    }
    let device = loop {
        let Ok(Reply::CastDevices { devices }) = core.call(Call::CastDevices) else {
            panic!("no casting in this build");
        };
        let named = |n: &str| n.to_lowercase().contains(&want);
        if let Some(d) = devices.into_iter().find(|d| named(&d.name)) {
            break d;
        }
        rx.recv_timeout(Duration::from_secs(12)).expect("a device");
    };
    let mut calls = vec!["connect".to_string()];
    calls.extend_from_slice(&args[3..]);
    for line in calls {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |i: usize| words.get(i).and_then(|w| w.parse::<f64>().ok());
        let id = |i: usize| number(i).map(|n| n as u64);
        let call = match words[0] {
            "wait" => {
                std::thread::sleep(Duration::from_secs_f64(number(1).unwrap_or(1.0)));
                continue;
            }
            "connect" => Call::CastConnect {
                device: device.id.clone(),
            },
            "episode" => Call::CastEpisode {
                file: episodes[id(1).unwrap_or(1) as usize - 1],
                from: number(2),
            },
            "stream" => Call::CastStartStream {
                device: device.id.clone(),
                url: words[1].to_string(),
                title: "Sample Show".into(),
                start: number(2).unwrap_or(0.0),
                duration: number(3).unwrap_or(0.0),
            },
            "play" => Call::CastPlay,
            "pause" => Call::CastPause,
            "seek" => Call::CastSeek {
                to: number(1).unwrap_or(0.0),
            },
            "subs" => Call::CastSubtitles { track: id(1) },
            "audio" => Call::CastAudio {
                track: id(1).unwrap_or(1),
            },
            "volume" => Call::CastVolume {
                level: number(1).unwrap_or(0.5),
            },
            "stop" => Call::CastStop,
            other => panic!("no such step: {other}"),
        };
        println!("{:7.3} > {line}", start.elapsed().as_secs_f64());
        if let Err(e) = core.call(call) {
            println!("{:7.3}   refused: {e}", start.elapsed().as_secs_f64());
        }
    }
    core.shutdown();
    let _ = std::fs::remove_dir_all(&root);
}
