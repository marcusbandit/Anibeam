// The theme maker (#1900): a small panel that floats over the app, which wears the colours as
// they are picked. A ground and an accent make a whole theme; More colors opens the rest of
// it. Light and dark are two drafts under one name, and Save keeps each one that was
// touched. It can be dragged by its head and stays open from page to page, so a theme can be
// seen on the library as well as on Settings.
import QtQuick
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

Sheet {
    id: root
    objectName: "theme-editor"
    shield: false
    kind: "sheet"
    focusBack: "prev"
    padding: theme.space(5)
    width: Math.min(theme.textSpace(84), frame.width - margin * 2)
    height: Math.min(padding * 2 + head.height + gap + list.contentHeight + gap + foot.height, frame.height - margin * 2)
    readonly property real gap: theme.space(4)
    readonly property real margin: theme.space(4)

    property string mode: "dark"
    // By mode: the sixteen slots, the ones picked one by one (a new ground leaves those be),
    // whether it was changed here, and the file it came from
    property var drafts: ({})
    property var picked: ({})
    property var touched: ({})
    property var stems: ({})
    readonly property bool editing: Object.keys(stems).length > 0
    property string openSlot: ""
    property bool more: false
    property bool failed: false
    property bool asking: false
    readonly property var mainSlots: [{ slot: "base00", msg: "settings-theme-background" }, { slot: "base07", msg: "settings-theme-accent" }]
    readonly property var moreSlots: [{ slot: "base01", msg: "settings-theme-surface" }, { slot: "base02", msg: "settings-theme-raised" }, { slot: "base03", msg: "settings-theme-lines" },
                                      { slot: "base05", msg: "settings-theme-text" }, { slot: "base04", msg: "settings-theme-text-dim" },
                                      { slot: "base08", msg: "settings-theme-red" }, { slot: "base09", msg: "settings-theme-orange" }, { slot: "base0A", msg: "settings-theme-yellow" },
                                      { slot: "base0B", msg: "settings-theme-green" }, { slot: "base0C", msg: "settings-theme-teal" }, { slot: "base0D", msg: "settings-theme-blue" },
                                      { slot: "base0E", msg: "settings-theme-purple" }]
    readonly property var modes: ["light", "dark"]
    // The name as it will be kept (theme/own.rs, clean)
    readonly property string kept: nameField.text.replace(/"/g, "").replace(/\s+/g, " ").trim() // i18n: none
    function keeps(m) { return m === mode || !!touched[m] || !!stems[m] }
    // Another theme of one's own that has this name in a mode Save would write, or null
    readonly property var taken: Theme.themes.find(function(t) { return t.slots && t.stem !== stems[t.mode] && keeps(t.mode) && t.name.toLowerCase() === kept.toLowerCase() }) || null

    function put(map, key, value) { var out = Object.assign({}, map); out[key] = value; return out }
    function derived(bg, accent) { return JSON.parse(Theme.deriveTheme(String(bg), String(accent))) }
    function freeName() {
        var base = words.t("settings-theme-default-name"), name = base
        for (var n = 2; Theme.themes.some(function(t) { return t.slots && t.name.toLowerCase() === name.toLowerCase() }); n++) name = base + " " + n
        return name
    }
    function begin(name) {
        openSlot = "base00"; more = false; failed = false; asking = false; touched = ({})
        nameField.text = name
        list.contentY = 0
        if (!shown) { x = frame.width - width - margin * 2; y = Math.max(margin, frame.height - height - margin * 2) }
        present()
        wear()
        nameField.focusInput()
    }
    // A new one starts from the colours the app wears
    function create() {
        stems = ({}); picked = ({ light: {}, dark: {} })
        mode = Theme.resolvedMode
        drafts = ({ light: derived(Theme.light.bg, Theme.light.accent), dark: derived(Theme.dark.bg, Theme.dark.accent) })
        begin(freeName())
    }
    // One of the person's own, with the other mode saved under the same name. Two files may
    // share a name and a mode, so this one is always the one asked for.
    function edit(t) {
        var d = {}, s = {}, p = { light: {}, dark: {} }
        var other = Theme.themes.find(function(o) { return o.slots && o.name === t.name && o.mode !== t.mode })
        var files = other ? [t, other] : [t]
        files.forEach(function(o) {
            d[o.mode] = JSON.parse(o.slots); s[o.mode] = o.stem
            var plain = derived(d[o.mode].base00, d[o.mode].base07)
            for (var k in plain) if (plain[k] !== d[o.mode][k]) p[o.mode][k] = d[o.mode][k]
        })
        modes.forEach(function(m) { if (!d[m]) d[m] = derived(Theme[m].bg, d[t.mode].base07) })
        drafts = d; stems = s; picked = p; mode = t.mode
        begin(t.name)
    }
    function pick(slot, colour) {
        var hex = String(colour).toLowerCase(), d = drafts[mode]
        if (!d || d[slot] === hex) return
        if (slot === "base00" || slot === "base07") {
            d = Object.assign(derived(slot === "base00" ? hex : d.base00, slot === "base07" ? hex : d.base07), picked[mode])
            // A file from elsewhere may name its accent's colour in this slot by hand
            d[slot] = hex
        } else {
            picked = put(picked, mode, put(picked[mode], slot, hex))
            d = put(d, slot, hex)
        }
        drafts = put(drafts, mode, d)
        touched = put(touched, mode, true)
        failed = false
        Qt.callLater(wear)
    }
    function wear() { if (shown) Theme.tryTheme(mode, JSON.stringify(drafts[mode])) }
    function save() {
        if (taken || kept === "") return
        // The one on screen last, so it is the one the app wears
        var order = modes.filter(function(m) { return m !== mode && keeps(m) }).concat([mode])
        for (var i = 0; i < order.length; i++) {
            var m = order[i]
            if (!Theme.saveTheme(kept, m, JSON.stringify(drafts[m]), stems[m] || "")) { failed = true; return }
            var now = Theme.themes.find(function(t) { return t.slots && t.mode === m && t.name === kept })
            if (now) stems = put(stems, m, now.stem)
        }
        if (Theme.mode !== "system" && Theme.mode !== mode) Theme.pickMode(mode)
        shut("saved")
    }
    function remove() {
        for (var m in stems) if (!Theme.deleteTheme(stems[m])) { failed = true; asking = false; return }
        shut("deleted")
    }
    onClosed: { asking = false; Theme.stopTrying() }
    Component.onDestruction: Theme.stopTrying()

    // Kept on the window when that is resized
    function hold() { x = Math.max(margin, Math.min(x, frame.width - width - margin)); y = Math.max(margin, Math.min(y, frame.height - height - margin)) }
    onWidthChanged: if (shown) hold()
    onHeightChanged: if (shown) hold()
    Connections {
        target: frame
        function onWidthChanged() { if (root.shown) root.hold() }
        function onHeightChanged() { if (root.shown) root.hold() }
    }

    Item {
        id: head
        width: parent.width
        height: theme.controlHeight
        Label {
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - closeButton.width - theme.space(2)
            role: "heading"
            font.pointSize: theme.typeLarge
            elide: Text.ElideRight
            text: words.t(root.editing ? "settings-theme-edit" : "settings-theme-create")
        }
        // The whole top of the panel moves it, out to its edges
        Item {
            anchors.fill: parent
            anchors.margins: -root.padding
            anchors.bottomMargin: 0
            HoverHandler { cursorShape: drag.active ? Qt.ClosedHandCursor : Qt.OpenHandCursor }
            DragHandler {
                id: drag
                target: root
                xAxis.minimum: root.margin; xAxis.maximum: Math.max(root.margin, frame.width - root.width - root.margin)
                yAxis.minimum: root.margin; yAxis.maximum: Math.max(root.margin, frame.height - root.height - root.margin)
            }
        }
        Button {
            id: closeButton
            objectName: "theme-editor-close"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            bare: true; round: true; icon: "x"
            accessibleName: words.t("action-close")
            onClicked: root.close()
        }
    }

    Flickable {
        id: list
        y: head.height + root.gap
        // Room for the focus rings on both sides
        x: -theme.space(1.5)
        width: parent.width - x * 2
        height: foot.y - root.gap - y
        contentHeight: fields.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        QC.ScrollBar.vertical: ThinScrollBar {}
        WheelStep { flick: list }
        Column {
            id: fields
            x: -list.x
            width: list.width - x * 2
            topPadding: theme.space(1); bottomPadding: topPadding
            spacing: theme.space(3)
            Field {
                id: nameField
                objectName: "theme-editor-name"
                width: parent.width
                placeholder: words.t("settings-theme-name")
                accessibleName: words.t("settings-theme-name")
                invalid: root.taken !== null
            }
            Label {
                objectName: "theme-editor-error"
                visible: text !== ""
                width: parent.width
                wrapMode: Text.Wrap
                color: theme.red
                text: root.failed ? words.t("settings-theme-save-failed") : !root.taken ? ""
                      : words.t(root.taken.mode === "light" ? "settings-theme-taken-light" : "settings-theme-taken-dark", { name: root.taken.name })
            }
            Seg {
                objectName: "theme-editor-mode"
                accessibleName: words.t("settings-appearance-mode")
                options: root.modes.map(function(m) { return { text: words.t("settings-appearance-mode-" + m), icon: m === "light" ? "sun" : "moon", name: m } })
                index: root.modes.indexOf(root.mode)
                onPicked: function(i) { root.mode = root.modes[i]; root.wear() }
            }
            Column {
                width: parent.width
                Repeater { model: root.mainSlots; Well {} }
                Item {
                    width: parent.width
                    height: theme.textSpace(10)
                    Label { anchors.verticalCenter: parent.verticalCenter; width: parent.width - theme.space(8); elide: Text.ElideRight; text: words.t("settings-theme-more"); color: moreArea.containsMouse ? theme.text : theme.textDim }
                    Icon {
                        anchors.right: parent.right
                        anchors.rightMargin: theme.space(2)
                        anchors.verticalCenter: parent.verticalCenter
                        glyph: "chevron-down"
                        size: theme.space(4.5)
                        color: moreArea.containsMouse ? theme.text : theme.textDim
                        rotation: root.more ? 180 : 0
                        Behavior on rotation { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                    }
                    PressArea {
                        id: moreArea
                        objectName: "theme-editor-more"
                        anchors.fill: parent
                        ringRadius: theme.radiusSm
                        Accessible.name: words.t("settings-theme-more")
                        onActivated: root.more = !root.more
                    }
                }
                Repeater { model: root.more ? root.moreSlots : []; Well {} }
            }
        }
    }

    Item {
        id: foot
        width: parent.width
        height: root.asking ? ask.height : theme.controlHeight
        anchors.bottom: parent.bottom
        InlineConfirm {
            id: ask
            objectName: "theme-editor-ask"
            visible: root.asking
            maxWidth: parent.width
            question: words.t("settings-theme-delete-ask", { name: nameField.text })
            confirmText: words.t("action-delete")
            onAccepted: root.remove()
            onKept: root.asking = false
        }
        Button {
            objectName: "theme-editor-delete"
            visible: root.editing && !root.asking
            icon: "trash-2"; bare: true; round: true; danger: true
            accessibleName: words.t("action-delete")
            onClicked: root.asking = true
        }
        Row {
            visible: !root.asking
            anchors.right: parent.right
            spacing: theme.space(2)
            Button { objectName: "theme-editor-cancel"; msg: "action-cancel"; flat: true; onClicked: root.close() }
            Button { objectName: "theme-editor-save"; msg: "action-save"; primary: true; enabled: root.kept !== "" && !root.taken; onClicked: root.save() }
        }
    }

    // One colour: what it looks like, its name and its code. A click opens the picker under it.
    component Well: Column {
        id: well
        required property var modelData
        readonly property string slot: modelData.slot
        readonly property string hex: root.drafts[root.mode] ? root.drafts[root.mode][slot] : "#000000"
        readonly property bool opened: root.openSlot === slot
        width: parent ? parent.width : 0
        Item {
            width: parent.width
            height: theme.textSpace(10)
            Rectangle {
                id: chip
                anchors.verticalCenter: parent.verticalCenter
                width: theme.space(7); height: width
                radius: theme.radiusSm
                color: well.hex
                border.width: 1
                border.color: theme.lineStrong
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                x: chip.width + theme.space(3)
                width: code.x - x - theme.space(2)
                elide: Text.ElideRight
                text: words.t(well.modelData.msg)
                color: well.opened || area.containsMouse ? theme.text : theme.textDim
            }
            PressArea {
                id: area
                objectName: "theme-editor-" + well.slot   // a --drive target
                anchors.fill: parent
                anchors.rightMargin: code.width + theme.space(2)
                ringRadius: theme.radiusSm
                Accessible.name: words.t(well.modelData.msg)
                onActivated: root.openSlot = well.opened ? "" : well.slot
            }
            Field {
                id: code
                objectName: "theme-editor-" + well.slot + "-code"
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: theme.textSpace(24)
                mono: true
                accessibleName: words.t(well.modelData.msg) + ", " + words.t("settings-theme-hex")
                text: well.hex
                invalid: !/^#?[0-9a-f]{0,6}$/i.test(text.trim())
                function take(digits) {
                    var hit = text.trim().match(/^#?([0-9a-f]+)$/i)
                    if (hit && hit[1].length === digits) root.pick(well.slot, String(Qt.color("#" + hit[1])))
                }
                onTextChanged: take(6)
                // Three digits stand for six, and half a code goes back to the colour that stands
                onEdited: { take(3); code.text = well.hex }
            }
            Connections { target: well; function onHexChanged() { if (code.text.trim().replace("#", "").toLowerCase() !== well.hex.slice(1)) code.text = well.hex } }
        }
        Loader {
            active: well.opened
            visible: active
            width: parent.width
            sourceComponent: Picker { value: well.hex; onPicked: function(c) { root.pick(well.slot, c) } }
        }
    }

    // The round handle on the picker
    component Knob: Rectangle {
        width: theme.space(4.5); height: width; radius: width / 2
        border.width: theme.space(0.5); border.color: "#ffffff"
        Rectangle { anchors.fill: parent; anchors.margins: -1; z: -1; radius: width / 2; color: "transparent"; border.width: 1; border.color: Qt.rgba(0, 0, 0, 0.35) }
    }

    // A square of one hue, paler to the left and darker to the foot, over a strip of every
    // hue. The hue is kept here, since a grey has none to read back.
    component Picker: Column {
        id: picker
        property color value: "#000000"
        signal picked(color c)
        property real h: 0
        property real s: 0
        property real v: 0
        onValueChanged: read()
        Component.onCompleted: read()
        function read() {
            if (String(Qt.hsva(h, s, v, 1)) === String(value)) return
            if (value.hsvHue >= 0) h = value.hsvHue
            if (value.hsvValue > 0) s = value.hsvSaturation
            v = value.hsvValue
        }
        function set(nh, ns, nv) {
            function unit(n) { return Math.max(0, Math.min(1, n)) }
            h = unit(nh); s = unit(ns); v = unit(nv)
            picked(Qt.hsva(h, s, v, 1))
        }
        topPadding: theme.space(1); bottomPadding: theme.space(3)
        spacing: theme.space(3)
        Item {
            id: plane
            objectName: "theme-editor-plane"
            width: parent.width; height: theme.space(36)
            activeFocusOnTab: true
            Accessible.role: Accessible.Slider
            Accessible.name: words.t("settings-theme-shade")
            Keys.onPressed: function(e) {
                var by = e.modifiers & Qt.ShiftModifier ? 0.1 : 0.01
                if (e.key === Qt.Key_Left) picker.set(picker.h, picker.s - by, picker.v)
                else if (e.key === Qt.Key_Right) picker.set(picker.h, picker.s + by, picker.v)
                else if (e.key === Qt.Key_Up) picker.set(picker.h, picker.s, picker.v + by)
                else if (e.key === Qt.Key_Down) picker.set(picker.h, picker.s, picker.v - by)
                else return
                e.accepted = true
            }
            Rectangle {
                anchors.fill: parent
                radius: theme.radiusMd
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: "#ffffff" }
                    GradientStop { position: 1; color: Qt.hsva(picker.h, 1, 1, 1) }
                }
            }
            Rectangle {
                anchors.fill: parent
                radius: theme.radiusMd
                gradient: Gradient {
                    GradientStop { position: 0; color: Qt.rgba(0, 0, 0, 0) }
                    GradientStop { position: 1; color: "#000000" }
                }
                border.width: 1
                border.color: theme.line
            }
            Knob { x: picker.s * plane.width - width / 2; y: (1 - picker.v) * plane.height - height / 2; color: picker.value }
            FocusRing { targetRadius: theme.radiusMd }
            MouseArea {
                anchors.fill: parent
                preventStealing: true
                cursorShape: Qt.CrossCursor
                function at(m) { picker.set(picker.h, m.x / width, 1 - m.y / height) }
                onPressed: function(m) { plane.forceActiveFocus(Qt.MouseFocusReason); at(m) }
                onPositionChanged: function(m) { at(m) }
            }
        }
        Item {
            id: strip
            objectName: "theme-editor-hue"
            width: parent.width; height: theme.space(4)
            activeFocusOnTab: true
            Accessible.role: Accessible.Slider
            Accessible.name: words.t("settings-theme-hue")
            Keys.onPressed: function(e) {
                var by = e.modifiers & Qt.ShiftModifier ? 0.05 : 1 / 360
                if (e.key === Qt.Key_Left) picker.set(picker.h - by, picker.s, picker.v)
                else if (e.key === Qt.Key_Right) picker.set(picker.h + by, picker.s, picker.v)
                else return
                e.accepted = true
            }
            Rectangle {
                anchors.fill: parent
                radius: height / 2
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: "#ff0000" }
                    GradientStop { position: 1 / 6; color: "#ffff00" }
                    GradientStop { position: 2 / 6; color: "#00ff00" }
                    GradientStop { position: 3 / 6; color: "#00ffff" }
                    GradientStop { position: 4 / 6; color: "#0000ff" }
                    GradientStop { position: 5 / 6; color: "#ff00ff" }
                    GradientStop { position: 1; color: "#ff0000" }
                }
            }
            Knob { x: picker.h * strip.width - width / 2; anchors.verticalCenter: parent.verticalCenter; color: Qt.hsva(picker.h, 1, 1, 1) }
            FocusRing { targetRadius: strip.height / 2 }
            MouseArea {
                anchors.fill: parent
                anchors.topMargin: -theme.hitPad(parent.height); anchors.bottomMargin: anchors.topMargin
                preventStealing: true
                cursorShape: Qt.PointingHandCursor
                function at(m) { picker.set(m.x / width, picker.s, picker.v) }
                onPressed: function(m) { strip.forceActiveFocus(Qt.MouseFocusReason); at(m) }
                onPositionChanged: function(m) { at(m) }
            }
        }
    }
}
