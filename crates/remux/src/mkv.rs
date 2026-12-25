//! What a Matroska file holds, read for a TV: the tracks a receiver needs to know about, where
//! it can be cut, and the frames of one stretch of time with the subtitles among them. Nothing
//! is decoded; frames are copied as they are.

use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex};

use matroska_demuxer::{
    ContentCompAlgo, ContentEncodingValue, Frame, MatroskaFile, TrackEntry, TrackType,
};

use super::vtt::Line;
use anibeam_foundation::sync::recover;

#[derive(Clone, Debug, PartialEq)]
pub enum VideoCodec {
    /// `profile` is the avcC profile byte: 100 High, 110 High 10.
    H264 {
        profile: u8,
        level: u8,
        compat: u8,
    },
    /// `profile` is the general_profile_idc: 1 Main, 2 Main 10.
    Hevc {
        profile: u8,
    },
    Other(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum AudioCodec {
    Aac,
    Ac3,
    Eac3,
    Mp3,
    Opus,
    Flac,
    Other(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum SubCodec {
    Ass,
    Srt,
    /// Pictures (PGS, VobSub): nothing to turn into text.
    Other(String),
}

/// What a file calls a track, and what for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tag {
    pub name: Option<String>,
    pub language: Option<String>,
    pub default: bool,
    pub forced: bool,
}

fn tag(t: &TrackEntry) -> Tag {
    let said = |s: Option<&str>| s.map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    Tag {
        name: said(t.name()),
        language: said(t.language_bcp47().or(t.language())).filter(|l| l != "und"),
        default: t.flag_default(),
        forced: t.flag_forced(),
    }
}

#[derive(Clone, Debug)]
pub struct VideoTrack {
    pub number: u64,
    pub codec: VideoCodec,
    pub width: u32,
    pub height: u32,
    /// avcC or hvcC, as the file stores it.
    pub config: Vec<u8>,
    /// The frame duration in ms, when the file says.
    pub frame_ms: Option<f64>,
    pub strip: Option<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub struct AudioTrack {
    pub number: u64,
    pub codec: AudioCodec,
    pub channels: u32,
    pub rate: u32,
    /// AudioSpecificConfig for AAC, OpusHead, the fLaC header and blocks.
    pub config: Vec<u8>,
    pub tag: Tag,
    pub strip: Option<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub struct SubTrack {
    pub number: u64,
    pub codec: SubCodec,
    pub tag: Tag,
    pub strip: Option<Vec<u8>>,
    pub zlib: bool,
}

#[derive(Clone, Debug)]
pub struct Probe {
    pub duration_ms: u64,
    /// Nanoseconds per timestamp unit; 1 ms in nearly every file.
    pub scale_ns: u64,
    pub video: Option<VideoTrack>,
    pub audio: Vec<AudioTrack>,
    pub subs: Vec<SubTrack>,
    /// Tracks whose frames are zlib compressed, which the copy has to undo.
    pub zlib: Vec<u64>,
}

impl Probe {
    pub fn audio_track(&self, number: Option<u64>) -> Option<&AudioTrack> {
        match number {
            Some(n) => self
                .audio
                .iter()
                .find(|a| a.number == n)
                .or(self.audio.first()),
            None => self.audio.first(),
        }
    }

    fn to_ms(&self, ts: u64) -> u64 {
        ((ts as u128 * self.scale_ns as u128) / 1_000_000) as u64
    }
}

/// The demuxer over a reader that can be sent to any cluster.
pub struct Mkv {
    file: MatroskaFile<super::ebml::Jump>,
    jump: Arc<Mutex<super::ebml::To>>,
}

impl Mkv {
    /// Puts the reader at the cluster starting at `offset`. Frames of the cluster that come
    /// before the one wanted still come out first and are the caller's to skip.
    fn go_to(&mut self, offset: u64) {
        // A block of several frames that was left halfway still has the rest of them queued,
        // and they would be read from the new place. With nothing to read they only fall out;
        // a block has at most 256.
        *recover(&self.jump) = super::ebml::To::Nowhere;
        let mut frame = Frame::default();
        for _ in 0..=256 {
            if let Ok(false) = self.file.next_frame(&mut frame) {
                break;
            }
        }
        *recover(&self.jump) = super::ebml::To::At(offset);
    }

    pub fn tracks(&self) -> &[TrackEntry] {
        self.file.tracks()
    }

    fn next_frame(&mut self, frame: &mut Frame) -> Result<bool, matroska_demuxer::DemuxError> {
        self.file.next_frame(frame)
    }
}

pub fn open(path: &Path) -> Result<Mkv, String> {
    let (reader, jump) =
        super::ebml::Jump::open(path).map_err(|e| format!("could not open the file: {e}"))?;
    let file = MatroskaFile::open(reader).map_err(|e| format!("not a Matroska file: {e}"))?;
    Ok(Mkv { file, jump })
}

/// What each track needs undone before its frames are copied.
fn encodings(t: &TrackEntry) -> (Option<Vec<u8>>, bool) {
    let mut strip = None;
    let mut zlib = false;
    for e in t.content_encodings().unwrap_or_default() {
        if let ContentEncodingValue::Compression(c) = e.encoding() {
            match c.algo() {
                ContentCompAlgo::Stripping => strip = c.settings().map(<[u8]>::to_vec),
                ContentCompAlgo::Zlib => zlib = true,
                _ => {}
            }
        }
    }
    (strip, zlib)
}

pub fn probe(mkv: &Mkv) -> Probe {
    let info = mkv.file.info();
    let scale_ns = info.timestamp_scale().get();
    let duration_ms = info
        .duration()
        .map(|d| (d * scale_ns as f64 / 1e6) as u64)
        .unwrap_or(0);
    let mut probe = Probe {
        duration_ms,
        scale_ns,
        video: None,
        audio: Vec::new(),
        subs: Vec::new(),
        zlib: Vec::new(),
    };
    for t in mkv.tracks() {
        let number = t.track_number().get();
        let private = t.codec_private().map(<[u8]>::to_vec).unwrap_or_default();
        let (strip, zlib) = encodings(t);
        if zlib {
            probe.zlib.push(number);
        }
        match t.track_type() {
            TrackType::Video if probe.video.is_none() => {
                let codec = match t.codec_id() {
                    "V_MPEG4/ISO/AVC" if private.len() >= 4 => VideoCodec::H264 {
                        profile: private[1],
                        compat: private[2],
                        level: private[3],
                    },
                    "V_MPEGH/ISO/HEVC" if private.len() >= 2 => VideoCodec::Hevc {
                        profile: private[1] & 0x1f,
                    },
                    other => VideoCodec::Other(other.to_string()),
                };
                let v = t.video();
                probe.video = Some(VideoTrack {
                    number,
                    codec,
                    width: v.map(|v| v.pixel_width().get() as u32).unwrap_or(0),
                    height: v.map(|v| v.pixel_height().get() as u32).unwrap_or(0),
                    config: private,
                    frame_ms: t.default_duration().map(|d| d.get() as f64 / 1e6),
                    strip,
                });
            }
            TrackType::Audio => {
                let codec = match t.codec_id() {
                    id if id.starts_with("A_AAC") => AudioCodec::Aac,
                    "A_AC3" => AudioCodec::Ac3,
                    "A_EAC3" => AudioCodec::Eac3,
                    "A_MPEG/L3" => AudioCodec::Mp3,
                    "A_OPUS" => AudioCodec::Opus,
                    "A_FLAC" => AudioCodec::Flac,
                    other => AudioCodec::Other(other.to_string()),
                };
                let a = t.audio();
                let rate = a.map(|a| a.sampling_frequency() as u32).unwrap_or(48_000);
                let channels = a.map(|a| a.channels().get() as u32).unwrap_or(2);
                // Old files name the AAC profile in the codec id and carry no config.
                let config = if codec == AudioCodec::Aac && private.is_empty() {
                    aac_config(rate, channels)
                } else {
                    private
                };
                probe.audio.push(AudioTrack {
                    number,
                    codec,
                    channels,
                    rate,
                    config,
                    tag: tag(t),
                    strip,
                });
            }
            TrackType::Subtitle => {
                let codec = match t.codec_id() {
                    "S_TEXT/ASS" | "S_TEXT/SSA" | "S_ASS" | "S_SSA" => SubCodec::Ass,
                    "S_TEXT/UTF8" | "S_TEXT/ASCII" => SubCodec::Srt,
                    other => SubCodec::Other(other.to_string()),
                };
                probe.subs.push(SubTrack {
                    number,
                    codec,
                    tag: tag(t),
                    strip,
                    zlib,
                });
            }
            _ => {}
        }
    }
    probe
}

/// An AAC-LC AudioSpecificConfig for a rate and a channel count.
fn aac_config(rate: u32, channels: u32) -> Vec<u8> {
    const RATES: [u32; 13] = [
        96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350,
    ];
    let idx = RATES.iter().position(|r| *r == rate).unwrap_or(3) as u8;
    let ch = channels.min(7) as u8;
    vec![(2 << 3) | (idx >> 1), ((idx & 1) << 7) | (ch << 3)]
}

impl VideoTrack {
    fn payload(&self, probe: &Probe, data: Vec<u8>) -> Vec<u8> {
        payload(
            data,
            self.strip.as_deref(),
            probe.zlib.contains(&self.number),
        )
    }
}

/// A frame's payload with the track's compression undone.
pub fn payload(data: Vec<u8>, strip: Option<&[u8]>, zlib: bool) -> Vec<u8> {
    let data = if zlib {
        let mut out = Vec::with_capacity(data.len() * 2);
        match flate2::read::ZlibDecoder::new(&data[..]).read_to_end(&mut out) {
            Ok(_) => out,
            Err(_) => data,
        }
    } else {
        data
    };
    match strip {
        Some(prefix) => {
            let mut out = Vec::with_capacity(prefix.len() + data.len());
            out.extend_from_slice(prefix);
            out.extend_from_slice(&data);
            out
        }
        None => data,
    }
}

/// Whether a video frame starts a picture the decoder can begin at, read from the frame
/// itself: some muxers leave the keyframe flag off blocks inside groups.
pub fn is_keyframe(codec: &VideoCodec, config: &[u8], data: &[u8], flagged: Option<bool>) -> bool {
    if let Some(k) = flagged {
        return k;
    }
    let size = match codec {
        VideoCodec::H264 { .. } => config.get(4).map(|b| (b & 3) as usize + 1).unwrap_or(4),
        VideoCodec::Hevc { .. } => config.get(21).map(|b| (b & 3) as usize + 1).unwrap_or(4),
        VideoCodec::Other(_) => return false,
    };
    let mut i = 0;
    while i + size < data.len() {
        let len = data[i..i + size]
            .iter()
            .fold(0usize, |n, b| (n << 8) | *b as usize);
        let nal = data[i + size];
        match codec {
            VideoCodec::H264 { .. } if nal & 0x1f == 5 => return true,
            // IRAP pictures: BLA, IDR, CRA.
            VideoCodec::Hevc { .. } if (16..=21).contains(&((nal >> 1) & 0x3f)) => return true,
            _ => {}
        }
        i += size + len;
    }
    false
}

/// The file's chapters: each one's title and start in seconds.
pub fn chapters(mkv: &Mkv) -> Vec<(String, f64)> {
    let Some(edition) = mkv.file.chapters().and_then(<[_]>::first) else {
        return Vec::new();
    };
    edition
        .chapter_atoms()
        .iter()
        .map(|c| {
            let title = c.displays().first().map_or("", |d| d.string());
            (title.to_string(), c.time_start() as f64 / 1e9)
        })
        .collect()
}

/// A keyframe a segment can start at, and the cluster it is read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub ms: u64,
    pub cluster: u64,
}

/// Where the file can be cut, ascending, from its own index. A file without one is read
/// through instead, which is slow and the only way left.
pub fn places(path: &Path, mkv: &mut Mkv, probe: &Probe) -> Result<Vec<Place>, String> {
    let video = probe.video.as_ref().ok_or("no video track")?;
    let cues = super::ebml::cues(path).unwrap_or_else(|e| {
        tracing::warn!("the index of {} did not read: {e}", path.display());
        Vec::new()
    });
    let mut out: Vec<Place> = cues
        .iter()
        .filter(|c| c.track == video.number)
        .map(|c| Place {
            ms: probe.to_ms(c.time),
            cluster: c.cluster,
        })
        .collect();
    if out.is_empty() {
        out = walked(path, mkv, probe, video)?;
    }
    out.sort_by_key(|p| p.ms);
    out.dedup_by_key(|p| p.ms);
    if out.is_empty() {
        return Err("the video has no keyframes this can start from".into());
    }
    Ok(out)
}

/// Every keyframe, found by reading the file through.
fn walked(
    path: &Path,
    mkv: &mut Mkv,
    probe: &Probe,
    video: &VideoTrack,
) -> Result<Vec<Place>, String> {
    let clusters =
        super::ebml::clusters(path).map_err(|e| format!("could not index the file: {e}"))?;
    mkv.go_to(clusters.first().ok_or("the file has no clusters")?.0);
    let mut out = Vec::new();
    let mut frame = Frame::default();
    // A damaged tail still leaves everything before it usable.
    while let Ok(true) = mkv.next_frame(&mut frame) {
        if frame.track != video.number {
            continue;
        }
        let ts = frame.timestamp;
        let data = video.payload(probe, std::mem::take(&mut frame.data));
        if is_keyframe(&video.codec, &video.config, &data, frame.is_keyframe)
            && let Some(cluster) = super::ebml::cluster_before(&clusters, ts)
        {
            out.push(Place {
                ms: probe.to_ms(ts),
                cluster,
            });
        }
    }
    Ok(out)
}

/// The words of one subtitle block, None for a drawing or an empty one.
fn line(track: &SubTrack, ms: u64, end: u64, block: Vec<u8>) -> Option<Line> {
    let data = payload(block, track.strip.as_deref(), track.zlib);
    let text = String::from_utf8_lossy(&data);
    let (order, words) = match track.codec {
        SubCodec::Ass => super::vtt::ass_line(&text)?,
        SubCodec::Srt => (0, super::vtt::plain(&text)),
        SubCodec::Other(_) => return None,
    };
    (!words.is_empty()).then_some(Line {
        start: ms,
        order,
        end,
        text: words,
    })
}

/// Every line of the text tracks, read out of the whole file: they sit in among the frames.
/// For a TV that wants its subtitles as one file.
pub fn all_lines(mkv: &mut Mkv, probe: &Probe, first: u64, track: u64) -> Vec<Line> {
    let Some(track) = probe.subs.iter().find(|s| s.number == track) else {
        return Vec::new();
    };
    mkv.go_to(first);
    let mut out = Vec::new();
    let mut frame = Frame::default();
    while let Ok(true) = mkv.next_frame(&mut frame) {
        if frame.track == track.number {
            let ms = probe.to_ms(frame.timestamp);
            let end = ms + frame.duration.map_or(3000, |d| probe.to_ms(d));
            out.extend(line(track, ms, end, std::mem::take(&mut frame.data)));
        }
    }
    out.sort();
    out
}

/// How far behind its sorted place the most delayed picture of a group sits: the shift
/// that keeps every decode time at or before its display time.
pub fn reorder(pts: &[u64]) -> u64 {
    let mut sorted = pts.to_vec();
    sorted.sort_unstable();
    sorted
        .iter()
        .zip(pts)
        .map(|(s, p)| s.saturating_sub(*p))
        .max()
        .unwrap_or(0)
}

/// One sample for the MP4 writer, times in ms.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub pts: u64,
    pub dts: u64,
    pub duration: u32,
    pub key: bool,
    pub data: Vec<u8>,
}

/// One stretch of the file: its frames, and the subtitle lines found among them by track.
#[derive(Debug, Default)]
pub struct Stretch {
    pub video: Vec<Sample>,
    pub audio: Vec<Sample>,
    pub lines: Vec<(u64, Line)>,
}

/// The frames from the keyframe at `from` up to `to` ms, or to the file's end, for the video
/// and one audio track.
///
/// Decode times are the stretch's display times in sorted order, so they carry on from one
/// stretch to the next. A picture shown before the ones it is built from then has a decode
/// time past its display time, which fragmented MP4 allows. `shift` moves every display time
/// forward instead, for a reader that does not take that.
pub fn stretch(
    mkv: &mut Mkv,
    probe: &Probe,
    audio: Option<&AudioTrack>,
    from: Place,
    to: Option<u64>,
    shift: u64,
) -> Result<Stretch, String> {
    let video = probe.video.as_ref().ok_or("no video track")?;
    mkv.go_to(from.cluster);
    let mut out = Stretch::default();
    let (v, a) = (&mut out.video, &mut out.audio);
    let mut frame = Frame::default();
    let end = to.unwrap_or(u64::MAX);
    // Audio runs a little past the last video frame's time in the file; read until both
    // are past the end, with a bound so a file with no more video still stops.
    let mut video_done = false;
    let mut audio_done = audio.is_none();
    loop {
        match mkv.next_frame(&mut frame) {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => {
                if v.is_empty() {
                    return Err(format!("could not read the file: {e}"));
                }
                break;
            }
        }
        let ms = probe.to_ms(frame.timestamp);
        if frame.track == video.number {
            if video_done {
                continue;
            }
            let data = video.payload(probe, std::mem::take(&mut frame.data));
            // The index says a stretch starts at this very frame, whatever its flag says.
            let key = ms == from.ms
                || ms == end
                || is_keyframe(&video.codec, &video.config, &data, frame.is_keyframe);
            if v.is_empty() && !(key && ms >= from.ms) {
                continue;
            }
            if key && ms >= end {
                video_done = true;
                if audio_done {
                    break;
                }
                continue;
            }
            v.push(Sample {
                pts: ms,
                dts: 0,
                duration: 0,
                key,
                data,
            });
        } else if let Some(at) = audio
            && frame.track == at.number
        {
            if ms < from.ms {
                continue;
            }
            if ms >= end {
                audio_done = true;
                if video_done {
                    break;
                }
                continue;
            }
            a.push(Sample {
                pts: ms + shift,
                dts: ms + shift,
                duration: 0,
                key: true,
                data: payload(
                    std::mem::take(&mut frame.data),
                    at.strip.as_deref(),
                    probe.zlib.contains(&at.number),
                ),
            });
        } else if let Some(track) = probe.subs.iter().find(|s| s.number == frame.track) {
            let until = ms + frame.duration.map_or(3000, |d| probe.to_ms(d));
            let found = line(track, ms, until, std::mem::take(&mut frame.data));
            out.lines.extend(found.map(|l| (track.number, l)));
        }
        // Past the end with no audio frames left to take: a minute of slack is plenty.
        if video_done && ms > end.saturating_add(60_000) {
            break;
        }
    }
    let frame_ms = video.frame_ms.unwrap_or(1000.0 / 23.976).round().max(1.0) as u32;
    let mut sorted: Vec<u64> = v.iter().map(|s| s.pts).collect();
    sorted.sort_unstable();
    for (s, d) in v.iter_mut().zip(sorted) {
        s.dts = d;
        s.pts += shift;
    }
    durations(v, to, frame_ms);
    let audio_ms = audio.map(frame_length_ms).unwrap_or(21);
    spread(a, audio_ms);
    durations(a, None, audio_ms);
    Ok(out)
}

/// The frames of one block all carry the block's time. Gives each its own, evenly up to the
/// next block; before a gap, and at the end, they last a typical frame.
fn spread(samples: &mut [Sample], typical: u32) {
    let mut from = 0;
    while from < samples.len() {
        let at = samples[from].dts;
        let n = samples[from..].iter().take_while(|s| s.dts == at).count();
        let usual = n as u64 * u64::from(typical);
        let lasts = samples
            .get(from + n)
            .map(|next| next.dts.saturating_sub(at))
            .filter(|d| *d <= usual * 3)
            .unwrap_or(usual);
        for (i, s) in samples[from..from + n].iter_mut().enumerate() {
            let on = lasts * i as u64 / n as u64;
            s.dts += on;
            s.pts += on;
        }
        from += n;
    }
}

/// Each sample lasts until the next one's decode time. The last lasts one typical frame, and
/// never past `end`.
fn durations(samples: &mut [Sample], end: Option<u64>, typical: u32) {
    for i in 0..samples.len() {
        samples[i].duration = match samples.get(i + 1) {
            Some(next) => next.dts.saturating_sub(samples[i].dts) as u32,
            None => end
                .map(|e| e.saturating_sub(samples[i].dts) as u32)
                .filter(|d| *d > 0)
                .map_or(typical, |d| d.min(typical)),
        };
    }
}

/// A typical audio frame's length in ms, for the last frame of a stretch.
fn frame_length_ms(t: &AudioTrack) -> u32 {
    let samples = match t.codec {
        AudioCodec::Aac => 1024,
        AudioCodec::Ac3 | AudioCodec::Eac3 => 1536,
        AudioCodec::Mp3 => 1152,
        AudioCodec::Opus => 960,
        AudioCodec::Flac => 4096,
        AudioCodec::Other(_) => 1024,
    };
    ((samples * 1000) / t.rate.max(1)).max(1)
}

/// Peeks the first frame of an audio track from the cluster at `first`, which AC-3 and E-AC-3
/// need for their config.
pub fn first_frame(
    mkv: &mut Mkv,
    probe: &Probe,
    first: u64,
    track: &AudioTrack,
) -> Option<Vec<u8>> {
    mkv.go_to(first);
    let mut frame = Frame::default();
    for _ in 0..2000 {
        if !mkv.next_frame(&mut frame).ok()? {
            return None;
        }
        if frame.track == track.number {
            return Some(payload(
                std::mem::take(&mut frame.data),
                track.strip.as_deref(),
                probe.zlib.contains(&track.number),
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reorder_is_the_largest_lag_behind_display_order() {
        // I P B B in decode order with display times 0 120 40 80: decode times 40 ms back
        // of the sorted display times, -40 0 40 80, never pass a display time.
        assert_eq!(reorder(&[0, 120, 40, 80]), 40);
        assert_eq!(reorder(&[0, 40, 80]), 0);
        assert_eq!(reorder(&[]), 0);
    }

    fn sample(pts: u64) -> Sample {
        Sample {
            pts,
            dts: pts,
            duration: 0,
            key: false,
            data: Vec::new(),
        }
    }

    #[test]
    fn a_frame_held_long_keeps_its_length_and_the_last_one_is_a_typical_frame() {
        let mut s = [0, 42, 5000].map(sample);
        durations(&mut s, Some(9000), 42);
        assert_eq!(s.map(|s| s.duration), [42, 4958, 42]);
        // The next stretch starts sooner than a whole frame later.
        let mut s = [0, 42].map(sample);
        durations(&mut s, Some(60), 42);
        assert_eq!(s.map(|s| s.duration), [42, 18]);
    }

    #[test]
    fn the_frames_of_one_block_get_a_time_each() {
        let times = |samples: &[Sample]| samples.iter().map(|s| s.dts).collect::<Vec<_>>();
        let mut s = [0, 0, 0, 0, 84, 84].map(sample);
        spread(&mut s, 21);
        assert_eq!(times(&s), [0, 21, 42, 63, 84, 105]);
        durations(&mut s, None, 21);
        assert!(s.iter().all(|s| s.duration == 21));
        // Silence after a block does not stretch its frames, and single frames stay put.
        let mut s = [0, 0, 5000, 5021].map(sample);
        spread(&mut s, 21);
        assert_eq!(times(&s), [0, 21, 5000, 5021]);
    }

    #[test]
    fn keyframes_are_read_from_the_nal_units_when_the_block_does_not_say() {
        let codec = VideoCodec::H264 {
            profile: 100,
            compat: 0,
            level: 40,
        };
        let config = [1, 100, 0, 40, 0xff];
        let idr = [0, 0, 0, 2, 0x65, 0x88];
        let p = [0, 0, 0, 2, 0x41, 0x9a];
        assert!(is_keyframe(&codec, &config, &idr, None));
        assert!(!is_keyframe(&codec, &config, &p, None));
        assert!(!is_keyframe(&codec, &config, &idr, Some(false)));
    }
}
