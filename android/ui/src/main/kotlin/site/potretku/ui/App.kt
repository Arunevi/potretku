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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.lerp
import androidx.compose.ui.unit.sp

@Composable
fun PotretkuApp(app: AppState, font: FontFamily, systemReduceMotion: Boolean, insets: PaddingValues) {
    PotretkuTheme(app.theme, app.accent, font, systemReduceMotion || app.calm) {
        val b = app.backend
        LaunchedEffect(b.revision.value) { app.placeNames = b.places().associate { it.id.toInt() to it.name } }
        Box(Modifier.fillMaxSize().background(palette.background)) {
            TabHost(app, insets)
            BottomBar(app, insets, Modifier.align(Alignment.BottomCenter))
            for (page in app.pages) key(page) { PageHost(app, page) { back -> PageContent(app, page.route, insets, back) } }
            if (app.pages.any { !it.leaving }) SelectionBar(app, insets, Modifier.align(Alignment.BottomCenter))
            app.viewer?.let { v ->
                key(v) {
                    Viewer(v, b.images, insets, b::photo, app.placeNames, viewerActions(app), { c, m -> b.Video(c, m) })
                }
            }
            OverlayHost(app.overlays, insets, if (app.viewer != null) 120.dp else BarHeight + 22.dp)
        }
    }
}

private fun viewerActions(app: AppState) = ViewerActions(
    share = { app.backend.share(listOf(it)) },
    favorite = { id ->
        app.viewer?.let { v -> app.toggleFavorite(listOf(id), v.timeline.isFavorite(v.timeline.indexOf(id)), quiet = true) }
    },
    addToAlbum = { addToAlbumSheet(app, listOf(it)) },
    trash = { app.trash(listOf(it)) },
    more = { id ->
        app.overlays.sheet { close ->
            val album = app.pages.lastOrNull()?.route.let { it as? Route.Grid }?.album
            ListRow("Buka dengan aplikasi lain", glyph = Glyph.Expand, onClick = { close(); app.backend.openWith(id) })
            ListRow("Jadikan wallpaper atau foto kontak", glyph = Glyph.Screen, onClick = { close(); app.backend.setAs(id) })
            if (album != null) {
                ListRow("Jadikan sampul album", glyph = Glyph.Albums, onClick = { close(); app.setCover(album, id) })
                ListRow("Keluarkan dari album", glyph = Glyph.Remove, onClick = { close(); app.removeFrom(album, listOf(id)) })
            }
        }
    },
    showOnMap = { i -> if (i.lat != null && i.lon != null) app.showOnMap(i.lat, i.lon) },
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
    Box(
        Modifier.fillMaxSize()
            .drawBehind { drawRect(Color.Black, alpha = 0.28f * page.shown.coerceIn(0f, 1f)) }
            .graphicsLayer {
                translationX = (1f - page.shown).coerceAtLeast(0f) * size.width
                shape = RoundedCornerShape(((1f - page.shown).coerceIn(0f, 1f) * 90).coerceAtMost(28f).dp)
                clip = page.shown < 1f
            }
            .background(bg).pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent() } },
    ) { content { page.leaving = true } }
}

@Composable
private fun PageContent(app: AppState, route: Route, insets: PaddingValues, back: () -> Unit) {
    when (route) {
        is Route.Grid -> GridPage(app, route.source, insets, route.title, album = route.album, onBack = back)
        Route.Search -> SearchScreen(app, insets, back)
        Route.Settings -> SettingsScreen(app, insets, back)
        Route.Folders -> FoldersScreen(app, insets, back)
        Route.AllPlaces -> AllPlacesScreen(app, insets, back)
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
            .widthIn(max = lerp(292.dp, 390.dp, wide.coerceIn(0f, 1.1f))).fillMaxWidth().height(BarHeight)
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
    val route = app.pages.lastOrNull { !it.leaving }?.route as? Route.Grid
    Row(modifier.fillMaxSize().padding(horizontal = 6.dp), Arrangement.SpaceEvenly, Alignment.CenterVertically) {
        if (route?.source == Source.Trash) {
            Action(Glyph.Restore, "Pulihkan") { app.restore(ids) }
            Action(Glyph.Trash, "Hapus") { app.deleteForever(ids) }
        } else {
            Action(Glyph.Share, "Bagikan") { app.backend.share(ids) }
            Action(Glyph.Add, "Album") { addToAlbumSheet(app, ids) }
            Action(Glyph.Heart, "Favorit") {
                val t = app.grids.values.map { it.timeline }.firstOrNull { t -> ids.all { t.indexOf(it) >= 0 } }
                app.toggleFavorite(ids, t != null && ids.all { t.isFavorite(t.indexOf(it)) })
            }
            if (route?.album != null) Action(Glyph.Remove, "Keluarkan") { app.removeFrom(route.album, ids) }
            Action(Glyph.Trash, "Buang") { app.trash(ids) }
        }
    }
}

@Composable
private fun Action(glyph: Glyph, label: String, color: Color = if (palette.dark) palette.ink else palette.background, onClick: () -> Unit) {
    Column(Modifier.press(label, onClick = onClick).padding(horizontal = 9.dp, vertical = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        GlyphIcon(glyph, color, 23.dp)
        Label(label, type(11.5.sp, 600, color))
    }
}
