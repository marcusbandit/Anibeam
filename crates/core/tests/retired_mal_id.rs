//! A MyAnimeList account that still uses the app id 2.5.0 shipped with
//! (#1416): launch signs it out, forgets its secrets and asks for a new
//! sign-in. The id here is made up, since the real one is not in the source.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anibeam_core::store::settings;
use anibeam_core::trackers::Secrets;
use anibeam_core::trackers::accounts;
use anibeam_core::*;

const RETIRED: &str = "retired-app";
/// `printf retired-app | sha256sum`
const RETIRED_SHA256: &str = "9942833e449467141669665e6599e851a8eca74830b27dfec91e6df39a046a78";

/// A core over a stand-in keyring, as a desktop has one, and no network.
fn open_with_keyring() -> (tempfile::TempDir, Arc<Core>) {
    let dir = tempfile::tempdir().unwrap();
    let paths = CorePaths::under(dir.path());
    let secrets = Secrets::runtime_blocking_for_test(paths.secrets_path());
    let http = anibeam_core::net::FakeHttp::new();
    let core = Core::open_with_http_and_secrets(paths, http, secrets).unwrap();
    core.use_own_qbittorrent(None);
    (dir, core)
}

/// Makes every write to the stand-in keyring fail, deletes included, as a
/// locked one does: it rewrites its file through a sibling, and a directory
/// sits there until the returned path is removed.
fn lock_keyring(dir: &Path) -> PathBuf {
    let sibling = CorePaths::under(dir)
        .secrets_path()
        .with_file_name("keyring.test.json.tmp");
    std::fs::create_dir(&sibling).unwrap();
    sibling
}

/// The owner (1) and a guest (2), both signed in to MAL, with the owner's
/// secrets stored.
fn sign_in(core: &Core, owner_id: &str, guest_id: &str) {
    let ids = [owner_id.to_string(), guest_id.to_string()];
    core.services()
        .store
        .write(move |c| {
            c.execute("INSERT INTO profiles (id, created_at) VALUES (2, 0)", [])?;
            c.execute(
                "INSERT INTO tracker_accounts (profile_id, tracker, user_id, username, client_id, connected_at)
                 VALUES (1, 'mal', 1, 'owner', ?1, 10), (2, 'mal', 2, 'guest', ?2, 10)",
                ids,
            )?;
            c.execute_batch(
                "INSERT INTO tracker_entries (profile_id, tracker, media_id, status, fetched_at) VALUES
                     (1, 'mal', 10, 'watching', 0), (2, 'mal', 10, 'completed', 0);",
            )?;
            Ok(())
        })
        .unwrap();
    for key in keys() {
        core.services().secrets().set(&key, "retired").unwrap();
    }
}

fn keys() -> [String; 3] {
    [
        accounts::access_key(Tracker::Mal),
        accounts::refresh_key(Tracker::Mal),
        accounts::secret_key(Tracker::Mal),
    ]
}

/// What the stores hold, whatever the accounts make of it.
fn held(core: &Core) -> [Option<String>; 3] {
    keys().map(|key| {
        let found = core.services().secrets().get(&key, None).unwrap();
        found.map(|(value, _)| value)
    })
}

fn retire(core: &Core) -> bool {
    accounts::retire_mal_app_matching(core.services(), RETIRED_SHA256).unwrap()
}

fn forget(core: &Core) {
    accounts::forget_retired_secrets(core.services()).unwrap();
}

/// `(client_id, connected, cached entries)` of one profile.
fn account(core: &Core, profile: u64) -> (Option<String>, bool, i64) {
    core.services()
        .store
        .read(|c| {
            let row = accounts::load_row_for(c, Tracker::Mal, profile)?.unwrap();
            let entries = c.query_row(
                "SELECT count(*) FROM tracker_entries WHERE tracker = 'mal' AND profile_id = ?1",
                [profile as i64],
                |r| r.get(0),
            )?;
            Ok((row.client_id, row.connected_at.is_some(), entries))
        })
        .unwrap()
}

fn owed(core: &Core) -> usize {
    let list = core
        .services()
        .store
        .read(|c| settings::get_or_default::<serde_json::Value>(c, settings::MAL_RETIRED_SECRETS));
    list.unwrap()["keys"].as_array().map_or(0, Vec::len)
}

fn run(core: &Core, sql: &'static str) {
    let ran = core
        .services()
        .store
        .write(move |c| Ok(c.execute(sql, [])?));
    ran.unwrap();
}

fn write(core: &Core, key: &str, value: &str) {
    let services = core.services();
    accounts::write_secret(&services.store, services.secrets(), key, value).unwrap();
}

fn read(core: &Core, key: &str) -> Option<String> {
    let services = core.services();
    accounts::read_secret(&services.store, services.secrets(), key, None).unwrap()
}

fn notice(core: &Core) -> Option<String> {
    match core.call(Call::GetTrackerNotice).unwrap() {
        Reply::TrackerNotice { message } => message,
        other => panic!("{other:?}"),
    }
}

fn save(core: &Core, id: &str, secret: Option<&str>) {
    core.call(Call::SetTrackerCredentials {
        tracker: Tracker::Mal,
        client_id: id.into(),
        client_secret: secret.map(str::to_string),
    })
    .unwrap();
}

/// The credentials a sign-in would go out with.
fn sent(core: &Core) -> (String, Option<String>) {
    accounts::effective_credentials(core.services(), Tracker::Mal).unwrap()
}

#[test]
fn the_retired_app_is_signed_out_and_the_owner_told_until_they_close_it() {
    let (_dir, core) = open_with_keyring();
    sign_in(&core, RETIRED, RETIRED);

    assert!(retire(&core));
    forget(&core);

    assert_eq!(account(&core, 1), (None, false, 0));
    assert_eq!(account(&core, 2), (Some(RETIRED.into()), true, 1));
    assert_eq!(held(&core), [None, None, None]);
    assert_eq!(owed(&core), 0);

    let line = notice(&core).expect("a notice");
    assert!(line.contains("MyAnimeList"), "{line}");
    assert!(!retire(&core), "a second launch has nothing to retire");
    assert!(notice(&core).is_some(), "reading it does not clear it");
    core.call(Call::DismissTrackerNotice).unwrap();
    assert_eq!(notice(&core), None);
}

#[test]
fn an_account_with_another_id_is_left_alone() {
    let (_dir, core) = open_with_keyring();
    sign_in(&core, "my-own-app", RETIRED);

    assert!(!retire(&core));
    forget(&core);

    assert_eq!(account(&core, 1), (Some("my-own-app".into()), true, 1));
    assert_eq!(account(&core, 2), (Some(RETIRED.into()), true, 1));
    assert!(held(&core).iter().all(Option::is_some));
    assert_eq!(notice(&core), None);
}

/// Pasted but never signed in with: the id goes, and there is no sign-in to
/// ask for again.
#[test]
fn a_retired_id_that_was_never_signed_in_with_goes_quietly() {
    let (_dir, core) = open_with_keyring();
    save(&core, RETIRED, Some("retired"));

    assert!(retire(&core));
    forget(&core);

    assert_eq!(account(&core, 1), (None, false, 0));
    assert_eq!(held(&core), [None, None, None]);
    assert_eq!(notice(&core), None);
}

#[test]
fn a_locked_keyring_keeps_the_secrets_unread_until_a_later_launch_deletes_them() {
    let (dir, core) = open_with_keyring();
    sign_in(&core, RETIRED, "guest-app");
    let lock = lock_keyring(dir.path());

    assert!(retire(&core));
    forget(&core);
    assert_eq!(owed(&core), 3);
    assert!(held(&core).iter().all(Option::is_some));

    // An id of the user's own does not take the retired app's secret along.
    save(&core, "my-own-app", None);
    assert_eq!(sent(&core), ("my-own-app".into(), None));
    match core.call(Call::GetTrackers).unwrap() {
        Reply::Trackers { state } => assert_eq!(
            state.mal.has_client_secret,
            accounts::bundled_client_secret(Tracker::Mal).is_some()
        ),
        other => panic!("{other:?}"),
    }

    std::fs::remove_dir(&lock).unwrap();
    forget(&core);
    assert_eq!(owed(&core), 0);
    assert_eq!(held(&core), [None, None, None]);
}

/// Signing out and removing the secret again while the keyring is still locked
/// take the user's own copies from the file, and ask nothing of the keyring.
#[test]
fn a_locked_keyring_does_not_stop_a_sign_out() {
    let (dir, core) = open_with_keyring();
    sign_in(&core, RETIRED, "guest-app");
    let _lock = lock_keyring(dir.path());
    assert!(retire(&core));
    forget(&core);
    save(&core, "my-own-app", Some("my-own-secret"));
    for key in &keys()[..2] {
        write(&core, key, "mine");
    }

    core.call(Call::DisconnectTracker {
        tracker: Tracker::Mal,
    })
    .unwrap();
    save(&core, "my-own-app", Some(""));
    for key in keys() {
        assert_eq!(read(&core, &key), None);
    }
    assert_eq!(owed(&core), 3);
}

/// With the keyring locked a Save lands in the file, and with none at all
/// every write does. Either way the next launch must not take it for the
/// retired app's.
#[test]
fn a_secret_saved_before_the_old_one_is_deleted_survives() {
    let (dir, locked) = open_with_keyring();
    sign_in(&locked, RETIRED, "guest-app");
    let lock = lock_keyring(dir.path());
    let (_dir, without, _c) = common::open_core();
    sign_in(&without, RETIRED, "guest-app");

    for core in [&locked, &without] {
        assert!(retire(core));
        forget(core);
        assert_eq!(owed(core), 3);
    }
    assert_eq!(held(&without), [None, None, None], "the file's copies go");
    for core in [&locked, &without] {
        save(core, "my-own-app", Some("my-own-secret"));
    }
    std::fs::remove_dir(&lock).unwrap();
    let mine = ("my-own-app".to_string(), Some("my-own-secret".to_string()));
    for core in [&locked, &without] {
        // A later launch, the keyring back.
        assert!(!retire(core));
        assert_eq!(sent(core), mine);
        forget(core);
        assert_eq!(sent(core), mine);
    }
    assert_eq!(owed(&locked), 0);
}

/// What an older build does on the same library, knowing no list: each secret
/// goes wherever the machine takes it, and the row says where.
fn older_build(core: &Core, keys: &[String], row: &'static str) {
    for key in keys {
        core.services().secrets().set(key, "older build").unwrap();
    }
    run(core, row);
}

/// 2.6.0 opened on the same library after this build could not empty the
/// keyring: its own sign-in, a refresh of this build's sign-in, and a secret
/// pasted without signing in are all the user's.
#[test]
fn what_an_older_build_stored_is_kept() {
    let older = Some("older build".to_string());

    // With no keyring the list can never be emptied, and hides nothing.
    let (_dir, core, _c) = common::open_core();
    sign_in(&core, RETIRED, "guest-app");
    assert!(retire(&core));
    forget(&core);
    save(&core, "my-own-app", Some("my-own-secret"));
    older_build(
        &core,
        &keys(),
        "UPDATE tracker_accounts SET client_id = 'older-app', connected_at = 20,
             secret_store = 'file' WHERE profile_id = 1",
    );
    assert!(!retire(&core));
    forget(&core);
    assert_eq!(held(&core), keys().map(|_| older.clone()));
    assert_eq!(sent(&core), ("older-app".into(), older.clone()));

    let locked = || {
        let (dir, core) = open_with_keyring();
        sign_in(&core, RETIRED, "guest-app");
        let lock = lock_keyring(dir.path());
        assert!(retire(&core));
        forget(&core);
        assert_eq!(owed(&core), 3);
        (dir, core, lock)
    };

    // This build signed in to the file; the older one refreshed the tokens
    // into the keyring, unlocked by then.
    let (_dir, core, lock) = locked();
    save(&core, "my-own-app", Some("my-own-secret"));
    let tokens = &keys()[..2];
    for key in tokens {
        write(&core, key, "mine");
    }
    std::fs::remove_dir(&lock).unwrap();
    older_build(
        &core,
        tokens,
        "UPDATE tracker_accounts SET connected_at = 20, secret_store = 'keyring'
         WHERE profile_id = 1",
    );
    assert!(!retire(&core));
    for key in tokens {
        assert_eq!(read(&core, key), older);
    }
    forget(&core);
    assert_eq!(owed(&core), 0);
    for key in tokens {
        assert_eq!(read(&core, key), older);
    }
    assert_eq!(sent(&core).1.as_deref(), Some("my-own-secret"));

    // The same id saved here with no secret, and pasted with one there.
    let (_dir, core, lock) = locked();
    save(&core, "my-own-app", None);
    std::fs::remove_dir(&lock).unwrap();
    older_build(
        &core,
        &keys()[2..],
        "UPDATE tracker_accounts SET secret_store = 'keyring' WHERE profile_id = 1",
    );
    assert!(!retire(&core));
    forget(&core);
    assert_eq!(sent(&core), ("my-own-app".into(), older.clone()));
    // It never signed in, so the tokens are the retired app's.
    assert_eq!(held(&core), [None, None, older]);
}

/// The first write the keyring takes empties it of the rest, so a list left
/// beside secrets in the keyring always means an older build wrote them.
#[test]
fn a_keyring_that_takes_a_write_lets_go_of_the_retired_secrets() {
    let (dir, core) = open_with_keyring();
    sign_in(&core, RETIRED, "guest-app");
    let lock = lock_keyring(dir.path());
    assert!(retire(&core));
    forget(&core);
    std::fs::remove_dir(&lock).unwrap();

    write(&core, &accounts::access_key(Tracker::Mal), "new");
    assert_eq!(owed(&core), 0);
    assert_eq!(held(&core), [Some("new".into()), None, None]);
}

/// A keyring that took this build's write and refused the deletes: what it
/// still holds is the retired app's, not an older build's.
#[test]
fn a_write_of_this_builds_own_is_not_taken_for_an_older_builds() {
    let (dir, core) = open_with_keyring();
    sign_in(&core, RETIRED, "guest-app");
    let lock = lock_keyring(dir.path());
    assert!(retire(&core));
    forget(&core);
    std::fs::remove_dir(&lock).unwrap();
    // As the write leaves the list, the row and the keyring then.
    let key = accounts::access_key(Tracker::Mal);
    core.services().secrets().set(&key, "mine").unwrap();
    let left = serde_json::json!({ "keys": keys()[1..], "own_write": true });
    let services = core.services();
    services
        .store
        .write(move |c| settings::set(c, settings::MAL_RETIRED_SECRETS, &left))
        .unwrap();
    run(
        &core,
        "UPDATE tracker_accounts SET client_id = 'my-own-app', connected_at = 20,
             secret_store = 'keyring' WHERE profile_id = 1",
    );

    assert!(!retire(&core));
    assert_eq!(
        sent(&core).1.as_deref(),
        accounts::bundled_client_secret(Tracker::Mal)
    );
    forget(&core);
    assert_eq!(held(&core), [Some("mine".into()), None, None]);
}

/// The sign-out runs on the thread that starts the app, which must not wait
/// for a keyring service.
#[test]
fn signing_out_does_not_open_the_keyring() {
    let (_dir, core) = open_with_keyring();
    run(
        &core,
        "INSERT INTO tracker_accounts (profile_id, tracker, user_id, client_id, connected_at)
         VALUES (1, 'mal', 1, 'retired-app', 10)",
    );
    assert!(retire(&core));
    assert!(!retire(&core));
    assert_eq!(core.services().secrets.keyring_unavailable(), None);
}

/// An older build signed in, then out on purpose, and nothing here asks for
/// a sign-in any more.
#[test]
fn a_sign_in_made_by_an_older_build_ends_the_notice() {
    let (_dir, core) = open_with_keyring();
    sign_in(&core, RETIRED, "guest-app");
    assert!(retire(&core));
    forget(&core);
    assert_eq!(owed(&core), 0);

    run(
        &core,
        "UPDATE tracker_accounts SET client_id = 'older-app', connected_at = 20 WHERE profile_id = 1",
    );
    assert!(!retire(&core));
    run(
        &core,
        "UPDATE tracker_accounts SET connected_at = NULL WHERE profile_id = 1",
    );
    assert_eq!(notice(&core), None);
}

/// The list and the row are in two databases, and the list goes first: a row
/// a power cut left as it was is retired by the next launch.
#[test]
fn a_launch_cut_short_is_done_again() {
    let (_dir, core) = open_with_keyring();
    sign_in(&core, RETIRED, "guest-app");
    assert!(retire(&core));
    run(
        &core,
        "UPDATE tracker_accounts SET client_id = 'retired-app', connected_at = 10 WHERE profile_id = 1",
    );
    assert_eq!(notice(&core), None, "still connected");

    assert!(retire(&core));
    forget(&core);
    assert_eq!(account(&core, 1).0, None);
    assert!(notice(&core).is_some());
    assert_eq!(held(&core), [None, None, None]);
}

#[test]
fn starting_the_core_retires_the_account_and_tells_the_shell() {
    let (_dir, core) = open_with_keyring();
    sign_in(&core, RETIRED, "guest-app");
    core.set_retired_mal_sha256(RETIRED_SHA256);
    let seen = Arc::new(anibeam_core::events::Collector::default());
    let _sub = core.subscribe(seen.clone());

    core.start().unwrap();

    assert_eq!(account(&core, 1).0, None);
    common::wait_for(
        &seen,
        |e| matches!(&e.body, EventBody::TrackersChanged { state } if !state.mal.connected),
        std::time::Duration::from_secs(30),
    );
    assert!(notice(&core).is_some());
    common::wait_for(
        &seen,
        |e| e.level == Level::Info && e.message.contains("MyAnimeList"),
        std::time::Duration::from_secs(30),
    );
    // The deletes come after the news, on a thread of their own, and end with
    // the list.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while owed(&core) > 0 && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(held(&core), [None, None, None]);
}

/// The Trackers tab sends back the id its field shows, which is the build's
/// own when nothing was pasted.
#[test]
fn saving_the_builds_own_id_pins_it_only_where_something_belongs_to_it() {
    let (dir, core) = open_with_keyring();
    let save = |id: &str, secret: Option<&str>| {
        accounts::set_credentials_against(
            core.services(),
            Tracker::Mal,
            id,
            secret,
            Some("bundled"),
        )
        .unwrap();
        account(&core, 1).0
    };
    let kept = Some("bundled".to_string());

    assert_eq!(save(" bundled ", None), None);
    assert_eq!(save("mine", None).as_deref(), Some("mine"));
    assert_eq!(save("bundled", None), None);
    assert_eq!(save("bundled", Some("secret")), kept);
    assert_eq!(save("bundled", None), kept, "the secret is still there");
    assert_eq!(save("bundled", Some("")), None);

    // A keyring that cannot be read may hold the secret this id belongs to.
    let file = CorePaths::under(dir.path())
        .secrets_path()
        .with_file_name("keyring.test.json");
    let aside = file.with_extension("aside");
    std::fs::rename(&file, &aside).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert_eq!(save("bundled", None), kept);
    std::fs::remove_dir(&file).unwrap();
    std::fs::rename(&aside, &file).unwrap();
    assert_eq!(save("bundled", None), None);

    run(&core, "UPDATE tracker_accounts SET connected_at = 10");
    assert_eq!(save("bundled", None), kept, "its tokens need this id");
}
