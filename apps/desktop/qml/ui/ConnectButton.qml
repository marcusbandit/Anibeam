// A Button that starts a tracker's sign-in, shown but out of play while the other tracker's
// browser is out: the core runs one sign-in at a time, so starting this one would cancel that
// one mid-flow. `interactive` keeps its hover, so the tip can say why (#1798: it used to wrap
// a disabled Button in an Item only to hold the tip).
import QtQuick
import com.marcusrosado.Anibeam

Button {
    id: root
    property string tracker: "Anilist"
    readonly property bool blocked: frame.connectBlockedBy(tracker) !== ""
    interactive: !blocked
    Tooltip { text: frame.blockedTip(root.tracker) }
}
