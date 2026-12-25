package site.potretku.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import android.provider.MediaStore
import android.util.Log
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import site.potretku.ui.SyncRules
import site.potretku.ui.SyncStatus

private const val TAG = "PotretkuSync"

/** Ada foto baru di HP. Dua nomor bergantian, supaya yang baru sudah terpasang sebelum yang lama selesai. */
private const val NEW = 1
private const val NEW_TOO = 5

/** Beberapa kali sehari, juga setelah HP dinyalakan ulang. */
private const val PATROL = 2

/** Kirim begitu jaringannya cocok. */
internal const val SOON = 3

/** Nama pekerjaan di daftar yang sedang memakai pengirim. */
internal fun workName(id: Int) = "kerja $id"

/** Kiriman besar yang dimulai pengguna, dengan notifikasi kemajuan. */
private const val LARGE = 4

private const val CHANNEL = "kiriman"
private const val ATTENTION = "perhatian"

/** Titipan ke penjadwal Android, supaya kiriman tetap jalan tanpa Potretku dibuka. */
object SyncJobs {
    private fun Context.jobs() = getSystemService(JobScheduler::class.java)
    private fun Context.job(id: Int) = JobInfo.Builder(id, ComponentName(this, SyncJob::class.java))

    private fun Context.schedule(info: JobInfo) {
        val ok = runCatching { jobs().schedule(info) == JobScheduler.RESULT_SUCCESS }.onFailure { Log.w(TAG, "Pekerjaan ${info.id} ditolak", it) }.getOrDefault(false)
        Log.i(TAG, "Pekerjaan ${info.id} dijadwalkan: $ok")
    }

    fun arm(c: Context) {
        val waiting = c.jobs().allPendingJobs.map { it.id }
        if (NEW !in waiting && NEW_TOO !in waiting) watch(c, NEW)
        if (PATROL !in waiting) c.schedule(c.job(PATROL).setPeriodic(6 * 3_600_000L).setPersisted(true).build())
    }

    fun disarm(c: Context) {
        for (id in listOf(NEW, NEW_TOO, PATROL)) c.jobs().cancel(id)
    }

    fun stop(c: Context) {
        for (id in listOf(SOON, LARGE)) c.jobs().cancel(id)
    }

    /** Hanya berlaku sekali, jadi dipasang lagi setiap kali terpicu. */
    fun watch(c: Context, id: Int) = c.schedule(
        c.job(id).apply {
            for (u in listOf(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, MediaStore.Video.Media.EXTERNAL_CONTENT_URI)) {
                addTriggerContentUri(JobInfo.TriggerContentUri(u, JobInfo.TriggerContentUri.FLAG_NOTIFY_FOR_DESCENDANTS))
            }
            // Beberapa foto beruntun dikirim sekali jalan.
            setTriggerContentUpdateDelay(5_000)
            setTriggerContentMaxDelay(60_000)
        }.build(),
    )

    /** Tailscale tercatat sebagai VPN, dan bawaan Android melewatkan jaringan seperti itu. */
    private fun network(wifi: Boolean) = NetworkRequest.Builder()
        .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
        .removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
        .apply { if (wifi) addTransportType(NetworkCapabilities.TRANSPORT_WIFI) }
        .build()

    fun soon(c: Context, r: SyncRules) = c.schedule(
        c.job(SOON).setRequiredNetwork(network(r.wifi)).setRequiresCharging(r.charging).setBackoffCriteria(60_000, JobInfo.BACKOFF_POLICY_EXPONENTIAL).build(),
    )

    fun large(c: Context, r: SyncRules, bytes: Long) {
        // Di bawah Android 14 belum ada transfer milik pengguna. Sisanya dilanjutkan pekerjaan biasa.
        if (Build.VERSION.SDK_INT < 34 || c.jobs().allPendingJobs.any { it.id == LARGE }) return
        c.schedule(c.job(LARGE).setUserInitiated(true).setRequiredNetwork(network(r.wifi)).setEstimatedNetworkBytes(JobInfo.NETWORK_BYTES_UNKNOWN.toLong(), bytes).build())
    }

    fun channels(c: Context) = c.getSystemService(NotificationManager::class.java).createNotificationChannels(
        listOf(
            NotificationChannel(CHANNEL, "Kiriman ke NAS", NotificationManager.IMPORTANCE_LOW),
            NotificationChannel(ATTENTION, "Sync perlu perhatian", NotificationManager.IMPORTANCE_DEFAULT),
        ),
    )

    fun note(c: Context, channel: String, title: String, text: String): Notification.Builder = Notification.Builder(c, channel)
        .setSmallIcon(R.drawable.ikon_kirim)
        .setContentTitle(title)
        .setContentText(text)
        .setContentIntent(PendingIntent.getActivity(c, 0, Intent(c, MainActivity::class.java).putExtra(MainActivity.OPEN_SYNC, true), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
}

class SyncJob : JobService() {
    private val scope = CoroutineScope(Dispatchers.Main.immediate)
    private val works = HashMap<Int, Job>()
    private val syncer get() = (application as PotretkuApplication).backend.syncer

    override fun onStartJob(p: JobParameters): Boolean {
        Log.i(TAG, "Pekerjaan ${p.jobId} mulai")
        SyncJobs.channels(this)
        if (p.jobId == LARGE && Build.VERSION.SDK_INT >= 34) show(p)
        works[p.jobId] = scope.launch {
            when (p.jobId) {
                NEW, NEW_TOO -> {
                    SyncJobs.watch(this@SyncJob, if (p.jobId == NEW) NEW_TOO else NEW)
                    SyncJobs.soon(this@SyncJob, syncer.rules.value)
                    jobFinished(p, false)
                }
                PATROL -> {
                    val warning = syncer.patrol()
                    if (warning != null) {
                        val n = SyncJobs.note(this@SyncJob, ATTENTION, "Foto menunggu dikirim ke NAS", warning).setAutoCancel(true).build()
                        getSystemService(NotificationManager::class.java).notify(PATROL, n)
                    }
                    jobFinished(p, false)
                }
                else -> {
                    val watch = if (p.jobId == LARGE && Build.VERSION.SDK_INT >= 34) launch {
                        while (isActive) {
                            delay(1000)
                            show(p)
                        }
                    } else null
                    val more = syncer.work(workName(p.jobId))
                    watch?.cancel()
                    Log.i(TAG, "Pekerjaan ${p.jobId} selesai, masih ada: $more")
                    if (p.jobId == LARGE && more) SyncJobs.soon(this@SyncJob, syncer.rules.value)
                    jobFinished(p, p.jobId == SOON && more)
                }
            }
            works.remove(p.jobId)
        }
        return true
    }

    /** Potongan yang sudah sampai tidak hilang, jadi kirimannya cukup dijadwalkan lagi. */
    override fun onStopJob(p: JobParameters): Boolean {
        Log.i(TAG, "Pekerjaan ${p.jobId} dihentikan Android")
        works.remove(p.jobId)?.cancel()
        if (p.jobId == LARGE && Build.VERSION.SDK_INT >= 31 && p.stopReason == JobParameters.STOP_REASON_USER) syncer.pause()
        return p.jobId == SOON || p.jobId == PATROL
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    private fun show(p: JobParameters) {
        if (Build.VERSION.SDK_INT < 34) return
        val v = syncer.view.value
        val n = SyncJobs.note(this, CHANNEL, if (v.status == SyncStatus.Sending) "Mengirim foto ke NAS" else "Menunggu NAS", "Tersisa ${v.queued} foto")
            .setProgress(1000, (v.part * 1000).toInt(), false).setOnlyAlertOnce(true).setOngoing(true).build()
        runCatching { setNotification(p, LARGE, n, JOB_END_NOTIFICATION_POLICY_REMOVE) }
    }
}
