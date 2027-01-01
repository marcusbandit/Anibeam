// Hides sensitive content when Privacy mode is on (frame.prefs.privacyMode).
// Callers pass `blurred ? mask(realText) : realText` so what shows is a deterministic
// random decoy string (no solid block, and unrecoverable from screenshots), drawn faint.
// No live blur: the decoy already hides the content, and DESIGN.md dropped live blur
// for its cost. Hover does nothing; an active click opens a compact "Show content"
// popover with an eye icon in frame.overlay. Clicking that reveals the real content
// until the pointer moves away and no field in it has the keyboard, or the tab/page changes.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    // Set to false on rows that carry no sensitive data so SettingRow can keep one tree
    property bool active: true
    readonly property bool privacyOn: active && typeof frame !== "undefined" && frame && frame.prefs && frame.prefs.privacyMode === true
    property bool revealed: false
    readonly property bool blurred: privacyOn && !revealed

    default property alias content: host.data

    implicitWidth: host.implicitWidth
    implicitHeight: host.implicitHeight

    // Replaces letters and digits with a deterministic pseudo-random decoy string of
    // the same shape so blurred text looks natural without exposing real characters.
    function mask(value) {
        var s = String(value || "")
        if (s === "") return ""
        var seed = 2166136261
        for (var i = 0; i < s.length; i++) {
            seed ^= s.charCodeAt(i)
            seed = (seed * 16777619) >>> 0
        }
        var lower = "abcdefghjkmnpqrstuvwxyz" // i18n: none
        var upper = "ABCDEFGHJKMNPQRSTUVWXYZ" // i18n: none
        var digits = "0123456789" // i18n: none
        var out = ""
        for (var j = 0; j < s.length; j++) {
            seed = (seed * 1664525 + 1013904223) >>> 0
            var c = s.charCodeAt(j)
            if (c >= 97 && c <= 122) out += lower[seed % lower.length]
            else if (c >= 65 && c <= 90) out += upper[seed % upper.length]
            else if (c >= 48 && c <= 57) out += digits[seed % digits.length]
            else out += s[j]
        }
        return out
    }

    function holds(item) {
        for (var i = item; i; i = i.parent) if (i === root) return true
        return false
    }

    // The text field in here that has the keyboard. While there is one the pointer may leave:
    // what it holds stays shown until the keyboard goes elsewhere.
    property Item field: null
    // The window can lose the keyboard while the pointer stays: then the pointer decides again
    readonly property bool editing: held || (field !== null && field.activeFocus)
    // Set while something of what is in here is open elsewhere, a dropdown's list: it stays
    // shown until that closes
    property bool held: false
    onHeldChanged: if (!held && !revealHover.hovered) rehide()
    readonly property Item focusItem: revealed ? root.Window.activeFocusItem : null
    onFocusItemChanged: Qt.callLater(followFocus)
    function followFocus() {
        if (!revealed) return
        if (focusItem && focusItem.cursorPosition !== undefined && holds(focusItem)) { field = focusItem; return }
        if (field === null) return
        // No item at all is the window losing the keyboard: the field gets it back with the window
        if (focusItem) field = null
        if (!revealHover.hovered) rehide()
    }

    function rehide() {
        leaveCheck.stop()
        if (revealed) {
            // A field being edited in here saves itself while it still holds the real text: once
            // hidden it holds the decoy, and would save that
            var held = field !== null || holds(root.Window.activeFocusItem)
            field = null
            if (held) root.forceActiveFocus()
            revealed = false
            if (held && clickGate.visible) clickGate.forceActiveFocus()
        }
        if (typeof frame !== "undefined" && frame && frame.closePrivacyReveal) frame.closePrivacyReveal(root)
    }

    onPrivacyOnChanged: rehide()
    onVisibleChanged: if (!visible) rehide()
    Connections {
        target: typeof frame !== "undefined" && frame ? frame : null
        function onSettingsTabChanged() { root.rehide() }
    }
    Connections {
        target: typeof frame !== "undefined" && frame && frame.nav ? frame.nav : null
        function onCurrentChanged() { root.rehide() }
    }
    Component.onDestruction: {
        if (typeof frame !== "undefined" && frame && frame.closePrivacyReveal) frame.closePrivacyReveal(root)
    }

    // The wrapped content: the decoy, drawn faint while hidden
    Item {
        id: host
        anchors.fill: parent
        // Hidden, nothing in here is a Tab stop: the gate over it is the one
        enabled: !root.blurred
        implicitWidth: childrenRect.width
        implicitHeight: childrenRect.height
        opacity: root.blurred ? 0.35 : 1
    }

    // Active click gate while blurred: hovering does nothing; clicking asks to show content.
    PressArea {
        id: clickGate
        anchors.fill: parent
        visible: root.blurred
        preventStealing: true
        Accessible.name: words.t("privacy-blurred-content")
        onActivated: {
            if (typeof frame !== "undefined" && frame && frame.askPrivacyReveal) {
                frame.askPrivacyReveal(root, function() {
                    root.revealed = true
                    leaveCheck.restart()
                })
            } else {
                root.revealed = true
            }
        }
    }

    // Once revealed, moving the pointer away hides it again.
    HoverHandler {
        id: revealHover
        enabled: root.privacyOn && root.revealed
        onHoveredChanged: {
            if (hovered) leaveCheck.stop()
            else if (!leaveCheck.running && !root.editing) root.rehide()
        }
    }
    Timer {
        id: leaveCheck
        interval: 900
        onTriggered: {
            if (root.revealed && !revealHover.hovered && !root.editing) root.rehide()
        }
    }
}
