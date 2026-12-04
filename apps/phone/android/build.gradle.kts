// Packages the app: the Java and Compose code, the resources and the native libraries
// scripts/build.sh compiled. Run it through that script, which sets every ANIBEAM_* value.
plugins {
    id("com.android.application") version "9.1.1"
    id("org.jetbrains.kotlin.plugin.compose") version "2.3.21"
}

fun env(name: String): String? = System.getenv(name)?.takeIf { it.isNotEmpty() }

// Outputs go with the rest of the phone's build folder, out of the sources.
layout.buildDirectory = file("../build/gradle")

android {
    namespace = "com.marcusrosado.anibeam"
    compileSdk = 37

    defaultConfig {
        applicationId = "com.marcusrosado.anibeam"
        minSdk = 26
        targetSdk = 36
        versionCode = env("ANIBEAM_VERSION_CODE")?.toInt() ?: 1
        versionName = env("ANIBEAM_PHONE_VERSION") ?: "0"
    }

    sourceSets["main"].apply {
        manifest.srcFile("AndroidManifest.xml")
        java.directories.apply { clear(); add("java") }
        // Control over adb, which the Play flavor leaves out, as its app crate does.
        if (env("ANIBEAM_FLAVOR") != "play") java.directories.add("sideload")
        kotlin.directories.apply { clear(); add("kotlin") }
        res.directories.apply { clear(); add("res") }
        env("ANIBEAM_LIBS")?.let { jniLibs.directories.apply { clear(); add(it) } }
    }

    signingConfigs.create("anibeam") {
        storeFile = env("ANIBEAM_KEYSTORE")?.let(::file)
        storePassword = env("ANIBEAM_KEYSTORE_PASS")
        keyPassword = env("ANIBEAM_KEYSTORE_PASS")
        keyAlias = env("ANIBEAM_KEY_ALIAS")
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = false
            signingConfig = signingConfigs["anibeam"]
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard.pro")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
    packaging.jniLibs {
        // Stored on 16 KB pages, so the loader maps them straight out of the APK.
        useLegacyPackaging = false
        keepDebugSymbols += "**/*.so"
    }
    lint.checkReleaseBuilds = false
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
}
