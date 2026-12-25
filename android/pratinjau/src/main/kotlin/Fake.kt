import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toComposeImageBitmap
import site.potretku.ui.*

/** Isi contoh di memori, supaya seluruh layar bisa dicoba tanpa HP. */
class FakeBackend(override val images: SampleImages, var all: Timeline) : Backend {
    override val revision = mutableIntStateOf(0)
    override val access = mutableStateOf(Access.Full)
    override val locationAccess = mutableStateOf(true)
    override val scan = mutableStateOf<Scan?>(Scan(1200, 48600))
    override val version = "0.1.0"
    override val people = FakePeople(images, all) { revision.intValue++ }
    override val updater = FakeUpdater()
    override val syncer = FakeSyncer()
    val favorites = HashSet<Long>()
    val trashed = LinkedHashSet<Long>()
    val albums = LinkedHashMap<Long, Pair<String, MutableSet<Long>>>().apply {
        put(1, "Keluarga" to (1L..40L step 3).toMutableSet())
        put(2, "Liburan Bali" to (100L..160L).toMutableSet())
    }
    val archived = HashSet<Long>()
    val locked = HashSet<Long>()
    val captions = HashMap<Long, String>()
    val rules = HashMap<Long, SmartRule>()
    private fun matches(i: Int, r: SmartRule) = (r.people.isEmpty() || r.people.count { all.ids[i] in people.photos(it.drop(1).toLong()) }.let { if (r.anyPerson) it > 0 else it == r.people.size }) && (r.places.isEmpty() || PLACES[all.places[i]] in r.places) && (r.years.isEmpty() || java.time.LocalDate.ofEpochDay(all.days[i].toLong()).year in r.years) &&
        ("video" !in r.kinds || all.isVideo(i)) && ("foto" !in r.kinds || !all.isVideo(i)) && ("favorit" !in r.kinds || all.ids[i] in favorites)
    private val prefs = HashMap<String, String>()

    init {
        for (i in 0 until all.size) if (all.isFavorite(i)) favorites += all.ids[i]
    }

    override fun today() = TODAY
    private fun pick(f: (Int) -> Boolean): Timeline {
        val k = (0 until all.size).filter(f).toIntArray()
        return Timeline(
            LongArray(k.size) { all.ids[k[it]] }, LongArray(k.size) { all.ids[k[it]].let { id -> if (id in syncer.far) -id else id } }, IntArray(k.size) { all.days[k[it]] }, IntArray(k.size) { all.durations[k[it]] },
            IntArray(k.size) { all.colors[k[it]] }, IntArray(k.size) { all.places[k[it]] }, FloatArray(k.size) { all.ratios[k[it]] },
            ByteArray(k.size) { (all.flags[k[it]].toInt() and 2.inv() or (if (all.ids[k[it]] in favorites) 2 else 0) or (if (syncer.view.value.status == SyncStatus.Sending && k[it] < 9) 16 else 0)).toByte() },
        )
    }

    override suspend fun timeline(source: Source) = pick { i ->
        val id = all.ids[i]
        (id in trashed) == (source == Source.Trash) && (id in locked) == (source == Source.Locked) && when (source) {
            Source.All -> id !in archived
            Source.Archive -> id in archived
            is Source.Days -> all.days[i] in source.from..source.to
            is Source.Smart -> matches(i, source.rule)
            Source.Favorites -> id in favorites
            Source.Videos -> all.isVideo(i)
            Source.Motion -> all.isMotion(i)
            Source.Screenshots -> i % 40 < 3
            is Source.Album -> rules[source.id]?.let { matches(i, it) } ?: (id in albums[source.id]!!.second)
            is Source.Place -> all.places[i].toLong() == source.id
            is Source.Folder -> i % 5 == source.id.toInt()
            is Source.Photos -> id in source.ids
            is Source.Person -> id in people.photos(source.id)
            else -> true
        }
    }

    override suspend fun photo(id: Long) = info(all, id).copy(favorite = id in favorites, caption = captions[id], archived = id in archived, locked = id in locked, far = id in syncer.far, nas = if (syncer.view.value.status == SyncStatus.Off) null else if (id % 3 == 0L) "" else "2026/12/IMG_$id.jpg")
    override suspend fun counts() = Counts(all.size, Smart(favorites.size), Smart(1810), Smart(902), Smart(311), trashed.size, archived.size, locked.size, 15000, 1200)
    override suspend fun folders() = listOf("Camera", "WhatsApp Images", "Screenshots", "Download", "Instagram").mapIndexed { i, n -> FolderInfo(i.toLong(), n, "DCIM/$n/", 4000 - i * 700, i + 7L, false) }
    override suspend fun albums() = albums.map { (k, v) -> AlbumInfo(k, v.first, v.second.size, v.second.firstOrNull()?.plus(4), v.second.drop(3).take(2), rules[k]) }
    override suspend fun places() = PLACES.map { (k, n) -> PlaceInfo(k.toLong(), n, REGIONS[k]!!, "Indonesia", 4100 - k * 500, k * 31L, SPOTS[k]!!.first, SPOTS[k]!!.second) }
    override suspend fun search(query: String, anyPerson: Boolean): SearchOutcome {
        val who = people.people().filter { it.name.isNotEmpty() && query.contains(it.name, true) }
        if (who.isEmpty()) return example()
        val sets = who.map { people.photos(it.id) }
        return SearchOutcome(who.map { Chip(ChipKind.Person, it.name) }, pick { i -> sets.count { all.ids[i] in it }.let { if (anyPerson) it > 0 else it == sets.size } })
    }
    private fun example() = SearchOutcome(listOf(Chip(ChipKind.Type, "Video"), Chip(ChipKind.Place, "Bandung"), Chip(ChipKind.Date, "2026")), pick { all.isVideo(it) && all.places[it] == 1 })
    override suspend fun suggestions() = places().map { Suggestion(it.name, it.name, it.cover, it.count) } + (2026 downTo 2018).map { Suggestion("$it", "$it", it * 3L, 900) }
    override suspend fun mapTree(from: Int, to: Int) = if (from == Int.MIN_VALUE) tree else sampleTree(pick { all.days[it] in from..to })
    override suspend fun trips() = listOf(TripInfo("Yogyakarta", "", 18000, 18004, 90, 124, -7.8, 110.36), TripInfo("Bali", "", 18600, 18606, 210, 150, -8.5, 115.2), TripInfo("Lombok", "", 19100, 19106, 130, 170, -8.6, 116.4), TripInfo("Labuan Bajo", "", 20000, 20009, 340, 200, -8.49, 119.88))
    override suspend fun memories() = listOf(MemoryInfo("Bali", "2 tahun lalu", 20100, 20106, 60, 41), MemoryInfo("Labuan Bajo", "Desember 2024", 20060, 20066, 70, 77), MemoryInfo("Hari ini", "3 tahun lalu", 19716, 19717, 12, 120), MemoryInfo("Yogyakarta", "Lebaran", 19500, 19504, 44, 160))
    override suspend fun findPlaces(query: String) = PLACES.filter { it.value.contains(query, true) }.map { (k, n) -> FoundPlace(n, REGIONS[k]!!, "Indonesia", SPOTS[k]!!.first, SPOTS[k]!!.second) }
    override suspend fun similar() = listOf(listOf(3L, 4L, 5L), listOf(20L, 21L), listOf(30L, 31L, 32L, 33L))
    override suspend fun createSmartAlbum(name: String, rule: SmartRule): Long { val id = createAlbum(name); rules[id] = rule; albums[id]!!.second += timeline(Source.Smart(rule)).ids.toList(); bump(); return id }
    override suspend fun setAlbumRule(id: Long, name: String, rule: SmartRule) { rules[id] = rule; renameAlbum(id, name) }
    override suspend fun setArchived(ids: List<Long>, on: Boolean) { if (on) archived += ids else archived -= ids.toSet(); bump() }
    override suspend fun setLocked(ids: List<Long>, on: Boolean) { if (on) locked += ids else locked -= ids.toSet(); bump() }
    override suspend fun setCaption(id: Long, text: String) { captions[id] = text; bump() }
    override suspend fun setTaken(ids: List<Long>, taken: List<Long>) = bump()
    override suspend fun setSpots(ids: List<Long>, spots: List<Pair<Double, Double>?>) = bump()
    override suspend fun unlock() = true
    override suspend fun pixels(id: Long, maxPx: Int): Pixels? {
        val i = images.full(id, maxPx) ?: return null
        val a = IntArray(i.width * i.height).also { i.readPixels(it) }
        return Pixels(i.width, i.height, a)
    }

    override fun picture(p: Pixels): androidx.compose.ui.graphics.ImageBitmap {
        val b = java.awt.image.BufferedImage(p.width, p.height, java.awt.image.BufferedImage.TYPE_INT_ARGB)
        b.setRGB(0, 0, p.width, p.height, p.argb, 0, p.width)
        return b.toComposeImageBitmap()
    }

    override suspend fun saveEdit(id: Long, edit: Edit) = true
    override suspend fun mapData() = java.io.File("../ui/src/main/assets/peta.bin").readBytes()
    private val tree by lazy { sampleTree(all) }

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
    override fun share(ids: List<Long>, maxPx: Int?, clean: Boolean) = Unit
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

class FakeUpdater : Updater {
    override val found = mutableStateOf<NewVersion?>(null)
    override val step = mutableStateOf<UpdateStep>(UpdateStep.Idle)
    override val quiet = mutableStateOf(false)
    var permission = true
    override fun asksPermission() = permission
    override fun check() { step.value = UpdateStep.Latest }
    override fun install() { step.value = UpdateStep.Downloading(0.43f) }
    override fun later() { quiet.value = true }
}

val REGIONS = mapOf(1 to "Jawa Barat", 2 to "Jawa Barat", 3 to "DKI Jakarta", 4 to "DI Yogyakarta", 5 to "Bali")
val SPOTS = mapOf(1 to (-6.92 to 107.61), 2 to (-6.81 to 107.62), 3 to (-6.2 to 106.83), 4 to (-7.8 to 110.36), 5 to (-8.51 to 115.26))

/** Pohon kumpulan sederhana, hanya untuk contoh. Yang sungguhan dihitung inti Rust. */
fun sampleTree(t: Timeline): MapTree {
    val r = java.util.Random(9)
    class N(var x: Double, var y: Double, val cover: Long, var count: Int, var parent: Int = 0, var start: Int = 0, val kids: List<Int> = emptyList())
    var cur = (0 until t.size step 3).filter { t.places[it] in SPOTS }.map { i ->
        val (la, lo) = SPOTS[t.places[i]]!!
        N(Mercator.x(lo + r.nextGaussian() * 0.05), Mercator.y(la + r.nextGaussian() * 0.04), t.ids[i], 1)
    }
    val levels = ArrayList<List<N>>()
    for (z in 17 downTo 0) {
        val rad = 76.0 / (512.0 * (1 shl z))
        val next = ArrayList<N>()
        val grid = HashMap<Pair<Int, Int>, MutableList<Int>>()
        cur.forEachIndexed { i, n -> grid.getOrPut((n.x / rad).toInt() to (n.y / rad).toInt()) { ArrayList() } += i }
        val taken = BooleanArray(cur.size)
        for (i in cur.indices.sortedByDescending { cur[it].count }) {
            if (taken[i]) continue
            val c = cur[i]
            val k = ((c.x / rad).toInt() to (c.y / rad).toInt())
            val kids = ArrayList<Int>()
            for (a in -1..1) for (b in -1..1) grid[k.first + a to k.second + b]?.forEach { j ->
                if (!taken[j] && Math.hypot(cur[j].x - c.x, cur[j].y - c.y) <= rad) { taken[j] = true; kids += j }
            }
            val n = kids.sumOf { cur[it].count }
            kids.forEach { cur[it].parent = next.size }
            next += N(kids.sumOf { cur[it].x * cur[it].count } / n, kids.sumOf { cur[it].y * cur[it].count } / n, c.cover, n, kids = kids)
        }
        levels += cur
        cur = next
    }
    levels += cur
    levels.reverse()
    var o = 0
    levels[0].forEach { it.start = o; o += it.count }
    for (z in 0 until levels.size - 1) for (a in levels[z]) { var s = a.start; for (k in a.kids) { levels[z + 1][k].start = s; s += levels[z + 1][k].count } }
    val order = LongArray(o)
    levels.last().forEach { order[it.start] = it.cover }
    return MapTree(levels.dropLast(1).map { l ->
        MapTree.Level(DoubleArray(l.size) { l[it].x }, DoubleArray(l.size) { l[it].y }, LongArray(l.size) { l[it].cover }, IntArray(l.size) { l[it].count }, IntArray(l.size) { l[it].parent }, IntArray(l.size) { l[it].start })
    }, order)
}
