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

    fun today(): Int

    suspend fun timeline(source: Source): Timeline
    suspend fun photo(id: Long): PhotoInfo?
    suspend fun counts(): Counts
    suspend fun folders(): List<FolderInfo>
    suspend fun albums(): List<AlbumInfo>
    suspend fun places(): List<PlaceInfo>
    suspend fun search(query: String): SearchOutcome
    suspend fun suggestions(): List<Suggestion>
    suspend fun mapTree(): MapTree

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

    /** Ketiganya lewat konfirmasi Android. Benar kalau pengguna menyetujui. */
    suspend fun trash(ids: List<Long>): Boolean
    suspend fun restore(ids: List<Long>): Boolean
    suspend fun deleteForever(ids: List<Long>): Boolean

    fun share(ids: List<Long>)
    fun openWith(id: Long)
    fun setAs(id: Long)
    fun requestAccess()
    fun requestLocation()

    fun setting(key: String): String?
    fun putSetting(key: String, value: String)

    @Composable
    fun Video(control: VideoControl, modifier: Modifier)
}
