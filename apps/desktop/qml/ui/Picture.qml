// A picture from the library's own files, shown decoded for a box of `box` device pixels
// (either side may be 0). One shown at that size before is ready made (cpp/art.h) and is
// there in the first frame, so it loads at once; any other is decoded beside the rest, off
// the Qt thread. Set `from` and `box`, never `source` and `sourceSize`: the two are placed
// together, so a change of either loads once. A picture already on screen whose box is being
// dragged to another size keeps its pixels until the box is still, then loads once.
import QtQuick
import com.marcusrosado.Anibeam

Image {
    id: root
    // A path, a file: url or, for a picture still on the web, its address
    property string from: ""
    property size box: theme.posterDecodeSize
    readonly property string at: Art.url(from, box.width, box.height, fillMode !== Image.PreserveAspectFit)
    fillMode: Image.PreserveAspectCrop
    smooth: true
    cache: true
    // What is on screen, and since when: a page still being laid out loads at once
    property string shown: ""
    property double since: 0
    property Timer still: null
    onAtChanged: {
        if (from === "" || from !== shown) {
            shown = from
            since = Date.now()
            place()
        } else if (Date.now() - since < 300) {
            place()
        } else {
            if (!still)
                still = stillness.createObject(root)
            still.restart()
        }
    }
    function place() {
        if (still)
            still.stop()
        asynchronous = at.indexOf("image://ready/") !== 0
        // Art decodes to the box itself; anything it passes on is Image's to size
        sourceSize = at.indexOf("image://") === 0 ? undefined : box
        source = at
    }
    Component {
        id: stillness
        Timer { interval: 150; onTriggered: root.place() }
    }
}
