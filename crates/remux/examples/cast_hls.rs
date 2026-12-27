//! Writes an episode as the HLS a Chromecast would get, to look at with ffprobe and mpv.
//! cargo run -p anibeam-remux --example cast_hls -- <file.mkv> <out dir>

use anibeam_remux::{Prepared, Want, media::INDEX};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (input, out) = (
        std::path::Path::new(&args[1]),
        std::path::Path::new(&args[2]),
    );
    let t = std::time::Instant::now();
    let p = Prepared::new(input, Want::default()).unwrap();
    eprintln!("ready in {:?}: {} segments", t.elapsed(), p.segments.len());
    let middle = p.segments.len() / 2;
    let t = std::time::Instant::now();
    let bytes = p.segment(middle).unwrap().len();
    eprintln!("segment {middle} in {:?}: {bytes} bytes", t.elapsed());
    std::fs::create_dir_all(out).unwrap();
    let t = std::time::Instant::now();
    let mut names = vec![INDEX.to_string()];
    while let Some(name) = names.pop() {
        let body = p.answer(&name).expect("a name it listed").unwrap().body;
        if name.ends_with(".m3u8") {
            let text = String::from_utf8_lossy(&body);
            names.extend(
                text.lines()
                    .filter(|l| !l.starts_with('#'))
                    .map(str::to_string),
            );
            names.extend(
                text.split("URI=\"")
                    .skip(1)
                    .filter_map(|r| Some(r.split_once('"')?.0.to_string())),
            );
        }
        std::fs::write(out.join(&name), &body).unwrap();
    }
    eprintln!("written in {:?}", t.elapsed());
}
