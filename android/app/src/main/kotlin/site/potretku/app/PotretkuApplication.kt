package site.potretku.app

import android.app.Application

class PotretkuApplication : Application() {
    /** Hidup selama aplikasinya hidup, jadi memutar layar tidak memuat ulang apa pun. */
    val backend by lazy { AndroidBackend(this) }

    override fun onCreate() {
        super.onCreate()
        backend.people.plan()
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (level >= TRIM_MEMORY_BACKGROUND) backend.images.trim()
    }
}
