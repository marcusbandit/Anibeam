// The derived tokens. Instantiated once at the root of Main.qml as `theme`, which every
// component reaches through the context chain; the player instantiates its own with `mode`
// forced, so it stays dark over video in a light theme. Colours come from
// the Rust Theme singleton; the sizes are arithmetic on its settings.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    property string mode: Theme.resolvedMode
    readonly property bool dark: mode !== "light"
    readonly property var set: dark ? Theme.dark : Theme.light
    function token(name) { var v = set[name.replace(".", "_")]; return v === undefined ? "#ff00ff" : v }

    // The one face, Archivo, variable in width (wdth 62 to 125) and weight (wght 100 to 900),
    // from the qrc so the packaged binary is self-contained. It ships as three cuts of the one
    // variable font, registered as one family: Qt registers only a variable font's default
    // instance and never maps font.weight onto the wght axis, so a single file would set
    // every Text without variableAxes at its default (SemiBold). Each cut keeps all of wdth
    // and a slice of wght (100-500, 500-700, 700-900) around its default, so font.weight
    // picks a cut and a role's axes land inside it (scripts/cut-fonts.py). Multiple Tokens
    // instances share the engine's font cache, so a second loader on a URL costs nothing.
    // Until the loader resolves, text falls back to the system face for a frame at most.
    FontLoader { id: face; source: "qrc:/qt/qml/com/marcusrosado/Anibeam/assets/fonts/Archivo-Variable-Regular.ttf" }
    FontLoader { source: "qrc:/qt/qml/com/marcusrosado/Anibeam/assets/fonts/Archivo-Variable-SemiBold.ttf" }
    FontLoader { source: "qrc:/qt/qml/com/marcusrosado/Anibeam/assets/fonts/Archivo-Variable-ExtraBold.ttf" }
    readonly property string fontFamily: face.name !== "" ? face.name : Qt.application.font.family
    readonly property string fontDisplay: fontFamily
    // The figures: B612, the face Airbus drew for reading numbers on a cockpit screen at a
    // glance (OFL). Only numbers take it, through the `figure` role: speeds, sizes, counts,
    // seeders, times, percentages. Words stay in Archivo.
    FontLoader { id: figureFace; source: "qrc:/qt/qml/com/marcusrosado/Anibeam/assets/fonts/B612-Regular.ttf" }
    FontLoader { source: "qrc:/qt/qml/com/marcusrosado/Anibeam/assets/fonts/B612-Bold.ttf" }
    readonly property string fontFigure: figureFace.name !== "" ? figureFace.name : fontFamily

    // ---- Episode cubes (EpisodeCubes.qml). One cube per episode, its colour its state. The
    // codes come from the core (library::cards::cubes), plus the client states the Downloads
    // page lays over them (t, e). A new state is one entry here and one code there; `order`
    // is the legend's order. The hues are the theme's own, so every theme keeps a palette
    // The hues are the theme's own, so every theme keeps a palette that holds together:
    // watched + tracked is solid green; watched locally is a hollow green ring so both
    // share one "watched" hue while keeping tracker sync visually distinct.
    readonly property var cubeStates: cubeStatesOn(false)
    // The same cubes on the series band, which is dark in both modes: a dark theme's are the
    // ones above, a light theme's take the white glass and lift their hues off the band
    readonly property var cubeStatesOnArt: dark ? cubeStates : cubeStatesOn(true)
    function cubeStatesOn(art) {
        function hue(c) { return art ? onArtHue(c) : c }
        function glass(onDark, onLight) { return dark || art ? alpha(inkLight, onDark) : alpha(text, onLight) }
        return {
            w: { id: "tokens-cube-watched-tracked", label: words.t("tokens-cube-watched-tracked"), fill: hue(green), edge: "transparent", order: 0 },
            l: { id: "tokens-cube-watched-here", label: words.t("tokens-cube-watched-here"), fill: alpha(hue(green), dark || art ? 0.2 : 0.16), edge: hue(green), order: 1 },
            d: { id: "tokens-cube-on-disk", label: words.t("tokens-cube-on-disk"), fill: glass(1, 1), edge: "transparent", order: 2 },
            t: { id: "tokens-cube-downloading", label: words.t("tokens-cube-downloading"), fill: hue(purple), edge: "transparent", order: 3 },
            m: { id: "tokens-cube-missing", label: words.t("tokens-cube-missing"), fill: hue(yellow), edge: "transparent", order: 4 },
            e: { id: "tokens-cube-error", label: words.t("tokens-cube-error"), fill: hue(red), edge: "transparent", order: 5 },
            g: { id: "tokens-cube-not-downloaded", label: words.t("tokens-cube-not-downloaded"), fill: glass(0.16, 0.18), edge: "transparent", order: 6 },
            f: { id: "tokens-cube-not-aired", label: words.t("tokens-cube-not-aired"), fill: "transparent", edge: glass(0.2, 0.28), order: 7 },
            // Downloads-only marks on a provider's row: a release there, and one picked
            a: { id: "tokens-cube-available", label: words.t("tokens-cube-available"), fill: glass(0.1, 0.12), edge: glass(0.32, 0.4), order: 8 },
            p: { id: "tokens-cube-picked", label: words.t("tokens-cube-picked"), fill: hue(blue), edge: "transparent", order: 9 },
            o: { id: "tokens-cube-already-on-disk", label: words.t("tokens-cube-already-on-disk"), fill: glass(0.05, 0.07), edge: "transparent", order: 10 },
            n: { id: "tokens-cube-no-release", label: words.t("tokens-cube-no-release"), fill: "transparent", edge: "transparent", order: 11 }
        }
    }
    function cubeState(code, art) { var states = art ? cubeStatesOnArt : cubeStates; return states[code] || states.g }
    // A fraction as a row of step cubes, for progress that is not episodes (bytes, a job):
    // `steps` cubes, the done share in `on`, the rest in `off`. Rounds down, so a cube
    // lights only once its whole step is done, and 100% is every cube.
    function cubeSteps(fraction, steps, on, off) {
        var n = Math.max(1, steps || 20)
        var k = fraction >= 1 ? n : Math.floor(Math.max(0, fraction) * n)
        return (on || "d").repeat(k) + (off || "g").repeat(n - k)
    }

    // Colours
    readonly property color bg: token("bg")
    readonly property color surface: token("surface")
    readonly property color surfaceRaised: token("surface_raised")
    readonly property color surfaceSunken: token("surface_sunken")
    readonly property color surfacePressed: token("surface_pressed")
    readonly property color line: glassEdge
    readonly property color lineStrong: glassEdgeStrong
    readonly property color text: token("text")
    readonly property color textDim: token("text_dim")
    readonly property color textFaint: token("text_faint")
    readonly property color accent: token("accent")
    readonly property color accentText: token("accent_text")
    // The soft fills are glass tinted by the hue, translucent like every other pane
    readonly property color accentSoft: Qt.rgba(accent.r, accent.g, accent.b, dark ? 0.16 : 0.14)
    // The soft accent under the pointer: a step more of the hue, so a selected row that is
    // hovered reads brighter than at rest, as a plain hovered row does against its pane
    readonly property color accentSoftHover: Qt.rgba(accent.r, accent.g, accent.b, accentSoft.a + 0.1)
    // The edge of a pane filled with the soft accent (the rail's active page, a switch's
    // thumb, a list's current row)
    readonly property color accentEdge: Qt.rgba(accent.r, accent.g, accent.b, 0.5)
    readonly property color redSoft: Qt.rgba(red.r, red.g, red.b, dark ? 0.16 : 0.14)
    // The accent where it is text, a glyph or the focus ring on the page: itself while it holds
    // 4.5:1 on the ground and the resting pane, else the first step toward the text that does.
    // A light theme can then fill with a yellow no one could read as words.
    readonly property color accentInk: {
        for (var i = 0; i < 20; i++) {
            var c = tone(accent, text, i / 20)
            if (contrast(c, bg) >= 4.5 && contrast(c, surface) >= 4.5) return c
        }
        return text
    }
    readonly property color focusRing: accentInk
    readonly property color red: token("red")
    readonly property color orange: token("orange")
    readonly property color yellow: token("yellow")
    readonly property color green: token("green")
    readonly property color cyan: token("cyan")
    readonly property color blue: token("blue")
    readonly property color purple: token("purple")
    readonly property color brown: token("brown")
    readonly property color scrim: Qt.rgba(bg.r, bg.g, bg.b, 0.8)

    // ---- The glass mosaic (DESIGN.md, Tokens). Every surface is a pane of glass over the
    // ground: the ink (white on dark, the text colour on light) at a low alpha, a 1 px edge
    // and, on the panes that stand up from the page, a 1 px top highlight, the glassy cue.
    // No live blur (the frosted glass was removed for its cost); the glass is translucency
    // and hairlines. The theme's own opaque slots (surface, raised) stay for the code that
    // needs a solid colour.
    readonly property color ink: dark ? inkLight : text
    function glassOf(a) { return Qt.rgba(ink.r, ink.g, ink.b, a) }
    // Flat (2026-10-13): every pane is one solid step up from the ground, no top highlight,
    // no sheen. The names stay so every surface follows the one change.
    // Three roles: the ground (bg), the surface (the theme's own secondary colour: the
    // sidebar, cards' plates, the toolbar's controls) and the accent, used sparingly.
    readonly property color glass: surface
    readonly property color glassRaised: surfaceRaised
    readonly property color glassPressed: surfacePressed
    readonly property color glassEdge: glassOf(dark ? 0.06 : 0.1)
    readonly property color glassEdgeStrong: glassOf(dark ? 0.14 : 0.2)
    readonly property color glassHighlight: "transparent"
    // The sheen under the highlight (Corner.qml): light falling on the glass from above,
    // strongest at the top edge and gone by sheenReach of the pane's height, never deeper
    // than sheenMax px.
    readonly property color sheen: "transparent"
    readonly property real sheenReach: 0.6
    readonly property real sheenMax: 120
    // A floating pane (menus, tips, sheets, popups, the drawer) sits over arbitrary content,
    // so it is opaque: the ground lifted one glass step (any alpha let text ghost through).
    function lifted(t, a) { var c = tone(bg, ink, t); return Qt.rgba(c.r, c.g, c.b, a) }
    readonly property color glassFloat: lifted(dark ? 0.07 : 0.06, 1)
    readonly property color glassFloatHover: lifted(dark ? 0.12 : 0.11, 1)
    // The hovered row of a list on a floating pane (a dropdown's option, a menu row): a
    // clear step up from the float itself. The flat pass made the raised surface the float's
    // own colour, so a row set in it vanished and hovering looked broken.
    readonly property color floatHover: lifted(dark ? 0.16 : 0.14, 1)
    // The player's islands: glass over video, dark in both modes so the picture never
    // washes the controls out
    readonly property color glassVideo: Qt.rgba(0.03, 0.035, 0.045, 0.55)
    // A list that opens over video (the track picker): the same dark glass, dense enough
    // that rows of text stay readable on a bright frame
    readonly property color glassVideoPanel: Qt.rgba(16 / 255, 17 / 255, 20 / 255, 0.84)
    // The poster scrim, the one gradient in the shell: near-black at the poster's foot,
    // clear by `scrimReach` of its height
    readonly property color posterScrim: Qt.rgba(8 / 255, 9 / 255, 11 / 255, 0.92)
    readonly property real scrimReach: 0.55
    // Text set on a poster (always over the dark scrim, in both modes)
    readonly property color onPoster: "#eef2f5"
    readonly property color onPosterDim: "#aab2bb"
    // The accent where it is text on the scrim: itself on dark, lifted toward white on light
    // (the light theme's accent is a deep blue that would sink into the near-black scrim)
    readonly property color accentOnPoster: dark ? accent : tone(accent, Qt.rgba(1, 1, 1, 1), 0.5)

    // ---- Ink and glass over imagery. Every surface below sits on a picture (a poster, the
    // series band, video), so it is the same in both modes. The player forces dark tokens,
    // but these hold wherever a control lands on art.
    // Ink on a solid fill: white while it holds 4.5:1, else whichever of white and the dark
    // ink reads better. The one pick every check, badge and primary button uses.
    readonly property color inkLight: "#ffffff"
    readonly property color inkDark: "#0d0e11"
    function inkOn(fill) {
        var c = Qt.color(fill)
        var w = contrast(c, inkLight)
        return w >= 4.5 || w >= contrast(c, inkDark) ? inkLight : inkDark
    }
    // A colour at alpha `a`; for the few washes whose strength is live (a flash, a lift)
    function alpha(c, a) { c = Qt.color(c); return Qt.rgba(c.r, c.g, c.b, a) }
    // The soft wash, its hover step and its edge, for any hue: the accent's rule, shared
    function softOf(c) { return alpha(c, dark ? 0.16 : 0.14) }
    function softHoverOf(c) { return alpha(c, (dark ? 0.16 : 0.14) + 0.1) }
    function edgeOf(c) { return alpha(c, 0.5) }
    // The warning hue's surfaces (a batch that needs a look, an empty feed): gilt per DESIGN
    readonly property color warnSoft: softOf(yellow)
    readonly property color warnEdge: alpha(yellow, 0.45)
    // The batch hue on episode cubes: orange is the cube state's own, so its steps are named
    readonly property color batchSoft: alpha(orange, dark ? 0.14 : 0.12)
    readonly property color batchHover: alpha(orange, dark ? 0.24 : 0.2)
    readonly property color batchEdge: alpha(orange, dark ? 0.48 : 0.45)
    readonly property color batchStrong: alpha(orange, dark ? 0.78 : 0.72)
    // Ink on art: the series band, Home's hero, poster tags. White, a dim step, a faint one.
    readonly property color onArt: "#f4f6f8"
    readonly property color onArtDim: Qt.rgba(0.957, 0.965, 0.973, 0.72)
    readonly property color onArtFaint: Qt.rgba(0.957, 0.965, 0.973, 0.55)
    // Glass on art: a dark pane at rest, a white wash under the pointer, and its edges
    readonly property color artGlass: Qt.rgba(0, 0, 0, 0.32)
    readonly property color artGlassHover: Qt.rgba(1, 1, 1, 0.12)
    readonly property color artGlassPressed: Qt.rgba(1, 1, 1, 0.24)
    readonly property color artEdge: Qt.rgba(1, 1, 1, 0.14)
    readonly property color artEdgeStrong: Qt.rgba(1, 1, 1, 0.22)
    // A tag set on a poster (a state, a code, a length): the scrim's near-black, dense
    // enough to read on a bright frame, with the art edge
    readonly property color posterTag: Qt.rgba(8 / 255, 9 / 255, 11 / 255, 0.7)
    readonly property color posterTagStrong: Qt.rgba(8 / 255, 9 / 255, 11 / 255, 0.85)
    function scrimAt(a) { return Qt.rgba(posterScrim.r, posterScrim.g, posterScrim.b, a) }
    // The player's own glass steps (over video, dark in both modes)
    readonly property color glassVideoEdge: Qt.rgba(1, 1, 1, 0.1)
    readonly property color videoFill: Qt.rgba(1, 1, 1, 0.1)
    readonly property color videoFillHover: Qt.rgba(1, 1, 1, 0.16)
    readonly property color videoFillPressed: Qt.rgba(1, 1, 1, 0.24)
    readonly property color videoGroove: Qt.rgba(1, 1, 1, 0.14)
    readonly property color videoInk: "#ffffff"
    readonly property color videoInkDim: Qt.rgba(1, 1, 1, 0.72)
    readonly property color videoInkFaint: Qt.rgba(1, 1, 1, 0.5)
    readonly property color videoWell: "#000000"
    // Brand colours of real services, the one place they live (logos keep their own colours)
    readonly property var brand: ({
        anilist: "#02a9ff", anilistGround: "#0b1622",
        mal: "#2e51a2", malInk: "#ffffff",
        imdb: "#f5c518",
        githubSponsors: "#ea4aaa", kofi: "#ff6433"
    })
    // The near-black notch cut into the seek groove (a chapter mark, the room ghost's edge)
    readonly property color videoNotch: Qt.rgba(0, 0, 0, 0.7)
    // The lit end of a glass button floating on video, mixed in by its hover lift
    readonly property color glassVideoLift: Qt.rgba(0.35, 0.36, 0.39, 0.7)

    // The mosaic's names for the ramp: the ground is the grout every tile is set in, a tile
    // is a pane of glass on it, a raised tile is hovered or selected, a sunken tile takes
    // input (fields), and the line is the glass edge.
    readonly property color ground: bg
    readonly property color tile: glass
    readonly property color raised: glassRaised
    readonly property color tileSunken: dark ? Qt.rgba(0, 0, 0, 0.28) : glassOf(0.07)
    // One hover step up from a resting pane, and from a raised one (a menu row on a menu)
    readonly property color tileHover: glassRaised
    readonly property color raisedHover: glassPressed
    readonly property color raisedFloat: glassFloatHover   // a floating layer over a raised surface
    readonly property string sourceLabel: Theme.sourceLabel

    // Status and fraction colours: fixed mappings onto the hues
    readonly property color statusWatching: accent
    // Quiet: the accent marks the live states (watching, rewatching), the rest are greys;
    // the gilt and the alarm hues are kept for warnings and errors.
    readonly property color statusCompleted: text
    readonly property color statusPaused: textDim
    readonly property color statusDropped: textFaint
    readonly property color statusPlanning: textFaint
    readonly property color statusRewatching: accent
    readonly property color behind: Qt.rgba(ink.r, ink.g, ink.b, dark ? 0.32 : 0.3)
    readonly property color caughtUp: accent
    // A hue by the name Theme.formatHue or Theme.statusHue returns
    function hue(name) { return token(name) }

    // Spacing, radii, type, motion
    readonly property real densityFactor: Theme.densityFactor
    function space(n) { return Math.round(4 * densityFactor * n) }
    // Rounded panes, plain circular corners (no squircle smoothing): the tile radius is the
    // one every pane takes, the smaller steps are for what nests inside one, and a control
    // asks for height / 2, a pill. All of it scales with density.
    readonly property real cornerSmoothing: 0
    readonly property real radiusTile: space(4.5)
    readonly property real cornerBase: radiusTile
    readonly property real radiusSm: space(1.5)
    readonly property real radiusMd: space(2.5)
    readonly property real radiusLg: space(5)
    readonly property real radiusXl: space(7)
    // The mosaic's geometry: one joint between every pair of panes, wide enough for the
    // panes to read as set apart, and the page's own margin is the same joint.
    readonly property real grout: space(3)
    // The widest the page content grows: past it the pages sit in a centred column, so an
    // ultrawide window shows a readable page with ground either side rather than one
    // endless wall.
    readonly property real contentMax: space(500)
    // A grid's geometry, the one rule every page's cards follow (#712): as many columns as
    // `width` holds at `min` wide with `gap` between, and the width each takes to fill the row
    function gridCols(width, min, gap) { return Math.max(1, Math.floor((width + gap) / (min + gap))) }
    function cellWidth(width, cols, gap) { return (width - gap * (cols - 1)) / cols }
    // The radius of a shape nested `padding` inside a tile, so the two curves stay
    // concentric; never below the small step so a nested row still reads as rounded.
    function radiusInner(padding) { return Math.max(radiusSm, radiusTile - padding) }
    // An episode cube's corner, a share of its side so a cube at any size keeps its shape
    readonly property real cubeRound: 0.3
    function radiusCube(size) { return Math.max(1, size * cubeRound) }
    // ---- What a screen reader says for a control with no words of its own
    // The label of the settings row the control sits in
    function rowLabelOf(item) {
        for (var p = item ? item.parent : null; p; p = p.parent) {
            if (p.settingTarget !== true) continue
            if (p.labelHidden === true) return words.t("privacy-hidden-name")
            var said = String(p.label || p.title || "")
            if (said !== "") return said
        }
        return ""
    }
    // The text of a Tooltip the item carries, which says what an icon-only control does
    function tipOf(item) {
        var d = item ? item.data : null
        if (!d) return ""
        for (var i = 0; i < d.length; i++) if (d[i] && d[i].isTooltip === true && d[i].text) return String(d[i].text)
        return ""
    }
    // A Lucide glyph's name as words, the last resort: "trash-2" reads "trash"
    function glyphWords(icon) { return String(icon || "").replace(/-\d+$/, "").replace(/-/g, " ") }
    // The first words shown inside an item, depth first, for a click area over a tile that
    // has no name of its own: the title it carries is what a person would call it
    function textIn(item, depth) {
        if (!item || depth > 6) return ""
        var kids = item.children
        for (var i = 0; i < kids.length; i++) {
            var k = kids[i]
            if (!k || k.visible === false || k.isTooltip === true) continue
            if (typeof k.text === "string" && k.text.trim() !== "") return k.text.trim()
            var r = textIn(k, depth + 1)
            if (r !== "") return r
        }
        return ""
    }
    // A click area's spoken name: the words the item it covers shows (its own text, if it is
    // a label), else the tip that says what it does
    function nameNear(item) {
        var own = item && typeof item.text === "string" ? item.text.trim() : ""
        return own || textIn(item, 0) || tipOf(item)
    }
    // A control's spoken name: its own, its words, its tip, its row, its glyph, in that order
    function spokenName(own, words, item, icon) {
        return own || words || tipOf(item) || rowLabelOf(item) || glyphWords(icon)
    }
    readonly property int posterWidth: Theme.posterWidth
    readonly property string gridStyle: Theme.gridStyle
    readonly property bool comfortableGrid: gridStyle === "comfortable"
    readonly property real cardPlateHeight: comfortableGrid ? CardStyle.captionHeight : 0
    readonly property real recCardPlateHeight: comfortableGrid ? CardStyle.recCaptionHeight : 0
    // The one size posters decode at, in device pixels: a grid card is laid out between the
    // poster width and about a quarter wider (the columns stretch to fill the row), so the
    // decode covers that at the screen's pixel ratio. Cards and the poster pool share it,
    // and the pixmap cache keys on it, so a warmed poster is a hit, never a second decode.
    readonly property real devicePixelRatio: Screen.devicePixelRatio > 0 ? Screen.devicePixelRatio : 1
    readonly property size posterDecodeSize: Qt.size(Math.ceil(posterWidth * 1.25 * devicePixelRatio), Math.ceil(posterWidth * 1.25 * 1.5 * devicePixelRatio))
    // The system's size, but never under 11pt on any platform. A desktop whose font comes
    // through a platform theme the build does not carry (qt6ct under the AppImage) hands Qt
    // its 9pt fallback, and Windows reports 9pt too; at that size every page read a quarter
    // smaller (#830). Text size in Appearance still scales it, Smaller included. A font set
    // in pixels reports -1, which the floor covers as well.
    readonly property real systemPointSize: Math.max(11, Qt.application.font.pointSize)
    // Text size (Appearance): every type size below is the system's times this, so the
    // whole window's type follows one setting
    readonly property real textScale: Theme.textScale
    readonly property real basePointSize: systemPointSize * textScale
    readonly property string fontSans: fontFamily
    // Shims kept while the surfaces are restyled: the old names all resolve to Archivo.
    // There is no monospace anywhere; tabular figures come from the ledger role.
    readonly property string fontUi: fontFamily
    readonly property string fontSerif: fontFamily
    // The type scale (DESIGN.md, Type): seven steps of the one base size, and no size in the
    // shell sits between them. Widths and weights do the rest.
    //   small 0.85    ledger lines, counts, captions, badges; the smallest text anywhere
    //   normal 1      body, controls, titles in rows and on posters
    //   large 1.5     a sheet's or a group's title, a figure that leads its row
    //   hero 1.8      the hero poster's title and a summary sheet's lead line
    //   heading 2.2   a section's heading
    //   display 2.8   a show's or a step's own title
    //   page 4        a page's title, the first thing read on it
    readonly property real typeSmall: basePointSize * 0.85
    readonly property real typeNormal: basePointSize
    readonly property real typeLarge: basePointSize * 1.5
    readonly property real typeHero: basePointSize * 1.8
    readonly property real typeHeading: basePointSize * 2.2
    readonly property real typeDisplay: basePointSize * 2.8
    readonly property real typePage: basePointSize * 4
    // The small step in pixels, for text laid out by pixel arithmetic (the numbers in and
    // under episode cubes), so nothing drawn that way falls below the smallest step
    readonly property real typeSmallPx: typeSmall * Screen.logicalPixelDensity * 25.4 / 72
    // Line heights, as a fraction of the font's own: tight for titles that wrap to a second
    // line (posters, headings), body for wrapped prose. Single lines keep the font's.
    readonly property real lineTight: 0.95
    readonly property real lineBody: 1.25
    // The cuts of the face, by role (DESIGN.md, Type). Label.qml applies one with
    // `role: "title"`; a plain Text can take the same through these functions:
    //   font.variableAxes: theme.roleAxes(r)   font.weight: theme.roleWeight(r)
    //   font.pointSize: theme.roleSize(r)      font.features: theme.roleFeatures(r)
    //   display  page titles, the hero tile's title   wdth 68, wght 330, typeDisplay (tall, condensed, light)
    //   heading  section headings, card titles on the downloads lenses
    //                                                 wdth 70, wght 450, typeHeading
    //   title    titles on posters, section names     wdth 86, wght 600, typeLarge or typeNormal
    //   ui       controls, body                      wdth 100, wght 450, typeNormal
    //   ledger   tables, episode lists, counts, times wdth 88, wght 500, tabular, typeSmall
    //   figure   numbers on their own, in B612       wght 400, tabular, typeSmall
    // These four weights (330, 450, 500, 600, and B612's 400) are the only ones in the shell:
    // emphasis inside a role steps up to the title weight, never to a weight of its own.
    readonly property var roles: ({
        display: { wdth: 68, wght: 330 },
        heading: { wdth: 70, wght: 450 },
        title: { wdth: 86, wght: 600 },
        ui: { wdth: 100, wght: 450 },
        ledger: { wdth: 88, wght: 500 },
        figure: { wdth: 100, wght: 400 }
    })
    function roleOf(r) { return roles[r] || roles.ui }
    function roleAxes(r) { var c = roleOf(r); return { "wdth": c.wdth, "wght": c.wght } }
    function roleWeight(r) { return roleOf(r).wght }
    function roleSize(r) { return r === "display" ? typeDisplay : r === "heading" ? typeHeading : r === "title" ? typeLarge : r === "ledger" ? typeSmall : r === "figure" ? typeSmall : typeNormal }
    function roleFeatures(r) { return r === "ledger" || r === "figure" ? { "tnum": 1 } : {} }
    function roleFamily(r) { return r === "figure" ? fontFigure : fontFamily }
    // Exponential smoothing toward a target, bandit shell's rate: x += (target - x) * k
    // with k = 1 - exp(-followRate * dt). follow() is one step of it.
    readonly property real followRate: 14
    // Reduced motion lands every follower at once: hovers, thumbs and lifts jump, nothing glides
    function follow(x, target, dt) { return reducedMotion ? target : x + (target - x) * (1 - Math.exp(-followRate * dt)) }
    // Reduced motion: the orchestrated moments (the library's opening sweep) are skipped, and
    // every transition timed by these two is instant. Scrolling keeps its ease (WheelStep).
    readonly property bool reducedMotion: Theme.reducedMotion
    readonly property int motionFast: reducedMotion ? 0 : 120
    readonly property int motionNormal: reducedMotion ? 0 : 200
    readonly property int motionSlow: 320
    // The two curves: everything that arrives or answers eases out; a move between two
    // resting places (a glide, a crossfade) eases in and out. No overshoot anywhere.
    readonly property int easeOut: Easing.OutCubic
    readonly property int easeInOut: Easing.InOutCubic
    // Ambient motion, slower than any answer to input: a crossfade of art, a bar growing in
    readonly property int motionAmbient: reducedMotion ? 0 : 900
    // A held highlight (a search hit's flash) and the pulse of something settling
    readonly property int motionHold: 700
    readonly property int pulsePeriod: 2000
    // One turn of every spinner, one sweep of an indeterminate bar, one caret blink
    readonly property int spinPeriod: 900
    readonly property int sweepPeriod: 1400
    readonly property int caretBlink: 530
    // A length that holds text: space(n), grown with text bigger than Normal, so a label never
    // outgrows its button, row or column. Smaller text keeps the normal size, so a control
    // stays as easy to hit.
    function textSpace(n) { return Math.round(space(n) * Math.max(1, textScale)) }
    readonly property real controlHeight: textSpace(8)
    // The smallest a click target may be on either side, whatever it draws: a 24 px pill or a
    // bare glyph keeps its look and takes the pointer over this much (#1798)
    readonly property real hitMin: controlHeight
    // How much a target of `size` must grow on each side to reach hitMin
    function hitPad(size) { return Math.max(0, (hitMin - size) / 2) }
    // The one focus ring (ui/FocusRing.qml): this wide, this far outside its target
    readonly property real focusWidth: 2
    readonly property real focusGap: 2
    // Every control that is shown but not in play stands at this opacity
    readonly property real disabledOpacity: 0.45

    // A colour t of the way from a to b, alpha included; takes Qt colours
    function tone(a, b, t) {
        t = Math.max(0, Math.min(1, t))
        return Qt.rgba(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
    }

    // WCAG relative luminance and contrast ratio of two opaque Qt colours
    function luminance(c) {
        function lin(v) { return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4) }
        return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }
    function contrast(a, b) {
        var la = luminance(a), lb = luminance(b)
        return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
    }

    // A poster band (the series page's head, Home's hero): the poster's tone over the dark
    // base, at `mix` or less, so the band's white ink holds 7:1 whatever the poster; a bright
    // poster gives a deeper band rather than a washed one
    readonly property color bandDark: Qt.rgba(0.05, 0.055, 0.07, 1)
    function bandBase(t, mix) {
        var m = mix
        while (m > 0 && contrast(onArt, tone(bandDark, t, m)) < 7) m -= 0.05
        return tone(bandDark, t, Math.max(0, m))
    }
    // The one flat scrim between a band's art and the words on it. The band is dark in both
    // modes, as its ink is light in both: a dark theme lays its own ground over the art, a
    // light one the band's dark base, dense enough that the dimmest ink on the band (a ghost
    // button's label) holds 4.5:1 over white art.
    readonly property color bandScrim: dark ? alpha(bg, 0.62) : alpha(bandDark, 0.8)
    // One of the theme's hues as ink on the band: lifted toward white, and on a light theme,
    // whose hues are deep, further until it holds 4.5:1 on the brightest the band gets there
    readonly property color bandBrightest: tone(inkLight, alpha(bandScrim, 1), bandScrim.a)
    function onArtHue(c) {
        var m = 0.3
        // A hair over 4.5, so rounding to 8 bits a channel cannot drop it under
        while (!dark && m < 1 && contrast(tone(c, inkLight, m), bandBrightest) < 4.55) m += 0.05
        return tone(c, inkLight, Math.min(1, m))
    }
    readonly property color focusRingOnArt: dark ? focusRing : onArtHue(focusRing)
    // The band's accent: the tone lifted toward white, at least 0.45 and further until it
    // stands 7:1 off the band, so a highlight never sinks into its own hue
    function bandAccent(t, base) {
        var white = Qt.rgba(1, 1, 1, 1)
        var m = 0.45
        while (m < 1 && contrast(tone(t, white, m), base) < 7) m += 0.05
        return tone(t, white, Math.min(1, m))
    }

    // Poster plates (retired by the glass mosaic: no surface takes a poster's tone any more;
    // kept for the token page and any caller still asking). A poster's tone moved toward the
    // ground in steps of `plateStep`. The hover plate is the first step at which the theme's
    // text holds 4.5:1; the resting plate sits one step further toward the ground, so the
    // hover lifts it one step back toward the tone and both stay legible. On a dark theme
    // that darkens the tone toward the grout; on a light one it pales it toward the light
    // ground under dark text.
    readonly property real plateStep: 0.08
    function plateMix(c) {
        c = Qt.color(c)
        for (var i = 0; i * plateStep < 1; i++)
            if (contrast(text, tone(c, ground, i * plateStep)) >= 4.5) return i * plateStep
        return 1
    }
    function plate(c) { c = Qt.color(c); return tone(c, ground, Math.min(1, plateMix(c) + plateStep)) }
    function plateHover(c) { c = Qt.color(c); return tone(c, ground, plateMix(c)) }
}
