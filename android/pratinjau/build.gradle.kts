plugins {
    kotlin("jvm") version "2.0.21"
    kotlin("plugin.compose") version "2.0.21"
    application
}

// Versi terakhir Compose Multiplatform yang seluruhnya ada di Maven Central.
val compose = "1.5.12"

dependencies {
    listOf("ui:ui", "foundation:foundation", "animation:animation", "material3:material3", "runtime:runtime").forEach {
        implementation("org.jetbrains.compose.$it-desktop:$compose")
    }
    implementation("org.jetbrains.skiko:skiko-awt-runtime-linux-x64:0.7.85.4")
    testImplementation(kotlin("test"))
}

kotlin { jvmToolchain(21) }
sourceSets["main"].kotlin.srcDir("../ui/src/main/kotlin")
application { mainClass = "MainKt" }
tasks.test { useJUnitPlatform() }
