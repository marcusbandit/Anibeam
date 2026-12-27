//! The pairing routes (#557): a device asks, reveals its nonce, and answers,
//! each request signed with its key (`server::Signed`). The rules live in
//! `pairing`; this file reads the query, keeps the person told, and holds
//! the device's answer open until the pairing ends.

use std::sync::{Arc, Weak};
use std::time::Instant;

use anibeam_host_api as wire;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{StatusCode, Uri};
use axum::response::Response;

use tokio::sync::watch;

use super::Host;
use super::pairing::{self, Refused, Side, Step};
use super::server::{DeviceOf, Limited, OffTailnet, Served, Signed, error};
use anibeam_foundation::time;

/// What a pairing request without a proof is told: pairing needs the
/// device's key, which an older Anibeam does not send.
fn unsigned() -> Response {
    error(
        StatusCode::FORBIDDEN,
        &anibeam_contract::i18n::tr("core-pair-unsigned", &[]),
    )
}

fn refused(r: Refused) -> Response {
    error(
        StatusCode::from_u16(r.status()).unwrap_or(StatusCode::BAD_REQUEST),
        &r.message(),
    )
}

fn json<T: serde::Serialize>(value: &T) -> Response {
    match serde_json::to_vec(value) {
        Ok(body) => super::server::json_body(Bytes::from(body)),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// The side a pairing request came from (#1825): off the tailnet when [`super::server::trusted`]
/// judged it so, as a device asking to pair there or one paired there.
fn side(
    limited: &Option<axum::Extension<Limited>>,
    away: &Option<axum::Extension<OffTailnet>>,
) -> Side {
    if limited.is_some() || away.is_some() {
        Side::Home
    } else {
        Side::Tailnet
    }
}

fn value(uri: &Uri, key: &str) -> Option<String> {
    wire::query_value(uri.query().unwrap_or_default(), key)
}

pub async fn start(
    State(st): State<Arc<Served>>,
    signed: Option<axum::Extension<Signed>>,
    device: Option<axum::Extension<DeviceOf>>,
    limited: Option<axum::Extension<Limited>>,
    away: Option<axum::Extension<OffTailnet>>,
    uri: Uri,
) -> Response {
    let side = side(&limited, &away);
    let Some(axum::Extension(Signed(key))) = signed else {
        return unsigned();
    };
    let Some(team) = st.live() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "core is shutting down");
    };
    let (Some(commit), Some(name)) = (value(&uri, "commit"), value(&uri, "name")) else {
        return refused(Refused::Bad);
    };
    let started = team.pairing.side(side).start(
        &key,
        &name,
        &commit,
        rand::random::<[u8; 32]>(),
        Instant::now(),
        time::now_secs(),
    );
    if let Some(old) = started.ended {
        super::pair_ended(&team, old, false);
    }
    match started.outcome {
        // A retry changes nothing: its timer is already running.
        Ok((_, started, true)) => json(&started),
        Ok((id, started, false)) => {
            // Whose device it is goes with its key once both trust it (#558).
            team.keys
                .asks(&key, device.map(|axum::Extension(DeviceOf(whose))| whose));
            // One timer per pairing that ends it when it runs out, so the
            // person's dialog closes even when the device never answers.
            let weak = Arc::downgrade(&team);
            team.services.handle.spawn(async move {
                tokio::time::sleep(pairing::LASTS).await;
                if let Some(team) = weak.upgrade()
                    && let Some(id) = team.pairing.expire(id, Instant::now())
                {
                    super::pair_ended(&team, id, false);
                }
            });
            json(&started)
        }
        Err(r) => refused(r),
    }
}

pub async fn reveal(
    State(st): State<Arc<Served>>,
    signed: Option<axum::Extension<Signed>>,
    limited: Option<axum::Extension<Limited>>,
    away: Option<axum::Extension<OffTailnet>>,
    uri: Uri,
) -> Response {
    let side = side(&limited, &away);
    let Some(axum::Extension(Signed(key))) = signed else {
        return unsigned();
    };
    let Some(team) = st.live() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "core is shutting down");
    };
    let Some(host_key) = team.keys.mine_now() else {
        return unsigned();
    };
    let Some(nonce) = value(&uri, "nonce") else {
        return refused(Refused::Bad);
    };
    match team
        .pairing
        .side(side)
        .reveal(&key, &host_key.public(), &nonce, Instant::now())
    {
        Ok((started, request, first)) => {
            if first {
                super::pair_requested(&team, request);
            }
            json(&started)
        }
        Err(r) => refused(r),
    }
}

/// A device's answer while its request is held open. Dropped with the request,
/// so a device that goes away after its Trust ends its pairing at once.
struct Held {
    team: Weak<Host>,
    side: Side,
    key: String,
    host_nonce: String,
    ends: Option<watch::Receiver<Option<bool>>>,
}

impl Drop for Held {
    fn drop(&mut self) {
        // Its own receiver first: `device_gone` counts the ones left.
        self.ends = None;
        if let Some(team) = self.team.upgrade()
            && let Some(id) = team.pairing.side(self.side).device_gone(
                &self.key,
                &self.host_nonce,
                Instant::now(),
            )
        {
            super::pair_ended(&team, id, false);
        }
    }
}

pub async fn answer(
    State(st): State<Arc<Served>>,
    signed: Option<axum::Extension<Signed>>,
    limited: Option<axum::Extension<Limited>>,
    away: Option<axum::Extension<OffTailnet>>,
    uri: Uri,
) -> Response {
    let side = side(&limited, &away);
    let Some(axum::Extension(Signed(key))) = signed else {
        return unsigned();
    };
    let Some(team) = st.live() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "core is shutting down");
    };
    let (Some(host_nonce), Some(trust)) = (value(&uri, "host_nonce"), value(&uri, "trust")) else {
        return refused(Refused::Bad);
    };
    let trust = match trust.as_str() {
        "1" => true,
        "0" => false,
        _ => return refused(Refused::Bad),
    };
    let (step, rx, until) =
        match team
            .pairing
            .side(side)
            .answer_device(&key, &host_nonce, trust, Instant::now())
        {
            Ok(answered) => answered,
            Err(r) => return refused(r),
        };
    let mut held = Held {
        team: Arc::downgrade(&team),
        side,
        key,
        host_nonce,
        ends: Some(rx),
    };
    if step != Step::Waiting {
        let settled = team.clone();
        let done = tokio::task::spawn_blocking(move || super::settle(&settled, step)).await;
        if !matches!(done, Ok(Ok(()))) {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "This computer could not keep the pairing.",
            );
        }
    }
    drop(team);
    // Held until the person here answers or the pairing runs out; the timer
    // `start` set ends it then, so this never waits past `until` for long.
    let deadline = tokio::time::Instant::from_std(until) + std::time::Duration::from_secs(2);
    let paired = loop {
        let Some(rx) = held.ends.as_mut() else {
            break false;
        };
        if let Some(paired) = *rx.borrow_and_update() {
            break paired;
        }
        match tokio::time::timeout_at(deadline, rx.changed()).await {
            Ok(Ok(())) => {}
            _ => break false,
        }
    };
    json(&wire::PairOutcome { paired })
}
