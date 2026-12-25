package site.potretku.app

import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.BitmapFactory
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.BatteryManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.provider.MediaStore
import android.provider.Settings
import android.util.Log
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.graphics.asImageBitmap
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import site.potretku.core.PhotoIndex
import site.potretku.core.SyncEnd
import site.potretku.core.SyncEntry
import site.potretku.core.SyncException
import site.potretku.core.SyncHost
import site.potretku.core.SyncProgress
import site.potretku.core.SyncState
import site.potretku.core.SyncStep
import site.potretku.ui.Access
import site.potretku.ui.NasDeviceInfo
import site.potretku.ui.NasDrop
import site.potretku.ui.NasTrashInfo
import site.potretku.ui.NasView
import site.potretku.ui.PairOffer
import site.potretku.ui.SyncEntryInfo
import site.potretku.ui.SyncFolderInfo
import site.potretku.ui.SyncNow
import site.potretku.ui.SyncRules
import site.potretku.ui.SyncStatus
import site.potretku.ui.SyncView
import site.potretku.ui.Syncer

private const val TAG = "PotretkuSync"
private const val AUTO = "sync.auto"
private const val WIFI = "sync.wifi"
private const val CHARGING = "sync.dicas"
private const val VIDEOS = "sync.video"
private const val PAUSED = "sync.jeda"
private const val ONCE = "sync.sekali"
private const val KEPT = "sync.baterai"
private const val WARNED = "sync.diingatkan"

/** Kiriman sebesar ini dititipkan ke Android sebagai transfer milik pengguna, supaya tidak berhenti saat Potretku ditutup. */
private const val LARGE = 60_000_000L

/**
 * Menentukan kapan antrean di inti Rust boleh jalan, dan menyampaikan keadaannya ke layar.
 * Semua keadaannya hanya diubah di utas utama.
 */
class AndroidSyncer(
    private val context: Context,
    private val library: PhotoIndex,
    private val scope: CoroutineScope,
    private val files: NasFiles,
    private val images: AndroidImages,
    private val access: () -> Access,
    private val location: () -> Boolean,
    private val scanned: () -> Boolean,
    private val rescan: suspend () -> Unit,
    private val changed: () -> Unit,
) : Syncer {
    override val view = mutableStateOf(SyncView())
    override val rules = mutableStateOf(
        SyncRules(library.setting(AUTO) != "0", library.setting(WIFI) != "0", library.setting(CHARGING) == "1", library.setting(VIDEOS) != "0"),
    )
    override val offer = mutableStateOf<PairOffer?>(null)
    override val showPage = mutableStateOf(false)
    override val restricted = mutableStateOf(false)
    override val hasAutostart = listOf("xiaomi", "redmi", "poco").any { it.equals(Build.MANUFACTURER, true) || it.equals(Build.BRAND, true) }

    override val showsNas = mutableStateOf(library.nasShown())

    var activity: MainActivity? = null
        private set

    private var state = SyncState(false, false, "", "", 0, 0, 0, 0, 0, 0, 0)
    private var paused = library.setting(PAUSED) == "1"

    /** Kiriman yang diminta langsung tetap jalan walau kirim otomatis mati. */
    private var once = library.setting(ONCE) == "1"
    private var wifi = false
    private var plugged = false

    /** Siapa yang sedang membutuhkan kiriman: layar yang terbuka, atau pekerjaan latar. */
    private val holders = HashSet<String>()

    /** Dibaca inti Rust dari utas lain di tengah kiriman. */
    @Volatile private var halted = true
    private var job: Job? = null
    private var again = false
    private var wantCheck = false
    private var checking = false
    private var running = false
    private var now: SyncNow? = null
    private var last: SyncEnd? = null
    private val wake = Channel<Unit>(Channel.CONFLATED)
    private val stale = AtomicBoolean(false)
    private var handedOver = false

    /** Isi NAS berubah selama kiriman, tapi belum sempat disampaikan ke layar. */
    @Volatile private var moved = false
    private var pulling: Job? = null
    private var pulled = 0L

    init {
        context.getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            // Lewat Tailscale pun, jaringan di bawahnya tetap tercatat di sini.
            override fun onCapabilitiesChanged(n: Network, c: NetworkCapabilities) {
                val on = c.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) || c.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)
                if (on != wifi) {
                    wifi = on
                    conditionsChanged()
                }
            }

            override fun onAvailable(n: Network) = conditionsChanged()

            override fun onLost(n: Network) {
                wifi = false
                conditionsChanged()
            }
        }, Handler(Looper.getMainLooper()))
        val power = object : BroadcastReceiver() {
            override fun onReceive(c: Context, i: Intent) {
                plugged = i.action == Intent.ACTION_POWER_CONNECTED
                conditionsChanged()
            }
        }
        context.registerReceiver(power, IntentFilter(Intent.ACTION_POWER_CONNECTED).apply { addAction(Intent.ACTION_POWER_DISCONNECTED) })
        plugged = (context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0) != 0
        scope.launch {
            refresh()
            // Baru diketahui apakah HP ini sudah dipasangkan. Pekerjaan latar bisa hilang, misalnya setelah aplikasinya dihentikan paksa.
            arm()
            kick()
        }
    }

    private suspend fun <T> io(block: suspend () -> T): T = withContext(Dispatchers.IO) { block() }

    private fun save(key: String, on: Boolean) {
        scope.launch { io { library.setSetting(key, if (on) "1" else "0") } }
    }

    // --- Kapan boleh jalan ---

    private fun blocked(): SyncStatus? = when {
        !state.paired -> SyncStatus.Off
        !state.started -> SyncStatus.Ready
        paused -> SyncStatus.Paused
        access() == Access.None -> SyncStatus.NoAccess
        !location() -> SyncStatus.NoLocation
        rules.value.wifi && !wifi -> SyncStatus.NoWifi
        rules.value.charging && !plugged -> SyncStatus.NoPower
        else -> null
    }

    private fun mayRun() = holders.isNotEmpty() && blocked() == null && (rules.value.auto || once || wantCheck)

    /** Dipanggil setiap ada yang berubah: jaringan, daya, izin, atau aturan. */
    fun conditionsChanged() {
        halted = holders.isEmpty() || blocked() != null
        publish()
        if (mayRun()) kick()
    }

    /** Memulai kiriman kalau boleh, atau membangunkan yang sedang menunggu NAS. */
    fun kick() {
        halted = holders.isEmpty() || blocked() != null
        again = true
        wake.trySend(Unit)
        if (job?.isActive != true) job = scope.launch { loop() }
    }

    private suspend fun loop() {
        var wait = 10_000L
        var misses = 0
        val before = state.safe
        while (again) {
            again = false
            refresh()
            if (!mayRun()) break
            checking = wantCheck
            wantCheck = false
            running = true
            publish()
            val end = io { runCatching { library.syncRun(Host(), checking) }.onFailure { Log.w(TAG, "Kiriman gagal", it) }.getOrNull() }
            running = false
            now = null
            last = end
            Log.i(TAG, "Kiriman berhenti: $end")
            when (end) {
                SyncEnd.DONE -> {
                    if (once) {
                        once = false
                        save(ONCE, false)
                    }
                    pulled = now()
                    images.again()
                    if (!again) offerThumbs()
                }
                // Berhenti di tengah pencocokan berarti belum selesai dicocokkan.
                SyncEnd.STOPPED -> {
                    wantCheck = wantCheck || checking
                    again = again || mayRun()
                }
                SyncEnd.OFFLINE, SyncEnd.NAS_BUSY, SyncEnd.BUSY -> {
                    wantCheck = wantCheck || checking
                    refresh()
                    // Tanpa layar terbuka, Android yang menjadwalkan percobaan berikutnya.
                    if (activity == null && ++misses >= 2) break
                    while (wake.tryReceive().isSuccess) Unit
                    withTimeoutOrNull(wait) { wake.receive() }
                    // Beberapa tanda jaringan datang berurutan, cukup dicoba sekali.
                    delay(700)
                    wait = minOf(wait * 2, 120_000)
                    again = holders.isNotEmpty()
                }
                else -> Unit
            }
            if (end != SyncEnd.OFFLINE && end != SyncEnd.NAS_BUSY && end != SyncEnd.BUSY) {
                wait = 10_000
                misses = 0
            }
        }
        checking = false
        refresh()
        if (state.safe != before || moved) {
            moved = false
            changed()
        }
        // Kiriman tidak boleh jalan sekarang, tapi foto di NAS tetap boleh dilihat.
        if (activity != null && !mayRun()) look()
    }

    /** Memperbarui daftar foto NAS tanpa mengirim apa pun. */
    private fun look(force: Boolean = false) {
        if (!state.paired || pulling?.isActive == true || !force && now() - pulled < 120) return
        pulling = scope.launch {
            val got = io { runCatching { library.nasPull() } }.onFailure { Log.i(TAG, "Daftar foto NAS belum terbaca: ${it.javaClass.simpleName}") }
            if (got.isFailure) return@launch
            pulled = now()
            images.again()
            if (got.getOrDefault(false)) changed()
        }
    }

    /**
     * Gambar kecil foto yang sudah aman di NAS, supaya perangkat lain tidak perlu mengunduh file aslinya.
     * Dicicil: sedikit setiap kali, dan sampai habis selagi HP diisi daya.
     */
    private suspend fun offerThumbs() {
        var done = 0
        val skip = HashSet<Long>()
        while (!halted && !again && (plugged || done < 24)) {
            val batch = io { library.nasThumbsWanted((8 + skip.size).toUInt()) }.filterKeys { it !in skip }
            if (batch.isEmpty()) break
            for ((id, sha) in batch) {
                if (halted || again) return
                try {
                    io { images.offer(id, sha) }
                } catch (e: SyncException) {
                    return
                } catch (e: Exception) {
                    // Filenya tidak bisa dibuka. Yang lain tetap dikerjakan.
                    Log.w(TAG, "Gambar kecil tidak jadi: ${e.javaClass.simpleName}")
                }
                skip += id
                done++
            }
        }
        if (done > 0) Log.i(TAG, "$done gambar kecil dikirim ke NAS")
    }

    /** Membaca lagi jumlah antrean dari indeks. */
    suspend fun refresh() {
        state = io { library.syncState() }
        halted = holders.isEmpty() || blocked() != null
        publish()
    }

    private fun publish() {
        val s = state
        val stuck = when (last) {
            SyncEnd.OFFLINE -> SyncStatus.NasAway
            SyncEnd.NAS_BUSY -> SyncStatus.NasBusy
            SyncEnd.NAS_FULL -> SyncStatus.NasFull
            SyncEnd.NAS_READ_ONLY -> SyncStatus.NasReadOnly
            SyncEnd.UNPAIRED -> SyncStatus.Unpaired
            SyncEnd.VERSION -> SyncStatus.Version
            else -> null
        }
        val block = blocked()
        val status = when {
            block == SyncStatus.Off || block == SyncStatus.Ready || block == SyncStatus.Paused || block == SyncStatus.NoAccess || block == SyncStatus.NoLocation -> block
            stuck == SyncStatus.Unpaired || stuck == SyncStatus.Version -> stuck
            s.queued > 0 && block != null -> block
            running && s.queued > 0 && now != null -> SyncStatus.Sending
            stuck != null && (s.queued > 0 || wantCheck) -> stuck
            running && s.queued > 0 -> SyncStatus.Sending
            running && checking -> SyncStatus.Checking
            // Sebentar lagi jalan, jadi jangan sempat terbaca sebagai macet.
            s.queued > s.troubled && mayRun() && job?.isActive == true -> SyncStatus.Sending
            s.queued > 0 -> SyncStatus.Waiting
            !scanned() -> SyncStatus.Looking
            else -> SyncStatus.Done
        }
        val v = SyncView(status, s.nas, s.address, s.total.toInt(), s.safe.toInt(), s.queued.toInt(), s.queuedBytes, s.troubled.toInt(), s.lastDone, now.takeIf { status == SyncStatus.Sending }, access() == Access.Partial)
        if (v != view.value) view.value = v
        if (status == SyncStatus.Sending && !handedOver && activity != null && now?.step == SENDING && (s.queuedBytes > LARGE || once)) {
            handedOver = true
            SyncJobs.large(context, rules.value, s.queuedBytes)
        }
    }

    /** Dipanggil inti Rust dari utas kiriman. */
    private inner class Host : SyncHost {
        private var bumped = 0L

        override fun `open`(mediaId: Long, video: Boolean): Int = runCatching {
            // Tanpa ini Android menghapus lokasi, dan video HDR diubah dulu ke bentuk lain.
            val uri = MediaStore.setRequireOriginal(MediaScanner.uri(mediaId, video))
            val r = context.contentResolver
            if (video && Build.VERSION.SDK_INT >= 31) {
                val options = Bundle().apply { putBoolean(MediaStore.EXTRA_ACCEPT_ORIGINAL_MEDIA_FORMAT, true) }
                r.openTypedAssetFileDescriptor(uri, "video/*", options)!!.parcelFileDescriptor.detachFd()
            } else {
                r.openFileDescriptor(uri, "r")!!.detachFd()
            }
        }.onFailure { Log.w(TAG, "File tidak bisa dibuka: ${it.javaClass.simpleName}") }.getOrDefault(-1)

        override fun stop() = halted

        override fun progress(now: SyncProgress) {
            val n = SyncNow(now.photoId, now.name, now.step.label(), if (now.size == 0uL) 0f else (now.done.toDouble() / now.size.toDouble()).toFloat(), now.speed.toLong())
            scope.launch {
                if (!running) return@launch
                this@AndroidSyncer.now = n
                publish()
            }
        }

        override fun changed() {
            moved = true
            // Ribuan foto kecil bisa selesai dalam semenit. Menghitung ulang antreannya tidak perlu setiap kali.
            if (stale.compareAndSet(false, true)) scope.launch {
                delay(400)
                stale.set(false)
                refresh()
                val t = System.nanoTime()
                if (activity != null && t - bumped > 4_000_000_000L) {
                    bumped = t
                    moved = false
                    this@AndroidSyncer.changed()
                }
            }
        }
    }

    private fun SyncStep.label() = when (this) {
        SyncStep.HASHING -> "Menghitung SHA-256"
        SyncStep.ASKING -> "Menanyakan ke NAS"
        SyncStep.SENDING -> SENDING
        SyncStep.VERIFYING -> "Memeriksa hasil di NAS"
    }

    // --- Layar dan pekerjaan latar ---

    fun attach(a: MainActivity) {
        activity = a
        holders += SCREEN
        handedOver = false
        checkBattery()
        conditionsChanged()
        if (!mayRun()) look()
    }

    fun detach(a: MainActivity) {
        if (activity !== a) return
        activity = null
        holders -= SCREEN
        val unfinished = state.queued > state.troubled && mayAsk()
        conditionsChanged()
        // Yang sudah berjalan di latar belakang tidak dijadwalkan ulang, karena Android menghentikannya dulu.
        if (unfinished && workName(SOON) !in holders) SyncJobs.soon(context, rules.value)
    }

    /** Boleh menjadwalkan kiriman di latar belakang. */
    private fun mayAsk() = state.started && !paused && (rules.value.auto || once) && last != SyncEnd.UNPAIRED && last != SyncEnd.VERSION

    /** Memastikan Android membangunkan Potretku saat ada foto baru. */
    private fun arm() = if (state.started && rules.value.auto && !paused) SyncJobs.arm(context) else SyncJobs.disarm(context)

    /** Dijalankan pekerjaan latar sampai antreannya habis. Benar kalau perlu dicoba lagi nanti. */
    suspend fun work(who: String): Boolean {
        holders += who
        try {
            rescan()
            refresh()
            kick()
            job?.join()
        } finally {
            holders -= who
            halted = holders.isEmpty() || blocked() != null
        }
        return mayAsk() && state.queued > state.troubled && last != SyncEnd.NAS_FULL && last != SyncEnd.NAS_READ_ONLY
    }

    /** Pemeriksaan berkala. Kalimatnya untuk notifikasi kalau sudah lama tidak ada yang terkirim. */
    suspend fun patrol(): String? {
        rescan()
        refresh()
        arm()
        if (!mayAsk()) return null
        if (state.queued > state.troubled) SyncJobs.soon(context, rules.value)
        val days = (now() - state.lastDone) / 86_400
        if (state.queued == 0L || state.lastDone == 0L || days < 1) return null
        // Diingatkan paling banyak sekali sehari, walau diperiksa beberapa kali.
        val today = (now() / 86_400).toString()
        if (io { library.setting(WARNED) } == today) return null
        io { library.setSetting(WARNED, today) }
        return "${state.queued} foto belum dikirim ke NAS sejak $days hari lalu."
    }

    fun openLink(uri: Uri?) {
        if (uri?.scheme != "potretku" || uri.host != "pasang") return
        val address = uri.getQueryParameter("alamat")?.take(200) ?: return
        val code = uri.getQueryParameter("kode")?.take(20) ?: return
        if (address.startsWith("https://") || address.startsWith("http://")) offer.value = PairOffer(address, code)
    }

    // --- Syncer ---

    override suspend fun pair(address: String, code: String): String? {
        val name = Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME) ?: Build.MODEL
        try {
            io { library.syncPair(address.trim(), code.trim(), name) }
        } catch (e: SyncException.Shown) {
            return e.text
        } catch (e: Exception) {
            Log.w(TAG, "Gagal memasangkan", e)
            return "Belum berhasil. Coba sekali lagi."
        }
        last = null
        paused = false
        save(PAUSED, false)
        offer.value = null
        refresh()
        changed()
        look(true)
        return null
    }

    override fun dropOffer() {
        offer.value = null
    }

    override fun unpair() {
        paused = true
        halted = true
        wake.trySend(Unit)
        SyncJobs.stop(context)
        scope.launch {
            job?.join()
            io { library.syncUnpair() }
            paused = false
            save(PAUSED, false)
            last = null
            refresh()
            arm()
            changed()
        }
    }

    override fun start() {
        paused = false
        once = true
        last = null
        activity?.askNotifications()
        scope.launch {
            io {
                library.setSetting(PAUSED, "0")
                library.setSetting(ONCE, "1")
                library.syncStart()
            }
            refresh()
            arm()
            changed()
            kick()
        }
    }

    override fun pause() {
        paused = true
        save(PAUSED, true)
        conditionsChanged()
        arm()
        SyncJobs.stop(context)
    }

    override fun check() {
        wantCheck = true
        kick()
    }

    override fun setRules(r: SyncRules) {
        val old = rules.value
        rules.value = r
        scope.launch {
            io {
                library.setSetting(AUTO, if (r.auto) "1" else "0")
                library.setSetting(WIFI, if (r.wifi) "1" else "0")
                library.setSetting(CHARGING, if (r.charging) "1" else "0")
                library.setSetting(VIDEOS, if (r.videos) "1" else "0")
            }
            refresh()
            arm()
            if (r.videos != old.videos) changed()
            conditionsChanged()
        }
    }

    override suspend fun folders() = io { library.syncFolders().map { SyncFolderInfo(it.bucketId, it.name, it.count.toInt(), it.cover, it.on) } }

    override suspend fun setFolder(id: Long, on: Boolean) {
        io { library.setSyncFolder(id, on) }
        refresh()
        changed()
        if (mayRun()) kick()
    }

    private fun SyncEntry.ui() = SyncEntryInfo(photoId, name, path, at, problem)

    override suspend fun queue() = io { library.syncQueue(9u) }
    override suspend fun history() = io { library.syncHistory(8u).map { it.ui() } }
    override suspend fun troubled() = io { library.syncTroubled(5u).map { it.ui() } }
    // --- Foto yang hanya ada di NAS ---

    override fun setShowsNas(on: Boolean) {
        showsNas.value = on
        scope.launch {
            io { library.setNasShown(on) }
            changed()
            if (on) look(true)
        }
    }

    override suspend fun onlyOnNas(ids: List<Long>) = io { library.nasOnly(ids) }

    override suspend fun fetch(ids: List<Long>): String? = io {
        for (id in ids) {
            val media = library.fileRef(id)?.mediaId?.takeIf { it < 0 } ?: continue
            asked { files.local(media) }.exceptionOrNull()?.let { return@io said(it) }
        }
        null
    }

    private fun said(e: Throwable) = (e as? SyncException.Shown)?.text ?: if (e is SyncException) "NAS tidak terjangkau. Coba lagi nanti." else "Belum berhasil. Coba sekali lagi."

    override suspend fun dropFromNas(ids: List<Long>): NasDrop = io {
        val keys = ids.mapNotNull { id -> library.fileRef(id)?.mediaId?.takeIf { it < 0 }?.let { library.nasRef(it) }?.sha }
        asked { library.nasTrash(ids) }.fold({ NasDrop(it.done.toInt(), keys, it.kept.firstOrNull()) }, { NasDrop(0, keys, said(it)) })
    }.also { if (it.done > 0) changed() }

    override suspend fun nasTrash(): List<NasTrashInfo>? = asked { library.nasTrashed() }.getOrNull()?.map { NasTrashInfo(it.sha, it.name, it.size, it.at, it.until) }

    override suspend fun nasTrashThumb(key: String) = asked {
        library.nasTrashedThumb(key)?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }?.asImageBitmap()
    }.getOrNull()

    override suspend fun restoreOnNas(keys: List<String>): String? {
        val r = asked { library.nasRestore(keys) }
        changed()
        return r.fold({ it.kept.firstOrNull() }, ::said)
    }

    override suspend fun safeCount(ids: List<Long>) = io { library.syncSafeCount(ids).toInt() }

    private suspend fun <T> asked(block: () -> T): Result<T> = io { runCatching(block) }

    override suspend fun nas() = asked { library.nasInfo() }.getOrNull()?.let {
        NasView(it.name, it.version, it.free.toLong(), it.total.toLong(), it.reserve.toLong(), it.layout, it.known.toInt(), it.files.toInt())
    }

    override suspend fun devices() = asked { library.nasDevices() }.getOrNull()?.map { NasDeviceInfo(it.id, it.name, it.computer, it.seen, it.`this`) }
    override suspend fun removeDevice(id: Long): String? = asked { library.nasRemoveDevice(id) }.exceptionOrNull()?.let { (it as? SyncException.Shown)?.text ?: "Belum berhasil" }
    override suspend fun newCode() = asked { library.nasNewCode() }.getOrNull()?.let { PairOffer(state.address, it.code) }

    // --- Batas baterai ---

    private fun checkBattery() {
        val free = context.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(context.packageName)
        restricted.value = !free && library.setting(KEPT) != "1"
    }

    override fun hideBattery() {
        restricted.value = false
        save(KEPT, true)
    }

    override fun openBattery() = show(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null)))

    override fun openAutostart() {
        val i = Intent().setComponent(ComponentName("com.miui.securitycenter", "com.miui.permcenter.autostart.AutoStartManagementActivity"))
        if (runCatching { activity!!.startActivity(i) }.isFailure) openBattery()
    }

    private fun show(i: Intent) {
        runCatching { activity?.startActivity(i) }
    }

    override fun now() = System.currentTimeMillis() / 1000

    companion object {
        private const val SCREEN = "layar"
        private const val SENDING = "Mengirim per potongan"
    }
}
