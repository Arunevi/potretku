@file:OptIn(ExperimentalLayoutApi::class, ExperimentalFoundationApi::class)

package site.potretku.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.snapping.rememberSnapFlingBehavior
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneOffset
import kotlin.math.sqrt
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private fun many(n: Int) = if (n == 1) "1 foto" else "${Fmt.number(n)} foto"

/** Pilihan untuk satu foto atau lebih, sama di grid dan penampil. */
fun photoItems(app: AppState, ids: List<Long>, one: PhotoInfo?, timeline: Timeline?): List<Overlays.Item?> = buildList {
    val route = app.pages.lastOrNull { !it.leaving }?.route
    val album = (route as? Route.Grid)?.album
    val smart = app.smartAlbums
    val person = (route as? Route.Person)?.id
    val inArchive = one?.archived ?: ((route as? Route.Grid)?.source == Source.Archive)
    val inLock = route == Route.Locked
    if (one != null) add(Overlays.Item("Tambah ke album", Glyph.Albums) { addToAlbumSheet(app, ids) })
    if (album != null && album !in smart) {
        add(Overlays.Item("Keluarkan dari album ini", Glyph.Remove) { app.removeFrom(album, ids) })
        if (ids.size == 1) add(Overlays.Item("Jadikan sampul album", Glyph.Pin) { app.setCover(album, ids[0]) })
    }
    if (person != null) addAll(personPhotoItems(app, person, app.personNames[person] ?: "", ids))
    if (one != null && !one.video && app.viewer == null) add(Overlays.Item("Edit", Glyph.Edit) { app.edit(one.id) })
    if (isNotEmpty()) add(null)
    add(Overlays.Item("Ubah tanggal", Glyph.Calendar) { dateSheet(app, ids) })
    add(Overlays.Item("Ubah lokasi", Glyph.Places) { placeSheet(app, ids) })
    add(Overlays.Item(if (inArchive) "Keluarkan dari arsip" else "Arsipkan", Glyph.Archive) { app.archive(ids, !inArchive) })
    add(Overlays.Item(if (inLock) "Buka kuncinya" else "Kunci", Glyph.Lock) { app.lock(ids, !inLock) })
    if (one != null) {
        if (timeline != null && timeline.size > 1) add(Overlays.Item("Putar mulai dari sini", Glyph.Play) { app.play(timeline, "Putar otomatis", start = timeline.indexOf(one.id)) { app.viewer?.jumpTo(it) } })
        add(null)
        add(Overlays.Item("Buka dengan aplikasi lain", Glyph.Expand) { app.whole(ids) { app.backend.openWith(one.id) } })
        if (!one.video) add(Overlays.Item("Jadikan wallpaper", Glyph.Screen) { app.whole(ids) { app.backend.setAs(one.id) } })
    }
}

fun shareSheet(app: AppState, ids: List<Long>) = app.overlays.sheet("Bagikan ${many(ids.size)}") { close ->
    val p = palette
    var size by remember { mutableStateOf(2048) }
    var clean by remember { mutableStateOf(true) }
    var infos by remember { mutableStateOf<List<PhotoInfo>>(emptyList()) }
    LaunchedEffect(Unit) { infos = ids.take(200).mapNotNull { app.backend.photo(it) } }
    val located = infos.count { it.lat != null }
    Column(Modifier.padding(horizontal = 20.dp), Arrangement.spacedBy(14.dp)) {
        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items(ids.take(5)) { Cover(app.backend.images, it, Modifier.size(76.dp), 16.dp) }
            if (ids.size > 5) item { Box(Modifier.size(76.dp).clip(RoundedCornerShape(16.dp)).background(p.field), Alignment.Center) { Label("+${ids.size - 5}", type(16.sp, 700)) } }
        }
        Segments(listOf(0 to "Asli", 2048 to "Sedang", 1080 to "Kecil"), size, { size = it })
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Label("Hapus lokasi dari salinan", type(15.sp, 600))
                Label(if (located > 0) "${many(located)} menyimpan titik lokasi" else "Tidak ada lokasi di foto ini", type(13.sp, 500, p.ink2), maxLines = 2)
            }
            Toggle(clean, { clean = it }, "Hapus lokasi dari salinan")
        }
        val video = infos.any { it.video }
        if (video) Label("Video dikirim apa adanya, termasuk lokasinya.", type(13.sp, 500, p.ink2), maxLines = 2)
        val bytes = infos.sumOf { if (it.video) it.size.toDouble() else it.size * when (size) { 0 -> 1.0; 2048 -> 0.22; else -> 0.05 } }
        PillButton(if (infos.isEmpty() || ids.size > 200) "Bagikan" else "Bagikan, sekitar ${Fmt.size(bytes.toLong())}", {
            close()
            app.selection.clear()
            app.whole(ids) { app.backend.share(ids, size.takeIf { it > 0 }, clean && located > 0) }
        }, Modifier.fillMaxWidth(), glyph = Glyph.Share)
    }
}

/** Bulan yang punya foto, makin tinggi warnanya makin banyak fotonya. */
fun jumpSheet(app: AppState, grid: GridState) = app.overlays.sheet("Lompat ke tanggal") { close ->
    val p = palette
    val years = remember {
        val m = sortedMapOf<Int, IntArray>(compareByDescending { it })
        for (d in grid.timeline.days) LocalDate.ofEpochDay(d.toLong()).let { m.getOrPut(it.year) { IntArray(12) }[it.monthValue - 1]++ }
        m.toList()
    }
    val top = remember { years.maxOfOrNull { it.second.max() }?.coerceAtLeast(1) ?: 1 }
    LazyColumn(Modifier.padding(horizontal = 20.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
        items(years) { (y, m) ->
            Label("$y", type(19.sp, 800), Modifier.padding(bottom = 8.dp))
            Column(verticalArrangement = Arrangement.spacedBy(7.dp)) {
                for (r in 0 until 3) Row(horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                    for (c in 0 until 4) {
                        val b = r * 4 + c
                        val n = m[b]
                        val fill = if (n == 0) 0f else 0.14f + 0.6f * sqrt(n / top.toFloat())
                        Column(
                            Modifier.weight(1f).graphicsLayer { alpha = if (n == 0) 0.4f else 1f }.press("${Fmt.monthName(b)} $y, $n foto", enabled = n > 0) {
                                close()
                                grid.toDay(LocalDate.of(y, b + 1, 1).plusMonths(1).minusDays(1).toEpochDay().toInt())
                            }.height(54.dp).clip(RoundedCornerShape(16.dp)).background(p.field).drawBehind {
                                drawRect(p.accentSoft, Offset(0f, size.height * (1 - fill)), Size(size.width, size.height * fill))
                            },
                            Arrangement.Center, Alignment.CenterHorizontally,
                        ) {
                            Label(Fmt.monthName(b).take(3), type(14.sp, 700))
                            if (n > 0) Label(Fmt.number(n), type(11.5.sp, 500, p.ink2))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun RowScope.Wheel(values: List<String>, at: Int, weight: Float, onPick: (Int) -> Unit) {
    val p = palette
    val list = rememberLazyListState((at).coerceIn(0, values.size - 1))
    val center by remember { androidx.compose.runtime.derivedStateOf { list.firstVisibleItemIndex + if (list.firstVisibleItemScrollOffset > 60) 1 else 0 } }
    LaunchedEffect(values.size) { snapshotFlow { list.isScrollInProgress to center }.collect { (moving, c) -> if (!moving && c < values.size) onPick(c) } }
    LazyColumn(Modifier.weight(weight).height(210.dp), list, PaddingValues(vertical = 84.dp), horizontalAlignment = Alignment.CenterHorizontally, flingBehavior = rememberSnapFlingBehavior(list)) {
        items(values.size) { i ->
            val on = i == center
            Box(Modifier.fillMaxWidth().height(42.dp), Alignment.Center) {
                Label(values[i], type(if (on) 18.sp else 15.sp, if (on) 800 else 500, if (on) p.ink else p.ink3).copy(textAlign = TextAlign.Center))
            }
        }
    }
}

fun dateSheet(app: AppState, ids: List<Long>) = app.overlays.sheet("Ubah tanggal") { close ->
    var start by remember { mutableStateOf<LocalDateTime?>(null) }
    LaunchedEffect(Unit) { start = app.backend.photo(ids[0])?.let { LocalDateTime.ofEpochSecond(it.taken, 0, ZoneOffset.UTC) } }
    val s = start ?: return@sheet
    var day by remember { mutableStateOf(s.dayOfMonth) }
    var month by remember { mutableStateOf(s.monthValue) }
    var year by remember { mutableStateOf(s.year) }
    var hour by remember { mutableStateOf(s.hour) }
    var minute by remember { mutableStateOf(s.minute) }
    val p = palette
    val last = LocalDate.ofEpochDay(app.backend.today().toLong()).year
    val from = minOf(1970, s.year)
    val len = LocalDate.of(year, month, 1).lengthOfMonth()
    Label(
        if (ids.size > 1) "Tanggal foto pertama. Foto lain ikut bergeser sama jauhnya." else "File fotonya tidak diubah, hanya urutannya di Potretku.",
        type(13.5.sp, 500, p.ink2), Modifier.padding(horizontal = 20.dp), 2,
    )
    Box(Modifier.padding(horizontal = 16.dp, vertical = 8.dp).fillMaxWidth(), Alignment.Center) {
        Box(Modifier.fillMaxWidth().height(42.dp).clip(RoundedCornerShape(14.dp)).background(p.field))
        Row {
            Wheel((1..31).map { "$it" }, day - 1, 0.8f) { day = it + 1 }
            Wheel((0..11).map { Fmt.monthName(it).take(3) }, month - 1, 1f) { month = it + 1 }
            Wheel((from..last).map { "$it" }, year - from, 1.2f) { year = from + it }
            Spacer(Modifier.width(10.dp))
            Wheel((0..23).map { "%02d".format(it) }, hour, 0.8f) { hour = it }
            Wheel((0..59).map { "%02d".format(it) }, minute, 0.8f) { minute = it }
        }
    }
    val t = LocalDateTime.of(year, month, day.coerceAtMost(len), hour, minute, s.second).toEpochSecond(ZoneOffset.UTC)
    Label("${Fmt.fullDate(t)}, ${Fmt.clock(t)}", type(14.5.sp, 700), Modifier.padding(horizontal = 20.dp).padding(bottom = 14.dp))
    PillButton("Simpan", {
        close()
        app.setTaken(ids, t)
    }, Modifier.padding(horizontal = 20.dp).fillMaxWidth())
}

@Composable
fun SearchField(hint: String, value: String, glyph: Glyph = Glyph.Search, focus: Boolean = false, onDone: () -> Unit = {}, onChange: (String) -> Unit) {
    val p = palette
    val here = remember { FocusRequester() }
    if (focus) LaunchedEffect(Unit) {
        delay(120)
        here.requestFocus()
    }
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(23.dp)).background(p.field).padding(horizontal = 15.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        GlyphIcon(glyph, p.ink2, 20.dp)
        Spacer(Modifier.width(10.dp))
        Box(Modifier.weight(1f)) {
            if (value.isEmpty()) Label(hint, type(15.sp, 500, p.ink3))
            BasicTextField(
                value, onChange, Modifier.fillMaxWidth().focusRequester(here), textStyle = type(15.sp, 600), singleLine = true, cursorBrush = SolidColor(p.accent),
                keyboardOptions = KeyboardOptions(KeyboardCapitalization.Words, imeAction = ImeAction.Done), keyboardActions = KeyboardActions { onDone() },
            )
        }
    }
}

fun placeSheet(app: AppState, ids: List<Long>) = app.overlays.sheet("Ubah lokasi") { close ->
    var q by remember { mutableStateOf("") }
    var hits by remember { mutableStateOf<List<FoundPlace>>(emptyList()) }
    LaunchedEffect(q) {
        if (q.isBlank()) {
            hits = app.backend.places().take(30).map { FoundPlace(it.name, it.region, it.country, it.lat, it.lon) }
        } else {
            delay(90)
            hits = app.backend.findPlaces(q)
        }
    }
    Column(Modifier.padding(horizontal = 20.dp)) {
        SearchField("Cari kota", q) { q = it }
        Label("File fotonya tidak diubah, hanya catatan di Potretku.", type(13.sp, 500, palette.ink2), Modifier.padding(top = 9.dp), 2)
    }
    fun pick(f: FoundPlace?) {
        close()
        app.setPlace(ids, f)
    }
    LazyColumn(Modifier.padding(top = 8.dp).heightIn(min = 300.dp)) {
        items(hits) { h -> ListRow(h.name, sub = listOf(h.region, h.country).filter { it.isNotEmpty() && it != h.name }.joinToString(", ").ifEmpty { null }, glyph = Glyph.Places, onClick = { pick(h) }) }
        if (q.isBlank()) item { ListRow("Tanpa lokasi", sub = "Hapus lokasi dari catatan foto ini", glyph = Glyph.Close, onClick = { pick(null) }) }
        if (q.isNotBlank() && hits.isEmpty()) item { Label("Tidak ada yang cocok.", type(14.sp, 500, palette.ink2), Modifier.padding(20.dp)) }
    }
}

fun newAlbumSheet(app: AppState) = app.overlays.sheet("Buat album") { close ->
    ListRow("Pilih sendiri", sub = "Kamu yang menentukan foto mana saja", glyph = Glyph.Albums, tint = palette.ink, onClick = { close(); app.newAlbum() })
    ListRow("Album pintar", sub = "Terisi otomatis menurut orang, tempat, tahun, atau jenis", glyph = Glyph.Magic, onClick = { close(); smartSheet(app, null) })
}

/** Dua orang atau lebih: harus satu foto, atau cukup salah satunya. */
val TOGETHER = listOf(false to "Ada bersama", true to "Salah satu")

private val KINDS = listOf("video" to "Video", "foto" to "Foto", "favorit" to "Favorit", "tangkapan" to "Tangkapan layar", "bergerak" to "Foto bergerak")

fun smartSheet(app: AppState, album: AlbumInfo?) = app.overlays.sheet(if (album == null) "Album pintar" else "Ubah aturan") { close ->
    val p = palette
    var rule by remember { mutableStateOf(album?.rule ?: SmartRule()) }
    var name by remember { mutableStateOf(album?.name ?: "") }
    var places by remember { mutableStateOf<List<String>>(emptyList()) }
    var years by remember { mutableStateOf<List<Int>>(emptyList()) }
    var match by remember { mutableStateOf(Timeline.Empty) }
    var people by remember { mutableStateOf<List<PersonInfo>>(emptyList()) }
    LaunchedEffect(Unit) {
        people = app.backend.people.people().filter { it.name.isNotEmpty() && (!it.hidden || it.uid in rule.people) }
        val all = app.backend.places()
        val countries = all.groupBy { it.country }.mapValues { e -> e.value.sumOf { it.count } }.toList().sortedByDescending { it.second }.map { it.first }
        val regions = all.groupBy { it.region }.filter { it.key.isNotEmpty() && it.value.size > 1 }.keys
        places = ((album?.rule?.places ?: emptyList()) + all.take(12).map { it.name } + regions.take(5) + countries.take(5)).distinct()
        years = app.backend.timeline(Source.All).days.asSequence().map { LocalDate.ofEpochDay(it.toLong()).year }.distinct().toList()
    }
    LaunchedEffect(rule) { match = if (rule.isEmpty) Timeline.Empty else app.backend.timeline(Source.Smart(rule)) }
    fun <T> List<T>.flip(v: T) = if (v in this) this - v else this + v
    Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 20.dp)) {
        SearchField("Nama, terisi otomatis kalau kosong", name, Glyph.Edit) { if (it.length <= 60) name = it }
        ChipGroup("Orang", people, { it.uid in rule.people }, { it.name }) { rule = rule.copy(people = rule.people.flip(it.uid)) }
        if (rule.people.size > 1) Segments(TOGETHER, rule.anyPerson, { rule = rule.copy(anyPerson = it) }, Modifier.padding(top = 10.dp))
        ChipGroup("Tempat", places, { it in rule.places }, { it }) { rule = rule.copy(places = rule.places.flip(it)) }
        ChipGroup("Tahun", years, { it in rule.years }, { "$it" }) { rule = rule.copy(years = rule.years.flip(it)) }
        ChipGroup("Jenis", KINDS, { it.first in rule.kinds }, { it.second }) { k ->
            // Video dan foto saling meniadakan.
            val other = when (k.first) { "video" -> "foto"; "foto" -> "video"; else -> "" }
            rule = rule.copy(kinds = (rule.kinds - other).flip(k.first))
        }
    }
    Row(Modifier.padding(horizontal = 20.dp, vertical = 14.dp).height(44.dp), Arrangement.spacedBy(7.dp), Alignment.CenterVertically) {
        for (id in match.ids.take(6)) Cover(app.backend.images, id, Modifier.size(44.dp), 12.dp)
        if (match.isEmpty) Label(if (rule.isEmpty) "Pilih minimal satu aturan" else "Belum ada yang cocok", type(13.5.sp, 500, p.ink2))
    }
    val ok = !match.isEmpty
    PillButton(if (ok) "${if (album == null) "Buat" else "Simpan"}, ${many(match.size)}" else "Buat album", {
        if (!ok) return@PillButton
        close()
        val who = people.filter { it.uid in rule.people }.joinToString(if (rule.anyPerson) " atau " else " dan ") { it.name }
        val auto = (listOf(who).filter { it.isNotEmpty() } + rule.places + rule.years.sorted().map { "$it" } + rule.kinds.mapNotNull { k -> KINDS.find { it.first == k }?.second }).joinToString(", ").take(60)
        val n = name.trim().ifEmpty { auto }
        val cover = match.best()
        app.scope.launch {
            if (album == null) {
                val id = app.backend.createSmartAlbum(n, rule)
                app.push(Route.Grid(Source.Album(id), n, id, cover))
            } else {
                app.backend.setAlbumRule(album.id, n, rule)
                app.retitle(album.id, n)
            }
        }
    }, Modifier.padding(horizontal = 20.dp).fillMaxWidth().graphicsLayer { alpha = if (ok) 1f else 0.42f })
}

@Composable
private fun <T> ChipGroup(title: String, all: List<T>, on: (T) -> Boolean, label: (T) -> String, onPick: (T) -> Unit) {
    if (all.isEmpty()) return
    val p = palette
    Label(title, type(14.sp, 600, p.ink2), Modifier.padding(top = 18.dp, bottom = 9.dp))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (v in all) {
            Chip(label(v), on(v)) { onPick(v) }
        }
    }
}

