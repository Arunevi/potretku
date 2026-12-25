package site.potretku.ui

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.launch

enum class Tab(val label: String, val glyph: Glyph) {
    Photos("Foto", Glyph.Photos),
    Places("Tempat", Glyph.Places),
    People("Orang", Glyph.People),
    Albums("Album", Glyph.Albums),
}

sealed interface Route {
    /** [cover] menampilkan sampul besar di atas grid. */
    data class Grid(val source: Source, val title: String, val album: Long? = null, val cover: Long? = null) : Route

    /** Semua foto satu orang. [face] dipakai selagi datanya dimuat. */
    data class Person(val id: Long, val face: FaceRef? = null) : Route

    /** Memilih foto untuk satu album. */
    data class PickFor(val album: Long, val name: String) : Route
    data object Locked : Route
    data object Similar : Route
    data object Search : Route
    data object Settings : Route
    data object Sync : Route
    data object Folders : Route
    data object AllPlaces : Route
}

/** Satu halaman di atas menu utama. */
@Stable
class Page(val route: Route, val from: androidx.compose.ui.geometry.Rect? = null) {
    var leaving by mutableStateOf(false)

    /** 0 di luar layar, 1 terbuka penuh. */
    var shown by mutableFloatStateOf(0f)

    /** Sampul yang terbang dari kartunya, 1 berarti sudah mendarat. */
    var landed by mutableFloatStateOf(if (from == null) 1f else 0f)

    /** Isinya belum digulir, jadi sampulnya masih terlihat. */
    var atTop by mutableStateOf(true)

    /** Tertarik gerakan Kembali yang belum dilepas. */
    var pull by mutableFloatStateOf(0f)
}

@Stable
class AppState(val backend: Backend, val scope: CoroutineScope) {
    var tab by mutableStateOf(Tab.Photos)
    val pages = mutableStateListOf<Page>()
    val selection = Selection()
    val overlays = Overlays()
    var viewer by mutableStateOf<ViewerState?>(null)
        private set
    var story by mutableStateOf<Story?>(null)
    var editing by mutableStateOf<EditorState?>(null)
    private var viewerOwner: Any? = null

    var theme by mutableStateOf(ThemeChoice.entries.find { it.key == backend.setting("tema") } ?: ThemeChoice.System)
        private set
    var accent by mutableStateOf(Accent.entries.find { it.key == backend.setting("aksen") } ?: Accent.Kesumba)
        private set
    var density by mutableStateOf(Density5.entries.find { it.name == backend.setting("kerapatan") } ?: Density5.Day)
        private set
    var gridStyle by mutableStateOf(GridStyle(backend.setting("kotak") == "1", backend.setting("lega") == "1"))
        private set
    var calm by mutableStateOf(backend.setting("tenang") == "1")
        private set

    var memories by mutableStateOf(backend.setting("kilas") != "0")
        private set

    fun changeMemories(on: Boolean) {
        memories = on
        backend.putSetting("kilas", if (on) "1" else "0")
    }

    var placeNames by mutableStateOf<Map<Int, String>>(emptyMap())
    var barHidden by mutableStateOf(false)

    /** Orang yang sedang dipilih untuk digabung, null kalau tidak sedang memilih. */
    var merging by mutableStateOf<Set<Long>?>(null)

    /** Kartu di layar Tempat yang masih terbuka, ditutup lebih dulu oleh tombol Kembali. */
    var closeCard by mutableStateOf<(() -> Unit)?>(null)

    /** Folder terkunci sedang terbuka. Tertutup lagi begitu aplikasi ditinggal. */
    var unlocked by mutableStateOf(false)

    fun lockAgain() {
        if (!unlocked) return
        unlocked = false
        selection.clear()
        overlays.sheets.clear()
        viewer = null
        viewerOwner = null
        story = null
        editing = null
    }

    /** Nama orang menurut nomornya, untuk menu foto. */
    var personNames = emptyMap<Long, String>()

    /** Letak potret besar di halaman orang, tujuan potret yang terbang. */
    var portraitTop = 0f

    var smartAlbums by mutableStateOf<Set<Long>>(emptySet())
    private val mapData = scope.async(Dispatchers.Default, CoroutineStart.LAZY) { MapData(backend.mapData()) }

    suspend fun map(): MapData = mapData.await()

    /** Kota yang diminta tampil di peta, dari panel info foto. */
    var mapTarget by mutableStateOf<Pair<Double, Double>?>(null)
    val grids = mutableStateMapOf<Any, GridState>()

    fun changeTheme(t: ThemeChoice) {
        theme = t
        backend.putSetting("tema", t.key)
    }

    fun changeAccent(a: Accent) {
        accent = a
        backend.putSetting("aksen", a.key)
    }

    fun changeDensity(d: Density5) {
        density = d
        backend.putSetting("kerapatan", d.name)
    }

    fun changeStyle(s: GridStyle) {
        gridStyle = s
        backend.putSetting("kotak", if (s.square) "1" else "0")
        backend.putSetting("lega", if (s.roomy) "1" else "0")
    }

    fun changeCalm(on: Boolean) {
        calm = on
        backend.putSetting("tenang", if (on) "1" else "0")
    }

    fun push(r: Route, from: androidx.compose.ui.geometry.Rect? = null) {
        selection.clear()
        pages += Page(r, from?.takeIf { it.width > 1f && ((r as? Route.Grid)?.cover != null || r is Route.Person) })
    }

    /** Dibuka dari kode QR atau notifikasi, jadi foto yang sedang tampil ditutup dulu. Editan yang belum disimpan tidak diganggu. */
    fun openSync() {
        overlays.back()
        if (editing == null) {
            story = null
            viewer = null
        }
        if (pages.lastOrNull { !it.leaving }?.route != Route.Sync) push(Route.Sync)
    }

    /** Gerakan Kembali dari tepi layar, 0 sampai 1. Halaman teratas ikut bergeser. */
    fun backGesture(p: Float) {
        val covered = overlays.sheets.any { !it.leaving } || overlays.menu != null || viewer != null || story != null || editing != null || selection.active
        val top = pages.lastOrNull { !it.leaving } ?: return
        if (!covered || p == 0f) top.pull = p
    }

    fun pick(t: Tab) {
        selection.clear()
        merging = null
        barHidden = false
        if (tab == t) grids[Source.All]?.takeIf { t == Tab.Photos }?.toTop()
        tab = t
    }

    /** Tombol Kembali. Salah kalau tidak ada lagi yang bisa ditutup. */
    fun back(): Boolean {
        when {
            overlays.back() -> Unit
            editing != null -> editing?.leave(overlays)
            story != null -> story?.leaving = true
            viewer != null -> viewer?.back()
            selection.active -> selection.clear()
            pages.any { !it.leaving } -> pages.last { !it.leaving }.leaving = true
            merging != null -> merging = null
            tab == Tab.Places && closeCard != null -> closeCard?.invoke()
            tab != Tab.Photos -> pick(Tab.Photos)
            else -> return false
        }
        return true
    }

    val canGoBack get() = overlays.menu != null || editing != null || story != null || overlays.sheets.any { !it.leaving } || viewer != null || selection.active || pages.any { !it.leaving } || tab != Tab.Photos

    // --- Penampil ---

    /**
     * Membuka foto ke-[index] dari [t]. [cell] memberi letak foto di layar asal, [owner] dipakai
     * supaya penampil ikut saat isi layar asalnya berubah.
     */
    fun openViewer(owner: Any, t: Timeline, index: Int, reduce: Boolean, cell: (Long, Boolean) -> androidx.compose.ui.geometry.Rect?, onHide: (Long) -> Unit) {
        if (viewer != null || t.isEmpty) return
        viewerOwner = owner
        viewer = ViewerState(t, index, scope, backend.images, cell, onHide, {
            viewer = null
            viewerOwner = null
        }, reduce)
    }

    fun openViewer(grid: GridState, index: Int, topClear: Float, bottomClear: Float, reduce: Boolean) =
        openViewer(grid, grid.timeline, index, reduce, { id, reveal -> grid.cellRect(id, reveal, topClear, bottomClear) }) { grid.hidden = it }

    /** Dipanggil saat isi layar asal berubah. */
    fun sourceChanged(owner: Any, t: Timeline) {
        val v = viewer ?: return
        if (viewerOwner !== owner || v.submit(t)) return
        (owner as? GridState)?.hidden = -1L
        viewer = null
        viewerOwner = null
    }

    fun gridChanged(grid: GridState) = sourceChanged(grid, grid.timeline)

    // --- Cerita ---

    fun playMemory(m: MemoryInfo, at: androidx.compose.ui.geometry.Rect) = scope.launch {
        val t = backend.timeline(Source.Days(m.from, m.to))
        if (!t.isEmpty) story = Story(t.reversed(), m.title, "${m.label}  ·  ${Fmt.span(m.from, m.to)}", at, onAll = {
            push(Route.Grid(Source.Days(m.from, m.to), m.title, cover = m.cover))
        })
    }

    fun play(t: Timeline, title: String, sub: String? = null, start: Int = 0, onClose: (Long) -> Unit = {}) {
        if (!t.isEmpty) story = Story(t, title, sub, null, start, onClose = onClose)
    }

    // --- Tindakan pada foto ---

    private fun many(n: Int) = if (n == 1) "1 foto" else "${Fmt.number(n)} foto"

    /** Mengubah sesuatu yang bisa diurungkan, lalu mengabari hasilnya. */
    private fun change(text: String, glyph: Glyph, undo: (suspend () -> Unit)?, run: suspend () -> Unit) = scope.launch {
        run()
        selection.clear()
        overlays.say(text, glyph, if (undo != null) "Urungkan" else null) { scope.launch { undo?.invoke() } }
    }

    fun toggleFavorite(ids: List<Long>, allFavorite: Boolean, quiet: Boolean = false) {
        if (quiet) {
            scope.launch { backend.setFavorite(ids, !allFavorite) }
        } else {
            change(if (allFavorite) "${many(ids.size)} keluar dari favorit" else "${many(ids.size)} jadi favorit", Glyph.Heart, { backend.setFavorite(ids, allFavorite) }) { backend.setFavorite(ids, !allFavorite) }
        }
    }

    fun archive(ids: List<Long>, on: Boolean) =
        change(if (on) "${many(ids.size)} diarsipkan, tidak tampil di Foto" else "${many(ids.size)} kembali ke Foto", Glyph.Archive, { backend.setArchived(ids, !on) }) { backend.setArchived(ids, on) }

    fun lock(ids: List<Long>, on: Boolean) =
        change(if (on) "${many(ids.size)} masuk folder terkunci" else "${many(ids.size)} keluar dari folder terkunci", Glyph.Lock, { backend.setLocked(ids, !on) }) { backend.setLocked(ids, on) }

    /** Foto pertama mendapat waktu [taken], yang lain bergeser sama jauhnya. */
    fun setTaken(ids: List<Long>, taken: Long) = scope.launch {
        val old = ids.mapNotNull { id -> backend.photo(id)?.let { id to it.taken } }
        val shift = taken - (old.firstOrNull()?.second ?: return@launch)
        val keys = old.map { it.first }
        change("Tanggal ${many(ids.size)} diubah ke ${Fmt.fullDate(taken).substringAfter(", ")}", Glyph.Calendar, { backend.setTaken(keys, old.map { it.second }) }) { backend.setTaken(keys, old.map { it.second + shift }) }
    }

    fun setPlace(ids: List<Long>, p: FoundPlace?) = scope.launch {
        val old = ids.mapNotNull { id -> backend.photo(id)?.let { id to if (it.lat != null && it.lon != null) it.lat to it.lon else null } }
        val keys = old.map { it.first }
        change(if (p == null) "Lokasi ${many(ids.size)} dihapus dari Potretku" else "Lokasi ${many(ids.size)} diubah ke ${p.name}", Glyph.Places, { backend.setSpots(keys, old.map { it.second }) }) {
            backend.setSpots(keys, keys.map { p?.let { it.lat to it.lon } })
        }
    }

    /** Menjalankan [run] setelah file asli yang hanya ada di NAS diambil. */
    fun whole(ids: List<Long>, run: () -> Unit) = scope.launch {
        val far = backend.syncer.onlyOnNas(ids)
        if (far.isNotEmpty()) {
            overlays.say("Mengambil ${many(far.size)} dari NAS", Glyph.Far)
            backend.syncer.fetch(far)?.let {
                overlays.say(it, Glyph.Far)
                return@launch
            }
        }
        run()
    }

    fun trash(ids: List<Long>) = scope.launch {
        val far = backend.syncer.onlyOnNas(ids)
        if (far.isEmpty()) {
            trash(emptyList(), ids)
            return@launch
        }
        val here = ids - far.toSet()
        overlays.confirm(
            if (here.isEmpty()) "Buang ${many(far.size)} dari NAS?" else "Buang ${many(ids.size)}?",
            "${if (here.isEmpty()) "Tidak ada di HP ini, jadi" else "${many(far.size)} hanya ada di NAS, jadi"} dipindahkan ke tempat sampah NAS dan hilang dari semua perangkat. " +
                "Bisa dikembalikan dari halaman Sync ke NAS sebelum dihapus selamanya." + if (here.isEmpty()) "" else " Sisanya hanya dibuang dari HP ini.",
            "Buang", true,
        ) { scope.launch { trash(far, here) } }
    }

    private suspend fun trash(far: List<Long>, here: List<Long>) {
        val safe = if (here.isEmpty()) 0 else backend.syncer.safeCount(here)
        // Android bisa bertanya lagi untuk foto di HP. Kalau ditolak, yang di NAS juga tidak disentuh.
        if (here.isNotEmpty() && !backend.trash(here)) return
        val r = if (far.isEmpty()) null else backend.syncer.dropFromNas(far)
        selection.clear()
        val said = buildList {
            if (here.isNotEmpty()) add("${many(here.size)} masuk sampah, bisa dipulihkan 30 hari" + if (safe == here.size) ". Salinan di NAS tetap ada" else "")
            if (r != null && r.done > 0) add("${many(r.done)} masuk tempat sampah NAS")
            r?.problem?.let { add(if (r.done > 0) "Sisanya tidak: $it" else it) }
        }
        if (here.isEmpty() && r?.done == 0) {
            overlays.say(r.problem ?: "Belum ada yang dibuang", Glyph.Nas)
            return
        }
        overlays.say(said.joinToString(". ") { it.trimEnd('.') } + ".", Glyph.Trash, "Urungkan") {
            scope.launch {
                if (here.isNotEmpty()) backend.restore(here)
                if (r != null && r.done > 0) backend.syncer.restoreOnNas(r.keys)?.let { overlays.say(it, Glyph.Nas) }
            }
        }
    }

    fun restore(ids: List<Long>) = scope.launch {
        if (!backend.restore(ids)) return@launch
        selection.clear()
        overlays.say("${many(ids.size)} dipulihkan", Glyph.Restore)
    }

    fun deleteForever(ids: List<Long>) = scope.launch {
        if (!backend.deleteForever(ids)) return@launch
        selection.clear()
        overlays.say("${many(ids.size)} dihapus selamanya", Glyph.Trash)
    }

    fun addTo(album: Long, name: String, ids: List<Long>) = scope.launch {
        val n = backend.addToAlbum(album, ids)
        selection.clear()
        overlays.say(if (n == 0) "Semuanya sudah ada di $name" else "${many(n)} masuk ke $name", Glyph.Albums)
    }

    fun removeFrom(album: Long, ids: List<Long>) =
        change("${many(ids.size)} dikeluarkan dari album", Glyph.Albums, { backend.addToAlbum(album, ids) }) { backend.removeFromAlbum(album, ids) }

    fun setCover(album: Long, photo: Long) = scope.launch {
        backend.setAlbumCover(album, photo)
        overlays.say("Sampul album diganti", Glyph.Pin)
    }

    fun newAlbum(ids: List<Long> = emptyList()) = overlays.ask("Album baru", "Misalnya Akhir pekan", "Buat") { name ->
        scope.launch {
            val id = backend.createAlbum(name)
            if (ids.isEmpty()) {
                push(Route.Grid(Source.Album(id), name, id))
                push(Route.PickFor(id, name))
            } else {
                addTo(id, name, ids)
            }
        }
    }

    /** Judul halaman album ikut berganti tanpa membuka ulang halamannya. */
    fun retitle(album: Long, name: String) {
        val at = pages.indexOfLast { (it.route as? Route.Grid)?.album == album }
        if (at < 0) return
        val old = pages[at].route as Route.Grid
        pages[at] = Page(old.copy(title = name)).also { it.shown = 1f }
    }

    fun edit(id: Long) {
        editing = EditorState(id, this)
    }

    fun showOnMap(lat: Double, lon: Double) {
        viewer?.close()
        pages.forEach { it.leaving = true }
        mapTarget = lat to lon
        pick(Tab.Places)
    }
}
