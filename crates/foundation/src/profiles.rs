//! Profiles (#562): several people on one tailnet each keep their own progress on one
//! computer. A profile is the Tailscale user a device belongs to, so nobody signs in: the
//! host reads who owns the asking device off `tailscale status` and answers as their
//! profile. History, resume points and tracker accounts belong to a profile; the library
//! and the metadata are everyone's.
//!
//! Profile 1 is the person the computer belongs to, the owner. This computer's own player,
//! the shell and every call that names no profile are the owner's.

use rusqlite::{Connection, OptionalExtension, params};

pub use crate::trust::OWNER;
use crate::trust::{Asker, NOBODY, TailnetUser};
use anibeam_contract::CoreError;

/// The profile to answer `asker` as, made on first sight for a person the host has not
/// seen before, with their Tailscale name kept fresh. `me` is this computer's own
/// Tailscale user when the tailnet says, which names the owner's profile. A computer can
/// get another owner (#1826): the one before it is a person like any other then, and never
/// gets the owner's profile. While the host does not know its owner a device is
/// [`NOBODY`], and nothing is written. None for an asker the host cannot place.
pub fn resolve(
    conn: &Connection,
    asker: &Asker,
    me: Option<&TailnetUser>,
    now: i64,
) -> Result<Option<u64>, CoreError> {
    match asker {
        Asker::Owner => {
            if let Some(me) = me {
                // The owner's Tailscale user, once known, so a device of theirs that
                // asks later is placed by it. A profile that already holds that user
                // keeps it.
                conn.execute(
                    "UPDATE profiles SET tailnet_user = ?2, login = ?3, name = ?4
                     WHERE id = ?1 AND NOT EXISTS (
                         SELECT 1 FROM profiles WHERE tailnet_user = ?2 AND id <> ?1)",
                    params![OWNER as i64, me.id, me.login, me.name],
                )?;
                // It did, and the owner before them does not keep this one.
                conn.execute(
                    "UPDATE profiles SET tailnet_user = NULL, login = NULL, name = NULL
                     WHERE id = ?1 AND tailnet_user <> ?2",
                    params![OWNER as i64, me.id],
                )?;
            }
            Ok(Some(OWNER))
        }
        Asker::Person(user) => {
            // The owner's until the computer got another one.
            conn.execute(
                "UPDATE profiles SET tailnet_user = NULL, login = NULL, name = NULL
                 WHERE id = ?1 AND tailnet_user = ?2",
                params![OWNER as i64, user.id],
            )?;
            let found: Option<i64> = conn
                .query_row(
                    "SELECT id FROM profiles WHERE tailnet_user = ?1",
                    params![user.id],
                    |r| r.get(0),
                )
                .optional()?;
            let id = match found {
                Some(id) => {
                    conn.execute(
                        "UPDATE profiles SET login = ?2, name = ?3 WHERE id = ?1
                           AND (login IS NOT ?2 OR name IS NOT ?3)",
                        params![id, user.login, user.name],
                    )?;
                    id
                }
                None => {
                    conn.execute(
                        "INSERT INTO profiles (tailnet_user, login, name, created_at)
                         VALUES (?1, ?2, ?3, ?4)",
                        params![user.id, user.login, user.name, now],
                    )?;
                    conn.last_insert_rowid()
                }
            };
            Ok(Some(id as u64))
        }
        Asker::Undecided => Ok(Some(NOBODY)),
        Asker::Unknown => Ok(None),
    }
}

/// How a profile is named to the device it answers (#633), as last seen: its Tailscale
/// name and login, and whether it is the owner's. None while the host has never learned
/// a name, as for the owner of a tagged machine.
pub fn named(conn: &Connection, id: u64) -> Result<Option<anibeam_host_api::Profile>, CoreError> {
    let row: Option<(Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT name, login FROM profiles WHERE id = ?1",
            params![id as i64],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(row.and_then(|(name, login)| {
        let user = TailnetUser {
            id: String::new(),
            login: login.unwrap_or_default(),
            name: name.unwrap_or_default(),
        };
        shown(&user, id)
    }))
}

/// Profile `id` named after `user`, by [`TailnetUser::shown`]. None when Tailscale gives
/// them neither a name nor a login.
pub fn shown(user: &TailnetUser, id: u64) -> Option<anibeam_host_api::Profile> {
    Some(anibeam_host_api::Profile {
        name: user.shown()?.to_string(),
        login: user.login.clone(),
        owner: id == OWNER,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: &str, name: &str) -> TailnetUser {
        TailnetUser {
            id: id.to_string(),
            login: format!("{name}@example.com"),
            name: name.to_string(),
        }
    }

    fn open() -> (tempfile::TempDir, std::sync::Arc<crate::store::Store>) {
        let dir = tempfile::tempdir().unwrap();
        let store = crate::store::Store::open(&dir.path().join("library.db")).unwrap();
        (dir, store)
    }

    #[test]
    fn the_owner_is_profile_one_and_learns_its_tailscale_user() {
        let (_dir, store) = open();
        let me = user("100", "Owner");
        let id = store
            .write(move |c| resolve(c, &Asker::Owner, Some(&me), 5))
            .unwrap();
        assert_eq!(id, Some(OWNER));
        let row: (String, String) = store
            .read(|c| {
                Ok(c.query_row(
                    "SELECT tailnet_user, name FROM profiles WHERE id = 1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .unwrap();
        assert_eq!(row, ("100".to_string(), "Owner".to_string()));
    }

    /// #1830: a device the host cannot say is the owner's or not reads as nobody, and
    /// leaves no profile behind.
    #[test]
    fn a_device_of_a_computer_nobody_owns_yet_gets_no_profile() {
        let (_dir, store) = open();
        let count = || -> i64 {
            store
                .read(|c| Ok(c.query_row("SELECT count(*) FROM profiles", [], |r| r.get(0))?))
                .unwrap()
        };
        let before = count();
        let id = store
            .write(|c| resolve(c, &Asker::Undecided, None, 5))
            .unwrap();
        assert_eq!(id, Some(NOBODY));
        assert_eq!(count(), before);
    }

    #[test]
    fn a_former_owner_never_gets_the_new_owners_profile() {
        let of = |id: &str| user(id, "Someone");
        for new_had_a_profile in [false, true] {
            for new_asks_first in [false, true] {
                let (_dir, store) = open();
                let ask = |asker: Asker, me: &str| {
                    let me = of(me);
                    store
                        .write(move |c| resolve(c, &asker, Some(&me), 5))
                        .unwrap()
                        .unwrap()
                };
                assert_eq!(ask(Asker::Owner, "100"), OWNER);
                if new_had_a_profile {
                    assert_ne!(ask(Asker::Person(of("200")), "100"), OWNER);
                }
                // The computer is 200's now.
                if new_asks_first {
                    assert_eq!(ask(Asker::Owner, "200"), OWNER);
                }
                let former = ask(Asker::Person(of("100")), "200");
                assert_ne!(former, OWNER, "{new_had_a_profile} {new_asks_first}");
                assert_eq!(ask(Asker::Owner, "200"), OWNER);
                assert_eq!(ask(Asker::Person(of("100")), "200"), former);
            }
        }
    }

    #[test]
    fn a_new_person_gets_a_profile_once_and_keeps_it() {
        let (_dir, store) = open();
        let friend = Asker::Person(user("200", "Friend"));
        let renamed = Asker::Person(user("200", "Friend B"));
        let first = store.write(move |c| resolve(c, &friend, None, 5)).unwrap();
        let again = store.write(move |c| resolve(c, &renamed, None, 6)).unwrap();
        assert_eq!(first, Some(2));
        assert_eq!(again, first, "the same Tailscale user is the same profile");
        let (count, name): (i64, String) = store
            .read(|c| {
                Ok(c.query_row(
                    "SELECT count(*), max(name) FROM profiles WHERE id <> 1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .unwrap();
        assert_eq!((count, name.as_str()), (1, "Friend B"));
        let unknown = store
            .write(|c| resolve(c, &Asker::Unknown, None, 7))
            .unwrap();
        assert_eq!(
            unknown, None,
            "someone the host cannot place has no profile"
        );
    }
}
