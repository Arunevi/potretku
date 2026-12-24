package site.potretku.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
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
            val smart = listOfNotNull(
                Quad("Favorit", Glyph.Heart, c.favorites.count, Source.Favorites),
                Quad("Video", Glyph.Video, c.videos.count, Source.Videos),
                Quad("Tangkapan layar", Glyph.Screen, c.screenshots.count, Source.Screenshots),
                if (c.motion.count > 0) Quad("Foto bergerak", Glyph.Motion, c.motion.count, Source.Motion) else null,
                Quad("Sampah", Glyph.Trash, c.trash, Source.Trash),
            )
            items(smart, key = { it.name }, span = { GridItemSpan(3) }) { q ->
                Row(
                    Modifier.fillMaxWidth().press(q.name) { app.push(Route.Grid(q.source, q.name)) }.height(58.dp).clip(RoundedCornerShape(17.dp)).background(p.field)
                        .padding(horizontal = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    GlyphIcon(q.glyph, p.accent, 22.dp)
                    Spacer(Modifier.width(11.dp))
                    Column {
                        Label(q.name, type(14.sp, 700))
                        Label(Fmt.number(q.count), type(12.sp, 500, p.ink2))
                    }
                }
            }
            item(span = full) { SectionTitle("Album saya") }
            item(span = { GridItemSpan(3) }) {
                Column(Modifier.press("Album baru") { app.newAlbum() }) {
                    Box(Modifier.fillMaxWidth().aspectRatio(1.12f).clip(RoundedCornerShape(20.dp)).background(p.accentSoft), Alignment.Center) { GlyphIcon(Glyph.Add, p.accent, 30.dp) }
                    Label("Album baru", type(14.5.sp, 700), Modifier.padding(start = 3.dp, top = 8.dp))
                    Label("Pilih foto lalu tambahkan", type(12.5.sp, 500, p.ink2), Modifier.padding(start = 3.dp))
                }
            }
            items(x.albums, key = { "a${it.id}" }, span = { GridItemSpan(3) }) { a ->
                Tile(app, a.name, a.count, a.cover, 1.12f) { app.push(Route.Grid(Source.Album(a.id), a.name, a.id)) }
            }
            item(span = full) { SectionTitle("Folder di HP", "Atur") { app.push(Route.Folders) } }
            items(x.folders, key = { "f${it.id}" }, span = { GridItemSpan(2) }) { f ->
                Tile(app, f.name, f.count, f.cover, 1f, 13.5f) { app.push(Route.Grid(Source.Folder(f.id), f.name)) }
            }
        }
    }
}

private class Quad(val name: String, val glyph: Glyph, val count: Int, val source: Source)

@Composable
fun SectionTitle(text: String, action: String? = null, onAction: () -> Unit = {}) {
    Row(Modifier.fillMaxWidth().padding(start = 2.dp, top = 14.dp), verticalAlignment = Alignment.CenterVertically) {
        Label(text, type(18.sp, 800), Modifier.weight(1f))
        if (action != null) Box(Modifier.press(action, onClick = onAction).padding(8.dp)) { Label(action, type(14.sp, 700, palette.accent)) }
    }
}

@Composable
private fun Tile(app: AppState, name: String, count: Int, cover: Long?, ratio: Float, text: Float = 14.5f, onClick: () -> Unit) {
    Column(Modifier.press(name, scale = 0.96f, onClick = onClick)) {
        Cover(app.backend.images, cover, Modifier.fillMaxWidth().aspectRatio(ratio), 20.dp)
        Label(name, type(text.sp, 700), Modifier.padding(start = 3.dp, top = 8.dp))
        Label(Fmt.number(count), type(12.5.sp, 500, palette.ink2), Modifier.padding(start = 3.dp))
    }
}
