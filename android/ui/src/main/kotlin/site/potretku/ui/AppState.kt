package site.potretku.ui

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

enum class Tab(val label: String, val glyph: Glyph) {
    Photos("Foto", Glyph.Photos),
    Places("Tempat", Glyph.Places),
    Albums("Album", Glyph.Albums),
}

sealed interface Route {
    data class Grid(val source: Source, val title: String, val album: Long? = null) : Route
    data object Search : Route
    data object Settings : Route
    data object Folders : Route
    data object AllPlaces : Route
}

/** Satu halaman di atas menu utama. */
@Stable
class Page(val route: Route) {
    var leaving by mutableStateOf(false)

    /** 0 di luar layar, 1 terbuka penuh. */
    var shown by mutableFloatStateOf(0f)
}

@Stable
class AppState(val backend: Backend, val scope: CoroutineScope) {
    var tab by mutableStateOf(Tab.Photos)
    val pages = mutableStateListOf<Page>()
    val selection = Selection()
    val overlays = Overlays()
    var viewer by mutableStateOf<ViewerState?>(null)
        private set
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

    var placeNames by mutableStateOf<Map<Int, String>>(emptyMap())
    var barHidden by mutableStateOf(false)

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

    fun push(r: Route) {
        selection.clear()
        pages += Page(r)
    }

    fun pick(t: Tab) {
        selection.clear()
        barHidden = false
        if (tab == t) grids[Source.All]?.takeIf { t == Tab.Photos }?.toTop()
        tab = t
    }

    /** Tombol Kembali. Salah kalau tidak ada lagi yang bisa ditutup. */
    fun back(): Boolean {
        when {
            overlays.back() -> Unit
            viewer != null -> viewer?.back()
            selection.active -> selection.clear()
            pages.any { !it.leaving } -> pages.last { !it.leaving }.leaving = true
            tab != Tab.Photos -> pick(Tab.Photos)
            else -> return false
        }
        return true
    }

    val canGoBack get() = overlays.sheets.any { !it.leaving } || viewer != null || selection.active || pages.any { !it.leaving } || tab != Tab.Photos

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

    // --- Tindakan pada foto ---

    private fun many(n: Int) = if (n == 1) "1 foto" else "${Fmt.number(n)} foto"

    fun toggleFavorite(ids: List<Long>, allFavorite: Boolean, quiet: Boolean = false) = scope.launch {
        backend.setFavorite(ids, !allFavorite)
        if (!quiet) {
            overlays.say(if (allFavorite) "${many(ids.size)} keluar dari favorit" else "${many(ids.size)} jadi favorit", Glyph.Heart, "Urungkan") {
                scope.launch { backend.setFavorite(ids, allFavorite) }
            }
            selection.clear()
        }
    }

    fun trash(ids: List<Long>) = scope.launch {
        if (!backend.trash(ids)) return@launch
        selection.clear()
        overlays.say("${many(ids.size)} masuk sampah, bisa dipulihkan 30 hari", Glyph.Trash, "Urungkan") { scope.launch { backend.restore(ids) } }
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
        overlays.say(if (n == 0) "Sudah ada di $name" else "${many(n)} masuk $name", Glyph.Albums)
    }

    fun removeFrom(album: Long, ids: List<Long>) = scope.launch {
        backend.removeFromAlbum(album, ids)
        selection.clear()
        overlays.say("${many(ids.size)} keluar dari album", Glyph.Albums, "Urungkan") { scope.launch { backend.addToAlbum(album, ids) } }
    }

    fun setCover(album: Long, photo: Long) = scope.launch {
        backend.setAlbumCover(album, photo)
        overlays.say("Sampul album diganti", Glyph.Albums)
    }

    fun newAlbum(ids: List<Long> = emptyList()) = overlays.ask("Album baru", "Misalnya Akhir pekan", "Buat") { name ->
        scope.launch {
            val id = backend.createAlbum(name)
            if (ids.isEmpty()) push(Route.Grid(Source.Album(id), name, id)) else addTo(id, name, ids)
        }
    }

    fun showOnMap(lat: Double, lon: Double) {
        viewer?.close()
        pages.forEach { it.leaving = true }
        mapTarget = lat to lon
        pick(Tab.Places)
    }
}
