package com.marcusrosado.anibeam.player

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import java.util.concurrent.atomic.AtomicLong

/** The controls hide this long after the last touch. */
private const val CHROME_FOR = 2_500L

/**
 * The player page's model: the episode asked for opens with it and closes with it, whichever
 * way the page goes. What plays and every rule about it is the Rust player's; this keeps only
 * whether the controls show.
 */
class PlayerModel(private val playback: Playback, file: Long) : ViewModel() {
    val shown: StateFlow<Shown> = playback.shown
    val at: StateFlow<At> = playback.at

    var chrome by mutableStateOf(true)
        private set

    private var hiding: Job? = null

    /** This page's own number, so a page that went closes nothing of the one after it. */
    private val page = pages.incrementAndGet()

    init {
        // The player itself goes on with the same episode when it already plays it
        playback.ask(Do.Open(file, page))
        show()
    }

    fun ask(what: Do) {
        playback.ask(if (what is Do.Open) Do.Open(what.file, page) else what)
        show()
    }

    /** A tap on the picture: the controls go, or come for a while. */
    fun tap() {
        if (chrome) {
            hiding?.cancel()
            chrome = false
        } else {
            show()
        }
    }

    fun show() {
        chrome = true
        hiding?.cancel()
        hiding = viewModelScope.launch {
            delay(CHROME_FOR)
            chrome = false
        }
    }

    override fun onCleared() = playback.ask(Do.Close(page))

    private companion object {
        val pages = AtomicLong()
    }
}
