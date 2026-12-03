//! Poster submissions. Artists send original poster art for invented shows from the form at
//! `https://anibeam.app/art/submit/`, so nobody needs a GitHub account to offer a poster.
//!
//! `POST /posters` is public: a `multipart/form-data` body with the image, the credit name,
//! an optional link, title and note, and two consent fields (`original=yes`,
//! `license=CC BY 4.0`). Every field is checked here, and the image by its own bytes: its type
//! from the magic number, its width and height from the PNG, JPEG or WebP header (a JPEG's as
//! its Exif orientation shows it). A body must declare its length. The image
//! goes to the `POSTERS` R2 bucket under `submissions/<id>.<ext>` and its details to one row in
//! `PosterObject`, a SQLite-backed Durable Object.
//!
//! The owner's side, past `auth::check`: `GET /posters` lists them, newest first,
//! `GET /posters/<id>` and `GET /posters/<id>/image` read one, `PATCH /posters/<id>` sets its
//! status and `DELETE /posters/<id>` removes the row and the image.
//!
//! Two limits keep it cheap. The `POSTER_LIMIT` binding counts every attempt, a few a minute
//! per address, before the body is read. The object then admits at most `WINDOW_COUNT` stored
//! submissions per address in `WINDOW_MS`, counted in its memory only: the binding's period can
//! only be 10 or 60 seconds, and a ten minute window needs a longer memory. The address is
//! never written anywhere, and the object forgets it when the window passes or the object is
//! evicted.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::{
    Bucket, DurableObject, Env, FormEntry, HttpMetadata, Method, Request, RequestInit, Response,
    Result, SqlStorageValue, State, durable_object, js_sys, wasm_bindgen,
};

use crate::{allowed, caller_key, now_ms, query_number, text};

/// The R2 bucket the images go to.
const BUCKET: &str = "POSTERS";

/// The Durable Object namespace holding the details.
const ROWS: &str = "POSTER_ROWS";

/// Attempts per address a minute, set in `wrangler.toml`.
const POSTER_LIMIT: &str = "POSTER_LIMIT";

/// The origins the submission page is served from. A browser on any other origin cannot read
/// the answer, and a request that names another origin is refused.
const ALLOWED_ORIGINS: &[&str] = &["https://anibeam.app"];

/// The largest image.
pub const MAX_IMAGE: usize = 8 * 1024 * 1024;

/// The largest whole body: the image plus room for the text fields and the form's boundaries.
const MAX_BODY: usize = MAX_IMAGE + 64 * 1024;

/// The smallest poster, portrait.
const MIN_WIDTH: u32 = 640;
const MIN_HEIGHT: u32 = 960;

/// How far the width to height ratio may stray from 2:3, in percent.
const RATIO_SLACK_PERCENT: u64 = 3;

const MAX_NAME: usize = 80;
const MAX_LINK: usize = 300;
const MAX_TITLE: usize = 80;
const MAX_NOTE: usize = 500;

/// Submissions still marked `new` the object holds before it refuses more, so storage has a
/// ceiling whoever posts. Keeping or rejecting one makes room.
const MAX_WAITING: i64 = 500;

/// Stored submissions per address in the window.
const WINDOW_COUNT: usize = 3;
const WINDOW_MS: u64 = 10 * 60 * 1000;

/// Rows a list answers at most; `?after=<n>` reads on.
const PAGE: i64 = 50;

/// The one object every submission goes to.
const OBJECT: &str = "posters";

/// The host the Worker uses for its own requests to the object.
const INTERNAL: &str = "https://posters.internal";

const STATUSES: &[&str] = &["new", "kept", "rejected"];

// The image

/// The image types a poster may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Webp,
    Png,
    Jpeg,
}

impl Kind {
    pub fn mime(self) -> &'static str {
        match self {
            Kind::Webp => "image/webp",
            Kind::Png => "image/png",
            Kind::Jpeg => "image/jpeg",
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Kind::Webp => "webp",
            Kind::Png => "png",
            Kind::Jpeg => "jpg",
        }
    }

    fn from_mime(mime: &str) -> Option<Kind> {
        [Kind::Webp, Kind::Png, Kind::Jpeg]
            .into_iter()
            .find(|k| k.mime() == mime)
    }
}

/// The type the bytes really are, whatever the sender declared.
pub fn sniff(b: &[u8]) -> Option<Kind> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(Kind::Png)
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Kind::Jpeg)
    } else if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some(Kind::Webp)
    } else {
        None
    }
}

/// `n` bytes at `at`, `None` past the end. An offset read from the file never overflows.
fn bytes_at(b: &[u8], at: usize, n: usize) -> Option<&[u8]> {
    b.get(at..at.checked_add(n)?)
}

fn be16(b: &[u8], at: usize) -> Option<u32> {
    Some(u16::from_be_bytes(bytes_at(b, at, 2)?.try_into().ok()?) as u32)
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes_at(b, at, 4)?.try_into().ok()?))
}

fn le16(b: &[u8], at: usize) -> Option<u32> {
    Some(u16::from_le_bytes(bytes_at(b, at, 2)?.try_into().ok()?) as u32)
}

fn le24(b: &[u8], at: usize) -> Option<u32> {
    let s = bytes_at(b, at, 3)?;
    Some(s[0] as u32 | (s[1] as u32) << 8 | (s[2] as u32) << 16)
}

fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes_at(b, at, 4)?.try_into().ok()?))
}

/// PNG: the first chunk is IHDR, width and height big endian.
fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.get(12..16)? != b"IHDR" {
        return None;
    }
    Some((be32(b, 16)?, be32(b, 20)?))
}

/// The orientation tag (0x0112) in IFD0 of an APP1 Exif segment's data, `None` when the
/// segment is not Exif, has no such tag, or is cut short. Either TIFF byte order.
fn exif_orientation(segment: &[u8]) -> Option<u32> {
    let tiff = segment.strip_prefix(b"Exif\0\0")?;
    let little = match tiff.get(0..4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let u16_at = |at: usize| {
        if little {
            le16(tiff, at)
        } else {
            be16(tiff, at)
        }
    };
    let u32_at = |at: usize| {
        if little {
            le32(tiff, at)
        } else {
            be32(tiff, at)
        }
    };
    let ifd = usize::try_from(u32_at(4)?).ok()?;
    let count = u16_at(ifd)? as usize;
    for i in 0..count {
        // Each entry: tag, type, count, then the value or its offset, 12 bytes in all
        let entry = ifd.checked_add(2)?.checked_add(i * 12)?;
        if u16_at(entry)? != 0x0112 {
            continue;
        }
        // A SHORT, which sits in the first two bytes of the value field
        if u16_at(entry + 2)? != 3 {
            return None;
        }
        return u16_at(entry + 8);
    }
    None
}

/// JPEG: walk the segments to the first start of frame, which holds height then width, and
/// read the Exif orientation on the way. Orientations 5 to 8 turn the image a quarter, so the
/// size shown is the frame's size with width and height swapped, as a browser shows it.
fn jpeg_size(b: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    let mut orientation = None;
    loop {
        if *b.get(at)? != 0xFF {
            return None;
        }
        // Any number of 0xFF fill bytes may come before a marker
        while *b.get(at)? == 0xFF {
            at += 1;
        }
        let marker = *b.get(at)?;
        at += 1;
        match marker {
            // Markers with no length
            0x01 | 0xD0..=0xD8 => continue,
            // Start of scan or end of image before any frame
            0xD9 | 0xDA => return None,
            // Every start of frame but DHT (C4), JPG (C8) and DAC (CC)
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                let height = be16(b, at + 3)?;
                let width = be16(b, at + 5)?;
                return Some(match orientation {
                    Some(5..=8) => (height, width),
                    _ => (width, height),
                });
            }
            _ => {
                let len = be16(b, at)? as usize;
                if len < 2 {
                    return None;
                }
                if marker == 0xE1 && orientation.is_none() {
                    // The first orientation found counts; a broken segment leaves the frame's size
                    orientation = b.get(at + 2..at + len).and_then(exif_orientation);
                }
                at += len;
            }
        }
    }
}

/// WebP: the first chunk is VP8 (lossy), VP8L (lossless) or VP8X (extended).
fn webp_size(b: &[u8]) -> Option<(u32, u32)> {
    match b.get(12..16)? {
        b"VP8 " => {
            // A key frame: three bytes of frame tag, then the start code 9D 01 2A
            if b.get(23..26)? != [0x9D, 0x01, 0x2A] {
                return None;
            }
            Some((le16(b, 26)? & 0x3FFF, le16(b, 28)? & 0x3FFF))
        }
        b"VP8L" => {
            if *b.get(20)? != 0x2F {
                return None;
            }
            let bits = u32::from_le_bytes(b.get(21..25)?.try_into().ok()?);
            Some(((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1))
        }
        b"VP8X" => Some((le24(b, 24)? + 1, le24(b, 27)? + 1)),
        _ => None,
    }
}

/// Width and height from the image's header, without decoding it.
pub fn dimensions(kind: Kind, b: &[u8]) -> Option<(u32, u32)> {
    match kind {
        Kind::Png => png_size(b),
        Kind::Jpeg => jpeg_size(b),
        Kind::Webp => webp_size(b),
    }
}

/// Portrait, at least `MIN_WIDTH` by `MIN_HEIGHT`, and within `RATIO_SLACK_PERCENT` of 2:3.
pub fn shape_ok(width: u32, height: u32) -> bool {
    if width < MIN_WIDTH || height < MIN_HEIGHT {
        return false;
    }
    // width / height against 2 / 3, in whole numbers: |3w - 2h| <= slack * 2h
    let (w3, h2) = (width as u64 * 3, height as u64 * 2);
    w3.abs_diff(h2) * 100 <= RATIO_SLACK_PERCENT * h2
}

/// The image's type and size, or the error code for why it is refused.
pub fn check_image(b: &[u8]) -> std::result::Result<(Kind, u32, u32), &'static str> {
    if b.is_empty() {
        return Err("image");
    }
    if b.len() > MAX_IMAGE {
        return Err("size");
    }
    let kind = sniff(b).ok_or("type")?;
    let (width, height) = dimensions(kind, b).ok_or("dimensions")?;
    if !shape_ok(width, height) {
        return Err("dimensions");
    }
    Ok((kind, width, height))
}

// The text fields

/// What the sender wrote about the poster, checked.
#[derive(Debug, PartialEq, Eq)]
pub struct Details {
    pub name: String,
    pub link: Option<String>,
    pub title: Option<String>,
    pub note: Option<String>,
}

/// Every line break as `\n`. A form post sends each textarea line break as `\r\n`, while the
/// browser's `maxlength` counts it as one character.
fn plain_breaks(value: &str) -> String {
    value.replace("\r\n", "\n").replace('\r', "\n")
}

/// A text field with its line breaks made plain and trimmed, `None` when empty, or `Err` when
/// it is over `max` characters or holds control characters. A note may hold line breaks and
/// tabs.
fn field(
    value: Option<String>,
    max: usize,
    lines: bool,
) -> std::result::Result<Option<String>, ()> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = plain_breaks(&value);
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    let allowed = |c: char| !c.is_control() || (lines && matches!(c, '\n' | '\t'));
    if value.chars().count() > max || !value.chars().all(allowed) {
        return Err(());
    }
    Ok(Some(value.to_string()))
}

/// An https link to a host, no user or password in it.
fn link_ok(link: &str) -> bool {
    if link.len() > MAX_LINK || link.chars().any(char::is_whitespace) {
        return false;
    }
    let Ok(url) = worker::Url::parse(link) else {
        return false;
    };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|h| h.contains('.'))
}

/// The text fields of a submission, or the error code for the first one that is refused.
/// `get` reads one form field by name.
pub fn check_details(
    get: impl Fn(&str) -> Option<String>,
) -> std::result::Result<Details, &'static str> {
    if get("original").as_deref() != Some("yes") || get("license").as_deref() != Some("CC BY 4.0") {
        return Err("consent");
    }
    let name = field(get("name"), MAX_NAME, false)
        .ok()
        .flatten()
        .ok_or("name")?;
    let link = field(get("link"), MAX_LINK, false).map_err(|_| "link")?;
    if link.as_deref().is_some_and(|l| !link_ok(l)) {
        return Err("link");
    }
    let title = field(get("title"), MAX_TITLE, false).map_err(|_| "title")?;
    let note = field(get("note"), MAX_NOTE, true).map_err(|_| "note")?;
    Ok(Details {
        name,
        link,
        title,
        note,
    })
}

// Origins

/// The allowed origin a request came from, if it came from one.
pub fn cors_origin(origin: Option<&str>) -> Option<&'static str> {
    let origin = origin?;
    ALLOWED_ORIGINS.iter().copied().find(|o| *o == origin)
}

/// A request that names an origin must name an allowed one. A request with no `Origin` (a
/// script, curl) is not a browser on another site and passes.
pub fn origin_ok(origin: Option<&str>) -> bool {
    origin.is_none() || cors_origin(origin).is_some()
}

// The owner's paths

/// What an owner path under `/posters` points at.
#[derive(Debug, PartialEq, Eq)]
pub enum Target<'a> {
    List,
    One(&'a str),
    Image(&'a str),
}

/// A submission id: 32 lowercase hex characters.
pub fn id_ok(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The target of a path, `None` when it is not one of ours.
pub fn target(path: &str) -> Option<Target<'_>> {
    if path == "/posters" {
        return Some(Target::List);
    }
    let rest = path.strip_prefix("/posters/")?;
    let (id, image) = match rest.strip_suffix("/image") {
        Some(id) => (id, true),
        None => (rest, false),
    };
    if !id_ok(id) {
        return None;
    }
    Some(if image {
        Target::Image(id)
    } else {
        Target::One(id)
    })
}

/// A ten minute window of stored submission times for one address: drops the times that
/// have passed and says whether another fits.
pub fn window_has_room(times: &mut VecDeque<u64>, now: u64) -> bool {
    while times
        .front()
        .is_some_and(|t| now.saturating_sub(*t) >= WINDOW_MS)
    {
        times.pop_front();
    }
    times.len() < WINDOW_COUNT
}

// The Worker side

/// A submission's row, as the object stores it and the owner reads it.
#[derive(Debug, Serialize, Deserialize)]
struct Poster {
    /// The object's own order, used for paging only.
    #[serde(skip_serializing, default)]
    seq: i64,
    id: String,
    at: i64,
    name: String,
    link: Option<String>,
    title: Option<String>,
    note: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    width: i64,
    height: i64,
    bytes: i64,
    status: String,
}

impl Poster {
    fn object_key(&self) -> String {
        let ext = Kind::from_mime(&self.kind).map_or("bin", Kind::ext);
        format!("submissions/{}.{ext}", self.id)
    }
}

fn error(status: u16, code: &str) -> Result<Response> {
    Ok(Response::from_json(&json!({ "error": code }))?.with_status(status))
}

fn origin_of(req: &Request) -> Option<String> {
    req.headers().get("Origin").ok().flatten()
}

/// Sets the CORS answer on a response the Worker built itself.
fn with_cors(mut res: Response, origin: Option<&str>) -> Result<Response> {
    let headers = res.headers_mut();
    headers.set("Vary", "Origin")?;
    if let Some(allowed) = cors_origin(origin) {
        headers.set("Access-Control-Allow-Origin", allowed)?;
    }
    Ok(res)
}

/// `OPTIONS /posters`, the browser's preflight.
pub async fn preflight(req: Request) -> Result<Response> {
    let origin = origin_of(&req);
    if cors_origin(origin.as_deref()).is_none() {
        return with_cors(Response::empty()?.with_status(403), None);
    }
    let mut res = Response::empty()?.with_status(204);
    let headers = res.headers_mut();
    headers.set("Access-Control-Allow-Methods", "POST")?;
    headers.set("Access-Control-Allow-Headers", "Content-Type")?;
    headers.set("Access-Control-Max-Age", "86400")?;
    with_cors(res, origin.as_deref())
}

/// `POST /posters`, the route anyone may call.
pub async fn receive(mut req: Request, env: &Env) -> Result<Response> {
    let origin = origin_of(&req);
    let res = submit(&mut req, env, origin.as_deref()).await?;
    with_cors(res, origin.as_deref())
}

fn random_id() -> Result<String> {
    let crypto = js_sys::Reflect::get(&js_sys::global(), &"crypto".into())?;
    let make = js_sys::Reflect::get(&crypto, &"randomUUID".into())?;
    let make: &js_sys::Function = wasm_bindgen::JsCast::dyn_ref(&make)
        .ok_or_else(|| worker::Error::from("crypto.randomUUID is missing"))?;
    let uuid = make
        .call0(&crypto)?
        .as_string()
        .ok_or_else(|| worker::Error::from("crypto.randomUUID gave no string"))?;
    Ok(uuid.replace('-', ""))
}

async fn submit(req: &mut Request, env: &Env, origin: Option<&str>) -> Result<Response> {
    if !origin_ok(origin) {
        return error(403, "origin");
    }
    if !allowed(env, POSTER_LIMIT, req).await {
        return error(429, "rate");
    }
    let Ok(bucket) = env.bucket(BUCKET) else {
        return error(503, "unavailable");
    };
    let declared = req
        .headers()
        .get("Content-Length")
        .ok()
        .flatten()
        .and_then(|len| len.parse::<usize>().ok());
    // A body without a length (chunked) would be read whole before any limit applies. A
    // browser always sends the length of a form.
    let Some(declared) = declared else {
        return error(411, "length");
    };
    if declared > MAX_BODY {
        return error(413, "size");
    }
    let Ok(form) = req.form_data().await else {
        return error(400, "form");
    };
    let details = match check_details(|k| form.get_field(k)) {
        Ok(details) => details,
        Err(code) => return error(400, code),
    };
    let Some(FormEntry::File(file)) = form.get("image") else {
        return error(400, "image");
    };
    if file.size() > MAX_IMAGE {
        return error(413, "size");
    }
    let bytes = file.bytes().await?;
    let (kind, width, height) = match check_image(&bytes) {
        Ok(info) => info,
        Err("size") => return error(413, "size"),
        Err(code) => return error(400, code),
    };

    let poster = Poster {
        seq: 0,
        id: random_id()?,
        at: now_ms() as i64,
        name: details.name,
        link: details.link,
        title: details.title,
        note: details.note,
        kind: kind.mime().to_string(),
        width: width as i64,
        height: height as i64,
        bytes: bytes.len() as i64,
        status: "new".to_string(),
    };
    let store = json!({ "poster": poster, "key": caller_key(req) }).to_string();
    let mut options = RequestInit::new();
    options
        .with_method(Method::Post)
        .with_body(Some(wasm_bindgen::JsValue::from_str(&store)));
    let internal = Request::new_with_init(&format!("{INTERNAL}/store"), &options)?;
    let stored = stub(env)?.fetch_with_request(internal).await?;
    match stored.status_code() {
        201 => {}
        429 => return error(429, "rate"),
        503 => return error(503, "full"),
        status => {
            worker::console_error!("the poster row was not stored: {status}");
            return error(500, "storage");
        }
    }

    let put = bucket
        .put(poster.object_key(), bytes)
        .http_metadata(HttpMetadata {
            content_type: Some(kind.mime().to_string()),
            ..Default::default()
        })
        .execute()
        .await;
    if let Err(err) = put {
        // No row without its image
        worker::console_error!("the poster image was not stored: {err}");
        forget(env, &poster.id).await?;
        return error(500, "storage");
    }
    Ok(Response::from_json(&json!({ "id": poster.id }))?.with_status(201))
}

fn stub(env: &Env) -> Result<worker::Stub> {
    env.durable_object(ROWS)?.id_from_name(OBJECT)?.get_stub()
}

async fn forget(env: &Env, id: &str) -> Result<Response> {
    let internal = Request::new(&format!("{INTERNAL}/delete?id={id}"), Method::Delete)?;
    stub(env)?.fetch_with_request(internal).await
}

/// The row for `id`, `None` when there is none.
async fn find(env: &Env, id: &str) -> Result<Option<Poster>> {
    let internal = Request::new(&format!("{INTERNAL}/get?id={id}"), Method::Get)?;
    let mut res = stub(env)?.fetch_with_request(internal).await?;
    if res.status_code() == 404 {
        return Ok(None);
    }
    Ok(Some(res.json().await?))
}

fn bucket(env: &Env) -> Option<Bucket> {
    env.bucket(BUCKET).ok()
}

/// The owner's routes under `/posters`, past `auth::check`.
pub async fn route(req: Request, env: &Env, path: &str) -> Result<Response> {
    match (target(path), req.method()) {
        (Some(Target::List), Method::Get) => list(req, env).await,
        (Some(Target::One(id)), Method::Get) => match find(env, id).await? {
            Some(poster) => Response::from_json(&poster),
            None => text(404, "no such poster"),
        },
        (Some(Target::One(id)), Method::Patch) => set_status(req, env, id).await,
        (Some(Target::One(id)), Method::Delete) => remove(env, id).await,
        (Some(Target::Image(id)), Method::Get) => image(env, id).await,
        (Some(_), _) => text(405, "method not allowed"),
        (None, _) => text(404, "not found"),
    }
}

async fn list(req: Request, env: &Env) -> Result<Response> {
    let url = req.url()?;
    let Ok(after) = query_number(&url, "after") else {
        return text(400, "after is a whole number");
    };
    let status = url
        .query_pairs()
        .find(|(k, _)| k == "status")
        .map(|(_, v)| v.into_owned());
    if status.as_deref().is_some_and(|s| !STATUSES.contains(&s)) {
        return text(400, "status is new, kept or rejected");
    }
    let internal = Request::new(
        &format!(
            "{INTERNAL}/list?after={}&status={}",
            after.unwrap_or(0),
            status.unwrap_or_default()
        ),
        Method::Get,
    )?;
    stub(env)?.fetch_with_request(internal).await
}

async fn set_status(mut req: Request, env: &Env, id: &str) -> Result<Response> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Change {
        status: String,
    }
    let change = match req.json::<Change>().await {
        Ok(change) if STATUSES.contains(&change.status.as_str()) => change,
        _ => return text(400, "expected {\"status\": \"new\"|\"kept\"|\"rejected\"}"),
    };
    let body = json!({ "id": id, "status": change.status }).to_string();
    let mut options = RequestInit::new();
    options
        .with_method(Method::Patch)
        .with_body(Some(wasm_bindgen::JsValue::from_str(&body)));
    let internal = Request::new_with_init(&format!("{INTERNAL}/status"), &options)?;
    stub(env)?.fetch_with_request(internal).await
}

async fn remove(env: &Env, id: &str) -> Result<Response> {
    let Some(poster) = find(env, id).await? else {
        return text(404, "no such poster");
    };
    let Some(bucket) = bucket(env) else {
        return text(503, "the POSTERS bucket is not bound");
    };
    bucket.delete(poster.object_key()).await?;
    forget(env, id).await?;
    Response::from_json(&json!({ "deleted": id }))
}

async fn image(env: &Env, id: &str) -> Result<Response> {
    let Some(poster) = find(env, id).await? else {
        return text(404, "no such poster");
    };
    let Some(bucket) = bucket(env) else {
        return text(503, "the POSTERS bucket is not bound");
    };
    let Some(object) = bucket.get(poster.object_key()).execute().await? else {
        return text(404, "the image is missing");
    };
    let Some(body) = object.body() else {
        return text(404, "the image is missing");
    };
    let mut res = Response::from_bytes(body.bytes().await?)?;
    res.headers_mut().set("Content-Type", &poster.kind)?;
    Ok(res)
}

// The object

fn nullable(value: &Option<String>) -> SqlStorageValue {
    match value {
        Some(s) => s.as_str().into(),
        None => SqlStorageValue::Null,
    }
}

fn internal_id(req: &Request) -> Result<String> {
    let url = req.url()?;
    Ok(url
        .query_pairs()
        .find(|(k, _)| k == "id")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default())
}

const COLUMNS: &str = "seq, id, at, name, link, title, note, type, width, height, bytes, status";

/// Every submission's details, one row each, and the per-address window in memory.
#[durable_object]
pub struct PosterObject {
    state: State,
    /// Stored submission times per address, in memory only, never in storage.
    recent: RefCell<HashMap<String, VecDeque<u64>>>,
}

impl DurableObject for PosterObject {
    fn new(state: State, _env: Env) -> Self {
        let made = state.storage().sql().exec(
            "CREATE TABLE IF NOT EXISTS posters (
                seq INTEGER PRIMARY KEY,
                id TEXT NOT NULL UNIQUE,
                at INTEGER NOT NULL,
                name TEXT NOT NULL,
                link TEXT,
                title TEXT,
                note TEXT,
                type TEXT NOT NULL,
                width INTEGER NOT NULL,
                height INTEGER NOT NULL,
                bytes INTEGER NOT NULL,
                status TEXT NOT NULL
            )",
            None,
        );
        if let Err(err) = made {
            worker::console_error!("the posters table could not be made: {err}");
        }
        Self {
            state,
            recent: RefCell::new(HashMap::new()),
        }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let path = req.path();
        let sql = self.state.storage().sql();
        match (req.method(), path.as_str()) {
            (Method::Post, "/store") => {
                #[derive(Deserialize)]
                struct Store {
                    poster: Poster,
                    key: String,
                }
                let Store { poster: p, key } = req.json().await?;
                let now = now_ms();
                {
                    let mut recent = self.recent.borrow_mut();
                    recent.retain(|_, times| {
                        window_has_room(times, now);
                        !times.is_empty()
                    });
                    if !window_has_room(recent.entry(key.clone()).or_default(), now) {
                        return text(429, "too many submissions");
                    }
                }
                #[derive(Deserialize)]
                struct Count {
                    n: i64,
                }
                let waiting: Count = sql
                    .exec(
                        "SELECT COUNT(*) AS n FROM posters WHERE status = 'new'",
                        None,
                    )?
                    .one()?;
                if waiting.n >= MAX_WAITING {
                    return text(503, "full");
                }
                sql.exec(
                    "INSERT INTO posters \
                     (id, at, name, link, title, note, type, width, height, bytes, status) \
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'new')",
                    vec![
                        p.id.as_str().into(),
                        p.at.into(),
                        p.name.as_str().into(),
                        nullable(&p.link),
                        nullable(&p.title),
                        nullable(&p.note),
                        p.kind.as_str().into(),
                        p.width.into(),
                        p.height.into(),
                        p.bytes.into(),
                    ],
                )?;
                self.recent
                    .borrow_mut()
                    .entry(key)
                    .or_default()
                    .push_back(now);
                text(201, "stored")
            }
            (Method::Get, "/list") => {
                let after = query_number(&req.url()?, "after")
                    .ok()
                    .flatten()
                    .unwrap_or(0);
                let status = req
                    .url()?
                    .query_pairs()
                    .find(|(k, _)| k == "status")
                    .map(|(_, v)| v.into_owned())
                    .unwrap_or_default();
                // Newest first: `after` is the seq the last page ended on, 0 for the start
                let rows: Vec<Poster> = sql
                    .exec(
                        &format!(
                            "SELECT {COLUMNS} FROM posters \
                             WHERE (? = 0 OR seq < ?) AND (? = '' OR status = ?) \
                             ORDER BY seq DESC LIMIT ?"
                        ),
                        vec![
                            after.into(),
                            after.into(),
                            status.as_str().into(),
                            status.as_str().into(),
                            PAGE.into(),
                        ],
                    )?
                    .to_array()?;
                let next = (rows.len() as i64 == PAGE)
                    .then(|| rows.last().map(|r| r.seq))
                    .flatten();
                Response::from_json(&json!({ "posters": rows, "next": next }))
            }
            (Method::Get, "/get") => {
                let id = internal_id(&req)?;
                let rows: Vec<Poster> = sql
                    .exec(
                        &format!("SELECT {COLUMNS} FROM posters WHERE id = ?"),
                        vec![id.into()],
                    )?
                    .to_array()?;
                match rows.into_iter().next() {
                    Some(poster) => Response::from_json(&poster),
                    None => text(404, "no such poster"),
                }
            }
            (Method::Patch, "/status") => {
                #[derive(Deserialize)]
                struct Change {
                    id: String,
                    status: String,
                }
                let change: Change = req.json().await?;
                let cursor = sql.exec(
                    "UPDATE posters SET status = ? WHERE id = ?",
                    vec![change.status.as_str().into(), change.id.as_str().into()],
                )?;
                if cursor.rows_written() == 0 {
                    return text(404, "no such poster");
                }
                Response::from_json(&json!({ "id": change.id, "status": change.status }))
            }
            (Method::Delete, "/delete") => {
                let id = internal_id(&req)?;
                let cursor = sql.exec("DELETE FROM posters WHERE id = ?", vec![id.into()])?;
                Response::from_json(&json!({ "deleted": cursor.rows_written() }))
            }
            _ => text(404, "not found"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG header for a `w` by `h` image: the signature and the IHDR chunk.
    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
        b
    }

    /// A JPEG with an APP0 segment, fill bytes, then a baseline or progressive frame.
    fn jpeg(w: u32, h: u32, sof: u8) -> Vec<u8> {
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        b.extend(b"JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00");
        b.extend([0xFF, 0xFF, 0xC4, 0x00, 0x04, 0x00, 0x00]);
        b.extend([0xFF, sof, 0x00, 0x11, 0x08]);
        b.extend((h as u16).to_be_bytes());
        b.extend((w as u16).to_be_bytes());
        b.extend([3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
        b
    }

    fn riff(chunk: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut b = b"RIFF\x00\x00\x00\x00WEBP".to_vec();
        b.extend(chunk);
        b.extend((payload.len() as u32).to_le_bytes());
        b.extend(payload);
        b
    }

    fn webp_lossy(w: u32, h: u32) -> Vec<u8> {
        let mut p = vec![0x10, 0x02, 0x00, 0x9D, 0x01, 0x2A];
        p.extend((w as u16).to_le_bytes());
        p.extend((h as u16).to_le_bytes());
        riff(b"VP8 ", &p)
    }

    fn webp_lossless(w: u32, h: u32) -> Vec<u8> {
        let bits = (w - 1) | (h - 1) << 14;
        let mut p = vec![0x2F];
        p.extend(bits.to_le_bytes());
        riff(b"VP8L", &p)
    }

    fn webp_extended(w: u32, h: u32) -> Vec<u8> {
        let mut p = vec![0x10, 0, 0, 0];
        p.extend(&(w - 1).to_le_bytes()[..3]);
        p.extend(&(h - 1).to_le_bytes()[..3]);
        riff(b"VP8X", &p)
    }

    #[test]
    fn the_type_comes_from_the_bytes() {
        assert_eq!(sniff(&png(1, 1)), Some(Kind::Png));
        assert_eq!(sniff(&jpeg(1, 1, 0xC0)), Some(Kind::Jpeg));
        assert_eq!(sniff(&webp_lossy(1, 1)), Some(Kind::Webp));
        assert_eq!(sniff(b"GIF89a\x01\x00\x01\x00"), None);
        assert_eq!(sniff(b"<svg xmlns='http://www.w3.org/2000/svg'/>"), None);
        assert_eq!(sniff(b"RIFF\x00\x00\x00\x00WAVEfmt "), None);
        assert_eq!(sniff(b""), None);
    }

    #[test]
    fn every_header_gives_its_size() {
        assert_eq!(dimensions(Kind::Png, &png(640, 960)), Some((640, 960)));
        assert_eq!(
            dimensions(Kind::Jpeg, &jpeg(1000, 1500, 0xC0)),
            Some((1000, 1500))
        );
        assert_eq!(
            dimensions(Kind::Jpeg, &jpeg(1000, 1500, 0xC2)),
            Some((1000, 1500))
        );
        assert_eq!(
            dimensions(Kind::Webp, &webp_lossy(800, 1200)),
            Some((800, 1200))
        );
        assert_eq!(
            dimensions(Kind::Webp, &webp_lossless(800, 1200)),
            Some((800, 1200))
        );
        assert_eq!(
            dimensions(Kind::Webp, &webp_extended(2000, 3000)),
            Some((2000, 3000))
        );
    }

    #[test]
    fn a_broken_header_gives_no_size() {
        let mut cut = png(640, 960);
        cut.truncate(20);
        assert_eq!(dimensions(Kind::Png, &cut), None);
        let mut not_ihdr = png(640, 960);
        not_ihdr[12..16].copy_from_slice(b"IDAT");
        assert_eq!(dimensions(Kind::Png, &not_ihdr), None);
        // A JPEG that reaches its scan before any frame, and one cut mid segment
        assert_eq!(
            dimensions(Kind::Jpeg, &[0xFF, 0xD8, 0xFF, 0xDA, 0x00, 0x02]),
            None
        );
        assert_eq!(
            dimensions(Kind::Jpeg, &[0xFF, 0xD8, 0xFF, 0xE0, 0x00]),
            None
        );
        assert_eq!(
            dimensions(Kind::Jpeg, &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x00]),
            None
        );
        let mut no_start = webp_lossy(800, 1200);
        no_start[23] = 0;
        assert_eq!(dimensions(Kind::Webp, &no_start), None);
        assert_eq!(dimensions(Kind::Webp, &riff(b"ALPH", &[0; 10])), None);
    }

    #[test]
    fn a_poster_is_portrait_large_and_two_by_three() {
        assert!(shape_ok(640, 960));
        assert!(shape_ok(1000, 1500));
        assert!(shape_ok(2000, 3000));
        // Within three percent either way
        assert!(shape_ok(1000, 1480));
        assert!(shape_ok(1000, 1530));
        assert!(!shape_ok(1000, 1400));
        assert!(!shape_ok(1000, 1600));
        // Too small, landscape, square
        assert!(!shape_ok(600, 900));
        assert!(!shape_ok(640, 959));
        assert!(!shape_ok(960, 640));
        assert!(!shape_ok(1000, 1000));
    }

    #[test]
    fn check_image_names_what_is_wrong() {
        assert_eq!(check_image(&png(640, 960)), Ok((Kind::Png, 640, 960)));
        assert_eq!(check_image(&[]), Err("image"));
        assert_eq!(check_image(b"GIF89a....."), Err("type"));
        assert_eq!(check_image(&png(960, 640)), Err("dimensions"));
        assert_eq!(check_image(&png(600, 900)), Err("dimensions"));
        assert_eq!(check_image(&b"\x89PNG\r\n\x1a\n"[..]), Err("dimensions"));
        let mut big = png(640, 960);
        big.resize(MAX_IMAGE + 1, 0);
        assert_eq!(check_image(&big), Err("size"));
    }

    fn form<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    }

    const CONSENT: [(&str, &str); 2] = [("original", "yes"), ("license", "CC BY 4.0")];

    fn with<'a>(extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
        let mut v = CONSENT.to_vec();
        v.extend_from_slice(extra);
        v
    }

    #[test]
    fn a_full_submission_is_taken() {
        let fields = with(&[
            ("name", "  Alex Example "),
            ("link", "https://alex.example.com/art"),
            ("title", "Lanterns Over Kesa"),
            ("note", "Painted in Krita.\nThree evenings."),
        ]);
        assert_eq!(
            check_details(form(&fields)),
            Ok(Details {
                name: "Alex Example".into(),
                link: Some("https://alex.example.com/art".into()),
                title: Some("Lanterns Over Kesa".into()),
                note: Some("Painted in Krita.\nThree evenings.".into()),
            })
        );
        // The optional ones may be missing or empty
        let fields = with(&[("name", "Alex Example"), ("link", ""), ("title", "  ")]);
        let d = check_details(form(&fields)).unwrap();
        assert_eq!((d.link, d.title, d.note), (None, None, None));
    }

    #[test]
    fn consent_is_both_fields_exactly() {
        let name = ("name", "Alex Example");
        assert_eq!(check_details(form(&[name])), Err("consent"));
        assert_eq!(
            check_details(form(&[name, ("original", "yes")])),
            Err("consent")
        );
        assert_eq!(
            check_details(form(&[name, ("original", "on"), ("license", "CC BY 4.0")])),
            Err("consent")
        );
        assert_eq!(
            check_details(form(&[
                name,
                ("original", "yes"),
                ("license", "CC BY-SA 4.0")
            ])),
            Err("consent")
        );
    }

    #[test]
    fn the_name_is_one_to_eighty_plain_characters() {
        let refused = |name: &str| check_details(form(&with(&[("name", name)]))).unwrap_err();
        assert_eq!(check_details(form(&CONSENT)), Err("name"));
        assert_eq!(refused(""), "name");
        assert_eq!(refused("   "), "name");
        assert_eq!(refused(&"a".repeat(81)), "name");
        assert_eq!(refused("Alex\nExample"), "name");
        assert_eq!(refused("Alex\u{0}Example"), "name");
        // Eighty characters, not bytes
        let long = "ア".repeat(80);
        assert!(check_details(form(&with(&[("name", &long)]))).is_ok());
    }

    #[test]
    fn a_link_is_https_to_a_host() {
        let check = |link: &str| check_details(form(&with(&[("name", "Alex"), ("link", link)])));
        assert!(check("https://example.com").is_ok());
        assert!(check("https://www.example.com/@alex?tab=art").is_ok());
        for bad in [
            "http://example.com",
            "example.com",
            "javascript:alert(1)",
            "https://localhost/",
            "https://user:pass@example.com/",
            "https://example.com/a b",
            "ftp://example.com",
        ] {
            assert_eq!(check(bad), Err("link"), "{bad}");
        }
        let long = format!("https://example.com/{}", "a".repeat(MAX_LINK));
        assert_eq!(check(&long), Err("link"));
    }

    #[test]
    fn the_title_and_note_have_limits() {
        let check =
            |k: &'static str, v: &str| check_details(form(&with(&[("name", "Alex"), (k, v)])));
        assert!(check("title", &"t".repeat(80)).is_ok());
        assert_eq!(check("title", &"t".repeat(81)), Err("title"));
        assert_eq!(check("title", "Two\nlines"), Err("title"));
        assert!(check("note", &"n".repeat(500)).is_ok());
        assert!(check("note", "line one\r\nline two\tend").is_ok());
        assert_eq!(check("note", &"n".repeat(501)), Err("note"));
        assert_eq!(check("note", "bell\u{7}"), Err("note"));
    }

    #[test]
    fn a_line_break_counts_once_whatever_the_form_sent() {
        let note = |v: &str| {
            check_details(form(&with(&[("name", "Alex"), ("note", v)])))
                .map(|d| d.note.unwrap_or_default())
        };
        // 485 letters and 10 breaks: 495 in the browser, 505 as the form sends them
        let lines = format!("{}\r\n", "n".repeat(48)).repeat(10) + &"n".repeat(5);
        let typed = lines.replace("\r\n", "\n");
        assert_eq!(lines.chars().count(), 505);
        assert_eq!(typed.chars().count(), 495);
        assert_eq!(note(&lines), Ok(typed.clone()));
        // Stored with plain breaks, a lone CR too
        assert_eq!(
            note("one\r\ntwo\rthree\nfour"),
            Ok("one\ntwo\nthree\nfour".into())
        );
        // 500 after the breaks are made plain is the limit
        let at_limit = format!("{}\r\n", "n".repeat(48)).repeat(10) + &"n".repeat(10);
        assert_eq!(at_limit.replace("\r\n", "\n").chars().count(), 500);
        assert!(note(&at_limit).is_ok());
        assert_eq!(note(&(at_limit + "n")), Err("note"));
        // A name still holds no break, however it is sent
        let name = |v: &str| check_details(form(&with(&[("name", v)]))).unwrap_err();
        assert_eq!(name("Alex\r\nExample"), "name");
        assert_eq!(name("Alex\rExample"), "name");
    }

    /// A JPEG whose APP1 Exif segment holds `tiff`, then a baseline frame of `w` by `h`.
    fn jpeg_exif(w: u32, h: u32, tiff: &[u8]) -> Vec<u8> {
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xE1];
        b.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
        b.extend(b"Exif\0\0");
        b.extend(tiff);
        b.extend(&jpeg(w, h, 0xC0)[2..]);
        b
    }

    /// A TIFF header and IFD0 with one other tag, then the orientation tag.
    fn tiff(little: bool, orientation: u16) -> Vec<u8> {
        let u16b = |v: u16| {
            if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let u32b = |v: u32| {
            if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let mut t = if little {
            b"II*\0".to_vec()
        } else {
            b"MM\0*".to_vec()
        };
        t.extend(u32b(8));
        t.extend(u16b(2));
        // ImageWidth, LONG, 1, 1500: not the orientation
        t.extend(u16b(0x0100));
        t.extend(u16b(4));
        t.extend(u32b(1));
        t.extend(u32b(1500));
        // Orientation, SHORT, 1
        t.extend(u16b(0x0112));
        t.extend(u16b(3));
        t.extend(u32b(1));
        t.extend(u16b(orientation));
        t.extend([0, 0]);
        t.extend(u32b(0));
        t
    }

    #[test]
    fn a_jpeg_turned_by_exif_has_its_shown_size() {
        for little in [true, false] {
            // Stored landscape, shown portrait
            for o in [5, 6, 7, 8] {
                let b = jpeg_exif(1500, 1000, &tiff(little, o));
                assert_eq!(
                    dimensions(Kind::Jpeg, &b),
                    Some((1000, 1500)),
                    "{o} {little}"
                );
            }
            for o in [1, 2, 3, 4, 9] {
                let b = jpeg_exif(1000, 1500, &tiff(little, o));
                assert_eq!(
                    dimensions(Kind::Jpeg, &b),
                    Some((1000, 1500)),
                    "{o} {little}"
                );
            }
        }
        let turned = jpeg_exif(1500, 1000, &tiff(false, 6));
        assert_eq!(check_image(&turned), Ok((Kind::Jpeg, 1000, 1500)));
        // A portrait frame turned a quarter is landscape and refused
        let sideways = jpeg_exif(1000, 1500, &tiff(true, 8));
        assert_eq!(check_image(&sideways), Err("dimensions"));
    }

    #[test]
    fn a_broken_exif_leaves_the_frame_size() {
        let full = tiff(true, 6);
        // Cut inside the IFD, and inside the header
        for cut in [full.len() - 8, 12, 9, 3, 0] {
            let b = jpeg_exif(1500, 1000, &full[..cut]);
            assert_eq!(dimensions(Kind::Jpeg, &b), Some((1500, 1000)), "{cut}");
        }
        // An IFD offset far past the end, entries counted past the end with no orientation
        // among them, a wrong type, no TIFF header
        let mut far = full.clone();
        far[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        let mut many = full.clone();
        many[8..10].copy_from_slice(&u16::MAX.to_le_bytes());
        many[22..24].copy_from_slice(&0x0101u16.to_le_bytes());
        let mut long = full.clone();
        long[24..26].copy_from_slice(&4u16.to_le_bytes());
        let mut not_tiff = full.clone();
        not_tiff[0..4].copy_from_slice(b"XX*\0");
        for b in [far, many, long, not_tiff] {
            let b = jpeg_exif(1500, 1000, &b);
            assert_eq!(dimensions(Kind::Jpeg, &b), Some((1500, 1000)));
        }
        // An APP1 that is not Exif, such as XMP
        let mut xmp = vec![0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0x0A];
        xmp.extend(b"http:/\0\0");
        xmp.extend(&jpeg(1500, 1000, 0xC0)[2..]);
        assert_eq!(dimensions(Kind::Jpeg, &xmp), Some((1500, 1000)));
    }

    #[test]
    fn only_the_listed_origin_is_answered() {
        assert_eq!(
            cors_origin(Some("https://anibeam.app")),
            Some("https://anibeam.app")
        );
        for other in [
            "https://anibeam.app.example.com",
            "http://anibeam.app",
            "https://www.anibeam.app",
            "http://localhost:8080",
            "null",
        ] {
            assert_eq!(cors_origin(Some(other)), None, "{other}");
            assert!(!origin_ok(Some(other)), "{other}");
        }
        assert_eq!(cors_origin(None), None);
        assert!(origin_ok(None));
        assert!(origin_ok(Some("https://anibeam.app")));
    }

    #[test]
    fn owner_paths_name_a_submission_by_its_id() {
        let id = "0123456789abcdef0123456789abcdef";
        assert_eq!(target("/posters"), Some(Target::List));
        assert_eq!(target(&format!("/posters/{id}")), Some(Target::One(id)));
        assert_eq!(
            target(&format!("/posters/{id}/image")),
            Some(Target::Image(id))
        );
        assert_eq!(target("/posters/"), None);
        assert_eq!(target("/posters/abc"), None);
        assert_eq!(target(&format!("/posters/{}", id.to_uppercase())), None);
        assert_eq!(target(&format!("/posters/{id}/other")), None);
        assert_eq!(target(&format!("/posters/{id}/image/")), None);
        assert_eq!(target("/posters/../usage"), None);
        assert_eq!(target("/postersx"), None);
    }

    #[test]
    fn the_window_holds_three_for_ten_minutes() {
        let mut times = VecDeque::new();
        let start = 1_000_000;
        for i in 0..3 {
            assert!(window_has_room(&mut times, start + i));
            times.push_back(start + i);
        }
        assert!(!window_has_room(&mut times, start + 5));
        assert!(!window_has_room(&mut times, start + WINDOW_MS - 1));
        // The first one ages out
        assert!(window_has_room(&mut times, start + WINDOW_MS));
        assert_eq!(times.len(), 2);
        assert!(window_has_room(&mut times, start + WINDOW_MS + 10));
        assert!(times.is_empty());
    }

    #[test]
    fn the_object_key_follows_the_type() {
        let mut p = Poster {
            seq: 0,
            id: "0123456789abcdef0123456789abcdef".into(),
            at: 0,
            name: "Alex Example".into(),
            link: None,
            title: None,
            note: None,
            kind: "image/jpeg".into(),
            width: 640,
            height: 960,
            bytes: 1,
            status: "new".into(),
        };
        assert_eq!(
            p.object_key(),
            "submissions/0123456789abcdef0123456789abcdef.jpg"
        );
        p.kind = "image/webp".into();
        assert!(p.object_key().ends_with(".webp"));
        // seq never reaches the owner
        assert!(serde_json::to_value(&p).unwrap().get("seq").is_none());
    }
}
