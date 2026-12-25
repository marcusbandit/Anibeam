plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.roborazzi)
}

// scripts/version.sh works both out of rust/Cargo.toml and what CI ships the build as.
val versionName_ = providers.gradleProperty("anibeam.versionName").getOrElse("0.0.0")
val versionCode_ = providers.gradleProperty("anibeam.versionCode").getOrElse("1").toInt()

android {
    namespace = "com.marcusrosado.anibeam"
    compileSdk { version = release(37) { minorApiLevel = 2 } }

    defaultConfig {
        applicationId = "com.marcusrosado.anibeam"
        minSdk = 26
        targetSdk = 36
        versionCode = versionCode_
        versionName = versionName_
        // The architectures the Rust half builds for, and the ones the Slint app shipped. A
        // library's 32-bit copies would otherwise let a phone the core cannot run on install it.
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
        // A release train's APK asks GitHub for its updates; a Play build and a local one never do
        val play = providers.gradleProperty("anibeam.play").orNull == "true"
        val trained = providers.gradleProperty("anibeam.versionCode").isPresent
        buildConfigField("boolean", "ASKS_FOR_UPDATES", (!play && trained && versionCode_ % 10_000 != 0).toString())
    }

    signingConfigs {
        // The project's key: the debug one of the box that hands builds out, or CI's.
        getByName("debug") {
            // CI passes a secret it does not have as an empty string: that means unset, and the
            // keystore is a debug one (password android, alias androiddebugkey)
            val env = { name: String -> providers.environmentVariable(name).orNull?.takeIf { it.isNotEmpty() } }
            env("ANIBEAM_KEYSTORE")?.let { storeFile = file(it) }
            env("ANIBEAM_KEYSTORE_PASS")?.let { storePassword = it; keyPassword = it }
            env("ANIBEAM_KEY_ALIAS")?.let { keyAlias = it }
        }
    }

    buildTypes {
        debug { signingConfig = signingConfigs.getByName("debug") }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            signingConfig = signingConfigs.getByName("debug")
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlin {
        compilerOptions {
            jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
            optIn.addAll(
                "androidx.compose.material3.ExperimentalMaterial3Api",
                "androidx.compose.material3.ExperimentalMaterial3ExpressiveApi",
                "androidx.compose.foundation.ExperimentalFoundationApi",
                "androidx.compose.foundation.layout.ExperimentalLayoutApi",
            )
        }
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    packaging {
        // Mapped straight out of the APK, so nothing is unpacked at install
        jniLibs { useLegacyPackaging = false }
        resources { excludes += setOf("META-INF/*.version", "META-INF/LICENSE*", "DebugProbesKt.bin") }
    }
    testOptions {
        unitTests {
            isIncludeAndroidResources = true
            all {
                it.systemProperty("robolectric.graphicsMode", "NATIVE")
                it.systemProperty("robolectric.pixelCopyRenderMode", "hardware")
                it.systemProperty("anibeam.i18n", rootDir.resolve("../../i18n").absolutePath)
                it.maxHeapSize = "1500m"
            }
        }
    }
}

roborazzi { outputDir.set(rootProject.layout.projectDirectory.dir("captures/screens")) }

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.androidx.core)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.splash)
    implementation(libs.androidx.window)
    implementation(libs.androidx.profileinstaller)
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.compose.animation)
    implementation(libs.compose.material3)
    implementation(libs.lifecycle.viewmodel.compose)
    implementation(libs.lifecycle.runtime.compose)
    implementation(libs.lifecycle.nav3)
    implementation(libs.nav3.runtime)
    implementation(libs.nav3.ui)
    implementation(libs.coroutines.android)
    implementation(libs.serialization.json)
    implementation(libs.coil.compose)
    implementation(libs.glance.appwidget)

    testImplementation(platform(libs.compose.bom))
    testImplementation(libs.junit)
    testImplementation(libs.robolectric)
    testImplementation(libs.roborazzi)
    testImplementation(libs.roborazzi.compose)
    testImplementation(libs.compose.ui.test)
    debugImplementation(libs.compose.ui.test.manifest)
}
