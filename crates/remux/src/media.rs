//! One episode made ready for a receiver: what it holds, whether a TV can play it, and the
//! pieces a server hands out by name. Opening one reads the file's header and its index, so it
//! takes milliseconds; a segment is cut when it is asked for, on a keyframe, so a receiver can
//! seek anywhere without anything being re-encoded. The last segments cut are kept, since the
//! next one is usually cut before it is wanted and subtitles come out of the same read.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use bytes::Bytes;

use super::fmp4;
use super::mkv::{self, AudioCodec, AudioTrack, Mkv, Origin, Place, Probe, SubCodec, VideoCodec};
use super::vtt::{self, Line};
use anibeam_contract::i18n::tr;
use anibeam_foundation::sync::recover;

/// Segments aim for this length; each still starts on a keyframe. Short ones put the first
/// picture on the TV sooner, since it shows once a whole segment is there.
const SEGMENT_MS: u64 = 2000;
/// How many bytes of cut segments are kept. The newest is always kept.
const KEPT: usize = 48 << 20;
/// Lines that began this long before a segment are still looked for when it is served.
const LOOK_BACK_MS: u64 = 8000;

/// The playlist a receiver starts from.
pub const INDEX: &str = "index.m3u8";
pub const PLAYLIST: &str = "application/vnd.apple.mpegurl";
const MP4: &str = "video/mp4";

#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub from: Place,
    /// ms
    pub end: u64,
}

/// Cuts at keyframes, each segment at least `SEGMENT_MS` long but for the last.
pub fn plan(places: &[Place], end_ms: u64) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    let Some(mut from) = places.first().copied() else {
        return out;
    };
    for p in &places[1..] {
        if p.ms - from.ms >= SEGMENT_MS && p.ms < end_ms {
            out.push(Segment { from, end: p.ms });
            from = *p;
        }
    }
    out.push(Segment {
        from,
        end: end_ms.max(from.ms + 1),
    });
    out
}

/// Why a file cannot go to a receiver, in words for the page. HEVC is let through: which
/// Chromecasts decode it cannot be told from what they announce, so the device decides, and
/// a refusal names HEVC as the likely reason.
pub fn verdict(probe: &Probe, audio: Option<&AudioTrack>) -> Result<(), String> {
    let video = probe.video.as_ref().ok_or_else(no_video)?;
    match &video.codec {
        VideoCodec::H264 { profile, .. } if *profile >= 110 => {
            return Err(tr("core-cast-hi10p", &[]));
        }
        VideoCodec::Other(id) => {
            return Err(tr(
                "core-cast-video-codec",
                &[("codec", id.as_str().into())],
            ));
        }
        _ => {}
    }
    if let Some(a) = audio
        && let AudioCodec::Other(id) = &a.codec
    {
        return Err(tr(
            "core-cast-audio-codec",
            &[("codec", id.as_str().into())],
        ));
    }
    Ok(())
}

fn no_video() -> String {
    tr("core-cast-no-video", &[])
}

/// A subtitle choice for the receiver: a track in the file, or a file beside it.
#[derive(Clone, Debug, PartialEq)]
pub enum Subs {
    Track(u64),
    File(PathBuf),
}

/// What a receiver is to get of a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Want {
    /// The audio track by its number; the first when none is named.
    pub audio: Option<u64>,
    /// The subtitles on at the start. Every text track in the file is offered either way.
    pub subtitle: Option<Subs>,
    /// Added to every name in the playlists, for a server that is asked for one episode in
    /// more than one way.
    pub query: String,
}

/// Subtitles the receiver can turn on, in the order it numbers them.
#[derive(Clone, Debug)]
struct Rendition {
    name: String,
    language: Option<String>,
    source: Source,
}

#[derive(Clone, Debug)]
enum Source {
    Track(u64),
    /// A file beside the episode, read whole.
    File(PathBuf, Arc<Vec<Line>>),
}

/// One thing a receiver asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub mime: &'static str,
    pub body: Bytes,
}

/// An episode being served.
pub struct Prepared {
    pub path: PathBuf,
    pub probe: Probe,
    pub audio: Option<AudioTrack>,
    pub init: Bytes,
    pub segments: Vec<Segment>,
    origin: Origin,
    want: Want,
    subs: Vec<Rendition>,
    /// Readers not in use, so the video's next segment and a seek are cut at the same time.
    readers: Mutex<Vec<Mkv>>,
    cut: Mutex<Cut>,
    found: Mutex<Found>,
}

type Slot = Arc<OnceLock<Result<Bytes, String>>>;

/// The segments cut lately, oldest use first in `order`.
#[derive(Default)]
struct Cut {
    slots: HashMap<usize, Slot>,
    order: VecDeque<usize>,
}

/// The subtitle lines met so far, by track, and the segments they were read from.
#[derive(Default)]
struct Found {
    lines: HashMap<u64, BTreeSet<Line>>,
    read: HashSet<usize>,
}

impl Prepared {
    pub fn new(path: &Path, want: Want) -> Result<Prepared, String> {
        let mut reader = mkv::open(path)?;
        let probe = mkv::probe(&reader);
        let audio = probe.audio_track(want.audio).cloned();
        verdict(&probe, audio.as_ref())?;
        let video = probe.video.as_ref().ok_or_else(no_video)?;
        let places = mkv::places(path, &mut reader, &probe)?;
        let (at, first) = audio
            .as_ref()
            .and_then(|a| mkv::first_frame(&mut reader, &probe, places[0].cluster, a))
            .unzip();
        let origin = Origin {
            video: places[0].ms,
            audio: at.unwrap_or(0),
        };
        let init = fmp4::init(video, audio.as_ref(), first.as_deref())?.into();
        let end = match probe.duration_ms {
            // A file that does not say how long it is ends with its last frame.
            0 => {
                let last = places[places.len() - 1];
                mkv::stretch(&mut reader, &probe, None, last, None, 0, origin)?
                    .video
                    .iter()
                    .map(|s| s.pts * 1000 / u64::from(mkv::VIDEO_SCALE))
                    .max()
                    .map_or(last.ms, |ms| ms + video.frame_ms.unwrap_or(42.0) as u64)
            }
            ms => ms,
        };
        let segments = plan(&places, end);
        let mut subs: Vec<Rendition> = probe
            .subs
            .iter()
            .filter(|s| !matches!(s.codec, SubCodec::Other(_)))
            .map(|s| Rendition {
                name: s.tag.name.clone().unwrap_or_default(),
                language: s.tag.language.clone(),
                source: Source::Track(s.number),
            })
            .collect();
        if let Some(Subs::File(p)) = &want.subtitle {
            match std::fs::read(p) {
                Ok(text) => subs.push(Rendition {
                    name: String::new(),
                    language: None,
                    source: Source::File(
                        p.clone(),
                        Arc::new(vtt::parse_file(&String::from_utf8_lossy(&text))),
                    ),
                }),
                // The episode is worth more than its subtitles.
                Err(e) => tracing::warn!("cast: subtitles left out, {}: {e}", p.display()),
            }
        }
        Ok(Prepared {
            path: path.to_path_buf(),
            audio,
            init,
            segments,
            origin,
            want,
            subs,
            readers: Mutex::new(vec![reader]),
            cut: Mutex::default(),
            found: Mutex::default(),
            probe,
        })
    }

    /// [`Prepared::new`] with the tracks named by their place among the file's audio tracks and
    /// among its subtitles, as ffprobe lists them.
    pub fn by_place(
        path: &Path,
        audio: Option<usize>,
        subtitle: Option<usize>,
        query: &str,
    ) -> Result<Prepared, String> {
        let probe = mkv::probe(&mkv::open(path)?);
        let none = || "the file has no such track".to_string();
        let audio = match audio {
            Some(i) => Some(probe.audio.get(i).ok_or_else(none)?.number),
            None => None,
        };
        let subtitle = match subtitle {
            Some(i) => match probe.subs.get(i).ok_or_else(none)? {
                s if matches!(s.codec, SubCodec::Other(_)) => {
                    return Err("the subtitles are not text".into());
                }
                s => Some(Subs::Track(s.number)),
            },
            None => None,
        };
        let query = query.to_string();
        Prepared::new(
            path,
            Want {
                audio,
                subtitle,
                query,
            },
        )
    }

    pub fn duration_ms(&self) -> u64 {
        self.segments.last().map(|s| s.end).unwrap_or(0)
    }

    /// Which of the receiver's subtitles are on at the start.
    pub fn subtitle(&self) -> Option<usize> {
        self.subtitle_at(self.want.subtitle.as_ref()?)
    }

    /// Where the receiver numbers `subs` among the subtitles it was offered.
    pub fn subtitle_at(&self, subs: &Subs) -> Option<usize> {
        self.subs.iter().position(|r| match (&r.source, subs) {
            (Source::Track(a), Subs::Track(b)) => a == b,
            (Source::File(a, _), Subs::File(b)) => a == b,
            _ => false,
        })
    }

    fn cut(&self, i: usize, shift: u64) -> Result<Vec<u8>, String> {
        let s = self.segments.get(i).ok_or("no such segment")?;
        let last = i + 1 == self.segments.len();
        let taken = recover(&self.readers).pop();
        let mut reader = match taken {
            Some(r) => r,
            None => mkv::open(&self.path)?,
        };
        let got = mkv::stretch(
            &mut reader,
            &self.probe,
            self.audio.as_ref(),
            s.from,
            (!last).then_some(s.end),
            shift,
            self.origin,
        );
        recover(&self.readers).push(reader);
        let got = got?;
        let mut found = recover(&self.found);
        for (track, line) in got.lines {
            found.lines.entry(track).or_default().insert(line);
        }
        found.read.insert(i);
        drop(found);
        Ok(fmp4::fragment(i as u32 + 1, &got.video, &got.audio))
    }

    /// Segment `i` as a movie fragment. Asked for twice at once, it is cut once.
    pub fn segment(&self, i: usize) -> Result<Bytes, String> {
        let slot = {
            let mut cut = recover(&self.cut);
            cut.order.retain(|k| *k != i);
            cut.order.push_back(i);
            cut.slots.entry(i).or_default().clone()
        };
        let out = slot.get_or_init(|| self.cut(i, 0).map(Bytes::from)).clone();
        let mut cut = recover(&self.cut);
        if out.is_err() {
            cut.slots.remove(&i);
            cut.order.retain(|k| *k != i);
            return out;
        }
        let size = |s: &Slot| s.get().and_then(|r| r.as_ref().ok()).map_or(0, Bytes::len);
        let mut held: usize = cut.slots.values().map(size).sum();
        while held > KEPT && cut.order.len() > 1 {
            let Some(old) = cut.order.pop_front() else {
                break;
            };
            held -= cut.slots.remove(&old).as_ref().map_or(0, size);
        }
        out
    }

    /// The init segment and then every segment from the one holding `secs`, one after
    /// another, for a TV that takes them as one stream. Its pictures are all shown after they
    /// are decoded, which older TVs insist on.
    pub fn stream(self: Arc<Self>, secs: f64) -> impl Iterator<Item = Result<Bytes, String>> {
        let first = self.segment_at((secs * 1000.0) as u64);
        let shift = self.reorder_ms(first);
        std::iter::once(Ok(self.init.clone()))
            .chain((first..self.segments.len()).map(move |i| self.cut(i, shift).map(Bytes::from)))
    }

    /// How far decode order runs ahead of display order around segment `i`.
    fn reorder_ms(&self, i: usize) -> u64 {
        let frame = self
            .probe
            .video
            .as_ref()
            .and_then(|v| v.frame_ms)
            .unwrap_or(mkv::FILM_MS)
            // A file that changes its rate can name the fastest one.
            .max(mkv::FILM_MS);
        let Ok(mut reader) = mkv::open(&self.path) else {
            return 0;
        };
        self.segments[i..]
            .iter()
            .take(3)
            .filter_map(|s| {
                let to = Some(s.end);
                let got = mkv::stretch(&mut reader, &self.probe, None, s.from, to, 0, self.origin);
                let pts: Vec<u64> = got.ok()?.video.iter().map(|s| s.pts).collect();
                Some((mkv::reorder(&pts) * 1000).div_ceil(u64::from(mkv::VIDEO_SCALE)))
            })
            .chain([(frame * mkv::LEAD).ceil() as u64])
            .max()
            .unwrap_or(0)
    }

    /// Where a stream asked for at `secs` really starts: its segment's keyframe.
    pub fn stream_start(&self, secs: f64) -> f64 {
        self.segments
            .get(self.segment_at((secs * 1000.0) as u64))
            .map_or(0.0, |s| s.from.ms as f64 / 1000.0)
    }

    /// The index of the segment holding `ms`.
    pub fn segment_at(&self, ms: u64) -> usize {
        self.segments
            .iter()
            .position(|s| ms < s.end)
            .unwrap_or(self.segments.len().saturating_sub(1))
    }

    /// Everything a receiver can ask for by name; None when there is no such thing.
    pub fn answer(&self, name: &str) -> Option<Result<Answer, String>> {
        let list = |body: String| Answer {
            mime: PLAYLIST,
            body: body.into(),
        };
        let vtt = |body: String| Answer {
            mime: "text/vtt; charset=utf-8",
            body: body.into(),
        };
        let number = |s: &str| s.parse::<usize>().ok();
        Some(Ok(match name {
            INDEX => list(self.index()),
            "media.m3u8" => list(self.pieces(
                "#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS\n#EXT-X-MAP:URI=\"init.mp4{q}\"\n",
                |i| format!("seg{i}.m4s"),
            )),
            "init.mp4" => Answer {
                mime: MP4,
                body: self.init.clone(),
            },
            _ => {
                if let Some(i) = segment_named(name) {
                    self.segments.get(i)?;
                    return Some(self.segment(i).map(|body| Answer { mime: MP4, body }));
                }
                let rest = name.strip_prefix("sub")?;
                if let Some(r) = rest.strip_suffix(".m3u8").and_then(number) {
                    self.subs.get(r)?;
                    list(self.pieces("#EXT-X-VERSION:7\n", |i| format!("sub{r}_{i}.vtt")))
                } else {
                    let (r, i) = rest.strip_suffix(".vtt")?.split_once('_')?;
                    let (r, i) = (self.subs.get(number(r)?)?, number(i)?);
                    self.segments.get(i)?;
                    vtt(vtt::render(&self.lines_in(r, i)))
                }
            }
        }))
    }

    /// The HLS master playlist: the media playlist and every subtitle.
    fn index(&self) -> String {
        let video = self.probe.video.as_ref();
        let codecs = [
            video.map(fmp4::video_codec_string),
            self.audio.as_ref().map(fmp4::audio_codec_string),
        ];
        let codecs: Vec<String> = codecs.into_iter().flatten().collect();
        let (w, h) = video.map_or((0, 0), |v| (v.width, v.height));
        let mut out = String::from("#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS\n");
        let on = self.subtitle();
        let mut names = HashSet::new();
        for (i, r) in self.subs.iter().enumerate() {
            let said = r.name.replace(['"', '\n', '\r'], " ");
            let said = match (said.trim(), &r.language) {
                ("", Some(l)) => l.clone(),
                ("", None) => (i + 1).to_string(),
                (name, _) => name.to_string(),
            };
            // Names in a group may not repeat.
            let name = if names.insert(said.clone()) {
                said
            } else {
                format!("{said} ({})", i + 1)
            };
            let on = if on == Some(i) { "YES" } else { "NO" };
            let language = r
                .language
                .as_deref()
                .filter(|l| l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
                .map(|l| format!(",LANGUAGE=\"{l}\""))
                .unwrap_or_default();
            out.push_str(&format!(
                "#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID=\"subs\",NAME=\"{name}\",DEFAULT={on},AUTOSELECT={on},FORCED=NO{language},URI=\"sub{i}.m3u8{}\"\n",
                self.want.query
            ));
        }
        let subs = if self.subs.is_empty() {
            ""
        } else {
            ",SUBTITLES=\"subs\""
        };
        out.push_str(&format!(
            "#EXT-X-STREAM-INF:BANDWIDTH={},RESOLUTION={w}x{h},CODECS=\"{}\",CLOSED-CAPTIONS=NONE{subs}\nmedia.m3u8{}\n",
            self.bandwidth(),
            codecs.join(","),
            self.want.query
        ));
        out
    }

    fn bandwidth(&self) -> u64 {
        let bytes = std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        let secs = (self.duration_ms() / 1000).max(1);
        (bytes * 8 / secs).max(500_000)
    }

    /// A playlist with one piece per segment, `{q}` in its head standing for the query.
    fn pieces(&self, head: &str, name: impl Fn(usize) -> String) -> String {
        let q = &self.want.query;
        let mut start = 0;
        let lengths: Vec<u64> = self
            .segments
            .iter()
            .map(|s| s.end - std::mem::replace(&mut start, s.end))
            .collect();
        let target = lengths.iter().max().unwrap_or(&SEGMENT_MS).div_ceil(1000);
        let mut out = format!(
            "#EXTM3U\n{}#EXT-X-TARGETDURATION:{target}\n#EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-PLAYLIST-TYPE:VOD\n",
            head.replace("{q}", q)
        );
        for (i, ms) in lengths.iter().enumerate() {
            out.push_str(&format!(
                "#EXTINF:{:.3},\n{}{q}\n",
                *ms as f64 / 1000.0,
                name(i)
            ));
        }
        out.push_str("#EXT-X-ENDLIST\n");
        out
    }

    /// The lines of `r` showing at any time in segment `i`. Those of the file's own tracks
    /// come out of the frames around it, read now unless they have been.
    fn lines_in(&self, r: &Rendition, i: usize) -> Vec<Line> {
        let s = &self.segments[i];
        let (start, end) = (s.from.ms, s.end);
        let showing = |l: &&Line| l.start < end && l.end > start;
        match &r.source {
            Source::File(_, lines) => lines.iter().filter(showing).cloned().collect(),
            Source::Track(track) => {
                let since = self.segment_at(start.saturating_sub(LOOK_BACK_MS));
                for k in since..=i {
                    if !recover(&self.found).read.contains(&k)
                        && let Err(e) = self.segment(k)
                    {
                        tracing::warn!("subtitles of segment {k}: {e}");
                    }
                }
                recover(&self.found)
                    .lines
                    .get(track)
                    .into_iter()
                    .flatten()
                    .filter(showing)
                    .cloned()
                    .collect()
            }
        }
    }

    /// The subtitles on at the start as one SRT file, which the DLNA TVs that show subtitles
    /// at all read. A track inside the file is read out of the whole of it.
    pub fn srt(&self) -> Option<Answer> {
        let lines = match &self.subs[self.subtitle()?].source {
            Source::File(_, lines) => lines.clone(),
            Source::Track(track) => {
                let mut reader = mkv::open(&self.path).ok()?;
                let first = self.segments.first()?.from.cluster;
                Arc::new(mkv::all_lines(&mut reader, &self.probe, first, *track))
            }
        };
        Some(Answer {
            mime: "text/srt; charset=utf-8",
            body: vtt::render_srt(lines.iter()).into(),
        })
    }
}

/// The number of the segment a name stands for.
pub fn segment_named(name: &str) -> Option<usize> {
    name.strip_prefix("seg")?.strip_suffix(".m4s")?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_start_on_keyframes_and_run_two_seconds_or_more() {
        let places: Vec<Place> = [0, 500, 2000, 3000, 13000, 20000, 25000]
            .map(|ms| Place { ms, cluster: ms })
            .to_vec();
        let cut: Vec<(u64, u64)> = plan(&places, 24000)
            .iter()
            .map(|s| (s.from.ms, s.end))
            .collect();
        assert_eq!(
            cut,
            [(0, 2000), (2000, 13000), (13000, 20000), (20000, 24000)]
        );
        assert!(plan(&[], 1000).is_empty());
    }
}
