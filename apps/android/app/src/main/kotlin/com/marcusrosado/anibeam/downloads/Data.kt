package com.marcusrosado.anibeam.downloads

import androidx.compose.runtime.Immutable
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** What a download is doing (`rust/src/views/downloads.rs`). */
@Serializable
enum class State {
    @SerialName("down") Down,
    @SerialName("peers") Peers,
    @SerialName("check") Check,
    @SerialName("paused") Paused,
    @SerialName("waiting") Waiting,
    @SerialName("error") Error,
    @SerialName("ahead") Ahead,
    @SerialName("done") Done;

    val moving get() = this == Down || this == Peers || this == Check
}

/** One download as a row draws it. */
@Immutable
@Serializable
data class Row(
    val hash: String,
    val title: String,
    val poster: String? = null,
    val series: Long? = null,
    val state: State,
    /** Thousandths. */
    val done: Int = 0,
    val rate: Long = 0,
    val left: Long = 0,
    val size: Long = 0,
    val release: String = "",
    val episode: Double? = null,
    /** A mark a file of a batch: `d` whole, `p` coming, `w` waiting. */
    val files: String = "",
    val roll: Roll? = null,
)

@Immutable
@Serializable
data class Roll(val id: Long, val ahead: Int, val through: Long, val total: Long, val watched: Long = 0)

@Immutable
@Serializable
data class Computer(val id: String, val name: String, val rows: List<Row> = emptyList(), val unread: Boolean = false)

/** The queue, read about once a second while something moves. */
@Immutable
@Serializable
data class Queue(val held: Boolean = false, val here: List<Row> = emptyList(), val computers: List<Computer> = emptyList()) {
    val moving get() = here.filter { it.state.moving }
}

@Immutable
@Serializable
data class Storage(val bytes: Long = 0, val watched: Long = 0, val episodes: Long = 0, val finished: Long = 0)

@Immutable
@Serializable
data class Follow(
    val name: String,
    val title: String,
    val poster: String? = null,
    val series: Long? = null,
    val taken: Long = 0,
    val paused: Boolean = false,
    val stuck: Boolean = false,
)

/** A computer Get can send to. */
@Immutable
@Serializable
data class Sendable(val id: String, val name: String)

/** What changes when the person does something. */
@Immutable
@Serializable
data class More(
    val storage: Storage = Storage(),
    val following: List<Follow> = emptyList(),
    val sources: Int = 0,
    val computers: List<Sendable> = emptyList(),
    /** Where Get goes until the person picks: a computer's id, or empty for this phone. */
    val to: String = "",
)

/** What a button on the page did. */
@Serializable
class Done(val episodes: Long = 0, val bytes: Long = 0, val removed: Long = 0)

/** One release out of a search (`rust/src/views/find.rs`). */
@Immutable
@Serializable
data class Release(
    val title: String,
    val group: String = "",
    val resolution: String = "",
    val episode: Double? = null,
    val batch: Boolean = false,
    val from: Int? = null,
    val to: Int? = null,
    val size: Long? = null,
    val seeds: Long? = null,
    val have: Boolean = false,
)

@Immutable
@Serializable
data class Tried(val name: String, val status: String)

@Immutable
@Serializable
data class FoundShow(val series: Long, val title: String, val poster: String? = null)

/** A search, kept in the core under [id]. */
@Immutable
@Serializable
data class Found(
    val id: Long,
    val query: String,
    val endpoint: String,
    val rows: List<Release> = emptyList(),
    val tried: List<Tried> = emptyList(),
    val best: Boolean = false,
    val show: FoundShow? = null,
)

@Serializable
class Narrowed(val found: Found? = null, val not: String? = null)

@Serializable
class Got(val to: String = "", val count: Int = 0, val followed: Boolean = false, val unfollowed: String? = null)

/** A show by name, as the person types. */
@Immutable
@Serializable
data class Named(
    val title: String,
    val poster: String? = null,
    val series: Long? = null,
    val year: Int? = null,
    val episodes: Int? = null,
    val airing: Boolean = false,
)

@Serializable
class FindAsk(val query: String, val endpoint: String? = null)

@Serializable
class NamesAsk(val query: String)

@Serializable
class NarrowAsk(val by: String, val id: Long, val word: String? = null)

@Serializable
class GetAsk(
    val id: Long,
    val picks: List<Int>,
    val to: String = "",
    val name: String = "",
    val follow: Boolean = false,
    val rolling: Boolean? = null,
    val limit: Long? = null,
)
