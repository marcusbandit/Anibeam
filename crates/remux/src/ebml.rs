//! Where a Matroska file can be cut, and a reader that can be sent there. The file's own index
//! (its Cues) names every keyframe and the cluster holding it, so opening an episode reads a
//! few kilobytes. A file with no index is walked cluster by cluster instead. The demuxer's own
//! seek is not used: it misreads the cues ffmpeg writes.

use anibeam_foundation::sync::recover;
use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, Mutex};

const SEGMENT: u32 = 0x1853_8067;
const CLUSTER: u32 = 0x1F43_B675;
const TIMESTAMP: u32 = 0xE7;
const SEEK_HEAD: u32 = 0x114D_9B74;
const SEEK: u32 = 0x4DBB;
const SEEK_ID: u32 = 0x53AB;
const SEEK_POSITION: u32 = 0x53AC;
const CUES: u32 = 0x1C53_BB6B;
const CUE_POINT: u32 = 0xBB;
const CUE_TIME: u32 = 0xB3;
const CUE_TRACK_POSITIONS: u32 = 0xB7;
const CUE_TRACK: u32 = 0xF7;
const CUE_CLUSTER_POSITION: u32 = 0xF1;
/// No index of an episode comes near this; a size past it is a damaged file.
const INDEX_MOST: u64 = 32 << 20;
const UNKNOWN: u64 = u64::MAX;

fn vint(r: &mut impl Read, keep_marker: bool) -> io::Result<(u64, usize)> {
    let mut first = [0u8];
    r.read_exact(&mut first)?;
    let len = first[0].leading_zeros() as usize + 1;
    if len > 8 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bad EBML length",
        ));
    }
    // The bits after the length marker; none are left when the length is eight bytes.
    let mask = (0xffu16 >> len) as u8;
    let mut value = if keep_marker {
        first[0] as u64
    } else {
        (first[0] & mask) as u64
    };
    let mut all_ones = value == mask as u64;
    for _ in 1..len {
        let mut b = [0u8];
        r.read_exact(&mut b)?;
        all_ones &= b[0] == 0xff;
        value = (value << 8) | b[0] as u64;
    }
    if !keep_marker && all_ones {
        return Ok((UNKNOWN, len));
    }
    Ok((value, len))
}

/// The file past its EBML header and the Segment's own: at the Segment's first child, which
/// every offset inside the file counts from.
fn segment(path: &Path, buffer: usize) -> io::Result<BufReader<File>> {
    let mut r = BufReader::with_capacity(buffer, File::open(path)?);
    let _ = vint(&mut r, true)?;
    let (size, _) = vint(&mut r, false)?;
    r.seek_relative(size as i64)?;
    let (id, _) = vint(&mut r, true)?;
    if id as u32 != SEGMENT {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "no Segment"));
    }
    let _ = vint(&mut r, false)?;
    Ok(r)
}

/// The children of an element already read into memory: each one's id and body. Ends at the
/// first that does not fit.
struct Children<'a>(&'a [u8]);

impl<'a> Iterator for Children<'a> {
    type Item = (u32, &'a [u8]);
    fn next(&mut self) -> Option<Self::Item> {
        let (id, _) = vint(&mut self.0, true).ok()?;
        let (size, _) = vint(&mut self.0, false).ok()?;
        let body = self.0.get(..usize::try_from(size).ok()?)?;
        self.0 = &self.0[body.len()..];
        Some((id as u32, body))
    }
}

fn number(body: &[u8]) -> u64 {
    body.iter().take(8).fold(0, |n, b| (n << 8) | u64::from(*b))
}

/// A place the file's index names: where a frame of `track` shown at `time`, in file units,
/// can be read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    pub track: u64,
    pub time: u64,
    /// The cluster's offset from the start of the file.
    pub cluster: u64,
}

fn read_cues(body: &[u8], base: u64) -> Vec<Cue> {
    let mut out = Vec::new();
    for (_, point) in Children(body).filter(|(id, _)| *id == CUE_POINT) {
        let time = Children(point).find(|(id, _)| *id == CUE_TIME);
        let Some(time) = time.map(|(_, b)| number(b)) else {
            continue;
        };
        for (_, at) in Children(point).filter(|(id, _)| *id == CUE_TRACK_POSITIONS) {
            let field = |want: u32| {
                Children(at)
                    .find(|(id, _)| *id == want)
                    .map(|(_, b)| number(b))
            };
            if let (Some(track), Some(cluster)) = (field(CUE_TRACK), field(CUE_CLUSTER_POSITION)) {
                out.push(Cue {
                    track,
                    time,
                    cluster: base + cluster,
                });
            }
        }
    }
    out
}

/// Where a seek head says the index is, from the start of the Segment.
fn seek_of_cues(body: &[u8]) -> Option<u64> {
    Children(body)
        .filter(|(id, _)| *id == SEEK)
        .find_map(|(_, seek)| {
            let field = |want: u32| {
                Children(seek)
                    .find(|(id, _)| *id == want)
                    .map(|(_, b)| number(b))
            };
            (field(SEEK_ID) == Some(u64::from(CUES)))
                .then(|| field(SEEK_POSITION))
                .flatten()
        })
}

/// The file's own index, in the order it is written. Empty when the file has none, or one that
/// does not point at its clusters, as in a file cut off or changed after it was written.
pub fn cues(path: &Path) -> io::Result<Vec<Cue>> {
    let mut r = segment(path, 16 * 1024)?;
    let base = r.stream_position()?;
    let end = r.get_ref().metadata()?.len();
    let mut at = None;
    let mut found = Vec::new();
    // What comes before the first cluster: the seek head, and in some files the index itself.
    while let (Ok((id, _)), Ok((size, _))) = (vint(&mut r, true), vint(&mut r, false)) {
        let id = id as u32;
        if id == CLUSTER || size > end {
            break;
        }
        if (id == SEEK_HEAD || id == CUES) && size <= INDEX_MOST {
            let mut body = vec![0; size as usize];
            r.read_exact(&mut body)?;
            if id == CUES {
                found = read_cues(&body, base);
                break;
            }
            at = at.or_else(|| seek_of_cues(&body));
        } else {
            r.seek_relative(size as i64)?;
        }
    }
    if found.is_empty()
        && let Some(at) = at.map(|at| base + at).filter(|at| *at < end)
    {
        r.seek(SeekFrom::Start(at))?;
        if let (Ok((id, _)), Ok((size, _))) = (vint(&mut r, true), vint(&mut r, false))
            && id as u32 == CUES
            && size <= INDEX_MOST
        {
            let mut body = Vec::new();
            r.by_ref().take(size).read_to_end(&mut body)?;
            found = read_cues(&body, base);
        }
    }
    // Both ends of an index that is right point at clusters.
    for cue in [found.first().copied(), found.last().copied()]
        .into_iter()
        .flatten()
    {
        r.seek(SeekFrom::Start(cue.cluster))?;
        if !matches!(vint(&mut r, true), Ok((id, _)) if id as u32 == CLUSTER) {
            return Ok(Vec::new());
        }
    }
    Ok(found)
}

/// Cluster start offsets and their timestamps in file units, ascending.
pub fn clusters(path: &Path) -> io::Result<Vec<(u64, u64)>> {
    let mut r = segment(path, 64 * 1024)?;
    let end = r.get_ref().metadata()?.len();
    let mut out = Vec::new();
    loop {
        let at = r.stream_position()?;
        if at >= end {
            break;
        }
        let Ok((id, _)) = vint(&mut r, true) else {
            break;
        };
        let Ok((size, _)) = vint(&mut r, false) else {
            break;
        };
        if id as u32 == CLUSTER {
            // The timestamp is the cluster's first child in every muxer seen; read children
            // until it turns up.
            let body = r.stream_position()?;
            let mut ts = None;
            for _ in 0..4 {
                let Ok((cid, _)) = vint(&mut r, true) else {
                    break;
                };
                let Ok((csize, _)) = vint(&mut r, false) else {
                    break;
                };
                if cid as u32 == TIMESTAMP && csize <= 8 {
                    let mut buf = [0u8; 8];
                    r.read_exact(&mut buf[8 - csize as usize..])?;
                    ts = Some(u64::from_be_bytes(buf));
                    break;
                }
                if csize == UNKNOWN {
                    break;
                }
                r.seek_relative(csize as i64)?;
            }
            if let Some(ts) = ts {
                out.push((at, ts));
            }
            if size == UNKNOWN {
                // A live-written cluster with no size: nothing to skip by; stop indexing.
                break;
            }
            r.seek(SeekFrom::Start(body + size))?;
        } else {
            if size == UNKNOWN {
                break;
            }
            r.seek_relative(size as i64)?;
        }
    }
    Ok(out)
}

/// The last cluster that starts at or before `ts`.
pub fn cluster_before(index: &[(u64, u64)], ts: u64) -> Option<u64> {
    let i = index.partition_point(|(_, t)| *t <= ts);
    index.get(i.saturating_sub(1)).map(|(at, _)| *at)
}

/// A file reader that can be sent somewhere else from outside, so the demuxer picks up at a
/// cluster of our choosing on its next read.
pub struct Jump {
    inner: BufReader<File>,
    to: Arc<Mutex<To>>,
}

/// Where the next read of a [`Jump`] is.
#[derive(Clone, Copy, Debug, Default)]
pub enum To {
    /// On from where it is.
    #[default]
    On,
    At(u64),
    /// Nothing is left to read, so what the demuxer still holds can be taken out of it.
    Nowhere,
}

impl Jump {
    pub fn open(path: &Path) -> io::Result<(Jump, Arc<Mutex<To>>)> {
        let to = Arc::new(Mutex::new(To::On));
        let inner = BufReader::with_capacity(1 << 20, File::open(path)?);
        Ok((
            Jump {
                inner,
                to: to.clone(),
            },
            to,
        ))
    }

    /// False when there is nowhere to read.
    fn apply(&mut self) -> io::Result<bool> {
        let mut to = recover(&self.to);
        match *to {
            To::On => {}
            To::At(at) => {
                *to = To::On;
                self.inner.seek(SeekFrom::Start(at))?;
            }
            To::Nowhere => return Ok(false),
        }
        Ok(true)
    }
}

impl Read for Jump {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if !self.apply()? {
            return Ok(0);
        }
        self.inner.read(buf)
    }
}

impl Seek for Jump {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        if !self.apply()? {
            return Ok(0);
        }
        self.inner.seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cluster_before_a_time_is_the_last_that_starts_by_then() {
        let index = [(100, 0), (5000, 6000), (9000, 12000)];
        assert_eq!(cluster_before(&index, 0), Some(100));
        assert_eq!(cluster_before(&index, 6500), Some(5000));
        assert_eq!(cluster_before(&index, 99_999), Some(9000));
        assert_eq!(cluster_before(&[], 10), None);
    }

    /// An element with a one-byte size.
    fn el(id: &[u8], body: &[u8]) -> Vec<u8> {
        let mut out = id.to_vec();
        out.push(0x80 | body.len() as u8);
        out.extend_from_slice(body);
        out
    }

    fn cue_point(time: u8, track: u8, cluster: u8) -> Vec<u8> {
        let at = [el(&[0xF7], &[track]), el(&[0xF1], &[cluster])].concat();
        el(&[0xBB], &[el(&[0xB3], &[time]), el(&[0xB7], &at)].concat())
    }

    /// A file of two clusters with its index at the end, as muxers write it.
    fn file(cue: [u8; 2]) -> Vec<u8> {
        let cluster = |t: u8| el(&[0x1F, 0x43, 0xB6, 0x75], &el(&[0xE7], &[t]));
        let seek = |at: u8| {
            let one = [
                el(&[0x53, 0xAB], &[0x1C, 0x53, 0xBB, 0x6B]),
                el(&[0x53, 0xAC], &[at]),
            ];
            el(&[0x11, 0x4D, 0x9B, 0x74], &el(&[0x4D, 0xBB], &one.concat()))
        };
        let head = seek(0).len() as u8;
        let (a, b) = (cluster(0), cluster(9));
        let cues = el(
            &[0x1C, 0x53, 0xBB, 0x6B],
            &[
                cue_point(0, 1, head + cue[0]),
                cue_point(9, 1, head + cue[1]),
            ]
            .concat(),
        );
        let body = [seek(head + (a.len() + b.len()) as u8), a, b, cues].concat();
        [
            el(&[0x1A, 0x45, 0xDF, 0xA3], &[]),
            el(&[0x18, 0x53, 0x80, 0x67], &body),
        ]
        .concat()
    }

    fn cues_of(bytes: &[u8]) -> Vec<Cue> {
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(f.path(), bytes).unwrap();
        cues(f.path()).unwrap()
    }

    #[test]
    fn the_index_is_found_through_the_seek_head_and_counts_from_the_segment() {
        let size = el(&[0x1F, 0x43, 0xB6, 0x75], &el(&[0xE7], &[0])).len() as u8;
        let bytes = file([0, size]);
        let found = cues_of(&bytes);
        assert_eq!(found.iter().map(|c| c.time).collect::<Vec<_>>(), [0, 9]);
        for c in found {
            assert_eq!(&bytes[c.cluster as usize..][..4], [0x1F, 0x43, 0xB6, 0x75]);
        }
        // One that points elsewhere is no index.
        assert!(cues_of(&file([0, size + 1])).is_empty());
        assert!(cues_of(&bytes[..bytes.len() - 30]).is_empty());
    }

    #[test]
    fn element_lengths_read_with_and_without_the_marker() {
        let mut ids = &[0x1A, 0x45, 0xDF, 0xA3][..];
        assert_eq!(vint(&mut ids, true).unwrap(), (0x1A45_DFA3, 4));
        let mut size = &[0x81][..];
        assert_eq!(vint(&mut size, false).unwrap(), (1, 1));
        let mut unknown = &[0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff][..];
        assert_eq!(vint(&mut unknown, false).unwrap().0, UNKNOWN);
    }
}
