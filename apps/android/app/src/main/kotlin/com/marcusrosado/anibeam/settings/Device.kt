package com.marcusrosado.anibeam.settings

import android.app.LocaleManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.LocaleList
import android.provider.Settings
import androidx.core.app.NotificationManagerCompat
import com.marcusrosado.anibeam.BuildConfig
import com.marcusrosado.anibeam.core.json
import java.io.File
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject

/** What only the phone itself knows and changes: the icon, notifications, the app's language. */
internal object Device {
    /** The launcher icons, an alias over the activity each (`AndroidManifest.xml`), and their words. */
    val ICONS = listOf(
        "IconDefault" to "more-icon-default", // i18n: none
        "IconDark" to "more-icon-dark", // i18n: none
        "IconLine" to "more-icon-line", // i18n: none
    )

    private fun alias(context: Context, name: String) = ComponentName(context.packageName, "com.marcusrosado.anibeam.$name")

    fun icon(context: Context): String = ICONS.map { it.first }.firstOrNull { name ->
        val state = context.packageManager.getComponentEnabledSetting(alias(context, name))
        state == PackageManager.COMPONENT_ENABLED_STATE_ENABLED ||
            state == PackageManager.COMPONENT_ENABLED_STATE_DEFAULT && name == ICONS[0].first
    } ?: ICONS[0].first

    /** The picked icon on and the others off, the one on first so the launcher never has none. */
    fun pickIcon(context: Context, name: String) {
        val pm = context.packageManager
        pm.setComponentEnabledSetting(alias(context, name), PackageManager.COMPONENT_ENABLED_STATE_ENABLED, PackageManager.DONT_KILL_APP)
        ICONS.map { it.first }.filter { it != name }.forEach {
            pm.setComponentEnabledSetting(alias(context, it), PackageManager.COMPONENT_ENABLED_STATE_DISABLED, PackageManager.DONT_KILL_APP)
        }
    }

    fun notificationsOn(context: Context) = NotificationManagerCompat.from(context).areNotificationsEnabled()

    /** Android's own page for this app's notifications. */
    fun notificationSettings(context: Context) = Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
        .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    /** Android 13 and later keep a language per app, which its own settings page also changes. */
    val perAppLanguage get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU

    /** The app's own language as Android keeps it, as a catalog code, or empty for the phone's. */
    fun appLanguage(context: Context, codes: List<String>): String {
        if (!perAppLanguage) return ""
        val tag = context.getSystemService(LocaleManager::class.java)?.applicationLocales?.get(0)?.toLanguageTag() ?: return ""
        return codes.firstOrNull { it.equals(tag, ignoreCase = true) }
            ?: codes.firstOrNull { it.substringBefore('-').equals(tag.substringBefore('-'), ignoreCase = true) }
            ?: ""
    }

    /**
     * Hands a language picked in the Slint app to Android once, from Android 13, so its page
     * and the app's picker agree from then on. A language already set there stays. The pick
     * leaves the file only once Android holds a language. Returns the language it handed over,
     * or empty. A failure leaves everything as it was, for the next start to try again.
     */
    fun adoptOldPick(context: Context, files: File): String {
        if (!perAppLanguage) return ""
        return runCatching {
            val pick = oldPick(files)
            if (pick.isEmpty()) return ""
            val locales = context.getSystemService(LocaleManager::class.java) ?: return ""
            val handed = if (locales.applicationLocales.isEmpty) {
                locales.applicationLocales = LocaleList.forLanguageTags(pick)
                pick
            } else {
                ""
            }
            clearOldPick(files)
            handed
        }.getOrDefault("")
    }

    /** The pick in `language.json`, or empty for none. */
    fun oldPick(files: File): String = runCatching {
        (json.parseToJsonElement(File(files, "language.json").readText()).jsonObject["pick"] as? JsonPrimitive)?.contentOrNull
    }.getOrNull().orEmpty()

    /** Empties the pick in `language.json` and keeps the rest; false if the file stays as it was. */
    fun clearOldPick(files: File): Boolean {
        val file = File(files, "language.json")
        val kept = runCatching { json.parseToJsonElement(file.readText()).jsonObject }.getOrNull() ?: return false
        val tmp = File(files, "language.json.tmp")
        return runCatching {
            tmp.writeText(JsonObject(kept + ("pick" to JsonPrimitive(""))).toString())
            tmp.renameTo(file)
        }.getOrDefault(false).also { if (!it) tmp.delete() }
    }

    /** Sets the app's language with Android, which brings the activity back in it. */
    fun setAppLanguage(context: Context, code: String) {
        if (!perAppLanguage) return
        context.getSystemService(LocaleManager::class.java)?.applicationLocales =
            if (code.isEmpty()) LocaleList.getEmptyLocaleList() else LocaleList.forLanguageTags(code)
    }

    /** Only an APK from a release train asks GitHub for its updates; a Play build and a local one never do. */
    val asksForUpdates get() = BuildConfig.ASKS_FOR_UPDATES

    const val PRIVACY = "https://anibeam.app/privacy/" // i18n: none
    const val CHANGELOG = "https://github.com/marcusbandit/Anibeam/releases" // i18n: none
}
