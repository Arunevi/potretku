package site.potretku.app

import android.app.Application

class PotretkuApplication : Application() {
    /** Hidup selama aplikasinya hidup, jadi memutar layar tidak memuat ulang apa pun. */
    val backend by lazy { AndroidBackend(this) }
}
