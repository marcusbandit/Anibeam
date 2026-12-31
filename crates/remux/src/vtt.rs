//! Subtitles for a receiver: WebVTT is the one text format every Cast receiver renders, so
//! ASS and SRT, from the file or beside it, become plain lines. ASS styling does not survive;
//! drawings and karaoke timing are dropped, the words stay.

use std::collections::HashMap;
use std::path::Path;

/// One subtitle line. Lines sort as they are shown: by start, then by the order the script
/// gives them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Line {
    /// ms
    pub start: u64,
    /// Its place among lines that start together.
    pub order: u64,
    pub end: u64,
    pub text: String,
}

/// The order and the words of one ASS event as Matroska stores it: `ReadOrder,Layer,Style,
/// Name,MarginL,MarginR,MarginV,Effect,Text`. None for a drawing, which has no words.
pub fn ass_line(block: &str) -> Option<(u64, String)> {
    let mut fields = block.splitn(9, ',');
    let order = fields.next()?.trim().parse().unwrap_or(0);
    Some((order, ass_clean(fields.nth(7)?)?))
}

/// SRT words: its tags gone.
pub fn plain(text: &str) -> String {
    let lines: Vec<String> = text.lines().map(strip_srt_tags).collect();
    lines
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// One ASS text field as plain lines: override blocks gone, `\N` a line break, `\h` a space.
pub fn ass_clean(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => {
                let mut tag = String::new();
                for t in chars.by_ref() {
                    if t == '}' {
                        break;
                    }
                    tag.push(t);
                }
                // \p1 and up switch to vector drawing until \p0: no words in it.
                if tag.contains("\\p1")
                    || tag.contains("\\p2")
                    || tag.contains("\\p3")
                    || tag.contains("\\p4")
                {
                    return None;
                }
            }
            '\\' => match chars.peek() {
                Some('N') | Some('n') => {
                    chars.next();
                    out.push('\n');
                }
                Some('h') => {
                    chars.next();
                    out.push(' ');
                }
                _ => out.push('\\'),
            },
            _ => out.push(c),
        }
    }
    let lines: Vec<&str> = out
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    Some(lines.join("\n"))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A line's time, with `sep` before its milliseconds: a dot in WebVTT, a comma in SRT.
fn stamp(ms: u64, sep: char) -> String {
    format!(
        "{:02}:{:02}:{:02}{sep}{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

/// Lines ready to show. The same words at the same time, which ASS uses for outlines and
/// shadows, show once, and words that go on from one line to the next, which is how a sign is
/// animated, are one line.
fn shown<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let mut last: HashMap<&str, usize> = HashMap::new();
    for l in lines {
        if l.end <= l.start {
            continue;
        }
        match last.get(l.text.as_str()).map(|i| &mut out[*i]) {
            Some(before) if l.start <= before.end => before.end = before.end.max(l.end),
            _ => {
                last.insert(&l.text, out.len());
                out.push(l.clone());
            }
        }
    }
    out
}

/// A WebVTT file of `lines`.
pub fn render<'a>(lines: impl IntoIterator<Item = &'a Line>) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for l in shown(lines) {
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            stamp(l.start, '.'),
            stamp(l.end, '.'),
            escape(&l.text)
        ));
    }
    out
}

/// The same lines as SRT.
pub fn render_srt<'a>(lines: impl IntoIterator<Item = &'a Line>) -> String {
    let mut out = String::new();
    for (i, l) in shown(lines).iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            stamp(l.start, ','),
            stamp(l.end, ','),
            l.text
        ));
    }
    out
}

fn parse_time(s: &str) -> Option<u64> {
    // h:mm:ss.cc (ASS) or hh:mm:ss,mmm (SRT).
    let s = s.trim().replace(',', ".");
    let mut parts = s.split(':');
    let h: u64 = parts.next()?.trim().parse().ok()?;
    let m: u64 = parts.next()?.parse().ok()?;
    let rest = parts.next()?;
    let (sec, frac) = rest.split_once('.').unwrap_or((rest, "0"));
    let sec: u64 = sec.parse().ok()?;
    let frac_ms = match frac.len() {
        0 => 0,
        1 => frac.parse::<u64>().ok()? * 100,
        2 => frac.parse::<u64>().ok()? * 10,
        _ => frac.get(..3)?.parse::<u64>().ok()?,
    };
    Some(((h * 60 + m) * 60 + sec) * 1000 + frac_ms)
}

/// The lines of the subtitle file at `path`. None when it cannot be read: the episode is
/// worth more than its subtitles.
pub fn read(path: &Path) -> Option<Vec<Line>> {
    match std::fs::read(path) {
        Ok(text) => Some(parse_file(&String::from_utf8_lossy(&text))),
        Err(e) => {
            tracing::warn!("cast: subtitles left out, {}: {e}", path.display());
            None
        }
    }
}

/// Lines from a whole subtitle file beside the episode, ASS or SRT by its contents.
pub fn parse_file(text: &str) -> Vec<Line> {
    let text = text.trim_start_matches('\u{feff}');
    if text.contains("[Events]") {
        parse_ass(text)
    } else {
        parse_srt(text)
    }
}

fn parse_ass(text: &str) -> Vec<Line> {
    let mut fields: Vec<String> = Vec::new();
    let mut out = Vec::new();
    let mut in_events = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_events = line.eq_ignore_ascii_case("[events]");
            continue;
        }
        if !in_events {
            continue;
        }
        if let Some(f) = line.strip_prefix("Format:") {
            fields = f.split(',').map(|s| s.trim().to_lowercase()).collect();
        } else if let Some(d) = line.strip_prefix("Dialogue:") {
            if fields.is_empty() {
                continue;
            }
            let parts: Vec<&str> = d.splitn(fields.len(), ',').collect();
            let get = |name: &str| {
                fields
                    .iter()
                    .position(|f| f == name)
                    .and_then(|i| parts.get(i))
                    .copied()
            };
            let (Some(start), Some(end), Some(t)) = (get("start"), get("end"), get("text")) else {
                continue;
            };
            let (Some(start), Some(end)) = (parse_time(start), parse_time(end)) else {
                continue;
            };
            if let Some(text) = ass_clean(t).filter(|t| !t.is_empty()) {
                out.push(Line {
                    start,
                    order: out.len() as u64,
                    end,
                    text,
                });
            }
        }
    }
    out.sort();
    out
}

fn parse_srt(text: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for block in text.replace("\r\n", "\n").split("\n\n") {
        let mut lines = block.lines().filter(|l| !l.trim().is_empty());
        let mut first = lines.next();
        if first.is_some_and(|l| !l.contains("-->")) {
            first = lines.next();
        }
        let Some((a, b)) = first.and_then(|l| l.split_once("-->")) else {
            continue;
        };
        let (Some(start), Some(end)) = (
            parse_time(a),
            parse_time(b.split_whitespace().next().unwrap_or("")),
        ) else {
            continue;
        };
        let text = plain(&lines.collect::<Vec<_>>().join("\n"));
        if !text.is_empty() {
            out.push(Line {
                start,
                order: out.len() as u64,
                end,
                text,
            });
        }
    }
    out.sort();
    out
}

fn strip_srt_tags(line: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            // SRT can carry ASS overrides like {\an8}. Other braces are words.
            '{' if !in_tag && chars.as_str().starts_with('\\') => {
                if let Some((_, rest)) = chars.as_str().split_once('}') {
                    chars = rest.chars();
                } else {
                    out.push(c);
                }
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: u64, order: u64, end: u64, text: &str) -> Line {
        Line {
            start,
            order,
            end,
            text: text.into(),
        }
    }

    #[test]
    fn ass_events_lose_their_tags_and_keep_their_words() {
        assert_eq!(
            ass_line("12,0,Default,,0,0,0,,{\\an8\\fs40}Hello,\\Nworld\\hagain"),
            Some((12, "Hello,\nworld again".into()))
        );
        assert_eq!(ass_line("3,0,Sign,,0,0,0,,{\\p1}m 0 0 l 10 10{\\p0}"), None);
    }

    #[test]
    fn webvtt_escapes_and_shows_layered_and_animated_words_once() {
        let lines = [
            line(1000, 0, 1040, "a < b"),
            line(1000, 1, 1040, "a < b"),
            line(1040, 2, 2500, "a < b"),
            line(3000, 3, 4000, "a < b"),
        ];
        assert_eq!(
            render(&lines),
            "WEBVTT\n\n00:00:01.000 --> 00:00:02.500\na &lt; b\n\n00:00:03.000 --> 00:00:04.000\na &lt; b\n\n"
        );
    }

    #[test]
    fn srt_loses_override_tags_and_keeps_braces_in_the_words() {
        let srt = "1\n00:00:01,000 --> 00:00:02,000\n{\\an8}<i>Hello</i>\n{\\b1}Set {A}{\\b0}\n";
        assert_eq!(parse_file(srt), [line(1000, 0, 2000, "Hello\nSet {A}")]);
        assert_eq!(plain(r"{\an8}Hi {\unfinished"), r"Hi {\unfinished");
    }

    #[test]
    fn srt_sorts_before_merging_repeated_words() {
        let srt = "1\n00:00:03,000 --> 00:00:04,000\nAgain\n\n2\n00:00:01,000 --> 00:00:02,000\nAgain\n\n3\n00:00:01,000 --> 00:00:01,500\nAlso\n";
        let lines = parse_file(srt);
        assert_eq!(
            lines,
            [
                line(1000, 1, 2000, "Again"),
                line(1000, 2, 1500, "Also"),
                line(3000, 0, 4000, "Again")
            ]
        );
        assert_eq!(render(&lines).matches("Again").count(), 2);
    }

    #[test]
    fn sidecar_ass_and_srt_parse() {
        let ass = "[Script Info]\nTitle: x\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.50,0:00:03.00,Default,,0,0,0,,Hi, there\n";
        assert_eq!(parse_file(ass), [line(1500, 0, 3000, "Hi, there")]);
        let srt = "1\n00:00:01,000 --> 00:00:02,000\n<i>One</i>\n\n2\n00:01:00,250 --> 00:01:01,000\nTwo\nlines\n";
        assert_eq!(
            parse_file(srt),
            [
                line(1000, 0, 2000, "One"),
                line(60250, 1, 61000, "Two\nlines")
            ]
        );
        // A damaged time stamp costs its own line only.
        let torn = format!("1\n00:00:00,00é --> 00:00:01,000\nTorn\n\n{srt}");
        assert_eq!(parse_file(&torn).len(), 2);
    }
}
