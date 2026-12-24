import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import site.potretku.ui.*

/** Isi contoh di memori, supaya seluruh layar bisa dicoba tanpa HP. */
class FakeBackend(override val images: SampleImages, var all: Timeline) : Backend {
    override val revision = mutableIntStateOf(0)
    override val access = mutableStateOf(Access.Full)
    override val locationAccess = mutableStateOf(true)
    override val scan = mutableStateOf<Scan?>(Scan(1200, 48600))
    override val version = "0.1.0"
    val favorites = HashSet<Long>()
    val trashed = LinkedHashSet<Long>()
    val albums = LinkedHashMap<Long, Pair<String, MutableSet<Long>>>().apply {
        put(1, "Keluarga" to (1L..40L step 3).toMutableSet())
        put(2, "Liburan Bali" to (100L..160L).toMutableSet())
    }
    private val prefs = HashMap<String, String>()

    init {
        for (i in 0 until all.size) if (all.isFavorite(i)) favorites += all.ids[i]
    }

    override fun today() = TODAY
    private fun pick(f: (Int) -> Boolean): Timeline {
        val k = (0 until all.size).filter(f).toIntArray()
        return Timeline(
            LongArray(k.size) { all.ids[k[it]] }, LongArray(k.size) { all.ids[k[it]] }, IntArray(k.size) { all.days[k[it]] }, IntArray(k.size) { all.durations[k[it]] },
            IntArray(k.size) { all.colors[k[it]] }, IntArray(k.size) { all.places[k[it]] }, FloatArray(k.size) { all.ratios[k[it]] },
            ByteArray(k.size) { (all.flags[k[it]].toInt() and 2.inv() or (if (all.ids[k[it]] in favorites) 2 else 0)).toByte() },
        )
    }

    override suspend fun timeline(source: Source) = pick { i ->
        val id = all.ids[i]
        (id in trashed) == (source == Source.Trash) && when (source) {
            Source.Favorites -> id in favorites
            Source.Videos -> all.isVideo(i)
            Source.Motion -> all.isMotion(i)
            Source.Screenshots -> i % 40 < 3
            is Source.Album -> id in albums[source.id]!!.second
            is Source.Place -> all.places[i].toLong() == source.id
            is Source.Folder -> i % 5 == source.id.toInt()
            is Source.Photos -> id in source.ids
            else -> true
        }
    }

    override suspend fun photo(id: Long) = info(all, id).copy(favorite = id in favorites)
    override suspend fun counts() = Counts(all.size, Smart(favorites.size), Smart(1810), Smart(902), Smart(311), trashed.size, 15000, 1200)
    override suspend fun folders() = listOf("Camera", "WhatsApp Images", "Screenshots", "Download", "Instagram").mapIndexed { i, n -> FolderInfo(i.toLong(), n, "DCIM/$n/", 4000 - i * 700, i + 7L, false) }
    override suspend fun albums() = albums.map { (k, v) -> AlbumInfo(k, v.first, v.second.size, v.second.firstOrNull()?.plus(4)) }
    override suspend fun places() = PLACES.map { (k, n) -> PlaceInfo(k.toLong(), n, REGIONS[k]!!, "Indonesia", 4100 - k * 500, k * 31L, SPOTS[k]!!.first, SPOTS[k]!!.second) }
    override suspend fun search(query: String) = SearchOutcome(listOf(Chip(ChipKind.Type, "Video"), Chip(ChipKind.Place, "Bandung"), Chip(ChipKind.Date, "2026")), pick { all.isVideo(it) && all.places[it] == 1 })
    override suspend fun suggestions() = places().map { Suggestion(it.name, it.name, it.cover, it.count) } + (2026 downTo 2018).map { Suggestion("$it", "$it", it * 3L, 900) }
    override suspend fun mapTree() = MapTree.Empty

    private fun bump() { revision.intValue++ }
    override suspend fun setFavorite(ids: List<Long>, on: Boolean) { if (on) favorites += ids else favorites -= ids.toSet(); bump() }
    override suspend fun createAlbum(name: String): Long { val id = albums.size + 1L; albums[id] = name to mutableSetOf(); bump(); return id }
    override suspend fun renameAlbum(id: Long, name: String) { albums[id] = name to albums[id]!!.second; bump() }
    override suspend fun deleteAlbum(id: Long) { albums.remove(id); bump() }
    override suspend fun setAlbumCover(album: Long, photo: Long) = Unit
    override suspend fun addToAlbum(album: Long, ids: List<Long>): Int { val a = albums[album]!!.second; val n = ids.count(a::add); bump(); return n }
    override suspend fun removeFromAlbum(album: Long, ids: List<Long>) { albums[album]!!.second -= ids.toSet(); bump() }
    override suspend fun setFolderHidden(id: Long, hidden: Boolean) = bump()
    override suspend fun trash(ids: List<Long>): Boolean { trashed += ids; bump(); return true }
    override suspend fun restore(ids: List<Long>): Boolean { trashed -= ids.toSet(); bump(); return true }
    override suspend fun deleteForever(ids: List<Long>) = restore(ids)
    override fun share(ids: List<Long>) = Unit
    override fun openWith(id: Long) = Unit
    override fun setAs(id: Long) = Unit
    override fun requestAccess() = Unit
    override fun requestLocation() = Unit
    override fun setting(key: String) = prefs[key]
    override fun putSetting(key: String, value: String) { prefs[key] = value }

    @Composable
    override fun Video(control: VideoControl, modifier: Modifier) {
        LaunchedEffect(control) { control.duration = 34_000; control.position = 9_000 }
    }
}

val REGIONS = mapOf(1 to "Jawa Barat", 2 to "Jawa Barat", 3 to "DKI Jakarta", 4 to "DI Yogyakarta", 5 to "Bali")
val SPOTS = mapOf(1 to (-6.92 to 107.61), 2 to (-6.81 to 107.62), 3 to (-6.2 to 106.83), 4 to (-7.8 to 110.36), 5 to (-8.51 to 115.26))
