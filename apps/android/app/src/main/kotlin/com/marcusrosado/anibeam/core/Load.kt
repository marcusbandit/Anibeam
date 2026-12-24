package com.marcusrosado.anibeam.core

import androidx.compose.runtime.Immutable
import kotlinx.coroutines.flow.Flow

/** What a page has of its read: nothing yet, the answer, or why there is none. */
@Immutable
sealed interface Load<out T> {
    data object Waiting : Load<Nothing>
    @Immutable data class Ready<T>(val value: T) : Load<T>
    /** [next], [fix] and [detail] as [CoreException] has them, when the core said them. */
    @Immutable data class Failed(val message: String, val next: String = "", val fix: String = "", val detail: String = "") : Load<Nothing> {
        companion object {
            fun of(e: CoreException) = Failed(e.message, e.next, e.fix, e.detail)
        }
    }
}

/** [live] for a page: a read the core refused is one [Load.Failed], and the next change reads again. */
fun <T> Core.loads(of: Set<Long>? = null, read: suspend () -> T): Flow<Load<T>> = live(of) {
    try {
        Load.Ready(read())
    } catch (e: CoreException) {
        Load.Failed.of(e)
    }
}

val <T> Load<T>.ready: T? get() = (this as? Load.Ready<T>)?.value
