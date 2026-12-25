package site.potretku.ui

import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.lerp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

@Composable
fun PotretkuApp(app: AppState, font: FontFamily, systemReduceMotion: Boolean, insets: PaddingValues) {
    PotretkuTheme(app.theme, app.accent, font, systemReduceMotion || app.calm) {
        val b = app.backend
        LaunchedEffect(b.revision.value) { app.placeNames = b.places().associate { it.id.toInt() to it.name } }
        LaunchedEffect(b.revision.value) { app.smartAlbums = b.albums().filter { it.rule != null }.mapTo(HashSet()) { it.id } }
        // Potretku ditutup Android saat diperbarui, jadi kabari hasilnya saat dibuka lagi.
        LaunchedEffect(Unit) {
            val before = b.setting("versi")
            if (before != b.version) b.putSetting("versi", b.version)
            if (before != null && before != b.version) app.overlays.say("Potretku sekarang versi ${b.version}", Glyph.Check)
        }
        // Kode QR dari NAS dibuka lewat kamera HP.
        val offer = b.syncer.offer.value
        val asked = b.syncer.showPage.value
        LaunchedEffect(offer, asked) {
            if (offer != null || asked) app.openSync()
            b.syncer.showPage.value = false
        }
        Box(Modifier.fillMaxSize().background(palette.background)) {
            TabHost(app, insets)
            BottomBar(app, insets, Modifier.align(Alignment.BottomCenter))
            for (page in app.pages) key(page) { PageHost(app, page) { back -> PageContent(app, page, insets, back) } }
            if (app.pages.any { !it.leaving }) SelectionBar(app, insets, Modifier.align(Alignment.BottomCenter))
            app.viewer?.let { v ->
                key(v) {
                    Viewer(v, b.images, insets, b.revision.value, b::photo, app.placeNames, viewerActions(app), { app.map() }, { c, m -> b.Video(c, m) })
                }
            }
            app.story?.let { x -> key(x) { StoryPlayer(app, x, insets) } }
            app.editing?.let { x -> key(x) { Editor(x, insets) } }
            OverlayHost(app.overlays, insets, if (app.viewer != null) 120.dp else BarHeight + 22.dp)
        }
    }
}

private fun viewerActions(app: AppState) = ViewerActions(
    share = { shareSheet(app, listOf(it)) },
    favorite = { id ->
        app.viewer?.let { v -> app.toggleFavorite(listOf(id), v.timeline.isFavorite(v.timeline.indexOf(id)), quiet = true) }
    },
    edit = { app.edit(it) },
    trash = { app.trash(listOf(it)) },
    menu = { info, at -> app.overlays.menu(at, photoItems(app, listOf(info.id), info, app.viewer?.timeline)) },
    showOnMap = { i -> if (i.lat != null && i.lon != null) app.showOnMap(i.lat, i.lon) },
    openAlbum = { id, name ->
        app.viewer?.close()
        app.scope.launch {
            val a = app.backend.albums().find { it.id == id }
            app.push(Route.Grid(Source.Album(id), name, id, a?.cover))
        }
    },
    addToAlbum = { addToAlbumSheet(app, listOf(it)) },
    caption = { id, text -> app.scope.launch { app.backend.setCaption(id, text) } },
    date = { dateSheet(app, listOf(it)) },
    place = { placeSheet(app, listOf(it)) },
    faces = FaceActions(
        app.backend.people,
        menu = { f, at -> app.overlays.menu(at, faceItems(app, f)) },
        open = { f -> f.person?.let { app.openPerson(it) } },
        draw = { photo, area -> app.drawFace(photo, area) },
        say = { text, action, run -> app.overlays.say(text, Glyph.Face, action, run) },
    ),
)

@Composable
private fun TabHost(app: AppState, insets: PaddingValues) {
    val holder = rememberSaveableStateHolder()
    val reduce = LocalReduceMotion.current
    val visited = remember { HashSet<Tab>() }
    visited += app.tab
    // Layar yang pernah dibuka tetap hidup, jadi pindah menu terasa seketika dan posisi gulirnya bertahan.
    for (t in Tab.entries) {
        if (t !in visited) continue
        key(t) {
            val on = app.tab == t
            val a by animateFloatAsState(if (on) 1f else 0f, if (reduce) tween(0) else tween(if (on) 220 else 120))
            Box(
                Modifier.fillMaxSize().graphicsLayer {
                    alpha = a
                    val s = 0.985f + 0.015f * a
                    scaleX = s
                    scaleY = s
                    if (a == 0f) translationX = size.width * 4
                },
            ) {
                holder.SaveableStateProvider(t) {
                    when (t) {
                        Tab.Photos -> GridPage(app, Source.All, insets, "Potretku", root = true, active = on && app.pages.isEmpty())
                        Tab.Places -> PlacesScreen(app, insets, on)
                        Tab.People -> PeopleScreen(app, insets)
                        Tab.Albums -> AlbumsScreen(app, insets)
                    }
                }
            }
        }
    }
}

@Composable
private fun PageHost(app: AppState, page: Page, content: @Composable (back: () -> Unit) -> Unit) {
    val reduce = LocalReduceMotion.current
    LaunchedEffect(page.leaving) {
        animate(page.shown, if (page.leaving) 0f else 1f, 0f, motion(reduce, if (page.leaving) pegas(420f, 1f, 0.002f) else pegas(360f, 0.95f, 0.001f))) { v, _ -> page.shown = v }
        if (page.leaving) {
            app.pages.remove(page)
            app.barHidden = false
        }
    }
    val bg = palette.background
    val fly = page.from != null && (!page.leaving || page.atTop)
    LaunchedEffect(page) {
        androidx.compose.runtime.snapshotFlow { page.shown }.collect { if (it > 0.985f && !page.leaving) page.landed = 1f }
    }
    if (page.leaving && fly) page.landed = 0f
    Box(
        Modifier.fillMaxSize()
            .drawBehind { drawRect(Color.Black, alpha = 0.28f * page.shown.coerceIn(0f, 1f) * (1f - page.pull * 0.6f)) }
            .graphicsLayer {
                val gone = (1f - page.shown).coerceIn(0f, 1f)
                if (fly) alpha = (2.1f * (1f - gone)).coerceIn(0f, 1f) else translationX = gone * size.width + page.pull * 34.dp.toPx()
                val k = 1f - page.pull * 0.09f
                scaleX = k
                scaleY = k
                shape = RoundedCornerShape((gone * 90 + page.pull * 60).coerceAtMost(30f).dp)
                clip = page.shown < 1f || page.pull > 0f
            }
            .background(bg).pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent() } },
    ) { content { page.leaving = true } }
    // Sampul terbang dari kartunya ke kepala halaman, dan kembali lagi saat ditutup.
    val face = (page.route as? Route.Person)?.face
    if (fly && page.landed < 1f && face != null) FlyingPortrait(app, page, face)
    val cover = (page.route as? Route.Grid)?.cover
    if (fly && page.landed < 1f && cover != null) {
        val images = app.backend.images
        LaunchedEffect(cover) { images.thumb(cover) }
        androidx.compose.foundation.Canvas(Modifier.fillMaxSize()) {
            images.tick.value
            val r = androidx.compose.ui.geometry.lerp(page.from!!, androidx.compose.ui.geometry.Rect(0f, 0f, size.width, HeroHeight.toPx()), page.shown.coerceIn(0f, 1.02f))
            val round = 20.dp.toPx() * (1f - page.shown).coerceIn(0f, 1f)
            val t = images.peek(cover, ThumbSize.Medium)
            if (t != null) drawThumb(t, r, round) else drawPlaceholder(0, bg, r, round)
        }
    }
}

@Composable
private fun PageContent(app: AppState, page: Page, insets: PaddingValues, back: () -> Unit) {
    when (val route = page.route) {
        is Route.Grid -> GridPage(app, route.source, insets, route.title, album = route.album, page = page, onBack = back)
        is Route.Person -> GridPage(app, Source.Person(route.id), insets, "", person = route.id, page = page, onBack = back)
        is Route.PickFor -> PickForScreen(app, route, insets, back)
        Route.Locked -> LockedScreen(app, page, insets, back)
        Route.Similar -> SimilarScreen(app, insets, back)
        Route.Search -> SearchScreen(app, insets, back)
        Route.Settings -> SettingsScreen(app, insets, back)
        Route.Sync -> SyncScreen(app, insets, back)
        Route.Folders -> FoldersScreen(app, insets, back)
        Route.AllPlaces -> AllPlacesScreen(app, insets, back)
    }
}

/** Potret terbang dari kartunya ke kepala halaman orang itu. */
@Composable
private fun FlyingPortrait(app: AppState, page: Page, face: FaceRef) {
    val people = app.backend.people
    LaunchedEffect(face) { people.portrait(face) }
    val top = app.portraitTop
    androidx.compose.foundation.Canvas(Modifier.fillMaxSize()) {
        val w = HeroPortrait.width.toPx()
        val h = HeroPortrait.height.toPx()
        val r = androidx.compose.ui.geometry.lerp(page.from!!, androidx.compose.ui.geometry.Rect(Offset((size.width - w) / 2, top), Size(w, h)), page.shown.coerceIn(0f, 1.02f))
        val t = people.peek(face) ?: return@Canvas
        drawContext.canvas.save()
        drawContext.canvas.clipPath(archPath(r))
        drawThumb(t, r, 0f)
        drawContext.canvas.restore()
    }
}

/** Menu bawah yang mengapung. Saat memilih foto, isinya berubah menjadi tindakan. */
@Composable
private fun BottomBar(app: AppState, insets: PaddingValues, modifier: Modifier) {
    val reduce = LocalReduceMotion.current
    val hide by animateFloatAsState(if (app.barHidden && !app.selection.active) 1f else 0f, motion(reduce, pegas(360f, 0.95f)))
    val pick by animateFloatAsState(if (app.selection.active) 1f else 0f, motion(reduce, pegas(420f, 0.85f)))
    BarBox(modifier, insets, hide, pick) {
        if (pick < 0.99f) TabRow(app, Modifier.graphicsLayer { alpha = (1f - pick * 2f).coerceIn(0f, 1f) })
        if (pick > 0.01f) SelectionActions(app, Modifier.graphicsLayer { alpha = (pick * 2f - 1f).coerceIn(0f, 1f) })
    }
}

/** Bilah tindakan di halaman lain, muncul hanya saat ada yang dipilih. */
@Composable
private fun SelectionBar(app: AppState, insets: PaddingValues, modifier: Modifier) {
    val k by animateFloatAsState(if (app.selection.active) 0f else 1f, motion(LocalReduceMotion.current, pegas(400f, 0.86f)))
    if (k < 0.995f) BarBox(modifier, insets, k, 1f) { SelectionActions(app, Modifier) }
}

@Composable
private fun BarBox(modifier: Modifier, insets: PaddingValues, hide: Float, wide: Float, content: @Composable BoxScope.() -> Unit) {
    val p = palette
    val shape = RoundedCornerShape(BarHeight / 2)
    Box(
        modifier.padding(bottom = insets.calculateBottomPadding() + 12.dp).padding(horizontal = 14.dp)
            .graphicsLayer { translationY = hide * (size.height + insets.calculateBottomPadding().toPx() + 26.dp.toPx()) }
            .widthIn(max = lerp(352.dp, 390.dp, wide.coerceIn(0f, 1.1f))).fillMaxWidth().height(BarHeight)
            .shadow(18.dp, shape, ambientColor = Color(0x33000000), spotColor = Color(0x40000000))
            .clip(shape).background(androidx.compose.ui.graphics.lerp(p.raised, if (p.dark) p.raised else p.ink, wide.coerceIn(0f, 1f))),
        Alignment.Center, content = content,
    )
}

@Composable
private fun TabRow(app: AppState, modifier: Modifier) {
    val p = palette
    val x by animateFloatAsState(app.tab.ordinal.toFloat(), motion(LocalReduceMotion.current, pegas(400f, 0.78f)))
    Row(
        modifier.fillMaxSize().drawBehind {
            val w = size.width / Tab.entries.size
            val m = 6.dp.toPx()
            drawRoundRect(p.accentSoft, Offset(w * x + m, m), Size(w - 2 * m, size.height - 2 * m), CornerRadius(size.height))
        },
    ) {
        for (t in Tab.entries) {
            val on = app.tab == t
            val c by androidx.compose.animation.animateColorAsState(if (on) p.accent else p.ink2, tween(180))
            Column(Modifier.weight(1f).height(BarHeight).press(t.label) { app.pick(t) }, Arrangement.Center, Alignment.CenterHorizontally) {
                GlyphIcon(t.glyph, c, 23.dp)
                Label(t.label, type(11.5.sp, if (on) 800 else 600, c))
            }
        }
    }
}

@Composable
private fun SelectionActions(app: AppState, modifier: Modifier) {
    val ids = app.selection.ids.toList()
    val top = app.pages.lastOrNull { !it.leaving }?.route
    val route = top as? Route.Grid
    val empty = ids.isEmpty()
    Row(modifier.fillMaxSize().padding(horizontal = 6.dp).graphicsLayer { alpha = if (empty) 0.45f else 1f }, Arrangement.SpaceEvenly, Alignment.CenterVertically) {
        fun act(run: () -> Unit) = { if (!empty) run() }
        if (route?.source == Source.Trash) {
            Action(Glyph.Restore, "Pulihkan", onClick = act { app.restore(ids) })
            Action(Glyph.Trash, "Hapus", onClick = act { app.deleteForever(ids) })
        } else {
            Action(Glyph.Heart, "Favorit", onClick = act {
                val t = app.grids.values.map { it.timeline }.firstOrNull { t -> ids.all { t.indexOf(it) >= 0 } }
                app.toggleFavorite(ids, t != null && ids.all { t.isFavorite(t.indexOf(it)) })
            })
            Action(Glyph.Albums, "Album", onClick = act { addToAlbumSheet(app, ids) })
            Action(Glyph.Share, "Bagikan", onClick = act { shareSheet(app, ids) })
            Action(Glyph.Trash, "Buang", onClick = act { app.trash(ids) })
            var at by remember { androidx.compose.runtime.mutableStateOf(androidx.compose.ui.geometry.Rect.Zero) }
            Action(Glyph.More, "Lainnya", Modifier.onGloballyPositioned { at = it.boundsInRoot() }, onClick = act { app.overlays.menu(at, photoItems(app, ids, null, null)) })
        }
    }
}

@Composable
private fun Action(glyph: Glyph, label: String, modifier: Modifier = Modifier, color: Color = if (palette.dark) palette.ink else palette.background, onClick: () -> Unit) {
    Column(modifier.press(label, onClick = onClick).padding(horizontal = 9.dp, vertical = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        GlyphIcon(glyph, color, 23.dp)
        Label(label, type(11.5.sp, 600, color))
    }
}
