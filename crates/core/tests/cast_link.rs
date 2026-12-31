//! A link to a TV (#1977) keeps the episode the way a player does: it opens the session, the
//! place moves with the TV, the end marks it watched and the next one goes on, and leaving
//! keeps the resume point. The TV here is a DLNA renderer made of a few SOAP answers.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anibeam_core::*;
use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};

#[derive(Default)]
struct Tv {
    state: String,
    at: u32,
    /// The address of each episode it was given.
    given: Vec<String>,
    /// What each came with: its title, its type and its subtitles.
    about: Vec<String>,
    asked: Vec<String>,
    /// Takes no episode.
    refuses: bool,
}

type Shared = Arc<Mutex<Tv>>;

async fn control(
    State(tv): State<Shared>,
    headers: HeaderMap,
    body: String,
) -> Result<String, StatusCode> {
    let action = headers["soapaction"].to_str().unwrap().to_string();
    let action = action.trim_matches('"').rsplit('#').next().unwrap();
    let mut tv = tv.lock().unwrap();
    let hms = |t: u32| format!("0:{:02}:{:02}", t / 60, t % 60);
    if tv.refuses && action == "SetAVTransportURI" {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }
    match action {
        "SetAVTransportURI" => {
            let url = body.split("<CurrentURI>").nth(1).unwrap();
            tv.given.push(url.split('<').next().unwrap().to_string());
            tv.about.push(body.clone());
            tv.state = "STOPPED".into();
            tv.at = 0;
        }
        "Play" => tv.state = "PLAYING".into(),
        "Pause" => tv.state = "PAUSED_PLAYBACK".into(),
        "Stop" => tv.state = "STOPPED".into(),
        "Seek" => {
            let to = body.split("<Target>").nth(1).unwrap();
            let to: Vec<u32> = to
                .split('<')
                .next()
                .unwrap()
                .split(':')
                .map(|p| p.parse().unwrap())
                .collect();
            tv.at = to[0] * 3600 + to[1] * 60 + to[2];
        }
        _ => {}
    }
    if !action.starts_with("Get") {
        tv.asked.push(action.to_string());
    }
    Ok(format!(
        "<r><CurrentTransportState>{}</CurrentTransportState><RelTime>{}</RelTime>\
         <TrackDuration>0:24:00</TrackDuration></r>",
        tv.state,
        hms(tv.at)
    ))
}

fn television(rt: &tokio::runtime::Runtime, tv: Shared) -> String {
    let about = "<root><device><friendlyName>Den TV</friendlyName><serviceList><service>\
        <serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType>\
        <controlURL>/control</controlURL></service></serviceList></device></root>";
    let app = Router::new()
        .route("/about.xml", get(move || async move { about }))
        .route("/control", post(control))
        .with_state(tv);
    rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await });
        format!("http://{at}/about.xml")
    })
}

fn link(core: &Core) -> Option<CastLink> {
    match core.call(Call::GetCastLink).unwrap() {
        Reply::CastLink { link } => link,
        other => panic!("{other:?}"),
    }
}

/// The link once `is` holds of it.
fn when(core: &Core, what: &str, is: impl Fn(&CastLink) -> bool) -> CastLink {
    let until = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        let now = link(core);
        if let Some(l) = now.as_ref().filter(|l| is(l)) {
            return l.clone();
        }
        assert!(std::time::Instant::now() < until, "never {what}: {now:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The TV hears it a moment after the call has answered.
fn told_to_stop(tv: &Shared) {
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while tv.lock().unwrap().asked.last().is_none_or(|a| a != "Stop") {
        assert!(std::time::Instant::now() < until, "it plays on");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn series(core: &Core) -> SeriesDetail {
    match core.call(Call::GetSeries { series: 1 }).unwrap() {
        Reply::SeriesDetail { detail } => *detail,
        other => panic!("{other:?}"),
    }
}

/// The subtitles the last episode came with, as the TV fetches them.
fn words(rt: &tokio::runtime::Runtime, tv: &Shared) -> Option<String> {
    let about = tv.lock().unwrap().about.last().unwrap().clone();
    let (_, at) = about.split_once("CaptionInfoEx sec:type=&quot;srt&quot;&gt;")?;
    let url = at.split("&lt;").next().unwrap().to_string();
    let got = rt.block_on(async { reqwest::get(url).await?.error_for_status()?.text().await });
    Some(got.unwrap())
}

/// A Matroska file with an audio track in each of these languages and nothing to play.
fn matroska(languages: &[&str]) -> Vec<u8> {
    let el = |id: &[u8], body: &[u8]| {
        let len = 0x1000_0000 | body.len() as u32;
        [id, &len.to_be_bytes()[..], body].concat()
    };
    let head = [
        el(&[0x42, 0x82], b"matroska"),
        el(&[0x42, 0x87], &[4]),
        el(&[0x42, 0x85], &[2]),
    ];
    let info = [
        el(&[0x4D, 0x80], b"x"),
        el(&[0x57, 0x41], b"x"),
        el(&[0x44, 0x89], &1_440_000f64.to_be_bytes()),
    ];
    let tracks = languages.iter().zip(1u8..).map(|(language, n)| {
        let audio = [el(&[0xB5], &48_000f64.to_be_bytes()), el(&[0x9F], &[2])];
        let track = [
            el(&[0xD7], &[n]),
            el(&[0x73, 0xC5], &[n]),
            el(&[0x83], &[2]),
            el(&[0x86], b"A_AAC"),
            el(&[0x22, 0xB5, 0x9C], language.as_bytes()),
            el(&[0xE1], &audio.concat()),
        ];
        el(&[0xAE], &track.concat())
    });
    let tracks: Vec<u8> = tracks.flatten().collect();
    let cluster = el(&[0xE7], &[0]);
    let segment = [
        el(&[0x15, 0x49, 0xA9, 0x66], &info.concat()),
        el(&[0x16, 0x54, 0xAE, 0x6B], &tracks),
        el(&[0x1F, 0x43, 0xB6, 0x75], &cluster),
    ];
    [
        el(&[0x1A, 0x45, 0xDF, 0xA3], &head.concat()),
        el(&[0x18, 0x53, 0x80, 0x67], &segment.concat()),
    ]
    .concat()
}

#[test]
fn a_linked_tv_is_watched_like_the_player() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, c) = common::open_core();
    let tv = Shared::default();
    let dev = dir.path().join("cast-dev");
    std::fs::write(&dev, format!("renderer={}", television(&rt, tv.clone()))).unwrap();
    // Set before any thread of this test reads it, and this file holds the one test.
    unsafe { std::env::set_var("ANIBEAM_CAST_DEV", &dev) };

    let show = dir.path().join("lib").join("Sample Show");
    std::fs::create_dir_all(&show).unwrap();
    for n in 1..=2 {
        std::fs::write(show.join(format!("Sample Show - {n:02}.mp4")), b"x").unwrap();
    }
    let line = "1\n00:00:01,000 --> 00:00:02,000\nHello there\n\n";
    std::fs::write(show.join("Sample Show - 01.en.srt"), line).unwrap();
    for other in ["en.forced.srt", "srt"] {
        std::fs::write(show.join(format!("Sample Show - 01.{other}")), "").unwrap();
    }
    // Not a Matroska file, whatever it is called.
    std::fs::write(show.join("Sample Show - 03.mkv"), b"x").unwrap();
    std::fs::write(show.join("Sample Show - 04.mkv"), matroska(&["jpn", "eng"])).unwrap();
    core.call(Call::AddSource {
        path: dir.path().join("lib").to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );
    let files: Vec<u64> = series(&core).episodes.iter().map(|e| e.file).collect();

    assert!(
        core.call(Call::CastEpisode {
            file: files[0],
            from: None
        })
        .is_err(),
        "no TV, no cast"
    );
    core.call(Call::CastDevices).unwrap();
    let found = common::wait_for(
        &c,
        |e| match &e.body {
            EventBody::CastDevicesChanged { devices } => devices.iter().any(|d| d.name == "Den TV"),
            _ => false,
        },
        Duration::from_secs(10),
    );
    let EventBody::CastDevicesChanged { devices } = found.body else {
        unreachable!()
    };
    let device = devices.iter().find(|d| d.name == "Den TV").unwrap();
    core.call(Call::CastConnect {
        device: device.id.clone(),
    })
    .unwrap();
    assert_eq!(link(&core).unwrap().item, None, "linked, with nothing on");

    // Nothing reads the subtitles inside a file that is not Matroska, and it says so.
    let inside = core.call(Call::CastStart {
        device: device.id.clone(),
        file: files[0],
        start: 0.0,
        audio_track: None,
        subtitle: CastSubtitle::Track { number: 3 },
    });
    assert!(inside.unwrap_err().to_string().contains("Subtitles"));

    // The session is the core's, and the calls of a remote reach the TV.
    core.call(Call::CastEpisode {
        file: files[0],
        from: Some(600.0),
    })
    .unwrap();
    let on = when(&core, "playing", |l| {
        l.state == CastPlayState::Playing && l.position >= 600.0
    });
    let item = on.item.unwrap();
    assert_eq!((item.file, item.next), (files[0], Some(files[1])));
    assert_eq!(item.series_title, "Sample Show");
    assert!(!item.is_last_episode);

    // The subtitles beside a file that goes as it is go along, the dialogue before the signs,
    // and can be taken off.
    let labels: Vec<&str> = item.subtitles.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "forced · English (file)",
            "English (file)",
            "Track 3 (file)"
        ]
    );
    assert_eq!(item.subtitle_on, Some(item.subtitles[1].id));
    assert_eq!(words(&rt, &tv).as_deref(), Some(line));
    let switch = |track| {
        let before = tv.lock().unwrap().given.len();
        core.call(Call::CastSubtitles { track }).unwrap();
        when(&core, "playing with the other subtitles", |l| {
            l.state == CastPlayState::Playing
                && l.item.as_ref().unwrap().subtitle_on == track
                && tv.lock().unwrap().given.len() > before
        });
        words(&rt, &tv)
    };
    assert_eq!(switch(None), None);
    assert_eq!(switch(item.subtitle_on).as_deref(), Some(line));
    core.call(Call::CastPause).unwrap();
    when(&core, "paused", |l| l.state == CastPlayState::Paused);
    core.call(Call::CastSeek { to: 1430.0 }).unwrap();
    core.call(Call::CastPlay).unwrap();
    when(&core, "near the end", |l| {
        l.state == CastPlayState::Playing && l.position >= 1430.0
    });

    // The TV alone knows how long this one is, and near its end it counts as watched.
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while !series(&core).episodes[0].watched {
        assert!(std::time::Instant::now() < until, "it is marked watched");
        std::thread::sleep(Duration::from_millis(50));
    }

    // The end of one is the start of the next, on the same link.
    tv.lock().unwrap().state = "STOPPED".into();
    when(&core, "on the next one", |l| {
        l.item.as_ref().is_some_and(|i| i.file == files[1]) && l.state == CastPlayState::Playing
    });
    assert_eq!(tv.lock().unwrap().given.len(), 4);

    // One that does not open takes the last one off the TV, with its place kept, and is the
    // one asked for again.
    core.call(Call::CastSeek { to: 200.0 }).unwrap();
    when(&core, "at 200 s", |l| l.position == 200.0);
    let cast = |file: u64| core.call(Call::CastEpisode { file, from: None }).unwrap();
    cast(files[2]);
    let failed = when(&core, "failed", |l| l.state == CastPlayState::Failed);
    assert_eq!((failed.item, failed.asked), (None, Some(files[2])));
    told_to_stop(&tv);
    cast(files[1]);
    when(&core, "back where it was", |l| {
        l.state == CastPlayState::Playing && l.position >= 200.0
    });

    // A track picked for an episode that failed goes to the TV each time it is picked.
    tv.lock().unwrap().refuses = true;
    cast(files[3]);
    let failed = |l: &CastLink| l.state == CastPlayState::Failed && l.item.is_some();
    let item = when(&core, "failed in view", failed).item.unwrap();
    assert!(item.is_last_episode);
    let tracks: Vec<u64> = item.audio.iter().map(|t| t.id).collect();
    assert_eq!((tracks, item.audio_on), (vec![1, 2], Some(1)));
    let tries = || {
        let started = |e: &Event| match &e.body {
            EventBody::CastLinkChanged { link: Some(l), .. } => {
                l.state == CastPlayState::Connecting
                    && l.item.as_ref().is_some_and(|i| i.file == files[3])
            }
            _ => false,
        };
        c.events().iter().filter(|e| started(e)).count()
    };
    for _ in 0..2 {
        let before = tries();
        core.call(Call::CastAudio { track: 2 }).unwrap();
        let item = when(&core, "failed again", failed).item.unwrap();
        assert_eq!(item.audio_on, Some(1), "back to the one before");
        assert!(tries() > before, "it was put on the TV again");
    }
    let kept = || {
        let Reply::Playback { session } = core.call(Call::OpenPlayback { file: files[3] }).unwrap()
        else {
            panic!()
        };
        session.track_choice.audio.and_then(|a| a.language)
    };
    assert_eq!(kept(), None, "nothing kept for a track that never played");
    // It is kept once the TV plays it.
    tv.lock().unwrap().refuses = false;
    core.call(Call::CastAudio { track: 2 }).unwrap();
    when(&core, "playing in English", |l| {
        l.state == CastPlayState::Playing && l.item.as_ref().unwrap().audio_on == Some(2)
    });
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while kept().as_deref() != Some("eng") {
        assert!(std::time::Instant::now() < until, "kept {:?}", kept());
        std::thread::sleep(Duration::from_millis(50));
    }
    cast(files[1]);
    when(&core, "back on the second", |l| {
        l.state == CastPlayState::Playing && l.position >= 200.0
    });

    // Leaving keeps the place.
    core.call(Call::CastSeek { to: 300.0 }).unwrap();
    when(&core, "at five minutes", |l| l.position == 300.0);
    std::thread::sleep(Duration::from_millis(1200));
    core.call(Call::CastStop).unwrap();
    assert_eq!(link(&core), None);
    let until = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let Reply::Playback { session } = core.call(Call::OpenPlayback { file: files[1] }).unwrap()
        else {
            panic!()
        };
        if session.resume_from == Some(300.0) {
            break;
        }
        assert!(
            std::time::Instant::now() < until,
            "resumes at {:?}",
            session.resume_from
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    told_to_stop(&tv);
}
