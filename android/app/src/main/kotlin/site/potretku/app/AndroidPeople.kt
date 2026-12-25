package site.potretku.app

import android.Manifest
import android.app.job.JobInfo
import android.app.job.JobScheduler
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.BatteryManager
import android.os.Build
import android.os.PowerManager
import android.util.Log
import android.util.LruCache
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.asImageBitmap
import java.io.File
import java.nio.ByteBuffer
import java.util.concurrent.Executors
import kotlin.math.min
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import site.potretku.core.FaceBox
import site.potretku.core.FaceFinder
import site.potretku.core.FaceRow
import site.potretku.core.PendingFace
import site.potretku.core.PeopleUndo
import site.potretku.core.Person
import site.potretku.core.PhotoIndex
import site.potretku.ui.Access
import site.potretku.ui.FaceRef
import site.potretku.ui.FaceStatus
import site.potretku.ui.PeopleBackend
import site.potretku.ui.PersonInfo
import site.potretku.ui.PhotoFace
import site.potretku.ui.Thumb
import site.potretku.ui.Undo
import site.potretku.ui.portraitPart

private const val TAG = "Potretku"

/** Sisi terpanjang foto saat dicari wajahnya. Lebih besar dari ini tidak menambah wajah yang ketemu. */
private const val SIDE = 1600
private const val JOB = 41

/** Kenapa pemindaian berjalan. Yang di bawah boleh menggantikan yang di atas. */
enum class Why(val limit: Int, val threads: Int) {
    /** Sedikit foto terbaru selagi aplikasinya dibuka, tanpa mengganggu yang lain. */
    Open(40, 1),

    /** HP sedang diisi daya. */
    Charging(Int.MAX_VALUE, 3),

    /** Diminta lewat Pindai sekarang. */
    Hand(Int.MAX_VALUE, 3),
}

/**
 * Orang dan wajah di HP. Mencari wajah dikerjakan inti Rust, di sini hanya membuka foto dan mengatur kapan:
 * sedikit saat aplikasi dibuka, sisanya saat HP diisi daya atau saat diminta.
 */
class AndroidPeople(
    private val context: Context,
    private val library: PhotoIndex,
    private val images: AndroidImages,
    private val scope: CoroutineScope,
    private val access: () -> Access,
    private val changed: () -> Unit,
    private val askNotifications: () -> Unit,
) : PeopleBackend {
    override val status = mutableStateOf(FaceStatus())
    override val enabled = mutableStateOf(library.setting("wajah") != "0")

    private val pool = Executors.newFixedThreadPool(3) { r -> Thread(r, "wajah").apply { isDaemon = true } }.asCoroutineDispatcher()
    private val power = context.getSystemService(PowerManager::class.java)
    private val grouping = Mutex()
    private var work: Job? = null
    private var why = Why.Open
    private var tidying: Job? = null

    private suspend fun <T> io(block: () -> T): T = withContext(Dispatchers.IO) { block() }

    // --- Kapan memindai ---

    override fun enable(on: Boolean) {
        enabled.value = on
        scope.launch { io { library.setSetting("wajah", if (on) "1" else "0") } }
        plan()
        if (on) glance() else stop()
    }

    /** Menitipkan pemindaian ke Android, dijalankan saat HP diisi daya, juga setelah HP dinyalakan ulang. */
    fun plan() {
        val jobs = context.getSystemService(JobScheduler::class.java)
        if (!enabled.value) return jobs.cancel(JOB)
        if (jobs.getPendingJob(JOB) != null) return
        jobs.schedule(
            JobInfo.Builder(JOB, ComponentName(context, FaceJob::class.java)).setRequiresCharging(true).setRequiresBatteryNotLow(true).setPersisted(true).setPeriodic(6 * 3_600_000L).build(),
        )
    }

    /** Tersambung ke listrik. `isCharging` tidak dipakai karena bisa salah saat pengisian dibatasi atau sudah penuh. */
    private fun charging() = (context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0) != 0

    /** Dipanggil saat aplikasi terbuka dan sudah senggang. */
    fun glance() {
        if (work?.isActive != true) start(if (charging()) Why.Charging else Why.Open)
    }

    /** Aplikasi ditinggal. Yang diminta sendiri dan yang dijalankan Android tetap lanjut. */
    fun leave() {
        if (why == Why.Open) work?.cancel()
    }

    override fun scanNow() {
        if (Build.VERSION.SDK_INT >= 33 && context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) askNotifications()
        // Lewat layanan latar depan supaya tidak dihentikan saat aplikasinya ditutup.
        val ok = runCatching { context.startForegroundService(Intent(context, FaceService::class.java)) }
        if (ok.isFailure) {
            Log.w(TAG, "Layanan pemindai ditolak Android", ok.exceptionOrNull())
            start(Why.Hand)
        }
    }

    override fun stop() {
        work?.cancel()
    }

    /** Memperbarui jumlah yang tersisa, misalnya setelah ada foto baru. */
    suspend fun refresh() {
        val p = io { library.faceProgress() }
        status.value = status.value.copy(left = p.left.toInt(), total = p.total.toInt())
    }

    /** Harus dipanggil dari utas utama. */
    fun start(reason: Why): Job? {
        if (!enabled.value || access() == Access.None) return null
        val old = work
        if (old?.isActive == true && why >= reason) return old
        why = reason
        return scope.launch {
            old?.cancelAndJoin()
            scan(reason)
        }.also { work = it }
    }

    // --- Memindai ---

    private suspend fun scan(reason: Why) {
        refresh()
        if (status.value.left == 0) return
        status.value = status.value.copy(running = true, byHand = reason == Why.Hand)
        val began = System.nanoTime()
        var done = 0
        var found = 0
        var fresh = 0
        try {
            withContext(pool) { FaceFinder() }.use { finder ->
                // Pemindaian terakhir berhenti mendadak. Kalau penyebabnya satu foto, jangan sampai terulang terus.
                val risky = io { library.setting(DOING) }.orEmpty().split(',').mapNotNull { it.toLongOrNull() }.toSet()
                while (done < reason.limit) {
                    cool(reason)
                    if (reason == Why.Charging && !charging()) break
                    var batch = io { library.pendingFaces(min(reason.limit - done, 24).toUInt()) }
                    if (batch.isEmpty()) break
                    batch.firstOrNull { it.id in risky }?.let { one ->
                        batch = listOf(one)
                        io { library.storeFaces(listOf(FaceRow(one.id, emptyList()))) }
                    }
                    io { library.setSetting(DOING, batch.joinToString(",") { it.id.toString() }) }
                    val rows = coroutineScope {
                        batch.chunked((batch.size + reason.threads - 1) / reason.threads).map { part -> async(pool) { part.map { look(finder, it, reason) } } }.awaitAll().flatten()
                    }
                    io {
                        library.storeFaces(rows)
                        library.setSetting(DOING, "")
                    }
                    done += rows.size
                    val n = rows.sumOf { it.faces.size }
                    found += n
                    fresh += n
                    refresh()
                    if (fresh >= 600) {
                        fresh = 0
                        group()
                    }
                }
            }
        } finally {
            withContext(NonCancellable) {
                if (fresh > 0) group()
                status.value = status.value.copy(running = false, byHand = false, hot = false)
                Log.i(TAG, "Wajah: $found di $done foto, ${(System.nanoTime() - began) / 1_000_000} ms, $reason")
            }
        }
    }

    /** Jeda selagi HP panas. */
    private suspend fun cool(reason: Why) {
        while (power.currentThermalStatus >= PowerManager.THERMAL_STATUS_SEVERE) {
            status.value = status.value.copy(hot = true)
            delay(20_000)
        }
        if (status.value.hot) status.value = status.value.copy(hot = false)
        delay(if (power.currentThermalStatus >= PowerManager.THERMAL_STATUS_MODERATE) 1500 else if (reason == Why.Open) 30 else 0)
    }

    private fun look(finder: FaceFinder, p: PendingFace, reason: Why): FaceRow {
        // Angka 10 ke atas dipindah Android ke inti prosesor yang kecil.
        android.os.Process.setThreadPriority(if (reason == Why.Open) 10 else 5)
        val faces = try {
            pixels(p.mediaId).let { (bytes, w, h) -> finder.find(bytes, w.toUInt(), h.toUInt()) }
        } catch (e: Throwable) {
            Log.w(TAG, "Foto ${p.mediaId} tidak bisa dicari wajahnya: $e")
            emptyList()
        }
        return FaceRow(p.id, faces)
    }

    private fun pixels(mediaId: Long): Triple<ByteArray, Int, Int> {
        var b = images.editable(MediaScanner.uri(mediaId, false), SIDE)
        if (b.config != Bitmap.Config.ARGB_8888) b = b.copy(Bitmap.Config.ARGB_8888, false).also { _ -> b.recycle() }
        val out = ByteArray(b.width * b.height * 4)
        check(b.rowBytes == b.width * 4)
        b.copyPixelsToBuffer(ByteBuffer.wrap(out))
        return Triple(out, b.width, b.height).also { b.recycle() }
    }

    private suspend fun group() {
        val t = System.nanoTime()
        val n = grouping.withLock { io { runCatching { library.regroup() }.onFailure { Log.w(TAG, "Pengelompokan wajah gagal", it) }.getOrDefault(0u) } }
        Log.i(TAG, "Kelompok wajah: $n mendapat tempat, ${(System.nanoTime() - t) / 1_000_000} ms")
        changed()
    }

    // --- Membaca ---

    private fun FaceBox.rect() = Rect(x, y, x + w, y + h)
    private fun Person.ui() = PersonInfo(id, uid, name, hidden, pinned, count.toInt(), FaceRef(photoId, area.rect()))

    override suspend fun people() = io { library.people().map { it.ui() } }
    override suspend fun person(id: Long) = io { library.person(id)?.ui() }
    override suspend fun seenWith(id: Long) = io { library.seenWith(id, 6u) }
    override suspend fun faces(photo: Long) = io { library.faces(photo).map { PhotoFace(it.id, it.area.rect(), it.personId, it.name) } }
    override suspend fun hints() = io { library.personHints(200u).map { it.a.ui() to it.b.ui() } }

    // --- Potret ---

    private val portraits = object : LruCache<FaceRef, Thumb>(24 shl 10) {
        override fun sizeOf(key: FaceRef, value: Thumb) = value.width * value.height * 4 / 1024 + 1
    }
    private val folder = File(context.cacheDir, "potret").also { it.mkdirs() }
    private val cutting = Dispatchers.IO.limitedParallelism(3)

    override fun peek(face: FaceRef): Thumb? = portraits.get(face)

    override suspend fun portrait(face: FaceRef): Thumb? = portraits.get(face) ?: withContext(cutting) {
        runCatching {
            val p = library.photo(face.photo) ?: return@runCatching null
            val r = library.fileRef(face.photo) ?: return@runCatching null
            val at = listOf(face.area.left, face.area.top, face.area.width, face.area.height).joinToString("-") { (it * 4096).toInt().toString() }
            val file = File(folder, "${face.photo}-${r.modified}-$at.jpg")
            val b = BitmapFactory.decodeFile(file.path) ?: images.cut(face.photo, portraitPart(face.area, p.width.toInt(), p.height.toInt()), 560)?.also { cut ->
                file.outputStream().use { cut.compress(Bitmap.CompressFormat.JPEG, 88, it) }
            }
            b?.let { Thumb((it.copy(Bitmap.Config.HARDWARE, false) ?: it).asImageBitmap()) }?.also { portraits.put(face, it) }
        }.onFailure { Log.w(TAG, "Potret gagal dipotong", it) }.getOrNull()
    }

    // --- Keputusan pengguna ---

    private suspend fun edit(run: () -> PeopleUndo): Undo {
        val undo = io(run)
        changed()
        tidy()
        return {
            io { library.undoPeople(undo) }
            changed()
            tidy()
        }
    }

    /** Wajah lain yang mirip ikut menyesuaikan dengan keputusan terakhir. */
    private fun tidy() {
        tidying?.cancel()
        tidying = scope.launch {
            delay(2500)
            withContext(NonCancellable) { group() }
        }
    }

    override suspend fun name(id: Long, name: String) = edit { library.namePerson(id, name) }
    override suspend fun hide(id: Long, on: Boolean) = edit { library.setPersonHidden(id, on) }
    override suspend fun pin(id: Long, on: Boolean) = edit { library.setPersonPinned(id, on) }
    override suspend fun cover(id: Long, photo: Long) = edit { library.setPersonCover(id, photo) }
    override suspend fun merge(from: List<Long>, to: Long) = edit { library.mergePeople(from, to) }
    override suspend fun keepApart(a: Long, b: Long) = edit { library.keepApart(a, b) }
    override suspend fun setFace(face: Long, person: Long?, name: String) = edit { library.setFacePerson(face, person, name) }
    override suspend fun dropFace(face: Long) = edit { library.dropFace(face) }

    override suspend fun reject(faces: List<Long>): Undo {
        val all = faces.map { f -> edit { library.rejectFace(f) } }
        return { all.asReversed().forEach { it() } }
    }

    override suspend fun drawFace(photo: Long, area: Rect, person: Long?, name: String): Undo {
        val box = FaceBox(area.left, area.top, area.width, area.height)
        // Kalau di situ memang terbaca wajah, sidiknya ikut dipakai mengenali foto lain.
        val found = withContext(pool) {
            runCatching {
                val r = library.fileRef(photo)!!
                val (bytes, w, h) = pixels(r.mediaId)
                FaceFinder().use { it.findIn(bytes, w.toUInt(), h.toUInt(), box) }
            }.getOrNull()
        }
        return edit { library.drawFace(photo, box, found, person, name) }
    }

    private companion object {
        /** Foto yang sedang dibuka, dicatat supaya ketahuan kalau aplikasinya mati di tengah jalan. */
        const val DOING = "wajah.sedang"
    }
}
