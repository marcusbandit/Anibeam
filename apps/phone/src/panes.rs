//! The rows of Source lists and Activity for the platform's settings (`Settings.kt`), which
//! are as long as what they hold. `own.slint` describes the other pages.

use std::cell::Cell;

use serde_json::{Value, json};
use slint::{ComponentHandle, Model};

use crate::told::{Day, Told};
use crate::{ActivityData, AppData, AppWindow, RepoData, RowKind};

pub const SITES: i32 = 3;
pub const ACTIVITY: i32 = 10;

// What a row's id starts at; a row's own buttons follow it.
const REPO: i32 = 3100;
const FEED: i32 = 3500;
const VALUE: i32 = 3600;
const HELP: i32 = 3700;
const SITE: i32 = 4000;
const LINE: i32 = 10_000;
const SHOW: i32 = 100_000;

/// The log's rows the page gets, newest first.
const LINES: usize = 400;

thread_local! {
    /// Activity shows the log rather than what happened.
    static LOG: Cell<bool> = const { Cell::new(false) };
}

fn head(label: String) -> Value {
    json!({ "kind": RowKind::Head, "label": label })
}

fn link(id: i32, label: String) -> Value {
    json!({ "kind": RowKind::Link, "id": id, "label": label })
}

fn fact(label: &str, warn: bool) -> Value {
    json!({ "kind": RowKind::Fact, "label": label, "warn": warn })
}

/// `empty` is read while nothing is typed.
fn field(id: i32, label: String, value: &str, empty: String) -> Value {
    json!({ "kind": RowKind::Field, "id": id, "label": label, "value": value, "options": [empty] })
}

/// Side by side, each an id further on; the last is what they are for.
fn buttons(id: i32, options: &[String], busy: bool) -> Value {
    json!({ "kind": RowKind::Buttons, "id": id, "options": options, "on": busy })
}

/// What `section` shows, for those described here.
pub fn rows(window: &AppWindow, section: i32) -> Vec<Value> {
    match section {
        SITES => sites(&window.global::<RepoData>(), &window.global::<AppData>()),
        ACTIVITY => activity(&window.global::<ActivityData>()),
        _ => Vec::new(),
    }
}

fn sites(d: &RepoData, app: &AppData) -> Vec<Value> {
    let mut out = Vec::new();
    let busy = d.get_busy();
    if d.get_previewing() {
        out.push(head(tr!("repos-trust-title")));
        out.push(json!({
            "kind": RowKind::Fact,
            "label": format!("{}  {}", d.get_preview_name(), adult(d.get_preview_nsfw())).trim(),
            "value": format!("{}\n{}", d.get_preview_url(), d.get_preview_line()),
        }));
        out.push(json!({
            "kind": RowKind::Fact,
            "label": tr!("repos-fingerprint"),
            "value": &*d.get_preview_fingerprint(),
        }));
        out.push(fact(&tr!("repos-trust-warning"), true));
        out.push(buttons(
            3001,
            &[tr!("common-cancel"), tr!("repos-trust")],
            busy,
        ));
        out.push(head(String::new()));
    }
    for (i, e) in d.get_endpoints().iter().enumerate() {
        let id = SITE + 8 * i as i32;
        let asking = d.get_asking() && d.get_asking_index() == i as i32;
        let editing = d.get_editing_index() == i as i32;
        let mut value = vec![e.line.to_string()];
        value.extend(
            [(&e.health, true), (&e.note, e.warn && !asking)]
                .into_iter()
                .filter(|(line, shown)| *shown && !line.is_empty())
                .map(|(line, _)| line.to_string()),
        );
        let mut actions = Vec::new();
        if e.installed && !asking && !editing {
            if !e.update.is_empty() {
                actions.push(link(id + 1, e.update.to_string()));
            }
            if e.editable {
                actions.push(link(id + 2, tr!("dates-change")));
            }
            actions.push(link(id + 3, tr!("common-remove")));
        }
        out.push(json!({
            "kind": RowKind::Site,
            "id": id,
            "label": &*e.name,
            "value": value.join("\n"),
            "tag": adult(e.nsfw),
            "on": e.enabled,
            "warn": e.installed && e.warn || !e.health.is_empty() && !e.health_ok,
            // Its switch when it has none to press.
            "options": if e.installed || asking { vec![] } else { vec![tr!("repos-install")] },
            "actions": actions,
        }));
        if asking {
            ask(d, &mut out, busy);
        }
        if editing {
            out.push(field(
                3020,
                tr!("repos-name-placeholder"),
                &d.get_edit_name(),
                String::new(),
            ));
            out.push(field(
                3021,
                tr!("settings-downloads-address"),
                &d.get_edit_url(),
                tr!("repos-url-placeholder"),
            ));
            if !d.get_edit_error().is_empty() {
                out.push(fact(&d.get_edit_error(), true));
            }
            if !d.get_edit_keys().is_empty() {
                out.push(link(
                    3024,
                    tr!("repos-change-its", keys = d.get_edit_keys().as_str()),
                ));
            }
            out.push(buttons(
                3022,
                &[tr!("common-cancel"), tr!("common-save")],
                false,
            ));
        }
    }
    let repos = d.get_repos();
    out.push(head(String::new()));
    if repos.row_count() > 0 {
        out.push(link(3005, tr!("repos-check-repos")));
    }
    if d.get_on_count() > 0 {
        out.push(if d.get_checking() {
            fact(&tr!("common-checking"), false)
        } else {
            link(3006, tr!("repos-check-sites"))
        });
    }
    out.push(head(tr!("repos-add-title")));
    for (i, r) in repos.iter().enumerate() {
        let id = REPO + 2 * i as i32;
        out.push(json!({
            "kind": RowKind::Site,
            "id": id,
            "label": &*r.name,
            "value": if r.error.is_empty() { &*r.url } else { &*r.error },
            "tag": adult(r.nsfw),
            "warn": !r.error.is_empty(),
            "actions": [link(id + 1, tr!("common-remove"))],
        }));
    }
    out.push(field(
        3003,
        tr!("settings-downloads-address"),
        &d.get_url(),
        tr!("repos-index-placeholder"),
    ));
    if !d.get_error().is_empty() {
        out.push(fact(&d.get_error(), true));
    }
    out.push(buttons(
        3004,
        &[if busy {
            tr!("common-checking")
        } else {
            tr!("repos-add-repo")
        }],
        busy,
    ));
    out.push(head(tr!("repos-add-site-label")));
    out.push(field(
        3010,
        tr!("repos-name-placeholder"),
        &d.get_custom_name(),
        String::new(),
    ));
    out.push(field(
        3011,
        tr!("settings-downloads-address"),
        &d.get_custom_url(),
        tr!("repos-url-placeholder"),
    ));
    if !d.get_custom_error().is_empty() {
        out.push(fact(&d.get_custom_error(), true));
    }
    out.push(buttons(3012, &[tr!("repos-add-site")], false));
    let feeds = app.get_sources();
    if feeds.row_count() > 0 {
        out.push(head(tr!("more-set-feeds")));
    }
    for (i, f) in feeds.iter().enumerate() {
        let id = FEED + 2 * i as i32;
        out.push(json!({
            "kind": RowKind::Site,
            "id": id,
            "label": &*f.name,
            "value": &*f.url,
            "actions": [link(id + 1, tr!("common-remove"))],
        }));
    }
    out
}

/// What a site needs to be told, under it.
fn ask(d: &RepoData, out: &mut Vec<Value>, busy: bool) {
    if !d.get_asking_note().is_empty() && d.get_asking_kind() == 1 {
        out.push(fact(&d.get_asking_note(), true));
    }
    for (i, f) in d.get_fields().iter().enumerate() {
        let i = i as i32;
        let mut row = field(
            VALUE + i,
            f.label.to_string(),
            &crate::repos::typed(i),
            f.help.to_string(),
        );
        row["secret"] = f.secret.into();
        out.push(row);
        if !f.help_url.is_empty() {
            out.push(link(
                HELP + i,
                tr!("repos-open-link", url = f.help_url.as_str()),
            ));
        }
    }
    if !d.get_asking_error().is_empty() {
        out.push(fact(&d.get_asking_error(), true));
    }
    let done = match d.get_asking_kind() {
        _ if busy => "repos-saving",
        0 => "repos-install",
        1 => "repos-update",
        _ => "common-save",
    };
    out.push(buttons(3030, &[tr!("common-cancel"), tr!(done)], busy));
}

fn adult(yes: bool) -> &'static str {
    if yes { "18+" } else { "" }
}

fn activity(d: &ActivityData) -> Vec<Value> {
    let log = LOG.get();
    let mut out = vec![json!({
        "kind": RowKind::Choice,
        "id": 3040,
        "at": i32::from(log),
        "options": [tr!("more-activity"), tr!("phone-activity-log")],
    })];
    if !log {
        crate::activity::told(|t, card| out.push(told(t, card)));
        if out.len() == 1 && d.get_loaded() {
            out.push(fact(&tr!("activity-nothing-yet"), false));
        }
        return out;
    }
    let lines = d.get_rows();
    out.push(json!({
        "kind": RowKind::Choice,
        "id": 3041,
        "at": i32::from(d.get_problems_only()),
        "options": [tr!("activity-everything"), tr!("activity-problems")],
    }));
    if lines.row_count() == 0 {
        let none = if d.get_problems_only() {
            "activity-no-problems"
        } else {
            "activity-nothing-yet"
        };
        out.push(fact(&tr!(none), false));
        return out;
    }
    out.push(head(String::new()));
    out.push(link(3042, tr!("common-copy")));
    out.push(json!({
        "kind": RowKind::Ask,
        "id": 3043,
        "label": tr!("common-clear"),
        "options": [tr!("activity-clear-every-line"), tr!("common-clear"), tr!("common-cancel")],
    }));
    out.push(head(String::new()));
    out.extend(lines.iter().take(LINES).enumerate().map(|(i, l)| {
        json!({
            "kind": RowKind::Log,
            "id": LINE + i as i32,
            "label": &*l.msg,
            "value": &*l.time,
            "tag": match l.count {
                _ if l.fold => tr!("activity-fold"),
                0 | 1 => String::new(),
                n => format!("×{n}"),
            },
            "warn": l.level > 0,
        })
    }));
    out
}

fn told(t: &Told, card: Option<&crate::activity::Card>) -> Value {
    match t {
        Told::Day(date) => {
            let days = (chrono::Local::now().date_naive() - *date).num_days();
            head(match days {
                0 => tr!("cal-today"),
                1 => tr!("cal-yesterday"),
                _ => anibeam_companion::format::day(*date, "cal-day-full", "%A %-d %B"),
            })
        }
        Told::Problem(line) => fact(line, true),
        Told::Show(d) => json!({
            "kind": RowKind::Show,
            "id": SHOW + d.series as i32,
            "label": card.map_or(d.title.as_str(), |c| c.title.as_str()),
            "value": facts(d).join("\n"),
            "tag": d.score.filter(|s| *s > 0.0).map(crate::listmove::score),
            "poster": card.map(|c| c.poster.as_str()),
            "seen": d.seen,
            "high": card.map_or(0, |c| c.episodes),
        }),
    }
}

fn facts(d: &Day) -> Vec<String> {
    use anibeam_core::ListStatus::*;
    let mut out = Vec::new();
    match d.seen.as_slice() {
        [] => {}
        [one] => out.push(tr!("phone-activity-watched", episode = *one)),
        [first, .., last] if (last - first) as usize == d.seen.len() - 1 => {
            out.push(tr!("phone-activity-run", first = *first, last = *last));
        }
        more => {
            let list: Vec<_> = more.iter().map(u32::to_string).collect();
            out.push(tr!("phone-activity-list", list = list.join(", ")));
        }
    }
    if let Some(list) = d.list {
        let list = tr!(match list {
            Watching => "status-watching",
            Planning => "status-planning",
            Completed => "status-completed",
            Paused => "status-on-hold",
            Dropped => "status-dropped",
            Repeating => "status-rewatching",
        });
        out.push(tr!("phone-activity-moved", list = list));
    }
    if let Some(episode) = d.out {
        out.push(tr!("phone-activity-out", episode = episode));
    }
    if d.added > 0 {
        out.push(tr!("activity-column-downloads", count = d.added));
    }
    out
}

/// Something was done to one of these rows.
pub fn acted(window: &AppWindow, id: i32, at: f32, words: &str) {
    let d = window.global::<RepoData>();
    let app = window.global::<AppData>();
    let log = window.global::<ActivityData>();
    let on = at == 1.0;
    match id {
        3001 => d.invoke_cancel(),
        3002 => d.invoke_trust(),
        3003 => d.set_url(words.into()),
        3004 => d.invoke_add(d.get_url()),
        3005 => d.invoke_refresh(),
        3006 => d.invoke_check(),
        3010 => d.set_custom_name(words.into()),
        3011 => d.set_custom_url(words.into()),
        3012 if !d.get_custom_name().is_empty() && !d.get_custom_url().is_empty() => {
            d.invoke_add_custom(d.get_custom_name(), d.get_custom_url());
        }
        3020 => d.set_edit_name(words.into()),
        3021 => d.set_edit_url(words.into()),
        3022 => d.invoke_close_edit(),
        3023 => d.invoke_save_edit(),
        3024 => d.invoke_change_values(),
        3030 => d.invoke_dismiss(),
        3031 => d.invoke_confirm(),
        3040 => LOG.set(on),
        3041 => {
            log.set_problems_only(on);
            log.invoke_filter(on);
        }
        3042 => log.invoke_copy_all(),
        3043 => log.invoke_clear(),
        REPO..FEED => d.invoke_remove_repo((id - REPO) / 2),
        FEED..VALUE => app.invoke_remove_source((id - FEED) / 2),
        VALUE..HELP => d.invoke_set_value(id - VALUE, words.into()),
        HELP..SITE => {
            if let Some(f) = d.get_fields().row_data((id - HELP) as usize) {
                d.invoke_open_link(f.help_url);
            }
        }
        SITE..LINE => {
            let i = (id - SITE) / 8;
            let installed = d
                .get_endpoints()
                .row_data(i as usize)
                .is_some_and(|e| e.installed);
            match (id - SITE) % 8 {
                0 if installed => d.invoke_toggle(i),
                2 => d.invoke_open(i),
                3 => d.invoke_remove_endpoint(i),
                _ => d.invoke_act(i),
            }
        }
        LINE..SHOW => {
            let i = id - LINE;
            match log.get_rows().row_data(i as usize) {
                Some(l) if l.fold => log.invoke_fold(i),
                Some(l) if l.count > 1 => log.invoke_expand(i),
                _ => log.invoke_copy_line(i),
            }
        }
        _ if id >= SHOW => app.invoke_open_series(id - SHOW),
        _ => {}
    }
    crate::nav::again();
}
