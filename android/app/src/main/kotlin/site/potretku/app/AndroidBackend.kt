package site.potretku.app

import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.database.ContentObserver
import android.graphics.Bitmap
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import android.util.Log
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import java.io.File
import java.io.FileInputStream
import java.time.LocalDate
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import site.potretku.core.PhotoIndex
import site.potretku.core.Source as CoreSource
import site.potretku.core.Meta
import site.potretku.core.MetaRow
import site.potretku.core.PendingMeta
import site.potretku.core.SmartRule as CoreRule
import site.potretku.core.Spot
import site.potretku.core.motionVideoOffset
import site.potretku.core.readMeta
import site.potretku.ui.Access
import site.potretku.ui.AlbumInfo
import site.potretku.ui.Backend
import site.potretku.ui.Chip
import site.potretku.ui.ChipKind
import site.potretku.ui.Counts
import site.potretku.ui.Edit
import site.potretku.ui.FolderInfo
import site.potretku.ui.FoundPlace
import site.potretku.ui.MapTree
import site.potretku.ui.MemoryInfo
import site.potretku.ui.PhotoInfo
import site.potretku.ui.Pixels
import site.potretku.ui.PlaceInfo
import site.potretku.ui.Scan
import site.potretku.ui.SearchOutcome
import site.potretku.ui.Smart
import site.potretku.ui.SmartRule
import site.potretku.ui.Source
import site.potretku.ui.Suggestion
import site.potretku.ui.Timeline
import site.potretku.ui.TripInfo
import site.potretku.ui.VideoControl

private const val TAG = "Potretku"

/** Menghubungkan tampilan dengan inti Rust, MediaStore, dan konfirmasi dari Android. */
class AndroidBackend(private val context: Context) : Backend {
    private val library = PhotoIndex.open(context.getDatabasePath("indeks.db").also { it.parentFile?.mkdirs() }.path)
    val nas = NasFiles(context, library)
    override val images = AndroidImages(context, library, nas)
    override val revision = mutableIntStateOf(0)
    override val access = mutableStateOf(Permissions.access(context))
    override val locationAccess = mutableStateOf(Permissions.location(context))
    override val scan = mutableStateOf<Scan?>(null)
    override val version: String = context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: ""

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    override val people = AndroidPeople(context, library, images, scope, { access.value }, ::changed) { activity?.askNotifications() }
    private val scanner = MediaScanner(context, library)
    private val requests = Channel<Unit>(Channel.CONFLATED)
    private var activity: MainActivity? = null
    private var idle: Job? = null
    private val scanning = Mutex()

    /** Isi galeri sudah dibaca sampai habis sejak Potretku menyala atau izinnya berubah. Sebelum itu, jumlah fotonya belum bisa dipercaya. */
    private var scanned = false
    override val syncer: AndroidSyncer = AndroidSyncer(context, library, scope, nas, images, { access.value }, { locationAccess.value }, { scanned }, { rescan() }, { revision.intValue++ })

    init {
        val observer = object : ContentObserver(Handler(Looper.getMainLooper())) {
            override fun onChange(selfChange: Boolean) {
                requests.trySend(Unit)
            }
        }
        context.contentResolver.registerContentObserver(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, true, observer)
        context.contentResolver.registerContentObserver(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, true, observer)
        scope.launch {
            for (r in requests) {
                rescan()
                // Kamera menulis beberapa kali untuk satu foto, cukup dipindai sekali.
                delay(400)
            }
        }
        requests.trySend(Unit)
    }

    fun attach(a: MainActivity) {
        activity = a
        requests.trySend(Unit)
        updater.checkQuietly()
        syncer.attach(a)
    }

    fun detach(a: MainActivity) {
        if (activity === a) activity = null
        idle?.cancel()
        people.leave()
        syncer.detach(a)
    }

    fun permissionsChanged() {
        val now = Permissions.access(context)
        val place = Permissions.location(context)
        if (now == access.value && place == locationAccess.value && now != Access.Partial) return
        access.value = now
        scanned = false
        scope.launch {
            io {
                scanner.forget()
                if (place && !locationAccess.value) library.resetMeta()
            }
            locationAccess.value = place
            syncer.conditionsChanged()
            images.retry()
            requests.trySend(Unit)
        }
    }

    private suspend fun <T> io(block: suspend () -> T): T = withContext(Dispatchers.IO) { block() }

    private fun changed() {
        scope.launch { revision.intValue++ }
    }

    // --- Pemindaian ---

    suspend fun rescan(): Unit = scanning.withLock {
        val seen = access.value
        if (seen == Access.None) return@withLock
        val start = System.nanoTime()
        val result = io { runCatching { scanner.scan(::changed) }.onFailure { Log.w(TAG, "Pemindaian gagal", it) } }
        val news = result.getOrDefault(false)
        Log.i(TAG, "Pemindaian ${since(start)} ms, berubah: $news")
        people.refresh()
        if (news) {
            // Foto HP yang baru dihapus digantikan salinannya di NAS, dan yang baru datang menggantikan salinan itu.
            io { runCatching { library.nasArrange() } }
            images.retry()
            changed()
            // Lokasi foto baru didahulukan daripada sisa gambar kecil foto lama.
            idle?.cancel()
            syncer.refresh()
            syncer.kick()
        }
        if (!scanned && result.isSuccess && access.value == seen) {
            // Antreannya dibaca dulu, supaya "aman" tidak sempat muncul dari hitungan lama.
            syncer.refresh()
            scanned = true
            syncer.conditionsChanged()
        }
        // Saat dibangunkan untuk mengirim foto atau mencari wajah, gambar kecil menunggu sampai Potretku dibuka.
        if (idle?.isActive != true && activity != null) idle = scope.launch {
            background()
            if (activity != null) people.glance()
        }
    }

    /** Membaca lokasi, lalu menyiapkan gambar kecil semua foto. Berhenti saat aplikasi ditinggal, dan lanjut lagi nanti. */
    private suspend fun background() = io {
        var total = library.counts().metaPending.toInt()
        val began = System.nanoTime()
        var told = began
        while (scope.isActive) {
            val batch = library.pendingMeta(96u)
            if (batch.isEmpty()) break
            val rows = withContext(Dispatchers.IO.limitedParallelism(3)) { batch.map { async { read(it) } }.awaitAll() }
            library.storeMeta(rows)
            val left = library.counts().metaPending.toInt()
            total = maxOf(total, left)
            withContext(Dispatchers.Main) { scan.value = if (left > 0 && locationAccess.value) Scan(left, total) else null }
            if (System.nanoTime() - told > 4_000_000_000L) {
                told = System.nanoTime()
                changed()
            }
            delay(8)
        }
        if (total > 0) Log.i(TAG, "Info $total foto dibaca dalam ${since(began)} ms")
        if (scan.value != null || total > 0) {
            withContext(Dispatchers.Main) { scan.value = null }
            changed()
        }
        var made = 0
        for ((n, id) in library.pendingHashes().withIndex()) {
            if (images.prepare(id)) {
                made++
                delay(4)
            }
            if (n % 100 == 99) saveColors()
            kotlinx.coroutines.yield()
        }
        saveColors()
        if (made > 0) Log.i(TAG, "$made gambar kecil disiapkan, selesai ${since(began)} ms")
    }

    private fun since(start: Long) = (System.nanoTime() - start) / 1_000_000

    private fun saveColors() {
        val c = images.drainColors()
        if (c.isNotEmpty()) library.storeColors(c.keys.toList(), c.values.toList())
        val h = images.drainHashes()
        if (h.isNotEmpty()) library.storeHashes(h.keys.toList(), h.values.toList())
    }

    private fun read(p: PendingMeta): MetaRow {
        val uri = MediaScanner.uri(p.mediaId, p.mime.startsWith("video/"))
        val meta = runCatching { open(uri, locationAccess.value) }.recoverCatching { open(uri, false) }.getOrNull()?.use { readMeta(it.fd, p.mime) }
        return MetaRow(p.id, meta ?: Meta(null, null, null, null, null, null, null, null, null, false), meta != null)
    }

    /** Tanpa [original], Android menghapus lokasi dari isi file yang dibaca aplikasi. */
    private fun open(uri: Uri, original: Boolean): ParcelFileDescriptor? =
        context.contentResolver.openFileDescriptor(if (original) MediaStore.setRequireOriginal(uri) else uri, "r")

    // --- Baca ---

    override fun today() = LocalDate.now().toEpochDay().toInt()

    override suspend fun timeline(source: Source): Timeline = io { Timeline.unpack(library.timeline(source.core())) }

    private fun Source.core(): CoreSource = when (this) {
        Source.All -> CoreSource.All
        Source.Favorites -> CoreSource.Favorites
        Source.Videos -> CoreSource.Videos
        Source.Screenshots -> CoreSource.Screenshots
        Source.Motion -> CoreSource.Motion
        Source.Trash -> CoreSource.Trash
        Source.Archive -> CoreSource.Archive
        Source.Locked -> CoreSource.Locked
        is Source.Days -> CoreSource.Days(from, to)
        is Source.Smart -> CoreSource.Smart(rule.core())
        is Source.Folder -> CoreSource.Folder(id)
        is Source.Album -> CoreSource.Album(id)
        is Source.Place -> CoreSource.Place(id)
        is Source.Photos -> CoreSource.Photos(ids)
        is Source.Person -> CoreSource.Person(id)
    }

    private fun SmartRule.core() = CoreRule(places = places, years = years, kinds = kinds, people = people, anyPerson = anyPerson)
    private fun CoreRule.ui() = SmartRule(places, years, kinds, people, anyPerson)

    /** Folder di NAS ditulis seperti folder biasa. */
    private fun place(path: String) = if (path.startsWith("nas:/")) "NAS" + path.drop(4) else path

    override suspend fun photo(id: Long): PhotoInfo? = io {
        library.photo(id)?.let { p ->
            fun one(v: Float) = (if (v % 1f == 0f) "%.0f" else "%.1f").format(v).replace('.', ',')
            PhotoInfo(
                p.id, p.name, place(p.path), p.folder, p.mime, p.size, p.width, p.height, p.durationMs, p.takenLocal, p.video, p.favorite, p.motion, p.lat, p.lon,
                p.place, p.region, p.country, p.camera, p.lens,
                listOfNotNull(p.fNumber?.let { "f/${one(it)}" }, p.exposure, p.iso?.let { "ISO $it" }, p.focalMm?.let { "${one(it)} mm" }), p.albumIds.zip(p.albums), p.archived, p.locked, p.caption, library.syncPlace(id), p.mediaId < 0,
            )
        }
    }

    override suspend fun counts(): Counts = io {
        val c = library.counts()
        Counts(
            c.all.toInt(), Smart(c.favorites.toInt(), c.coverFavorite), Smart(c.videos.toInt(), c.coverVideo), Smart(c.screenshots.toInt(), c.coverScreenshot),
            Smart(c.motion.toInt(), c.coverMotion), c.trash.toInt(), c.archived.toInt(), c.locked.toInt(), c.located.toInt(), c.metaPending.toInt(),
        )
    }

    override suspend fun folders() = io { library.folders().map { FolderInfo(it.bucketId, it.name, place(it.path), it.count.toInt(), it.cover, it.hidden) } }
    override suspend fun albums() = io { library.albums().map { AlbumInfo(it.id, it.name, it.count.toInt(), it.cover, it.more, it.rule?.ui()) } }
    override suspend fun places() = io { library.places().map { PlaceInfo(it.id, it.name, it.region, it.country, it.count.toInt(), it.cover, it.lat, it.lon) } }
    override suspend fun suggestions() = io { library.suggestions().map { Suggestion(it.label, it.query, it.cover, it.count.toInt()) } }
    override suspend fun mapTree(from: Int, to: Int) = io { MapTree.unpack(library.mapTree(from, to)) }
    override suspend fun trips() = io { library.trips().map { TripInfo(it.name, it.region, it.from, it.to, it.count.toInt(), it.cover, it.lat, it.lon) } }
    override suspend fun memories() = io { library.memories(today()).map { MemoryInfo(it.title, it.label, it.from, it.to, it.count.toInt(), it.cover) } }
    override suspend fun findPlaces(query: String) = io { library.findPlaces(query, 40u).map { FoundPlace(it.name, it.region, it.country, it.lat, it.lon) } }
    override suspend fun similar() = io { library.similar() }
    override suspend fun mapData() = io { context.assets.open("peta.bin").use { it.readBytes() } }

    override suspend fun search(query: String, anyPerson: Boolean): SearchOutcome = io {
        val r = library.search(query, today().toLong(), anyPerson)
        SearchOutcome(r.chips.map { Chip(ChipKind.entries[it.kind.ordinal], it.label) }, Timeline.unpack(r.photos))
    }

    // --- Ubah ---

    private suspend fun <T> edit(block: suspend () -> T): T = io(block).also { revision.intValue++ }
    private fun now() = System.currentTimeMillis() / 1000

    override suspend fun setFavorite(ids: List<Long>, on: Boolean) = edit { library.setFavorite(ids, on) }
    override suspend fun createAlbum(name: String) = edit { library.createAlbum(name, now()) }
    override suspend fun renameAlbum(id: Long, name: String) = edit { library.renameAlbum(id, name) }
    override suspend fun deleteAlbum(id: Long) = edit { library.deleteAlbum(id) }
    override suspend fun setAlbumCover(album: Long, photo: Long) = edit { library.setAlbumCover(album, photo) }
    override suspend fun addToAlbum(album: Long, ids: List<Long>) = edit { library.addToAlbum(album, ids, now()).toInt() }
    override suspend fun removeFromAlbum(album: Long, ids: List<Long>) = edit { library.removeFromAlbum(album, ids) }
    override suspend fun setFolderHidden(id: Long, hidden: Boolean) = edit { library.setFolderHidden(id, hidden) }

    override suspend fun createSmartAlbum(name: String, rule: SmartRule) = edit { library.createSmartAlbum(name, rule.core(), now()) }
    override suspend fun setAlbumRule(id: Long, name: String, rule: SmartRule) = edit { library.setAlbumRule(id, name, rule.core()) }
    override suspend fun setArchived(ids: List<Long>, on: Boolean) = edit { library.setArchived(ids, on) }
    override suspend fun setLocked(ids: List<Long>, on: Boolean) = edit { library.setLocked(ids, on) }
    override suspend fun setCaption(id: Long, text: String) = edit { library.setCaption(id, text) }
    override suspend fun setTaken(ids: List<Long>, taken: List<Long>) = edit { library.setTaken(ids, taken) }
    override suspend fun setSpots(ids: List<Long>, spots: List<Pair<Double, Double>?>) = edit { library.setSpots(ids.zip(spots) { id, s -> Spot(id, s?.first, s?.second) }) }

    private fun uris(ids: List<Long>): List<Uri> = ids.mapNotNull { library.fileRef(it) }.filter { it.mediaId >= 0 }.map { MediaScanner.uri(it.mediaId, it.video) }

    /** Semua perubahan pada file lewat jendela konfirmasi milik Android. */
    private suspend fun ask(ids: List<Long>, request: (List<Uri>) -> android.app.PendingIntent): Boolean {
        val all = io { uris(ids) }
        if (all.isEmpty()) return false
        for (part in all.chunked(1500)) {
            val a = activity ?: return false
            if (!a.confirm(request(part).intentSender)) return false
        }
        rescan()
        return true
    }

    override suspend fun trash(ids: List<Long>) = ask(ids) { MediaStore.createTrashRequest(context.contentResolver, it, true) }
    override suspend fun restore(ids: List<Long>) = ask(ids) { MediaStore.createTrashRequest(context.contentResolver, it, false) }
    override suspend fun deleteForever(ids: List<Long>) = ask(ids) { MediaStore.createDeleteRequest(context.contentResolver, it) }

    override suspend fun unlock(): Boolean = activity?.unlock() ?: false

    override fun share(ids: List<Long>, maxPx: Int?, clean: Boolean) {
        scope.launch {
            val list = io { ids.mapNotNull { library.photo(it) } }
            if (list.isEmpty()) return@launch
            val out = io {
                if (maxPx != null || clean) copies.empty()
                list.map { p -> if (p.video || maxPx == null && !(clean && p.lat != null)) MediaScanner.uri(p.mediaId, p.video) to p.mime else copies.make(p, maxPx, clean) }
            }
            val uris = ArrayList(out.map { it.first })
            val mimes = out.map { it.second }
            val type = mimes.distinct().singleOrNull() ?: mimes.map { it.substringBefore('/') }.distinct().singleOrNull()?.let { "$it/*" } ?: "*/*"
            val i = if (uris.size == 1) Intent(Intent.ACTION_SEND).putExtra(Intent.EXTRA_STREAM, uris[0]) else Intent(Intent.ACTION_SEND_MULTIPLE).putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris)
            i.type = type
            i.clipData = ClipData.newRawUri(null, uris[0]).apply { uris.drop(1).forEach { addItem(ClipData.Item(it)) } }
            start(i, "Bagikan")
        }
    }

    private val copies = Copies(context, images)

    override val updater = AndroidUpdater(context, scope, ::setting, ::putSetting) { i -> runCatching { activity!!.startActivity(i) }.isSuccess }

    override suspend fun pixels(id: Long, maxPx: Int): Pixels? = io {
        library.fileRef(id)?.takeIf { !it.video }?.let { f ->
            runCatching {
                val b = images.editable(MediaScanner.uri(f.mediaId, false), maxPx)
                Pixels(b.width, b.height, IntArray(b.width * b.height).also { b.getPixels(it, 0, b.width, 0, 0, b.width, b.height) }).also { b.recycle() }
            }.onFailure { Log.w(TAG, "Foto tidak bisa dibuka untuk diedit", it) }.getOrNull()
        }
    }

    override fun picture(p: Pixels) = Bitmap.createBitmap(p.argb, p.width, p.height, Bitmap.Config.ARGB_8888).asImageBitmap()

    override suspend fun saveEdit(id: Long, edit: Edit): Boolean {
        val p = io { library.photo(id) } ?: return false
        val ok = io { runCatching { copies.save(p, edit) }.onFailure { Log.w(TAG, "Hasil edit gagal disimpan", it) }.isSuccess }
        if (ok) rescan()
        return ok
    }

    private fun single(id: Long, action: String, title: String) {
        scope.launch {
            val p = io { library.photo(id) } ?: return@launch
            start(Intent(action).setDataAndType(MediaScanner.uri(p.mediaId, p.video), p.mime).putExtra("mimeType", p.mime), title)
        }
    }

    private fun start(i: Intent, title: String) {
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        runCatching { activity?.startActivity(Intent.createChooser(i, title)) }
    }

    override fun openWith(id: Long) = single(id, Intent.ACTION_VIEW, "Buka dengan")
    override fun setAs(id: Long) = single(id, Intent.ACTION_ATTACH_DATA, "Jadikan")
    override fun requestAccess() {
        activity?.askPermission()
    }

    override fun requestLocation() = requestAccess()

    override fun setting(key: String): String? = library.setting(key)
    override fun putSetting(key: String, value: String) {
        scope.launch { io { library.setSetting(key, value) } }
    }

    // --- Video ---

    @Composable
    override fun Video(control: VideoControl, modifier: Modifier) {
        val uri by produceState<Uri?>(null, control) {
            value = if (control.motionPhoto) io { extractMotion(control.mediaId) } else MediaScanner.uri(control.mediaId, true)
            if (value == null) control.ended = true
        }
        uri?.let { VideoSurface(it, control, modifier) }
        LaunchedEffect(control.failed) { if (control.failed && control.motionPhoto) control.ended = true }
    }

    /** Video pada motion photo menempel di ekor file JPEG. Disalin dulu ke berkas sementara supaya bisa diputar. */
    private fun extractMotion(mediaId: Long): Uri? = runCatching {
        context.contentResolver.openFileDescriptor(MediaScanner.uri(mediaId, false), "r")!!.use { fd ->
            val at = motionVideoOffset(fd.fd)?.toLong() ?: return null
            val out = File(context.cacheDir, "bergerak.mp4")
            FileInputStream(fd.fileDescriptor).use { i ->
                i.channel.position(at)
                out.outputStream().use { i.copyTo(it) }
            }
            Uri.fromFile(out)
        }
    }.getOrNull()
}
