package com.marcusrosado.anibeam.downloads

import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * What downloads keep in `phone.json`, the small file the Slint app kept beside the core, so
 * an update finds the person's choices. A write changes only its own keys and keeps every
 * other, whoever wrote them.
 */
class Prefs(private val file: File) {
    /** Downloads wait for Wi-Fi. On until the person says otherwise. */
    val wifiOnly: Boolean get() = read()["wifi_only"]?.bool ?: true

    /** The most the library on this phone may take, in bytes, when the person set a cap. */
    val limit: Long?
        get() {
            val held = read()
            if (held["limit_on"]?.bool != true) return null
            val gb = held["limit_gb"]?.jsonPrimitive?.doubleOrNull ?: return null
            return (gb * 1e9).toLong()
        }

    /**
     * Where Get sends: [PHONE], a computer's id, or empty for the first computer that takes
     * downloads. Whether it goes to a computer at all is `download_to_desk`, the switch the
     * Slint app and Settings share; `download_to` only names which computer. A phone that never
     * chose sends to a computer first.
     */
    val sendTo: String
        get() {
            val held = read()
            if (held["download_to_desk"]?.bool == false) return PHONE
            return (held["download_to"] as? JsonPrimitive)?.content?.takeIf { it != PHONE }.orEmpty()
        }

    fun setWifiOnly(on: Boolean) = write("wifi_only", JsonPrimitive(on))

    fun setSendTo(to: String) {
        write("download_to_desk", JsonPrimitive(to != PHONE))
        if (to != PHONE) write("download_to", JsonPrimitive(to))
    }

    private val JsonElement.bool get() = (this as? JsonPrimitive)?.booleanOrNull

    @Synchronized
    private fun read(): JsonObject = runCatching { Json.parseToJsonElement(file.readText()).jsonObject }
        .getOrDefault(JsonObject(emptyMap()))

    @Synchronized
    private fun write(key: String, value: JsonElement) {
        val next = JsonObject(read() + (key to value))
        // Written beside and renamed over, so a phone that dies mid-write keeps the old file
        val part = File(file.parentFile, file.name + ".part")
        part.writeText(next.toString())
        part.renameTo(file)
    }

    companion object {
        const val PHONE = "phone" // i18n: none
    }
}
