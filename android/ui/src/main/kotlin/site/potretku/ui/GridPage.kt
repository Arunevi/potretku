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
import androidx.compose.runtime.SideEffect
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
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

val BarHeight = 64.dp
val TopBar = 56.dp

/** Judul yang berganti dengan meluncur, misalnya bulan yang sedang dilihat. */
@Composable
fun RollingLabel(text: String, modifier: Modifier = Modifier, style: androidx.compose.ui.text.TextStyle = type(17.sp, 800)) {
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
    person: Long? = null,
    active: Boolean = true,
    page: Page? = null,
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
    var memories by remember { mutableStateOf<List<MemoryInfo>>(emptyList()) }
    if (root) LaunchedEffect(backend.revision.value) { memories = backend.memories() }
    LaunchedEffect(source, backend.revision.value) {
        val t = backend.timeline(source)
        grid.submit(t)
        loaded = true
        app.gridChanged(grid)
        if (app.selection.active && active) app.selection.ids = app.selection.ids.filter { t.indexOf(it) >= 0 }.toSet()
    }

    var who by remember(person) { mutableStateOf<PersonInfo?>(null) }
    if (person != null) LaunchedEffect(person, backend.revision.value) {
        who = backend.people.person(person)?.also { app.personNames += it.id to it.name }
        // Sudah digabung ke orang lain, atau semua fotonya sudah tidak ada.
        if (who == null) onBack()
    }
    val name = if (person == null) title else who?.title ?: ""

    // Isi di atas grid: kilas balik di halaman utama, sampul dan judul besar di halaman lain.
    var headPx by remember(source) { mutableStateOf(0) }
    val bar = insets.calculateTopPadding() + TopBar
    val bottom = insets.calculateBottomPadding() + BarHeight + 28.dp
    val topPx = maxOf(headPx, with(d) { bar.roundToPx() })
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
            overlay = {
                Box(
                    Modifier.fillMaxWidth().onSizeChanged { headPx = it.height }.graphicsLayer {
                        translationY = (-grid.scroll).toFloat().coerceAtLeast(-size.height - 50f) + grid.stretch
                        alpha = if (grid.scroll > size.height) 0f else 1f
                    },
                ) {
                    if (root) Column {
                        Spacer(Modifier.height(bar))
                        UpdateCard(app, Modifier.padding(bottom = 10.dp))
                        if (app.memories && memories.isNotEmpty()) MemoryRow(app, memories, Modifier.padding(bottom = 6.dp))
                    } else if (person != null) {
                        SideEffect { app.portraitTop = with(d) { (bar - 6.dp).toPx() } }
                        PersonHead(app, page, who, grid.timeline, bar)
                    } else {
                        PageHead(app, page, grid.timeline, loaded, source, title, album, bar)
                    }
                }
            },
        ) { i ->
            if (source == Source.Trash) app.selection.toggle(grid.timeline.ids[i])
            else app.openViewer(grid, i, clearTop, with(d) { (insets.calculateBottomPadding() + BarHeight).toPx() }, reduce)
        }
        if (page != null) LaunchedEffect(grid) { snapshotFlow { grid.scroll < 60 * d.density }.collect { page.atTop = it } }
        if (loaded && grid.timeline.isEmpty) GridEmpty(app, source, Modifier.align(Alignment.Center).padding(top = with(d) { (headPx / 2).toDp() }))
        Header(app, grid, insets, name, root, album, who, headPx, onBack)
        Scrubber(grid, bar + 12.dp, bottom + 4.dp)
    }
}

/** Sampul besar, judul, jumlah, dan tindakan halaman. Ikut tergulir bersama grid. */
@Composable
private fun PageHead(app: AppState, page: Page?, t: Timeline, loaded: Boolean, source: Source, title: String, album: Long?, bar: androidx.compose.ui.unit.Dp) {
    val p = palette
    val cover = (page?.route as? Route.Grid)?.cover
    var albumNow by remember { mutableStateOf<AlbumInfo?>(null) }
    LaunchedEffect(album, app.backend.revision.value) { if (album != null) albumNow = app.backend.albums().find { it.id == album } }
    Column(Modifier.fillMaxWidth().padding(bottom = 6.dp)) {
        if (cover != null) {
            Box(Modifier.fillMaxWidth().height(HeroHeight).graphicsLayer { alpha = if (page != null && page.landed < 1f) 0f else 1f }) {
                HeroCover(app.backend.images, albumNow?.cover ?: cover)
            }
            Spacer(Modifier.height(16.dp))
        } else {
            Spacer(Modifier.height(bar + 2.dp))
        }
        Label(title, type(31.sp, 800).copy(lineHeight = 35.sp), Modifier.padding(horizontal = 18.dp), 2)
        val n = "${Fmt.number(t.size)} foto"
        val sub = when {
            !loaded -> " "
            t.isEmpty -> "Kosong"
            source == Source.Archive -> "$n, tidak tampil di Foto"
            source == Source.Trash -> "$n. Dihapus dari HP setelah 30 hari."
            source == Source.Locked -> "$n, hanya terlihat di sini"
            else -> "$n  ·  ${Fmt.span(t.days.last(), t.days.first())}"
        }
        Label(sub, type(14.5.sp, 500, p.ink2), Modifier.padding(horizontal = 18.dp).padding(top = 5.dp), 2)
        val actions = buildList {
            val rule = albumNow?.rule
            if (album != null && rule == null) add(Triple("Tambah foto", Glyph.Add, true) to { app.push(Route.PickFor(album, title)) })
            if (album != null && rule != null) add(Triple("Ubah aturan", Glyph.Magic, false) to { smartSheet(app, albumNow) })
            if (source is Source.Place && !t.isEmpty) add(Triple("Buka di peta", Glyph.Places, false) to {
                app.scope.launch { app.backend.places().find { it.id == source.id }?.let { app.showOnMap(it.lat, it.lon) } }
                Unit
            })
            if (source is Source.Days && !t.isEmpty) add(Triple("Jadikan album", Glyph.Albums, false) to {
                app.scope.launch {
                    val id = app.backend.createAlbum(title)
                    app.backend.addToAlbum(id, t.ids.toList())
                    app.overlays.say("Album $title dibuat", Glyph.Albums, "Buka") { app.push(Route.Grid(Source.Album(id), title, id, t.best())) }
                }
                Unit
            })
            if (source == Source.Trash && !t.isEmpty) {
                add(Triple("Kembalikan semua", Glyph.Restore, false) to { app.restore(t.ids.toList()); Unit })
                add(Triple("Kosongkan", Glyph.Trash, false) to {
                    app.overlays.confirm("Kosongkan sampah?", "${Fmt.number(t.size)} foto akan dihapus selamanya dari HP dan tidak bisa dikembalikan.", "Hapus", true) { app.deleteForever(t.ids.toList()) }
                })
            } else if (t.size > 1 && source != Source.Videos) {
                add(Triple("Putar", Glyph.Play, false) to { app.play(t.reversed(), title, sub) })
            }
        }
        if (actions.isNotEmpty()) androidx.compose.foundation.lazy.LazyRow(
            Modifier.padding(top = 15.dp), contentPadding = PaddingValues(horizontal = 18.dp), horizontalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(9.dp),
        ) { items(actions.size) { k -> actions[k].let { (a, run) -> PillButton(a.first, run, primary = a.third, glyph = a.second) } } }
    }
}

val HeroHeight = 300.dp

/** Tampil dari gambar kecil dulu, lalu menajam. */
@Composable
fun HeroCover(images: ImageSource, id: Long, modifier: Modifier = Modifier) {
    var sharp by remember(id) { mutableStateOf<Thumb?>(null) }
    LaunchedEffect(id) { sharp = images.full(id, 1400)?.let { Thumb(it) } }
    val a by animateFloatAsState(if (sharp != null) 1f else 0f, tween(300))
    Box(modifier.fillMaxSize()) {
        Cover(images, id, Modifier.fillMaxSize(), 0.dp)
        Canvas(Modifier.fillMaxSize()) { sharp?.let { drawThumb(it, androidx.compose.ui.geometry.Rect(androidx.compose.ui.geometry.Offset.Zero, size), 0f, a) } }
    }
}

@Composable
private fun Header(app: AppState, grid: GridState, insets: PaddingValues, title: String, root: Boolean, album: Long?, person: PersonInfo?, head: Int, onBack: () -> Unit) {
    val p = palette
    val d = LocalDensity.current
    val picking = app.selection.active
    val bar = with(d) { (insets.calculateTopPadding() + TopBar).toPx() }
    val scrolled by remember(grid, head) { derivedStateOf { grid.scroll > if (root) 10 * d.density else (head - bar - 60 * d.density).coerceAtLeast(12 * d.density) } }
    val month by remember(grid) {
        derivedStateOf {
            val i = if (grid.timeline.isEmpty) -1 else grid.leading().coerceIn(0, grid.timeline.size - 1)
            if (i < 0) null else if (grid.density == Density5.Year) Fmt.year(grid.timeline.days[i]) else Fmt.month(grid.timeline.days[i], app.backend.today())
        }
    }
    val solid by animateFloatAsState(if (scrolled || picking) 1f else 0f, tween(200))
    val floating = !root && !scrolled && !picking
    Box(
        Modifier.fillMaxWidth().background(
            Brush.verticalGradient(0f to p.background.copy(alpha = solid), 0.78f to p.background.copy(alpha = 0.95f * solid), 1f to p.background.copy(alpha = 0f)),
        ).padding(top = insets.calculateTopPadding()).height(TopBar + 14.dp).padding(bottom = 14.dp, start = 8.dp, end = 6.dp),
    ) {
        Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
            if (picking) {
                RoundButton(Glyph.Close, "Batal memilih", { app.selection.clear() })
                Spacer(Modifier.width(4.dp))
                RollingLabel(if (app.selection.ids.isEmpty()) "Pilih foto" else "${Fmt.number(app.selection.ids.size)} dipilih", Modifier.weight(1f))
                val all = app.selection.ids.size >= grid.timeline.size
                Box(Modifier.press(if (all) "Batal semua" else "Pilih semua") {
                    app.selection.ids = if (all) emptySet() else grid.timeline.ids.toHashSet()
                }.padding(12.dp)) { Label(if (all) "Batal semua" else "Pilih semua", type(14.sp, 700, p.accent)) }
            } else if (root) {
                Spacer(Modifier.width(10.dp))
                Box(Modifier.weight(1f).press("Ke paling atas", scale = 0.98f) { grid.toTop() }) { RollingLabel(month ?: "Potretku", style = type(25.sp, 800)) }
                SyncButton(app)
                RoundButton(Glyph.Search, "Cari", { app.push(Route.Search) })
                MenuButton("Menu") { at ->
                    app.overlays.menu(
                        at,
                        listOf(
                            Overlays.Item("Pilih foto", Glyph.Select) { app.selection.forced = true },
                            Overlays.Item("Kerapatan grid", Glyph.Grid) { gridSheet(app) },
                            Overlays.Item("Lompat ke tanggal", Glyph.Calendar) { jumpSheet(app, grid) },
                            null,
                            Overlays.Item("Pengaturan", Glyph.Settings) { app.push(Route.Settings) },
                        ),
                    )
                }
            } else {
                val glass = if (floating) p.glass else androidx.compose.ui.graphics.Color.Transparent
                RoundButton(Glyph.Back, "Kembali", onBack, back = glass)
                Spacer(Modifier.width(8.dp))
                Label(title, type(17.sp, 800), Modifier.weight(1f).graphicsLayer { alpha = solid; translationY = (1f - solid) * 8.dp.toPx() })
                MenuButton("Pilihan", back = glass) { at ->
                    app.overlays.menu(
                        at,
                        buildList {
                            if (!grid.timeline.isEmpty) add(Overlays.Item("Pilih foto", Glyph.Select) { app.selection.forced = true })
                            add(Overlays.Item("Kerapatan grid", Glyph.Grid) { gridSheet(app) })
                            if (person != null) {
                                add(null)
                                addAll(personItems(app, person))
                            }
                            if (album != null) {
                                add(null)
                                addAll(albumItems(app, album, title))
                            }
                        },
                    )
                }
            }
        }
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
        Source.Archive -> EmptyNote("Arsip kosong", "Foto yang diarsipkan tidak tampil di Foto, tapi tetap ada di album.", modifier)
        Source.Locked -> EmptyNote("Belum ada yang dikunci", "Pilih foto, buka Lainnya, lalu tekan Kunci.", modifier)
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

fun albumItems(app: AppState, id: Long, name: String): List<Overlays.Item> = listOf(
    Overlays.Item("Ganti nama", Glyph.Edit) {
        app.overlays.ask("Ganti nama album", "Nama album", "Simpan", name) { n ->
            app.scope.launch {
                app.backend.renameAlbum(id, n)
                app.retitle(id, n)
            }
        }
    },
    Overlays.Item("Hapus album", Glyph.Trash, true) {
        app.overlays.confirm("Hapus album $name?", "Hanya albumnya yang dihapus. Semua fotonya tetap ada di HP.", "Hapus album", true) {
            app.scope.launch { app.backend.deleteAlbum(id) }
            app.pages.filter { (it.route as? Route.Grid)?.album == id }.forEach { it.leaving = true }
        }
    },
)

fun addToAlbumSheet(app: AppState, ids: List<Long>) = app.overlays.sheet(if (ids.size == 1) "Tambah ke album" else "Tambah ${Fmt.number(ids.size)} foto ke album") { close ->
    var albums by remember { mutableStateOf<List<AlbumInfo>?>(null) }
    LaunchedEffect(Unit) { albums = app.backend.albums().filter { it.rule == null } }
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
