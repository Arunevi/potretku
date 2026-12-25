package site.potretku.app

import android.content.ContentResolver
import android.content.ContentUris
import android.content.Context
import android.database.Cursor
import android.net.Uri
import android.os.Bundle
import android.provider.MediaStore
import android.provider.MediaStore.Files.FileColumns
import android.provider.MediaStore.MediaColumns
import java.time.Instant
import java.time.ZoneId
import site.potretku.core.PhotoIndex
import site.potretku.core.MediaItem
import site.potretku.ui.Access

/** Menyalin daftar foto dari Android ke indeks. File fotonya sendiri tidak disentuh. */
class MediaScanner(private val context: Context, private val library: PhotoIndex) {
    private val resolver: ContentResolver = context.contentResolver
    private val files: Uri = MediaStore.Files.getContentUri("external")
    private val onlyMedia = "${FileColumns.MEDIA_TYPE} IN (${FileColumns.MEDIA_TYPE_IMAGE}, ${FileColumns.MEDIA_TYPE_VIDEO})"

    /** Benar kalau ada yang berubah. [onBatch] dipanggil saat sebagian daftar sudah masuk. */
    fun scan(onBatch: () -> Unit = {}): Boolean {
        val version = MediaStore.getVersion(context)
        // Dibaca sebelum memindai, supaya perubahan di tengah pemindaian tidak terlewat.
        val generation = MediaStore.getGeneration(context, MediaStore.VOLUME_EXTERNAL_PRIMARY)
        // Izin bisa berubah saat Potretku mati, dan foto yang baru boleh dilihat tidak tercatat sebagai perubahan oleh Android.
        // Dengan izin sebagian, foto yang dipilih pun bisa berganti kapan saja, jadi selalu dibaca dari awal.
        val access = Permissions.access(context)
        val same = access == Access.Full && library.setting("media.izin") == access.name && library.setting("media.versi") == version
        val since = if (same) library.setting("media.generasi")?.toLongOrNull() ?: -1L else -1L
        var changed = 0
        if (since != generation) {
            val where = if (since < 0) onlyMedia else "$onlyMedia AND ${MediaColumns.GENERATION_MODIFIED} > $since"
            changed += take(where, onBatch)
        }
        val ids = query(arrayOf(MediaColumns._ID), onlyMedia, null)?.use { c -> LongArray(c.count) { c.moveToNext(); c.getLong(0) } } ?: throw silent()
        // Jaring terakhir: yang ada di HP tapi belum tercatat tetap dibaca, walau Android tidak menganggapnya berubah.
        // Foto yang tidak tercatat tidak akan pernah dikirim ke NAS.
        for (some in library.unknown(ids.asList()).chunked(500)) {
            changed += take("$onlyMedia AND ${MediaColumns._ID} IN (${some.joinToString()})", onBatch)
        }
        changed += library.retain(ids.asList()).toInt()
        library.setSetting("media.versi", version)
        library.setSetting("media.izin", access.name)
        library.setSetting("media.generasi", generation.toString())
        return changed > 0
    }

    /** Menyalin semua yang cocok. Mengembalikan jumlah yang berubah. */
    private fun take(where: String, onBatch: () -> Unit): Int = query(COLUMNS, where, "${MediaColumns.DATE_MODIFIED} DESC")?.use { c ->
        var changed = 0
        val read = Reader(c)
        val batch = ArrayList<MediaItem>(BATCH)
        while (c.moveToNext()) {
            batch += read.item()
            if (batch.size == BATCH) {
                changed += library.upsert(batch).toInt()
                batch.clear()
                if (changed > 0) onBatch()
            }
        }
        changed + library.upsert(batch).toInt()
    } ?: throw silent()

    /** Tanpa jawaban, isi galeri belum diketahui. Itu tidak boleh terbaca sebagai "tidak ada foto baru". */
    private fun silent() = IllegalStateException("Android tidak menjawab daftar fotonya")

    /** Isi galeri berbeda setelah izin berubah, jadi pemindaian berikutnya harus dari awal. */
    fun forget() = library.setSetting("media.generasi", "-1")

    private fun query(columns: Array<String>, where: String, order: String?): Cursor? = resolver.query(
        files, columns,
        Bundle().apply {
            putString(ContentResolver.QUERY_ARG_SQL_SELECTION, where)
            if (order != null) putString(ContentResolver.QUERY_ARG_SQL_SORT_ORDER, order)
            putInt(MediaStore.QUERY_ARG_MATCH_TRASHED, MediaStore.MATCH_INCLUDE)
        },
        null,
    )

    private class Reader(private val c: Cursor) {
        private val zone = ZoneId.systemDefault()
        private val id = c.getColumnIndexOrThrow(MediaColumns._ID)
        private val name = c.getColumnIndexOrThrow(MediaColumns.DISPLAY_NAME)
        private val path = c.getColumnIndexOrThrow(MediaColumns.RELATIVE_PATH)
        private val bucketId = c.getColumnIndexOrThrow(MediaColumns.BUCKET_ID)
        private val bucket = c.getColumnIndexOrThrow(MediaColumns.BUCKET_DISPLAY_NAME)
        private val mime = c.getColumnIndexOrThrow(MediaColumns.MIME_TYPE)
        private val size = c.getColumnIndexOrThrow(MediaColumns.SIZE)
        private val width = c.getColumnIndexOrThrow(MediaColumns.WIDTH)
        private val height = c.getColumnIndexOrThrow(MediaColumns.HEIGHT)
        private val orientation = c.getColumnIndexOrThrow(MediaColumns.ORIENTATION)
        private val duration = c.getColumnIndexOrThrow(MediaColumns.DURATION)
        private val taken = c.getColumnIndexOrThrow(MediaColumns.DATE_TAKEN)
        private val modified = c.getColumnIndexOrThrow(MediaColumns.DATE_MODIFIED)
        private val trashed = c.getColumnIndexOrThrow(MediaColumns.IS_TRASHED)
        private val expires = c.getColumnIndexOrThrow(MediaColumns.DATE_EXPIRES)
        private val type = c.getColumnIndexOrThrow(FileColumns.MEDIA_TYPE)

        /** Detik lokal: jam yang tertera di dinding saat foto itu diambil, di zona waktu HP. */
        private fun local(epochSecond: Long) = epochSecond + zone.rules.getOffset(Instant.ofEpochSecond(epochSecond)).totalSeconds

        fun item(): MediaItem {
            val turned = c.getInt(orientation).let { it == 90 || it == 270 }
            val w = c.getInt(width)
            val h = c.getInt(height)
            val video = c.getInt(type) == FileColumns.MEDIA_TYPE_VIDEO
            return MediaItem(
                mediaId = c.getLong(id),
                name = c.getString(name).orEmpty(),
                path = c.getString(path).orEmpty(),
                bucketId = c.getLong(bucketId),
                bucket = c.getString(bucket) ?: "Penyimpanan",
                mime = c.getString(mime) ?: if (video) "video/mp4" else "image/jpeg",
                size = c.getLong(size),
                width = if (turned) h else w,
                height = if (turned) w else h,
                durationMs = if (c.isNull(duration)) 0 else c.getLong(duration),
                takenLocal = if (c.isNull(taken)) null else c.getLong(taken).takeIf { it > 0 }?.let { local(it / 1000) },
                modifiedLocal = local(c.getLong(modified)),
                trashed = c.getInt(trashed) == 1,
                expires = if (c.isNull(expires)) 0 else c.getLong(expires),
            )
        }
    }

    companion object {
        private const val BATCH = 2000
        private val COLUMNS = arrayOf(
            MediaColumns._ID, MediaColumns.DISPLAY_NAME, MediaColumns.RELATIVE_PATH, MediaColumns.BUCKET_ID, MediaColumns.BUCKET_DISPLAY_NAME,
            MediaColumns.MIME_TYPE, MediaColumns.SIZE, MediaColumns.WIDTH, MediaColumns.HEIGHT, MediaColumns.ORIENTATION, MediaColumns.DURATION,
            MediaColumns.DATE_TAKEN, MediaColumns.DATE_MODIFIED, MediaColumns.IS_TRASHED, MediaColumns.DATE_EXPIRES, FileColumns.MEDIA_TYPE,
        )

        /** Nomor negatif berarti fotonya hanya ada di NAS. */
        fun uri(mediaId: Long, video: Boolean): Uri = if (mediaId < 0) NasProvider.uri(mediaId) else
            ContentUris.withAppendedId(if (video) MediaStore.Video.Media.EXTERNAL_CONTENT_URI else MediaStore.Images.Media.EXTERNAL_CONTENT_URI, mediaId)
    }
}
