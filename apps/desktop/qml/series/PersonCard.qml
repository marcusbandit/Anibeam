// A character as a small round portrait with the name under it and, under that, who plays
// or voices them when the source says (a TVmaze cast), else the role in sentence case. No
// portrait: a users glyph on the tile fill. One with an AniList id is a link to its page
// there: a pointer, a ring round the portrait and the name lit on hover.
import QtQuick
import com.marcusrosado.Anibeam
Item {
    id: root
    property var person: ({})
    readonly property bool linked: !!person.anilist_id
    width: theme.space(22)
    height: col.implicitHeight
    implicitWidth: width
    implicitHeight: height
    Column {
        id: col
        width: parent.width
        spacing: theme.space(1.5)
        PosterImage {
            id: portrait
            anchors.horizontalCenter: parent.horizontalCenter
            width: theme.space(16); height: width
            radius: width / 2
            smoothing: 0
            color: theme.tile
            borderColor: link.containsMouse ? theme.accent : "transparent"; borderWidth: link.containsMouse ? 2 : 0
            scale: theme.reducedMotion ? 1 : (link.pressed ? 0.96 : link.containsMouse ? 1.04 : 1)
            Behavior on scale { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionFast } }
            source: root.person.image ? Fmt.fileUrl(root.person.image) : ""
            sourceSize: Qt.size(Math.ceil(width * theme.devicePixelRatio), Math.ceil(height * theme.devicePixelRatio))
            // The glyph only for a person with no portrait at all, not while one loads
            glyph: root.person.image ? "" : "users"
        }
        Label {
            width: parent.width
            text: root.person.name || words.t("person-card-unknown")
            role: "ui"
            color: link.containsMouse ? theme.accentInk : theme.text
            font.underline: link.containsMouse
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
            lineHeight: theme.lineTight
        }
        Label {
            width: parent.width
            text: {
                if (root.person.actor) return root.person.actor
                var id = ({ MAIN: "person-card-role-main", SUPPORTING: "person-card-role-supporting", BACKGROUND: "person-card-role-background" })[root.person.role]
                if (id) return words.t(id)
                var r = String(root.person.role || "").toLowerCase()
                return r.charAt(0).toUpperCase() + r.slice(1)
            }
            // A TVmaze cast member who plays themselves has no actor and no role.
            visible: text !== ""
            role: "ledger"
            color: theme.textDim
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
        }
    }
    PressArea {
        Accessible.name: theme.nameNear(parent)
        id: link
        anchors.fill: parent
        enabled: root.linked
        hoverEnabled: enabled
        cursorShape: enabled ? Qt.PointingHandCursor : undefined
        // A Tab stop when linked; the card itself has no corner, so the ring takes the tile's
        ringRadius: theme.radiusMd
        onActivated: frame.openLink("https://anilist.co/character/" + root.person.anilist_id)
    }
    Tooltip { text: root.linked ? words.t("person-card-open", { name: root.person.name || words.t("person-card-the-character") }) : "" }
}
