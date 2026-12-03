//! fanart.tv, the first place a show's clear logo comes from (#1576). One
//! JSON request per TheTVDB series lists its logos, each tagged with the
//! language it is in, which ani.zip's artwork does not say reliably.
//!
//! The project key is compiled in from `ANIBEAM_FANART_KEY`; a build without
//! one never asks. A person's own key rides along as `client_key`, as
//! fanart.tv's terms ask.

use std::sync::Mutex;
use std::time::Duration;

use serde::Deserialize;

use super::HttpRequest;
use super::limiter::ProviderClient;
use anibeam_contract::CoreError;
use anibeam_foundation::sync::recover;

pub const FANART_API: &str = "https://webservice.fanart.tv/v3";

/// How long one answer may take.
pub const FANART_TIMEOUT: Duration = Duration::from_secs(15);

/// One clear logo of a series.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FanartLogo {
    pub url: String,
    /// The language's code, lowercased. `None` for a logo in no language.
    pub lang: Option<String>,
}

#[derive(Deserialize)]
struct Art {
    #[serde(default)]
    url: String,
    #[serde(default)]
    lang: String,
    #[serde(default)]
    likes: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Reply {
    hdtvlogo: Vec<Art>,
    clearlogo: Vec<Art>,
}

/// The logos in a reply, best first: the HD logos before the old small ones,
/// each kind by its likes. A reply with none, such as fanart.tv's
/// `{"status":"error"}` for a series it has no entry for, lists none.
pub fn parse(body: &[u8]) -> Result<Vec<FanartLogo>, CoreError> {
    // A body that does not read is no word on the series, like a page that
    // did not load: no status, which reads as fanart.tv not answering.
    let reply: Reply = serde_json::from_slice(body).map_err(|e| {
        CoreError::provider(
            crate::Upstream::Fanart.provider(),
            None,
            format!("fanart.tv json: {e}"),
        )
    })?;
    let mut out = Vec::new();
    for mut kind in [reply.hdtvlogo, reply.clearlogo] {
        kind.sort_by_key(|a| std::cmp::Reverse(a.likes.trim().parse::<u32>().unwrap_or(0)));
        out.extend(kind.into_iter().filter(|a| !a.url.is_empty()).map(|a| {
            let lang = a.lang.trim().to_ascii_lowercase();
            FanartLogo {
                url: a.url,
                lang: (!lang.is_empty() && lang != "00").then_some(lang),
            }
        }));
    }
    Ok(out)
}

/// `key` safe in a query string: a pasted key with a stray `&`, `#` or
/// space must not break the address or add a parameter.
fn encode(key: &str) -> String {
    key.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub struct FanartClient {
    client: ProviderClient,
    /// The project key, the one compiled in unless a test set another.
    key: Mutex<Option<String>>,
}

impl FanartClient {
    pub fn new(client: ProviderClient) -> FanartClient {
        FanartClient {
            client,
            key: Mutex::new(
                option_env!("ANIBEAM_FANART_KEY")
                    .filter(|k| !k.is_empty())
                    .map(str::to_string),
            ),
        }
    }

    /// Whether this build has a project key, without which fanart.tv is never asked.
    pub fn enabled(&self) -> bool {
        recover(&self.key).is_some()
    }

    /// Puts another project key in place of the compiled one, or none. For tests.
    pub fn set_project_key(&self, key: Option<&str>) {
        *recover(&self.key) = key.map(str::to_string);
    }

    /// The clear logos of TheTVDB series `tvdb_id`, best first, with the
    /// person's own key as `client_key` when they gave one. A series
    /// fanart.tv has no entry for has none. An error is fanart.tv not
    /// answering, and nothing should be written on it.
    pub async fn logos(
        &self,
        tvdb_id: u64,
        client_key: Option<&str>,
    ) -> Result<Vec<FanartLogo>, CoreError> {
        let Some(key) = recover(&self.key).clone() else {
            return Ok(Vec::new());
        };
        let mut url = format!("{FANART_API}/tv/{tvdb_id}?api_key={}", encode(&key));
        if let Some(client) = client_key {
            url += &format!("&client_key={}", encode(client));
        }
        let response = self
            .client
            .send(HttpRequest::get(url).header("Accept", "application/json"))
            .await?;
        if response.status == 404 {
            return Ok(Vec::new());
        }
        if !response.is_success() {
            return Err(CoreError::provider(
                crate::Upstream::Fanart.provider(),
                Some(u32::from(response.status)),
                format!("fanart.tv {}", response.status),
            ));
        }
        parse(&response.body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FakeHttp, Upstream};
    use std::sync::Arc;

    /// An invented reply in fanart.tv's shape.
    const SHOW: &str = include_str!("../tests/fixtures/fanart/tv-example.json");

    fn client(http: Arc<FakeHttp>) -> FanartClient {
        let c = FanartClient::new(
            ProviderClient::new(Upstream::Fanart, http, Duration::from_millis(1))
                .with_max_attempts(0),
        );
        c.set_project_key(Some("project"));
        c
    }

    #[test]
    fn the_hd_logos_come_first_each_kind_by_its_likes() {
        let logos = parse(SHOW.as_bytes()).unwrap();
        let got: Vec<(&str, Option<&str>)> = logos
            .iter()
            .map(|l| (l.url.rsplit('/').next().unwrap(), l.lang.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                ("keeper-ja.png", Some("ja")),
                // `00` is fanart.tv's word for no language.
                ("keeper-plain.png", None),
                ("keeper-en.png", Some("en")),
                ("keeper-old-ja.png", Some("ja")),
            ]
        );
        assert!(
            parse(br#"{"status":"error","error message":"Not found"}"#)
                .unwrap()
                .is_empty()
        );
        assert!(parse(b"{}").unwrap().is_empty());
        assert!(parse(b"<html>").is_err());
    }

    #[tokio::test]
    async fn the_keys_ride_in_the_address_and_a_404_is_no_logos() {
        let http = FakeHttp::new();
        http.push(200, SHOW);
        http.push(200, SHOW);
        http.push(404, "not here");
        http.push(503, "down");
        let c = client(http.clone());
        assert_eq!(c.logos(9_000_001, None).await.unwrap().len(), 4);
        c.logos(9_000_001, Some("mi ne&x")).await.unwrap();
        let urls: Vec<String> = http.requests().iter().map(|r| r.url.clone()).collect();
        assert_eq!(
            urls,
            [
                "https://webservice.fanart.tv/v3/tv/9000001?api_key=project",
                "https://webservice.fanart.tv/v3/tv/9000001?api_key=project&client_key=mi%20ne%26x",
            ]
        );
        assert!(c.logos(1, None).await.unwrap().is_empty());
        assert!(c.logos(1, None).await.is_err());
        // No project key: nothing is asked.
        c.set_project_key(None);
        assert!(!c.enabled());
        assert!(c.logos(1, None).await.unwrap().is_empty());
        assert_eq!(http.requests().len(), 4);
    }

    /// Asks fanart.tv itself, with the key in `ANIBEAM_FANART_KEY` at run
    /// time: Frieren has a logo in English.
    #[tokio::test]
    #[ignore = "asks fanart.tv over the network"]
    async fn live_frieren_has_an_english_logo() {
        let http: Arc<dyn crate::Http> = Arc::new(crate::ReqwestHttp::new(FANART_TIMEOUT).unwrap());
        let c = FanartClient::new(ProviderClient::new(
            Upstream::Fanart,
            http,
            Duration::from_millis(1),
        ));
        c.set_project_key(std::env::var("ANIBEAM_FANART_KEY").ok().as_deref());
        let logos = c.logos(424_536, None).await.unwrap();
        println!("{logos:#?}");
        assert!(logos.iter().any(|l| l.lang.as_deref() == Some("en")));
    }
}
