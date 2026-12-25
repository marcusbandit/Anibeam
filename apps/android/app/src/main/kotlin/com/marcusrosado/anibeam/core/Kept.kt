package com.marcusrosado.anibeam.core

import java.io.File
import kotlin.concurrent.thread
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json

/**
 * One small choice the phone keeps in a file of its own, [name]: read once as the process
 * starts and written whole on each change. Until it is read [value] is null, and the splash
 * stays up those few milliseconds.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class Kept<T : Any>(private val name: String, private val kind: KSerializer<T>, private val first: T) {
    private val held = MutableStateFlow<T?>(null)
    val value: StateFlow<T?> = held.asStateFlow()

    private var file: File? = null
    private val writes = CoroutineScope(SupervisorJob() + Dispatchers.IO.limitedParallelism(1))
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    fun load(files: File) {
        val from = File(files, name).also { file = it }
        thread(name = name) {
            held.value = runCatching { json.decodeFromString(kind, from.readText()) }.getOrDefault(first)
        }
    }

    fun pick(change: (T) -> T) {
        val now = change(held.value ?: first)
        held.value = now
        val to = file ?: return
        writes.launch {
            runCatching {
                val tmp = File(to.path + ".tmp")
                tmp.writeText(json.encodeToString(kind, now))
                tmp.renameTo(to)
            }
        }
    }
}
