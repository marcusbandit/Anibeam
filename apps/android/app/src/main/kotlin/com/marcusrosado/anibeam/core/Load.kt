package com.marcusrosado.anibeam.core

import androidx.compose.runtime.Immutable
import kotlinx.coroutines.flow.Flow

/** What a page has of its read: nothing yet, the answer, or why there is none. */
@Immutable
sealed interface Load<out T> {
    data object Waiting : Load<Nothing>
    @Immutable data class Ready<T>(val value: T) : Load<T>
    @Immutable data class Failed(val message: String) : Load<Nothing>
}

/** [live] for a page: a read the core refused is one [Load.Failed], and the next change reads again. */
fun <T> Core.loads(of: Set<Long>? = null, read: suspend () -> T): Flow<Load<T>> = live(of) {
    try {
        Load.Ready(read())
    } catch (e: CoreException) {
        Load.Failed(e.message)
    }
}

val <T> Load<T>.ready: T? get() = (this as? Load.Ready<T>)?.value
