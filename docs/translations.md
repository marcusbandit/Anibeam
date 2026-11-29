# Translations

The desktop app reads its words from Fluent files (`.ftl`). The 13 shipped languages are built into the binary, and the app also reads translation folders on disk, so a translation needs no rebuild and shows on screen the moment its file is saved.

## Where the files go

`~/.config/anibeam/i18n/<code>/*.ftl` on Linux, or `<root>/config/i18n/` under `--root`. `anibeam-cli i18n dir` prints the folder. The app makes it on first start.

- A folder named after a shipped language (`da`, `pt-BR`) overrides single words of that language. Every ID the file does not name keeps the shipped words.
- A folder with any other code (`sv`, `en-pirate`) is a new language. It appears in the language picker, and every ID it lacks shows in English.

## Starting a language

```bash
anibeam-cli i18n new sv --name Svenska   # the English files, turned off, in i18n/sv/
anibeam-cli i18n check sv                # missing, still English, unknown, files that do not parse
anibeam-cli i18n list                    # every language, shipped and from disk
```

Every line of the English files `new` writes starts with `# `, which turns it off. Translate a message by removing the `# ` from all its lines; a message left off keeps showing the live English, so a fix to the English reaches it with the next update. `new` also writes a `language.ftl` with three messages the app reads as plain text. Set the last two by hand:

```ftl
language-name = Svenska
language-decimal-mark = ,
language-locale = sv_SE
```

`language-name` is what the picker shows. `language-decimal-mark` is the mark before a fraction ("1,5 GB"). `language-locale` is the locale month and weekday names come from, with its region; until it is set they read in British English.

`new` with a shipped code (`anibeam-cli i18n new da`) writes one `overrides.ftl` holding the shipped words turned off with `# `. Turn on only the messages to change: the rest keep the shipped words, so later fixes to them still arrive.

## Editing live

The running app watches the folders. Save a file and every word on screen updates within a second. A file with a mistake is reported in the log (`anibeam: translation problem: <file>:<line>: ...`), and the rest of it still loads.

While developing, `ANIBEAM_I18N_DIR=i18n` points the app at the repo's catalog, and a `dev-qml` run with `ANIBEAM_QML_DIR` set finds it on its own. Edit `i18n/en/desktop.ftl` and the window follows. The shipped words in a release build still come from the binary, so a change in the repo reaches users through the next build.

## Sending one upstream

A finished language can become a shipped one: copy the folder into `i18n/<code>/`, add the code to `Lang` and `CATALOG` in `crates/contract/src/i18n.rs`, and open a PR. The catalog tests check that every ID has an English source and reads only the arguments English passes.
