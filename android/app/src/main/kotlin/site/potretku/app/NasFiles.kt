package site.potretku.app

import android.content.ContentProvider
import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.content.pm.ProviderInfo
import android.database.Cursor
import android.database.MatrixCursor
import android.net.ConnectivityManager
import android.net.Uri
import android.os.Handler
import android.os.HandlerThread
import android.os.ParcelFileDescriptor
import android.os.ProxyFileDescriptorCallback
import android.os.storage.StorageManager
import android.provider.OpenableColumns
import android.system.ErrnoException
import android.system.OsConstants
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap
import site.potretku.core.NasRef
import site.potretku.core.PhotoIndex
import site.potretku.core.SyncException

/**
 * Isi foto yang hanya ada di NAS. Yang pernah dibuka disimpan sementara di cache, dan yang paling lama tidak
 * dipakai dibuang lebih dulu. Semuanya menunggu jaringan, jadi jangan dipanggil di utas tampilan.
 */
class NasFiles(private val context: Context, private val library: PhotoIndex) {
    private val room = File(context.cacheDir, "nas")
    private val locks = ConcurrentHashMap<String, Any>()

    /** Wi-Fi rumah dan sejenisnya, yang tidak menghabiskan kuota. */
    val generous get() = !context.getSystemService(ConnectivityManager::class.java).isActiveNetworkMetered

    fun ref(mediaId: Long): NasRef = library.nasRef(mediaId) ?: throw FileNotFoundException("Sudah tidak ada di NAS")

    private fun whole(r: NasRef) = File(room, r.sha + "." + r.name.substringAfterLast('.', "bin").filter { it.isLetterOrDigit() }.take(5))

    /** File aslinya kalau pernah diambil dan masih tersimpan. */
    fun kept(mediaId: Long): File? = whole(ref(mediaId)).takeIf { it.exists() }?.also(::touch)

    /** File asli, diambil dulu kalau belum ada. Inti Rust memastikan SHA-256-nya cocok. */
    fun local(mediaId: Long): File {
        val r = ref(mediaId)
        val f = whole(r)
        return make(f) { library.nasFetch(mediaId, f.path) }
    }

    /** Gambar kecil buatan perangkat mana pun, `small` atau `medium`. Null kalau belum ada yang membuatnya. */
    fun thumb(mediaId: Long, size: String): File? {
        val f = File(room, "${ref(mediaId).sha}-$size.jpg")
        return try {
            make(f) {
                val data = library.nasThumb(mediaId, size) ?: throw NoThumb()
                save(f, data)
            }
        } catch (_: NoThumb) {
            null
        }
    }

    fun hasThumb(mediaId: Long, size: String) = File(room, "${ref(mediaId).sha}-$size.jpg").exists()

    /** Menyimpan gambar kecil yang dibuat di sini, dan membaginya ke NAS untuk perangkat lain. */
    fun share(sha: String, medium: ByteArray, small: ByteArray) {
        room.mkdirs()
        save(File(room, "$sha-medium.jpg"), medium)
        save(File(room, "$sha-small.jpg"), small)
        runCatching { library.nasPutThumbs(sha, medium, small) }
    }

    private class NoThumb : Exception()

    private fun make(f: File, run: () -> Unit): File = synchronized(locks.getOrPut(f.name) { Any() }) {
        if (!f.exists()) {
            room.mkdirs()
            run()
            trim(f)
        }
        touch(f)
        f
    }

    private fun save(f: File, data: ByteArray) {
        val part = File(room, "${f.name}.${System.nanoTime()}")
        part.writeBytes(data)
        if (!part.renameTo(f)) throw IOException("Cache tidak bisa ditulis")
    }

    private fun touch(f: File) {
        f.setLastModified(System.currentTimeMillis())
    }

    private fun trim(fresh: File) {
        val all = room.listFiles() ?: return
        var size = all.sumOf { it.length() }
        val old = System.currentTimeMillis() - 60_000
        for (f in all.sortedBy { it.lastModified() }) {
            if (size <= LIMIT) break
            // Yang baru dipakai mungkin sedang dibaca aplikasi lain.
            if (f == fresh || f.lastModified() > old) continue
            size -= f.length()
            f.delete()
        }
    }

    /** Membuka isinya. Video dibaca sambil jalan, supaya tidak perlu menunggu terunduh semua. */
    fun open(mediaId: Long): ParcelFileDescriptor {
        val r = ref(mediaId)
        kept(mediaId)?.let { return ParcelFileDescriptor.open(it, ParcelFileDescriptor.MODE_READ_ONLY) }
        if (!r.mime.startsWith("video/") || r.size < SMALL_VIDEO) return ParcelFileDescriptor.open(local(mediaId), ParcelFileDescriptor.MODE_READ_ONLY)
        val from = library.nasOpen(mediaId)
        val thread = HandlerThread("nas-video").apply { start() }
        val callback = object : ProxyFileDescriptorCallback() {
            override fun onGetSize() = from.size().toLong()

            override fun onRead(offset: Long, size: Int, data: ByteArray): Int {
                val got = try {
                    from.read(offset.toULong(), size.toUInt())
                } catch (e: SyncException) {
                    throw ErrnoException("read", OsConstants.EIO, e)
                }
                got.copyInto(data)
                return got.size
            }

            override fun onRelease() {
                from.close()
                thread.quitSafely()
            }
        }
        return context.getSystemService(StorageManager::class.java).openProxyFileDescriptor(ParcelFileDescriptor.MODE_READ_ONLY, callback, Handler(thread.looper))
    }

    companion object {
        private const val LIMIT = 1_000_000_000L
        private const val SMALL_VIDEO = 12_000_000L
    }
}

/**
 * Pintu ke [NasFiles] untuk pemutar video, pembaca gambar, dan aplikasi lain yang menerima foto dari menu Bagikan.
 * Aplikasi lain hanya bisa membuka foto yang memang diberikan kepadanya.
 */
class NasProvider : ContentProvider() {
    private val files get() = (context!!.applicationContext as PotretkuApplication).backend.nas

    override fun attachInfo(context: Context, info: ProviderInfo) {
        super.attachInfo(context, info)
        base = Uri.parse("content://${info.authority}")
    }

    override fun onCreate() = true

    private fun ref(uri: Uri): NasRef = files.ref(ContentUris.parseId(uri))

    override fun getType(uri: Uri): String? = runCatching { ref(uri).mime }.getOrNull()

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        if (mode != "r") throw FileNotFoundException("Hanya bisa dibaca")
        return try {
            files.open(ContentUris.parseId(uri))
        } catch (e: FileNotFoundException) {
            throw e
        } catch (e: Exception) {
            throw FileNotFoundException("Belum bisa diambil dari NAS").initCause(e)
        }
    }

    override fun query(uri: Uri, columns: Array<String>?, selection: String?, args: Array<String>?, order: String?): Cursor {
        val r = ref(uri)
        val names = (columns ?: arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)).filter { it == OpenableColumns.DISPLAY_NAME || it == OpenableColumns.SIZE }
        return MatrixCursor(names.toTypedArray(), 1).apply { addRow(names.map { if (it == OpenableColumns.SIZE) r.size else r.name }) }
    }

    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun update(uri: Uri, values: ContentValues?, selection: String?, args: Array<String>?) = 0
    override fun delete(uri: Uri, selection: String?, args: Array<String>?) = 0

    companion object {
        private lateinit var base: Uri

        fun uri(mediaId: Long): Uri = ContentUris.withAppendedId(base, mediaId)
    }
}
