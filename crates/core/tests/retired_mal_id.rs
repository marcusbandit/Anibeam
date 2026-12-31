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

/// A core over a stand-in keyring, as a desktop has one.
fn open_with_keyring() -> (tempfile::TempDir, Arc<Core>) {
    let dir = tempfile::tempdir().unwrap();
    let paths = CorePaths::under(dir.path());
    let secrets = Secrets::runtime_blocking_for_test(paths.secrets_path());
    let core = Core::open_with_secrets(paths, secrets).unwrap();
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
        .read(|c| settings::get_or_default::<Vec<String>>(c, settings::MAL_RETIRED_SECRETS));
    list.unwrap().len()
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
        assert_eq!(owed(core), 2);
    }
    std::fs::remove_dir(&lock).unwrap();
    for core in [&locked, &without] {
        forget(core);
        let mine = ("my-own-app".into(), Some("my-own-secret".into()));
        assert_eq!(sent(core), mine);
    }
}

/// The Trackers tab sends back the id its field shows, which is the build's
/// own when nothing was pasted.
#[test]
fn saving_the_builds_own_id_pins_it_only_where_something_belongs_to_it() {
    let (_dir, core) = open_with_keyring();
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

    core.services()
        .store
        .write(|c| {
            c.execute("UPDATE tracker_accounts SET connected_at = 10", [])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(save("bundled", None), kept, "its tokens need this id");
}
