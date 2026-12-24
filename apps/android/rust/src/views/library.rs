//! The Library page: every series in one tab, sorted, wherever its episodes are.

use anibeam_core::{Call, Core, CoreError, Direction, Reply, Sort, Tab, TabCounts};
use serde::{Deserialize, Serialize};

use super::card::Card;

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Ask {
    tab: Tab,
    query: String,
    sort: Sort,
    direction: Direction,
}

impl Default for Ask {
    fn default() -> Ask {
        Ask {
            tab: Tab::All,
            query: String::new(),
            sort: Sort::LastViewed,
            direction: Direction::Desc,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Library {
    series: Vec<Card>,
    counts: TabCounts,
}

pub fn read(core: &Core, ask: Ask) -> Result<Library, CoreError> {
    let Ask {
        tab,
        query,
        sort,
        direction,
    } = ask;
    let reply = core.call(Call::ListLibrary {
        tab,
        query,
        sort,
        direction,
        reveal_hidden: tab == Tab::Hidden,
    })?;
    match reply {
        Reply::Library { series, counts, .. } => Ok(Library {
            series: series.into_iter().map(Card::from).collect(),
            counts,
        }),
        _ => Err(CoreError::internal("ListLibrary answered something else")),
    }
}
