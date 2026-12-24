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

    init {
        val now = playback.shown.value
        // The same episode still playing, as after a trip through picture in picture
        if (now.file != file || now.error != null) playback.ask(Do.Open(file))
        show()
    }

    fun ask(what: Do) {
        playback.ask(what)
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

    override fun onCleared() = playback.ask(Do.Close)
}
