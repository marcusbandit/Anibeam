package com.marcusrosado.anibeam.core

import androidx.compose.runtime.Immutable
import kotlinx.serialization.Serializable

/** A series as a tile draws it (`rust/src/views/card.rs`). */
@Immutable
@Serializable
data class Card(
    val id: Long,
    val title: String,
    val poster: String? = null,
    /** One state code an episode, from the first: the desktop's, coloured by `Cubes`. */
    val cubes: String = "",
    val film: Boolean = false,
    val watched: Int? = null,
    val total: Int? = null,
    val have: Long = 0,
    val score: Double? = null,
    val mine: Double? = null,
    val list: String? = null,
    val next: Next? = null,
    val here: Boolean = false,
    val on: List<String> = emptyList(),
) {
    @Immutable
    @Serializable
    data class Next(val episode: Int, val at: Long, val guess: Boolean = false)
}
