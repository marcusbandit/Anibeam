// Player: Playback (skipping, the next episode's title, cropping black bars burned into a
// film, #1632), Languages (which subtitle and audio tracks a new episode starts on, most
// wanted first), Subtitles (the picture the look is set on, and the controls under it),
// Watch together (room name), and Advanced (whether the user's own mpv settings file is
// read).
//
// Subtitles are set on the picture itself (#1857): the lines are dragged up and down and
// sized from a corner, and the same two values stand under it with the rest of the look.
// Everything there is a `Cell`: its name and its value on one line, the control under them,
// two or three to a row, and a small undo beside any value that is not the one Anibeam
// ships with.
import QtQuick
import QtQuick.Window
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-player-title")
    readonly property var defaults: frame.subtitleDefaults
    readonly property var stock: Player.stockSubtitleDefaults()
    function edit(f) { frame.editSubtitleDefaults(f) }
    // An edit still waiting on the debounce is written as the tab closes
    Component.onDestruction: if (frame) frame.flushSubtitleDefaults()

    readonly property var skip: Door.settings.auto_skip || ({})
    function setSkip(intro, outro) {
        var r = Door.call("SetAutoSkip", { intro, outro })
        if (r && r.error) frame.fail(r.error, function() { tab.setSkip(intro, outro) })
    }

    // ---- Subtitles
    property var preview: ({ path: "", subtitle: "" })
    // The preview starts an mpv frame, so it waits until its panel comes near the view
    property bool previewWanted: false
    function checkPreview() {
        if (!previewWanted && subtitlesPanel.parent && contentY + height > subtitlesPanel.parent.y + subtitlesPanel.y - theme.space(20)) {
            previewWanted = true
            preview = Player.samplePreview()
        }
    }
    onContentYChanged: checkPreview()
    onHeightChanged: checkPreview()
    Component.onCompleted: { Qt.callLater(checkPreview); readLibrary() }

    readonly property var ts: defaults.text_style || stock.text_style
    readonly property string assMode: defaults.ass_override || "ScaleOnly"
    // The core's ASS override modes, in the order the switch shows them
    readonly property var assModes: ["AsScripted", "ScaleOnly", "Force"] // i18n: none
    function style(key, v) { tab.edit(function(d) { d.text_style[key] = v }) }
    function resetStyle() {
        tab.edit(function(d) { d.scale = tab.stock.scale; d.ass_override = tab.stock.ass_override; d.text_style = JSON.parse(JSON.stringify(tab.stock.text_style)) })
        frame.toast(words.t("settings-subtitles-reset-done"))
    }
    readonly property bool restyled: scale !== stock.scale || place !== stock.text_style.position || assMode !== stock.ass_override
        || ["font", "bold", "outline_size", "shadow_offset", "box_opacity"].some(function(k) { return tab.ts[k] !== tab.stock.text_style[k] })
        || hexOf(ts.colour) !== hexOf(stock.text_style.colour) || hexOf(ts.outline_colour) !== hexOf(stock.text_style.outline_colour)
    function hexOf(c) { function h(n) { return ("0" + n.toString(16)).slice(-2) } return "#" + h(c.r) + h(c.g) + h(c.b) }
    function colourOf(hex) { return { r: parseInt(hex.substr(1, 2), 16), g: parseInt(hex.substr(3, 2), 16), b: parseInt(hex.substr(5, 2), 16), a: 255 } }
    function trim(v, digits) { return String(Number(Number(v).toFixed(digits))) }

    // Size and place, held inside the picture. mpv puts the foot of the lines `place` percent
    // of the way down to its own bottom margin: 100 is the bottom, more than that leaves the
    // picture (an old setting could), and near 0 the lines' own height stops them at the top
    // edge first. `topPlace` is where two lines stand as far from the top edge as the bottom
    // ones do from the bottom. mpv draws on a page 720 high: lines of 38, a margin of 34,
    // both grown with the size.
    readonly property real scale: defaults.scale || 1
    readonly property real place: Math.max(topPlace(scale), Math.min(100, ts.position))
    function blockOf(s) { return 38 / 720 * s * stage.linesAt(s) }
    function marginOf(s) { return 34 / 720 * s }
    function topPlace(s) { return Math.min(100, Math.round(100 * (blockOf(s) + marginOf(s)) / (1 - marginOf(s)))) }
    function middlePlace(s) { return Math.round(100 * (0.5 + blockOf(s) / 2) / (1 - marginOf(s))) }
    // 0 top, 1 middle, 2 bottom, -1 somewhere of the user's own
    readonly property int spot: spotOf(place, scale)
    function spotOf(p, s) { return p >= 100 ? 2 : p <= topPlace(s) ? 0 : Math.abs(p - middlePlace(s)) < 1 ? 1 : -1 }
    function placeOf(i, s) { return i === 0 ? topPlace(s) : i === 1 ? middlePlace(s) : 100 }
    function setPlace(p) { style("position", Math.max(topPlace(scale), Math.min(100, Math.round(p)))) }
    // Lines standing at a spot stay at it as they grow, and none grows out of the picture
    function setScale(s) {
        var at = spot, p = place
        s = Math.max(0.5, Math.min(2, Math.round(s * 20) / 20))
        tab.edit(function(d) { d.scale = s; d.text_style.position = at >= 0 ? tab.placeOf(at, s) : Math.max(tab.topPlace(s), p) })
    }

    // ---- Languages
    // Every language the core has a name for, the ones anime comes in first
    readonly property var languageCodes: ["en", "ja", "es", "pt", "fr", "de", "it", "ru", "zh", "ko", "ar", "id", "pl", "tr", "nl", "da", "sv", "no", "fi", "hi", "ms", "th", "vi", "he", "uk", "cs", "hu", "el", "ro", "fil"] // i18n: none
    // The name the player's own track picker shows for a code, whichever way it is spelled
    function languageName(code) { return words.lang, Player.trackLabel({ id: 1, type: "sub", lang: code }) }
    // What the last scan found in the library's files, most files first, and the scan at work
    property var library: ({ scanned: 0, subtitles: [], audio: [] })
    readonly property var scanning: Door.runningJobs.filter(function(j) { return j.kind === "ScanLanguages" })[0] || null
    function readLibrary() { var r = Door.call("GetLanguages", {}); if (!r.error) library = r.reply.languages }
    function scanLibrary() { var r = Door.call("ScanLanguages", {}); if (r.error) frame.fail(r.error, tab.scanLibrary) }
    Connections {
        target: Door
        function onJobFinished(job, kind) { if (kind === "ScanLanguages") tab.readLibrary() }
        function onJobCancelled(job, kind) { if (kind === "ScanLanguages") tab.readLibrary() }
        function onJobFailed(job, kind, error) { if (kind === "ScanLanguages") frame.fail(error, tab.scanLibrary) }
    }

    // ---- The pieces

    // One named control: name and value on a line, the control under them. `changed` brings in
    // the undo. Search finds it by its name, as it does a SettingRow.
    component Cell: Item {
        id: cell
        property string label: ""
        property string icon: ""
        // A bigger, brighter glyph, for two cells told apart by it alone
        property bool loud: false
        property string tip: ""
        property string value: ""
        property bool changed: false
        signal undo()
        default property alias control: slot.data
        readonly property bool settingTarget: true
        property real flash: 0
        function pulse() { flashAnim.restart() }
        SequentialAnimation {
            id: flashAnim
            NumberAnimation { target: cell; property: "flash"; to: 1; duration: theme.motionFast }
            PauseAnimation { duration: theme.motionHold }
            NumberAnimation { target: cell; property: "flash"; to: 0; duration: theme.reducedMotion ? 0 : theme.motionSlow }
        }
        implicitHeight: head.height + theme.space(2) + slot.height
        Rectangle {
            visible: cell.flash > 0
            anchors.fill: parent
            anchors.margins: -theme.space(2.5)
            radius: theme.radiusMd
            color: theme.accentSoft
            opacity: cell.flash
        }
        Item {
            id: head
            width: parent.width
            height: theme.textSpace(6)
            Icon { id: mark; visible: cell.icon !== ""; anchors.verticalCenter: parent.verticalCenter; glyph: cell.icon || "type"; size: theme.space(cell.loud ? 6 : 4.5); color: cell.loud ? theme.text : theme.textDim; Tooltip { text: cell.tip; side: "top" } }
            Label { id: name; x: cell.icon !== "" ? mark.width + theme.space(cell.loud ? 2.5 : 2) : 0; anchors.verticalCenter: parent.verticalCenter; text: cell.label; role: "ui"; width: Math.min(implicitWidth, parent.width - x - theme.space(24)); elide: Text.ElideRight; Tooltip { text: cell.tip; side: "top" } }
            Button {
                anchors.left: name.right; anchors.leftMargin: theme.space(1)
                anchors.verticalCenter: parent.verticalCenter
                small: true; round: true; bare: true; icon: "rotate-ccw"
                accessibleName: words.t("settings-subtitles-reset") + ", " + cell.label
                opacity: cell.changed ? 1 : 0
                visible: opacity > 0
                Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                onClicked: cell.undo()
                Tooltip { msg: "settings-subtitles-reset" }
            }
            Label { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: cell.value; role: "ledger"; color: theme.textDim }
        }
        Item { id: slot; y: head.height + theme.space(2); width: parent.width; height: childrenRect.height }
    }

    // A slider as wide as its cell, with a notch at the value Anibeam ships with. A drag that
    // comes near the notch lands on it. The handle is drawn from `value`, the owner's, so it
    // is always where the value is and never where the pointer went past it.
    component Dial: QC.Slider {
        id: dial
        property real held: 0
        property real home: 0
        property string name: ""
        signal picked(real v)
        readonly property real frac: to > from ? Math.max(0, Math.min(1, (held - from) / (to - from))) : 0
        readonly property real homeFrac: (home - from) / (to - from)
        property real drawn: frac
        Behavior on drawn { enabled: !dial.pressed; NumberAnimation { duration: theme.reducedMotion ? 0 : 420; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] } }
        width: parent ? parent.width : theme.space(60)
        height: theme.controlHeight
        padding: 0
        value: held
        Accessible.name: name
        onMoved: picked(pressed && Math.abs(value - home) < (to - from) * 0.04 ? home : value)
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        readonly property real thumb: theme.space(4)
        background: Item {
            Rectangle {
                x: dial.thumb / 2 + dial.homeFrac * (dial.width - dial.thumb) - width / 2
                y: dial.height / 2 - height / 2
                width: 2; height: theme.space(3.5); radius: 1
                color: theme.lineStrong
            }
            Rectangle { y: dial.height / 2 - height / 2; width: dial.width; height: theme.space(1); radius: height / 2; color: theme.glassEdgeStrong }
            Rectangle { y: dial.height / 2 - height / 2; width: dial.thumb / 2 + dial.drawn * (dial.width - dial.thumb); height: theme.space(1); radius: height / 2; color: theme.accent }
        }
        handle: Rectangle {
            x: dial.drawn * (dial.width - width)
            y: dial.height / 2 - height / 2
            width: dial.thumb; height: width; radius: width / 2
            color: theme.accent
            scale: theme.reducedMotion ? 1 : dial.pressed ? 0.88 : dial.hovered ? 1.12 : 1
            Behavior on scale { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
            FocusRing { shown: dial.visualFocus }
        }
    }

    // The usual colours as dots, then the hex of the one in use for any other
    component Inks: Flow {
        id: inks
        property var hexes: []
        property string hex: ""
        property string name: ""
        signal picked(string hex)
        width: parent ? parent.width : 0
        spacing: theme.space(2)
        Repeater {
            model: inks.hexes
            Item {
                id: dot
                required property string modelData
                readonly property bool on: modelData === inks.hex
                width: theme.space(6.5); height: theme.controlHeight
                Rectangle {
                    anchors.centerIn: parent
                    width: theme.space(6.5); height: width; radius: width / 2
                    color: "transparent"
                    border.width: 2
                    border.color: dot.on ? theme.accent : dotMouse.containsMouse ? theme.lineStrong : "transparent"
                }
                Rectangle {
                    id: ink
                    anchors.centerIn: parent
                    width: theme.space(4.5); height: width; radius: width / 2
                    color: dot.modelData
                    border.width: 1; border.color: theme.lineStrong
                }
                PressArea {
                    id: dotMouse
                    anchors.fill: parent; anchors.margins: 0
                    ringRadius: width / 2
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: inks.name + " " + dot.modelData
                    Accessible.checkable: true; Accessible.checked: dot.on
                    onActivated: { hexField.text = inks.hex; hexField.invalid = false; inks.picked(dot.modelData) }
                }
            }
        }
        Field {
            id: hexField
            text: inks.hex; mono: true; code: true; width: theme.space(23)
            accessibleName: inks.name
            onEdited: function(t) {
                t = t.trim().toLowerCase()
                if (/^[0-9a-f]{6}$/.test(t)) t = "#" + t
                invalid = !/^#[0-9a-f]{6}$/.test(t)
                if (!invalid && t !== inks.hex) inks.picked(t)
            }
            // A colour picked beside it takes back whatever was being typed
            Connections { target: inks; function onHexChanged() { hexField.text = inks.hex; hexField.invalid = false } }
        }
    }

    // The font, picked from the ones on this computer, each name set in its own face
    component FontPick: Corner {
        id: pick
        property string font: ""
        // The stock font is a kind, not a name: whatever the system draws sans-serif with
        property string plain: ""
        property string name: ""
        signal picked(string font)
        readonly property string shownName: font === plain ? words.t("settings-subtitles-font-default") : font
        height: theme.controlHeight
        radius: height / 2
        color: pickMouse.containsMouse || pop.opened ? theme.raised : theme.tile
        borderColor: pop.opened ? theme.focusRing : pickMouse.containsMouse ? theme.lineStrong : theme.line
        borderWidth: 1
        Text {
            anchors.fill: parent; anchors.leftMargin: theme.space(4); anchors.rightMargin: theme.space(4)
            verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
            text: pick.shownName; color: theme.text
            font.family: pick.font === pick.plain ? theme.fontFamily : pick.font; font.pointSize: theme.typeNormal
        }
        PressArea {
            id: pickMouse
            anchors.fill: parent; anchors.margins: 0
            Accessible.role: Accessible.ComboBox
            Accessible.name: pick.name; Accessible.description: pick.shownName
            onActivated: pop.opened ? pop.close() : pop.open()
        }
        QC.Popup {
            id: pop
            // Under the pill, or over it when the window has no room below
            property bool up: false
            y: up ? -height - theme.space(1) : pick.height + theme.space(1)
            width: Math.max(pick.width, theme.space(70))
            height: theme.space(84)
            margins: theme.space(2)
            padding: theme.space(1.5)
            focus: true
            closePolicy: QC.Popup.CloseOnEscape | QC.Popup.CloseOnPressOutsideParent
            enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: theme.motionNormal; easing.type: theme.easeOut } }
            exit: Transition { NumberAnimation { property: "opacity"; to: 0; duration: theme.motionFast; easing.type: theme.easeOut } }
            property var fonts: []
            readonly property var hits: {
                var q = find.text.trim().toLowerCase()
                return [pick.plain].concat(fonts).filter(function(f) { return q === "" || (f === pick.plain ? words.t("settings-subtitles-font-default") : f).toLowerCase().indexOf(q) >= 0 })
            }
            onHitsChanged: list.currentIndex = hits.length ? Math.max(0, find.text === "" ? hits.indexOf(pick.font) : 0) : -1
            onAboutToShow: {
                var win = pick.Window.window, top = pick.mapToItem(null, 0, 0).y
                up = !!win && win.height - top - pick.height < height + theme.space(3) && top > height
                find.text = ""
                if (!fonts.length) fonts = Qt.fontFamilies().filter(function(f) { return f && f[0] !== "." })
                list.currentIndex = Math.max(0, hits.indexOf(pick.font))
            }
            onOpened: { list.positionViewAtIndex(list.currentIndex, ListView.Center); find.focusInput(); frame.escapeStack.push("popover", pop) }
            onClosed: { frame.escapeStack.pop(pop); if (pickMouse.visible) pickMouse.forceActiveFocus() }
            Component.onDestruction: if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.pop(pop)
            function take(i) { if (i < 0 || i >= hits.length) return; var f = hits[i]; close(); pick.picked(f) }
            background: Corner { radius: theme.radiusTile; color: theme.glassFloat; borderColor: theme.lineStrong; borderWidth: 1; highlight: theme.glassHighlight }
            contentItem: Item {
                SearchField {
                    id: find
                    width: parent.width
                    placeholder: words.t("settings-subtitles-font-search")
                    shortcut: ""
                    onAccepted: pop.take(list.currentIndex)
                    onStepped: function(by) { list.currentIndex = Math.max(0, Math.min(pop.hits.length - 1, list.currentIndex + by)); list.positionViewAtIndex(list.currentIndex, ListView.Contain) }
                }
                ListView {
                    id: list
                    y: find.height + theme.space(1.5)
                    width: parent.width; height: parent.height - y
                    clip: true
                    model: pop.hits
                    boundsBehavior: Flickable.StopAtBounds
                    highlightFollowsCurrentItem: false
                    QC.ScrollBar.vertical: ThinScrollBar {}
                    WheelStep { flick: list }
                    delegate: Rectangle {
                        id: face
                        required property int index
                        required property string modelData
                        readonly property bool plain: modelData === pick.plain
                        width: list.width; height: theme.controlHeight
                        radius: theme.radiusInner(theme.space(1.5))
                        color: modelData === pick.font ? theme.accentSoft : index === list.currentIndex ? theme.floatHover : "transparent"
                        Text {
                            anchors.fill: parent; anchors.leftMargin: theme.space(3); anchors.rightMargin: theme.space(3)
                            verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
                            text: face.plain ? words.t("settings-subtitles-font-default") : face.modelData
                            color: face.modelData === pick.font ? theme.accentInk : theme.text
                            font.family: face.plain ? theme.fontFamily : face.modelData; font.pointSize: theme.typeNormal
                        }
                        PressArea { anchors.fill: parent; anchors.margins: 0; takesFocus: false; ring: false; Accessible.role: Accessible.MenuItem; Accessible.name: face.modelData; onEntered: list.currentIndex = face.index; onActivated: pop.take(face.index) }
                    }
                }
            }
        }
    }

    // A switch in half a row, the whole half its button
    component Flip: Item {
        id: flip
        property string label: ""
        property string icon: ""
        property string tip: ""
        property string tipSide: "bottom"
        property bool checked: false
        signal toggled(bool on)
        readonly property bool settingTarget: true
        property real flash: 0
        function pulse() { flipFlash.restart() }
        SequentialAnimation {
            id: flipFlash
            NumberAnimation { target: flip; property: "flash"; to: 1; duration: theme.motionFast }
            PauseAnimation { duration: theme.motionHold }
            NumberAnimation { target: flip; property: "flash"; to: 0; duration: theme.reducedMotion ? 0 : theme.motionSlow }
        }
        height: theme.textSpace(12)
        Rectangle {
            anchors.fill: parent
            radius: theme.radiusInner(theme.space(1.5))
            color: flip.flash > 0 ? theme.accentSoft : theme.raised
            opacity: flip.flash > 0 ? flip.flash : flipMouse.containsMouse ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
        }
        MouseArea { id: flipMouse; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: flip.toggled(!flip.checked) }
        Switch { id: knob; x: theme.space(3.5); anchors.verticalCenter: parent.verticalCenter; checked: flip.checked; accessibleName: flip.label; onToggled: function(on) { flip.toggled(on) } }
        Icon { id: flipMark; anchors.left: knob.right; anchors.leftMargin: theme.space(3.5); anchors.verticalCenter: parent.verticalCenter; glyph: flip.icon; size: theme.space(4.5); color: theme.textDim }
        Label { anchors.left: flipMark.right; anchors.leftMargin: theme.space(2); anchors.right: parent.right; anchors.rightMargin: theme.space(3); anchors.verticalCenter: parent.verticalCenter; text: flip.label; role: "ui"; elide: Text.ElideRight }
        Tooltip { text: flip.tip; side: flip.tipSide }
    }

    // One way to treat a styled file, as a picture of what it does: a line in the maker's look at
    // the maker's size, that look at the size set above, or the look set above
    component Look: Item {
        id: way
        property int mode: 0
        property string label: ""
        property string tip: ""
        readonly property bool on: tab.assModes[mode] === tab.assMode
        readonly property bool mine: mode === 2
        objectName: "subtitle-styled-" + mode
        height: shot.height + theme.space(2) + caption.height
        Corner {
            id: shot
            width: parent.width; height: theme.space(26)
            radius: theme.radiusMd
            color: theme.videoWell
            fillItem: art.status === Image.Ready ? art : null
            Image {
                id: art
                visible: false
                width: shot.width; height: shot.height
                source: tab.preview.path !== "" ? "file://" + tab.preview.path : ""
                sourceSize: Qt.size(Math.ceil(shot.width * shot.dpr), Math.ceil(shot.width * 9 / 16 * shot.dpr))
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
            Rectangle { visible: way.mine && tab.ts.box_opacity > 0; anchors.fill: line; anchors.margins: -theme.space(1); color: Qt.rgba(0, 0, 0, tab.ts.box_opacity) }
            Text {
                id: line
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(4)
                text: "Let's head back." // i18n: none
                font.family: way.mine ? tab.ts.font : theme.fontFamily
                font.pixelSize: Math.round(theme.space(4.5) * (way.mode === 0 ? 1.6 : tab.scale))
                font.bold: !way.mine || !!tab.ts.bold
                font.italic: !way.mine
                color: way.mine ? tab.hexOf(tab.ts.colour) : "#ffb3e6"
                style: way.mine && tab.ts.outline_size <= 0 ? Text.Normal : Text.Outline
                styleColor: way.mine ? tab.hexOf(tab.ts.outline_colour) : "#5b1f6e"
            }
        }
        Rectangle {
            anchors.fill: shot
            radius: shot.radius
            color: "transparent"
            border.width: way.on ? 2 : 1
            border.color: way.on ? theme.accent : press.containsMouse ? theme.lineStrong : theme.line
        }
        Label {
            id: caption
            anchors.top: shot.bottom; anchors.topMargin: theme.space(2)
            width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
            text: way.label; role: "ui"
            color: way.on || press.containsMouse ? theme.text : theme.textDim
        }
        PressArea {
            id: press
            anchors.fill: parent; anchors.margins: 0
            ringRadius: shot.radius
            Accessible.role: Accessible.RadioButton
            Accessible.name: way.label; Accessible.description: way.tip
            Accessible.checkable: true; Accessible.checked: way.on
            onActivated: tab.edit(function(d) { d.ass_override = tab.assModes[way.mode] })
        }
        Tooltip { text: way.tip }
    }

    // One order of languages: the picked ones, most wanted first, then the ones to add
    component Tongues: Cell {
        id: tongues
        property var codes: []
        property var usual: []
        property var every: []
        // The library's own languages once it was scanned: they take the usual ones' place
        property var found: []
        property var nameOf: function(code) { return code }
        signal picked(var codes)
        readonly property var names: codes.map(function(c) { return nameOf(c) })
        // The language without its region, as the player matches it: pt-BR is Portuguese here
        function tongueOf(code) { return nameOf(String(code).split(/[-_ (]/)[0]) }
        readonly property var taken: codes.map(function(c) { return tongueOf(c) })
        function free(list) { return list.filter(function(c) { return tongues.taken.indexOf(tongues.tongueOf(c)) < 0 }) }
        readonly property var offers: free(found.length ? found.slice(0, 8).map(function(l) { return l.code }) : usual)
        function inLibrary(code) { var n = tongueOf(code); return found.filter(function(l) { return tongueOf(l.code) === n })[0] || null }
        function filesOf(l) { return l ? words.t("settings-playback-language-files", { count: l.files, spellings: l.spellings.join(", ") }) : "" }
        readonly property var rest: free(found.map(function(l) { return l.code }).concat(every)).filter(function(c, i, all) { return tongues.offers.indexOf(c) < 0 && all.indexOf(c) === i })
        function add(code) { picked(codes.concat([code])) }
        Column {
            width: parent.width
            spacing: theme.space(3)
            Column {
                width: parent.width
                spacing: theme.space(1.5)
                visible: tongues.codes.length > 0
                Repeater {
                    model: tongues.codes
                    Rectangle {
                        id: tongue
                        required property int index
                        required property string modelData
                        readonly property var kept: tongues.inLibrary(modelData)
                        width: parent.width; height: theme.textSpace(10)
                        radius: theme.radiusMd
                        color: theme.raised
                        Label { id: rank; x: theme.space(3.5); anchors.verticalCenter: parent.verticalCenter; text: String(tongue.index + 1); role: "ledger"; color: theme.textDim }
                        Label { anchors.left: rank.right; anchors.leftMargin: theme.space(3); anchors.right: many.left; anchors.verticalCenter: parent.verticalCenter; text: tongues.names[tongue.index] || ""; role: "ui"; elide: Text.ElideRight }
                        Label { id: many; anchors.right: ends.left; anchors.rightMargin: theme.space(2); anchors.verticalCenter: parent.verticalCenter; text: tongue.kept ? String(tongue.kept.files) : ""; role: "ledger"; color: theme.textDim; Tooltip { text: tongues.filesOf(tongue.kept) } }
                        Row {
                            id: ends
                            anchors.right: parent.right; anchors.rightMargin: theme.space(1.5)
                            anchors.verticalCenter: parent.verticalCenter
                            Button {
                                visible: tongue.index > 0
                                round: true; bare: true; icon: "arrow-up"; glyphSize: theme.space(4)
                                accessibleName: words.t("settings-playback-language-up", { language: tongues.names[tongue.index] || "" })
                                onClicked: { var c = tongues.codes.slice(); c.splice(tongue.index - 1, 0, c.splice(tongue.index, 1)[0]); tongues.picked(c) }
                                Tooltip { text: parent.accessibleName }
                            }
                            Button {
                                round: true; bare: true; icon: "x"; glyphSize: theme.space(4)
                                accessibleName: words.t("settings-playback-language-remove", { language: tongues.names[tongue.index] || "" })
                                onClicked: tongues.picked(tongues.codes.filter(function(c, i) { return i !== tongue.index }))
                                Tooltip { text: parent.accessibleName }
                            }
                        }
                    }
                }
            }
            Flow {
                width: parent.width
                spacing: theme.space(1.5)
                Repeater {
                    model: tongues.offers
                    Chip {
                        required property string modelData
                        readonly property var kept: tongues.inLibrary(modelData)
                        text: tongues.nameOf(modelData); count: kept ? String(kept.files) : ""
                        icon: "plus"; mono: false; clickable: true
                        onClicked: tongues.add(modelData)
                        Tooltip { text: tongues.filesOf(parent.kept) }
                    }
                }
                Dropdown {
                    visible: tongues.rest.length > 0
                    minWidth: 0; index: -1
                    prefix: words.t("settings-playback-language-more")
                    options: tongues.rest.map(function(c) { return tongues.nameOf(c) })
                    onPicked: function(i) { tongues.add(tongues.rest[i]) }
                }
            }
        }
    }

    // ---- The page

    Panel {
        title: words.t("settings-playback-title")
        Grid {
            id: flips
            x: -theme.space(3.5)
            width: parent.width + theme.space(7)
            columns: width < theme.space(120) ? 1 : 2
            readonly property real cellWidth: Math.floor(width / columns)
            Flip { width: flips.cellWidth; icon: "skip-forward"; label: words.t("settings-playback-skip-intros"); tip: words.t("settings-playback-skip-intros-tip"); tipSide: "top"; checked: !!tab.skip.intro; onToggled: function(on) { tab.setSkip(on, !!tab.skip.outro) } }
            Flip { width: flips.cellWidth; icon: "chevrons-right"; label: words.t("settings-playback-skip-outros"); tip: words.t("settings-playback-skip-outros-tip"); tipSide: "top"; checked: !!tab.skip.outro; onToggled: function(on) { tab.setSkip(!!tab.skip.intro, on) } }
            Flip { width: flips.cellWidth; icon: "list-video"; label: words.t("settings-playback-name-next"); tip: words.t("settings-playback-name-next-tip"); checked: frame.prefs.nextNamesEpisode; onToggled: function(on) { frame.prefs.nextNamesEpisode = on } }
            Flip { objectName: "settings-crop-bars"; width: flips.cellWidth; icon: "crop"; label: words.t("settings-playback-crop-bars"); tip: words.t("settings-playback-crop-bars-tip"); checked: frame.prefs.cropBlackBars; onToggled: function(on) { frame.prefs.cropBlackBars = on } }
        }
    }

    Panel {
        title: words.t("settings-playback-languages")
        Item {
            width: parent.width
            height: tongueGrid.height + theme.space(3.5) * 2

            // On the heading's line: the scan, then how far it is and a way to stop it
            Item {
                anchors.right: parent.right; anchors.rightMargin: -theme.space(5)
                y: -theme.space(1.5) - theme.space(3) - height
                width: scanButton.width; height: theme.controlHeight
                Button {
                    id: scanButton
                    objectName: "languages-scan"
                    anchors.right: parent.right
                    msg: "settings-playback-scan"; icon: "scan-search"; flat: true
                    interactive: !tab.scanning
                    opacity: tab.scanning ? 0 : 1; visible: opacity > 0
                    Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                    onClicked: tab.scanLibrary()
                    Tooltip { msg: "settings-playback-scan-tip"; side: "top" }
                }
                Row {
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                    spacing: theme.space(3)
                    opacity: tab.scanning ? 1 : 0; visible: opacity > 0
                    Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: theme.space(36); height: theme.space(1); radius: height / 2
                        color: theme.glassEdgeStrong
                        Rectangle {
                            height: parent.height; radius: parent.radius; color: theme.accent
                            width: tab.scanning && tab.scanning.total > 0 ? parent.width * tab.scanning.done / tab.scanning.total : 0
                            Behavior on width { NumberAnimation { duration: theme.reducedMotion ? 0 : 300; easing.type: theme.easeOut } }
                        }
                    }
                    Label { anchors.verticalCenter: parent.verticalCenter; role: "ledger"; color: theme.textDim; text: tab.scanning && tab.scanning.total > 0 ? tab.scanning.done + " / " + tab.scanning.total : "" }
                    Button {
                        objectName: "languages-scan-stop"
                        round: true; bare: true; icon: "x"; glyphSize: theme.space(4)
                        accessibleName: words.t("settings-playback-scan-stop")
                        onClicked: if (tab.scanning) Door.call("CancelJob", { job: tab.scanning.id })
                        Tooltip { msg: "settings-playback-scan-stop" }
                    }
                }
            }
            Grid {
                id: tongueGrid
                y: theme.space(3.5)
                width: parent.width
                columns: width < theme.space(120) ? 1 : 2
                columnSpacing: theme.space(8); rowSpacing: theme.space(6)
                readonly property real cellWidth: Math.floor((width - columnSpacing * (columns - 1)) / columns)
                Tongues {
                    objectName: "settings-subtitle-languages"
                    width: tongueGrid.cellWidth; icon: "captions"; loud: true; label: words.t("settings-playback-subtitle-languages"); tip: words.t("settings-playback-subtitle-languages-tip")
                    codes: tab.defaults.subtitle_languages || []; nameOf: tab.languageName; every: tab.languageCodes
                    usual: ["en", "es", "pt", "fr", "de"]; found: tab.library.subtitles
                    onPicked: function(c) { tab.edit(function(d) { d.subtitle_languages = c }) }
                }
                Tongues {
                    objectName: "settings-audio-languages"
                    width: tongueGrid.cellWidth; icon: "volume-2"; loud: true; label: words.t("settings-playback-audio-languages"); tip: words.t("settings-playback-audio-languages-tip")
                    codes: tab.defaults.audio_languages || []; nameOf: tab.languageName; every: tab.languageCodes
                    usual: ["ja", "en", "zh", "ko", "es"]; found: tab.library.audio
                    onPicked: function(c) { tab.edit(function(d) { d.audio_languages = c }) }
                }
            }
        }
    }

    Panel {
        id: subtitlesPanel
        objectName: "settings-subtitles"
        title: words.t("settings-subtitles-title")
        bare: true
        stretch: Item {
            anchors.fill: parent
            implicitHeight: stage.height + theme.space(3) + look.height

            // Everything back, on the heading's line, while there is anything to put back
            Item {
                id: startOver
                readonly property bool settingTarget: true
                readonly property string label: words.t("settings-subtitles-start-over")
                function pulse() { startButton.forceActiveFocus() }
                anchors.right: parent.right
                y: -theme.space(3) - height
                width: startButton.width; height: startButton.height
                Button {
                    id: startButton
                    objectName: "subtitle-reset"
                    msg: "settings-subtitles-start-over"; icon: "rotate-ccw"; flat: true
                    interactive: tab.restyled
                    opacity: tab.restyled ? 1 : 0
                    visible: opacity > 0
                    Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                    onClicked: tab.resetStyle()
                }
            }

            // ---- The picture, and the lines on it as the handle to move and size them by
            Item {
                id: stage
                width: parent.width
                height: Math.round(width * 9 / 16)

                // The lines as mpv breaks them, to know how much room they take
                readonly property var sample: ["Even after all this time, the evening sky still looks the same.", "Let's head back before the last train leaves."] // i18n: none
                TextMetrics { id: first; font.family: tab.ts.font; font.pixelSize: 100; font.bold: !!tab.ts.bold; text: stage.sample[0] }
                TextMetrics { id: second; font: first.font; text: stage.sample[1] }
                FontMetrics { id: faceMetrics; font: first.font }
                // Their width at normal size, in heights of the picture
                function reach(px) { return px / Math.max(1, faceMetrics.height) * 38 / 720 }
                readonly property real widest: reach(Math.max(first.advanceWidth, second.advanceWidth))
                readonly property real room: 16 / 9 - 2 * 19 / 720
                function linesAt(s) { return Math.ceil(reach(first.advanceWidth) * s / room) + Math.ceil(reach(second.advanceWidth) * s / room) }

                // What is drawn: the saved values, gliding there after a click, on the pointer
                // during a drag
                readonly property bool held: mover.pressed || corners.held
                property real shownPlace: tab.place
                property real shownScale: tab.scale
                Behavior on shownPlace { enabled: tab.previewWanted && !stage.held; NumberAnimation { duration: theme.reducedMotion ? 0 : 420; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] } }
                Behavior on shownScale { enabled: tab.previewWanted && !stage.held && !sizeDial.pressed; NumberAnimation { duration: theme.reducedMotion ? 0 : 420; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] } }
                readonly property var drawn: {
                    var d = JSON.parse(JSON.stringify(tab.defaults))
                    if (d.text_style) { d.scale = shownScale; d.text_style.position = shownPlace }
                    return d
                }

                Rectangle {
                    anchors.fill: parent
                    radius: theme.radiusTile
                    color: theme.videoWell
                    clip: true
                    Loader {
                        anchors.fill: parent
                        active: tab.previewWanted
                        sourceComponent: SubtitlePreview { defaults: stage.drawn; path: tab.preview.path; subtitle: tab.preview.subtitle }
                    }
                }

                // The three places a drag lands on, shown while one goes on
                Repeater {
                    model: 3
                    Rectangle {
                        required property int index
                        readonly property real foot: tab.placeOf(index, tab.scale) / 100 * (1 - tab.marginOf(tab.scale))
                        x: theme.space(5); width: stage.width - x * 2; height: 1
                        y: Math.round(stage.height * foot)
                        color: "#ffffff"
                        opacity: !mover.pressed ? 0 : tab.spot === index ? 0.9 : 0.3
                        Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                    }
                }

                Item {
                    id: box
                    objectName: "subtitle-lines"
                    readonly property real pad: theme.space(2)
                    readonly property real tall: tab.blockOf(stage.shownScale) * stage.height
                    readonly property real foot: Math.max(tall, stage.shownPlace / 100 * (1 - tab.marginOf(stage.shownScale)) * stage.height)
                    width: Math.min(stage.width - theme.space(4), stage.widest * stage.shownScale * stage.height + theme.space(4) * 2)
                    height: tall + pad * 2
                    x: (stage.width - width) / 2
                    y: Math.max(theme.space(1), Math.min(stage.height - height - theme.space(1), foot - tall - pad))
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Slider
                    Accessible.name: words.t("settings-subtitles-position")
                    Accessible.focusable: true
                    Keys.onUpPressed: tab.setPlace(tab.place - 1)
                    Keys.onDownPressed: tab.setPlace(tab.place + 1)

                    readonly property bool lit: stage.held || hover.hovered || activeFocus
                    HoverHandler { id: hover; margin: theme.space(3) }
                    // A white line with a dark one inside it, so it reads on any picture
                    Rectangle {
                        anchors.fill: parent
                        radius: theme.radiusSm
                        color: "transparent"
                        border.width: 1; border.color: "#ffffff"
                        opacity: box.lit ? 0.95 : 0.4
                        Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                        Rectangle { anchors.fill: parent; anchors.margins: 1; radius: parent.radius - 1; color: "transparent"; border.width: 1; border.color: Qt.rgba(0, 0, 0, 0.45) }
                    }
                    MouseArea {
                        id: mover
                        anchors.fill: parent
                        preventStealing: true
                        cursorShape: Qt.SizeVerCursor
                        property real grabY: 0
                        property real grabPlace: 100
                        onPressed: function(m) { box.forceActiveFocus(); grabY = mapToItem(stage, 0, m.y).y; grabPlace = tab.place }
                        onPositionChanged: function(m) {
                            if (!pressed) return
                            var p = grabPlace + (mapToItem(stage, 0, m.y).y - grabY) / stage.height / (1 - tab.marginOf(tab.scale)) * 100
                            for (var i = 0; i < 3; i++) if (Math.abs(p - tab.placeOf(i, tab.scale)) < 2.5) p = tab.placeOf(i, tab.scale)
                            if (Math.round(p) !== tab.place) tab.setPlace(p)
                        }
                        onDoubleClicked: tab.setPlace(100)
                    }
                    Repeater {
                        id: corners
                        property bool held: false
                        model: 4
                        Rectangle {
                            id: corner
                            objectName: "subtitle-corner-" + index
                            required property int index
                            readonly property bool east: index % 2 === 1
                            readonly property bool low: index > 1
                            x: east ? box.width - width / 2 : -width / 2
                            y: low ? box.height - height / 2 : -height / 2
                            width: theme.space(2.5); height: width; radius: width / 2
                            color: "#ffffff"
                            border.width: 1; border.color: Qt.rgba(0, 0, 0, 0.45)
                            opacity: box.lit ? 1 : 0.55
                            scale: theme.reducedMotion ? 1 : grip.pressed ? 1.3 : grip.containsMouse ? 1.2 : 1
                            Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                            Behavior on scale { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                            MouseArea {
                                id: grip
                                anchors.centerIn: parent
                                width: theme.hitMin; height: width
                                hoverEnabled: true; preventStealing: true
                                cursorShape: corner.east === corner.low ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor
                                property real grabX: 1
                                property real grabScale: 1
                                function out(m) { return Math.max(1, Math.abs(mapToItem(stage, m.x, 0).x - stage.width / 2)) }
                                onPressedChanged: corners.held = pressed
                                onPressed: function(m) { grabX = out(m); grabScale = tab.scale }
                                onPositionChanged: function(m) {
                                    if (!pressed) return
                                    var s = grabScale * out(m) / grabX
                                    if (Math.abs(s - tab.stock.scale) < 0.075) s = tab.stock.scale
                                    s = Math.max(0.5, Math.min(2, Math.round(s * 20) / 20))
                                    if (s !== tab.scale) tab.setScale(s)
                                }
                                onDoubleClicked: tab.setScale(tab.stock.scale)
                            }
                        }
                    }
                }
            }

            // ---- The look, under it
            Rectangle {
                id: look
                y: stage.height + theme.space(3)
                width: parent.width
                height: cells.height + theme.space(5) * 2
                radius: theme.radiusTile
                color: theme.tile
                Column {
                    id: cells
                    x: theme.space(5); y: theme.space(5)
                    width: parent.width - x * 2
                    spacing: theme.space(6)
                    readonly property bool narrow: width < theme.space(150)
                    readonly property real gap: theme.space(8)
                    readonly property real half: narrow ? width : Math.floor((width - gap) / 2)
                    Grid {
                        columns: cells.narrow ? 1 : 2
                        columnSpacing: cells.gap; rowSpacing: cells.spacing
                        Cell {
                            width: cells.half; icon: "a-large-small"; label: words.t("settings-subtitles-size"); value: tab.trim(tab.scale, 2) + "\u00d7"
                            changed: tab.scale !== tab.stock.scale; onUndo: tab.setScale(tab.stock.scale)
                            Dial { id: sizeDial; objectName: "subtitle-size"; name: parent.parent.label; from: 0.5; to: 2; stepSize: 0.05; home: tab.stock.scale; held: tab.scale; onPicked: function(v) { tab.setScale(v) } }
                        }
                        Cell {
                            width: cells.half; icon: "move-vertical"; label: words.t("settings-subtitles-position")
                            changed: tab.spot !== 2; onUndo: tab.setPlace(100)
                            Seg { objectName: "subtitle-place"; accessibleName: parent.parent.label; options: [words.t("settings-subtitles-top"), words.t("settings-subtitles-middle"), words.t("settings-subtitles-bottom")]; index: tab.spot; onPicked: function(i) { tab.setPlace(tab.placeOf(i, tab.scale)) } }
                        }
                        Cell {
                            id: fontCell
                            width: cells.half; icon: "type"; label: words.t("settings-subtitles-font")
                            changed: tab.ts.font !== tab.stock.text_style.font || !!tab.ts.bold !== tab.stock.text_style.bold
                            onUndo: tab.edit(function(d) { d.text_style.font = tab.stock.text_style.font; d.text_style.bold = tab.stock.text_style.bold })
                            Row {
                                spacing: theme.space(2)
                                FontPick { objectName: "subtitle-font"; width: fontCell.width - bold.width - parent.spacing; name: fontCell.label; font: tab.ts.font; plain: tab.stock.text_style.font; onPicked: function(f) { tab.style("font", f) } }
                                Chip {
                                    id: bold
                                    // Search finds Bold by this name
                                    readonly property bool settingTarget: true
                                    readonly property string label: text
                                    function pulse() { fontCell.pulse() }
                                    objectName: "subtitle-bold"
                                    msg: "settings-subtitles-bold"; mono: false; clickable: true; selected: !!tab.ts.bold
                                    Accessible.role: Accessible.CheckBox; Accessible.checkable: true; Accessible.checked: selected
                                    onClicked: tab.style("bold", !tab.ts.bold)
                                }
                            }
                        }
                        Cell {
                            width: cells.half; icon: "baseline"; label: words.t("settings-subtitles-text-colour")
                            changed: inkText.hex !== tab.hexOf(tab.stock.text_style.colour); onUndo: tab.style("colour", tab.stock.text_style.colour)
                            Inks { id: inkText; objectName: "subtitle-ink"; name: parent.parent.label; hexes: ["#ffffff", "#d0d0d0", "#ffe14d", "#8fe0ff", "#a6f0a0"]; hex: tab.hexOf(tab.ts.colour); onPicked: function(h) { tab.style("colour", tab.colourOf(h)) } }
                        }
                        Cell {
                            width: cells.half; icon: "paint-bucket"; label: words.t("settings-subtitles-outline-colour")
                            changed: inkLine.hex !== tab.hexOf(tab.stock.text_style.outline_colour); onUndo: tab.style("outline_colour", tab.stock.text_style.outline_colour)
                            Inks { id: inkLine; name: parent.parent.label; hexes: ["#000000", "#3a3a3a", "#13294b", "#4a1530", "#ffffff"]; hex: tab.hexOf(tab.ts.outline_colour); onPicked: function(h) { tab.style("outline_colour", tab.colourOf(h)) } }
                        }
                        Cell {
                            width: cells.half; icon: "type-outline"; label: words.t("settings-subtitles-outline"); value: tab.trim(tab.ts.outline_size, 2)
                            changed: tab.ts.outline_size !== tab.stock.text_style.outline_size; onUndo: tab.style("outline_size", tab.stock.text_style.outline_size)
                            Dial { name: parent.parent.label; from: 0; to: Math.max(5, tab.ts.outline_size); stepSize: 0.05; home: tab.stock.text_style.outline_size; held: tab.ts.outline_size; onPicked: function(v) { tab.style("outline_size", Number(v.toFixed(2))) } }
                        }
                        Cell {
                            width: cells.half; icon: "blend"; label: words.t("settings-subtitles-shadow"); value: tab.trim(tab.ts.shadow_offset, 1)
                            changed: tab.ts.shadow_offset !== tab.stock.text_style.shadow_offset; onUndo: tab.style("shadow_offset", tab.stock.text_style.shadow_offset)
                            Dial { name: parent.parent.label; from: 0; to: Math.max(5, tab.ts.shadow_offset); stepSize: 0.1; home: tab.stock.text_style.shadow_offset; held: tab.ts.shadow_offset; onPicked: function(v) { tab.style("shadow_offset", Number(v.toFixed(1))) } }
                        }
                        Cell {
                            width: cells.half; icon: "rectangle-ellipsis"; label: words.t("settings-subtitles-box"); value: Math.round(tab.ts.box_opacity * 100) + "%"
                            changed: tab.ts.box_opacity !== tab.stock.text_style.box_opacity; onUndo: tab.style("box_opacity", tab.stock.text_style.box_opacity)
                            Dial { name: parent.parent.label; from: 0; to: 1; stepSize: 0.05; home: tab.stock.text_style.box_opacity; held: tab.ts.box_opacity; onPicked: function(v) { tab.style("box_opacity", Number(v.toFixed(2))) } }
                        }
                    }
                    // Files that bring a look of their own, and how much of it to keep
                    Cell {
                        width: parent.width; icon: "sparkles"; label: words.t("settings-subtitles-styled"); tip: words.t("settings-subtitles-styled-tip")
                        changed: tab.assMode !== tab.stock.ass_override; onUndo: tab.edit(function(d) { d.ass_override = tab.stock.ass_override })
                        Grid {
                            id: looks
                            width: parent.width
                            columns: cells.narrow ? 1 : 3
                            columnSpacing: theme.space(3); rowSpacing: theme.space(3)
                            readonly property real each: Math.floor((width - columnSpacing * (columns - 1)) / columns)
                            Look { width: looks.each; mode: 0; label: words.t("settings-subtitles-as-made"); tip: words.t("settings-subtitles-as-made-tip") }
                            Look { width: looks.each; mode: 1; label: words.t("settings-subtitles-size-only"); tip: words.t("settings-subtitles-size-only-tip") }
                            Look { width: looks.each; mode: 2; label: words.t("settings-subtitles-mine"); tip: words.t("settings-subtitles-mine-tip") }
                        }
                    }
                }
            }
        }
    }

    // Watch together (#846): the name others in a room see. Kept per machine, like the relay.
    Panel {
        title: words.t("settings-playback-together")
        SettingRow { icon: "user-round-pen"; label: words.t("settings-playback-room-name")
            PrivacyBlur {
                id: roomNameBlur
                width: roomNameField.width; height: roomNameField.height
                Field { id: roomNameField; objectName: "settings-room-name"; text: roomNameBlur.blurred ? roomNameBlur.mask(Door.preferences.room_name || "") : (Door.preferences.room_name || ""); placeholder: roomNameBlur.blurred ? roomNameBlur.mask(frame.room.suggestedName || words.t("settings-playback-room-name-placeholder")) : (frame.room.suggestedName || words.t("settings-playback-room-name-placeholder")); width: theme.space(48)
                    accessibleName: words.t("settings-playback-room-name")
                    onEdited: function(t) { if (t.trim() !== "" && t.trim() !== (Door.preferences.room_name || "") && !frame.room.setName(t)) frame.toast(frame.room.error) } }
            } }
    }
    Panel {
        title: words.t("settings-playback-advanced")
        SettingRow { icon: "file-sliders"; label: words.t("settings-playback-my-mpv")
            status: Player.configLayers.length ? Player.configLayers.join("\n") : words.t("settings-playback-no-mpv-conf")
            redactStatus: Player.configLayers.length > 0
            Switch { checked: Player.useMyMpvConf; onToggled: function(on) { Player.setUseMyMpvConf(on) } } }
    }
}
