// A sheet the frame or a page owns but has not shown yet: built the first time it is asked
// for, then kept as long as its owner, so neither a launch nor a page builds one nobody
// opens (#1914). `need()` hands it over; what the owner only asks about it or closes answers
// without building it.
import QtQuick

QtObject {
    id: root
    property Component sheet
    property Item parent: null
    property Item item: null
    readonly property bool visible: item !== null && item.visible
    function need() {
        if (item === null) item = sheet.createObject(root.parent)
        return item
    }
    function close() { if (item !== null) item.close() }
    Component.onDestruction: if (item !== null) item.destroy()
}
