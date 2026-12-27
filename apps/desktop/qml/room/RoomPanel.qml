// Watch together (#846): the room panel. In the player it drops from the Watch together tile
// at the top right and holds the chrome while it is up; anywhere else it stands in the middle
// of the window over a scrim (Ctrl+J, the rail). One panel, two states:
//
// - Not in a room: Start a room (in the player, for the episode playing; anywhere else, with
//   nothing picked yet), and a code to join one. A name comes first when there is none, asked
//   here, once.
// - In a room, in one column (#1844): the invite, hidden until it is asked for: the
//   QR code (RoomQr.qml) with the room code and Copy beside it. Then what the room watches or
//   that nothing is picked yet, the host's ready gate, who is in it and whether each has the
//   episode open, the settings with the offset last, and Leave. The host can remove anyone
//   else, after a confirm under their row (#1627).
//
// The room itself is the frame's (Room.qml); this only shows it and calls into it.
import QtQuick
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

Sheet {
    id: root
    objectName: "room-panel"
    // The player page this opens over, or null for the frame's own
    property Item player: null
    readonly property bool inPlayer: player !== null
    readonly property var room: frame.room
    // The room, held a moment after leaving while its view turns back into the other one
    readonly property var info: room.info !== null ? room.info : turning ? lastInfo : null
    property var lastInfo: null
    Connections { target: root.room; function onInfoChanged() { if (root.room.info !== null) root.lastInfo = root.room.info } }
    property alias open: root.shown
    // Over the player's chrome; in the frame, over every other sheet, since a room link or Ctrl+J
    // can open it while one is up, and under the tips, asks and toasts (z 22 and up there)
    z: root.inPlayer ? 900 : 20
    scrim: !root.inPlayer
    centred: false
    // Over the player too: a popover would switch off the tips that name its icons
    kind: "sheet"
    focusBack: inPlayer ? "" : "page"

    // 0 out of a room, 1 in one, and on the way the two views are one panel moving (#1844): the
    // six dots draw together, Paste becomes Show room code, the person's own row goes to its
    // place in the list and Start becomes Leave at the foot, while the rest fades in between
    property real turn: room.info !== null ? 1 : 0
    readonly property bool turning: turn > 0
    Behavior on turn {
        enabled: root.open && !theme.reducedMotion
        NumberAnimation { duration: 560; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] }
    }
    // How far `turn` is through a part of its way
    function part(from, to) { return Math.max(0, Math.min(1, (turn - from) / (to - from))) }
    readonly property real outFade: 1 - part(0.05, 0.55)
    readonly property real inFade: part(0.6, 0.97)
    function mix(a, b) { return a + (b - a) * turn }

    property var anchorItem: null
    function place() {
        if (!inPlayer || !anchorItem) {
            panel.x = Math.round((root.width - panel.width) / 2)
            // The head stands where it does for a room of one with its code shown, so starting,
            // joining, showing the code and people coming in only move the foot. A room too tall
            // for that moves up as far as it needs
            var one = pad * 2 + headRow.height + content.spacing + invite.high + theme.space(63)
            var most = root.info ? panel.height + invite.high - invite.height : one
            panel.y = Math.max(theme.space(4), Math.min(Math.round((root.height - one) / 2), root.height - most - theme.space(4)))
            return
        }
        var p = anchorItem.mapToItem(root, anchorItem.width, anchorItem.height)
        panel.x = Math.max(theme.space(2), Math.min(p.x - panel.width, root.width - panel.width - theme.space(2)))
        panel.y = Math.min(p.y + theme.space(2), Math.max(theme.space(2), root.height - panel.height - theme.space(2)))
    }
    onWidthChanged: if (open) Qt.callLater(root.place)
    onHeightChanged: if (open) Qt.callLater(root.place)
    // The panel changes size as the room does (a name asked, people joining): it stays put
    // against its anchor rather than drifting
    Connections { target: panel; function onWidthChanged() { if (root.open) root.place() } function onHeightChanged() { if (root.open) root.place() } }

    function openAt(anchor) {
        if (open) return
        anchorItem = anchor || null
        if (room.waiting === null) room.error = ""
        editingName = room.needsName && room.waiting !== null
        // Privacy mode keeps the account's name it would suggest off the screen
        nameField.text = room.name !== "" ? room.name : frame.prefs.privacyMode === true ? "" : room.suggestedName
        root.present()
        place()
        if (inPlayer) player.openMenus++
        // Outside the player the code is what this was opened for; inside it Space and the
        // arrows stay the player's until a field is clicked
        if (!inPlayer && !room.inRoom) Qt.callLater(function() { if (room.waiting !== null || room.needsName) nameField.focusInput(); else codeField.focusInput() })
    }
    onClosed: {
        room.cancelWaiting()
        editingName = false
        removing = -1
        leaving = false
        afterName = ""
        codeField.clear()
        hideCode()
        if (inPlayer) { player.openMenus--; player.showChrome() }
    }
    Component.onCompleted: lastInfo = room.info
    Component.onDestruction: root.close()

    // Get media on a series asks first how much of the show to fetch (#922, #1619), and a
    // member who has the episode can ask for more later: the frame's menu, under the row
    function getMedia(more) { room.getMedia(more) }
    function getMore(more) { room.getMore(more) }
    // The menu answers for the episode it opened on: a room that moves on, or a
    // member who can no longer ask, closes it
    property string choiceEpisode: ""
    Connections {
        target: root.room
        function onInfoChanged() {
            var m = frame.menuPanel
            if (!m.open || m.tag !== "room-choices") return
            var i = root.room.info
            if (!i || !i.episode || i.episode.episode_key !== root.choiceEpisode
                || (!i.can_fetch && !i.can_get_more)) m.close()
        }
    }
    function openChoices(row, later) {
        choiceEpisode = root.info && root.info.episode ? String(root.info.episode.episode_key) : ""
        var p = row.mapToItem(frame, 0, row.height)
        var pick = function(more) { return function() { if (later) root.getMore(more); else root.getMedia(more) } }
        var rows = later ? [
            { text: words.t("room-panel-next-one-later"), icon: "skip-forward", action: pick({ k: "next", count: 1 }) },
            { text: words.t("room-panel-next-three-later"), icon: "chevrons-right", action: pick({ k: "next", count: 3 }) },
            { text: words.t("room-panel-after-this-later"), icon: "arrow-right", action: pick({ k: "after" }) },
            { text: words.t("room-panel-whole-show"), icon: "layers", action: pick({ k: "whole" }) }
        ] : [
            { text: words.t("room-panel-this-episode"), icon: "download", action: pick({ k: "none" }) },
            { text: words.t("room-panel-next-one"), icon: "skip-forward", action: pick({ k: "next", count: 1 }), gapBefore: true },
            { text: words.t("room-panel-next-three"), icon: "chevrons-right", action: pick({ k: "next", count: 3 }) },
            { text: words.t("room-panel-after-this"), icon: "arrow-right", action: pick({ k: "after" }) },
            { text: words.t("room-panel-whole-show"), icon: "layers", action: pick({ k: "whole" }) }
        ]
        frame.openMenu(p.x, p.y + theme.space(1), rows, { tag: "room-choices", from: row })
    }
    // The member the host is about to remove, by id, while the confirm under their row asks
    // (#1627). Kept here, not on the row: every member list remakes the rows.
    property int removing: -1
    Connections {
        target: root.room
        function onInfoChanged() {
            var i = root.room.info
            if (root.removing >= 0 && (!i || !i.host || !i.members.some(function(m) { return m.id === root.removing })))
                root.removing = -1
        }
    }
    function remove(id) {
        removing = -1
        room.kick(id)
    }

    // Whether the invite is on screen: the person's own click, until the panel closes or the
    // room changes
    property bool codeShown: false
    onCodeShownChanged: if (!codeShown) { qr.plain = false; if (said.on === roomCodeBlur) said.done() }
    // Off while the code goes at once: another room's code must not be seen fading out
    property bool codeMoves: true
    function hideCode() { said.done(); codeMoves = false; codeShown = false; codeMoves = true }
    readonly property string roomCode: info ? String(info.code) : ""
    onRoomCodeChanged: {
        if (roomCode !== "") { codeToggle.fromIcon = joinButton.icon; codeToggle.fromText = joinButton.text }
        hideCode()
        // Joined with the code typed here: the letters are where they were, then shrink to dots
        if (open && roomCode !== "" && codeField.text === roomCode) {
            codeMoves = false; landed = roomCode; codeMoves = true
            Qt.callLater(function() { root.landed = "" })
        }
        codeField.clear()
    }
    property string landed: ""

    // The name: asked when an action waits on it, or when the person asks to change it
    property bool editingName: false
    readonly property bool naming: !room.inRoom && (editingName || room.needsName || room.waiting !== null)
    readonly property bool nameWrong: room.error !== "" && (room.error === words.t("room-name-empty") || room.error === words.t("room-name-bad"))
    // The name in the field, kept before anything goes on; false while it is no good
    function nameReady() {
        if (!naming) return true
        if (!room.setName(nameField.text)) { nameField.focusInput(); return false }
        editingName = false
        return true
    }
    // Start pressed or a code typed before there was a name goes on once there is one
    property string afterName: ""
    function saveName() {
        var next = room.waiting === null ? afterName : ""
        if (!nameReady()) return
        // Spent, also when the name went to another action that waited: a later rename starts nothing
        afterName = ""
        if (next === "start") start()
        else if (next === "join" && codeField.full) joinTyped()
    }
    function joinTyped() {
        afterName = ""
        if (nameReady()) room.join(codeField.text); else afterName = "join"
    }
    readonly property bool canStart: !inPlayer || !!(player.session && !player.closed)
    function start() {
        afterName = ""
        // The episode may have ended while the name was typed
        if (!canStart) return
        if (nameReady()) room.create(inPlayer ? player.session.session : null); else afterName = "start"
    }
    Connections {
        target: root.room
        function onErrorChanged() { if (root.open && codeField.invalid) codeField.shake() }
    }

    // The host's Leave asks first while others are here: the role goes to one of them for good
    property bool leaving: false
    readonly property bool leaveAsks: info !== null && info.host === true && info.members.length > 1
    onLeaveAsksChanged: if (!leaveAsks) leaving = false
    // Leaving with the code on screen: it goes back to dots while the view turns
    Connections { target: root.room; function onInRoomChanged() { if (root.room.inRoom) { root.afterName = ""; return } said.done(); root.codeShown = false; codeToggle.fromIcon = longest.icon; codeToggle.fromText = longest.text } }
    function leave() { if (leaveAsks) leaving = true; else room.leave() }

    readonly property string offsetText: info ? signed(info.offset) : ""
    function signed(v) {
        var r = Math.round(v * 10) / 10
        return words.t("room-panel-seconds", { value: (r > 0 ? "+" : "") + r.toFixed(1) })
    }
    readonly property string episodeLine: {
        var e = info ? info.episode : null
        if (!e) return info ? words.t("room-panel-nothing-picked") : ""
        var ep = e.episode_title ? e.episode_title : (e.number !== null && e.number !== undefined ? words.episodeName("", e.number) : e.episode_key)
        return words.t("room-panel-watching", { series: e.series_title, episode: ep })
    }
    // How each member's state shows on the right of their row
    readonly property var stateLook: ({
        Ready: { icon: "circle-check", color: theme.green, msg: "room-panel-ready", spin: false },
        Loading: { icon: "loader-circle", color: theme.textDim, msg: "room-panel-opening", spin: true },
        Missing: { icon: "circle-alert", color: theme.yellow, msg: "room-panel-missing", spin: false },
        Downloading: { icon: "download", color: theme.accentInk, msg: "room-panel-downloading", spin: false },
        Asking: { icon: "loader-circle", color: theme.textDim, msg: "room-panel-asking", spin: true },
        Searching: { icon: "loader-circle", color: theme.textDim, msg: "room-panel-searching", spin: true },
        Failed: { icon: "circle-x", color: theme.yellow, msg: "room-panel-failed", spin: false }
    })
    // How a member gets the episode (#1637): the host's torrent from its swarm, their
    // own sources, or the host's own seed
    readonly property var routeLook: ({
        Swarm: { icon: "users", msg: "room-panel-route-swarm" },
        Sources: { icon: "search", msg: "room-panel-route-sources" },
        Seed: { icon: "hard-drive", msg: "room-panel-route-seed" }
    })
    // The first letter of a name, for its round avatar
    function initial(name) {
        var s = String(name || "").trim()
        if (s === "") return "?" // i18n: none
        var c = s.codePointAt(0)
        return String.fromCodePoint(c).toUpperCase()
    }

    // Everyone's own colour, drawn from the theme's: the room's code picks where in the ring of
    // hues to start and how far to step, so it is new in each room, the same for everyone in it,
    // and the first seven people never share one
    readonly property var hues: [theme.blue, theme.orange, theme.green, theme.purple, theme.yellow, theme.cyan, theme.red]
    readonly property int hueSeed: {
        var h = 7
        for (var i = 0; i < roomCode.length; i++) h = (Math.imul(h, 31) + roomCode.charCodeAt(i)) >>> 0
        return h % 42
    }
    function hueOf(id) { return hues[(hueSeed + id * (1 + hueSeed % 6)) % hues.length] }

    panel.objectName: "room-panel-box"
    readonly property real pad: theme.space(5)
    panelWidth: Math.min(root.width - theme.space(4), content.implicitWidth + pad * 2)
    panelHeight: content.implicitHeight + pad * 2

    // Under the button or the code that was clicked, over the panel and past its edge
    Said { id: said; parent: root }

    Column {
        id: content
        x: root.pad; y: root.pad
        spacing: theme.space(4)
        // Both states share the head and the width, which grows only for a very wide code or button
        readonly property real wide: Math.max(theme.space(106), invite.needed, joinTile.needed)

        // ---- Head: the feature's name, the connection while it is lost, and a way out
        Item {
            id: headRow
            width: content.wide
            height: theme.space(9)
            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: theme.space(2.5)
                Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "users"; size: theme.space(5); color: theme.accentInk }
                Label { anchors.verticalCenter: parent.verticalCenter; msg: "room-panel-title"; role: "title" }
            }
            Row {
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                spacing: theme.space(2)
                Chip {
                    objectName: "room-panel-connection"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: root.info !== null && !root.info.connected
                    small: true; mono: false
                    icon: "loader-circle"
                    textColor: theme.yellow
                    msg: "room-panel-reconnecting"
                }
                Button {
                    objectName: "room-panel-close"
                    anchors.verticalCenter: parent.verticalCenter
                    bare: true; round: true
                    icon: "x"
                    accessibleName: words.t("room-panel-close")
                    takesFocus: !root.inPlayer
                    onClicked: root.close()
                    Tooltip { text: words.t("room-panel-close") }
                }
            }
        }

        ErrorLine {
            id: errorLine
            objectName: "room-panel-error"
            visible: root.info !== null && text !== ""
            width: content.wide
            text: room.error
        }

        // The two views, one over the other, as tall as the way between them
        Item {
        id: stage
        width: content.wide
        height: root.turn === 0 ? outside.height : root.turn === 1 ? inside.height : root.mix(outside.height + opened, inside.height)
        // How much taller the tile still is with the code on screen: what stands under it follows
        readonly property real opened: invite.height - invite.low
        // Where your own row rests in the room
        property real mine: 0
        implicitHeight: height

        // ---- Not in a room: the room's own parts, waiting. A friend's code goes into the tile
        // that will hide it, the person's own row is the one they will have in the list, and
        // Start stands where Leave will
        Column {
            id: outside
            visible: root.turn < 1
            width: content.wide
            spacing: theme.space(4)

            Rectangle {
                id: joinTile
                objectName: "room-panel-join-tile"
                // The six letters beside the longest of the button's labels
                readonly property real needed: invite.inset * 2 + theme.space(3) + codeField.implicitWidth + longest.width
                Button { id: longest; visible: false; icon: "clipboard-paste"; msg: "room-panel-paste" }
                // While something waits only on a name, the name is all that is asked
                visible: room.waiting === null
                width: parent.width; height: invite.low
                radius: theme.radiusTile
                // The room's own tile stands in its place as soon as the view turns
                opacity: root.turning ? 0 : 1
                enabled: !root.turning
                // Lit while it is typed in, and the light goes out on the way into the room
                property real lit: codeField.typing ? 1 : 0
                Behavior on lit { enabled: root.open && !theme.reducedMotion; NumberAnimation { duration: 260; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] } }
                readonly property color litFill: theme.tone(theme.tile, theme.raised, lit)
                readonly property color litLine: theme.tone(theme.line, theme.lineStrong, lit)
                color: litFill
                border.width: 1
                border.color: codeField.invalid ? theme.red : litLine
                CodeField {
                    id: codeField
                    objectName: "room-panel-code"
                    x: invite.inset + theme.space(1)
                    anchors.verticalCenter: parent.verticalCenter
                    width: joinButton.x - x - theme.space(2)
                    accessibleName: words.t("room-panel-join-label")
                    invalid: room.error !== "" && room.busy === "" && full && !root.nameWrong
                    onFilled: root.joinTyped()
                    onSubmitted: root.joinTyped()
                    onMissed: said.at(joinButton, words.t("room-panel-paste-none"), false)
                    onTextChanged: if (text.length < length) { if (root.afterName === "join") root.afterName = ""; if (room.error !== "") room.error = "" }
                }
                // One button for each step: paste what was copied, join with what was typed, or
                // try once more
                Button {
                    id: joinButton
                    objectName: "room-panel-join"
                    x: parent.width - width - invite.inset
                    anchors.verticalCenter: parent.verticalCenter
                    icon: codeField.invalid ? "rotate-cw" : codeField.full ? "log-in" : "clipboard-paste"
                    msg: codeField.invalid ? "get-show-try-again" : codeField.full ? "room-panel-join" : "room-panel-paste"
                    busy: room.busy === "join"
                    enabled: room.busy !== "create"
                    takesFocus: !root.inPlayer
                    onClicked: {
                        if (codeField.full) root.joinTyped()
                        else if (!codeField.paste()) codeField.missed()
                    }
                }
            }
            ErrorLine {
                objectName: "room-panel-error-outside"
                width: parent.width
                text: room.error
            }

            // Who the room will say is here: the name with a pencil, or the field to give one
            Item {
                id: youRow
                width: parent.width
                height: theme.space(10)
                enabled: !root.turning
                // Your own row in the room takes over from here
                readonly property real stays: root.turning ? 0 : 1
                Rectangle {
                    id: youAvatar
                    opacity: youRow.stays
                    anchors.verticalCenter: parent.verticalCenter
                    width: theme.space(8); height: width; radius: width / 2
                    color: theme.tone(theme.raised, theme.text, 0.12)
                    Label {
                        anchors.centerIn: parent
                        text: root.initial(root.naming ? nameField.text : youBlur.blurred ? youBlur.mask(room.name) : room.name)
                        role: "ui"; font.weight: theme.roleWeight("title")
                    }
                }
                PrivacyBlur {
                    id: youBlur
                    opacity: youRow.stays
                    visible: !root.naming
                    anchors.left: youAvatar.right; anchors.leftMargin: theme.space(3)
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(youName.implicitWidth, youRow.width - youAvatar.width - youEdit.width - theme.space(6)); height: youName.implicitHeight
                    Label { id: youName; width: parent.width; elide: Text.ElideRight; text: youBlur.blurred ? youBlur.mask(room.name) : room.name; role: "ui" }
                }
                Button {
                    id: youEdit
                    objectName: "room-panel-change-name"
                    visible: !root.naming
                    opacity: root.outFade
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                    // Beside the name as it goes
                    transform: Translate { y: root.turning ? root.mix(stage.opened, stage.mine - youRow.y) : 0 }
                    bare: true; round: true; icon: "pencil"
                    accessibleName: words.t("room-panel-edit-name")
                    takesFocus: !root.inPlayer
                    onClicked: { root.editingName = true; nameField.text = room.name; nameField.focusInput() }
                    Tooltip { msg: "room-panel-edit-name" }
                }
                Field {
                    id: nameField
                    opacity: youRow.stays
                    objectName: "room-panel-name-field"
                    visible: root.naming
                    anchors.left: youAvatar.right; anchors.leftMargin: theme.space(3)
                    anchors.right: nameSave.left; anchors.rightMargin: theme.space(2)
                    anchors.verticalCenter: parent.verticalCenter
                    placeholder: words.t("room-panel-name-placeholder")
                    accessibleName: words.t("room-panel-name-label")
                    invalid: root.nameWrong
                    onTextChanged: if (root.nameWrong) room.error = ""
                    Keys.onReturnPressed: root.saveName()
                    Keys.onEnterPressed: root.saveName()
                }
                Button {
                    id: nameSave
                    opacity: youRow.stays
                    objectName: "room-panel-name-save"
                    visible: root.naming
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                    // Something waits on the name: the button says what it goes on to do
                    primary: room.waiting !== null
                    round: room.waiting === null
                    icon: room.waiting !== null ? "arrow-right" : "check"
                    msg: room.waiting === null ? "" : room.waiting.kind === "create" ? "room-panel-name-start" : "room-panel-name-join"
                    accessibleName: room.waiting === null ? words.t("action-save") : ""
                    takesFocus: !root.inPlayer
                    onClicked: root.saveName()
                }
            }

            // In the player the room starts on the episode playing; anywhere else it
            // starts with nothing picked, and the host's first episode picks it (#922)
            Item {
                visible: room.waiting === null
                width: parent.width; height: startButton.height
                // Start and Leave cross as one pill, so there is a button there all the way
                opacity: 1 - root.part(0.1, 0.7)
                Button {
                    id: startButton
                    objectName: "room-panel-start"
                    anchors.horizontalCenter: parent.horizontalCenter
                    // At the foot all the way, one pill with Leave
                    y: root.turning ? stage.height - parent.y - height : 0
                    width: root.turning ? root.mix(implicitWidth, leaveButton.implicitWidth) : implicitWidth
                    primary: true
                    icon: "plus"
                    msg: "room-panel-start"
                    busy: room.busy === "create"
                    enabled: root.turn < 0.5 && room.busy !== "join" && root.canStart
                    takesFocus: !root.inPlayer
                    onClicked: root.start()
                }
            }
        }

        // ---- In a room, in one column: how to come in, what plays and who is here, the
        // room's settings, and Leave
        Column {
            id: inside
            visible: root.turning
            // Off with the view, so nothing in it keeps the keyboard
            enabled: root.turning
            width: content.wide
            spacing: theme.space(4)

            // How to come in: hidden until the person shows it, each time the panel opens, so a
            // shared screen or a glance gives nothing away. `reveal` moves the tile between the
            // two states: it opens downwards over the QR code, which stands still, and the Show
            // button, held at the top right, draws in to the eye that hides it again. The six
            // dots shrink away while the six letters come in where they stand (RoomCode.qml).
            Rectangle {
                id: invite
                objectName: "room-panel-invite"
                readonly property real inset: theme.space(3)
                readonly property real gap: theme.space(5)
                // Wide enough for the code beside the QR code, and for the closed row in any language
                readonly property real needed: inset * 2 + Math.max(qr.width + gap + codeLetters.implicitWidth + theme.space(2),
                                                                    (dots.count - 1) * dots.tight + dots.dot + gap + copyButton.width + codeToggle.wide + theme.space(3))
                readonly property real low: codeToggle.height + inset * 2
                readonly property real high: qr.height + inset * 2
                // Where the code stands, centred beside the QR code
                readonly property real side: inset + qr.width + gap
                readonly property real codeY: Math.round((high - codeLetters.height) / 2)
                readonly property bool moves: root.open && root.codeMoves && !theme.reducedMotion
                property real reveal: root.codeShown ? 1 : 0
                Behavior on reveal {
                    enabled: invite.moves
                    // Off quickly, then a long glide to rest: most of the way is covered in the
                    // first third, and the rest is the settling. No overshoot
                    NumberAnimation { duration: 520; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] }
                }
                width: parent.width
                height: Math.round(low + (high - low) * reveal)
                clip: true
                radius: theme.radiusTile
                color: theme.tone(joinTile.litFill, theme.tile, root.turn)
                border.width: 1
                border.color: theme.tone(joinTile.litLine, theme.line, root.turn)
                Item {
                    objectName: "room-panel-invite-open"
                    width: parent.width; height: invite.high
                    visible: invite.reveal > 0
                    PrivacyBlur {
                        id: qrBlur
                        x: invite.inset; y: invite.inset
                        width: qr.width; height: qr.height
                        RoomQr {
                            id: qr
                            objectName: "room-panel-qr"
                            shown: root.codeShown
                            moves: invite.moves
                            width: theme.space(52); height: width
                            // Dimmed is still scannable: in Privacy mode it is the code of a made-up link
                            link: !root.info ? "" : qrBlur.blurred ? qrBlur.mask(root.info.link) : root.info.link
                            takesFocus: !root.inPlayer
                        }
                    }
                }
                PrivacyBlur {
                    id: roomCodeBlur
                    active: root.codeShown || invite.reveal > 0
                    x: invite.side; y: invite.codeY
                    width: codeLetters.width; height: codeLetters.height
                    RoomCode {
                        id: codeLetters
                        objectName: "room-panel-code-text"
                        width: implicitWidth; height: implicitHeight
                        text: root.info ? (roomCodeBlur.blurred ? roomCodeBlur.mask(root.info.code) : root.info.code) : ""
                        shown: root.codeShown
                        moves: invite.moves
                    }
                    // A click on the code copies the code itself; Copy link beside the eye takes the link
                    PressArea {
                        objectName: "room-panel-code-copy"
                        anchors.fill: parent
                        visible: root.codeShown
                        takesFocus: !root.inPlayer
                        ringRadius: theme.radiusMd
                        Accessible.name: words.t("room-panel-copy-code")
                        onActivated: { frame.copyQuiet(root.info.code); said.at(roomCodeBlur, words.t("room-panel-code-copied")) }
                        Tooltip { text: said.on ? "" : words.t("room-panel-copy-code") }
                    }
                }
                // A dot for each letter while the code is hidden. Each shrinks away where it
                // stands, the letters' own coming in turned round, and grows back the same way
                CodeDots {
                    id: dots
                    x: invite.inset + theme.space(1); y: Math.round((invite.low - height) / 2)
                    text: root.landed
                    // As far apart as the typed ones on the way in and out
                    pitch: root.mix(codeField.dots.pitch, tight)
                    away: root.codeShown
                    moves: invite.moves
                    stagger: 20; wait: 110
                }
                // Copies the link without showing it or the code, so it stands beside the Show
                // button in both states and rides along as that one draws in
                Button {
                    id: copyButton
                    objectName: "room-panel-copy"
                    x: codeToggle.x - width - theme.space(2); y: invite.inset
                    round: true
                    opacity: root.inFade
                    scale: 0.6 + 0.4 * root.inFade
                    icon: "link"
                    accessibleName: words.t("room-panel-copy")
                    takesFocus: !root.inPlayer
                    onClicked: { frame.copyQuiet(root.info.link); said.at(copyButton, words.t("room-panel-link-copied")) }
                    Tooltip { text: said.on ? "" : words.t("room-panel-copy") }
                }
                RevealButton {
                    id: codeToggle
                    objectName: "room-panel-code-toggle"
                    x: invite.width - width - invite.inset; y: invite.inset
                    reveal: invite.reveal
                    arrive: root.turn
                    fromWidth: joinButton.width
                    label: words.t("room-panel-show-code")
                    accessibleName: root.codeShown ? words.t("room-panel-hide-code") : label
                    takesFocus: !root.inPlayer
                    onClicked: root.codeShown = !root.codeShown
                    Tooltip { text: root.codeShown ? words.t("room-panel-hide-code") : "" }
                }
            }

            // What the room watches, and who is here
            Column {
                id: now
                width: parent.width
                spacing: theme.space(3)
                opacity: root.inFade
                Item {
                    width: parent.width
                    height: episodeText.implicitHeight
                    Label {
                        id: episodeText
                        objectName: "room-panel-episode"
                        width: parent.width - (count.visible ? count.implicitWidth + theme.space(4) : 0)
                        text: root.episodeLine
                        role: "title"; font.pointSize: theme.typeNormal
                        wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                    }
                    Label {
                        id: count
                        anchors.right: parent.right
                        anchors.baseline: episodeText.baseline
                        visible: root.info !== null && root.info.members.length > 1
                        msg: "room-panel-people"; msgArgs: ({ count: root.info ? root.info.members.length : 0 })
                        role: "ui"; color: theme.textDim; font.pointSize: theme.typeSmall
                    }
                }
                // The host's ready gate (#922): over the people while it asks or waits
                RoomGate {
                    width: parent.width
                    takesFocus: !root.inPlayer
                    // One button height across the panel, in the player too
                    small: false
                }
                Button {
                    objectName: "room-panel-open-episode"
                    visible: !root.inPlayer && !!room.episode && room.episode.file >= 0
                    msg: "room-panel-open-episode"; icon: "circle-play"
                    onClicked: { root.close(); room.openEpisode() }
                }
            }
            // Who is here: a round initial, the name with the host's crown, and where each one
            // is on the right. Someone fetching the episode gets a thin line under their name
            // with the time left, and under that the route, speed and peers; your own row
            // carries Get media while you lack it. A full room scrolls once the panel fills
            // the window.
            Flickable {
                id: list
                objectName: "room-panel-list"
                // Its scroll bar stands in the panel's own margin, clear of the rows
                readonly property real lane: theme.space(3)
                width: parent.width + lane
                height: Math.min(contentHeight, Math.max(theme.space(22), root.height - theme.space(8) - root.pad * 2 - rest))
                // Everything in the panel but this list
                readonly property real rest: headRow.height + (errorLine.visible ? errorLine.height + content.spacing : 0) + content.spacing
                                             + invite.height + now.height + settings.height + leaveSlot.height
                                             + inside.spacing * (settings.visible ? 4 : 3)
                contentWidth: width
                contentHeight: members.implicitHeight
                interactive: contentHeight > height
                // Open while your own row flies in from over it; it is all but home when this closes
                clip: interactive && root.turn > 0.97
                boundsBehavior: Flickable.StopAtBounds
                QC.ScrollBar.vertical: ThinScrollBar { visible: size < 1 && root.turn > 0.97 }
                WheelStep { flick: list }
                Column {
                    id: members
                    objectName: "room-panel-members"
                    width: list.width - list.lane
                    spacing: theme.space(1)
                    Repeater {
                        model: root.info ? root.info.members : []
                        Item {
                            id: member
                            required property var modelData
                            readonly property var m: modelData
                            readonly property bool me: root.info !== null && m.id === root.info.you
                            readonly property string fetch: me && root.info ? String(root.info.fetch || "Idle") : "Idle"
                            readonly property bool downloading: m.ready === "Downloading"
                            readonly property bool offer: me && root.info.can_fetch === true
                            // Has the episode: can ask for more of the show
                            readonly property bool later: me && root.info.can_get_more === true
                            readonly property real percent: downloading ? Math.max(0, Math.min(100, Number(m.progress || 0))) : 0
                            // Your own fetch says more than the relay's echo of it
                            readonly property string shown: me && (fetch === "Asking" || fetch === "Searching") ? fetch
                                                          : me && fetch === "Failed" && !offer ? "Failed"
                                                          : String(m.ready)
                            readonly property var look: root.stateLook[shown] || root.stateLook.Loading
                            readonly property var route: downloading ? root.routeLook[String(m.route)] || null : null
                            // How fast, beside the time left, and from how many peers, beside the route
                            readonly property string speed: downloading && (m.speed || 0) > 0 ? words.t("room-panel-speed", { speed: words.bytes(m.speed) }) : ""
                            readonly property string rate: downloading && m.peers !== null && m.peers !== undefined
                                                           ? words.t("room-panel-peers", { count: m.peers, seeds: m.seeds || 0 }) : ""
                            readonly property bool routeShown: route !== null || rate !== ""
                            // The host can remove anyone else (#1627)
                            readonly property bool removable: !me && root.info !== null && root.info.host === true
                            readonly property bool confirming: removable && root.removing === m.id
                            objectName: "room-panel-member-" + m.id
                            // Your own row comes from where your name stood, and goes back there; the
                            // others open out from behind it. One further down than the list shows
                            // only fades
                            readonly property real at: y - list.contentY
                            readonly property bool inView: !list.interactive || (at >= 0 && at + height <= list.height)
                            readonly property bool flies: me && inView
                            readonly property real late: root.inFade
                            // A row the list cuts off waits until the list clips again
                            opacity: flies ? 1 : inView ? late : root.part(0.97, 1)
                            Binding { target: stage; property: "mine"; value: list.y + member.at; when: member.me; restoreMode: Binding.RestoreNone }
                            z: flies ? 1 : 0
                            transform: Translate { y: root.turn < 1 ? (youRow.y + stage.opened - list.y - member.at) * (1 - root.turn) : 0 }
                            width: members.width
                            height: theme.space(10) + (downloading ? theme.space(4) : 0) + (routeShown ? theme.space(4) : 0)
                                    + (confirming ? removeConfirm.height + theme.space(2) : 0)

                            Rectangle {
                                id: avatar
                                readonly property color hue: root.hueOf(member.m.id)
                                y: theme.space(1)
                                width: theme.space(8); height: width; radius: width / 2
                                color: theme.tone(youAvatar.color, theme.tone(theme.raised, avatar.hue, 0.28), member.flies ? root.turn : 1)
                                border.width: member.me ? 1 : 0
                                border.color: theme.tone(youAvatar.color, theme.tone(theme.raised, avatar.hue, 0.6), member.flies ? root.turn : 1)
                                Label {
                                    anchors.centerIn: parent
                                    text: root.initial(member.m.name)
                                    role: "ui"; font.weight: theme.roleWeight("title")
                                    color: theme.tone(theme.text, theme.tone(avatar.hue, theme.text, 0.45), member.flies ? root.turn : 1)
                                }
                            }
                            Row {
                                id: nameRow
                                anchors.left: avatar.right; anchors.leftMargin: theme.space(3)
                                anchors.verticalCenter: avatar.verticalCenter
                                spacing: theme.space(1.5)
                                readonly property real budget: (member.offer ? getButton.x : moreButton.visible ? moreButton.x : status.visible ? status.x : removeButton.visible ? removeButton.x : member.width) - x - theme.space(3)
                                Label {
                                    id: nameText
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Math.min(implicitWidth, Math.max(theme.space(10), nameRow.budget - (crown.visible ? crown.width + nameRow.spacing : 0) - (youText.visible ? youText.implicitWidth + nameRow.spacing : 0)))
                                    text: member.m.name
                                    role: "ui"
                                    elide: Text.ElideRight
                                }
                                Icon {
                                    id: crown
                                    objectName: "room-panel-crown"
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: member.m.host
                                    opacity: member.late
                                    glyph: "crown"; size: theme.space(3.5); color: theme.accentInk
                                }
                                Label {
                                    id: youText
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: member.me
                                    opacity: member.late
                                    msg: "room-panel-you"
                                    color: theme.textDim; font.pointSize: theme.typeSmall
                                }
                            }
                            // Remove, at the row's end; the confirm opens under the row
                            Button {
                                id: removeButton
                                objectName: "room-panel-remove-" + member.m.id
                                anchors.right: parent.right
                                anchors.verticalCenter: avatar.verticalCenter
                                visible: member.removable
                                bare: true; round: true
                                icon: "user-x"; glyphSize: theme.space(4)
                                // Lit while its confirm is open under the row
                                glyphColor: member.confirming ? theme.accentInk : removeButton.ink
                                accessibleName: words.t("room-panel-remove")
                                takesFocus: !root.inPlayer
                                onClicked: root.removing = member.confirming ? -1 : member.m.id
                                Tooltip { text: words.t("room-panel-remove") }
                            }
                            Row {
                                id: status
                                objectName: "room-panel-status"
                                opacity: member.late
                                anchors.right: removeButton.visible ? removeButton.left : parent.right
                                anchors.rightMargin: removeButton.visible ? theme.space(2) : 0
                                anchors.verticalCenter: avatar.verticalCenter
                                // Nothing to have open before the host picks
                                visible: !member.offer && root.info !== null && !!root.info.episode
                                spacing: theme.space(1.5)
                                Icon {
                                    id: statusIcon
                                    anchors.verticalCenter: parent.verticalCenter
                                    glyph: member.look.icon; size: theme.space(4); color: member.look.color
                                    RotationAnimation on rotation {
                                        running: member.look.spin && status.visible && !theme.reducedMotion
                                        from: 0; to: 360; duration: theme.spinPeriod; loops: Animation.Infinite
                                        onRunningChanged: if (!running) statusIcon.rotation = 0
                                    }
                                }
                                // Your own row with More episodes beside it keeps the icon: you
                                // can see you have it, and the button needs the room
                                Label {
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: !moreButton.visible
                                    text: member.downloading ? words.t("room-panel-percent", { percent: Math.floor(member.percent) }) : words.t(member.look.msg)
                                    role: member.downloading ? "ledger" : "ui"
                                    color: member.look.color
                                    font.pointSize: theme.typeSmall
                                }
                            }
                            Button {
                                id: getButton
                                objectName: "room-panel-get-media"
                                anchors.right: parent.right
                                anchors.verticalCenter: avatar.verticalCenter
                                visible: member.offer
                                opacity: member.late
                                primary: true
                                icon: member.fetch === "Failed" ? "rotate-cw" : "download"
                                msg: member.fetch === "Failed" ? "action-try-again" : "room-panel-get-media"
                                takesFocus: !root.inPlayer
                                onClicked: if (room.asksMore) root.openChoices(member, false); else root.getMedia(null)
                            }
                            // Beside the ready state, which stays: the episode is here
                            Button {
                                id: moreButton
                                objectName: "room-panel-more-episodes"
                                anchors.right: status.visible ? status.left : parent.right
                                anchors.rightMargin: status.visible ? theme.space(3) : 0
                                anchors.verticalCenter: avatar.verticalCenter
                                visible: member.later && !member.offer && !member.downloading
                                opacity: member.late
                                flat: true
                                icon: "plus"
                                msg: "room-panel-more-episodes"
                                takesFocus: !root.inPlayer
                                onClicked: root.openChoices(member, true)
                            }
                            // Under the download line, how it comes: the route on the left, peers on the right
                            Item {
                                objectName: "room-panel-route"
                                visible: member.routeShown
                                anchors.left: nameRow.left; anchors.right: parent.right
                                anchors.top: progressLine.bottom
                                height: theme.space(4)
                                Row {
                                    id: routeRow
                                    anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter
                                    spacing: theme.space(1.5)
                                    visible: member.route !== null
                                    Icon {
                                        anchors.verticalCenter: parent.verticalCenter
                                        glyph: member.route ? member.route.icon : ""
                                        size: theme.space(3.5); color: theme.textDim
                                    }
                                    Label {
                                        objectName: "room-panel-route-name"
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: Math.min(implicitWidth, Math.max(theme.space(10), parent.parent.width - rateText.implicitWidth - theme.space(9)))
                                        text: member.route ? words.t(member.route.msg) : ""
                                        role: "ui"; color: theme.textDim; font.pointSize: theme.typeSmall
                                        elide: Text.ElideRight
                                    }
                                }
                                Label {
                                    id: rateText
                                    objectName: "room-panel-rate"
                                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                                    text: member.rate
                                    role: "ledger"; color: theme.textDim; font.pointSize: theme.typeSmall
                                }
                            }
                            // The download: a thin line from the name to the edge, speed and time left at its end
                            Item {
                                id: progressLine
                                objectName: "room-panel-progress"
                                visible: member.downloading
                                anchors.left: nameRow.left; anchors.right: parent.right
                                anchors.top: avatar.bottom; anchors.topMargin: theme.space(1)
                                height: theme.space(3)
                                Rectangle {
                                    id: track
                                    anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - (etaText.visible ? etaText.implicitWidth + theme.space(3) : 0)
                                    height: theme.space(0.75); radius: height / 2
                                    color: theme.line
                                    Rectangle {
                                        width: Math.max(height, parent.width * member.percent / 100)
                                        height: parent.height; radius: parent.radius
                                        color: theme.accent
                                        Behavior on width { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                                    }
                                }
                                Label {
                                    id: etaText
                                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                                    readonly property bool hasEta: member.m.eta !== null && member.m.eta !== undefined && member.m.eta > 0
                                    visible: hasEta || member.speed !== ""
                                    readonly property string leftText: hasEta ? words.t("room-panel-left", { time: member.m.eta < 60 ? words.countdownSeconds(member.m.eta) : words.countdown(member.m.eta) }) : ""
                                    text: member.speed !== "" && leftText !== "" ? words.t("room-panel-speed-left", { speed: member.speed, left: leftText })
                                          : member.speed !== "" ? member.speed : leftText
                                    role: "ledger"; color: theme.textDim; font.pointSize: theme.typeSmall
                                }
                            }
                            InlineConfirm {
                                id: removeConfirm
                                objectName: "room-panel-remove-confirm"
                                anchors.left: nameRow.left
                                anchors.top: avatar.bottom
                                anchors.topMargin: theme.space(2) + (member.downloading ? theme.space(4) : 0) + (member.routeShown ? theme.space(4) : 0)
                                maxWidth: member.width - nameRow.x
                                visible: member.confirming
                                question: words.t("room-panel-remove-question", { name: member.m.name })
                                confirmIcon: "user-x"
                                onAccepted: root.remove(member.m.id)
                                onKept: root.removing = -1
                            }
                        }
                    }
                }
            }

            // The settings: what each one is on the left, its control on the right
            Column {
                id: settings
                readonly property bool host: root.info !== null && root.info.host === true
                readonly property bool any: host || room.onDiscord || offset.wanted
                opacity: root.inFade
                // Down with the foot, not under it
                transform: Translate { y: root.turn < 1 ? stage.height - inside.height : 0 }
                visible: any
                width: parent.width
                height: any ? implicitHeight : 0
                spacing: theme.space(1)
                Rectangle { width: parent.width; height: 1; color: theme.line }
                Item { width: 1; height: theme.space(1) }
                // Who plays, pauses and seeks for everyone (#1639): the host's choice
                RoomSetting {
                    objectName: "room-panel-control"
                    visible: settings.host
                    width: parent.width
                    msg: "room-panel-control"
                    about: words.t("room-panel-control-about") + "\n" + words.t("room-panel-control-about-episode")
                    Seg {
                        objectName: "room-panel-control-seg"
                        accessibleName: words.t("room-panel-control")
                        options: [{ icon: "users", name: "everyone", tip: words.t("room-panel-control-everyone") },
                                  { icon: "user", name: "host", tip: words.t("room-panel-control-host") }]
                        // The icons say it only half: their names come almost at once
                        tipDelay: 120
                        index: root.info !== null && root.info.control === "Host" ? 1 : 0
                        onPicked: function(i) { room.setControl(i === 1 ? "Host" : "Everyone") }
                    }
                }
                // Discord (#966): an open room can be joined from Discord with no ask
                RoomSetting {
                    objectName: "room-panel-discord"
                    visible: room.onDiscord
                    width: parent.width
                    msg: "room-panel-discord"
                    Seg {
                        objectName: "room-panel-discord-seg"
                        accessibleName: words.t("room-panel-discord")
                        options: [words.t("room-panel-discord-invite"), words.t("room-panel-discord-open")]
                        index: room.discordOpen ? 1 : 0
                        onPicked: function(i) { room.setDiscordOpen(i === 1) }
                    }
                }
                // The offset: how far this copy is from the host's, set by ear or by the openings
                RoomSetting {
                    id: offset
                    readonly property bool wanted: root.inPlayer && room.drivesPlayer
                    objectName: "room-panel-offset"
                    visible: wanted
                    width: parent.width
                    msg: "room-panel-offset"
                    Row {
                        spacing: theme.space(1)
                        Button {
                            objectName: "room-panel-offset-down"
                            bare: true; round: true; icon: "minus"
                            accessibleName: words.t("room-panel-offset-earlier")
                            takesFocus: !root.inPlayer
                            onClicked: room.nudgeOffset(-0.5)
                            Tooltip { text: words.t("room-panel-offset-earlier") }
                        }
                        Label { objectName: "room-panel-offset-value"; anchors.verticalCenter: parent.verticalCenter; width: theme.space(14); horizontalAlignment: Text.AlignHCenter; role: "ledger"; text: root.offsetText }
                        Button {
                            objectName: "room-panel-offset-up"
                            bare: true; round: true; icon: "plus"
                            accessibleName: words.t("room-panel-offset-later")
                            takesFocus: !root.inPlayer
                            onClicked: room.nudgeOffset(0.5)
                            Tooltip { text: words.t("room-panel-offset-later") }
                        }
                    }
                }
                Item {
                    id: suggestion
                    readonly property var suggested: root.info ? root.info.suggested_offset : null
                    visible: offset.wanted && suggested !== null && suggested !== undefined
                    width: parent.width
                    height: theme.space(8)
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - useSuggested.width - theme.space(2)
                        text: suggestion.visible ? words.t("room-panel-suggested", { offset: root.signed(suggestion.suggested) }) : ""
                        role: "ui"; color: theme.textDim; font.pointSize: theme.typeSmall
                        elide: Text.ElideRight
                    }
                    Button {
                        id: useSuggested
                        objectName: "room-panel-use-suggested"
                        anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                        visible: suggestion.visible && Math.abs(suggestion.suggested - root.info.offset) > 0.05
                        msg: "room-panel-use-suggested"; flat: true; takesFocus: !root.inPlayer
                        onClicked: room.setOffset(suggestion.suggested)
                    }
                }
            }
            Item {
                id: leaveSlot
                opacity: root.part(0.3, 0.9)
                transform: Translate { y: root.turn < 1 ? stage.height - inside.height : 0 }
                width: parent.width
                height: root.leaving ? leaveAsk.height : leaveButton.height
                Behavior on height { enabled: root.open && !theme.reducedMotion; NumberAnimation { duration: 260; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] } }
                Button {
                    id: leaveButton
                    objectName: "room-panel-leave"
                    visible: !root.leaving
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: root.turn < 1 ? root.mix(startButton.implicitWidth, implicitWidth) : implicitWidth
                    danger: true; bare: true
                    icon: "log-out"
                    msg: "room-panel-leave"
                    takesFocus: !root.inPlayer
                    onClicked: root.leave()
                }
                InlineConfirm {
                    id: leaveAsk
                    objectName: "room-panel-leave-ask"
                    visible: root.leaving
                    opacity: root.inFade
                    anchors.horizontalCenter: parent.horizontalCenter
                    centred: true
                    maxWidth: parent.width
                    question: words.t("room-panel-leave-question")
                    confirmText: words.t("room-panel-leave-confirm")
                    confirmIcon: "log-out"
                    keepText: words.t("room-panel-leave-stay")
                    takesFocus: !root.inPlayer
                    onAccepted: room.leave()
                    onKept: root.leaving = false
                }
            }
        }
        // Nothing takes a click while it is on its way
        MouseArea { anchors.fill: parent; visible: root.turn > 0 && root.turn < 0.9 }
        }
    }
}
