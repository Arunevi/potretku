package site.potretku.ui

import java.nio.ByteBuffer
import java.nio.ByteOrder

/** Daftar foto dalam bentuk kolom, terbaru lebih dulu. Bentuknya sama dengan `Library.timeline` di inti Rust. */
class Timeline(
    val ids: LongArray,
    val mediaIds: LongArray,
    val days: IntArray,
    val durations: IntArray,
    val colors: IntArray,
    val places: IntArray,
    val ratios: FloatArray,
    val flags: ByteArray,
) {
    val size get() = ids.size
    val isEmpty get() = ids.isEmpty()

    private val index: HashMap<Long, Int> by lazy {
        HashMap<Long, Int>(size * 2).also { m -> for (i in ids.indices) m[ids[i]] = i }
    }

    fun indexOf(id: Long): Int = index[id] ?: -1
    fun isVideo(i: Int) = flags[i].toInt() and FLAG_VIDEO != 0
    fun isFavorite(i: Int) = flags[i].toInt() and FLAG_FAVORITE != 0
    fun isMotion(i: Int) = flags[i].toInt() and FLAG_MOTION != 0

    /** Hanya ada di NAS, jadi isinya diambil lewat jaringan. */
    fun isFar(i: Int) = mediaIds[i] < 0

    /** Masih menunggu dikirim ke NAS. */
    fun isWaiting(i: Int) = flags[i].toInt() and FLAG_WAITING != 0

    /** Sampul yang enak dilihat: favorit dulu, lalu foto biasa. */
    fun best(): Long? = if (isEmpty) null else ids[ids.indices.firstOrNull { isFavorite(it) } ?: ids.indices.firstOrNull { !isVideo(it) } ?: 0]

    fun without(removed: Set<Long>): Timeline = take(ids.indices.filter { ids[it] !in removed }.toIntArray())
    fun reversed(): Timeline = take(IntArray(size) { size - 1 - it })

    internal fun take(keep: IntArray): Timeline {
        return Timeline(
            LongArray(keep.size) { ids[keep[it]] }, LongArray(keep.size) { mediaIds[keep[it]] }, IntArray(keep.size) { days[keep[it]] },
            IntArray(keep.size) { durations[keep[it]] }, IntArray(keep.size) { colors[keep[it]] }, IntArray(keep.size) { places[keep[it]] },
            FloatArray(keep.size) { ratios[keep[it]] }, ByteArray(keep.size) { flags[keep[it]] },
        )
    }

    companion object {
        const val FLAG_VIDEO = 1
        const val FLAG_FAVORITE = 2
        const val FLAG_MOTION = 4
        const val FLAG_GIF = 8
        const val FLAG_WAITING = 16
        val Empty = Timeline(LongArray(0), LongArray(0), IntArray(0), IntArray(0), IntArray(0), IntArray(0), FloatArray(0), ByteArray(0))

        fun unpack(bytes: ByteArray): Timeline {
            val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
            val n = b.getInt()
            fun ints() = IntArray(n).also { b.asIntBuffer().get(it); b.position(b.position() + n * 4) }
            fun longs() = LongArray(n).also { b.asLongBuffer().get(it); b.position(b.position() + n * 8) }
            val ids = longs()
            val media = longs()
            val days = ints()
            val durations = ints()
            val colors = ints()
            val places = ints()
            val ratios = FloatArray(n).also { b.asFloatBuffer().get(it); b.position(b.position() + n * 4) }
            return Timeline(ids, media, days, durations, colors, places, ratios, ByteArray(n).also { b.get(it) })
        }
    }
}

sealed interface Source {
    data object All : Source
    data object Favorites : Source
    data object Videos : Source
    data object Screenshots : Source
    data object Motion : Source
    data object Trash : Source
    data object Archive : Source
    data object Locked : Source
    data class Days(val from: Int, val to: Int) : Source
    data class Smart(val rule: SmartRule) : Source
    data class Folder(val id: Long) : Source
    data class Album(val id: Long) : Source
    data class Place(val id: Long) : Source
    data class Photos(val ids: List<Long>) : Source
    data class Person(val id: Long) : Source
}

/** Aturan album pintar. Di dalam satu kelompok cukup salah satu yang cocok, antar kelompok harus semuanya. */
data class SmartRule(
    val places: List<String> = emptyList(),
    val years: List<Int> = emptyList(),
    val kinds: List<String> = emptyList(),
    /** `PersonInfo.uid`. Berbeda dari kelompok lain, semuanya harus ada di fotonya, kecuali [anyPerson]. */
    val people: List<String> = emptyList(),
    val anyPerson: Boolean = false,
) {
    val isEmpty get() = places.isEmpty() && years.isEmpty() && kinds.isEmpty() && people.isEmpty()
}

data class TripInfo(val name: String, val region: String, val from: Int, val to: Int, val count: Int, val cover: Long, val lat: Double, val lon: Double)
data class MemoryInfo(val title: String, val label: String, val from: Int, val to: Int, val count: Int, val cover: Long)
data class FoundPlace(val name: String, val region: String, val country: String, val lat: Double, val lon: Double)

data class PhotoInfo(
    val id: Long,
    val name: String,
    val path: String,
    val folder: String,
    val mime: String,
    val size: Long,
    val width: Int,
    val height: Int,
    val durationMs: Long,
    /** Waktu lokal pengambilan, detik sejak 1970. */
    val taken: Long,
    val video: Boolean,
    val favorite: Boolean,
    val motion: Boolean,
    val lat: Double? = null,
    val lon: Double? = null,
    val place: String? = null,
    val region: String? = null,
    val country: String? = null,
    val camera: String? = null,
    val lens: String? = null,
    val exposure: List<String> = emptyList(),
    val albums: List<Pair<Long, String>> = emptyList(),
    val archived: Boolean = false,
    val locked: Boolean = false,
    val caption: String? = null,
    /** Letaknya di NAS. Kosong kalau masih di antrean, null kalau tidak ikut dikirim. */
    val nas: String? = null,
    /** Hanya ada di NAS, tidak di HP ini. */
    val far: Boolean = false,
)

data class FolderInfo(val id: Long, val name: String, val path: String, val count: Int, val cover: Long, val hidden: Boolean)
data class AlbumInfo(val id: Long, val name: String, val count: Int, val cover: Long?, val more: List<Long> = emptyList(), val rule: SmartRule? = null)
data class PlaceInfo(
    val id: Long, val name: String, val region: String, val country: String, val count: Int, val cover: Long, val lat: Double, val lon: Double,
)
data class Smart(val count: Int = 0, val cover: Long? = null)
data class Counts(
    val all: Int = 0,
    val favorites: Smart = Smart(),
    val videos: Smart = Smart(),
    val screenshots: Smart = Smart(),
    val motion: Smart = Smart(),
    val trash: Int = 0,
    val archived: Int = 0,
    val locked: Int = 0,
    val located: Int = 0,
    val pending: Int = 0,
)
enum class ChipKind { Date, Place, Type, Album, Text, Person }
data class Chip(val kind: ChipKind, val label: String)
data class SearchOutcome(val chips: List<Chip>, val photos: Timeline)
data class Suggestion(val label: String, val query: String, val cover: Long, val count: Int)

/** Kumpulan foto di peta untuk tiap tingkat zoom, lihat `cluster::Tree::pack` di inti Rust. */
class MapTree(val levels: List<Level>, val order: LongArray) {
    class Level(
        val x: DoubleArray, val y: DoubleArray, val cover: LongArray, val count: IntArray, val parent: IntArray, val start: IntArray,
    ) {
        val size get() = x.size
    }

    companion object {
        val Empty = MapTree(emptyList(), LongArray(0))

        fun unpack(bytes: ByteArray): MapTree {
            val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
            val levels = List(b.getInt()) {
                val n = b.getInt()
                val l = Level(DoubleArray(n), DoubleArray(n), LongArray(n), IntArray(n), IntArray(n), IntArray(n))
                for (i in 0 until n) {
                    l.x[i] = b.getDouble()
                    l.y[i] = b.getDouble()
                    l.cover[i] = b.getLong()
                    l.count[i] = b.getInt()
                    l.parent[i] = b.getInt()
                    l.start[i] = b.getInt()
                    b.getInt()
                }
                l
            }
            return MapTree(levels, LongArray(b.getInt()) { b.getLong() })
        }
    }
}
