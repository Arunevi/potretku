package site.potretku.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private class AlbumsData(val counts: Counts, val albums: List<AlbumInfo>, val folders: List<FolderInfo>)

@Composable
fun AlbumsScreen(app: AppState, insets: PaddingValues) {
    val b = app.backend
    var data by remember { mutableStateOf<AlbumsData?>(null) }
    LaunchedEffect(b.revision.value) { data = AlbumsData(b.counts(), b.albums(), b.folders()) }
    val p = palette
    Box(Modifier.fillMaxSize().background(p.background)) {
        val x = data ?: return@Box
        LazyVerticalGrid(
            GridCells.Fixed(6), Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp, insets.calculateTopPadding() + 8.dp, 16.dp, insets.calculateBottomPadding() + BarHeight + 40.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            val full: androidx.compose.foundation.lazy.grid.LazyGridItemSpanScope.() -> GridItemSpan = { GridItemSpan(6) }
            item(span = full) {
                Row(Modifier.fillMaxWidth().padding(start = 2.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    Label("Album", type(27.sp, 800), Modifier.weight(1f))
                    RoundButton(Glyph.Search, "Cari", { app.push(Route.Search) })
                    RoundButton(Glyph.Settings, "Pengaturan", { app.push(Route.Settings) })
                }
            }
            val c = x.counts
            val smart = listOf(
                Quad("Favorit", Glyph.Heart, c.favorites.count) { app.push(Route.Grid(Source.Favorites, "Favorit")) },
                Quad("Video", Glyph.Video, c.videos.count) { app.push(Route.Grid(Source.Videos, "Video")) },
                Quad("Tangkapan layar", Glyph.Screen, c.screenshots.count) { app.push(Route.Grid(Source.Screenshots, "Tangkapan layar")) },
                Quad("Arsip", Glyph.Archive, c.archived) { app.push(Route.Grid(Source.Archive, "Arsip")) },
                Quad("Terkunci", Glyph.Lock, null) { app.push(Route.Locked) },
                Quad("Sampah", Glyph.Trash, c.trash) { app.push(Route.Grid(Source.Trash, "Sampah")) },
            )
            items(smart, key = { it.name }, span = { GridItemSpan(2) }) { q ->
                Column(
                    Modifier.fillMaxWidth().press(q.name, onClick = q.open).height(94.dp).clip(RoundedCornerShape(20.dp)).background(p.field).padding(13.dp),
                    Arrangement.SpaceBetween,
                ) {
                    GlyphIcon(q.glyph, p.accent, 24.dp)
                    Column {
                        Label(q.name, type(13.5.sp, 700))
                        Label(q.count?.let { Fmt.number(it) } ?: "Hanya kamu", type(12.sp, 500, p.ink2))
                    }
                }
            }
            item(span = full) { SectionTitle("Album saya", "Buat album") { newAlbumSheet(app) } }
            if (x.albums.isEmpty()) item(span = { GridItemSpan(3) }) {
                Column(Modifier.press("Album baru") { newAlbumSheet(app) }) {
                    Box(Modifier.fillMaxWidth().aspectRatio(1.12f).clip(RoundedCornerShape(20.dp)).background(p.accentSoft), Alignment.Center) { GlyphIcon(Glyph.Add, p.accent, 30.dp) }
                    Label("Album baru", type(14.5.sp, 700), Modifier.padding(start = 3.dp, top = 8.dp))
                }
            }
            items(x.albums, key = { "a${it.id}" }, span = { GridItemSpan(3) }) { a ->
                var at by remember { mutableStateOf(androidx.compose.ui.geometry.Rect.Zero) }
                Column(Modifier.press(a.name, scale = 0.96f) { app.push(Route.Grid(Source.Album(a.id), a.name, a.id, a.cover), at) }) {
                    Box(Modifier.fillMaxWidth().aspectRatio(1.12f).onGloballyPositioned { at = it.boundsInRoot() }) {
                        TripleCover(b.images, listOfNotNull(a.cover) + a.more)
                        if (a.rule != null) Box(Modifier.align(Alignment.BottomEnd).padding(8.dp).clip(androidx.compose.foundation.shape.CircleShape).background(p.glass).padding(6.dp)) { GlyphIcon(Glyph.Magic, p.accent, 17.dp) }
                    }
                    Label(a.name, type(14.5.sp, 700), Modifier.padding(start = 3.dp, top = 8.dp))
                    Label("${Fmt.number(a.count)} foto", type(12.5.sp, 500, p.ink2), Modifier.padding(start = 3.dp))
                }
            }
            item(span = full) { SectionTitle("Folder di HP", "Atur") { app.push(Route.Folders) } }
            items(x.folders, key = { "f${it.id}" }, span = { GridItemSpan(2) }) { f ->
                Tile(app, f.name, f.count, f.cover, 1f, 13.5f) { app.push(Route.Grid(Source.Folder(f.id), f.name, cover = f.cover), it) }
            }
        }
    }
}

private class Quad(val name: String, val glyph: Glyph, val count: Int?, val open: () -> Unit)

/** Satu sampul besar dan dua kecil di sampingnya. */
@Composable
fun TripleCover(images: ImageSource, ids: List<Long>) {
    if (ids.size < 3) {
        Cover(images, ids.firstOrNull(), Modifier.fillMaxSize(), 20.dp)
        return
    }
    Row(Modifier.fillMaxSize().clip(RoundedCornerShape(20.dp)), Arrangement.spacedBy(2.dp)) {
        Cover(images, ids[0], Modifier.weight(2f).fillMaxSize(), 0.dp)
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Cover(images, ids[1], Modifier.weight(1f).fillMaxWidth(), 0.dp)
            Cover(images, ids[2], Modifier.weight(1f).fillMaxWidth(), 0.dp)
        }
    }
}

@Composable
fun SectionTitle(text: String, action: String? = null, onAction: () -> Unit = {}) {
    Row(Modifier.fillMaxWidth().padding(start = 2.dp, top = 14.dp), verticalAlignment = Alignment.CenterVertically) {
        Label(text, type(18.sp, 800), Modifier.weight(1f))
        if (action != null) Box(Modifier.press(action, onClick = onAction).padding(8.dp)) { Label(action, type(14.sp, 700, palette.accent)) }
    }
}

@Composable
private fun Tile(app: AppState, name: String, count: Int, cover: Long?, ratio: Float, text: Float = 14.5f, onClick: (androidx.compose.ui.geometry.Rect) -> Unit) {
    var at by remember { mutableStateOf(androidx.compose.ui.geometry.Rect.Zero) }
    Column(Modifier.press(name, scale = 0.96f) { onClick(at) }) {
        Cover(app.backend.images, cover, Modifier.fillMaxWidth().aspectRatio(ratio).onGloballyPositioned { at = it.boundsInRoot() }, 20.dp)
        Label(name, type(text.sp, 700), Modifier.padding(start = 3.dp, top = 8.dp))
        Label(Fmt.number(count), type(12.5.sp, 500, palette.ink2), Modifier.padding(start = 3.dp))
    }
}
