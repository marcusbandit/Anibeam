package com.marcusrosado.anibeam

import android.app.Application
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.SingletonImageLoader
import coil3.memory.MemoryCache
import coil3.request.crossfade
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.NativeCore
import com.marcusrosado.anibeam.core.Words
import java.util.Locale

class App : Application(), SingletonImageLoader.Factory {
    /** Opens as the process starts, beside the first frame and not before it. */
    lateinit var core: Core
        private set

    override fun onCreate() {
        super.onCreate()
        Words.speak(Locale.getDefault().toLanguageTag())
        core = NativeCore(filesDir.path)
    }

    // Posters are files in the core's own cache, so a second disk cache would only copy them
    override fun newImageLoader(context: PlatformContext) = ImageLoader.Builder(context)
        .memoryCache { MemoryCache.Builder().maxSizePercent(context, 0.2).build() }
        .diskCache(null)
        .crossfade(false)
        .build()
}
