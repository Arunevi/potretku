package site.potretku.app

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.os.Build
import android.os.SystemClock
import android.util.Log
import androidx.compose.runtime.mutableStateOf
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import site.potretku.ui.NewVersion
import site.potretku.ui.UpdateStep
import site.potretku.ui.Updater

private const val TAG = "PotretkuBaru"
private const val RESULT = "site.potretku.app.HASIL_PASANG"
private const val EVERY_MS = 6 * 3_600_000L

/** Alasan yang bisa dibaca pengguna. */
private class Refused(message: String) : Exception(message)

/**
 * Mengambil versi baru dari halaman rilis. Yang dikirim hanya permintaan berkas biasa, tanpa data apa pun dari HP.
 * File baru dipasang hanya kalau utuh menurut SHA-256 dan ditandatangani kunci yang sama dengan aplikasi ini.
 */
class AndroidUpdater(
    private val context: Context,
    private val scope: CoroutineScope,
    private val setting: (String) -> String?,
    private val putSetting: (String, String) -> Unit,
    private val open: (Intent) -> Boolean,
) : Updater {
    private class Release(val code: Long, val url: String, val sha256: String, val size: Long, val version: NewVersion)

    override val found = mutableStateOf<NewVersion?>(null)
    override val step = mutableStateOf<UpdateStep>(UpdateStep.Idle)
    override val quiet = mutableStateOf(false)

    private val pm = context.packageManager
    private val mine = pm.getPackageInfo(context.packageName, PackageManager.GET_SIGNING_CERTIFICATES)
    private val folder = File(context.cacheDir, "pembaruan")
    private var release: Release? = null
    private var checkedAt = 0L

    /** Sebagian HP Xiaomi menolak pemasangan langsung. Setelah gagal sekali, pakai layar pemasang Android biasa. */
    private var viaScreen = false

    private val busy get() = step.value.let { it is UpdateStep.Checking || it is UpdateStep.Downloading || it is UpdateStep.Installing }

    override fun asksPermission() = !pm.canRequestPackageInstalls()

    override fun check() = check(true)

    /** Dipanggil setiap aplikasi tampil. Tidak mengganggu kalau HP sedang tanpa internet. */
    fun checkQuietly() {
        if (checkedAt == 0L || SystemClock.elapsedRealtime() - checkedAt > EVERY_MS) check(false)
    }

    private fun check(asked: Boolean) {
        if (busy) return
        if (asked) step.value = UpdateStep.Checking
        scope.launch {
            // Foto didahulukan daripada pengecekan saat aplikasi baru dibuka.
            if (!asked) delay(2500)
            if (!asked && busy) return@launch
            val r = try {
                withContext(Dispatchers.IO) { fetch() }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.i(TAG, "Cek versi gagal: $e")
                if (asked) step.value = UpdateStep.Failed("Belum bisa mengecek. Periksa internetmu, lalu ketuk lagi.")
                return@launch
            }
            checkedAt = SystemClock.elapsedRealtime()
            // Pemasangan bisa saja dimulai selagi pengecekan ini berjalan.
            if (step.value is UpdateStep.Downloading || step.value is UpdateStep.Installing) return@launch
            release = r.takeIf { it.code > mine.longVersionCode }
            found.value = release?.version
            quiet.value = release != null && setting("lewati_versi") == release?.version?.name
            if (asked) step.value = if (release == null) UpdateStep.Latest else UpdateStep.Idle
            Log.i(TAG, "Terpasang ${mine.versionName}, terbaru ${r.version.name}")
            if (release == null) withContext(Dispatchers.IO) { folder.deleteRecursively() }
        }
    }

    override fun later() {
        val v = found.value ?: return
        quiet.value = true
        putSetting("lewati_versi", v.name)
    }

    override fun install() {
        val r = release ?: return
        if (busy) return
        step.value = UpdateStep.Downloading(0f)
        scope.launch {
            try {
                val apk = withContext(Dispatchers.IO) { download(r).also(::inspect) }
                step.value = UpdateStep.Installing
                if (viaScreen) screen(apk) else withContext(Dispatchers.IO) { direct(apk) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.w(TAG, "Pembaruan gagal", e)
                step.value = UpdateStep.Failed(
                    when (e) {
                        is Refused -> e.message!!
                        is IOException -> "Unduhan terputus. Ketuk Perbarui untuk melanjutkan."
                        else -> "Belum berhasil dipasang. Ketuk Perbarui untuk mencoba lagi."
                    },
                )
                if (e !is Refused && e !is IOException) viaScreen = true
            }
        }
    }

    // --- Mengunduh ---

    private fun connect(url: String): HttpURLConnection {
        if (!url.startsWith("https://") && !BuildConfig.SUMBER.startsWith("http://")) throw Refused("Alamat unduhannya tidak aman, jadi tidak dibuka.")
        return (URL(url).openConnection() as HttpURLConnection).apply {
            connectTimeout = 15_000
            readTimeout = 20_000
            setRequestProperty("User-Agent", "Potretku")
            setRequestProperty("Accept-Encoding", "identity")
        }
    }

    private fun fetch(): Release {
        val c = connect(BuildConfig.SUMBER)
        try {
            c.useCaches = false
            if (c.responseCode != 200) throw IOException("Kode ${c.responseCode}")
            val a = JSONObject(c.inputStream.use { it.readBytes() }.decodeToString()).getJSONObject("android")
            val news = a.getJSONArray("baru")
            val size = a.getLong("ukuran")
            return Release(a.getLong("kode"), a.getString("url"), a.getString("sha256"), size, NewVersion(a.getString("versi"), size, List(news.length()) { news.getString(it) }))
        } finally {
            c.disconnect()
        }
    }

    /** Unduhan yang terputus dilanjutkan dari tempatnya berhenti. */
    private fun download(r: Release): File {
        val apk = File(folder, "Potretku-${r.code}.apk")
        val part = File(folder, "${apk.name}.sebagian")
        if (apk.exists() && sha256(apk).equals(r.sha256, true)) return apk
        folder.mkdirs()
        folder.listFiles()?.forEach { if (it != part) it.delete() }
        if (part.length() > r.size) part.delete()
        if (part.length() < r.size) {
            val c = connect(r.url)
            try {
                val from = part.length()
                if (from > 0) c.setRequestProperty("Range", "bytes=$from-")
                val code = c.responseCode
                if (code != 200 && code != 206) throw IOException("Kode $code")
                var done = if (code == 206) from else 0
                var told = -1L
                FileOutputStream(part, code == 206).use { out ->
                    c.inputStream.use { input ->
                        val buffer = ByteArray(64 * 1024)
                        while (true) {
                            val n = input.read(buffer)
                            if (n < 0) break
                            out.write(buffer, 0, n)
                            done += n
                            if (done > r.size) break
                            val percent = done * 100 / r.size
                            if (percent != told) {
                                told = percent
                                scope.launch { if (step.value is UpdateStep.Downloading) step.value = UpdateStep.Downloading(percent / 100f) }
                            }
                        }
                    }
                }
            } finally {
                c.disconnect()
            }
        }
        if (part.length() < r.size) throw IOException("Baru ${part.length()} dari ${r.size} byte")
        if (part.length() != r.size || !sha256(part).equals(r.sha256, true)) {
            part.delete()
            throw Refused("File yang diunduh rusak dan sudah dibuang. Ketuk Perbarui untuk mengunduh ulang.")
        }
        if (!part.renameTo(apk)) throw IOException("Tidak bisa menyimpan unduhan")
        return apk
    }

    private fun sha256(f: File): String {
        val d = MessageDigest.getInstance("SHA-256")
        f.inputStream().use { i ->
            val buffer = ByteArray(64 * 1024)
            while (true) {
                val n = i.read(buffer)
                if (n < 0) break
                d.update(buffer, 0, n)
            }
        }
        return d.digest().joinToString("") { "%02x".format(it) }
    }

    /** Android juga menolak kunci yang berbeda, tapi lebih baik ketahuan sebelum pengguna diminta memasang. */
    private fun inspect(apk: File) {
        val new = pm.getPackageArchiveInfo(apk.path, PackageManager.GET_SIGNING_CERTIFICATES)
        val ours = new != null && new.packageName == mine.packageName && new.longVersionCode > mine.longVersionCode && signers(new).isNotEmpty() && signers(new) == signers(mine)
        if (ours) return
        apk.delete()
        throw Refused("File ini bukan Potretku yang asli, jadi tidak dipasang dan sudah dibuang.")
    }

    private fun signers(p: PackageInfo) = p.signingInfo?.apkContentsSigners.orEmpty().toSet()

    // --- Memasang ---

    /** Tanpa pertanyaan mulai Android 12, setelah izin memasang diberikan. Aplikasi ini ditutup Android saat selesai. */
    private fun direct(apk: File) {
        val installer = pm.packageInstaller
        for (old in installer.mySessions) runCatching { installer.abandonSession(old.sessionId) }
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
            setAppPackageName(context.packageName)
            setSize(apk.length())
            if (Build.VERSION.SDK_INT >= 31) setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        }
        val id = installer.createSession(params)
        try {
            installer.openSession(id).use { s ->
                s.openWrite("potretku", 0, apk.length()).use { out ->
                    apk.inputStream().use { it.copyTo(out) }
                    s.fsync(out)
                }
                listen(id, apk)
                val answer = Intent(RESULT).setPackage(context.packageName)
                val mutable = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
                s.commit(PendingIntent.getBroadcast(context, id, answer, PendingIntent.FLAG_UPDATE_CURRENT or mutable).intentSender)
            }
        } catch (e: Exception) {
            runCatching { installer.abandonSession(id) }
            // Kegagalan di sini bukan soal jaringan, jadi jangan disebut unduhan terputus.
            throw IllegalStateException(e)
        }
    }

    private fun listen(session: Int, apk: File) {
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(c: Context, i: Intent) {
                if (i.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1) != session) return
                val status = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
                Log.i(TAG, "Pemasangan: $status ${i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}")
                if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                    @Suppress("DEPRECATION") val ask = i.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
                    if (ask == null || !open(ask)) step.value = UpdateStep.Failed("Buka Potretku, lalu ketuk Perbarui sekali lagi.")
                    return
                }
                context.unregisterReceiver(this)
                if (status == PackageInstaller.STATUS_SUCCESS) return
                viaScreen = true
                when (status) {
                    PackageInstaller.STATUS_FAILURE_ABORTED -> step.value = UpdateStep.Failed("Belum dipasang. Ketuk Perbarui kalau sudah siap.")
                    PackageInstaller.STATUS_FAILURE_STORAGE -> step.value = UpdateStep.Failed("Penyimpanan HP penuh. Kosongkan sedikit, lalu ketuk Perbarui.")
                    else -> screen(apk)
                }
            }
        }
        ContextCompat.registerReceiver(context, receiver, IntentFilter(RESULT), ContextCompat.RECEIVER_NOT_EXPORTED)
    }

    /** Layar pemasang Android biasa. Tidak mengabari hasilnya, jadi tombolnya langsung bisa dipakai lagi. */
    private fun screen(apk: File) {
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.berkas", apk)
        val i = Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        step.value = if (open(i)) UpdateStep.Idle else UpdateStep.Failed("Buka Potretku, lalu ketuk Perbarui sekali lagi.")
    }
}
