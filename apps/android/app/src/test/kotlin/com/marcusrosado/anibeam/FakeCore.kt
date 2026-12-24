package com.marcusrosado.anibeam

import com.marcusrosado.anibeam.core.Answer
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Said
import kotlinx.coroutines.flow.MutableSharedFlow

/**
 * A core that answers from [views], by the ask's name; a contract call goes by its body's own
 * name. What is not in it is refused, so a test hears of an ask it did not expect.
 */
class FakeCore(private val views: Map<String, String>) : Core {
    override val says = MutableSharedFlow<Said>(extraBufferCapacity = 8)

    /** Every ask, in order. */
    val asked = mutableListOf<String>()

    override suspend fun ask(name: String, body: ByteArray): Answer {
        val text = body.decodeToString()
        synchronized(asked) { asked += "$name $text" }
        val call = if (name == "call") Regex("[A-Za-z]+").find(text)?.value ?: name else name
        return Answer((views[call] ?: throw CoreException("no answer for $call")).encodeToByteArray())
    }
}
