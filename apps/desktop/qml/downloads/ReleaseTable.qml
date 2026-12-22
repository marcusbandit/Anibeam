// A search's releases as a table: a header of sortable columns, then a row per release.
// Each row is a tick, the release's name cleaned of its brackets with what else is worth
// knowing as chips under it (On disk, Batch, the container's info, the source), then the
// columns: group and resolution as text, and the numbers in the figure cut, right-aligned:
// episode, size, seeders (green when healthy, red at none), and when it was posted. Leechers
// and completed downloads join them when the table has the width. Every row is the same
// height, a click ticks the row, and hovering offers Download for that release alone.
//
// The column heads sort: the first click sorts highest first (newest, for Released), a
// second click turns it round, and Release and Group sort by name. Until one is clicked the
// rows keep the search's order. Seeders, leechers and downloads come from the search when its
// feed carried them, else from the core's own read of the same feed (`extras`, by link), which
// is also where the dates come from; until that read lands the Released column waits.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    property var items: []
    property var facts: []
    // link -> FeedEntry, and title -> FeedEntry for a feed whose links differ
    property var extras: ({})
    property var extrasByTitle: ({})
    // "loading", "ready" or "none"
    property string datesState: "loading"
    property var selected: ({})
    // Indexes of the releases in the group under the pointer, drawn lit
    property var highlight: []
    property string sortKey: ""
    property bool sortDesc: true
    property real nowMs: Date.now()
    property int cap: 200
    signal toggled(var item)
    signal toggledAll(bool on)
    signal sortBy(string key)
    signal downloadOne(var item)

    // ---- The values a column sorts and shows
    function extraOf(i) {
        var it = root.items[i]
        return root.extras[it.link] || root.extrasByTitle[it.title] || null
    }
    function count(i, field) {
        var v = root.items[i][field]
        if (v !== null && v !== undefined) return v
        var e = root.extraOf(i)
        return e && e[field] !== null && e[field] !== undefined ? e[field] : null
    }
    function bytes(i) {
        var f = root.facts[i]
        if (f && f.size_bytes) return f.size_bytes
        var e = root.extraOf(i)
        return e && e.size_bytes ? e.size_bytes : null
    }
    function published(i) { var e = root.extraOf(i); return e && e.published ? e.published : null }
    function value(i, key) {
        if (key === "title") return root.clean(root.items[i].title).toLowerCase()
        if (key === "group") { var g = root.facts[i]; return g && g.group ? String(g.group).toLowerCase() : null }
        if (key === "resolution") { var r = root.facts[i]; var n = r && r.resolution ? parseInt(r.resolution) : NaN; return isNaN(n) ? null : n }
        if (key === "rip") { var p = root.facts[i]; return p && p.rip ? String(p.rip).toLowerCase() : null }
        if (key === "episode") { var f = root.facts[i]; return f && f.episode !== null && f.episode !== undefined ? f.episode : null }
        if (key === "size") return root.bytes(i)
        if (key === "released") return root.published(i)
        return root.count(i, key)
    }
    // A sort on what the feed read brings (seeders, downloads, dates) waits for that read, so
    // the rows move once when it lands instead of each time a number fills in
    readonly property bool waitsOnFeed: datesState === "loading" && ["seeders", "leechers", "downloads", "released"].indexOf(sortKey) >= 0
    readonly property var order: {
        var idx = []
        for (var i = 0; i < items.length; i++) idx.push(i)
        if (sortKey === "" || waitsOnFeed) return idx
        var key = sortKey, desc = sortDesc
        return idx.sort(function(a, b) {
            var va = root.value(a, key), vb = root.value(b, key)
            // A row with nothing to sort by goes last whichever way
            if (va === null && vb === null) return a - b
            if (va === null) return 1
            if (vb === null) return -1
            var d = typeof va === "string" ? va.localeCompare(vb) : va - vb
            if (d === 0) return a - b
            return desc ? -d : d
        })
    }
    readonly property bool allSelected: {
        if (!items.length) return false
        for (var i = 0; i < items.length; i++) if (selected[items[i].link] !== true) return false
        return true
    }

    // The name a person reads: no leading group, no trailing brackets, no extension, and for
    // a scene name nothing from the resolution on
    function clean(t) {
        var s = String(t || "")
        s = s.replace(/^\s*\[[^\]]*\]\s*/, "").replace(/\.(mkv|mp4|avi|webm)$/i, "")
        var prev
        do { prev = s; s = s.replace(/\s*[\[(][^\[\]()]*[\])]\s*$/, "") } while (s !== prev && s.length)
        var scene = s.replace(/[\s.](2160|1440|1080|720|576|480)[pi]\b.*$/i, "")
        s = scene.trim() !== "" ? scene : s
        s = s.replace(/[._]/g, function(c, off, str) { return /\s/.test(str) ? c : " " })
        return s.trim() !== "" ? s.trim() : String(t || "")
    }

    // ---- The columns: the tick, the name, group and resolution, then the numbers, then the
    // room for the date, which the row's Download button replaces on hover. Leechers and downloads wait for a wide table.
    readonly property bool wide: width >= fullWidth + theme.textSpace(60)
    // The least the columns need beside a readable name; under it the rip, the group,
    // the resolution and the size go in turn; the full name in the row's tip still says most of it
    readonly property real fullWidth: theme.space(49) + theme.textSpace(126)
    readonly property bool slim: width < fullWidth
    readonly property real wCheck: theme.space(9)
    readonly property real wGroup: width < fullWidth - theme.textSpace(17) ? 0 : theme.textSpace(20)
    readonly property real wRes: width < fullWidth - theme.textSpace(37) ? 0 : theme.textSpace(14)
    readonly property real wRip: slim ? 0 : theme.textSpace(17)
    readonly property real wEp: theme.textSpace(13)
    readonly property real wSize: width < fullWidth - theme.textSpace(51) ? 0 : theme.textSpace(19)
    readonly property real wSeed: theme.textSpace(17)
    readonly property real wLeech: wide ? theme.textSpace(17) : 0
    readonly property real wDl: wide ? theme.textSpace(19) : 0
    readonly property real wDate: theme.textSpace(26)
    readonly property real wTitle: Math.max(theme.space(40), width - wCheck - wGroup - wRes - wRip - wEp - wSize - wSeed - wLeech - wDl - wDate)
    readonly property real rowHeight: theme.textSpace(14)
    readonly property var columns: [
        { key: "group", text: words.t("release-table-col-group"), w: wGroup, left: true },
        { key: "resolution", text: words.t("release-table-col-res"), w: wRes },
        { key: "rip", text: words.t("release-table-col-rip"), w: wRip },
        { key: "episode", text: words.t("release-table-col-ep"), w: wEp },
        { key: "size", text: words.t("release-table-col-size"), w: wSize },
        { key: "seeders", text: words.t("release-table-col-seeders"), w: wSeed },
        { key: "leechers", text: words.t("release-table-col-leechers"), w: wLeech },
        { key: "downloads", text: words.t("release-table-col-downloads"), w: wDl },
        { key: "released", text: words.t("release-table-col-released"), w: wDate }
    ]

    implicitHeight: head.height + body.implicitHeight + (more.visible ? more.height : 0)

    // ---- The header
    Item {
        id: head
        width: parent.width
        height: theme.space(11)
        Rectangle { anchors.fill: parent; radius: theme.radiusSm; color: theme.raised }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: theme.lineStrong }
        Check {
            x: (root.wCheck - width) / 2
            anchors.verticalCenter: parent.verticalCenter
            on: root.allSelected
            onClicked: root.toggledAll(!root.allSelected)
            Tooltip { text: root.allSelected ? words.t("release-table-untick-all") : words.t("release-table-tick-all") }
        }
        HeadCell { x: root.wCheck; width: root.wTitle; key: "title"; text: words.t("release-table-col-release"); alignRight: false }
        Row {
            x: root.wCheck + root.wTitle
            Repeater {
                model: root.columns
                HeadCell { required property var modelData; visible: modelData.w > 0; width: modelData.w; key: modelData.key; text: modelData.text; alignRight: !modelData.left; leftPad: theme.space(3) }
            }
        }
    }

    // ---- The rows
    Column {
        id: body
        y: head.height
        width: parent.width
        Repeater {
            model: root.order.slice(0, root.cap)
            Item {
                id: row
                required property int modelData
                readonly property int i: modelData
                readonly property var item: root.items[i]
                readonly property var fact: root.facts[i] || ({})
                readonly property bool ticked: root.selected[item.link] === true
                readonly property bool lit: root.highlight.indexOf(i) >= 0
                readonly property var seeders: root.count(i, "seeders")
                width: body.width
                height: root.rowHeight
                // A Tab stop: Space or Return ticks it, and Tab goes on to its Download
                activeFocusOnTab: true
                Keys.onSpacePressed: root.toggled(row.item)
                Keys.onReturnPressed: root.toggled(row.item)
                // Over the rows beside it, so its ring shows whole
                z: activeFocus || download.activeFocus ? 1 : 0
                readonly property bool offered: rowHover.hovered || row.activeFocus || download.activeFocus
                FocusRing { targetRadius: theme.radiusSm }
                Rectangle {
                    anchors.fill: parent
                    radius: theme.radiusSm
                    color: row.ticked ? theme.accentSoft : rowHover.hovered ? theme.raised : row.lit ? theme.glassOf(theme.dark ? 0.04 : 0.05) : "transparent"
                }
                // The pointer on a row hands it to the frame's right-click menu: copy its link
                HoverHandler { id: rowHover; onHoveredChanged: frame.hoverRelease(row.item, hovered) }
                // The row itself is the Tab stop and draws the ring
                PressArea { anchors.fill: parent; hoverEnabled: false; takesFocus: false; ring: false; onActivated: root.toggled(row.item); Accessible.role: Accessible.CheckBox; Accessible.name: theme.nameNear(parent); Accessible.checkable: true; Accessible.checked: row.ticked }
                Check { x: (root.wCheck - width) / 2; anchors.verticalCenter: parent.verticalCenter; takesFocus: false; on: row.ticked; onClicked: root.toggled(row.item) }

                Column {
                    x: root.wCheck
                    width: root.wTitle - theme.space(4)
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: theme.space(1)
                    Label {
                        id: nameLabel
                        width: parent.width
                        text: root.clean(row.item.title)
                        role: "ui"
                        color: theme.text
                        elide: Text.ElideRight
                        Tooltip { text: row.item.title }
                    }
                    Row {
                        spacing: theme.space(1.25)
                        Tag { visible: row.fact.on_disk === true; text: words.t("release-table-on-disk"); dot: theme.accent }
                        Tag { visible: row.fact.other_on_disk === true; text: words.t("release-table-other-on-disk"); dot: theme.textFaint }
                        Tag { visible: row.fact.batch === true; text: row.fact.season ? words.t("release-table-season-batch", { season: row.fact.season }) : words.t("release-table-batch") }
                        Tag { visible: !!row.item.infomkv; text: row.item.infomkv || "" }
                        Label {
                            visible: !!row.item.source
                            anchors.verticalCenter: parent.verticalCenter
                            text: words.t("release-table-via", { source: row.item.source })
                            role: "ledger"
                            font.pointSize: theme.typeSmall
                            color: theme.textDim
                        }
                    }
                }
                Row {
                    x: root.wCheck + root.wTitle
                    height: parent.height
                    Item {
                        visible: root.wGroup > 0
                        width: root.wGroup
                        height: parent.height
                        Label {
                            anchors.left: parent.left
                            anchors.leftMargin: theme.space(3)
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            text: row.fact.group || ""
                            role: "ui"
                            color: theme.textDim
                            elide: Text.ElideRight
                            Tooltip { text: row.fact.group && parent.truncated ? row.fact.group : "" }
                        }
                    }
                    Cell { visible: root.wRes > 0; width: root.wRes; ink: theme.textDim; text: row.fact.resolution || "" }
                    Cell { visible: root.wRip > 0; width: root.wRip; ink: theme.textDim; text: row.fact.rip || "" }
                    Cell {
                        width: root.wEp
                        // A batch names its range when its title gives one (#1004)
                        readonly property string ep: row.fact.episode !== null && row.fact.episode !== undefined ? String(row.fact.episode)
                              : row.fact.batch && row.fact.first_episode ? words.t("release-table-episode-range", { first: row.fact.first_episode, last: row.fact.last_episode || row.fact.first_episode }) : ""
                        text: ep !== "" && row.fact.season && row.fact.season > 1 ? words.t("release-table-season-episode", { season: row.fact.season, episode: ep }) : ep
                    }
                    Cell { visible: root.wSize > 0; width: root.wSize; text: { var b = root.bytes(row.i); return b ? words.bytes(b) : (row.item.size || "") } }
                    Cell {
                        width: root.wSeed
                        text: row.seeders === null ? "" : String(row.seeders)
                        ink: row.seeders === null ? theme.textFaint : row.seeders === 0 ? theme.red : row.seeders >= 20 ? theme.green : theme.text
                    }
                    Cell { visible: root.wLeech > 0; width: root.wLeech; ink: theme.textDim; text: { var v = root.count(row.i, "leechers"); return v === null ? "" : String(v) } }
                    Cell { visible: root.wDl > 0; width: root.wDl; ink: theme.textDim; text: { var v = root.count(row.i, "downloads"); return v === null ? "" : String(v) } }
                    Cell {
                        width: root.wDate
                        readonly property var at: root.published(row.i)
                        opacity: row.offered ? 0 : 1
                        // Empty until the date is known, loading or not, the way the seeder count is
                        text: at ? words.relative(at, root.nowMs / 1000) : ""
                        ink: at ? theme.textDim : theme.textFaint
                        Tooltip { visible: !!parent.at; text: parent.at ? new Date(parent.at * 1000).toLocaleString(Qt.locale(), words.t("release-table-date-format")) : "" }
                    }
                }
                // Offered on hover, and to the keyboard while the row or the button holds focus.
                // Kept in the tree when not offered (only faded out), so Tab from the row
                // always has it to land on; the pointer only reaches it over the row.
                Button {
                    id: download
                    anchors.right: parent.right
                    anchors.rightMargin: theme.space(2)
                    anchors.verticalCenter: parent.verticalCenter
                    opacity: row.offered ? 1 : 0
                    msg: "release-table-download"
                    icon: "download"
                    flat: true
                    small: true
                    // The whole row height clicks it
                    hitHeight: row.height
                    onClicked: root.downloadOne(row.item)
                }
                Rectangle { anchors.bottom: parent.bottom; x: theme.space(2); width: parent.width - theme.space(4); height: 1; color: theme.line; opacity: 0.5 }
            }
        }
    }
    Label {
        id: more
        visible: root.items.length > root.cap
        y: head.height + body.implicitHeight
        topPadding: theme.space(2)
        height: implicitHeight
        text: words.t("release-table-more", { count: root.items.length - root.cap })
        role: "ui"
        color: theme.textDim
    }

    component HeadCell: Item {
        id: hc
        property string key: ""
        property string text: ""
        property bool alignRight: true
        property real leftPad: 0
        readonly property bool active: root.sortKey === key
        height: head.height
        HoverHandler { id: hh }
        PressArea { anchors.fill: parent; hoverEnabled: false; onActivated: root.sortBy(hc.key); Accessible.role: Accessible.ColumnHeader; Accessible.name: theme.nameNear(parent) }
        Row {
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: hc.alignRight ? parent.right : undefined
            anchors.rightMargin: hc.alignRight ? theme.space(3) : 0
            anchors.left: hc.alignRight ? undefined : parent.left
            anchors.leftMargin: hc.alignRight ? 0 : hc.leftPad
            spacing: theme.space(1)
            Label {
                anchors.verticalCenter: parent.verticalCenter
                text: hc.text
                role: "ledger"
                color: hc.active ? theme.accentInk : hh.hovered ? theme.text : theme.textDim
            }
            Icon {
                visible: hc.active
                anchors.verticalCenter: parent.verticalCenter
                glyph: root.sortDesc ? "chevron-down" : "chevron-up"
                size: theme.space(3.5)
                color: theme.accentInk
            }
        }
    }
    component Cell: Item {
        property string text: ""
        property color ink: theme.text
        height: parent ? parent.height : 0
        Label {
            anchors.right: parent.right
            anchors.rightMargin: theme.space(3)
            anchors.verticalCenter: parent.verticalCenter
            text: parent.text
            role: "figure"
            color: parent.ink
        }
    }
    // A static tag: a small Chip with its state dot
    component Tag: Chip {
        small: true
        textColor: theme.textDim
    }
    component Check: Rectangle {
        property bool on: false
        // Off in a row, which is the Tab stop itself
        property bool takesFocus: true
        signal clicked()
        width: theme.space(4.5); height: width
        radius: theme.radiusSm
        color: on ? theme.accent : "transparent"
        border.color: on ? theme.accent : checkMouse.containsMouse ? theme.text : theme.lineStrong
        border.width: 1
        Icon { visible: parent.on; anchors.centerIn: parent; glyph: "check"; size: theme.space(3.25); color: theme.inkOn(theme.accent) }
        PressArea { id: checkMouse; anchors.fill: parent; takesFocus: parent.takesFocus; onActivated: parent.clicked(); Accessible.role: Accessible.CheckBox; Accessible.name: words.t("release-table-pick"); Accessible.checkable: true; Accessible.checked: parent.on }
    }
}
