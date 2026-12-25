package site.potretku.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.app.job.JobParameters
import android.app.job.JobService
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.drawable.Icon
import android.os.IBinder
import android.os.PowerManager
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import site.potretku.ui.Fmt
import site.potretku.ui.scanText

/** Dijalankan Android saat HP diisi daya. Kalau dihentikan sebelum selesai, dilanjutkan lagi nanti. */
class FaceJob : JobService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private var work: Job? = null

    override fun onStartJob(p: JobParameters): Boolean {
        val backend = (application as PotretkuApplication).backend
        scope.launch {
            // Foto yang diambil sejak aplikasinya terakhir dibuka ikut dipindai.
            backend.rescan()
            work = backend.people.start(Why.Charging)
            work?.join()
            jobFinished(p, false)
        }
        return true
    }

    override fun onStopJob(p: JobParameters): Boolean {
        scope.cancel()
        work?.cancel()
        return true
    }
}

/** Pemindaian yang diminta sendiri, dengan pemberitahuan supaya tidak dihentikan saat aplikasinya ditutup. */
class FaceService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private val people get() = (application as PotretkuApplication).backend.people
    private var awake: PowerManager.WakeLock? = null

    override fun onBind(i: Intent?): IBinder? = null

    override fun onStartCommand(i: Intent?, flags: Int, id: Int): Int {
        if (i?.action == STOP) {
            people.stop()
            return START_NOT_STICKY
        }
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(NotificationChannel(CHANNEL, "Pemindaian wajah", NotificationManager.IMPORTANCE_LOW))
        startForeground(ID, note(), ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
        if (awake != null) return START_NOT_STICKY
        // Tanpa ini prosesornya tidur begitu layar mati.
        awake = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "potretku:wajah").apply { acquire(6 * 3_600_000L) }
        val work = people.start(Why.Hand)
        scope.launch {
            while (work?.isActive == true) {
                manager.notify(ID, note())
                delay(1500)
            }
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
        }
        return START_NOT_STICKY
    }

    private fun note(): Notification {
        val s = people.status.value
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val stop = PendingIntent.getService(this, 1, Intent(this, FaceService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, CHANNEL).setSmallIcon(R.drawable.ikon_mono).setContentTitle("Mengenali wajah di fotomu")
            .setContentText(if (s.hot) scanText(s) else "Tersisa ${Fmt.number(s.left)} dari ${Fmt.number(s.total)} foto").setProgress(s.total, s.total - s.left, s.total == 0)
            .setContentIntent(open).setOngoing(true).setOnlyAlertOnce(true).setShowWhen(false)
            .addAction(Notification.Action.Builder(Icon.createWithResource(this, R.drawable.ikon_mono), "Hentikan", stop).build()).build()
    }

    /** Android 15 membatasi layanan seperti ini enam jam sehari. Sisanya dilanjutkan saat HP diisi daya. */
    override fun onTimeout(startId: Int, fgsType: Int) {
        people.stop()
        stopSelf()
    }

    override fun onDestroy() {
        scope.cancel()
        awake?.let { if (it.isHeld) it.release() }
        super.onDestroy()
    }

    private companion object {
        const val STOP = "site.potretku.app.HENTIKAN_PINDAI"
        const val CHANNEL = "wajah"
        const val ID = 41
    }
}
