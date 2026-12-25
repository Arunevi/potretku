package site.potretku.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay

private object SearchKey

/** Dua orang atau lebih disebut, jadi perlu ditanya bersama atau salah satu. */
private val SearchOutcome.together get() = chips.count { it.kind == ChipKind.Person } > 1

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SearchScreen(app: AppState, insets: PaddingValues, onBack: () -> Unit) {
    val b = app.backend
    val p = palette
    val d = LocalDensity.current
    val focus = remember { FocusRequester() }
    val keyboard = LocalFocusManager.current
    val scope = rememberCoroutineScope()
    val decay = androidx.compose.animation.rememberSplineBasedDecay<Float>()
    val grid = remember { GridState(scope, app.density, decay) }
    var text by remember { mutableStateOf(TextFieldValue("")) }
    var found by remember { mutableStateOf<SearchOutcome?>(null) }
    var people by remember { mutableStateOf<List<PersonInfo>>(emptyList()) }
    var anyPerson by remember { mutableStateOf(false) }
    var ideas by remember { mutableStateOf<List<Suggestion>>(emptyList()) }
    DisposableEffect(Unit) {
        app.grids[SearchKey] = grid
        onDispose { app.grids.remove(SearchKey) }
    }
    grid.onDensity = app::changeDensity
    LaunchedEffect(app.gridStyle) { grid.restyle(app.gridStyle) }
    LaunchedEffect(Unit) {
        ideas = b.suggestions()
        delay(260)
        if (text.text.isEmpty()) focus.requestFocus()
    }
    LaunchedEffect(b.revision.value) { people = b.people.people().filter { it.name.isNotEmpty() && !it.hidden } }
    LaunchedEffect(text.text, anyPerson, b.revision.value) {
        val q = text.text.trim()
        if (q.isEmpty()) {
            found = null
            return@LaunchedEffect
        }
        delay(70)
        val r = b.search(q, anyPerson)
        grid.submit(r.photos)
        found = r
        app.gridChanged(grid)
    }
    LaunchedEffect(grid.scroll > 4) { if (grid.scroll > 4) keyboard.clearFocus() }

    fun fill(s: String, more: Boolean = false) {
        val t = if (more && text.text.isNotBlank()) "${text.text.trim()} $s" else s
        text = TextFieldValue(t, TextRange(t.length))
        keyboard.clearFocus()
    }

    val head = insets.calculateTopPadding() + 66.dp
    Box(Modifier.fillMaxSize().background(p.background)) {
        val r = found
        if (r != null) {
            val top = head + (if (r.chips.isEmpty()) 0.dp else 44.dp) + if (r.together) 52.dp else 0.dp
            PhotoGrid(
                grid, b.images, app.selection, GridLabels(b.today(), app.placeNames), topPad = with(d) { top.roundToPx() },
                bottomPad = with(d) { (insets.calculateBottomPadding() + BarHeight + 28.dp).roundToPx() },
            ) { app.openViewer(grid, it, with(d) { head.toPx() }, 0f, false) }
            if (r.photos.isEmpty) EmptyNote("Tidak ketemu", "Coba nama orang, kota, bulan, tahun, atau jenisnya. Misalnya “video Bandung 2022”.", Modifier.align(Alignment.Center))
            Scrubber(grid, top + 8.dp, insets.calculateBottomPadding() + BarHeight + 28.dp)
        } else {
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(top = head, bottom = insets.calculateBottomPadding() + 40.dp)) {
                val places = ideas.filter { it.query.toIntOrNull() == null }
                val years = ideas.filter { it.query.toIntOrNull() != null }
                if (people.isNotEmpty()) {
                    Label("Orang", type(18.sp, 800), Modifier.padding(start = 18.dp, top = 12.dp, bottom = 12.dp))
                    LazyRow(contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        items(people, key = { it.id }) { q ->
                            Column(Modifier.width(72.dp).press(q.name) { fill(q.name) }, horizontalAlignment = Alignment.CenterHorizontally) {
                                Portrait(b.people, q.face, Modifier.size(72.dp, 88.dp))
                                Label(q.name, type(13.sp, 700), Modifier.padding(top = 6.dp))
                            }
                        }
                    }
                    Spacer(Modifier.height(14.dp))
                }
                Label("Jenis", type(18.sp, 800), Modifier.padding(start = 18.dp, top = 12.dp, bottom = 10.dp))
                FlowRow(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
                    for ((n, g) in listOf("Video" to Glyph.Video, "Favorit" to Glyph.Heart, "Tangkapan layar" to Glyph.Screen, "Foto bergerak" to Glyph.Motion)) {
                        ChipView(n, g) { fill(n) }
                    }
                }
                if (places.isNotEmpty()) {
                    Label("Tempat", type(18.sp, 800), Modifier.padding(start = 18.dp, top = 26.dp, bottom = 12.dp))
                    Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp), Arrangement.spacedBy(14.dp)) {
                        for (s in places) Column(Modifier.width(82.dp).press(s.label) { fill(s.query) }, horizontalAlignment = Alignment.CenterHorizontally) {
                            Cover(b.images, s.cover, Modifier.size(82.dp), 41.dp)
                            Label(s.label, type(13.sp, 700), Modifier.padding(top = 8.dp))
                            Label(Fmt.number(s.count), type(12.sp, 500, p.ink2))
                        }
                    }
                }
                if (years.isNotEmpty()) {
                    Label("Tahun", type(18.sp, 800), Modifier.padding(start = 18.dp, top = 26.dp, bottom = 12.dp))
                    Column(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(10.dp)) {
                        for (row in years.chunked(3)) Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            for (s in row) YearTile(b.images, s, Modifier.weight(1f)) { fill(s.query) }
                            repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
                        }
                    }
                }
            }
        }
        Column(Modifier.fillMaxWidth().background(p.background.copy(alpha = 0.96f)).padding(top = insets.calculateTopPadding())) {
            Row(Modifier.fillMaxWidth().height(62.dp).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                if (app.selection.active) {
                    RoundButton(Glyph.Close, "Batal memilih", { app.selection.clear() })
                    RollingLabel("${Fmt.number(app.selection.ids.size)} dipilih", Modifier.weight(1f).padding(start = 4.dp))
                } else {
                    RoundButton(Glyph.Back, "Kembali", onBack)
                    Row(Modifier.weight(1f).height(46.dp).clip(RoundedCornerShape(23.dp)).background(p.field).padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.weight(1f)) {
                            if (text.text.isEmpty()) Label("Misalnya video Bandung 2022", type(15.sp, 500, p.ink3))
                            BasicTextField(
                                text, { text = it }, Modifier.fillMaxWidth().focusRequester(focus), textStyle = type(15.sp, 600), singleLine = true,
                                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions { keyboard.clearFocus() },
                                cursorBrush = SolidColor(p.accent),
                            )
                        }
                        if (text.text.isNotEmpty()) RoundButton(Glyph.Close, "Hapus tulisan", { text = TextFieldValue(""); focus.requestFocus() }, side = 38.dp, icon = 18.dp, color = p.ink2)
                    }
                    Spacer(Modifier.width(8.dp))
                }
            }
            if (r != null && r.chips.isNotEmpty()) {
                Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(start = 14.dp, end = 14.dp, bottom = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                    for (c in r.chips) ChipView(
                        c.label,
                        when (c.kind) {
                            ChipKind.Date -> Glyph.Calendar
                            ChipKind.Place -> Glyph.Places
                            ChipKind.Type -> Glyph.Photos
                            ChipKind.Album -> Glyph.Albums
                            ChipKind.Text -> Glyph.Search
                            ChipKind.Person -> Glyph.People
                        },
                        true,
                    ) {}
                    Label("${Fmt.number(r.photos.size)} hasil", type(13.sp, 600, p.ink2))
                }
            }
            if (r != null && r.together) Segments(TOGETHER, anyPerson, { anyPerson = it }, Modifier.padding(horizontal = 14.dp).padding(bottom = 10.dp))
        }
    }
}

@Composable
fun ChipView(text: String, glyph: Glyph, on: Boolean = false, onClick: () -> Unit) {
    val p = palette
    Row(
        Modifier.press(text, onClick = onClick).height(if (on) 34.dp else 40.dp).clip(CircleShape).background(if (on) p.accentSoft else p.field).padding(horizontal = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphIcon(glyph, if (on) p.accent else p.ink, 17.dp)
        Spacer(Modifier.width(7.dp))
        Label(text, type(13.5.sp, 700, if (on) p.accent else p.ink))
    }
}

@Composable
private fun YearTile(images: ImageSource, s: Suggestion, modifier: Modifier, onClick: () -> Unit) {
    Box(modifier.press(s.label, onClick = onClick).height(78.dp)) {
        Cover(images, s.cover, Modifier.fillMaxSize(), 18.dp)
        Box(Modifier.fillMaxSize().clip(RoundedCornerShape(18.dp)).background(androidx.compose.ui.graphics.Color(0x59000000)), Alignment.Center) {
            Label(s.label, type(19.sp, 800, androidx.compose.ui.graphics.Color.White))
        }
    }
}
