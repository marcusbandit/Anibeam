package com.marcusrosado.anibeam

import android.app.Application
import android.content.res.Configuration
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.SingletonImageLoader
import coil3.memory.MemoryCache
import coil3.request.crossfade
import com.marcusrosado.anibeam.cast.Casting
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.NativeCore
import com.marcusrosado.anibeam.core.Words
import com.marcusrosado.anibeam.downloads.Downloads
import com.marcusrosado.anibeam.onboarding.Intro
import com.marcusrosado.anibeam.schedule.ScheduleNotify
import com.marcusrosado.anibeam.settings.Device
import com.marcusrosado.anibeam.ui.shell.TabStore
import com.marcusrosado.anibeam.ui.theme.LookStore

class App : Application(), SingletonImageLoader.Factory {
    /** Opens as the process starts, beside the first frame and not before it. */
    lateinit var core: Core
        private set

    override fun onCreate() {
        super.onCreate()
        LookStore.load(filesDir)
        TabStore.load(filesDir)
        Intro.load(filesDir)
        // Once: a Slint pick becomes Android's app language, spoken now before Android calls back with it
        speak(Device.adoptOldPick(this, filesDir))
        core = NativeCore(filesDir.path)
        Downloads.start(this, core)
        ScheduleNotify.watch(this, core)
        // The link outlives any window, and the notification follows it
        Casting.of(core, this)
    }

    // The activity is made again for a new language, and the process is not
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        if (newConfig.locales[0].toLanguageTag() != spoken) speak()
    }

    private var spoken = ""

    private fun speak(handed: String = "") {
        spoken = resources.configuration.locales[0].toLanguageTag()
        // From Android 13 the language is Android's, which then calls back with the new one
        Words.speak(filesDir, handed.ifEmpty { spoken }, ownPick = !Device.perAppLanguage)
    }

    // Posters are files in the core's own cache, so a second disk cache would only copy them
    override fun newImageLoader(context: PlatformContext) = ImageLoader.Builder(context)
        .memoryCache { MemoryCache.Builder().maxSizePercent(context, 0.2).build() }
        .diskCache(null)
        .crossfade(false)
        .build()
}
