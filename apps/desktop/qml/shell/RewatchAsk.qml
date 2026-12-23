// Playing an episode of a finished show asks first whether it is a rewatch (#1915). Yes puts
// the show on Rewatching from that episode, then plays it; the other answer only plays it, and
// the show is not asked about again until the next launch. Escape and a click outside play nothing.
import QtQuick
import com.marcusrosado.Anibeam

Sheet {
    id: root
    objectName: "rewatch-ask"
    // { id, title, poster, file, number, season }
    property var ask: null
    property var answered: ({})

    function openFor(a) {
        ask = a
        present()
        yes.forceActiveFocus()
    }
    function answer(again) {
        var a = ask
        close()
        if (again) frame.startRewatch(a.id, a.number, a.season)
        else { var m = Object.assign({}, answered); m[a.id] = true; answered = m; notRewatching(a.id) }
        frame.go("player", { file: a.file }, a.title)
    }

    // This play is no rewatch, so the page does not go on from it
    function notRewatching(id) {
        var r = Door.call("StopRewatch", { series: id })
        if (r.error) frame.fail(r.error)
    }

    focusBack: "prev"
    padding: theme.space(5)
    panelWidth: fitWidth(theme.space(132))
    panelHeight: Math.max(poster.height, column.height) + padding * 2
    radius: theme.radiusTile

    PosterImage {
        id: poster
        visible: !!(root.ask && root.ask.poster)
        width: visible ? theme.space(24) : 0
        height: visible ? Math.round(width * 1.42) : 0
        radius: theme.radiusInner(root.padding)
        source: root.ask && root.ask.poster ? Fmt.fileUrl(root.ask.poster) : ""
        sourceSize: Qt.size(Math.ceil(width * theme.devicePixelRatio), Math.ceil(height * theme.devicePixelRatio))
    }
    Column {
        id: column
        x: poster.visible ? poster.width + theme.space(5) : 0
        width: parent.width - x
        anchors.verticalCenter: parent.verticalCenter
        spacing: theme.space(5)
        Label {
            objectName: "rewatch-ask-title"
            width: parent.width
            text: root.ask ? words.t("rewatch-ask-title", { title: root.ask.title }) : ""
            role: "title"
            wrapMode: Text.Wrap
        }
        Flow {
            width: parent.width
            spacing: theme.space(2)
            Button {
                id: yes
                objectName: "rewatch-ask-yes"
                primary: true
                icon: "rotate-ccw"
                msg: "rewatch-ask-yes"
                onClicked: root.answer(true)
            }
            Button {
                objectName: "rewatch-ask-no"
                flat: true
                icon: "play"
                msg: "rewatch-ask-no"
                onClicked: root.answer(false)
            }
        }
    }
}
