//! Every tracker row belongs to one profile (#863, #632). A second profile's
//! rows sit in the same tables since migration 0021: the owner's reads,
//! updates and deletes never reach them, and a write for another person
//! reaches only theirs.

use rusqlite::{Connection, params};

use crate::{accounts, cache, writes};
use anibeam_contract::*;
use anibeam_foundation::trust::OWNER;

/// The owner and a friend, both with an AniList account and an entry for
/// the same show. The friend's entry is the older one and carries another
/// status, so a read that mixes the two says so.
fn two_profiles() -> Connection {
    let c = anibeam_foundation::store::testing::conn();
    c.execute_batch(
        "INSERT INTO profiles (id, created_at) VALUES (2, 0);
         INSERT INTO tracker_accounts (profile_id, tracker, user_id, username, connected_at, progress_fetched_at) VALUES
             (1, 'anilist', 1, 'owner', 1, 5), (2, 'anilist', 2, 'friend', 1, 5);
         INSERT INTO anilist_media (id, mal_id, media_type, title_romaji) VALUES
             (10, 110, 'ANIME', 'Shared show'), (20, 120, 'ANIME', 'Friend show');
         INSERT INTO tracker_entries (profile_id, tracker, media_id, status, progress, updated_at, fetched_at) VALUES
             (1, 'anilist', 10, 'watching', 3, 100, 0),
             (2, 'anilist', 10, 'completed', 12, 50, 0),
             (2, 'anilist', 20, 'watching', 1, 900, 0);
         INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
         INSERT INTO series (id, source_id, kind, path, folder_name, added_at, anilist_id)
             VALUES (1, 1, 'show', '/tv/Shared show', 'Shared show', 0, 10);
         INSERT INTO local_entries (series_id, status, updated_at) VALUES (1, 'paused', 500);",
    )
    .unwrap();
    c
}

fn guest_rows(c: &Connection) -> Vec<(i64, Option<String>, i64)> {
    let mut stmt = c
        .prepare(
            "SELECT media_id, status, progress FROM tracker_entries
              WHERE profile_id = 2 ORDER BY media_id",
        )
        .unwrap();
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn guest_untouched(c: &Connection) {
    assert_eq!(
        guest_rows(c),
        vec![
            (10, Some("completed".into()), 12),
            (20, Some("watching".into()), 1)
        ]
    );
}

#[test]
fn the_account_read_is_the_owners() {
    let c = two_profiles();
    let row = accounts::load_row(&c, Tracker::Anilist).unwrap().unwrap();
    assert_eq!(row.username.as_deref(), Some("owner"));
    assert_eq!(row.user_id, Some(1));
    // With no account of the owner's, the friend's is not one either.
    c.execute("DELETE FROM tracker_accounts WHERE profile_id = 1", [])
        .unwrap();
    assert!(accounts::load_row(&c, Tracker::Anilist).unwrap().is_none());
}

#[test]
fn a_list_refresh_replaces_only_the_owners_rows() {
    let mut c = two_profiles();
    let tx = c.transaction().unwrap();
    let entry = cache::Entry {
        media_id: 10,
        progress: 4,
        status: Some(ListStatus::Watching),
        score: None,
        repeat: 0,
        updated_at: None,
        notes: None,
    };
    cache::replace(&tx, Tracker::Anilist, &[entry], 60).unwrap();
    tx.commit().unwrap();
    // The stamp the fetch brought none for is the owner's own, never the
    // friend's.
    let (progress, updated_at): (i64, i64) = c
        .query_row(
            "SELECT progress, updated_at FROM tracker_entries
              WHERE profile_id = 1 AND tracker = 'anilist' AND media_id = 10",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((progress, updated_at), (4, 100));
    guest_untouched(&c);
    let fetched: Vec<Option<i64>> = c
        .prepare("SELECT progress_fetched_at FROM tracker_accounts ORDER BY profile_id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(fetched, vec![Some(60), Some(5)]);
}

#[test]
fn a_patch_moves_only_the_owners_entry() {
    let c = two_profiles();
    cache::patch_status(
        &c,
        OWNER,
        Tracker::Anilist,
        10,
        ListStatus::Paused,
        Some(70),
        70,
    )
    .unwrap();
    cache::patch_repeat(&c, OWNER, Tracker::Anilist, 10, 2, 80).unwrap();
    let (status, repeat): (String, i64) = c
        .query_row(
            "SELECT status, repeat FROM tracker_entries
              WHERE profile_id = 1 AND tracker = 'anilist' AND media_id = ?1",
            params![10],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((status.as_str(), repeat), ("paused", 2));
    guest_untouched(&c);
    let guest_repeat: i64 = c
        .query_row(
            "SELECT repeat FROM tracker_entries WHERE profile_id = 2 AND media_id = 10",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(guest_repeat, 0);
}

#[test]
fn the_mark_guard_reads_only_the_owners_progress() {
    let c = two_profiles();
    let target = writes::Targets {
        profile: OWNER,
        series: 1,
        anilist: Some(10),
        mal: None,
        total: Some(12),
        folder_name: "Shared show".into(),
    };
    let covered = |episode| writes::covered(&c, &target, &[Tracker::Anilist], episode).unwrap();
    // The owner is at 3 and the friend at 12: the owner's 3 is covered, and
    // the friend's 12 says nothing about the owner's 5.
    assert!(covered(3));
    assert!(!covered(5));
    // With no entry of the owner's, the friend's covers nothing either.
    c.execute(
        "DELETE FROM tracker_entries WHERE profile_id = 1 AND media_id = 10",
        [],
    )
    .unwrap();
    assert!(!covered(5));
}

#[test]
fn a_disconnect_signs_out_only_the_owner() {
    let dir = tempfile::tempdir().unwrap();
    let running =
        anibeam_foundation::testing::Running::open(dir.path(), anibeam_net::FakeHttp::new());
    let services = running.services.clone();
    services
        .store
        .write(|c| {
            c.execute_batch(
                "INSERT INTO profiles (id, created_at) VALUES (2, 0);
                 INSERT INTO tracker_accounts (profile_id, tracker, user_id, username, connected_at) VALUES
                     (1, 'anilist', 1, 'owner', 1), (2, 'anilist', 2, 'friend', 1);
                 INSERT INTO tracker_entries (profile_id, tracker, media_id, status, fetched_at) VALUES
                     (1, 'anilist', 10, 'watching', 0), (2, 'anilist', 10, 'completed', 0),
                     (2, 'anilist', 20, 'watching', 0);",
            )?;
            Ok(())
        })
        .unwrap();
    accounts::disconnect(&services, Tracker::Anilist).unwrap();
    let (owner_entries, friend_entries, friend_user): (i64, i64, Option<String>) = services
        .store
        .read(|c| {
            Ok(c.query_row(
                "SELECT (SELECT count(*) FROM tracker_entries WHERE profile_id = 1),
                        (SELECT count(*) FROM tracker_entries WHERE profile_id = 2),
                        (SELECT username FROM tracker_accounts WHERE profile_id = 2)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?)
        })
        .unwrap();
    assert_eq!(
        (owner_entries, friend_entries, friend_user.as_deref()),
        (0, 2, Some("friend"))
    );
    running.shutdown();
}

/// #632: a write for the friend reads and patches the friend's own entry and
/// account, and the owner's stay as they were.
#[test]
fn a_write_for_another_person_reaches_only_theirs() {
    let c = two_profiles();
    let friend = writes::targets_for(&c, 1, 2).unwrap();
    assert_eq!(friend.profile, 2);
    // The friend is at 12 on the show: their 12 is covered, the owner's 3 is not theirs.
    assert!(writes::covered(&c, &friend, &[Tracker::Anilist], 12).unwrap());
    let owner = writes::targets(&c, 1).unwrap();
    assert!(!writes::covered(&c, &owner, &[Tracker::Anilist], 12).unwrap());
    cache::patch_progress(&c, 2, Tracker::Anilist, 20, 2, None, Some(950), 950).unwrap();
    let rows = guest_rows(&c);
    assert_eq!(rows[1], (20, Some("watching".into()), 2));
    let owner_rows: i64 = c
        .query_row(
            "SELECT count(*) FROM tracker_entries WHERE profile_id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        owner_rows, 1,
        "the friend's write added nothing of the owner's"
    );
    let friend_row = accounts::load_row_for(&c, Tracker::Anilist, 2)
        .unwrap()
        .unwrap();
    assert_eq!(friend_row.username.as_deref(), Some("friend"));
}

/// #632: two people's tokens never share a keyring key, and the owner's are
/// the keys every build before profiles wrote.
#[test]
fn each_person_keeps_their_tokens_under_their_own_keys() {
    assert_eq!(
        accounts::access_key_for(Tracker::Anilist, OWNER),
        "anilist.access_token"
    );
    assert_eq!(
        accounts::refresh_key_for(Tracker::Mal, OWNER),
        "mal.refresh_token"
    );
    assert_ne!(
        accounts::access_key_for(Tracker::Anilist, 2),
        accounts::access_key_for(Tracker::Anilist, OWNER)
    );
    assert_ne!(
        accounts::access_key_for(Tracker::Anilist, 2),
        accounts::access_key_for(Tracker::Anilist, 3)
    );
}

#[test]
fn a_disconnect_for_another_person_signs_out_only_them() {
    let dir = tempfile::tempdir().unwrap();
    let running =
        anibeam_foundation::testing::Running::open(dir.path(), anibeam_net::FakeHttp::new());
    let services = running.services.clone();
    services
        .store
        .write(|c| {
            c.execute_batch(
                "INSERT INTO profiles (id, created_at) VALUES (2, 0);
                 INSERT INTO tracker_accounts (profile_id, tracker, user_id, username, connected_at) VALUES
                     (1, 'anilist', 1, 'owner', 1), (2, 'anilist', 2, 'friend', 1);
                 INSERT INTO tracker_entries (profile_id, tracker, media_id, status, fetched_at) VALUES
                     (1, 'anilist', 10, 'watching', 0), (2, 'anilist', 10, 'completed', 0);",
            )?;
            Ok(())
        })
        .unwrap();
    accounts::disconnect_for(&services, Tracker::Anilist, 2).unwrap();
    let (owner_user, friend_user, entries): (Option<String>, Option<String>, i64) = services
        .store
        .read(|c| {
            Ok(c.query_row(
                "SELECT (SELECT username FROM tracker_accounts WHERE profile_id = 1),
                        (SELECT username FROM tracker_accounts WHERE profile_id = 2),
                        (SELECT count(*) FROM tracker_entries WHERE profile_id = 1)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?)
        })
        .unwrap();
    assert_eq!(
        (owner_user.as_deref(), friend_user, entries),
        (Some("owner"), None, 1)
    );
    running.shutdown();
}

/// #1158: every statement this crate writes that names a table holding one
/// person's rows names the profile too, so a new query cannot mix two
/// people's lists without this failing. The tests below the code are left
/// out: their fixtures are written for one profile on purpose.
#[test]
fn every_statement_on_a_profiles_rows_names_the_profile() {
    // `local_entries` is the owner's own list (#632) and has no profile to name:
    // everyone's rows are read through `local_lists`.
    const TABLES: [&str; 4] = [
        "tracker_entries",
        "tracker_accounts",
        "local_lists",
        "profile_local_entries",
    ];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut missing = Vec::new();
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .collect();
    files.sort();
    assert!(files.len() > 5, "{files:?}");
    for path in files {
        if path.file_name().is_some_and(|n| n == "profile_scope.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let code = text
            .split("#[cfg(test)]\nmod tests")
            .next()
            .unwrap_or(&text);
        for literal in string_literals(code) {
            for statement in literal.split(';') {
                let lower = statement.to_ascii_lowercase();
                if TABLES.iter().any(|t| lower.contains(t)) && !lower.contains("profile_id") {
                    missing.push(format!(
                        "{}: {}",
                        path.file_name().unwrap().to_string_lossy(),
                        statement.split_whitespace().collect::<Vec<_>>().join(" ")
                    ));
                }
            }
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

/// The contents of every string literal in Rust source: plain ones with their
/// escapes left as written, and raw ones (`r"..."`, `r#"..."#`). Comments are
/// skipped, so a table named in prose is not a statement.
fn string_literals(code: &str) -> Vec<String> {
    let bytes = code.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'\'' => {
                // A char literal, or a lifetime: skip `'x'` and `'\x'` whole.
                if bytes.get(i + 2) == Some(&b'\'') {
                    i += 3;
                } else if bytes.get(i + 1) == Some(&b'\\') {
                    while i + 1 < bytes.len() && bytes[i + 1] != b'\'' {
                        i += 1;
                    }
                    i += 2;
                } else {
                    i += 1;
                }
            }
            b'r' if matches!(bytes.get(i + 1), Some(b'"' | b'#'))
                && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_') =>
            {
                let mut hashes = 0;
                let mut j = i + 1;
                while bytes.get(j) == Some(&b'#') {
                    hashes += 1;
                    j += 1;
                }
                if bytes.get(j) != Some(&b'"') {
                    i += 1;
                    continue;
                }
                let close = format!("\"{}", "#".repeat(hashes));
                let start = j + 1;
                let end = code[start..].find(&close).map_or(code.len(), |e| start + e);
                out.push(code[start..end].to_string());
                i = end + close.len();
            }
            b'"' => {
                let start = i + 1;
                let mut j = start;
                while j < bytes.len() && bytes[j] != b'"' {
                    if bytes[j] == b'\\' {
                        j += 1;
                    }
                    j += 1;
                }
                out.push(code[start..j.min(code.len())].to_string());
                i = j + 1;
            }
            _ => i += 1,
        }
    }
    out
}
