// The page Frame falls back to for a page id its page map does not hold (a typo in a drive
// script's `go`, or a page id kept from an older build), so the frame still shows a page.
import QtQuick
import com.marcusrosado.Anibeam

PageScroll {
    id: page
    property var props: ({})
    property string title: frame.nav.current.label
    Label { text: page.title; role: "display" }
    Label { msg: "page-placeholder-coming-soon"; color: theme.textDim }
}
