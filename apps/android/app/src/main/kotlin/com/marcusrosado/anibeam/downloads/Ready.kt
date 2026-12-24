package com.marcusrosado.anibeam.downloads

import android.annotation.SuppressLint
import android.content.Context
import androidx.core.app.NotificationCompat
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.downloads.DownloadService.Companion.notifications

/** Says when a download seen coming in is whole: one notification a download, tapped to Downloads. */
internal class Ready(private val context: Context) {
    /** Downloads seen unfinished, by hash. None at first, so what was whole before says nothing. */
    private val coming = HashSet<String>()

    @SuppressLint("MissingPermission")
    fun see(rows: List<Row>) {
        for (row in rows) {
            if (row.state != State.Done) {
                coming += row.hash
                continue
            }
            if (!coming.remove(row.hash) || !DownloadService.allowed(context)) continue
            val called = row.episode?.let { tr("dl-joined", "first" to row.title, "second" to tr("common-episode-n", "n" to number(it))) }
                ?: row.title
            val title = if (row.files.length > 1) tr("notify-ready-batch", "show" to row.title) else tr("notify-ready", "called" to called)
            val note = NotificationCompat.Builder(context, DownloadService.READY)
                .setSmallIcon(android.R.drawable.stat_sys_download_done)
                .setContentTitle(title)
                .setContentText(tr("notify-ready-text"))
                .setAutoCancel(true)
                .setContentIntent(DownloadService.opener(context))
                .build()
            // Never 1, the moving notification's
            context.notifications()?.notify(row.hash.hashCode() or 2, note)
        }
        coming.retainAll(rows.mapTo(HashSet()) { it.hash })
    }
}
