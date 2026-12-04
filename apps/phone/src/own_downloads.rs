//! Downloads, drawn by the platform where it has a page of its own: Material 3 Expressive on
//! Android (`Downloads.kt`, #1698). The data, and what is done to it, stay where
//! `downloads.slint` has them. This puts them in words, and hands what was done back.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use serde_json::{Value, json};
use slint::{Color, ComponentHandle, Model, ModelRc, Weak};

use crate::{AppData, AppWindow, DiskData, DownloadsPlace, FindData, Nav, OwnDownloads, Theme, Tr};

/// Which Downloads page Android shows: the native one, or with `false` the one Slint draws,
/// which is the iPhone's.
const NATIVE: bool = true;

/// AniList is asked once per pause in typing, as `downloads.slint` does.
const PAUSE: Duration = Duration::from_millis(350);

thread_local! {
    static WINDOW: RefCell<Option<Weak<AppWindow>>> = const { RefCell::new(None) };
    static TYPING: slint::Timer = slint::Timer::default();
    /// The field's text came from the keyboard, which has it already.
    static TYPED: RefCell<String> = const { RefCell::new(String::new()) };
    static ON: Cell<bool> = const { Cell::new(false) };
}

/// The platform draws Downloads.
pub fn on() -> bool {
    ON.with(Cell::get)
}

/// Hands the page to the platform, if it draws one. Once, at startup, after the navigation.
pub fn install(window: &AppWindow) {
    if NATIVE && window.get_own_nav() && crate::platform::own_downloads() {
        wire(window);
    }
}

fn wire(window: &AppWindow) {
    ON.with(|on| on.set(true));
    WINDOW.with(|w| *w.borrow_mut() = Some(window.as_weak()));
    let own = window.global::<OwnDownloads>();
    let weak = window.as_weak();
    own.on_place(move |place| {
        if let Some(window) = weak.upgrade() {
            let scale = window.window().scale_factor();
            crate::platform::downloads(&place_words(&place, scale).to_string());
        }
    });
    let weak = window.as_weak();
    own.on_words(move |part| {
        let Some(window) = weak.upgrade() else {
            return Default::default();
        };
        let words = match part {
            0 => look(&window),
            1 => queue(&window),
            2 => disk(&window),
            3 => find(&window),
            4 => lens(&window),
            5 => show(&window),
            _ => releases(&window),
        };
        words.to_string().into()
    });
    own.on_send(|words| crate::platform::downloads(&words));
    own.set_on(true);
}

/// A model's rows, each a dependency of the binding that asks: a row that changes in place
/// asks again, as it would in a `for`.
fn rows<T: 'static>(model: &ModelRc<T>) -> Vec<T> {
    let tracker = model.model_tracker();
    tracker.track_row_count_changes();
    (0..model.row_count())
        .filter_map(|i| {
            tracker.track_row_data_changes(i);
            model.row_data(i)
        })
        .collect()
}

/// Episode squares, a digit each.
fn cubes(codes: &ModelRc<i32>) -> String {
    rows(codes).iter().map(i32::to_string).collect()
}

fn place_words(p: &DownloadsPlace, scale: f32) -> Value {
    let px = |length: f32| (length * scale).round() as i32;
    json!({
        "part": "place",
        "shown": p.shown,
        "covered": p.covered,
        "split": p.split,
        "x": px(p.x),
        "y": px(p.y),
        "width": px(p.width),
        "height": px(p.height),
        "left": px(p.left),
        "rightX": px(p.right_x),
        "right": px(p.right),
        "view": p.view,
        "listOverShow": crate::find::list_over_show(),
        "notifyAsk": p.notify_ask,
    })
}

/// The words that never change by themselves, and the theme's colours that mean something.
fn look(window: &AppWindow) -> Value {
    let t = window.global::<Theme>();
    // Asked for again when the language changes.
    window.global::<Tr>().get_rev();
    let words: serde_json::Map<String, Value> = [
        "dl-title",
        "dl-free-on-phone",
        "dl-search-placeholder",
        "dl-sources",
        "dl-downloading",
        "dl-finished",
        "dl-pause",
        "dl-resume",
        "dl-batch-tag",
        "dl-roll-all",
        "dl-roll-keep",
        "dl-get",
        "dl-pick",
        "common-retry",
        "common-cancel",
        "common-clear",
        "notify-pointer",
        "notify-turn-on",
        "notify-question-title",
        "notify-question-body",
        "notify-card-head",
        "notify-ready-text",
        "notify-allow",
        "notify-not-now",
        "disk-on-phone",
        "disk-watched",
        "disk-not-watched",
        "disk-deleting",
        "disk-delete-watched",
        "disk-hidden-shows",
        "disk-unhide",
        "find-shows",
        "find-what-to-get",
        "find-where",
        "find-has",
        "find-no-sites-title",
        "find-open-more",
        "find-pick-source-title",
        "find-following",
        "find-unfollow-explain",
        "find-stop-following",
        "find-stop-keep",
        "find-stop-delete",
        "find-plan-to-watch",
        "find-episodes-tag",
        "find-download-to",
        "find-follow-new",
        "find-roll-title",
        "find-replace",
        "find-every-release",
        "find-best-fit",
        "find-on-disk",
        "find-get",
        "find-subscribe",
        "find-back-step",
        "find-narrow-placeholder",
    ]
    .into_iter()
    .map(|id| (id.to_string(), tr!(id).into()))
    .collect();
    let sample = tr!("notify-sample-called");
    let argb = |c: Color| c.as_argb_encoded();
    // By the core's codes, as the theme has them.
    let codes = [0, 1, 2, 3, 4, 5, 6, 7];
    let cubes = codes.map(|code| argb(t.invoke_cube(code)));
    let edges = codes.map(|code| argb(t.invoke_cube_edge(code)));
    json!({
        "part": "look",
        "words": words,
        "sampleTitle": tr!("notify-downloading", called = &sample),
        "sampleText": tr!("notify-progress", percent = "30", facts = tr!("notify-sample-facts")),
        "sampleReady": tr!("notify-ready", called = tr!("notify-sample-called-ready")),
        "ok": argb(t.get_ok()),
        "warn": argb(t.get_yellow()),
        "bad": argb(t.get_bad()),
        "moving": argb(t.get_purple()),
        "dim": argb(t.get_dim()),
        "faint": argb(t.get_faint()),
        "cubes": cubes,
        "edges": edges,
    })
}

/// What is moving and what finished, with the figures over them.
fn queue(window: &AppWindow) -> Value {
    let d = window.global::<AppData>();
    let count = |id: &str, n: i32| tr!(id, count = n);
    let (waiting, done) = (d.get_downloading_count(), d.get_finished_count());
    let note = d.get_downloads_note();
    json!({
        "part": "queue",
        "wifi": if d.get_wifi_only() { tr!("dl-wifi-only") } else { tr!("dl-wifi-and-mobile") },
        "rate": if d.get_moving_count() > 0 { d.get_rate_down().to_string() } else { String::new() },
        "moving": count("dl-downloading-count", d.get_moving_count()),
        "free": &*d.get_free_figure(),
        "note": if note.is_empty() { count("dl-queue-note", waiting) } else { note.to_string() },
        "doneNote": count("dl-finished-note", done),
        "notify": d.get_notify(),
        "rows": rows(&d.get_downloads()).iter().map(|r| {
            let cubes = cubes(&r.cubes);
            json!({
                "hash": &*r.hash,
                "show": &*r.show,
                "name": &*r.name,
                "series": r.series,
                "poster": crate::app::poster_file(r.series),
                "initials": &*r.initials,
                "state": &*r.state,
                "what": &*r.what,
                "percent": &*r.percent,
                "progress": r.progress,
                "amount": &*r.amount,
                "speed": &*r.speed,
                "release": &*r.release,
                "tone": r.tone,
                "paused": r.paused,
                "done": r.done,
                "batch": r.batch,
                "files": if cubes.len() > 1 { count("dl-batch-files", cubes.len() as i32) } else { String::new() },
                "cubes": cubes,
                "roll": r.roll,
                "rollLine": &*r.roll_line,
                "rollAhead": r.roll_ahead,
                "rollMax": d.get_roll_max_ahead(),
                "rollLeft": r.roll_left,
                "aheadLine": count("dl-roll-ahead", r.roll_ahead),
                "moreLine": count("dl-roll-more", r.roll_ahead.min(r.roll_left)),
                "allLine": count("dl-roll-all-ask", r.roll_left),
            })
        }).collect::<Vec<_>>(),
    })
}

fn disk(window: &AppWindow) -> Value {
    let d = window.global::<DiskData>();
    json!({
        "part": "disk",
        "shown": d.get_show(),
        "total": &*d.get_total_text(),
        "watched": &*d.get_watched_text(),
        "unwatched": &*d.get_unwatched_text(),
        "share": d.get_watched_share(),
        "canDelete": d.get_can_delete(),
        "busy": d.get_busy(),
        "line": &*d.get_line(),
        "hidden": rows(&d.get_hidden()).iter().map(|h| json!({
            "id": h.id,
            "title": &*h.title,
            "ledger": &*h.ledger,
        })).collect::<Vec<_>>(),
    })
}

/// The field, the sources, what the last search said and the shows that match.
fn find(window: &AppWindow) -> Value {
    let d = window.global::<FindData>();
    let text = d.get_text();
    let found = rows(&d.get_suggestions());
    let note = if d.get_suggesting() {
        tr!("find-suggesting")
    } else if !d.get_suggest_error().is_empty() {
        d.get_suggest_error().to_string()
    } else if found.is_empty() && d.get_suggest_done() {
        tr!("find-suggest-none")
    } else {
        String::new()
    };
    let posters = crate::find::poster_files().found;
    json!({
        "part": "find",
        "typed": TYPED.with(|t| *t.borrow() == *text),
        "text": &*text,
        "sources": rows(&window.global::<AppData>().get_search_sources()).iter().map(|s| json!({
            "name": &*s.name,
            "on": s.enabled,
        })).collect::<Vec<_>>(),
        "line": &*d.get_line(),
        "error": &*d.get_error(),
        "busy": d.get_suggesting(),
        "note": note,
        "found": found.iter().enumerate().map(|(i, s)| json!({
            "title": &*s.title,
            "line": &*s.line,
            "poster": posters.get(i),
            "initials": &*s.initials,
            "library": s.library,
            "cubes": cubes(&s.cubes),
        })).collect::<Vec<_>>(),
    })
}

/// What there is to get, through the lens picked.
fn lens(window: &AppWindow) -> Value {
    let d = window.global::<FindData>();
    let posters = crate::find::poster_files().lens;
    json!({
        "part": "lens",
        "lenses": rows(&d.get_lenses()).iter().map(|l| l.to_string()).collect::<Vec<_>>(),
        "lens": d.get_lens(),
        "line": &*d.get_lens_line(),
        "tiles": rows(&d.get_lens_tiles()).iter().enumerate().map(|(i, t)| json!({
            "title": &*t.title,
            "poster": posters.get(i),
            "initials": &*t.initials,
            "ledger": &*t.ledger,
            "tone": t.ledger_tone,
            "cubes": cubes(&t.cubes),
        })).collect::<Vec<_>>(),
    })
}

/// The open show: who has it, what the source picked has, and the plan.
fn show(window: &AppWindow) -> Value {
    let d = window.global::<FindData>();
    json!({
        "part": "show",
        "title": &*d.get_show_title(),
        "facts": &*d.get_show_facts(),
        "poster": crate::find::poster_files().show,
        "library": cubes(&d.get_library()),
        "libraryLabel": &*d.get_library_label(),
        "status": &*d.get_list_status(),
        "canPlan": d.get_can_plan(),
        "rule": &*d.get_rule_name(),
        "ruleLine": &*d.get_rule_line(),
        "ruleAsk": tr!("find-stop-following-ask", name = &*d.get_rule_name()),
        "busy": d.get_busy(),
        "sources": rows(&d.get_sources()).iter().map(|s| json!({
            "name": &*s.name,
            "state": s.state,
            "line": &*s.line,
        })).collect::<Vec<_>>(),
        "source": d.get_source(),
        "rows": rows(&d.get_rows()).iter().map(|r| json!({
            "label": &*r.label,
            "batch": &*r.batch,
            "meta": &*r.meta,
            "cubes": cubes(&r.cubes),
            "chosen": r.chosen,
        })).collect::<Vec<_>>(),
        "dropped": &*d.get_dropped(),
        "plan": &*d.get_plan(),
        "planDetail": &*d.get_plan_detail(),
        "go": &*d.get_go_text(),
        "canGo": d.get_can_go(),
        "canFollow": d.get_can_follow(),
        "follow": d.get_follow(),
        "canRoll": d.get_can_roll(),
        "rolling": d.get_rolling(),
        "rollLine": &*d.get_roll_line(),
        "canReplace": d.get_has_had(),
        "replace": d.get_replace(),
        "targets": rows(&d.get_targets()).iter().map(|t| t.to_string()).collect::<Vec<_>>(),
        "target": d.get_target(),
    })
}

/// The release list, with the ways to narrow it.
fn releases(window: &AppWindow) -> Value {
    let d = window.global::<FindData>();
    let notes = rows(&d.get_release_notes());
    let found = rows(&d.get_releases());
    json!({
        "part": "releases",
        "title": &*d.get_text(),
        "count": tr!("find-releases", count = found.len()),
        "all": tr!("find-get-all", count = found.len()),
        "bestFit": d.get_best_fit(),
        "bestLine": &*d.get_best_fit_line(),
        "canUndo": d.get_can_undo(),
        "groups": rows(&d.get_groups()).iter().map(|g| json!({
            "label": &*g.label,
            "count": g.count,
        })).collect::<Vec<_>>(),
        "rows": found.iter().enumerate().map(|(i, r)| json!({
            "title": &*r.title,
            "facts": &*r.facts,
            "note": notes.get(i).map(|n| &**n).unwrap_or_default(),
            "best": r.best,
            "onDisk": r.on_disk,
            "other": &*r.other_on_disk,
            "dead": r.tone == 2,
        })).collect::<Vec<_>>(),
    })
}

/// Something was done on the page, named as `Downloads.kt` names it. Called on the UI loop.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn acted(what: &str, a: i32, b: i32, c: i32, words: &str) {
    // Out of the borrow before anything runs in the window.
    let window = WINDOW.with(|w| w.borrow().as_ref().and_then(Weak::upgrade));
    let Some(window) = window else { return };
    let find = window.global::<FindData>();
    let app = window.global::<AppData>();
    let disk = window.global::<DiskData>();
    let on = a != 0;
    match what {
        "typed" => {
            TYPED.with(|t| *t.borrow_mut() = words.to_string());
            find.set_text(words.into());
            find.set_suggest_done(false);
            let weak = window.as_weak();
            TYPING.with(|t| {
                t.start(slint::TimerMode::SingleShot, PAUSE, move || {
                    if let Some(window) = weak.upgrade() {
                        let find = window.global::<FindData>();
                        find.invoke_suggest(find.get_text());
                    }
                })
            });
        }
        "search" => {
            TYPING.with(slint::Timer::stop);
            TYPED.with(|t| *t.borrow_mut() = words.to_string());
            find.set_text(words.into());
            find.invoke_search(words.into());
        }
        "sites" => {
            window.global::<crate::Settings>().invoke_open(3, "".into());
            window.global::<Nav>().set_page(3);
        }
        "torrent" => app.invoke_torrent_action(words.into(), a),
        "roll" => app.invoke_roll_action(a, b, c),
        "series" if a >= 0 => app.invoke_open_series(a),
        "notify" => {
            app.set_notify_ask(false);
            if on {
                app.invoke_allow_notifications();
            }
        }
        "delete" => disk.invoke_ask(0),
        "unhide" => disk.invoke_unhide(a),
        "found" => find.invoke_pick_suggestion(a),
        "lens" => find.invoke_pick_lens(a),
        "tile" => find.invoke_open_tile(a),
        "source" => find.invoke_fetch(a),
        "row" => find.invoke_pick_row(a),
        "cube" => find.invoke_toggle_cube(a, b),
        "follow" => find.invoke_set_follow(on),
        "rolling" => find.invoke_set_rolling(on),
        "replace" => find.invoke_set_replace(on),
        "target" => find.invoke_set_target(a),
        "go" => find.invoke_go(),
        "every" => find.invoke_list_all(),
        "unfollow" => find.invoke_unfollow(on),
        "plan" => find.invoke_plan_to_watch(),
        "group" => find.invoke_apply_group(a),
        "best" => find.invoke_apply_best_fit(),
        "narrow" => find.invoke_apply_narrow(words.into()),
        "undo" => find.invoke_undo(),
        "release" => find.invoke_download_release(a),
        "all" => find.invoke_download_all(),
        "subscribe" => find.invoke_subscribe(),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use slint::VecModel;

    use super::*;
    use crate::{DownloadRow, FindData};

    /// The parts said since the last call.
    fn said(heard: &Rc<RefCell<Vec<String>>>) -> Vec<String> {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
        let parts = std::mem::take(&mut *heard.borrow_mut());
        parts
            .iter()
            .map(|words| {
                let v: Value = serde_json::from_str(words).unwrap();
                v["part"].as_str().unwrap().to_string()
            })
            .collect()
    }

    #[test]
    fn a_change_says_only_the_part_it_is_in() {
        i_slint_backend_testing::init_no_event_loop();
        let window = AppWindow::new().unwrap();
        wire(&window);
        let heard = Rc::new(RefCell::new(Vec::new()));
        let all = heard.clone();
        window
            .global::<OwnDownloads>()
            .on_send(move |words| all.borrow_mut().push(words.into()));
        let rows = Rc::new(VecModel::from(vec![DownloadRow {
            hash: "a".into(),
            ..Default::default()
        }]));
        let data = window.global::<AppData>();
        data.set_onboarding(false);
        data.set_downloads(rows.clone().into());
        window.global::<Nav>().set_page(2);
        assert_eq!(
            said(&heard),
            ["look", "queue", "disk", "find", "lens", "show", "releases"]
        );

        data.set_rate_down("2 MB/s".into());
        data.set_moving_count(1);
        assert_eq!(said(&heard), ["queue"]);
        rows.set_row_data(
            0,
            DownloadRow {
                hash: "a".into(),
                progress: 0.5,
                ..Default::default()
            },
        );
        assert_eq!(said(&heard), ["queue"]);
        window.global::<FindData>().set_lens(2);
        assert_eq!(said(&heard), ["lens"]);
        assert!(said(&heard).is_empty());

        window.global::<Nav>().set_page(0);
        data.set_rate_down("3 MB/s".into());
        assert!(said(&heard).is_empty());
    }
}
