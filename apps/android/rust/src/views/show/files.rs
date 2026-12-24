//! The files of a series as the quick fix editor shows them (`show-files`): each with its
//! name, how it reads now and the controls' first values, and the page's suggested fix as
//! values to fill in. The editor keeps the edits and sends `FixFiles` itself.

use anibeam_core::{Core, CoreError, ExtraKind, FileReading};
use serde::{Deserialize, Serialize};

use super::{detail, here, reading};

#[derive(Debug, Deserialize)]
pub struct Ask {
    series: u64,
}

#[derive(Debug, Serialize)]
pub struct Files {
    /// In natural order of their names: OVA 2 before OVA 10.
    rows: Vec<FileRow>,
    /// The suggested fix, as the values the rows take when it is filled in.
    suggested: Vec<Edit>,
}

#[derive(Debug, Serialize)]
pub struct FileRow {
    file: u64,
    name: String,
    /// "Episode 5", "Season 2 episode 5", "Opening 1".
    reads: String,
    #[serde(flatten)]
    now: Edit,
    /// Read by hand already, so it can go back to its name's reading.
    fixed: bool,
}

/// The controls of one row: `kind` 0 an episode, 1 opening, 2 ending, 3 preview, 4 special,
/// 5 other; `number` the episode's number or the extra's index, as typed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Edit {
    file: u64,
    kind: u8,
    number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    season: Option<u32>,
}

fn edit(file: u64, r: &FileReading) -> Edit {
    match r {
        FileReading::Episode { number, season } => Edit {
            file,
            kind: 0,
            number: super::number(*number),
            season: *season,
        },
        FileReading::Extra { kind, index } => Edit {
            file,
            kind: match kind {
                ExtraKind::Op => 1,
                ExtraKind::Ed => 2,
                ExtraKind::Pv => 3,
                ExtraKind::Sp => 4,
                ExtraKind::Other => 5,
            },
            number: index.map(|i| i.to_string()).unwrap_or_default(),
            season: None,
        },
    }
}

/// Splits a name into runs of digits and of the rest, for the natural order.
fn chunks(name: &str) -> Vec<(bool, String)> {
    let mut out: Vec<(bool, String)> = Vec::new();
    for c in name.to_lowercase().chars() {
        let digit = c.is_ascii_digit();
        match out.last_mut() {
            Some((d, s)) if *d == digit => s.push(c),
            _ => out.push((digit, c.to_string())),
        }
    }
    out
}

fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (x, y) = (chunks(a), chunks(b));
    for ((dx, sx), (dy, sy)) in x.iter().zip(&y) {
        if sx == sy {
            continue;
        }
        if *dx && *dy {
            let (nx, ny) = (sx.trim_start_matches('0'), sy.trim_start_matches('0'));
            return nx
                .len()
                .cmp(&ny.len())
                .then(nx.cmp(ny))
                .then(sx.len().cmp(&sy.len()));
        }
        return sx.cmp(sy);
    }
    x.len().cmp(&y.len())
}

pub fn read(core: &Core, ask: Ask) -> Result<Files, CoreError> {
    let detail = detail(core, ask.series)?;
    let name = |path: &str| path.rsplit(['/', '\\']).next().unwrap_or(path).to_string();
    // A computer's copy is the computer's file, nothing here to fix
    let episodes = detail
        .episodes
        .iter()
        .filter(|e| here(&e.places))
        .chain(&detail.unmatched_files)
        .map(|e| {
            let r = FileReading::Episode {
                number: e.number,
                season: e.season,
            };
            FileRow {
                file: e.file,
                name: name(&e.path),
                reads: reading(&r),
                now: edit(e.file, &r),
                fixed: e.fixed,
            }
        });
    let extras = detail.extras.iter().map(|x| {
        let r = FileReading::Extra {
            kind: x.kind,
            index: x.index,
        };
        FileRow {
            file: x.file,
            name: name(&x.path),
            reads: reading(&r),
            now: edit(x.file, &r),
            fixed: x.fixed,
        }
    });
    let mut rows: Vec<FileRow> = episodes.chain(extras).collect();
    rows.sort_by(|a, b| natural(&a.name, &b.name));
    let suggested = detail
        .suggested_fix
        .iter()
        .flat_map(|f| &f.fixes)
        .filter_map(|f| f.reading.as_ref().map(|r| edit(f.file, r)))
        .collect();
    Ok(Files { rows, suggested })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_sort_by_their_numbers() {
        let mut names = vec!["Show - OVA 10.mkv", "Show - OVA 2.mkv", "Show - 01.mkv"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(
            names,
            ["Show - 01.mkv", "Show - OVA 2.mkv", "Show - OVA 10.mkv"]
        );
    }

    #[test]
    fn an_extra_fills_its_kind_and_index() {
        let e = edit(
            3,
            &FileReading::Extra {
                kind: ExtraKind::Ed,
                index: Some(2),
            },
        );
        assert_eq!((e.kind, e.number.as_str(), e.season), (2, "2", None));
        let e = edit(
            4,
            &FileReading::Episode {
                number: 7.5,
                season: Some(2),
            },
        );
        assert_eq!((e.kind, e.number.as_str(), e.season), (0, "7.5", Some(2)));
    }
}
