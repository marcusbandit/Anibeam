package com.marcusrosado.anibeam.schedule

import androidx.compose.runtime.Immutable
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.view
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** What the Schedule tab asks for (`rust/src/views/schedule.rs`): the phone's midnights. */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
data class ScheduleAsk(@EncodeDefault val all: Boolean = false, @EncodeDefault val days: List<Long>)

/**
 * Reads the schedule and fills in what the wire leaves short: each episode's time from its day's
 * midnight, and each poster's folder.
 */
suspend fun Core.schedule(ask: ScheduleAsk): Schedule = view<ScheduleAsk, Schedule>("schedule", ask).let { s ->
    s.copy(
        base = "",
        // A poster outside the folder, a computer's, keeps its whole path
        shows = if (s.base.isEmpty()) s.shows else s.shows.map { it.copy(poster = it.poster?.let { p -> if (p.startsWith('/')) p else s.base + p }) },
        days = s.days.mapIndexed { d, list -> list.map { it.copy(at = ask.days[d] + it.off, off = 0) } },
    )
}

/** Names on the wire are one letter: the read runs often and a month holds hundreds of episodes. */
@Immutable
@Serializable
data class Schedule(
    val base: String = "",
    val shows: List<Show> = emptyList(),
    val days: List<List<Item>> = emptyList(),
    val next: Item? = null,
    @SerialName("season_read") val seasonRead: Long = 0,
    /** Places in [shows] of shows on air with no date known at all. */
    val later: List<Int> = emptyList(),
) {
    @Immutable
    @Serializable
    data class Show(
        /** The series in the library, or 0 for one it does not hold. */
        @SerialName("i") val id: Long = 0,
        @SerialName("a") val anilist: Long = 0,
        @SerialName("n") val title: String,
        /** What Get searches Downloads for, when it is not the title. */
        @SerialName("q") val query: String? = null,
        @SerialName("p") val poster: String? = null,
        @SerialName("m") val mine: Boolean = false,
        /** Only a computer holds it: its episodes are that computer's to get. */
        @SerialName("f") val far: Boolean = false,
    )

    @Immutable
    @Serializable
    data class Item(
        @SerialName("s") val show: Int,
        @SerialName("e") val episode: Int,
        @SerialName("u") val through: Int? = null,
        @SerialName("n") val season: Int? = null,
        /** Unix seconds; on the wire only for `next`, a day's episodes send `off`. */
        val at: Long = 0,
        /** Seconds after the midnight of the day it is listed under. */
        @SerialName("t") val off: Long = 0,
        @SerialName("g") val guess: Boolean = false,
        @SerialName("k") val state: State,
        /** Missing, and downloading already. */
        @SerialName("d") val loading: Boolean = false,
        /** A guess past its time and not out yet, listed on today. */
        @SerialName("o") val overdue: Boolean = false,
    )

    @Serializable
    enum class State {
        @SerialName("s") Soon,
        @SerialName("r") Ready,
        @SerialName("w") Watched,
        @SerialName("m") Missing,
        @SerialName("o") Out,
    }
}

@Serializable
data class FileAsk(val series: Long, val episode: Int, val season: Int? = null)

@Serializable
data class PlayFile(val file: Long)
