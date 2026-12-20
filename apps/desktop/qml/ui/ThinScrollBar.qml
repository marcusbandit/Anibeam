// The shell's thin scroll bar (vertical or horizontal): a thin rounded thumb, visible
// only while there is more to scroll. Attach with `QC.ScrollBar.vertical: ThinScrollBar {}`
// or `QC.ScrollBar.horizontal: ThinScrollBar {}` on any Flickable or view (a
// QtQuick.Controls.Basic import as QC is still needed for the attached property itself,
// just not for this type).
import QtQuick
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

QC.ScrollBar {
    policy: QC.ScrollBar.AsNeeded
    visible: size < 1
    // The thumb stays a thin line; the bar around it is three times as wide to grab (#1798)
    padding: theme.space(1)
    contentItem: Corner {
        implicitWidth: theme.space(1)
        implicitHeight: theme.space(1)
        color: parent.active ? theme.textFaint : theme.line
    }
}
