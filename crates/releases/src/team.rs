//! The releases team (#854): endpoint repos, the endpoints installed from
//! them, and the feed.

use std::sync::Arc;

use crate::repos::Pending;
use anibeam_foundation::above::Above;
use anibeam_foundation::services::Services;

pub struct Releases {
    pub services: Arc<Services>,
    /// Repo indexes fetched for a preview and not trusted yet.
    pub(crate) pending: Pending,
    /// Who hears of an endpoint change: the downloads, through the releases'
    /// own trait.
    pub searcher: Above<dyn Searcher>,
}

impl Releases {
    pub fn new(services: Arc<Services>) -> Releases {
        Releases {
            services,
            pending: Pending::default(),
            searcher: Above::default(),
        }
    }
}

/// What the releases ask of the team that searches their endpoints, the
/// downloads above them (#854). The downloads implement it and `Core::open`
/// links them to `Releases::searcher`, so the releases name no team above
/// them.
pub trait Searcher: Send + Sync {
    /// What is installed from repos changed (#143): the page reads the
    /// endpoint list again.
    fn endpoints_changed(self: Arc<Self>);
}
