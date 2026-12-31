//! The developer endpoints at `dev.anibeam.app`, a Cloudflare Worker on the free plan.
//! Endpoints only, no pages.
//!
//! - `POST /usage` takes a usage log an app's owner chose to send (#1532). It is the one
//!   route anyone may call.
//! - `GET /usage` reads the sends, `DELETE /usage` prunes them.
//! - `POST /posters` takes poster art an artist sends from the submission page on
//!   anibeam.app, and `OPTIONS /posters` answers that page's preflight. Both are public.
//! - `GET /posters`, `GET`, `PATCH` and `DELETE /posters/<id>`, and
//!   `GET /posters/<id>/image` are the owner's review of them.
//!
//! Every other route, and every other method on a public path, is the owner's: it passes
//! [`auth::check`], which wants `Authorization: Bearer <DEV_READ_TOKEN>`. A path this
//! Worker does not know answers `404` before the token is looked at.
//!
//! A new endpoint is one module with its own `route` function, one entry in [`OWNER`]
//! (or a path check in [`known`] for paths with an id in them), and one arm in
//! [`owner_route`]. See `docs/agents/dev-endpoint.md`.

mod auth;
mod posters;
mod senders;
mod usage;

pub use posters::PosterObject;
pub use usage::UsageObject;

use std::net::{IpAddr, Ipv6Addr};

use worker::{Context, Date, Env, Method, Request, Response, Result, event, js_sys, wasm_bindgen};

/// Every fixed path the owner's routes answer on. A path not listed, and not one of the
/// `/posters/<id>` paths, is `404`.
const OWNER: &[&str] = &["/usage", "/posters"];

/// Whether this Worker answers on `path` at all.
fn known(path: &str) -> bool {
    OWNER.contains(&path) || posters::target(path).is_some()
}

fn now_ms() -> u64 {
    Date::now().as_millis()
}

/// 32 random hex characters.
fn random_hex() -> Result<String> {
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

/// The body's declared length. The length is checked before the body is read, so every
/// public route answers `411` to a body without one (chunked).
fn declared_length(req: &Request) -> Option<usize> {
    let len = req.headers().get("Content-Length").ok().flatten()?;
    len.parse().ok()
}

fn text(status: u16, body: &str) -> Result<Response> {
    Ok(Response::ok(body)?.with_status(status))
}

/// Whether a request is one anyone may make: an app posting a usage log, an artist posting
/// a poster, or the browser's preflight before that.
fn public(method: &Method, path: &str) -> bool {
    matches!(
        (method, path),
        (Method::Post, "/usage") | (Method::Post, "/posters") | (Method::Options, "/posters")
    )
}

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let path = req.path();
    let method = req.method();
    if public(&method, &path) {
        return match (method, path.as_str()) {
            (Method::Options, _) => posters::preflight(req).await,
            (_, "/posters") => posters::receive(req, &env).await,
            _ => usage::receive(req, &env).await,
        };
    }
    if !known(&path) {
        return text(404, "not found");
    }
    if let Some(refused) = auth::check(&req, &env)? {
        return Ok(refused);
    }
    owner_route(req, &env, &path).await
}

/// The owner's routes, reached only past [`auth::check`].
async fn owner_route(req: Request, env: &Env, path: &str) -> Result<Response> {
    match path {
        "/usage" => usage::route(req, env).await,
        _ if posters::target(path).is_some() => posters::route(req, env, path).await,
        _ => text(404, "not found"),
    }
}

/// The key an address is counted under: an IPv6 address by its /64, so one machine
/// cannot step around the limit by changing its last bits.
fn limit_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            IpAddr::V6(Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
        v4 => v4,
    }
}

/// The caller's address as limits count it, see [`limit_key`].
fn caller_key(req: &Request) -> String {
    let ip = req
        .headers()
        .get("CF-Connecting-IP")
        .ok()
        .flatten()
        .unwrap_or_default();
    match ip.parse::<IpAddr>() {
        Ok(ip) => limit_key(ip).to_string(),
        Err(_) => ip,
    }
}

/// Counts one request from the caller's address against `binding`. A missing binding or
/// a failed check lets the request through.
async fn allowed(env: &Env, binding: &str, req: &Request) -> bool {
    counted(env, binding, caller_key(req)).await
}

/// Sends a minute that reach an object, per Cloudflare location, set in `wrangler.toml`: from
/// everybody together, and fewer from one address. Usage logs and posters count apart.
const ALL_LIMIT: &str = "ALL_LIMIT";
const SENDER_LIMIT: &str = "SENDER_LIMIT";

/// Counts one send that is about to reach the object of `endpoint`. What its address may not
/// send does not count for everybody.
async fn has_room(env: &Env, endpoint: &str, req: &Request) -> bool {
    counted(env, SENDER_LIMIT, format!("{endpoint} {}", caller_key(req))).await
        && counted(env, ALL_LIMIT, endpoint.to_owned()).await
}

/// Counts one event of `key` against `binding`.
async fn counted(env: &Env, binding: &str, key: String) -> bool {
    let Ok(limiter) = env.rate_limiter(binding) else {
        return true;
    };
    limiter
        .limit(key)
        .await
        .map(|outcome| outcome.success)
        .unwrap_or(true)
}

/// A whole number from the query, `Ok(None)` when it is not there, `Err` when it is
/// there and not a number.
fn query_number(url: &worker::Url, key: &str) -> std::result::Result<Option<i64>, ()> {
    match url.query_pairs().find(|(k, _)| k == key) {
        None => Ok(None),
        Some((_, v)) => v.parse::<i64>().map(Some).map_err(|_| ()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_posting_a_usage_log_or_a_poster_is_public() {
        assert!(public(&Method::Post, "/usage"));
        assert!(public(&Method::Post, "/posters"));
        assert!(public(&Method::Options, "/posters"));
        assert!(!public(&Method::Get, "/posters"));
        assert!(!public(&Method::Options, "/usage"));
        assert!(!public(
            &Method::Post,
            "/posters/0123456789abcdef0123456789abcdef"
        ));
        assert!(!public(&Method::Get, "/usage"));
        assert!(!public(&Method::Delete, "/usage"));
        assert!(!public(&Method::Put, "/usage"));
        assert!(!public(&Method::Post, "/usage/"));
        assert!(!public(&Method::Post, "/other"));
    }

    #[test]
    fn an_ipv6_address_counts_by_its_64() {
        let a: IpAddr = "2001:db8:1:2:aaaa::1".parse().unwrap();
        let b: IpAddr = "2001:db8:1:2:bbbb::2".parse().unwrap();
        let c: IpAddr = "2001:db8:1:3::1".parse().unwrap();
        assert_eq!(limit_key(a), limit_key(b));
        assert_ne!(limit_key(a), limit_key(c));
        let mapped: IpAddr = "::ffff:198.51.100.7".parse().unwrap();
        assert_eq!(limit_key(mapped), "198.51.100.7".parse::<IpAddr>().unwrap());
    }
}
