package com.marcusrosado.anibeam.schedule

import androidx.compose.runtime.Immutable
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** What the Schedule tab asks for (`rust/src/views/schedule.rs`): the phone's midnights. */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
data class ScheduleAsk(@EncodeDefault val all: Boolean = false, @EncodeDefault val days: List<Long>)

@Immutable
@Serializable
data class Schedule(
    val shows: List<Show> = emptyList(),
    val days: List<List<Item>> = emptyList(),
    val next: Item? = null,
    @SerialName("season_read") val seasonRead: Long = 0,
) {
    @Immutable
    @Serializable
    data class Show(
        /** The series in the library, or 0 for one it does not hold. */
        val id: Long = 0,
        val anilist: Long = 0,
        val title: String,
        val poster: String? = null,
        val mine: Boolean = false,
    )

    @Immutable
    @Serializable
    data class Item(
        val show: Int,
        val episode: Int,
        val through: Int? = null,
        val season: Int? = null,
        val at: Long,
        val guess: Boolean = false,
        val state: State,
    )

    @Serializable
    enum class State {
        @SerialName("soon") Soon,
        @SerialName("ready") Ready,
        @SerialName("watched") Watched,
        @SerialName("missing") Missing,
        @SerialName("out") Out,
    }
}

@Serializable
data class FileAsk(val series: Long, val episode: Int, val season: Int? = null)

@Serializable
data class PlayFile(val file: Long)
