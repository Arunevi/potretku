plugins {
    alias(libs.plugins.android.app)
    alias(libs.plugins.compose)
}

val abis = providers.gradleProperty("abi").getOrElse("arm64-v8a").split(",")
val inti = layout.buildDirectory.dir("inti").get().asFile

// Alamat daftar versi terbaru. Uji emulator menggantinya dengan server di komputer.
val sumber = providers.gradleProperty("sumber").getOrElse("https://github.com/Arunevi/potretku/releases/latest/download/terbaru.json")
val key: String? = System.getenv("POTRETKU_KEYSTORE")

android {
    namespace = "site.potretku.app"
    compileSdk = 37
    defaultConfig {
        applicationId = "site.potretku.app"
        minSdk = 30
        targetSdk = 36
        versionName = "0.1.1"
        providers.gradleProperty("versi").orNull?.let { versionName = it }
        // Dihitung dari nama versi, jadi selalu naik. Rumusnya sama dengan alat/buat_daftar_versi.py.
        versionCode = versionName!!.split(".").fold(0) { n, s -> n * 100 + s.toInt() }
        buildConfigField("String", "SUMBER", "\"$sumber\"")
        manifestPlaceholders["tanpaEnkripsi"] = sumber.startsWith("http:")
        ndk { abiFilters += abis }
    }
    buildFeatures.buildConfig = true
    // Kunci hanya ada di GitHub Secrets. Tanpa itu, hasilnya ditandatangani kunci uji.
    signingConfigs {
        if (key != null) create("tetap") {
            storeFile = file(key)
            storeType = "PKCS12"
            storePassword = System.getenv("POTRETKU_KEY_PASSWORD")
            keyAlias = "potretku"
            keyPassword = System.getenv("POTRETKU_KEY_PASSWORD")
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "aturan-r8.pro")
            signingConfig = signingConfigs.findByName("tetap") ?: signingConfigs.getByName("debug")
        }
    }
    sourceSets.getByName("main") {
        jniLibs.directories.add("$inti/jniLibs")
        kotlin.directories.add("$inti/kotlin")
    }
    androidResources { localeFilters += "in" }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    packaging.resources.excludes += "/META-INF/{AL2.0,LGPL2.1,*.kotlin_module}"
}

/** Cargo sendiri yang tahu apa yang perlu dibangun ulang, jadi tugas ini selalu jalan. */
val bangunInti = tasks.register<Exec>("bangunInti") {
    commandLine(listOf("bash", "${rootDir.parent}/alat/bangun_inti.sh", inti.path) + abis)
}
tasks.named("preBuild") { dependsOn(bangunInti) }

dependencies {
    implementation(project(":ui"))
    implementation(libs.activity)
    implementation(libs.lifecycle)
    implementation(libs.media3)
    implementation(libs.profile)
    implementation(libs.jna) { artifact { type = "aar" } }
}
