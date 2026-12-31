// Developer options: the hitbox overlay. It outlines what takes the pointer or the keyboard in
// the whole window, popups and the player included, and takes nothing itself. F3, G or the
// switch in Settings, Developer turns it on.
//
// Boxes: mouse areas, sliders and scroll bars in blue, text inputs in purple, what scrolls
// dashed in amber, the one a left click would reach in green, and in red an area that is
// faded to nothing and still takes clicks. A box is cropped where a clipping parent cuts it,
// and what a shield or a popup covers is left out, since no click reaches it. A shield is a
// mouse area that takes every button: a Blocker's, a sheet's, a pane's.
//
// Not boxed: pointer handlers, which are no items (the theme editor's drag handle), the
// shields themselves, areas that pass their press on (`passesOn`), and the frame's back and
// forward buttons.
import QtQuick
import QtQuick.Window
import QtQuick.Templates as T
import com.marcusrosado.Anibeam

Item {
    id: overlay
    objectName: "hitbox-overlay"
    // An enabled item over the window takes the hover from everything under it, handlers with
    // blocking off included, so nothing in here may listen for the pointer
    enabled: false

    property var targetRoot: null
    // In paint order, so the last one holding a point is the one a click there reaches
    property var boxes: []
    property int interactiveCount: 0
    // The canvas lost its picture to a resize, so the next scan paints even with equal boxes
    property bool stale: true
    onWidthChanged: stale = true
    onHeightChanged: stale = true

    // Where Controls keeps every open popup, which covers the page as a shield does
    readonly property Item popups: T.Overlay.overlay

    // Where the pointer is, read on the window's own item: an ancestor hears the hover beside
    // whatever takes it. Made and destroyed by hand, since it does not go with the overlay.
    property HoverHandler pointer: null
    Component { id: pointerMaker; HoverHandler {} }
    function dropPointer() { if (pointer) pointer.destroy(); pointer = null }
    onTargetRootChanged: { dropPointer(); if (targetRoot) pointer = pointerMaker.createObject(targetRoot) }
    Component.onDestruction: dropPointer()

    function labelFor(item) {
        return item.objectName || (item.parent ? item.parent.objectName : "") || ""
    }

    function kindOf(it) {
        if (!it.enabled) return ""
        if (it instanceof MouseArea) {
            if (it.passesOn || it.acceptedButtons === (Qt.BackButton | Qt.ForwardButton)) return ""
            return it.acceptedButtons === Qt.AllButtons ? "cover" : "mouse"
        }
        if (it instanceof TextInput || it instanceof TextEdit) return it.readOnly && !it.selectByMouse ? "" : "input"
        if (it instanceof Flickable) return it.interactive && (it.contentHeight > it.height + 1 || it.contentWidth > it.width + 1) ? "scroll" : ""
        if (it instanceof T.Slider) return "mouse"
        if (it instanceof T.ScrollBar) return it.interactive && it.size < 1 ? "mouse" : ""
        return ""
    }

    // The part of an item inside `clip`, both in the overlay's coordinates, or null
    function cropped(it, clip) {
        var r = it.mapToItem(overlay, 0, 0, it.width, it.height)
        var x = Math.max(r.x, clip.x), y = Math.max(r.y, clip.y)
        var w = Math.min(r.x + r.width, clip.x + clip.w) - x, h = Math.min(r.y + r.height, clip.y + clip.h) - y
        return w > 1 && h > 1 ? { x: x, y: y, w: w, h: h } : null
    }

    function walk(it, clip, faded, found) {
        if (it === overlay) return
        faded = faded || it.opacity <= 0.001
        var kind = it.parent === popups ? "cover" : kindOf(it)
        if (kind === "cover") {
            var b = cropped(it, clip)
            // Whatever was found so far is painted under it. What sticks out stays, and the
            // cover stays with it, so scan() knows a click here stops at the cover.
            if (b) for (var n = found.length - 1; n >= 0; n--) {
                var f = found[n]
                if (f.x >= b.x - 1 && f.y >= b.y - 1 && f.x + f.w <= b.x + b.w + 1 && f.y + f.h <= b.y + b.h + 1) found.splice(n, 1)
            }
            if (b) found.push({ x: b.x, y: b.y, w: b.w, h: b.h, kind: kind, left: true })
        } else if (kind !== "" && !(faded && kind === "scroll")) {
            var r = cropped(it, clip)
            if (r) found.push({
                x: Math.round(r.x) + 0.5, y: Math.round(r.y) + 0.5, w: Math.round(r.w), h: Math.round(r.h),
                size: Math.round(it.width) + "x" + Math.round(it.height),
                kind: kind, faded: faded, hovered: false, label: labelFor(it),
                // The page's menu area takes right clicks alone, so a left click goes on under it
                left: !(it instanceof MouseArea) || (it.acceptedButtons & Qt.LeftButton) !== 0
            })
        }
        if (it.clip) {
            clip = cropped(it, clip)
            if (!clip) return
        }
        // Read once each: every read of a child or its z goes through the engine
        var kids = it.children, list = [], sorted = true, last = -Infinity
        for (var i = 0, count = kids.length; i < count; i++) {
            var kid = kids[i]
            if (!kid.visible) continue
            var z = kid.z
            if (z < last) sorted = false
            last = z
            list.push({ kid: kid, z: z, i: i })
        }
        // The engine's sort shuffles equals, so the place among the siblings breaks a tie
        if (!sorted) list.sort(function(a, b) { return a.z - b.z || a.i - b.i })
        for (var k = 0; k < list.length; k++) walk(list[k].kid, clip, faded, found)
    }

    function same(a, b) {
        if (a.length !== b.length) return false
        for (var i = 0; i < a.length; i++) for (var k in a[i]) if (a[i][k] !== b[i][k]) return false
        return true
    }

    function scan() {
        if (!targetRoot) return
        var found = []
        walk(targetRoot, { x: 0, y: 0, w: width, h: height }, false, found)
        if (pointer && pointer.hovered) {
            var p = pointer.point.position
            for (var i = found.length - 1; i >= 0; i--) {
                var f = found[i]
                if (f.kind === "scroll" || !f.left || p.x < f.x || p.y < f.y || p.x > f.x + f.w || p.y > f.y + f.h) continue
                if (f.kind !== "cover") f.hovered = true
                break
            }
        }
        found = found.filter(function(f) { return f.kind !== "cover" })
        if (!stale && same(found, boxes)) return
        stale = false
        boxes = found
        interactiveCount = found.filter(function(f) { return f.kind !== "scroll" }).length
        canvas.requestPaint()
    }

    Timer {
        interval: 150
        repeat: true
        running: overlay.visible && overlay.Window.visibility !== Window.Hidden && overlay.Window.visibility !== Window.Minimized
        triggeredOnStart: true
        onTriggered: overlay.scan()
    }

    Canvas {
        id: canvas
        anchors.fill: parent
        renderStrategy: Canvas.Cooperative
        onPaint: {
            var ctx = getContext("2d")
            ctx.clearRect(0, 0, width, height)
            // Scroll containers first, then the rest, then the one under the pointer on top
            var list = [0, 1, 2].reduce(function(all, rank) {
                return all.concat(overlay.boxes.filter(function(b) { return (b.hovered ? 2 : b.kind === "scroll" ? 0 : 1) === rank }))
            }, [])

            ctx.font = "600 10px monospace"
            ctx.textBaseline = "top"

            for (var i = 0; i < list.length; i++) {
                var b = list[i]
                var stroke = b.hovered ? "#4ade80"
                           : b.faded ? "#f87171"
                           : b.kind === "input" ? "#c084fc"
                           : b.kind === "scroll" ? "rgba(251, 191, 36, 0.55)"
                           : "rgba(56, 189, 248, 0.85)"
                var fill = b.hovered ? "rgba(74, 222, 128, 0.16)"
                         : b.faded ? "rgba(248, 113, 113, 0.12)"
                         : b.kind === "input" ? "rgba(192, 132, 252, 0.10)"
                         : b.kind === "scroll" ? "transparent"
                         : "rgba(56, 189, 248, 0.07)"

                ctx.save()
                if (b.kind === "scroll") ctx.setLineDash([5, 4])
                ctx.lineWidth = b.hovered ? 2 : 1
                ctx.strokeStyle = stroke
                if (fill !== "transparent") {
                    ctx.fillStyle = fill
                    ctx.fillRect(b.x, b.y, b.w, b.h)
                }
                ctx.strokeRect(b.x, b.y, b.w, b.h)
                ctx.restore()

                // Size + name tag: always on hovered, and compact size on reasonably sized hitboxes
                if (b.hovered || (b.kind !== "scroll" && b.w >= 48 && b.h >= 22)) {
                    var tag = b.hovered && b.label !== "" ? (b.label + "  " + b.size) : b.size
                    var tw = ctx.measureText(tag).width + 8
                    var th = 14
                    var tx = Math.max(2, Math.min(width - tw - 2, b.x))
                    var ty = b.y >= th + 2 ? b.y - th - 1 : b.y + 2
                    ctx.fillStyle = b.hovered ? "rgba(10, 14, 20, 0.92)" : "rgba(10, 14, 20, 0.72)"
                    ctx.fillRect(tx, ty, tw, th)
                    ctx.fillStyle = b.hovered ? "#4ade80" : stroke
                    ctx.fillText(tag, tx + 4, ty + 2)
                }
            }
        }
    }

    // Quiet top-center status pill so debug mode is unmistakable
    Rectangle {
        anchors.top: parent.top; anchors.topMargin: theme.space(2)
        anchors.horizontalCenter: parent.horizontalCenter
        height: theme.space(6.5)
        width: badgeRow.implicitWidth + theme.space(5)
        radius: height / 2
        color: Qt.rgba(0.05, 0.07, 0.10, 0.9)
        border.width: 1; border.color: "#38bdf8"
        Row {
            id: badgeRow
            anchors.centerIn: parent
            spacing: theme.space(2)
            Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 7; height: 7; radius: 3.5; color: "#38bdf8" }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: "figure"
                font.pointSize: theme.typeSmall
                color: "#e2f2ff"
                text: "HITBOXES · " + overlay.interactiveCount + " · F3, G"
            }
        }
    }
}
