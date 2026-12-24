package com.marcusrosado.anibeam.player

import androidx.compose.runtime.Immutable
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonPrimitive

/**
 * The cast and the device sheet, as the Rust player sends them (`rust/src/player/cast.rs`):
 * the device that plays the episode and what it is doing, and while the sheet is open the
 * devices found so far. Every rule of casting is the Rust player's.
 */
@Immutable
@Serializable
data class CastShown(
    val device: String = "",
    val line: String = "",
    val looking: Boolean = false,
    val devices: List<CastDevice> = emptyList(),
)

/** One Chromecast or TV in the sheet; [kind] is its model or the word for a TV. */
@Immutable
@Serializable
data class CastDevice(val id: String, val name: String, val kind: String, val on: Boolean = false)

/** The cast playing now, or null while the episode plays here. */
val Shown.casting: CastShown? get() = cast?.takeIf { it.device.isNotEmpty() }

/** The sheet opened: the network is looked around, and what turns up shows in [Shown.cast]. */
data object CastFind : Do("""{"cast":"look"}""")

/** The sheet closed. */
data object CastDone : Do("""{"cast":"done"}""")

/** The phone takes the episode back where the TV was. */
data object CastStop : Do("""{"cast":"stop"}""")

/** Casts the episode to the device found with [device], from where it is. */
class CastTo(device: String) : Do("""{"cast":{"to":{"device":${JsonPrimitive(device)}}}}""")
