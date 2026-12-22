# Add-ons

Where the desktop front end is going: anything a person sees can be changed at run time from a
folder, with no rebuild, and the default UI is itself an add-on loaded onto an empty shell.

What works today is the first piece, [icons by name](#icons-today). The rest of this page is
the plan.

## The parity rule

**The default UI gets no private way in.** Whatever the built-in interface does, it does
through the same public API, manifest format and tools an add-on author gets. Blender works
this way: its own interface is written in the same Python API that add-ons use, so anything
the interface can do, an add-on can do.

Parity is what the "nothing UI" proves. Load the shell with no add-ons and it shows an empty
window. Load the default UI's add-on and it shows Anibeam. If the default UI ever needs a hook
an add-on cannot reach, that hook is a bug in the API, and the fix is to make it public, not to
special-case the default.

Two corollaries:

- A capability lands in the public API first and the default UI uses it from there. No
  "internal for now" calls.
- The default UI's manifest and files are written as if they were a third party's. The only
  difference allowed is where the files are stored: the binary's resources rather than a
  folder on disk.

## Icons today

An icon is a name: `lucide:snowflake`. A bare name means `lucide:`. `Icon { glyph: "lucide:cherry" }`
shows any glyph Lucide has, whether or not this build shipped it.

A prefix belongs to an **icon provider**, which an add-on declares in its manifest. The default
UI declares Lucide in [`apps/desktop/addon.toml`](../../apps/desktop/addon.toml), and the shell
registers it through `Registry::register`, the same call that registers every other add-on.

Resolution, first hit wins:

1. The provider's own folder. The default UI's is `assets/icons` in the binary's resources. A
   build that reads QML from disk reads the checkout's `assets/icons` before that.
2. The person's folder: `<config>/icons/<prefix>/<glyph>.svg`. Any prefix works here, even one
   no add-on registered.
3. The cache: `<cache>/icons/<prefix>/<version>/<glyph>.svg`, with the library's `LICENSE` beside
   the glyphs.
4. The provider's `fetch` address, once. The SVG is checked, rewritten so it tints, kept in the
   cache, and shown. After that it works offline and loads at once.

A name nothing resolves shows a faint dashed square. A glyph being fetched shows nothing for
that moment. Neither ever crashes or shows a broken image.

QML reaches all of it through one singleton, which Icon.qml uses like any add-on would:

```qml
ColorImage { source: Icons.source("lucide:snowflake", Icons.revision) }
```

`Icons.revision` moves when a fetch lands or a watched folder changes, so every icon asks again.
Dropping an SVG into `<config>/icons/` or an add-on into `<config>/addons/` shows up live.

The code is `apps/desktop/src/icons.rs` (the registry), `apps/desktop/src/addons.rs` (the
manifest) and `apps/desktop/src/bridge/icons.rs` (the QML singleton).

### Writing an icon provider

```text
<config>/addons/my-icons/
├── addon.toml
├── LICENSE
└── glyphs/
    └── acorn.svg
```

```toml
[addon]
id = "my-icons"
name = "My icons"
api = 1

[[icon_provider]]
prefix = "ph"
folder = "glyphs"
fetch = "https://example.com/icons@2.1.0/{name}.svg"
version = "2.1.0"
license = "MIT"
license_file = "LICENSE"
```

Rules the manifest is held to:

- `prefix` and glyph names are lower-case letters, digits, `-` and `_`. A name with anything else
  never reaches the disk or the network.
- `folder` and `license_file` stay inside the add-on's folder.
- `fetch` is `https://` with exactly one `{name}`, and a provider that fetches names its
  `license`. Pin a version in the address, so a glyph never changes under a cache.
- A prefix belongs to whoever registers it first. The default UI loads first, so `lucide` is
  always Lucide. A second claim is refused and logged; the rest of that add-on still loads.
- SVGs must be stroke or fill drawings that tint: draw in black or `currentColor`. A fetched SVG
  is refused if it is over 256 KiB, holds a script, foreign content, an embedded image or an
  entity, or refers to anything outside itself.

## The plan

### Layers

```text
  server        library, trackers, downloads, playback rules  (the core crates; moving out
                of process soon)
  client back   the shell's Rust: bridges, registries, watchers, the add-on loader
  client front  QML components, pages, sidebar entries, themes, icons, words: all add-ons
```

The client back end owns every registry and is the only layer that touches the disk, the
network or the core. The front end is QML that only calls public singletons (`Icons`, `Theme`,
`Door`, `words`, and the registries below). That boundary is what lets the front end be swapped
at run time.

### The add-on folder

```text
<config>/addons/<id>/
├── addon.toml        identity, API version, what it brings
├── qml/              components and pages
├── themes/           theme files, the format themes already use
├── i18n/<lang>/      words, the format translations already use
├── icons/            glyphs for its icon providers
└── LICENSE
```

Translations already load from a folder and reload live (`docs/translations.md`), and Settings
already lists them as plugins. Themes already load from `<config>/themes`. Add-ons fold both into
one unit with a manifest.

### The manifest

`[addon]` holds `id`, `name`, `version` and `api`. Everything else is a list of things the
add-on registers, each a table array:

| Table | Registers | Status |
| --- | --- | --- |
| `[[icon_provider]]` | an icon library | works |
| `[[component]]` | a QML type by name, such as `Button` or `PosterCard` | planned |
| `[[page]]` | a page: id, QML file, title key | planned |
| `[[nav]]` | a sidebar entry: page id, icon name, title key, order | planned |
| `[[theme]]` | a theme file | planned |
| `[[words]]` | an `i18n/` folder | planned |

A table this build does not know is ignored, so an add-on written for a newer Anibeam still
loads what this one understands. A manifest that asks for a higher `api` is skipped whole.

### Registering and overriding

Every registry works like the icon one: a name maps to whoever registered it, and the default
UI registers through the same call.

- **Extend** by registering a new name: a page `my-addon.stats`, a nav entry pointing at it, a
  prefix `ph`.
- **Override** by registering a name that already exists, with `override = true`. The last
  add-on in load order wins, and the shell logs who replaced whom. Icon prefixes are the one
  exception: a prefix is never overridden, since an icon name has to mean the same glyph
  everywhere. To change a glyph the default UI shows, override the component that names it.
- QML asks a registry for a component by name, `Ui.component("Button")`, never for a file. The
  default UI's own pages do the same, which is what makes overriding one of its buttons
  possible.

### Load order

1. The shell starts with the registries empty: the nothing UI.
2. The default UI's add-on registers, from the binary's resources.
3. Add-ons in `<config>/addons/` register, in the order of their folder names. A person
   reorders by renaming, or later from a Settings list that writes an order file.
4. The shell loads the `shell.root` component, which the default UI registers and an add-on may
   override.

Starting with `--bare` skips step 2. It is how parity gets tested: an add-on that copies the
default UI's files into a folder must produce the same window.

### Hot reload

The client back end watches `<config>/addons/` and the dev QML folder. On a change it reads the
manifests again, rebuilds the registries and moves a revision the front end binds to, as
`Icons.revision` does now. QML files are reloaded through the engine's component cache, the
way `ANIBEAM_QML_DIR` already reloads the default UI in dev builds.

### The safety boundary

An add-on runs with the person's rights, like a theme or a script they chose to install. The
boundary keeps an add-on from doing more than its kind of content needs:

- QML from an add-on gets the public singletons and Qt Quick. It is never given the core, the
  file system, `Qt.openUrlExternally` to arbitrary schemes, or a network object. Anything that
  needs those is a call on a public singleton, which the client back end checks.
- Paths in a manifest stay inside the add-on's folder. Names are restricted spellings, so they
  cannot become paths.
- The network is reached only through the client back end, with pinned `https://` addresses,
  size caps and content checks, the way icon fetches are.
- Nothing an add-on does is sent anywhere. Anibeam stays local-first and keeps no watch
  tracking: add-ons get no API that reports what a person watches, and the shell never reports
  which add-ons are installed.
- A broken add-on is skipped and named in the log; it never stops the others or the default UI.

### Steps

1. **Icons by name**, with providers from manifests. Done.
2. **The add-on list in Settings**, beside the languages already shown there: each add-on, what it
   registers, and the problems its manifest has.
3. **Components by name.** A `Ui` registry and `Ui.component(name)`, then move the default UI's
   shared components (`ui/`) behind it one at a time.
4. **Pages and nav entries.** The Rail and the page router read from registries instead of fixed
   lists.
5. **The default UI ships as files.** Its QML, themes and icons install beside the binary as an
   add-on folder, and the compiled-in copy becomes the fallback. `--bare` lands here.
6. **The phone.** Its UI is compiled, so it keeps bundled icons for now; providers and cached
   glyphs can be shared once it reads icons at run time.

### Open questions

- Whether add-ons should be signed, like endpoint repos, before there is a place to download
  them from.
- Whether fetching a glyph on first use should be a setting, for people who want no network
  traffic outside the providers they connected.
