//! `ListProfiles` (#1785): every profile with what Settings shows of it, for the
//! Experimental section. A profile is a Tailscale user (#562); its devices are the
//! tailnet devices the host serves it.
//!
//! LAN-paired devices (#557, #558) are the hook left open here: once a paired device
//! carries a profile, add its count to `devices` in [`list`], and the section shows it
//! with no change of its own.

use std::collections::HashMap;

use anibeam_contract::*;
use anibeam_foundation::prefs;
use anibeam_foundation::trust::OWNER;
use anibeam_trackers::accounts;

use crate::core::Core;
use crate::host;

/// A profile as stored: id, Tailscale user, name, login.
type ProfileRow = (u64, Option<String>, Option<String>, Option<String>);

pub(crate) fn list(core: &Core) -> Result<Reply, CoreError> {
    let (_, people) = host::devices(&core.host);
    let (tagged, users) = host::owner_choices(&core.host, &people);
    // Devices by Tailscale user; the owner's also under their profile, since a tagged
    // computer nobody picked a user for knows them by no user.
    let mut devices: HashMap<String, u32> =
        people.iter().map(|p| (p.id.clone(), p.devices)).collect();
    let owner_person = people.iter().find(|p| p.owner).cloned();
    let owner_devices = owner_person.as_ref().map_or(0, |p| p.devices);
    let (profiles, owner_user) = core.services.store.read(move |c| {
        let rows: Vec<ProfileRow> = {
            let mut stmt =
                c.prepare("SELECT id, tailnet_user, name, login FROM profiles ORDER BY id")?;
            stmt.query_map([], |r| {
                Ok((r.get::<_, i64>(0)? as u64, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<Result<_, _>>()?
        };
        let mut profiles = Vec::with_capacity(rows.len());
        for (id, user, name, login) in rows {
            let owner = id == OWNER;
            let devices = if owner {
                owner_devices
            } else {
                user.and_then(|u| devices.remove(&u)).unwrap_or(0)
            };
            // The owner's row learns their name once one of their devices asks; until
            // then the tailnet says it.
            let (name, login) = match (&owner_person, name) {
                (Some(me), None) if owner => (me.name.clone(), Some(me.login.clone())),
                (_, name) => (name.unwrap_or_default(), login),
            };
            profiles.push(ProfileEntry {
                id,
                name,
                login: login.unwrap_or_default(),
                owner,
                devices,
                anilist: accounts::connected_for(c, Tracker::Anilist, id)?.is_some(),
                mal: accounts::connected_for(c, Tracker::Mal, id)?.is_some(),
            });
        }
        Ok((profiles, prefs::load_preferences(c)?.tailnet_owner))
    })?;
    Ok(Reply::Profiles {
        profiles,
        tagged,
        users,
        owner_user,
    })
}
