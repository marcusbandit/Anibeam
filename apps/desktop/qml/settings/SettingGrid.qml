// Half rows two to a line, one in a narrow column: where SettingFlip and SettingAct stand. It
// reaches past the pane's padding on both sides, so a half row's hover wash has room around it
// while its icon or switch still starts where the pane's other rows do.
import QtQuick
import com.marcusrosado.Anibeam

Grid {
    id: grid
    // One column where two would cut their names short
    property real minCell: theme.textSpace(60)
    readonly property real cellWidth: Math.floor(width / columns)
    readonly property real reach: theme.space(3.5)
    x: -reach
    width: parent ? parent.width + reach * 2 : theme.space(120)
    verticalItemAlignment: Grid.AlignVCenter
    columns: width < minCell * 2 ? 1 : 2
}
