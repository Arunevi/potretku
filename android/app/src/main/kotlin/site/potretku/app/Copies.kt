package site.potretku.app

import android.content.ContentValues
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.media.ExifInterface
import android.net.Uri
import android.provider.MediaStore
import androidx.core.content.FileProvider
import java.io.File
import java.time.LocalDateTime
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.abs
import kotlin.math.min
import kotlin.math.roundToInt
import site.potretku.core.Photo
import site.potretku.ui.Edit
import site.potretku.ui.develop

/** Salinan foto: untuk dibagikan, dan hasil edit. File aslinya tidak pernah disentuh. */
class Copies(private val context: Context, private val images: AndroidImages) {
    private val room = File(context.cacheDir, "bagikan")
    private val resolver = context.contentResolver

    /** Salinan kemarin sudah tidak dibaca aplikasi lain. */
    fun empty() {
        val old = System.currentTimeMillis() - 86_400_000
        room.listFiles()?.filter { it.lastModified() < old }?.forEach { it.deleteRecursively() }
    }

    fun make(p: Photo, maxPx: Int?, clean: Boolean): Pair<Uri, String> {
        val dir = File(room, "${System.nanoTime()}").apply { mkdirs() }
        val source = MediaScanner.uri(p.mediaId, false)
        val stem = p.name.substringBeforeLast('.')
        if (maxPx == null) {
            // Ukuran asli: isi gambarnya disalin utuh, hanya catatan lokasinya yang dibuang.
            val f = File(dir, p.name)
            resolver.openInputStream(source)!!.use { i -> f.outputStream().use { i.copyTo(it) } }
            val done = runCatching {
                val e = ExifInterface(f.path)
                GPS.forEach { e.setAttribute(it, null) }
                e.setAttribute(ExifInterface.TAG_XMP, null)
                e.saveAttributes()
                ExifInterface(f.path).let { !it.getLatLong(FloatArray(2)) && it.getAttribute(ExifInterface.TAG_GPS_LATITUDE) == null }
            }.getOrDefault(false)
            if (done) return share(f) to p.mime
            f.delete()
        }
        val b = images.editable(source, maxPx ?: Int.MAX_VALUE, AREA)
        val f = File(dir, "$stem.jpg")
        f.outputStream().use { b.compress(Bitmap.CompressFormat.JPEG, 90, it) }
        b.recycle()
        note(f, p, !clean)
        return share(f) to "image/jpeg"
    }

    private fun share(f: File) = FileProvider.getUriForFile(context, "${context.packageName}.berkas", f)

    /** Tanggal, kamera, dan bila boleh lokasinya, ditulis lagi ke salinan yang disandikan ulang. */
    private fun note(f: File, p: Photo, place: Boolean) = runCatching {
        ExifInterface(f.path).apply {
            val t = LocalDateTime.ofEpochSecond(p.takenLocal, 0, ZoneOffset.UTC).format(DateTimeFormatter.ofPattern("yyyy:MM:dd HH:mm:ss", Locale.ROOT))
            setAttribute(ExifInterface.TAG_DATETIME_ORIGINAL, t)
            setAttribute(ExifInterface.TAG_DATETIME, t)
            p.camera?.let { setAttribute(ExifInterface.TAG_MODEL, it) }
            val (lat, lon) = p.lat to p.lon
            if (place && lat != null && lon != null) {
                setAttribute(ExifInterface.TAG_GPS_LATITUDE, degrees(lat))
                setAttribute(ExifInterface.TAG_GPS_LATITUDE_REF, if (lat < 0) "S" else "N")
                setAttribute(ExifInterface.TAG_GPS_LONGITUDE, degrees(lon))
                setAttribute(ExifInterface.TAG_GPS_LONGITUDE_REF, if (lon < 0) "W" else "E")
            }
            saveAttributes()
        }
    }

    private fun degrees(v: Double): String {
        val a = abs(v)
        val m = (a - a.toInt()) * 60
        return "${a.toInt()}/1,${m.toInt()}/1,${((m - m.toInt()) * 60 * 10_000).roundToInt()}/10000"
    }

    fun save(p: Photo, e: Edit) {
        val b = images.editable(MediaScanner.uri(p.mediaId, false), Int.MAX_VALUE, AREA)
        val look = e.total
        if (!look.isNeutral) {
            val rows = 96
            val src = IntArray(b.width * rows)
            val dst = IntArray(b.width * rows)
            var y = 0
            while (y < b.height) {
                val n = min(rows, b.height - y)
                b.getPixels(src, 0, b.width, 0, y, b.width, n)
                develop(src, dst, b.width, n, look, y, b.height)
                b.setPixels(dst, 0, b.width, 0, y, b.width, n)
                y += n
            }
        }
        val done = shape(b, e)
        val f = File.createTempFile("edit", ".jpg", context.cacheDir)
        try {
            f.outputStream().use { done.compress(Bitmap.CompressFormat.JPEG, 94, it) }
            note(f, p, true)
            val name = p.name.substringBeforeLast('.').removeSuffix("_edit") + "_edit.jpg"
            // Android hanya mengizinkan foto baru di dua folder ini.
            val dir = p.path.takeIf { it.startsWith("DCIM/") || it.startsWith("Pictures/") } ?: "Pictures/Potretku/"
            val values = ContentValues().apply {
                put(MediaStore.MediaColumns.DISPLAY_NAME, name)
                put(MediaStore.MediaColumns.MIME_TYPE, "image/jpeg")
                put(MediaStore.MediaColumns.RELATIVE_PATH, dir)
                put(MediaStore.MediaColumns.IS_PENDING, 1)
            }
            val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)!!
            try {
                resolver.openOutputStream(uri)!!.use { o -> f.inputStream().use { it.copyTo(o) } }
                resolver.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
            } catch (x: Throwable) {
                // Hanya file setengah jadi buatan sendiri yang dibuang.
                resolver.delete(uri, null, null)
                throw x
            }
        } finally {
            f.delete()
            done.recycle()
        }
    }

    /** Sama dengan gambar di layar editor: dibalik, diputar, diluruskan, lalu dipotong. */
    private fun shape(b: Bitmap, e: Edit): Bitmap {
        if (e.turns == 0 && !e.flip && e.tilt == 0f && e.crop.width == 1f && e.crop.height == 1f) return b
        val (w, h) = if (e.turns % 2 == 0) b.width to b.height else b.height to b.width
        val left = (e.crop.left * w).roundToInt()
        val top = (e.crop.top * h).roundToInt()
        val out = Bitmap.createBitmap((e.crop.width * w).roundToInt().coerceIn(1, w), (e.crop.height * h).roundToInt().coerceIn(1, h), Bitmap.Config.ARGB_8888)
        val m = Matrix().apply {
            postTranslate(-b.width / 2f, -b.height / 2f)
            if (e.flip) postScale(-1f, 1f)
            postRotate(e.turns * 90f)
            val k = e.fill(w / h.toFloat())
            postScale(k, k)
            postRotate(e.tilt)
            postTranslate(w / 2f - left, h / 2f - top)
        }
        Canvas(out).drawBitmap(b, m, Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG))
        b.recycle()
        return out
    }

    private companion object {
        /** Kira-kira 24 megapiksel, supaya memori HP cukup untuk dua salinan. */
        const val AREA = 24_000_000L
        val GPS = listOf(
            ExifInterface.TAG_GPS_LATITUDE, ExifInterface.TAG_GPS_LATITUDE_REF, ExifInterface.TAG_GPS_LONGITUDE, ExifInterface.TAG_GPS_LONGITUDE_REF,
            ExifInterface.TAG_GPS_ALTITUDE, ExifInterface.TAG_GPS_ALTITUDE_REF, ExifInterface.TAG_GPS_TIMESTAMP, ExifInterface.TAG_GPS_DATESTAMP, ExifInterface.TAG_GPS_PROCESSING_METHOD,
            ExifInterface.TAG_GPS_AREA_INFORMATION, ExifInterface.TAG_GPS_DEST_LATITUDE, ExifInterface.TAG_GPS_DEST_LATITUDE_REF, ExifInterface.TAG_GPS_DEST_LONGITUDE, ExifInterface.TAG_GPS_DEST_LONGITUDE_REF,
            ExifInterface.TAG_GPS_IMG_DIRECTION, ExifInterface.TAG_GPS_IMG_DIRECTION_REF, ExifInterface.TAG_GPS_SPEED, ExifInterface.TAG_GPS_SPEED_REF,
        )
    }
}
