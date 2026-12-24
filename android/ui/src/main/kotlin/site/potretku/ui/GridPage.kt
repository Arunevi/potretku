package site.potretku.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

val BarHeight = 64.dp
val TopBar = 56.dp

/** Judul yang berganti dengan meluncur, misalnya bulan yang sedang dilihat. */
@Composable
fun RollingLabel(text: String, modifier: Modifier = Modifier) {
    val style = type(17.sp, 800)
    val reduce = LocalReduceMotion.current
    androidx.compose.animation.AnimatedContent(
        text, modifier,
        transitionSpec = {
            val t = tween<Float>(if (reduce) 0 else 200)
            androidx.compose.animation.ContentTransform(
                androidx.compose.animation.fadeIn(t) + androidx.compose.animation.slideInVertically(pegas(400f, 1f)) { if (reduce) 0 else it / 2 },
                androidx.compose.animation.fadeOut(t) + androidx.compose.animation.slideOutVertically(pegas(400f, 1f)) { if (reduce) 0 else -it / 2 },
            )
        },
        label = "judul",
    ) { Label(it, style) }
}

/**
 * Halaman grid apa pun. Halaman utama memakai kepala besar dengan kotak cari,
 * halaman lain memakai judul dan tombol kembali.
 */
@Composable
fun GridPage(
    app: AppState,
    source: Source,
    insets: PaddingValues,
    title: String,
    root: Boolean = false,
    album: Long? = null,
    active: Boolean = true,
    onBack: () -> Unit = {},
) {
    val backend = app.backend
    val scope = rememberCoroutineScope()
    val d = LocalDensity.current
    val p = palette
    val reduce = LocalReduceMotion.current
    val decay = androidx.compose.animation.rememberSplineBasedDecay<Float>()
    val grid = remember(source) { GridState(scope, app.density, decay) }
    var loaded by remember(source) { mutableStateOf(false) }
    DisposableEffect(source) {
        app.grids[source] = grid
        onDispose { app.grids.remove(source) }
    }
    grid.onDensity = app::changeDensity
    LaunchedEffect(app.gridStyle) { grid.restyle(app.gridStyle) }
    LaunchedEffect(app.density) { if (grid.density != app.density && grid.morph == null) grid.changeDensity(app.density) }
    LaunchedEffect(source, backend.revision.value) {
        val t = backend.timeline(source)
        grid.submit(t)
        loaded = true
        app.gridChanged(grid)
        if (app.selection.active && active) app.selection.ids = app.selection.ids.filter { t.indexOf(it) >= 0 }.toSet()
    }

    val top = insets.calculateTopPadding() + TopBar + if (root) 58.dp else 4.dp
    val bottom = insets.calculateBottomPadding() + BarHeight + 28.dp
    val topPx = with(d) { top.roundToPx() }
    val bottomPx = with(d) { bottom.roundToPx() }
    val clearTop = with(d) { (insets.calculateTopPadding() + TopBar).toPx() }

    // Menu menyingkir saat menggulir ke bawah, kembali saat ke atas.
    if (active) LaunchedEffect(grid) {
        var last = grid.scroll
        var run = 0.0
        snapshotFlow { grid.scroll }.collect {
            val delta = it - last
            last = it
            if (kotlin.math.abs(delta) > grid.height * 2) return@collect
            run = if (delta > 0 == run > 0) run + delta else delta
            if (run > 60 * d.density && it > topPx) app.barHidden = true else if (run < -24 * d.density || it < topPx) app.barHidden = false
        }
    }

    Box(Modifier.fillMaxSize().background(p.background)) {
        PhotoGrid(
            grid, backend.images, app.selection, GridLabels(backend.today(), app.placeNames), topPad = topPx, bottomPad = bottomPx,
        ) { i ->
            if (source == Source.Trash) app.selection.toggle(grid.timeline.ids[i])
            else app.openViewer(grid, i, clearTop, with(d) { (insets.calculateBottomPadding() + BarHeight).toPx() }, reduce)
        }
        if (loaded && grid.timeline.isEmpty) GridEmpty(app, source, Modifier.align(Alignment.Center))

        // Kepala besar, ikut tergulir.
        if (root) {
            Box(
                Modifier.fillMaxWidth().height(top).graphicsLayer {
                    translationY = (-grid.scroll).toFloat().coerceAtLeast(-size.height) + grid.stretch
                },
            ) {
                SearchPill(app, Modifier.align(Alignment.BottomCenter).padding(horizontal = 14.dp).padding(bottom = 8.dp))
            }
        }
        Header(app, grid, insets, title, root, source, album, onBack)
        Scrubber(grid, insets.calculateTopPadding() + TopBar + 12.dp, bottom + 4.dp)
    }
}

@Composable
private fun Header(app: AppState, grid: GridState, insets: PaddingValues, title: String, root: Boolean, source: Source, album: Long?, onBack: () -> Unit) {
    val p = palette
    val d = LocalDensity.current
    val picking = app.selection.active
    val scrolled by remember(grid) { derivedStateOf { grid.scroll > 36 * d.density } }
    val month by remember(grid) {
        derivedStateOf {
            val i = if (grid.scroll > 60 * d.density && grid.morph == null) grid.leading() else -1
            if (i < 0 || i >= grid.timeline.size) null else if (grid.density == Density5.Year) Fmt.year(grid.timeline.days[i]) else Fmt.month(grid.timeline.days[i], app.backend.today())
        }
    }
    val solid by animateFloatAsState(if (scrolled) 1f else 0f, tween(180))
    Box(
        Modifier.fillMaxWidth().background(
            Brush.verticalGradient(0f to p.background.copy(alpha = solid), 0.78f to p.background.copy(alpha = 0.95f * solid), 1f to p.background.copy(alpha = 0f)),
        ).padding(top = insets.calculateTopPadding()).height(TopBar + 14.dp).padding(bottom = 14.dp, start = 8.dp, end = 6.dp),
    ) {
        Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
            if (picking) {
                RoundButton(Glyph.Close, "Batal memilih", { app.selection.clear() })
                Spacer(Modifier.width(4.dp))
                RollingLabel("${Fmt.number(app.selection.ids.size)} dipilih", Modifier.weight(1f))
                val all = app.selection.ids.size >= grid.timeline.size
                Box(Modifier.press(if (all) "Batal semua" else "Pilih semua") {
                    app.selection.ids = if (all) emptySet() else grid.timeline.ids.toHashSet()
                }.padding(12.dp)) { Label(if (all) "Batal semua" else "Pilih semua", type(14.sp, 700, p.accent)) }
            } else {
                if (root) {
                    Spacer(Modifier.width(8.dp))
                    Canvas(Modifier.size(26.dp)) { drawKawung(p.accent) }
                    Spacer(Modifier.width(9.dp))
                } else {
                    RoundButton(Glyph.Back, "Kembali", onBack)
                    Spacer(Modifier.width(4.dp))
                }
                RollingLabel(month?.takeIf { root } ?: title, Modifier.weight(1f))
                if (root && scrolled) RoundButton(Glyph.Search, "Cari", { app.push(Route.Search) })
                if (source == Source.Trash && !grid.timeline.isEmpty) {
                    Box(Modifier.press("Kosongkan") {
                        val ids = grid.timeline.ids.toList()
                        app.overlays.confirm("Kosongkan sampah?", "${Fmt.number(ids.size)} foto akan dihapus selamanya dari HP dan tidak bisa dikembalikan.", "Hapus", true) { app.deleteForever(ids) }
                    }.padding(12.dp)) { Label("Kosongkan", type(14.sp, 700, p.danger)) }
                } else if (source != Source.Trash) {
                    RoundButton(Glyph.Grid, "Atur tampilan", { gridSheet(app) })
                }
                if (album != null) RoundButton(Glyph.More, "Lainnya", { albumSheet(app, album, title) })
                if (root) RoundButton(Glyph.Settings, "Pengaturan", { app.push(Route.Settings) })
            }
        }
    }
}

@Composable
private fun SearchPill(app: AppState, modifier: Modifier) {
    val p = palette
    Row(
        modifier.fillMaxWidth().press("Cari foto", scale = 0.98f) { app.push(Route.Search) }.height(46.dp).clip(RoundedCornerShape(23.dp)).background(p.field)
            .padding(horizontal = 15.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphIcon(Glyph.Search, p.ink2, 20.dp)
        Spacer(Modifier.width(11.dp))
        Label("Cari tempat, tanggal, atau video", type(14.5.sp, 500, p.ink2))
    }
}

@Composable
private fun GridEmpty(app: AppState, source: Source, modifier: Modifier) {
    when (source) {
        Source.All -> if (app.backend.access.value == Access.None) {
            EmptyNote("Potretku perlu izin melihat fotomu", "Foto tetap di HP. Tidak ada yang dikirim ke mana pun.", modifier) {
                PillButton("Beri izin", app.backend::requestAccess)
            }
        } else {
            EmptyNote("Belum ada foto", "Foto baru dari kamera akan langsung muncul di sini.", modifier)
        }
        Source.Trash -> EmptyNote("Sampah kosong", "Foto yang dibuang disimpan 30 hari di sini sebelum dihapus Android.", modifier)
        Source.Favorites -> EmptyNote("Belum ada favorit", "Ketuk hati saat melihat foto untuk mengumpulkannya di sini.", modifier)
        is Source.Album -> EmptyNote("Album ini masih kosong", "Tahan foto di layar Foto untuk memilih, lalu tambahkan ke album ini.", modifier)
        else -> EmptyNote("Tidak ada foto di sini", "", modifier)
    }
}

fun gridSheet(app: AppState) = app.overlays.sheet("Tampilan") {
    Column(Modifier.padding(horizontal = 20.dp), Arrangement.spacedBy(12.dp)) {
        Segments(Density5.entries.map { it to it.label }, app.density, app::changeDensity)
        Segments(listOf(false to "Ikut bentuk foto", true to "Kotak"), app.gridStyle.square, { app.changeStyle(app.gridStyle.copy(square = it)) })
        Segments(listOf(false to "Rapat", true to "Lega"), app.gridStyle.roomy, { app.changeStyle(app.gridStyle.copy(roomy = it)) })
        Label("Di grid, cubit dengan dua jari untuk berpindah tampilan.", type(13.sp, 500, palette.ink2), Modifier.padding(top = 2.dp, bottom = 8.dp), 2)
    }
}

fun albumSheet(app: AppState, id: Long, name: String) = app.overlays.sheet(name) { close ->
    ListRow("Ganti nama", glyph = Glyph.Edit, onClick = {
        close()
        app.overlays.ask("Ganti nama album", "Nama album", "Simpan", name) { n ->
            app.scope.launch {
                app.backend.renameAlbum(id, n)
                val at = app.pages.indexOfLast { (it.route as? Route.Grid)?.album == id }
                if (at >= 0) app.pages[at] = Page(Route.Grid(Source.Album(id), n, id)).also { it.shown = 1f }
            }
        }
    })
    ListRow("Hapus album", glyph = Glyph.Trash, tint = palette.danger, sub = "Fotonya tetap ada di HP", onClick = {
        close()
        app.overlays.confirm("Hapus album $name?", "Hanya albumnya yang dihapus. Semua fotonya tetap ada di HP.", "Hapus album", true) {
            app.scope.launch { app.backend.deleteAlbum(id) }
            app.pages.filter { (it.route as? Route.Grid)?.album == id }.forEach { it.leaving = true }
        }
    })
}

fun addToAlbumSheet(app: AppState, ids: List<Long>) = app.overlays.sheet(if (ids.size == 1) "Tambah ke album" else "Tambah ${Fmt.number(ids.size)} foto ke album") { close ->
    var albums by remember { mutableStateOf<List<AlbumInfo>?>(null) }
    LaunchedEffect(Unit) { albums = app.backend.albums() }
    androidx.compose.foundation.lazy.LazyColumn {
        item {
            AlbumRow(app, "Album baru", "Beri nama, lalu langsung diisi", null, true) {
                close()
                app.newAlbum(ids)
            }
        }
        items(albums.orEmpty().size) { k ->
            val a = albums!![k]
            AlbumRow(app, a.name, "${Fmt.number(a.count)} foto", a.cover, false) {
                close()
                app.addTo(a.id, a.name, ids)
            }
        }
    }
}

@Composable
private fun AlbumRow(app: AppState, name: String, sub: String, cover: Long?, add: Boolean, onClick: () -> Unit) {
    val p = palette
    Row(Modifier.fillMaxWidth().press(name, scale = 0.985f, onClick = onClick).padding(horizontal = 20.dp, vertical = 7.dp), verticalAlignment = Alignment.CenterVertically) {
        if (add) {
            Box(Modifier.size(54.dp).clip(RoundedCornerShape(14.dp)).background(p.accentSoft), Alignment.Center) { GlyphIcon(Glyph.Add, p.accent) }
        } else {
            Cover(app.backend.images, cover, Modifier.size(54.dp))
        }
        Column(Modifier.padding(start = 14.dp).weight(1f)) {
            Label(name, type(15.5.sp, 700))
            Label(sub, type(13.sp, 500, p.ink2))
        }
    }
}
