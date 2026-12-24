package com.marcusrosado.anibeam.core

import androidx.compose.runtime.Immutable
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.map

/** What a page has of its read: nothing yet, the answer, or why there is none. */
@Immutable
sealed interface Load<out T> {
    data object Waiting : Load<Nothing>
    @Immutable data class Ready<T>(val value: T) : Load<T>
    @Immutable data class Failed(val message: String) : Load<Nothing>
}

fun <T> Flow<T>.loads(): Flow<Load<T>> = map<T, Load<T>> { Load.Ready(it) }
    .catch { e -> if (e is CoreException) emit(Load.Failed(e.message)) else throw e }

val <T> Load<T>.ready: T? get() = (this as? Load.Ready<T>)?.value
