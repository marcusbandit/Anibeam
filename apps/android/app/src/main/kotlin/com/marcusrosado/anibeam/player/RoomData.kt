package com.marcusrosado.anibeam.player

import androidx.compose.runtime.Immutable
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.Transient
import kotlinx.serialization.json.JsonPrimitive

/** The room as `rust/src/player/room.rs` shapes it for the page. */
@Immutable
@Serializable
data class RoomView(
    val name: String = "",
    @SerialName("suggested_name") val suggestedName: String = "",
    val here: Boolean = false,
    val room: InRoom? = null,
    val error: String? = null,
    @SerialName("name_wrong") val nameWrong: Boolean = false,
    /** The core has answered once: before that the page draws nothing it would take back. */
    @Transient val read: Boolean = false,
)

@Immutable
@Serializable
data class InRoom(
    val code: String,
    val link: String,
    val host: Boolean = false,
    val lost: Boolean = false,
    val watching: String = "",
    val file: Long? = null,
    val driving: Boolean = false,
    val detached: Boolean = false,
    @SerialName("host_only") val hostOnly: Boolean = false,
    val gate: GateView? = null,
    val people: String = "",
    val members: List<RoomPerson> = emptyList(),
    val failed: String? = null,
    val offset: String = "",
    val suggested: Suggested? = null,
    @SerialName("asks_more") val asksMore: Boolean = false,
    @SerialName("leave_asks") val leaveAsks: Boolean = false,
)

@Immutable
@Serializable
data class GateView(val line: String, val ready: Int = 0, val total: Int = 0, val waiting: Boolean = false)

@Immutable
@Serializable
data class Suggested(val line: String, val offset: Double, val differs: Boolean = false)

@Immutable
@Serializable
data class RoomPerson(
    val id: Int,
    val name: String,
    val initial: String = "",
    val hue: Int = 0,
    val host: Boolean = false,
    val you: Boolean = false,
    val state: String? = null,
    val look: PersonLook = PersonLook.Ready,
    val done: Double? = null,
    val speed: Long? = null,
    val eta: Long? = null,
    val route: String? = null,
    val peers: String? = null,
    val offer: Boolean = false,
    val retry: Boolean = false,
    val later: Boolean = false,
    val removable: Boolean = false,
)

/** How a person's state is coloured. */
@Serializable
enum class PersonLook {
    @SerialName("ready") Ready, // i18n: none
    @SerialName("busy") Busy, // i18n: none
    @SerialName("missing") Missing, // i18n: none
    @SerialName("downloading") Downloading, // i18n: none
    @SerialName("failed") Failed, // i18n: none
}

/** How much of the show Get media brings, as the contract's `RoomMore`. */
enum class RoomMore(val json: String, val word: String, val later: String = "") {
    This("""{"k":"none"}""", "room-panel-this-episode"),
    NextOne("""{"k":"next","count":1}""", "room-panel-next-one", "room-panel-next-one-later"),
    NextThree("""{"k":"next","count":3}""", "room-panel-next-three", "room-panel-next-three-later"),
    After("""{"k":"after"}""", "room-panel-after-this", "room-panel-after-this-later"),
    Whole("""{"k":"whole"}""", "room-panel-whole-show"),
}

/** One room ask, as `room::RoomAsk` reads it. */
sealed class RoomAsk(val json: String) {
    data object Read : RoomAsk("\"read\"")
    class Start(here: Boolean, name: String? = null) : RoomAsk("""{"start":{"here":$here${named(name)}}}""")
    class Join(code: String, name: String? = null) : RoomAsk("""{"join":{"code":${text(code)}${named(name)}}}""")
    class Name(name: String) : RoomAsk("""{"name":{"name":${text(name)}}}""")
    data object Leave : RoomAsk("\"leave\"")
    data object Detach : RoomAsk("\"detach\"")
    data object Resync : RoomAsk("\"resync\"")
    class Control(host: Boolean) : RoomAsk("""{"control":{"host":$host}}""")
    class Offset(by: Double) : RoomAsk("""{"offset":{"by":$by}}""")
    class OffsetTo(to: Double) : RoomAsk("""{"offset":{"to":$to}}""")
    class Fetch(more: RoomMore = RoomMore.This) : RoomAsk("""{"fetch":{"more":${more.json}}}""")
    class GetMore(more: RoomMore) : RoomAsk("""{"more":{"more":${more.json}}}""")
    class Gate(wait: Boolean) : RoomAsk("""{"gate":{"wait":$wait}}""")
    class Kick(member: Int) : RoomAsk("""{"kick":{"member":$member}}""")
}

private fun text(s: String) = JsonPrimitive(s).toString()

private fun named(name: String?) = if (name == null) "" else ",\"name\":${text(name)}" // i18n: none
