//! Anibeam's contract: the door every shell talks through. The calls and their replies,
//! the records they carry, the events the core sends and the errors it answers with, plus
//! the catalog of words (`i18n`) the contract's own messages come from.
//!
//! It sits below `anibeam-core`, which re-exports all of it, so a shell keeps naming
//! `anibeam_core::contract::...` and `anibeam_core::...` as before (#855).

pub mod calls;
pub mod downloads;
pub mod enums;
pub mod error;
pub mod events;
pub mod i18n;
pub mod moment;
pub mod records;
pub mod words;

pub use calls::*;
pub use downloads::*;
pub use enums::*;
pub use error::*;
pub use events::*;
pub use records::*;
pub use words::*;

// The derives above name `crate::UniFfiTag`, which this defines, so a crate holding uniffi
// types needs a scaffolding of its own even though `Core` and its export live in
// `anibeam-core`. Its namespace is the crate's name: bindings get an `anibeam_contract`
// module beside `anibeam_core`, and the core's exports use these types from it.
uniffi::setup_scaffolding!();

#[cfg(test)]
mod tests {
    use super::*;

    /// A blob saved before rooms existed reads with no name and the default relay.
    #[test]
    fn room_preferences_default_for_old_blobs() {
        let old = r#"{"title_language":"English","library_tab":"All","library_sort":"Alpha","library_direction":"Asc","feed_sort":"Recent"}"#;
        let p: Preferences = serde_json::from_str(old).unwrap();
        assert_eq!(p.room_name, "");
        assert_eq!(p.room_relay, ROOM_RELAY);
        assert_eq!(Preferences::default().room_relay, ROOM_RELAY);
    }

    #[test]
    fn calls_round_trip_through_json_externally_tagged() {
        let call = Call::MarkEpisode {
            series: 3,
            episode: 12.0,
            season: None,
        };
        let json = serde_json::to_value(&call).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "MarkEpisode": { "series": 3, "episode": 12.0 } })
        );
        let back: Call = serde_json::from_value(json).unwrap();
        assert_eq!(back, call);
        let unit: Call = serde_json::from_value(serde_json::json!("ListSources")).unwrap();
        assert_eq!(unit, Call::ListSources);
    }

    #[test]
    fn a_choice_this_build_does_not_know_falls_back() {
        let blob = r#"{"title_language":"English","library_tab":"Series","library_sort":"SomeNewSort","library_direction":"Sideways","feed_sort":"Recent"}"#;
        let p: Preferences = serde_json::from_str(blob).unwrap();
        assert_eq!(p.library_sort, Sort::Alpha);
        assert_eq!(p.library_direction, Direction::Asc);
        assert_eq!(p.library_tab, Tab::Series, "a known value is kept");
        assert_eq!(p.title_language, TitleLanguage::English);
    }

    /// The whole migration for `library_arrange`: a blob written before it
    /// existed reads as Related, and the five values cross the wire as the
    /// shell spells them, "None" included.
    #[test]
    fn library_arrange_defaults_for_old_blobs_and_spells_its_values() {
        let old = r#"{"title_language":"English","library_tab":"Movies","library_sort":"MyScore","library_direction":"Desc","feed_sort":"Upcoming","library_show_watched":true}"#;
        let p: Preferences = serde_json::from_str(old).unwrap();
        assert_eq!(p.library_arrange, Arrange::Related);
        assert!(
            p.library_group_franchises,
            "a blob before the toggle groups"
        );
        assert_eq!(p.library_sort, Sort::MyScore);
        for (a, wire) in [
            (Arrange::Related, "Related"),
            (Arrange::Type, "Type"),
            (Arrange::Genre, "Genre"),
            (Arrange::Season, "Season"),
            (Arrange::WatchState, "WatchState"),
            (Arrange::Flat, "None"),
        ] {
            assert_eq!(serde_json::to_value(a).unwrap(), wire);
            assert_eq!(serde_json::from_value::<Arrange>(wire.into()).unwrap(), a);
        }
        let back: Preferences = serde_json::from_value(
            serde_json::to_value(Preferences {
                library_arrange: Arrange::Flat,
                ..Preferences::default()
            })
            .unwrap(),
        )
        .unwrap();
        assert_eq!(back.library_arrange, Arrange::Flat);
    }
}
