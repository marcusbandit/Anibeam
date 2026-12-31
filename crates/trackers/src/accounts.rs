//! A tracker account: the credentials the core signs in with, the row that
//! says who is signed in, and the token every tracker call carries.
//!
//! Two things shape this file. Secrets never enter the database, so an
//! account is split in half: the `tracker_accounts` row holds the public
//! side and a `secret_store` column saying which store the private side
//! landed in, and the tokens themselves live behind `Secrets`. And every
//! keyring call is synchronous underneath, so a call arm runs one on the
//! shell's calling thread while a job runs one through `spawn_blocking`;
//! `with_secrets` below is that second path, and every `async fn` here
//! goes through it.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::Trackers;
use anibeam_contract::*;
use anibeam_foundation::prefs;
use anibeam_foundation::secrets::{Secrets, StoreKind};
use anibeam_foundation::services::Services;
use anibeam_foundation::store::{Store, settings};
use anibeam_foundation::sync::recover;
use anibeam_foundation::time;
use anibeam_foundation::trust::OWNER;
use anibeam_library::cards;
use anibeam_net::HttpResponse;

/// The one url the code exchange and the refresh both post to.
pub(crate) const MAL_TOKEN_URL: &str = "https://myanimelist.net/v1/oauth2/token";

/// How long before an access token expires the refresh happens. MAL's
/// tokens last a month, so an hour is a wide margin and costs one request.
const REFRESH_WINDOW: Duration = Duration::from_secs(60 * 60);

/// The one line a user gets when the refresh did not work. Nothing the
/// core can do about it: the tokens are gone and the flow has to be run
/// again.
const MAL_EXPIRED: &str = "MAL auth expired, reconnect in Settings.";

/// What a user is told when MAL refuses a token request that carried no
/// secret. An app registered with App Type "other" is a public client and
/// signs in with the id and the PKCE verifier alone; one registered as
/// "web" is confidential and MAL will not hand it a token without its
/// secret. Nothing in the id says which kind it is, so the core tries
/// without and says this when MAL answers `invalid_client`. The words are
/// `core-trackers-mal-wants-secret` in the catalog; this is their English, which
/// the tests hold the catalog to.
#[cfg(test)]
pub(crate) const MAL_WANTS_SECRET: &str = "MyAnimeList requires this app's client secret. Add it under Accounts in Anibeam's settings, or register the app with App Type \"other\".";

// Keys and bundled credentials ----------------------------------------------

/// Where a tracker's access token lives, in the keyring's flat key space.
pub fn access_key(t: Tracker) -> String {
    access_key_for(t, OWNER)
}

pub fn refresh_key(t: Tracker) -> String {
    refresh_key_for(t, OWNER)
}

/// [`access_key`] for one profile (#632). The owner's keys are the ones every
/// build before profiles wrote, so an account connected then stays connected;
/// another person's carry their profile, so two people's tokens never share a key.
pub fn access_key_for(t: Tracker, profile: u64) -> String {
    profile_key(format!("{}.access_token", t.as_str()), profile)
}

pub fn refresh_key_for(t: Tracker, profile: u64) -> String {
    profile_key(format!("{}.refresh_token", t.as_str()), profile)
}

fn profile_key(key: String, profile: u64) -> String {
    if profile == OWNER {
        key
    } else {
        format!("{key}.profile{profile}")
    }
}

pub fn secret_key(t: Tracker) -> String {
    format!("{}.client_secret", t.as_str())
}

/// The client id compiled into this build, if there was one to compile in.
/// Set at build time the way Electron's Vite env was, so a packaged
/// Anibeam signs in with the project's own app registration and nobody has
/// to make one; a build without them still works, the user just pastes
/// their own in the Trackers tab. An id set to nothing is no id.
pub fn bundled_client_id(t: Tracker) -> Option<&'static str> {
    match t {
        Tracker::Anilist => option_env!("ANIBEAM_ANILIST_CLIENT_ID"),
        Tracker::Mal => option_env!("ANIBEAM_MAL_CLIENT_ID"),
    }
    .filter(|id| !id.is_empty())
}

/// The same for the client secret, which only a MAL app registered as "web"
/// has. Optional even there: most builds carry an "other" app and no secret.
pub fn bundled_client_secret(t: Tracker) -> Option<&'static str> {
    match t {
        Tracker::Anilist => None,
        Tracker::Mal => option_env!("ANIBEAM_MAL_CLIENT_SECRET"),
    }
    .filter(|secret| !secret.is_empty())
}

// The row --------------------------------------------------------------------

/// The public half of an account, straight off `tracker_accounts`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub user_id: Option<u64>,
    pub username: Option<String>,
    pub client_id: Option<String>,
    pub expires_at: Option<SystemTime>,
    pub connected_at: Option<SystemTime>,
    pub synced_at: Option<SystemTime>,
    pub progress_fetched_at: Option<SystemTime>,
    /// Which store the last write of this tracker's secrets landed in, so
    /// the read after it goes straight to the right one.
    pub secret_store: Option<StoreKind>,
}

impl Row {
    /// The stored client id, treating an empty string as none: a row can
    /// exist with nothing in the column, and "" is not a credential.
    fn stored_client_id(&self) -> Option<String> {
        self.client_id.clone().filter(|id| !id.is_empty())
    }
}

pub fn load_row(conn: &Connection, t: Tracker) -> Result<Option<Row>, CoreError> {
    load_row_for(conn, t, OWNER)
}

/// [`load_row`] for one profile's account (#632).
pub fn load_row_for(conn: &Connection, t: Tracker, profile: u64) -> Result<Option<Row>, CoreError> {
    let row = conn
        .query_row(
            "SELECT user_id, username, client_id, expires_at, connected_at, synced_at, progress_fetched_at, secret_store
             FROM tracker_accounts WHERE tracker = ?1 AND profile_id = ?2",
            params![t.as_str(), profile as i64],
            |r| {
                Ok(Row {
                    user_id: r.get::<_, Option<i64>>(0)?.map(|id| id as u64),
                    username: r.get(1)?,
                    client_id: r.get(2)?,
                    expires_at: time::opt_from_secs(r.get(3)?),
                    connected_at: time::opt_from_secs(r.get(4)?),
                    synced_at: time::opt_from_secs(r.get(5)?),
                    progress_fetched_at: time::opt_from_secs(r.get(6)?),
                    secret_store: r.get::<_, Option<String>>(7)?.as_deref().and_then(StoreKind::from_column),
                })
            },
        )
        .optional()?;
    Ok(row)
}

/// The row of a connected account, or None. The row survives a disconnect
/// with its credentials, so what says an account is connected is the
/// instant it connected.
pub(crate) fn connected(conn: &Connection, t: Tracker) -> Result<Option<Row>, CoreError> {
    connected_for(conn, t, OWNER)
}

/// [`connected`] for one profile's account.
pub fn connected_for(
    conn: &Connection,
    t: Tracker,
    profile: u64,
) -> Result<Option<Row>, CoreError> {
    Ok(load_row_for(conn, t, profile)?.filter(|row| row.connected_at.is_some()))
}

/// [`connected_for`] from inside a job.
pub(crate) async fn connected_async(
    services: &Services,
    t: Tracker,
    profile: u64,
) -> Result<Option<Row>, CoreError> {
    services
        .store
        .write_async(move |c| connected_for(c, t, profile))
        .await
}

// What the shell is told -----------------------------------------------------

/// Both accounts and which of them is the main one. Reads the keyring for
/// the client secrets, so this belongs on a calling thread; a job asks
/// through `state_async`.
pub fn state(services: &Services) -> Result<TrackerState, CoreError> {
    state_for(services, OWNER)
}

/// [`state`] as one profile sees it (#632): their own accounts, beside the
/// app's credentials and main tracker, which are this computer's.
pub fn state_for(services: &Services, profile: u64) -> Result<TrackerState, CoreError> {
    let (main, anilist, mal, retired) = services.store.read(|c| {
        Ok((
            prefs::load_main_tracker(c)?,
            load_row_for(c, Tracker::Anilist, profile)?,
            load_row_for(c, Tracker::Mal, profile)?,
            retired_secrets(c)?.keys,
        ))
    })?;
    Ok(TrackerState {
        main,
        anilist: account(services, Tracker::Anilist, anilist, &retired),
        mal: account(services, Tracker::Mal, mal, &retired),
    })
}

/// `state` from inside a job. The keyring is synchronous underneath, so it
/// runs on the blocking pool rather than on a tokio worker.
pub async fn state_async(services: &Arc<Services>) -> Result<TrackerState, CoreError> {
    through_services(services, state).await
}

fn account(
    services: &Services,
    t: Tracker,
    row: Option<Row>,
    retired: &[String],
) -> TrackerAccount {
    let row = row.unwrap_or_default();
    let bundled_id = bundled_client_id(t);
    let bundled_secret = bundled_client_secret(t);
    TrackerAccount {
        // The row survives a disconnect with its credentials, so what says
        // an account is connected is the instant it connected.
        connected: row.connected_at.is_some(),
        username: row.username.clone(),
        user_id: row.user_id,
        expires_at: row.expires_at,
        last_sync: row.synced_at,
        client_id: row
            .stored_client_id()
            .or_else(|| bundled_id.map(str::to_string))
            .unwrap_or_default(),
        has_client_secret: has_secret(services, &secret_key(t), retired)
            || bundled_secret.is_some(),
        // Whether this build can sign in with nothing pasted at all. The id
        // is enough for both: AniList's implicit grant has no secret, and a
        // MAL app is a public client unless it was registered as "web", in
        // which case the bundled secret rides along when there is one.
        bundled_credentials: bundled_id.is_some(),
    }
}

/// What a flow actually signs in with: the pasted credentials if there are
/// any, the bundled ones otherwise. Fails on its own preconditions, so a
/// connect with nothing to connect with never becomes a job. A missing
/// secret is not one of them: MAL decides whether it wanted one, and
/// `token_failure` turns its answer into something a user can act on.
pub fn effective_credentials(
    services: &Services,
    t: Tracker,
) -> Result<(String, Option<String>), CoreError> {
    let row = services.store.read(|c| load_row(c, t))?.unwrap_or_default();
    let client_id = row
        .stored_client_id()
        .or_else(|| bundled_client_id(t).map(str::to_string))
        .ok_or_else(|| {
            CoreError::invalid(
                "client_id",
                anibeam_contract::i18n::tr(
                    "core-trackers-no-client-id",
                    &[("tracker", t.label().into())],
                ),
            )
        })?;
    let stored_secret = read_secret(
        &services.store,
        services.secrets(),
        &secret_key(t),
        row.secret_store,
    )?;
    let client_secret = pick_secret(
        &client_id,
        stored_secret,
        bundled_client_id(t),
        bundled_client_secret(t),
    );
    Ok((client_id, client_secret))
}

/// The secret a flow sends with `client_id`. A pasted secret always: the
/// user put it there for the id they use. The bundled one only when the id
/// is the bundled id as well, since a secret belongs to one app, and the
/// project's secret sent with a user's own id is a guaranteed refusal.
fn pick_secret(
    client_id: &str,
    stored: Option<String>,
    bundled_id: Option<&str>,
    bundled_secret: Option<&str>,
) -> Option<String> {
    stored.or_else(|| {
        bundled_secret
            .filter(|_| bundled_id == Some(client_id))
            .map(str::to_string)
    })
}

/// The app a profile's tokens were issued to, for refreshing them (#632).
/// The owner's are [`effective_credentials`]. Another person's tokens came
/// from the app their own device signed in with, whose id their row keeps:
/// the owner's pasted secret goes along only when that id is the owner's
/// own, and the bundled secret only with the bundled id, since a secret
/// sent with another app's id is a refusal.
pub fn credentials_for(
    services: &Services,
    t: Tracker,
    profile: u64,
) -> Result<(String, Option<String>), CoreError> {
    let owner = effective_credentials(services, t);
    if profile == OWNER {
        return owner;
    }
    let row = services
        .store
        .read(|c| load_row_for(c, t, profile))?
        .unwrap_or_default();
    let Some(client_id) = row.stored_client_id() else {
        return owner;
    };
    let stored = match owner {
        Ok((owner_id, secret)) if owner_id == client_id => secret,
        _ => None,
    };
    let secret = pick_secret(
        &client_id,
        stored,
        bundled_client_id(t),
        bundled_client_secret(t),
    );
    Ok((client_id, secret))
}

// The calls ------------------------------------------------------------------

/// The Trackers tab's Save. The id is stored, but for the one case
/// [`set_credentials_against`] names. The secret has three answers: absent keeps whatever is
/// already stored, so a user re-saving an id does not have to paste the
/// secret again; empty (or only whitespace) removes the stored one, which
/// is the only way to take back a secret pasted for an app that turned out
/// to need none; anything else is stored.
pub fn set_credentials(
    services: &Services,
    t: Tracker,
    client_id: &str,
    client_secret: Option<&str>,
) -> Result<Reply, CoreError> {
    set_credentials_against(services, t, client_id, client_secret, bundled_client_id(t))
}

/// [`set_credentials`] with the build's own id passed in, so a test can name
/// one. The Trackers tab sends that id back when the user never pasted one,
/// and stored it would outrank the id of every later build (#1408), so a
/// signed-out account with no secret beside it stores none. A signed-in
/// account keeps it, since only the app its tokens came from refreshes them,
/// and so does a pasted secret, which belongs to one app.
pub fn set_credentials_against(
    services: &Services,
    t: Tracker,
    client_id: &str,
    client_secret: Option<&str>,
    bundled_id: Option<&str>,
) -> Result<Reply, CoreError> {
    let client_id = client_id.trim().to_string();
    let store = match client_secret.map(str::trim) {
        Some("") => {
            delete_secret(&services.store, services.secrets(), &secret_key(t))?;
            None
        }
        Some(secret) => Some(write_secret(
            &services.store,
            services.secrets(),
            &secret_key(t),
            secret,
        )?),
        None => None,
    };
    let droppable = bundled_id == Some(client_id.as_str()) && holds_no_secret(services, t)?;
    services.store.tx(move |tx| {
        let signed_in = connected(tx, t)?.is_some();
        let client_id = (signed_in || !droppable).then_some(client_id);
        tx.execute(
            "INSERT INTO tracker_accounts (profile_id, tracker, client_id) VALUES (?3, ?1, ?2)
             ON CONFLICT(profile_id, tracker) DO UPDATE SET client_id = excluded.client_id",
            params![t.as_str(), client_id, OWNER as i64],
        )?;
        // Only when a secret was actually written: the column is the one
        // record of where this tracker's secrets are, and a save that
        // wrote none must not claim to have moved them.
        if let Some(store) = store {
            tx.execute(
                "UPDATE tracker_accounts SET secret_store = ?2 WHERE tracker = ?1 AND profile_id = ?3",
                params![t.as_str(), store.as_str(), OWNER as i64],
            )?;
        }
        Ok(())
    })?;
    emit_trackers_changed(services)?;
    Ok(Reply::Ok)
}

/// Signs out. The credentials survive by decision: a user who disconnects
/// to fix a bad token should not have to paste their client id back in.
/// What goes is the account, the progress cache and the tokens.
pub fn disconnect(services: &Services, t: Tracker) -> Result<Reply, CoreError> {
    disconnect_for(services, t, OWNER)
}

/// [`disconnect`] for one profile's account (#632). Another person's
/// signing out is theirs alone: the owner's shell hears nothing of it.
pub fn disconnect_for(services: &Services, t: Tracker, profile: u64) -> Result<Reply, CoreError> {
    services.store.tx(move |tx| {
        sign_out(tx, t, profile)?;
        // Signed out on purpose, so nothing asks them to sign in again.
        if t == Tracker::Mal && profile == OWNER {
            settings::remove(tx, settings::MAL_SIGN_IN_AGAIN)?;
        }
        Ok(())
    })?;
    // Both are attempted whatever the first one says: a token left behind
    // is a token that would be used again.
    let delete = |key: String| delete_secret(&services.store, services.secrets(), &key);
    let access = delete(access_key_for(t, profile));
    let refresh = delete(refresh_key_for(t, profile));
    access.and(refresh)?;
    if profile != OWNER {
        return Ok(Reply::Ok);
    }
    emit_trackers_changed(services)?;
    // Every card whose match carries this tracker's id loses the numbers
    // that came off it.
    emit_series_changed(services, Some(t), format!("{} disconnected", t.label()))?;
    Ok(Reply::Ok)
}

/// One profile's account and progress cache off its row; the credentials stay.
fn sign_out(conn: &Connection, t: Tracker, profile: u64) -> Result<(), CoreError> {
    conn.execute(
        "UPDATE tracker_accounts SET user_id = NULL, username = NULL, expires_at = NULL, connected_at = NULL,
                synced_at = NULL, progress_fetched_at = NULL
         WHERE tracker = ?1 AND profile_id = ?2",
        params![t.as_str(), profile as i64],
    )?;
    conn.execute(
        "DELETE FROM tracker_entries WHERE tracker = ?1 AND profile_id = ?2",
        params![t.as_str(), profile as i64],
    )?;
    Ok(())
}

/// Which tracker answers first. Every matched series can change what it
/// shows, since the numbers now come off the other account.
pub fn set_main(services: &Services, t: Tracker) -> Result<Reply, CoreError> {
    services
        .store
        .write(move |c| prefs::save_main_tracker(c, t))?;
    emit_trackers_changed(services)?;
    emit_series_changed(services, None, format!("main tracker is {}", t.label()))?;
    Ok(Reply::Ok)
}

// The token ------------------------------------------------------------------

/// The token every tracker call carries, or `None` when there is nothing
/// to carry: not connected, or a MAL session whose refresh has failed. The
/// caller turns that `None` into the refusal the shell sees.
///
/// Async because a job is the only caller: the keyring reads and writes go
/// through the blocking pool.
pub async fn access_token(trackers: &Trackers, t: Tracker) -> Result<Option<String>, CoreError> {
    access_token_for(trackers, t, OWNER).await
}

/// [`access_token`] for one profile's account (#632).
pub async fn access_token_for(
    trackers: &Trackers,
    t: Tracker,
    profile: u64,
) -> Result<Option<String>, CoreError> {
    let row = trackers
        .services
        .store
        .write_async(move |c| load_row_for(c, t, profile))
        .await?
        .unwrap_or_default();
    let hint = row.secret_store;
    let token = read_secret_async(&trackers.services, access_key_for(t, profile), hint).await?;
    let Some(token) = token else { return Ok(None) };
    // AniList's implicit-grant tokens cannot be refreshed at all; they are
    // good for a year and the flow is run again after that.
    if t != Tracker::Mal || !due_for_refresh(row.expires_at, time::now()) {
        return Ok(Some(token));
    }
    let refresh = read_secret_async(&trackers.services, refresh_key_for(t, profile), hint).await?;
    let Some(refresh) = refresh else {
        return Ok(Some(token));
    };
    match refresh_mal(trackers, &refresh, profile).await {
        Ok(fresh) => Ok(Some(fresh)),
        // Only a refusal is a sign-in that has lapsed. MAL being out of reach
        // is a failure like any other, and signing in again would not help.
        Err(e) if !refused(&e) => Err(e),
        Err(e) => {
            tracing::debug!("the MAL refresh failed: {e}");
            // Another person's lapsed sign-in is theirs to redo on their
            // own device: the owner's log has nothing to act on.
            if profile != OWNER {
                return Ok(None);
            }
            trackers.services.bus.say(
                Level::Warn,
                Stage::Trackers,
                anibeam_contract::words!("core-trackers-mal-reconnect"),
                MAL_EXPIRED,
                EventBody::Notice,
            );
            Ok(None)
        }
    }
}

/// [`access_token`] for a call that cannot go on without one: no token is
/// the tracker's failure, in the words a person reads.
pub(crate) async fn token(trackers: &Trackers, t: Tracker) -> Result<String, CoreError> {
    token_for(trackers, t, OWNER).await
}

/// [`token`] for one profile's account.
pub(crate) async fn token_for(
    trackers: &Trackers,
    t: Tracker,
    profile: u64,
) -> Result<String, CoreError> {
    access_token_for(trackers, t, profile)
        .await?
        .ok_or_else(|| tracker_error(t, crate::no_token()))
}

/// Whether a token is close enough to its expiry to be worth replacing.
/// An unknown expiry is left alone: a token that still works is worth more
/// than a refresh nothing asked for.
fn due_for_refresh(expires_at: Option<SystemTime>, now: SystemTime) -> bool {
    expires_at.is_some_and(|at| at <= now + REFRESH_WINDOW)
}

/// Whether MAL itself turned a refresh down.
fn refused(e: &CoreError) -> bool {
    matches!(
        e,
        CoreError::Provider {
            status: Some(400 | 401),
            ..
        }
    )
}

/// The refresh grant. MAL hands back a whole new pair, so both tokens and
/// the new expiry are stored before the caller sees the access token.
async fn refresh_mal(
    trackers: &Trackers,
    refresh: &str,
    profile: u64,
) -> Result<String, CoreError> {
    let (client_id, client_secret) = through_services(&trackers.services, move |s| {
        credentials_for(s, Tracker::Mal, profile)
    })
    .await?;
    let form = token_form(
        &client_id,
        client_secret.as_deref(),
        [("grant_type", "refresh_token"), ("refresh_token", refresh)],
    );
    let response = trackers.net.mal.post_form(MAL_TOKEN_URL, form).await?;
    if !response.is_success() {
        return Err(token_failure(&response, client_secret.is_some()));
    }
    let tokens = parse_tokens(&response.body, time::now())?;
    let store = save_tokens(&trackers.services, Tracker::Mal, profile, &tokens).await?;
    let expires_at = time::opt_to_secs(tokens.expires_at);
    trackers
        .services
        .store
        .write_async(move |c| {
            c.execute(
                "UPDATE tracker_accounts SET expires_at = ?2, secret_store = ?3 WHERE tracker = ?1 AND profile_id = ?4",
                params![Tracker::Mal.as_str(), expires_at, store.as_str(), profile as i64],
            )?;
            Ok(())
        })
        .await?;
    Ok(tokens.access_token)
}

// Tokens ---------------------------------------------------------------------

/// The form both MAL token requests post: the client id, the secret only
/// when there is one, then the grant's own fields. The field is left out
/// entirely rather than sent empty, because a public client has no secret
/// at all and an empty one reads to MAL as a wrong one.
pub(crate) fn token_form<'a>(
    client_id: &str,
    client_secret: Option<&str>,
    grant: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Vec<(String, String)> {
    let mut form = vec![("client_id".to_string(), client_id.to_string())];
    if let Some(secret) = client_secret {
        form.push(("client_secret".to_string(), secret.to_string()));
    }
    form.extend(
        grant
            .into_iter()
            .map(|(name, value)| (name.to_string(), value.to_string())),
    );
    form
}

/// A token request MAL refused. `invalid_client` with no secret sent is
/// the one refusal a user can fix, so it becomes `MAL_WANTS_SECRET`; every
/// other answer is passed on as MAL gave it.
pub(crate) fn token_failure(response: &HttpResponse, sent_secret: bool) -> CoreError {
    let error = serde_json::from_slice::<serde_json::Value>(&response.body)
        .ok()
        .and_then(|v| v["error"].as_str().map(str::to_string));
    let message = if !sent_secret && error.as_deref() == Some("invalid_client") {
        anibeam_contract::i18n::tr("core-trackers-mal-wants-secret", &[])
    } else {
        response.text()
    };
    CoreError::provider(Provider::Mal, Some(u32::from(response.status)), message)
}

/// What a token endpoint hands back. AniList's implicit grant fills the
/// same shape from the callback's query.
pub(crate) struct Tokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Option<SystemTime>,
}

/// A token reply. `expires_in` is seconds from now, so it is turned into
/// the instant the row stores while the reply is still fresh.
pub(crate) fn parse_tokens(body: &[u8], now: SystemTime) -> Result<Tokens, CoreError> {
    let value: serde_json::Value = serde_json::from_slice(body).map_err(|e| {
        tracker_error(
            Tracker::Mal,
            anibeam_contract::i18n::tr(
                "core-trackers-token-reply-unreadable",
                &[("error", e.to_string().into())],
            ),
        )
    })?;
    let access_token = value["access_token"]
        .as_str()
        .filter(|t| !t.is_empty())
        .ok_or_else(|| {
            tracker_error(
                Tracker::Mal,
                anibeam_contract::i18n::tr("core-trackers-token-reply-no-token", &[]),
            )
        })?
        .to_string();
    Ok(Tokens {
        access_token,
        refresh_token: value["refresh_token"]
            .as_str()
            .filter(|t| !t.is_empty())
            .map(str::to_string),
        expires_at: value["expires_in"]
            .as_u64()
            .map(|seconds| now + Duration::from_secs(seconds)),
    })
}

/// Both tokens into the keyring, and where the access token landed, which
/// is what the row's `secret_store` records.
pub(crate) async fn save_tokens(
    services: &Services,
    t: Tracker,
    profile: u64,
    tokens: &Tokens,
) -> Result<StoreKind, CoreError> {
    let access = tokens.access_token.clone();
    let store = write_secret_async(services, access_key_for(t, profile), access).await?;
    match tokens.refresh_token.clone() {
        Some(refresh) => {
            write_secret_async(services, refresh_key_for(t, profile), refresh).await?;
        }
        // A flow with no refresh token must not leave the last one behind:
        // it belongs to a session that is over.
        None => {
            let store = services.store.clone();
            let key = refresh_key_for(t, profile);
            with_secrets(services, move |s| delete_secret(&store, s, &key)).await?;
        }
    }
    Ok(store)
}

/// The row a finished flow leaves: who signed in, with which id, until
/// when, and where their tokens went.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn save_connection(
    services: &Services,
    t: Tracker,
    profile: u64,
    user_id: Option<u64>,
    username: &str,
    client_id: &str,
    expires_at: Option<SystemTime>,
    store: StoreKind,
) -> Result<(), CoreError> {
    let username = username.to_string();
    let client_id = client_id.to_string();
    let user_id = user_id.map(|id| id as i64);
    let expires_at = time::opt_to_secs(expires_at);
    let connected_at = time::now_secs();
    services.store
        .tx_async(move |tx| {
            tx.execute(
                "INSERT INTO tracker_accounts (profile_id, tracker, user_id, username, client_id, expires_at, connected_at, secret_store)
                 VALUES (?8, ?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(profile_id, tracker) DO UPDATE SET user_id = excluded.user_id, username = excluded.username,
                        client_id = excluded.client_id, expires_at = excluded.expires_at,
                        connected_at = excluded.connected_at, secret_store = excluded.secret_store",
                params![t.as_str(), user_id, username, client_id, expires_at, connected_at, store.as_str(), profile as i64],
            )?;
            if t == Tracker::Mal && profile == OWNER {
                settings::remove(tx, settings::MAL_SIGN_IN_AGAIN)?;
            }
            Ok(())
        })
        .await
}

// The app id 2.5.0 shipped with ---------------------------------------------

/// The SHA-256 of the MyAnimeList client id 2.5.0 was built with. MAL refuses
/// that id, and a row that kept it goes on using it over the one this build
/// carries. The id itself stays out of the source by the owner's decision.
const RETIRED_MAL_ID_SHA256: &str =
    "899c8ea931a51ec94ded7759528dd1fd4b99daaf60b0810d620ec7499c57d2c7";

/// The account the notice asks the owner to sign in to again
/// ([`settings::MAL_SIGN_IN_AGAIN`]).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct SignInAgain {
    /// Whose list it was, so a mark made meanwhile is kept for it (`owed`).
    pub user: Option<u64>,
}

/// The secrets the keyring may still hold for the retired app
/// ([`settings::MAL_RETIRED_SECRETS`]).
#[derive(Debug, Default, Serialize, Deserialize)]
struct RetiredSecrets {
    keys: Vec<String>,
    /// The keyring took a secret of this build's and then kept some of these,
    /// so secrets there are not a sign of an older build.
    own_write: bool,
}

/// Resets the owner's MAL account when it still uses 2.5.0's app id (#1416),
/// and says whether it did. Never asks the keyring, so launch runs it
/// before anything can sign in or refresh; [`forget_retired_secrets`] is the
/// keyring's half. A build carrying that same id leaves the account be.
pub fn retire_mal_app(trackers: &Trackers) -> Result<bool, CoreError> {
    let services = &trackers.services;
    if let Some(id_sha256) = trackers.retired_mal_sha256.get() {
        return retire_mal_app_matching(services, id_sha256);
    }
    if bundled_client_id(Tracker::Mal).is_some_and(|id| sha256(id) == RETIRED_MAL_ID_SHA256) {
        return Ok(false);
    }
    retire_mal_app_matching(services, RETIRED_MAL_ID_SHA256)
}

/// [`retire_mal_app`] for the id with this SHA-256, so a test can name one.
///
/// Only the owner's row is reset: another person's holds the app their own
/// device signed in with, and that device retires it. The three secrets are
/// listed and their copies in the file deleted first. From then on the
/// keyring alone can hold a retired one, and nothing reads a listed secret
/// there, whenever the keyring lets go of it.
///
/// The row and the settings are in two databases, which a power cut can part.
/// The row changes last, so a launch cut short leaves one that still matches
/// and the next launch does it all again.
pub fn retire_mal_app_matching(services: &Services, id_sha256: &str) -> Result<bool, CoreError> {
    let t = Tracker::Mal;
    let Some(row) = services.store.read(|c| load_row(c, t))? else {
        return Ok(false);
    };
    if row
        .stored_client_id()
        .is_none_or(|id| sha256(&id) != id_sha256)
    {
        settle_an_older_build(services, &row)?;
        return Ok(false);
    }
    let keys = [access_key(t), refresh_key(t), secret_key(t)];
    let listed = RetiredSecrets {
        keys: keys.to_vec(),
        own_write: false,
    };
    let user = row.user_id;
    // Someone who never signed in has nothing to do again.
    let connected = row.connected_at.is_some();
    services.store.tx(move |tx| {
        if connected {
            settings::set(tx, settings::MAL_SIGN_IN_AGAIN, &SignInAgain { user })?;
        }
        settings::set(tx, settings::MAL_RETIRED_SECRETS, &listed)
    })?;
    services.store.checkpoint();
    for key in &keys {
        // A file nobody can read holds nothing that could be used.
        if let Err(e) = services.secrets.delete_from(key, StoreKind::File)
            && in_file(services, key)
        {
            return Err(e);
        }
    }
    services.store.tx(move |tx| {
        sign_out(tx, t, OWNER)?;
        tx.execute(
            "UPDATE tracker_accounts SET client_id = NULL, secret_store = NULL
             WHERE tracker = ?1 AND profile_id = ?2",
            params![t.as_str(), OWNER as i64],
        )?;
        Ok(())
    })?;
    Ok(true)
}

/// Takes in what an older build did on the same library since the account was
/// retired: it knows neither the notice nor the list. A connected account has
/// nothing left to ask for. And a first write of this build's that the keyring
/// takes empties the list or says so on it, so any other list beside a row
/// whose secrets are in the keyring means an older build put them there.
fn settle_an_older_build(services: &Services, row: &Row) -> Result<(), CoreError> {
    let _writes = recover(&SECRET_WRITES);
    let connected = row.connected_at.is_some();
    let (noticed, listed) = services.store.read(|c| {
        let noticed = settings::get::<SignInAgain>(c, settings::MAL_SIGN_IN_AGAIN)?;
        Ok((noticed.is_some(), retired_secrets(c)?))
    })?;
    if connected && noticed {
        services
            .store
            .write(|c| settings::remove(c, settings::MAL_SIGN_IN_AGAIN))?;
    }
    if row.secret_store != Some(StoreKind::Keyring) || listed.own_write {
        return Ok(());
    }
    // A secret with a copy in the file was not written by that build, whose
    // write would have cleared it, and tokens come with a sign-in only.
    let secret = secret_key(Tracker::Mal);
    let mut theirs = listed.keys;
    theirs.retain(|key| (connected || *key == secret) && !in_file(services, key));
    unlist(&services.store, theirs, false)
}

/// What the shell hears once [`retire_mal_app`] has signed the account out.
pub fn say_mal_retired(services: &Services) -> Result<(), CoreError> {
    let t = Tracker::Mal;
    // One that never signed in has lost nothing worth a line.
    if services.store.read(sign_in_again)?.is_some() {
        services.bus.say(
            Level::Info,
            Stage::Trackers,
            anibeam_contract::words!("core-trackers-mal-sign-in-again"),
            "signed out of MyAnimeList: it no longer accepts the app id 2.5.0 used",
            EventBody::Notice,
        );
    }
    emit_trackers_changed(services)?;
    emit_series_changed(services, Some(t), format!("{} signed out", t.label()))
}

fn sha256(id: &str) -> String {
    Sha256::digest(id.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `GetTrackerNotice`: the line asking the owner to sign in again, while it
/// is owed. Reading it leaves it owed, so one nobody saw comes back with the
/// next launch. An import can connect the account without a sign-in, and
/// then there is nothing left to ask for.
pub fn notice(services: &Services) -> Result<Reply, CoreError> {
    let owed = services.store.read(sign_in_again)?;
    Ok(Reply::TrackerNotice {
        message: owed.map(|_| anibeam_contract::i18n::tr("core-trackers-mal-sign-in-again", &[])),
    })
}

/// The owner's MAL account waiting to be signed in to again, while the notice
/// about it stands.
pub(crate) fn sign_in_again(c: &Connection) -> Result<Option<SignInAgain>, CoreError> {
    if connected(c, Tracker::Mal)?.is_some() {
        return Ok(None);
    }
    settings::get(c, settings::MAL_SIGN_IN_AGAIN)
}

/// `DismissTrackerNotice`: the user closed it.
pub fn dismiss_notice(services: &Services) -> Result<Reply, CoreError> {
    services
        .store
        .write(|c| settings::remove(c, settings::MAL_SIGN_IN_AGAIN))?;
    Ok(Reply::Ok)
}

fn retired_secrets(c: &Connection) -> Result<RetiredSecrets, CoreError> {
    settings::get_or_default(c, settings::MAL_RETIRED_SECRETS)
}

/// Takes `gone` off the list. `own_write` marks what is left as standing
/// beside a write of this build's that the keyring took.
fn unlist(store: &Store, gone: Vec<String>, own_write: bool) -> Result<(), CoreError> {
    if gone.is_empty() && !own_write {
        return Ok(());
    }
    store.tx(move |tx| {
        let mut left = retired_secrets(tx)?;
        left.keys.retain(|key| !gone.contains(key));
        left.own_write |= own_write;
        if left.keys.is_empty() {
            settings::remove(tx, settings::MAL_RETIRED_SECRETS)
        } else {
            settings::set(tx, settings::MAL_RETIRED_SECRETS, &left)
        }
    })
}

/// Held over a write of an account's secret and over the deletes of
/// [`forget_retired_secrets`], each with its change to the retired list, so
/// a delete never lands on a value written since the list was read.
static SECRET_WRITES: Mutex<()> = Mutex::new(());

/// Deletes the keyring's copies of what [`retire_mal_app`] listed. One leaves
/// the list when the keyring has let go of it; with the keyring locked or
/// missing it stays for the next launch.
pub fn forget_retired_secrets(services: &Services) -> Result<(), CoreError> {
    let _writes = recover(&SECRET_WRITES);
    let listed = services.store.read(retired_secrets)?.keys;
    let gone = forget_in_keyring(services.secrets(), listed);
    unlist(&services.store, gone, false)
}

/// The keys of `listed` the keyring no longer holds. The first refusal is the
/// last time it is asked, so a locked one wants unlocking once rather than
/// three times.
fn forget_in_keyring(secrets: &Secrets, listed: Vec<String>) -> Vec<String> {
    let deleted = |key: &String| match secrets.delete_from(key, StoreKind::Keyring) {
        Ok(deleted) => deleted,
        Err(e) => {
            tracing::debug!("{key} of the retired MyAnimeList app stays for now: {e}");
            false
        }
    };
    listed.into_iter().take_while(deleted).collect()
}

/// An account's secret, or none while it is listed and only the keyring has
/// it, since that copy was the retired app's. Every read of one goes through
/// here.
pub fn read_secret(
    store: &Store,
    secrets: &Secrets,
    key: &str,
    hint: Option<StoreKind>,
) -> Result<Option<String>, CoreError> {
    if store.read(retired_secrets)?.keys.iter().any(|k| k == key) {
        return secrets.get_from(key, StoreKind::File);
    }
    Ok(secrets.get(key, hint)?.map(|(value, _)| value))
}

/// Writes an account's secret and says where it went. In the file it is
/// beside a retired copy the keyring may still hold, so the key stays listed.
/// A keyring that takes it has written over that copy, and lets go of the
/// other listed ones at once ([`settle_an_older_build`] counts on it).
pub fn write_secret(
    store: &Store,
    secrets: &Secrets,
    key: &str,
    value: &str,
) -> Result<StoreKind, CoreError> {
    let _writes = recover(&SECRET_WRITES);
    let kind = secrets.set(key, value)?;
    if kind == StoreKind::Keyring {
        let mut others = store.read(retired_secrets)?.keys;
        if !others.is_empty() {
            // This one first: until it is off the list, a read misses it.
            unlist(store, vec![key.to_string()], true)?;
            others.retain(|k| k != key);
            unlist(store, forget_in_keyring(secrets, others), true)?;
        }
    }
    Ok(kind)
}

/// Deletes an account's secret. The keyring's copy of a listed one is the
/// retired app's, which nothing reads and [`forget_retired_secrets`] deletes,
/// so a keyring that refuses is no failure here.
fn delete_secret(store: &Store, secrets: &Secrets, key: &str) -> Result<(), CoreError> {
    let _writes = recover(&SECRET_WRITES);
    if store.read(retired_secrets)?.keys.iter().any(|k| k == key) {
        return secrets.delete_from(key, StoreKind::File).map(|_| ());
    }
    secrets.delete(key)
}

fn has_secret(services: &Services, key: &str, retired: &[String]) -> bool {
    if retired.iter().any(|k| k == key) {
        return in_file(services, key);
    }
    services.secrets().has(key)
}

/// Whether the user has no secret pasted for `t`. A keyring that cannot be
/// read may hold one, and so may one this session has no way to, when the row
/// says that is where this tracker's secrets are.
fn holds_no_secret(services: &Services, t: Tracker) -> Result<bool, CoreError> {
    let key = secret_key(t);
    let (row, retired) = services.store.read(|c| {
        Ok((
            load_row(c, t)?.unwrap_or_default(),
            retired_secrets(c)?.keys,
        ))
    })?;
    if retired.contains(&key) {
        return Ok(!in_file(services, &key));
    }
    let secrets = services.secrets();
    let out_of_reach =
        row.secret_store == Some(StoreKind::Keyring) && secrets.keyring_unavailable() == Some(true);
    Ok(!out_of_reach
        && !secrets.has(&key)
        && matches!(secrets.get_from(&key, StoreKind::Keyring), Ok(None)))
}

/// Whether the file holds `key`, asked without opening the keyring.
fn in_file(services: &Services, key: &str) -> bool {
    matches!(services.secrets.get_from(key, StoreKind::File), Ok(Some(_)))
}

/// [`read_secret`] from inside a job.
pub async fn read_secret_async(
    services: &Services,
    key: String,
    hint: Option<StoreKind>,
) -> Result<Option<String>, CoreError> {
    let store = services.store.clone();
    with_secrets(services, move |s| read_secret(&store, s, &key, hint)).await
}

/// [`write_secret`] from inside a job.
pub async fn write_secret_async(
    services: &Services,
    key: String,
    value: String,
) -> Result<StoreKind, CoreError> {
    let store = services.store.clone();
    with_secrets(services, move |s| write_secret(&store, s, &key, &value)).await
}

// Shared helpers -------------------------------------------------------------

/// Every keyring call a job makes goes through here: the Secret Service is
/// synchronous zbus underneath, so a tokio worker must never block on it.
/// The facade is taken off the field rather than through `Services::secrets`,
/// which would run the D-Bus probe on the calling task; whoever started
/// the job has already been through the accessor.
pub async fn with_secrets<T, F>(services: &Services, f: F) -> Result<T, CoreError>
where
    T: Send + 'static,
    F: FnOnce(&Secrets) -> Result<T, CoreError> + Send + 'static,
{
    let secrets = services.secrets.clone();
    joined(services.handle.spawn_blocking(move || f(&secrets)).await)?
}

/// A call that goes through the `Services` accessor, from inside a job: on
/// the blocking pool, as a calling thread would make it. Unlike
/// [`with_secrets`] it may run the accessor's D-Bus probe, which is what the
/// state and the credentials want; a bare keyring read uses
/// `with_secrets`.
async fn through_services<T, F>(services: &Arc<Services>, f: F) -> Result<T, CoreError>
where
    T: Send + 'static,
    F: FnOnce(&Services) -> Result<T, CoreError> + Send + 'static,
{
    let owner = services.clone();
    joined(services.handle.spawn_blocking(move || f(&owner)).await)?
}

/// A blocking task that was cancelled or panicked, reported rather than
/// unwrapped: nothing exported panics on anything.
fn joined<T>(joined: Result<T, tokio::task::JoinError>) -> Result<T, CoreError> {
    joined.map_err(|e| CoreError::internal(format!("keyring task: {e}")))
}

/// A tracker's own failure, carrying the provider it belongs to.
pub(crate) fn tracker_error(t: Tracker, message: impl Into<String>) -> CoreError {
    CoreError::provider(
        match t {
            Tracker::Anilist => Provider::Anilist,
            Tracker::Mal => Provider::Mal,
        },
        None,
        message,
    )
}

/// The whole tracker state, after anything that changed a part of it.
pub(crate) fn emit_trackers_changed(services: &Services) -> Result<(), CoreError> {
    let state = state(services)?;
    services.bus.debug(
        Stage::Trackers,
        "trackers changed",
        EventBody::TrackersChanged { state },
    );
    Ok(())
}

/// The cards whose numbers came off a tracker, in one batch: `Some(t)` for
/// the series carrying that tracker's id, `None` for every matched series.
fn emit_series_changed(
    services: &Services,
    t: Option<Tracker>,
    message: String,
) -> Result<(), CoreError> {
    let images_dir = services.paths.images_dir();
    let cards = services.store.read(|c| {
        let ids = matched_ids(c, t)?;
        cards::cards_for(c, &images_dir, &ids)
    })?;
    if cards.is_empty() {
        return Ok(());
    }
    services.bus.debug(
        Stage::Trackers,
        message,
        EventBody::SeriesChanged { series: cards },
    );
    Ok(())
}

/// The series whose match carries this tracker's id, or with none named,
/// every matched series.
pub(crate) fn matched_ids(conn: &Connection, t: Option<Tracker>) -> Result<Vec<u64>, CoreError> {
    let sql = match t {
        Some(Tracker::Anilist) => "SELECT id FROM series WHERE anilist_id IS NOT NULL ORDER BY id",
        Some(Tracker::Mal) => "SELECT id FROM series WHERE mal_id IS NOT NULL ORDER BY id",
        None => "SELECT id FROM series WHERE provider IS NOT NULL ORDER BY id",
    };
    let mut stmt = conn.prepare_cached(sql)?;
    let ids = stmt.query_map([], |r| Ok(r.get::<_, i64>(0)? as u64))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    #[test]
    fn a_token_reply_parses_into_an_instant() {
        let now = UNIX_EPOCH + Duration::from_secs(1_000_000);
        let body = br#"{"access_token":"mtok","refresh_token":"mref","expires_in":2415600}"#;
        let tokens = parse_tokens(body, now).unwrap();
        assert_eq!(tokens.access_token, "mtok");
        assert_eq!(tokens.refresh_token.as_deref(), Some("mref"));
        assert_eq!(
            tokens.expires_at,
            Some(now + Duration::from_secs(2_415_600))
        );
        // A reply with no token is the provider's failure, not a token of
        // nothing: the row must never end up connected with an empty string.
        assert!(parse_tokens(br#"{"error":"invalid_request"}"#, time::now()).is_err());
        assert!(parse_tokens(br#"{"access_token":""}"#, time::now()).is_err());
        assert!(parse_tokens(b"not json", time::now()).is_err());
    }

    #[test]
    fn a_token_inside_the_window_or_past_it_is_due_for_a_refresh() {
        let now = UNIX_EPOCH + Duration::from_secs(1_000_000);
        assert!(!due_for_refresh(None, now));
        assert!(!due_for_refresh(
            Some(now + Duration::from_secs(60 * 60 * 24)),
            now
        ));
        assert!(due_for_refresh(
            Some(now + Duration::from_secs(59 * 60)),
            now
        ));
        assert!(due_for_refresh(Some(now - Duration::from_secs(1)), now));
    }

    /// A public client has no secret at all, so the field is absent rather
    /// than empty; a confidential one sends it second, after the id.
    #[test]
    fn the_token_form_carries_a_secret_only_when_there_is_one() {
        let grant = [("grant_type", "refresh_token"), ("refresh_token", "r")];
        let public = token_form("mid", None, grant);
        assert_eq!(
            public,
            vec![
                ("client_id".to_string(), "mid".to_string()),
                ("grant_type".to_string(), "refresh_token".to_string()),
                ("refresh_token".to_string(), "r".to_string()),
            ]
        );
        let confidential = token_form("mid", Some("sec"), grant);
        assert_eq!(
            confidential[1],
            ("client_secret".to_string(), "sec".to_string())
        );
        assert_eq!(confidential.len(), 4);
    }

    #[test]
    fn invalid_client_without_a_secret_asks_for_one() {
        let refused = HttpResponse {
            status: 401,
            headers: vec![],
            body: br#"{"error":"invalid_client","message":"Client authentication failed"}"#
                .to_vec(),
        };
        match token_failure(&refused, false) {
            CoreError::Provider {
                provider: Provider::Mal,
                status: Some(401),
                message,
                ..
            } => assert_eq!(message, MAL_WANTS_SECRET),
            other => panic!("{other:?}"),
        }
        // With a secret sent, or for any other refusal, MAL's own words.
        match token_failure(&refused, true) {
            CoreError::Provider { message, .. } => assert!(message.contains("invalid_client")),
            other => panic!("{other:?}"),
        }
        let other = HttpResponse {
            status: 400,
            headers: vec![],
            body: br#"{"error":"invalid_grant"}"#.to_vec(),
        };
        match token_failure(&other, false) {
            CoreError::Provider { message, .. } => assert!(message.contains("invalid_grant")),
            other => panic!("{other:?}"),
        }
    }

    /// A bundled secret belongs to the bundled app: it rides with the
    /// bundled id and never with an id the user pasted. A pasted secret
    /// always rides.
    #[test]
    fn the_bundled_secret_goes_only_with_the_bundled_id() {
        let some = |s: &str| Some(s.to_string());
        assert_eq!(
            pick_secret("bid", None, Some("bid"), Some("bsec")),
            some("bsec")
        );
        assert_eq!(pick_secret("mine", None, Some("bid"), Some("bsec")), None);
        assert_eq!(pick_secret("mine", None, None, Some("bsec")), None);
        assert_eq!(
            pick_secret("mine", some("msec"), Some("bid"), Some("bsec")),
            some("msec")
        );
        assert_eq!(
            pick_secret("bid", some("msec"), Some("bid"), Some("bsec")),
            some("msec")
        );
        assert_eq!(pick_secret("bid", None, Some("bid"), None), None);
    }
}
