package site.potretku.ui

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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

@Composable
fun PlainHeader(title: String, insets: PaddingValues, onBack: () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(top = insets.calculateTopPadding()).height(TopBar).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        RoundButton(Glyph.Back, "Kembali", onBack)
        Spacer(Modifier.width(4.dp))
        Label(title, type(17.sp, 800))
    }
}

@Composable
fun SettingsScreen(app: AppState, insets: PaddingValues, onBack: () -> Unit) {
    val p = palette
    val b = app.backend
    Column(Modifier.fillMaxSize().background(p.background)) {
        PlainHeader("Pengaturan", insets, onBack)
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = insets.calculateBottomPadding() + 30.dp)) {
            Group("Tema") {
                Segments(ThemeChoice.entries.map { it to it.label }, app.theme, app::changeTheme, Modifier.padding(horizontal = 20.dp))
                AccentRow(app)
            }
            Group("Grid foto") {
                Column(Modifier.padding(horizontal = 20.dp), Arrangement.spacedBy(12.dp)) {
                    Segments(Density5.entries.map { it to it.label }, app.density, app::changeDensity)
                    Segments(listOf(false to "Ikut bentuk foto", true to "Kotak"), app.gridStyle.square, { app.changeStyle(app.gridStyle.copy(square = it)) })
                    Segments(listOf(false to "Rapat", true to "Lega"), app.gridStyle.roomy, { app.changeStyle(app.gridStyle.copy(roomy = it)) })
                }
                Spacer(Modifier.height(6.dp))
                ListRow("Kurangi gerakan", sub = "Layar berpindah tanpa animasi", glyph = Glyph.Motion, onClick = { app.changeCalm(!app.calm) }) {
                    Toggle(app.calm, app::changeCalm, "Kurangi gerakan")
                }
                ListRow("Kilas balik di atas Foto", sub = "Perjalanan dan hari lama yang layak dilihat lagi", glyph = Glyph.Calendar, onClick = { app.changeMemories(!app.memories) }) {
                    Toggle(app.memories, app::changeMemories, "Kilas balik di atas Foto")
                }
                ListRow("Folder yang ditampilkan", sub = "Pilih folder yang muncul di layar Foto", glyph = Glyph.Folder, onClick = { app.push(Route.Folders) }) { GlyphIcon(Glyph.Forward, p.ink3, 18.dp) }
            }
            Group("Cadangan") {
                ListRow("Sync ke NAS", sub = syncLine(b.syncer.view.value), glyph = Glyph.Cloud, onClick = { app.push(Route.Sync) }) { GlyphIcon(Glyph.Forward, p.ink3, 18.dp) }
            }
            Group("Rapikan") {
                ListRow("Foto mirip", sub = "Pilih yang terbaik dari jepretan beruntun", glyph = Glyph.Twins, onClick = { app.push(Route.Similar) }) { GlyphIcon(Glyph.Forward, p.ink3, 18.dp) }
            }
            Group("Orang") {
                val f = b.people.status.value
                val on = b.people.enabled.value
                ListRow("Kenali wajah", sub = "Mengelompokkan foto menurut orangnya, seluruhnya di HP ini", glyph = Glyph.Face, onClick = { b.people.enable(!on) }) { Toggle(on, b.people::enable, "Kenali wajah") }
                if (on && f.total > 0) {
                    ListRow(if (f.left == 0) "Pemindaian selesai" else if (f.running) "Sedang memindai" else "Belum selesai dipindai", sub = scanText(f), glyph = Glyph.People)
                    if (f.left > 0) Box(Modifier.padding(start = 59.dp, bottom = 6.dp)) { ScanButton(app, f) }
                }
            }
            Group("Izin") {
                val a = b.access.value
                ListRow(
                    "Foto dan video", glyph = Glyph.Photos, onClick = b::requestAccess,
                    sub = when (a) {
                        Access.Full -> "Semua foto bisa dilihat Potretku"
                        Access.Partial -> "Hanya sebagian foto yang kamu pilih. Ketuk untuk mengubah."
                        Access.None -> "Belum diberikan. Ketuk untuk memberi izin."
                    },
                )
                ListRow(
                    "Lokasi foto", glyph = Glyph.Places, onClick = if (b.locationAccess.value) null else b::requestLocation,
                    sub = if (b.locationAccess.value) "Lokasi di dalam foto dibaca di HP ini saja, untuk layar Tempat" else "Belum diberikan, jadi layar Tempat kosong. Ketuk untuk memberi izin.",
                )
                b.scan.value?.let { ListRow("Membaca lokasi foto", glyph = Glyph.Info, sub = "Tersisa ${Fmt.number(it.left)} dari ${Fmt.number(it.total)}") }
            }
            Group("Tentang") {
                ListRow("Potretku ${b.version}", sub = "Foto hanya keluar dari HP ini ke NAS yang kamu pasangkan sendiri. Selain itu, internet hanya dipakai untuk mengambil versi baru.", glyph = Glyph.Lock)
                UpdateRow(app)
                ListRow("Sumber data", sub = "Nama tempat dari GeoNames (CC BY 4.0). Peta dari Natural Earth. Huruf Plus Jakarta Sans (OFL). Pengenal wajah YuNet (MIT) dan SFace (Apache 2.0) dari OpenCV Zoo.", glyph = Glyph.Info)
            }
        }
    }
}

@Composable
private fun AccentRow(app: AppState) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp).padding(top = 16.dp), Arrangement.SpaceBetween) {
        for (a in Accent.entries) {
            val on = app.accent == a
            val c = if (palette.dark) a.dark else a.light
            val ring by androidx.compose.animation.core.animateFloatAsState(if (on) 1f else 0f, motion(LocalReduceMotion.current, pegas(420f, 0.7f)))
            Column(Modifier.width(62.dp).press("Warna ${a.label}") { app.changeAccent(a) }, horizontalAlignment = Alignment.CenterHorizontally) {
                androidx.compose.foundation.Canvas(Modifier.size(44.dp)) {
                    drawCircle(c, size.width * (0.42f - 0.08f * ring))
                    drawCircle(c, size.width * 0.47f, alpha = ring.coerceIn(0f, 1f), style = androidx.compose.ui.graphics.drawscope.Stroke(2.4.dp.toPx()))
                }
                Label(a.label, type(12.sp, if (on) 700 else 500, if (on) palette.ink else palette.ink2), Modifier.padding(top = 4.dp))
            }
        }
    }
}

@Composable
private fun Group(title: String, content: @Composable () -> Unit) {
    Label(title, type(14.sp, 700, palette.accent), Modifier.padding(start = 20.dp, top = 22.dp, bottom = 10.dp))
    content()
}

@Composable
fun FoldersScreen(app: AppState, insets: PaddingValues, onBack: () -> Unit) {
    val b = app.backend
    var list by remember { mutableStateOf<List<FolderInfo>>(emptyList()) }
    LaunchedEffect(b.revision.value) { list = b.folders() }
    Column(Modifier.fillMaxSize().background(palette.background)) {
        PlainHeader("Folder yang ditampilkan", insets, onBack)
        LazyColumn(contentPadding = PaddingValues(bottom = insets.calculateBottomPadding() + 30.dp)) {
            item { Label("Folder yang dimatikan tidak muncul di Foto, Tempat, dan Cari. Isinya tetap ada di Album.", type(14.sp, 500, palette.ink2).copy(lineHeight = 20.sp), Modifier.padding(horizontal = 20.dp, vertical = 8.dp), 4) }
            items(list, key = { it.id }) { f ->
                Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Cover(b.images, f.cover, Modifier.size(52.dp))
                    Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
                        Label(f.name, type(15.5.sp, 700))
                        Label("${Fmt.number(f.count)}  ·  ${f.path}", type(12.5.sp, 500, palette.ink2))
                    }
                    Toggle(!f.hidden, { on ->
                        list = list.map { if (it.id == f.id) it.copy(hidden = !on) else it }
                        app.scope.launch { b.setFolderHidden(f.id, !on) }
                    }, f.name)
                }
            }
        }
    }
}
