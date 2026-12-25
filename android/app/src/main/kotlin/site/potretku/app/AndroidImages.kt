package site.potretku.app

import android.content.ContentResolver
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapRegionDecoder
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.media.ExifInterface
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.LruCache
import android.util.Size
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.max
import kotlin.math.min
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.withContext
import site.potretku.core.PhotoIndex
import site.potretku.ui.ImageSource
import site.potretku.ui.Thumb
import site.potretku.ui.ThumbSize

/**
 * Gambar kecil dan foto utuh.
 *
 * Yang sedang terlihat selalu didahulukan: antrean diganti setiap kali layar bergeser, jadi foto yang
 * sudah lewat tidak ikut ditunggu. Gambar kecil disimpan sendiri supaya tampilan Tahun tidak perlu
 * membuka ribuan file.
 *
 * Foto yang hanya ada di NAS punya antrean dan utas sendiri, supaya NAS yang lambat atau mati tidak pernah
 * menahan foto di HP.
 */
class AndroidImages(private val context: Context, private val library: PhotoIndex, private val nas: NasFiles) : ImageSource {
    private val resolver: ContentResolver = context.contentResolver
    override val tick = mutableIntStateOf(0)
    private val main = Handler(Looper.getMainLooper())
    private val dirty = AtomicBoolean()

    private val store = ThumbStore(context)
    private val medium = cache(168)
    private val small = cache(72)

    private class Want(val ids: LongArray, val size: ThumbSize) {
        var next = 0
    }

    private val lock = Object()
    private val wants = LinkedHashMap<Any, Want>()
    private val busy = HashSet<Long>()
    private val broken = ConcurrentHashMap.newKeySet<Long>()
    private val big = Executors.newFixedThreadPool(2).asCoroutineDispatcher()
    private val single = Executors.newFixedThreadPool(2).asCoroutineDispatcher()

    /** Antrean foto NAS, yang terakhir diminta ada di ujung. */
    private val far = LinkedHashMap<Long, Pair<Long, ThumbSize>>()

    /** Foto NAS yang baru saja gagal diambil, dan kapan boleh dicoba lagi. */
    private val resting = ConcurrentHashMap<Long, Long>()
    private val distant = Executors.newFixedThreadPool(3).asCoroutineDispatcher()
    private val making = Any()

    /** Warna rata-rata yang belum disimpan ke indeks. */
    private val colors = ConcurrentHashMap<Long, Int>()

    /** Sidik gambar untuk mencari foto mirip. */
    private val hashes = ConcurrentHashMap<Long, Long>()

    init {
        repeat(4) { n ->
            Thread({
                android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_DEFAULT + 2)
                while (true) work()
            }, "gambar-$n").apply { isDaemon = true }.start()
        }
        repeat(4) { n -> Thread({ while (true) workFar() }, "gambar-nas-$n").apply { isDaemon = true }.start() }
    }

    private fun cache(megabytes: Int) = object : LruCache<Long, Thumb>(megabytes shl 10) {
        override fun sizeOf(key: Long, value: Thumb) = value.width * value.height * 4 / 1024 + 1
    }

    override fun peek(id: Long, size: ThumbSize): Thumb? =
        if (size == ThumbSize.Medium) medium.get(id) ?: small.get(id) else small.get(id) ?: medium.get(id)

    override fun want(owner: Any, ids: LongArray, size: ThumbSize) = synchronized(lock) {
        wants.remove(owner)
        wants[owner] = Want(ids, size)
        // Layar lama tidak perlu diingat selamanya.
        while (wants.size > 6) wants.remove(wants.keys.first())
        lock.notifyAll()
    }

    private fun has(id: Long, size: ThumbSize) = (if (size == ThumbSize.Medium) medium else small).get(id) != null

    private fun work() {
        val (id, size) = synchronized(lock) {
            var job: Pair<Long, ThumbSize>? = null
            while (job == null) {
                job = take()
                if (job == null) lock.wait()
            }
            busy += key(job.first, job.second)
            job
        }
        try {
            val r = ref(id)
            if (r != null && r.far && !ready(id, r, size)) {
                synchronized(lock) {
                    far[key(id, size)] = id to size
                    while (far.size > 400) far.remove(far.keys.first())
                    lock.notifyAll()
                }
            } else if (r != null && load(id, r, size) != null) {
                changed()
            }
        } catch (_: Throwable) {
            broken += key(id, size)
        } finally {
            synchronized(lock) { busy -= key(id, size) }
        }
    }

    private fun workFar() {
        val (id, size) = synchronized(lock) {
            while (far.isEmpty()) lock.wait()
            val k = far.keys.last()
            busy += k
            far.remove(k)!!
        }
        val k = key(id, size)
        try {
            // Yang sudah lewat dari layar tidak perlu diambil.
            val wanted = synchronized(lock) { wants.values.any { id in it.ids } }
            val r = if (wanted) ref(id) else null
            if (r != null && load(id, r, size) != null) changed()
        } catch (_: Throwable) {
            resting[k] = System.nanoTime() + REST
        } finally {
            synchronized(lock) { busy -= k }
        }
    }

    /** Foto NAS yang gambarnya sudah pernah diambil, jadi tidak perlu menunggu jaringan. */
    private fun ready(id: Long, r: Ref, size: ThumbSize) = size == ThumbSize.Small && store.has(id, r.modified) || nas.hasThumb(r.mediaId, SMALL)

    private fun rests(k: Long) = resting[k]?.let { it - System.nanoTime() > 0 } ?: false

    private fun key(id: Long, size: ThumbSize) = id * 2 + size.ordinal

    private fun take(): Pair<Long, ThumbSize>? {
        for (w in wants.values.reversed()) {
            while (w.next < w.ids.size) {
                val id = w.ids[w.next++]
                val k = key(id, w.size)
                if (has(id, w.size) || k in busy || k in broken || rests(k)) continue
                val asked = far.remove(k)
                if (asked == null) return id to w.size
                far[k] = asked
            }
        }
        return null
    }

    /** Satu kali per frame saja, berapa pun gambar yang baru siap. */
    private fun changed() {
        if (dirty.compareAndSet(false, true)) main.post {
            dirty.set(false)
            tick.intValue++
        }
    }

    private class Ref(val mediaId: Long, val video: Boolean, val modified: Long) {
        val uri: Uri = MediaScanner.uri(mediaId, video)

        /** Hanya ada di NAS. */
        val far = mediaId < 0
    }

    private fun ref(id: Long): Ref? = library.fileRef(id)?.let { Ref(it.mediaId, it.video, it.modified) }

    private fun load(id: Long, r: Ref, size: ThumbSize): Thumb? {
        if (size == ThumbSize.Small) {
            store.read(id, r.modified)?.let { return Thumb(it.onGpu().asImageBitmap()).also { t -> small.put(id, t) } }
        }
        val b = if (r.far) BitmapFactory.decodeFile(farThumb(r, SMALL, false).path)!! else resolver.loadThumbnail(r.uri, Size(512, 512), null)
        val s = keepSmall(id, r.modified, b, !r.far)
        if (size == ThumbSize.Small) return Thumb(s.onGpu().asImageBitmap()).also { small.put(id, it) }
        return Thumb(b.shrink(ThumbSize.Medium.px).onGpu().asImageBitmap()).also { medium.put(id, it) }
    }

    /** Menyimpan versi terkecil dan warnanya. Mengembalikan versi terkecil itu. */
    private fun keepSmall(id: Long, modified: Long, from: Bitmap, own: Boolean = true): Bitmap {
        val s = from.shrink(ThumbSize.Small.px)
        if (!store.has(id, modified)) {
            val out = ByteArrayOutputStream(8192)
            s.compress(Bitmap.CompressFormat.JPEG, 80, out)
            store.write(id, modified, out.toByteArray())
            colors[id] = average(s)
            if (own) hashes[id] = fingerprint(s)
        }
        return s
    }

    // --- Foto yang hanya ada di NAS ---

    /** Gambar kecil dari NAS. Kalau belum ada yang membuatnya, dibuat di sini dari file aslinya. */
    private fun farThumb(r: Ref, name: String, force: Boolean): File = nas.thumb(r.mediaId, name) ?: synchronized(making) {
        nas.thumb(r.mediaId, name) ?: run {
            // File asli bisa besar, jadi lewat data seluler hanya diambil untuk foto yang memang dibuka.
            if (!force && !nas.generous) throw IOException("Belum ada gambar kecilnya")
            val (medium, small) = encode(if (r.video) frame(r.uri) else editable(Uri.fromFile(nas.local(r.mediaId)), MEDIUM_PX))
            nas.share(nas.ref(r.mediaId).sha, medium, small)
            nas.thumb(r.mediaId, name)!!
        }
    }

    private fun frame(uri: Uri): Bitmap {
        val m = MediaMetadataRetriever()
        try {
            m.setDataSource(context, uri)
            return m.getScaledFrameAtTime(-1, MediaMetadataRetriever.OPTION_CLOSEST_SYNC, MEDIUM_PX, MEDIUM_PX) ?: throw IOException("Videonya tidak bisa dibaca")
        } finally {
            m.release()
        }
    }

    /** Ukuran sedang dan kecil untuk disimpan di NAS, sesuai docs/aturan-nas.md. */
    private fun encode(from: Bitmap): Pair<ByteArray, ByteArray> {
        fun jpeg(px: Int, quality: Int): ByteArray {
            val k = min(1f, px / max(from.width, from.height).toFloat())
            val b = if (k == 1f) from else Bitmap.createScaledBitmap(from, max(1, (from.width * k).toInt()), max(1, (from.height * k).toInt()), true)
            return ByteArrayOutputStream(1 shl 19).also { b.compress(Bitmap.CompressFormat.JPEG, quality, it) }.toByteArray()
        }
        return jpeg(MEDIUM_PX, 86) to jpeg(SMALL_PX, 84)
    }

    /** Membuat gambar kecil foto HP untuk NAS, supaya perangkat lain tidak perlu mengunduh file aslinya. */
    fun offer(id: Long, sha: String) {
        val r = ref(id)?.takeIf { !it.far } ?: return
        val b = if (r.video) resolver.loadThumbnail(r.uri, Size(MEDIUM_PX, MEDIUM_PX), null) else editable(r.uri, MEDIUM_PX)
        val (medium, small) = encode(b)
        library.nasPutThumbs(sha, medium, small)
    }

    /** Isi untuk dilihat atau dipotong: file aslinya kalau pernah diambil, atau ukuran sedangnya. */
    private fun view(r: Ref): Uri = if (!r.far) r.uri else Uri.fromFile((if (r.video) null else nas.kept(r.mediaId)) ?: farThumb(r, MEDIUM, true))

    /** Sambungan ke NAS pulih, jadi yang tadinya gagal dicoba lagi. */
    fun again() {
        resting.clear()
        rewind()
    }

    /** Menyiapkan gambar terkecil, warna, dan sidiknya selagi HP senggang. Benar kalau filenya harus dibuka. */
    fun prepare(id: Long): Boolean = try {
        val r = ref(id)
        val old = r?.let { store.read(id, it.modified) }
        when {
            r == null -> false
            old != null -> {
                // Gambarnya sudah ada, tapi aplikasi sempat ditutup sebelum warna dan sidiknya tercatat.
                colors[id] = average(old)
                hashes[id] = fingerprint(old)
                false
            }
            else -> {
                keepSmall(id, r.modified, resolver.loadThumbnail(r.uri, Size(512, 512), null))
                true
            }
        }
    } catch (_: Throwable) {
        false
    }

    fun drainColors(): Map<Long, Int> {
        val out = HashMap(colors)
        out.keys.forEach(colors::remove)
        return out
    }

    fun drainHashes(): Map<Long, Long> {
        val out = HashMap(hashes)
        out.keys.forEach(hashes::remove)
        return out
    }

    /** Terang gelap antar tetangga pada gambar 9 kali 8. Foto yang mirip hanya berbeda beberapa bit. */
    private fun fingerprint(b: Bitmap): Long {
        // Dikecilkan bertahap, supaya semua piksel ikut dihitung dan bukan contoh acak.
        val t = Bitmap.createScaledBitmap(Bitmap.createScaledBitmap(b, 72, 64, true), 9, 8, true)
        var h = 0L
        for (y in 0 until 8) for (x in 0 until 8) {
            fun light(px: Int) = (px shr 16 and 255) * 299 + (px shr 8 and 255) * 587 + (px and 255) * 114
            h = h shl 1 or if (light(t.getPixel(x, y)) > light(t.getPixel(x + 1, y))) 1L else 0L
        }
        return h
    }

    /** Foto tegak yang bisa dibaca per piksel. [limit] sisi terpanjang, [area] jumlah piksel. */
    fun editable(uri: Uri, limit: Int, area: Long = Long.MAX_VALUE): Bitmap = ImageDecoder.decodeBitmap(ImageDecoder.createSource(resolver, uri)) { d, info, _ ->
        val (w, h) = info.size.width to info.size.height
        val k = min(limit / max(w, h).toFloat(), kotlin.math.sqrt(area / (w.toDouble() * h)).toFloat())
        if (k < 1f) d.setTargetSize(max(1, (w * k).toInt()), max(1, (h * k).toInt()))
        d.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        d.isMutableRequired = true
        d.setTargetColorSpace(android.graphics.ColorSpace.get(android.graphics.ColorSpace.Named.SRGB))
    }

    /** Izin atau isi berubah, jadi yang tadinya gagal boleh dicoba lagi. */
    fun retry() {
        broken.clear()
        rewind()
    }

    private fun rewind() {
        synchronized(lock) {
            wants.values.forEach { it.next = 0 }
            lock.notifyAll()
        }
    }

    /** Aplikasi lain butuh memori selagi galeri di belakang. */
    fun trim() {
        medium.trimToSize(medium.maxSize() / 4)
        small.trimToSize(small.maxSize() / 2)
    }

    private fun Bitmap.shrink(short: Int): Bitmap {
        val k = short / min(width, height).toFloat()
        // Gambar yang sangat panjang tidak boleh memakan memori berlipat.
        if (k >= 1f && max(width, height) <= short * 4) return this
        val s = min(min(k, 1f), short * 4f / max(width, height))
        return Bitmap.createScaledBitmap(this, max(1, (width * s).toInt()), max(1, (height * s).toInt()), true)
    }

    /** Dipindah ke memori grafis di utas ini, supaya utas tampilan tidak perlu mengunggahnya. */
    private fun Bitmap.onGpu(): Bitmap = if (config == Bitmap.Config.HARDWARE) this else copy(Bitmap.Config.HARDWARE, false) ?: this

    private fun average(b: Bitmap): Int {
        val t = Bitmap.createScaledBitmap(b, 1, 1, true)
        // Sedikit diredupkan ke abu-abu supaya layar tidak ramai sebelum gambarnya siap.
        val c = t.getPixel(0, 0)
        fun mix(v: Int) = (v * 0.82f + 0x80 * 0.18f).toInt()
        return android.graphics.Color.rgb(mix(android.graphics.Color.red(c)), mix(android.graphics.Color.green(c)), mix(android.graphics.Color.blue(c)))
    }

    override suspend fun thumb(id: Long, size: ThumbSize): Thumb? {
        (if (size == ThumbSize.Medium) medium else small).get(id)?.let { return it }
        val (r, near) = withContext(single) { ref(id).let { it to (it == null || !it.far || runCatching { ready(id, it, size) }.getOrDefault(true)) } }
        if (r == null) return null
        return withContext(if (near) single else distant) { runCatching { load(id, r, size) }.getOrNull() }
    }

    override suspend fun full(id: Long, maxPx: Int): ImageBitmap? {
        val r = withContext(single) { ref(id) } ?: return null
        return withContext(if (r.far) distant else big) { runCatching { whole(r, maxPx) }.getOrNull() }
    }

    private fun whole(r: Ref, maxPx: Int): ImageBitmap {
        if (r.video && !r.far) return resolver.loadThumbnail(r.uri, Size(1600, 1600), null).onGpu().asImageBitmap()
        return ImageDecoder.decodeBitmap(ImageDecoder.createSource(resolver, view(r))) { d, info, _ ->
            val k = maxPx / max(info.size.width, info.size.height).toFloat()
            if (k < 1f) d.setTargetSize(max(1, (info.size.width * k).toInt()), max(1, (info.size.height * k).toInt()))
            d.allocator = ImageDecoder.ALLOCATOR_HARDWARE
            d.setOnPartialImageListener { true }
        }.asImageBitmap()
    }

    override suspend fun region(id: Long, part: Rect, maxPx: Int): ImageBitmap? {
        val r = withContext(single) { ref(id) } ?: return null
        return withContext(if (r.far) distant else big) { runCatching { cut(id, part, maxPx, true)?.onGpu()?.asImageBitmap() }.getOrNull() }
    }

    /**
     * Potongan foto yang sudah tegak. Sisi terpanjangnya kurang dari dua kali [maxPx]. Dengan [sharp], file asli
     * foto NAS diambil dulu kalau belum ada.
     */
    fun cut(id: Long, part: Rect, maxPx: Int, sharp: Boolean = false): Bitmap? {
        val r = ref(id)?.takeIf { !it.video } ?: return null
        val uri = if (r.far && !sharp) view(r) else r.uri
        return runCatching {
            val turn = resolver.openInputStream(uri)!!.use { ExifInterface(it).getAttributeInt(ExifInterface.TAG_ORIENTATION, 1) }
            val decoder = resolver.openInputStream(uri)!!.use {
                if (Build.VERSION.SDK_INT >= 31) BitmapRegionDecoder.newInstance(it) else @Suppress("DEPRECATION") BitmapRegionDecoder.newInstance(it, false)
            }!!
            try {
                val raw = rawPart(part, turn)
                val area = android.graphics.Rect(
                    (raw.left * decoder.width).toInt(), (raw.top * decoder.height).toInt(), (raw.right * decoder.width).toInt(), (raw.bottom * decoder.height).toInt(),
                )
                var sample = 1
                while (max(area.width(), area.height()) / (sample * 2) >= maxPx) sample *= 2
                val b = decoder.decodeRegion(area, BitmapFactory.Options().apply { inSampleSize = sample })!!
                val m = matrix(turn)
                if (m == null) b else Bitmap.createBitmap(b, 0, 0, b.width, b.height, m, true)
            } finally {
                decoder.recycle()
            }
        }.recoverCatching {
            // Tidak semua jenis file bisa dibuka sebagian.
            val b = editable(uri, 2400)
            val w = (part.width * b.width).toInt().coerceAtLeast(1)
            val h = (part.height * b.height).toInt().coerceAtLeast(1)
            Bitmap.createBitmap(b, (part.left * b.width).toInt().coerceIn(0, b.width - w), (part.top * b.height).toInt().coerceIn(0, b.height - h), w, h)
        }.getOrNull()
    }

    companion object {
        private const val SMALL = "small"
        private const val MEDIUM = "medium"
        private const val SMALL_PX = 512
        private const val MEDIUM_PX = 2048
        private const val REST = 8_000_000_000L

        /** Bagian yang sama pada gambar mentah, sebelum diputar menurut EXIF. */
        fun rawPart(p: Rect, orientation: Int): Rect = when (orientation) {
            ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> Rect(1 - p.right, p.top, 1 - p.left, p.bottom)
            ExifInterface.ORIENTATION_ROTATE_180 -> Rect(1 - p.right, 1 - p.bottom, 1 - p.left, 1 - p.top)
            ExifInterface.ORIENTATION_FLIP_VERTICAL -> Rect(p.left, 1 - p.bottom, p.right, 1 - p.top)
            ExifInterface.ORIENTATION_TRANSPOSE -> Rect(p.top, p.left, p.bottom, p.right)
            ExifInterface.ORIENTATION_ROTATE_90 -> Rect(p.top, 1 - p.right, p.bottom, 1 - p.left)
            ExifInterface.ORIENTATION_TRANSVERSE -> Rect(1 - p.bottom, 1 - p.right, 1 - p.top, 1 - p.left)
            ExifInterface.ORIENTATION_ROTATE_270 -> Rect(1 - p.bottom, p.left, 1 - p.top, p.right)
            else -> p
        }

        private fun matrix(orientation: Int): Matrix? = Matrix().apply {
            when (orientation) {
                ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> setScale(-1f, 1f)
                ExifInterface.ORIENTATION_ROTATE_180 -> setRotate(180f)
                ExifInterface.ORIENTATION_FLIP_VERTICAL -> setScale(1f, -1f)
                ExifInterface.ORIENTATION_TRANSPOSE -> { setRotate(90f); postScale(-1f, 1f) }
                ExifInterface.ORIENTATION_ROTATE_90 -> setRotate(90f)
                ExifInterface.ORIENTATION_TRANSVERSE -> { setRotate(-90f); postScale(-1f, 1f) }
                ExifInterface.ORIENTATION_ROTATE_270 -> setRotate(-90f)
                else -> return null
            }
        }
    }
}

/** Gambar terkecil semua foto dalam satu file, kira-kira 4 KB per foto. */
private class ThumbStore(context: Context) {
    private val db: SQLiteDatabase = SQLiteDatabase.openDatabase(
        context.getDatabasePath("gambar.db").also { it.parentFile?.mkdirs() }.path, null,
        SQLiteDatabase.CREATE_IF_NECESSARY or SQLiteDatabase.ENABLE_WRITE_AHEAD_LOGGING,
    ).apply {
        execSQL("PRAGMA synchronous = OFF")
        execSQL("CREATE TABLE IF NOT EXISTS gambar(id INTEGER PRIMARY KEY, diubah INTEGER NOT NULL, isi BLOB NOT NULL)")
    }

    fun has(id: Long, modified: Long) = db.rawQuery("SELECT 1 FROM gambar WHERE id = ? AND diubah = ?", arrayOf("$id", "$modified")).use { it.moveToFirst() }

    fun read(id: Long, modified: Long): Bitmap? = db.rawQuery("SELECT isi FROM gambar WHERE id = ? AND diubah = ?", arrayOf("$id", "$modified")).use { c ->
        if (c.moveToFirst()) c.getBlob(0).let { BitmapFactory.decodeByteArray(it, 0, it.size) } else null
    }

    fun write(id: Long, modified: Long, data: ByteArray) = db.compileStatement("INSERT OR REPLACE INTO gambar VALUES(?, ?, ?)").use {
        it.bindLong(1, id)
        it.bindLong(2, modified)
        it.bindBlob(3, data)
        it.executeInsert()
        Unit
    }
}
