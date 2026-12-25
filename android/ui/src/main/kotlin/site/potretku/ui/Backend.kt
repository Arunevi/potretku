package site.potretku.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.ui.Modifier

enum class Access {
    /** Belum diminta atau ditolak. */
    None,

    /** Android 14 ke atas: pengguna hanya memilih sebagian foto. */
    Partial,
    Full,
}

data class Scan(val left: Int, val total: Int)

/** Semua yang dibutuhkan tampilan dari perangkat. Di HP isinya inti Rust dan MediaStore. */
interface Backend {
    val images: ImageSource

    /** Naik setiap indeks berubah. */
    val revision: State<Int>
    val access: State<Access>

    /** Izin lokasi foto. Tanpa ini layar Tempat kosong. */
    val locationAccess: State<Boolean>

    /** Pembacaan lokasi foto yang sedang jalan, atau null. */
    val scan: State<Scan?>
    val version: String
    val people: PeopleBackend
    val updater: Updater
    val syncer: Syncer

    fun today(): Int

    suspend fun timeline(source: Source): Timeline
    suspend fun photo(id: Long): PhotoInfo?
    suspend fun counts(): Counts
    suspend fun folders(): List<FolderInfo>
    suspend fun albums(): List<AlbumInfo>
    suspend fun places(): List<PlaceInfo>

    /** Dengan [anyPerson], foto cukup berisi salah satu orang yang disebut. */
    suspend fun search(query: String, anyPerson: Boolean = false): SearchOutcome
    suspend fun suggestions(): List<Suggestion>
    /** Hanya foto yang diambil dalam rentang hari ini. */
    suspend fun mapTree(from: Int = Int.MIN_VALUE, to: Int = Int.MAX_VALUE): MapTree

    /** Perjalanan jauh dari rumah, yang paling lama lebih dulu. */
    suspend fun trips(): List<TripInfo>
    suspend fun memories(): List<MemoryInfo>
    suspend fun findPlaces(query: String): List<FoundPlace>

    /** Jepretan beruntun yang mirip. */
    suspend fun similar(): List<List<Long>>

    /** Isi peta.bin. */
    suspend fun mapData(): ByteArray

    suspend fun setFavorite(ids: List<Long>, on: Boolean)
    suspend fun createAlbum(name: String): Long
    suspend fun renameAlbum(id: Long, name: String)
    suspend fun deleteAlbum(id: Long)
    suspend fun setAlbumCover(album: Long, photo: Long)
    suspend fun addToAlbum(album: Long, ids: List<Long>): Int
    suspend fun removeFromAlbum(album: Long, ids: List<Long>)
    suspend fun setFolderHidden(id: Long, hidden: Boolean)
    suspend fun createSmartAlbum(name: String, rule: SmartRule): Long
    suspend fun setAlbumRule(id: Long, name: String, rule: SmartRule)
    suspend fun setArchived(ids: List<Long>, on: Boolean)
    suspend fun setLocked(ids: List<Long>, on: Boolean)
    suspend fun setCaption(id: Long, text: String)

    /** Hanya mengubah catatan di Potretku, bukan file fotonya. */
    suspend fun setTaken(ids: List<Long>, taken: List<Long>)
    suspend fun setSpots(ids: List<Long>, spots: List<Pair<Double, Double>?>)

    /** Ketiganya lewat konfirmasi Android. Benar kalau pengguna menyetujui. */
    suspend fun trash(ids: List<Long>): Boolean
    suspend fun restore(ids: List<Long>): Boolean
    suspend fun deleteForever(ids: List<Long>): Boolean

    /** Sidik jari, wajah, atau kunci layar HP. */
    suspend fun unlock(): Boolean

    /** [maxPx] mengecilkan salinannya, [clean] membuang lokasi. File aslinya tidak berubah. */
    fun share(ids: List<Long>, maxPx: Int? = null, clean: Boolean = false)

    /** Piksel foto yang sudah tegak, untuk diedit. */
    suspend fun pixels(id: Long, maxPx: Int): Pixels?
    fun picture(p: Pixels): androidx.compose.ui.graphics.ImageBitmap

    /** Menyimpan hasil edit sebagai foto baru di sebelah aslinya. */
    suspend fun saveEdit(id: Long, edit: Edit): Boolean
    fun openWith(id: Long)
    fun setAs(id: Long)
    fun requestAccess()
    fun requestLocation()

    fun setting(key: String): String?
    fun putSetting(key: String, value: String)

    @Composable
    fun Video(control: VideoControl, modifier: Modifier)
}
