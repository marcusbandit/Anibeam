//! Theme: the singleton QML reads colours and the theme settings from. The engine pushes
//! resolutions through the Qt thread; the pick* invokables write settings through the
//! engine and apply the result at once, so a switch never waits on a file watcher.

use core::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QColor, QJsonArray, QJsonObject, QJsonValue, QMap, QMapPair_QString_QVariant, QString, QVariant,
};
use tokio::sync::mpsc;

use crate::theme::base16::Theme as ThemeFile;
use crate::theme::colour::Rgb;
use crate::theme::config::{
    AppIcon, Density, GridStyle, ModeSetting, Poster, Source, TextSize, ThemeSettings,
};
use crate::theme::engine::{Resolved, resolve, theme_palette};
use crate::theme::{Base16Theme, Mode, Palette, Steps, format_hue, own, status_hue, tokens};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
        include!("cxx-qt-lib/qjsonarray.h");
        type QJsonArray = cxx_qt_lib::QJsonArray;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(QString, mode)]
        #[qproperty(QString, source)]
        #[qproperty(QString, density)]
        #[qproperty(QString, poster)]
        #[qproperty(QString, corners)]
        #[qproperty(QString, theme_dark)]
        #[qproperty(QString, theme_light)]
        #[qproperty(QString, resolved_mode)]
        #[qproperty(QString, source_label)]
        #[qproperty(bool, contrast)]
        #[qproperty(QMap_QString_QVariant, dark)]
        #[qproperty(QMap_QString_QVariant, light)]
        #[qproperty(QMap_QString_QVariant, desktop_dark)]
        #[qproperty(QMap_QString_QVariant, desktop_light)]
        #[qproperty(bool, desktop_known)]
        #[qproperty(QJsonArray, themes)]
        #[qproperty(f64, density_factor)]
        #[qproperty(i32, poster_width)]
        #[qproperty(f64, smoothing)]
        #[qproperty(bool, ready)]
        #[qproperty(bool, reduced_motion)]
        #[qproperty(QString, app_icon)]
        #[qproperty(QString, text_size)]
        #[qproperty(f64, text_scale)]
        #[qproperty(QString, grid_style)]
        type Theme = super::ThemeRust;

        #[qinvokable]
        fn pick_mode(self: Pin<&mut Self>, mode: &QString);
        #[qinvokable]
        fn pick_source(self: Pin<&mut Self>, source: &QString);
        #[qinvokable]
        fn pick_density(self: Pin<&mut Self>, density: &QString);
        #[qinvokable]
        fn pick_poster(self: Pin<&mut Self>, poster: &QString);
        #[qinvokable]
        fn pick_theme(self: Pin<&mut Self>, mode: &QString, stem: &QString);
        #[qinvokable]
        fn pick_reduced_motion(self: Pin<&mut Self>, on: bool);
        #[qinvokable]
        fn pick_text_size(self: Pin<&mut Self>, size: &QString);
        #[qinvokable]
        fn pick_app_icon(self: Pin<&mut Self>, icon: &QString);
        #[qinvokable]
        fn pick_grid_style(self: Pin<&mut Self>, style: &QString);
        #[qinvokable]
        fn derive_theme(self: &Self, bg: &QString, accent: &QString) -> QString;
        #[qinvokable]
        fn try_theme(self: Pin<&mut Self>, mode: &QString, colours: &QString);
        #[qinvokable]
        fn stop_trying(self: Pin<&mut Self>);
        #[qinvokable]
        fn save_theme(
            self: Pin<&mut Self>,
            name: &QString,
            mode: &QString,
            colours: &QString,
            replaces: &QString,
        ) -> bool;
        #[qinvokable]
        fn delete_theme(self: Pin<&mut Self>, stem: &QString) -> bool;
        #[qinvokable]
        fn format_hue(self: &Self, format: &QString) -> QString;
        #[qinvokable]
        fn status_hue(self: &Self, status: &QString) -> QString;
    }

    impl cxx_qt::Threading for Theme {}
    impl cxx_qt::Initialize for Theme {}
}

pub struct ThemeRust {
    mode: QString,
    source: QString,
    density: QString,
    poster: QString,
    corners: QString,
    theme_dark: QString,
    theme_light: QString,
    resolved_mode: QString,
    source_label: QString,
    contrast: bool,
    dark: QMap<QMapPair_QString_QVariant>,
    light: QMap<QMapPair_QString_QVariant>,
    desktop_dark: QMap<QMapPair_QString_QVariant>,
    desktop_light: QMap<QMapPair_QString_QVariant>,
    desktop_known: bool,
    themes: QJsonArray,
    density_factor: f64,
    poster_width: i32,
    smoothing: f64,
    ready: bool,
    reduced_motion: bool,
    app_icon: QString,
    text_size: QString,
    text_scale: f64,
    grid_style: QString,
    resolved: Option<Resolved>,
    /// The theme being made, worn by the whole app until it is saved or dropped
    draft: Option<Base16Theme>,
    commands: Option<mpsc::UnboundedSender<ThemeSettings>>,
    /// The settings last sent to the engine, until it answers them
    asked: Option<ThemeSettings>,
}

impl Default for ThemeRust {
    fn default() -> Self {
        ThemeRust {
            mode: QString::from("system"),
            source: QString::from("theme"),
            density: QString::from("normal"),
            poster: QString::from("m"),
            corners: QString::from("plain"),
            theme_dark: QString::from("anibeam-dark"),
            theme_light: QString::from("anibeam-light"),
            resolved_mode: QString::from("dark"),
            source_label: QString::default(),
            contrast: false,
            dark: QMap::default(),
            light: QMap::default(),
            desktop_dark: QMap::default(),
            desktop_light: QMap::default(),
            desktop_known: false,
            themes: QJsonArray::default(),
            density_factor: 1.0,
            poster_width: 180,
            smoothing: 0.0,
            ready: false,
            reduced_motion: false,
            app_icon: QString::default(),
            text_size: QString::from("normal"),
            text_scale: 1.0,
            grid_style: QString::from("compact"),
            resolved: None,
            draft: None,
            commands: None,
            asked: None,
        }
    }
}

fn qcolour(c: crate::theme::colour::Rgb) -> QColor {
    let (r, g, b) = c.bytes();
    QColor::from_rgb(i32::from(r), i32::from(g), i32::from(b))
}

fn colour_map(p: &Palette) -> QMap<QMapPair_QString_QVariant> {
    let mut m = QMap::<QMapPair_QString_QVariant>::default();
    for name in Palette::NAMES {
        let c = p.get(name).expect("every name resolves");
        let key = name.replace('.', "_");
        m.insert(QString::from(&key), QVariant::from(&qcolour(c)));
    }
    m
}

/// A palette as hex strings by token name, the shape a theme's tile in Settings draws from.
fn colour_json(p: &Palette) -> QJsonObject {
    let mut o = QJsonObject::default();
    for name in Palette::NAMES {
        let c = p.get(name).expect("every name resolves");
        o.insert(
            &QString::from(&name.replace('.', "_")),
            &QJsonValue::from(&QString::from(&c.to_hex())),
        );
    }
    o
}

fn theme_mode(mode: &QString) -> Option<Mode> {
    match mode.to_string().as_str() {
        "dark" => Some(Mode::Dark),
        "light" => Some(Mode::Light),
        _ => None,
    }
}

impl cxx_qt::Initialize for qobject::Theme {
    fn initialize(mut self: Pin<&mut Self>) {
        let (tx, rx) = mpsc::unbounded_channel();
        self.as_mut().rust_mut().commands = Some(tx);
        let qt = self.qt_thread();
        let paths = crate::runtime::paths().clone();
        crate::runtime::runtime().spawn(crate::theme::engine::run(
            paths,
            move |resolved: Resolved| {
                qt.queue(move |theme: Pin<&mut qobject::Theme>| theme.answer(resolved))
                    .ok();
            },
            rx,
        ));
    }
}

impl qobject::Theme {
    /// What the engine found. An answer to settings from before the last change is old: the
    /// window already wears the new ones, and their own answer is on its way.
    fn answer(mut self: Pin<&mut Self>, r: Resolved) {
        if let Some(asked) = &self.as_ref().asked {
            if *asked != r.inputs.settings {
                return;
            }
            self.as_mut().rust_mut().asked = None;
        }
        self.apply(r);
    }

    /// Runs on the Qt thread: every property from one resolution.
    pub fn apply(mut self: Pin<&mut Self>, r: Resolved) {
        let s = &r.inputs.settings;
        self.as_mut().set_mode(QString::from(s.mode.as_str()));
        self.as_mut().set_source(QString::from(s.source.as_str()));
        self.as_mut().set_density(QString::from(s.density.as_str()));
        self.as_mut().set_poster(QString::from(s.poster.as_str()));
        self.as_mut().set_corners(QString::from(s.corners.as_str()));
        self.as_mut().set_theme_dark(QString::from(&s.theme_dark));
        self.as_mut().set_theme_light(QString::from(&s.theme_light));
        self.as_mut().set_density_factor(s.density.factor());
        self.as_mut().set_poster_width(s.poster.width());
        self.as_mut().set_smoothing(s.corners.smoothing());
        self.as_mut().set_reduced_motion(s.reduced_motion);
        self.as_mut()
            .set_text_size(QString::from(s.text_size.as_str()));
        self.as_mut().set_text_scale(s.text_size.factor());
        self.as_mut()
            .set_grid_style(QString::from(s.grid_style.as_str()));
        let icon = QString::from(s.icon.as_str());
        if self.as_ref().app_icon() != &icon {
            crate::bridge::helpers::ffi::set_window_icon(&QString::from(&crate::app_icon::qrc(
                s.icon,
            )));
            crate::app_icon::install(s.icon);
            self.as_mut().set_app_icon(icon);
        }
        self.as_mut().set_contrast(r.inputs.portal.contrast);
        let mut themes = QJsonArray::default();
        for t in &r.inputs.themes {
            let mut o = QJsonObject::default();
            o.insert(
                &QString::from("stem"),
                &QJsonValue::from(&QString::from(t.stem())),
            );
            o.insert(
                &QString::from("name"),
                &QJsonValue::from(&QString::from(t.name())),
            );
            o.insert(
                &QString::from("mode"),
                &QJsonValue::from(&QString::from(t.mode().as_str())),
            );
            let colours = theme_palette(t, t.mode(), r.inputs.portal.contrast);
            o.insert(
                &QString::from("colours"),
                &QJsonValue::from(&colour_json(&colours)),
            );
            if let ThemeFile::Base16(b) = t
                && b.own
            {
                o.insert(
                    &QString::from("slots"),
                    &QJsonValue::from(&QString::from(
                        &own::slots_json(&own::editable(b)).to_string(),
                    )),
                );
            }
            themes.append(&QJsonValue::from(&o));
        }
        self.as_mut().set_themes(themes);
        self.as_mut().set_desktop_dark(colour_map(&r.desktop_dark));
        self.as_mut()
            .set_desktop_light(colour_map(&r.desktop_light));
        self.as_mut().set_desktop_known(r.desktop_known);
        self.as_mut().rust_mut().resolved = Some(r);
        self.as_mut().paint();
        self.as_mut().set_ready(true);
    }

    /// The colours the app wears: the resolution's, with the theme being made over them.
    fn paint(mut self: Pin<&mut Self>) {
        let Some(r) = self.as_ref().resolved.clone() else {
            return;
        };
        let (mut dark, mut light, mut mode) = (r.dark, r.light, r.mode);
        if let Some(t) = &self.as_ref().draft {
            mode = t.mode();
            let tried = tokens::from_base16(t, r.inputs.portal.contrast, &Steps::default());
            match mode {
                Mode::Dark => dark = tried,
                Mode::Light => light = tried,
            }
        }
        self.as_mut().set_dark(colour_map(&dark));
        self.as_mut().set_light(colour_map(&light));
        let current = match mode {
            Mode::Dark => &dark,
            Mode::Light => &light,
        };
        self.as_mut()
            .set_source_label(QString::from(&current.source_label));
        self.as_mut()
            .set_resolved_mode(QString::from(mode.as_str()));
        crate::bridge::helpers::ffi::set_app_palette(
            &qcolour(current.bg),
            &qcolour(current.text),
            &qcolour(current.surface_sunken),
            &qcolour(current.accent),
            &qcolour(current.accent_text),
            &qcolour(current.surface_raised),
            &qcolour(current.text),
        );
    }

    fn change(self: Pin<&mut Self>, edit: impl FnOnce(&mut ThemeSettings)) {
        self.change_all(|s, _| edit(s))
    }

    /// The settings and the list of themes at once, for a theme that comes or goes: the page
    /// shows it now, and the watcher finds the same when it reads the folder.
    fn change_all(
        mut self: Pin<&mut Self>,
        edit: impl FnOnce(&mut ThemeSettings, &mut Vec<ThemeFile>),
    ) {
        let Some(mut r) = self.as_ref().resolved.clone() else {
            return;
        };
        edit(&mut r.inputs.settings, &mut r.inputs.themes);
        // The engine first: drawing the page takes a moment, and a watcher that woke in it
        // would answer with the settings from before
        if let Some(tx) = &self.as_ref().commands
            && tx.send(r.inputs.settings.clone()).is_ok()
        {
            self.as_mut().rust_mut().asked = Some(r.inputs.settings.clone());
        }
        let fresh = resolve(r.inputs);
        self.as_mut().apply(fresh);
    }

    pub fn pick_mode(self: Pin<&mut Self>, mode: &QString) {
        if let Some(m) = ModeSetting::parse(&mode.to_string()) {
            self.change(|s| s.mode = m)
        }
    }
    pub fn pick_source(self: Pin<&mut Self>, source: &QString) {
        if let Some(v) = Source::parse(&source.to_string()) {
            self.change(|s| s.source = v)
        }
    }
    pub fn pick_density(self: Pin<&mut Self>, density: &QString) {
        if let Some(v) = Density::parse(&density.to_string()) {
            self.change(|s| s.density = v)
        }
    }
    pub fn pick_poster(self: Pin<&mut Self>, poster: &QString) {
        if let Some(v) = Poster::parse(&poster.to_string()) {
            self.change(|s| s.poster = v)
        }
    }
    pub fn pick_theme(self: Pin<&mut Self>, mode: &QString, stem: &QString) {
        let stem = stem.to_string();
        match mode.to_string().as_str() {
            "dark" => self.change(|s| s.theme_dark = stem),
            "light" => self.change(|s| s.theme_light = stem),
            _ => {}
        }
    }
    pub fn pick_reduced_motion(self: Pin<&mut Self>, on: bool) {
        self.change(|s| s.reduced_motion = on)
    }
    pub fn pick_text_size(self: Pin<&mut Self>, size: &QString) {
        if let Some(v) = TextSize::parse(&size.to_string()) {
            self.change(|s| s.text_size = v)
        }
    }
    pub fn pick_app_icon(self: Pin<&mut Self>, icon: &QString) {
        if let Some(v) = AppIcon::parse(&icon.to_string()) {
            self.change(|s| s.icon = v)
        }
    }
    pub fn pick_grid_style(self: Pin<&mut Self>, style: &QString) {
        if let Some(v) = GridStyle::parse(&style.to_string()) {
            self.change(|s| s.grid_style = v)
        }
    }
    /// The sixteen slots, as JSON, from the two colours a person picks; "" when one is none.
    pub fn derive_theme(&self, bg: &QString, accent: &QString) -> QString {
        match (Rgb::hex(&bg.to_string()), Rgb::hex(&accent.to_string())) {
            (Some(bg), Some(accent)) => {
                QString::from(&own::slots_json(&own::derive(bg, accent)).to_string())
            }
            _ => QString::default(),
        }
    }
    /// Wear a theme that is not saved. Nothing is written, and the settings stay as they are.
    pub fn try_theme(mut self: Pin<&mut Self>, mode: &QString, colours: &QString) {
        if let (Some(m), Some(p)) = (theme_mode(mode), own::slots_from_json(&colours.to_string())) {
            self.as_mut().rust_mut().draft = Some(own::theme("", "", m, p));
            self.paint();
        }
    }
    pub fn stop_trying(mut self: Pin<&mut Self>) {
        if self.as_mut().rust_mut().draft.take().is_some() {
            self.paint();
        }
    }
    /// Save a theme and wear it. False when the file could not be written.
    pub fn save_theme(
        self: Pin<&mut Self>,
        name: &QString,
        mode: &QString,
        colours: &QString,
        replaces: &QString,
    ) -> bool {
        let (Some(m), Some(p)) = (theme_mode(mode), own::slots_from_json(&colours.to_string()))
        else {
            return false;
        };
        let replaces = replaces.to_string();
        let dir = crate::runtime::paths().user_themes_dir();
        let saved = match own::save(&dir, &name.to_string(), m, p, &replaces) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("anibeam: {}: {e}", dir.display());
                return false;
            }
        };
        self.change_all(|s, themes| {
            match m {
                Mode::Dark => s.theme_dark = saved.stem.clone(),
                Mode::Light => s.theme_light = saved.stem.clone(),
            }
            s.source = Source::Theme;
            themes.retain(|t| t.stem() != replaces && t.stem() != saved.stem);
            themes.push(ThemeFile::Base16(saved));
            themes.sort_by(|a, b| a.stem().cmp(b.stem()));
        });
        true
    }
    /// Delete one of the user's own themes. Where it was worn, Anibeam's takes over.
    pub fn delete_theme(self: Pin<&mut Self>, stem: &QString) -> bool {
        let stem = stem.to_string();
        let own = self.as_ref().resolved.as_ref().is_some_and(|r| {
            r.inputs
                .themes
                .iter()
                .any(|t| matches!(t, ThemeFile::Base16(b) if b.own && b.stem == stem))
        });
        if !own {
            return false;
        }
        let dir = crate::runtime::paths().user_themes_dir();
        if let Err(e) = own::delete(&dir, &stem) {
            eprintln!("anibeam: {}: {e}", dir.display());
            return false;
        }
        self.change_all(|s, themes| {
            if s.theme_dark == stem {
                s.theme_dark = "anibeam-dark".into();
            }
            if s.theme_light == stem {
                s.theme_light = "anibeam-light".into();
            }
            themes.retain(|t| t.stem() != stem);
        });
        true
    }
    pub fn format_hue(&self, format: &QString) -> QString {
        QString::from(format_hue(&format.to_string()))
    }
    pub fn status_hue(&self, status: &QString) -> QString {
        QString::from(status_hue(&status.to_string()))
    }
}
