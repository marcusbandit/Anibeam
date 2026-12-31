// What was sent to the torrent client, or to a host, and has not ended yet: a show's Get with
// the subscription asked for with it, a release list's downloads and subscriptions, a magnet, a
// feed entry. It lives in the frame, so all of them go on when the page they came from is left,
// and each one's end is told (#2252). The Downloads page tells those of the show or the list it
// has up; the rest are told in a toast that names them, with Try again for the one that failed.
//
// `send` takes plain values only, since the page that asks can be gone when they are read:
//   title     what a toast calls it
//   key       the show or the list it was sent from, or "" for one no page tells
//   taker     { to, name }: who takes it, as the page's taker() says it
//   download  { items, name, options } or { film: link, provider, needsVideo }, or null
//   links     the releases of a list's download, unticked there once it is taken
//   of        what a list's send is, so another try of it takes the last one's place
//   magnet    the link of a pasted magnet, put back in its field when the core refuses it at once
//   client    the torrent client in use when it was sent, set here; "" for a host's
//   follow    { query, endpoint, items, name, wire, series }, or null: asked once the download
//             is taken
// At its end a send also carries `added` and `subscribed`, the core's results, and `error`,
// with `refused` for one the core never started.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: sends
    visible: false
    // The Downloads page, while there is one: tell(send) says whether it showed the end
    property Item page: null
    // A toast is up; the next end waits for it to go, so two in a row are both read
    property bool toastUp: false
    // Every send under way
    property var live: []
    // Job to send
    property var jobs: ({})
    property var due: []
    property var untold: []

    // The torrent client that `status` says is in use, "" while there is none to tell
    function clientOf(status) {
        var s = status ? status.settings : null
        return !s ? "" : s.torrent_mode === "Managed" ? "Managed" : [s.torrent_mode, s.active_client, s.torrent_url].join(" ")
    }
    function clientNow() { var r = Door.call("GetDownloads", {}); return r.error ? "" : sends.clientOf(r.reply.status) }
    // Whether another client took the place of `client` since: what was asked of that one is
    // never done to this one
    function switched(client) { var now = client ? sends.clientNow() : ""; return now !== "" && now !== client }

    function send(what) {
        var s = Object.assign({ added: null, subscribed: null, error: null, refused: false }, what)
        if (!s.download && !s.follow) return
        if (!s.client) s.client = s.taker.to.length ? "" : sends.clientNow()
        sends.live = sends.live.concat([s])
        sends.due.push(s)
        dueTimer.restart()
    }
    // Again from where it failed: a subscription that failed after its download is asked alone
    function again(s) { sends.send(Object.assign({}, s, { download: s.added ? null : s.download, client: s.added ? s.client : "", added: null, error: null, refused: false })) }
    function sending(key) { return sends.live.some(function(s) { return s.key === key }) }
    // The call goes out a frame later, so the button has turned before anything waits on it
    Timer {
        id: dueTimer
        interval: 20
        onTriggered: { var list = sends.due; sends.due = []; list.forEach(sends.go) }
    }
    function go(s) {
        var r = s.download && !s.added ? sends.ask(s.download, s.taker.to)
            : Door.subscribe(s.follow.query, s.follow.endpoint, s.follow.items, s.follow.name, s.follow.wire, s.follow.series, s.taker.to)
        if (r.error) { s.refused = true; sends.end(s, r.error); return }
        var j = Object.assign({}, sends.jobs); j[r.reply.job] = s; sends.jobs = j
    }
    function ask(d, to) {
        if (d.film) return Door.call("DownloadMovie", Object.assign({ link: d.film, provider: d.provider || "", to: to }, d.needsVideo ? { needs_video: true } : {}))
        return Door.downloadReleasesWith(d.items, d.name, Object.assign({}, d.options || {}, { to: to }))
    }
    function take(job) {
        var s = sends.jobs[job]
        if (s === undefined) return null
        var j = Object.assign({}, sends.jobs); delete j[job]; sends.jobs = j
        return s
    }
    function end(s, error) {
        sends.live = sends.live.filter(function(x) { return x !== s })
        s.error = error
        if (sends.page && sends.page.tell(s)) return
        sends.untold.push(s)
        sends.tellNext()
    }
    onToastUpChanged: if (!toastUp) Qt.callLater(sends.tellNext)
    function tellNext() {
        if (sends.toastUp || !sends.untold.length) return
        var s = sends.untold.shift()
        if (s.error) frame.fail(sends.half(s), function() { sends.again(s) }, s.title)
        else if (s.key === "") frame.toast(words.t(s.added.pending ? "downloads-sent-to-client-adding" : "downloads-sent-to-client", { title: s.title, client: s.taker.name }))
        else frame.toast(words.t("downloads-send-said", { title: s.title, text: sends.said(s) }), 6)
    }
    // The error of a subscription whose download went through says that first
    function half(s) {
        return s.added ? Object.assign({}, s.error, { plain: sends.said(s) + " " + (s.error.plain || frame.errorText(s.error)) }) : s.error
    }
    // What went through, in words
    function said(s) {
        var out = []
        if (s.added) out.push(words.t(s.added.pending ? "downloads-sent-torrents-adding" : "downloads-sent-torrents", { count: s.added.count, client: s.taker.name }))
        if (s.subscribed) out.push(s.subscribed.pending ? words.t("downloads-asked-to-subscribe", { name: s.subscribed.name, client: s.taker.name }) : words.t("downloads-subscribed-as", { name: s.subscribed.name }))
        return out.join(" ")
    }
    Connections {
        target: Door
        function onTorrentsAdded(job, result) {
            var s = sends.take(job)
            if (!s) return
            s.added = result
            Door.call("ListTorrents", {})
            if (s.follow && sends.switched(s.client)) sends.end(s, { code: "stopped", message: "", plain: words.t("downloads-client-switched-no-subscription"), next: "", fix: "" })
            else if (s.follow) sends.go(s)
            else sends.end(s, null)
        }
        function onSubscribed(job, result) {
            var s = sends.take(job)
            if (!s) return
            s.subscribed = result
            sends.end(s, null)
        }
        function onJobFailed(job, kind, error) { var s = sends.take(job); if (s) sends.end(s, error) }
        function onJobCancelled(job, kind) { var s = sends.take(job); if (s) sends.live = sends.live.filter(function(x) { return x !== s }) }
    }
}
