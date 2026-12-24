package site.potretku.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

/** Tahan lingkarannya, lalu HP meminta sidik jari atau kunci layar. */
@Composable
fun LockedScreen(app: AppState, page: Page, insets: PaddingValues, onBack: () -> Unit) {
    val open = app.unlocked
    DisposableEffect(Unit) { onDispose { app.unlocked = false } }
    var busy by remember { mutableStateOf(false) }
    val p = palette
    val ring = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    val gone by animateFloatAsState(if (open) 1f else 0f, motion(LocalReduceMotion.current, tween(260)))
    fun ask() {
        if (busy) return
        busy = true
        scope.launch {
            app.unlocked = app.backend.unlock()
            busy = false
            if (!app.unlocked) ring.animateTo(0f, tween(300))
        }
    }
    Box(Modifier.fillMaxSize().background(p.background)) {
        if (open) GridPage(app, Source.Locked, insets, "Terkunci", page = page, onBack = onBack)
        if (gone < 1f) Column(Modifier.fillMaxSize().graphicsLayer {
            alpha = 1f - gone
            scaleX = 1f + gone * 0.2f
            scaleY = scaleX
        }.background(p.background)) {
            PlainHeader("Terkunci", insets, onBack)
            Column(Modifier.fillMaxSize().padding(horizontal = 36.dp).padding(bottom = 90.dp), Arrangement.Center, Alignment.CenterHorizontally) {
                Box(
                    Modifier.size(132.dp).drawBehind {
                        val w = 5.dp.toPx()
                        drawCircle(p.field, size.width / 2 - w)
                        drawCircle(p.ink3, size.width / 2 - w / 2, alpha = 0.25f, style = Stroke(w))
                        drawArc(p.accent, -90f, 360f * ring.value, false, androidx.compose.ui.geometry.Offset(w / 2, w / 2), androidx.compose.ui.geometry.Size(size.width - w, size.height - w), style = Stroke(w, cap = StrokeCap.Round))
                    }.semantics {
                        contentDescription = "Tahan untuk membuka"
                        onClick { ask(); true }
                    }.pointerInput(Unit) {
                        awaitEachGesture {
                            awaitFirstDown()
                            if (busy) return@awaitEachGesture
                            val fill = scope.launch {
                                ring.animateTo(1f, tween(((1f - ring.value) * 620).toInt(), easing = LinearEasing))
                                ask()
                            }
                            while (awaitPointerEvent().changes.any { it.pressed }) Unit
                            if (ring.value < 1f) {
                                fill.cancel()
                                scope.launch { ring.animateTo(0f, tween(240)) }
                            }
                        }
                    },
                    Alignment.Center,
                ) { GlyphIcon(Glyph.Finger, p.accent, 56.dp) }
                Label("Tahan untuk membuka", type(23.sp, 800), Modifier.padding(top = 26.dp))
                Label(
                    "Memakai sidik jari atau kunci layar HP. Isinya tidak tampil di Foto, pencarian, atau album Potretku. File fotonya masih di HP, jadi aplikasi galeri lain tetap bisa melihatnya.",
                    type(14.5.sp, 500, p.ink2).copy(textAlign = TextAlign.Center, lineHeight = 21.sp), Modifier.padding(top = 10.dp), 7,
                )
            }
        }
    }
}

/** Memilih foto dari semua foto untuk diisi ke satu album. */
@Composable
fun PickForScreen(app: AppState, route: Route.PickFor, insets: PaddingValues, onBack: () -> Unit) {
    val p = palette
    val scope = rememberCoroutineScope()
    val reduce = LocalReduceMotion.current
    val grid = remember { GridState(scope) }
    grid.reduceMotion = reduce
    LaunchedEffect(app.gridStyle) { grid.restyle(app.gridStyle) }
    val picked = remember { Selection().also { it.forced = true } }
    val d = LocalDensity.current
    LaunchedEffect(app.backend.revision.value) {
        val have = app.backend.timeline(Source.Album(route.album)).ids.toHashSet()
        val all = app.backend.timeline(Source.All)
        grid.submit(all.without(have))
    }
    val bar = insets.calculateTopPadding() + TopBar
    Box(Modifier.fillMaxSize().background(p.background)) {
        PhotoGrid(
            grid, app.backend.images, picked, GridLabels(app.backend.today(), app.placeNames),
            topPad = with(d) { bar.roundToPx() }, bottomPad = with(d) { (insets.calculateBottomPadding() + 110.dp).roundToPx() }, overlay = {},
        ) { picked.toggle(grid.timeline.ids[it]) }
        Row(
            Modifier.fillMaxWidth().background(p.glass).padding(top = insets.calculateTopPadding()).height(TopBar).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            RoundButton(Glyph.Close, "Batal", onBack)
            Column(Modifier.weight(1f).padding(start = 6.dp)) {
                Label("Tambah ke ${route.name}", type(16.5.sp, 800))
                Label(if (picked.ids.isEmpty()) "Ketuk, atau tahan lalu geser" else "${Fmt.number(picked.ids.size)} dipilih", type(12.5.sp, 500, p.ink2))
            }
        }
        Scrubber(grid, bar + 8.dp, insets.calculateBottomPadding() + 100.dp)
        val up by animateFloatAsState(if (picked.ids.isEmpty()) 1f else 0f, motion(reduce, pegas(380f, 0.85f)))
        PillButton("Tambahkan ${Fmt.number(picked.ids.size)} foto", {
            val ids = picked.ids.toList()
            if (ids.isNotEmpty()) {
                app.addTo(route.album, route.name, ids)
                onBack()
            }
        }, Modifier.align(Alignment.BottomCenter).padding(bottom = insets.calculateBottomPadding() + 22.dp).graphicsLayer { translationY = up * 160.dp.toPx() }, glyph = Glyph.Check)
    }
}

/** Jepretan beruntun. Yang bertanda disimpan, sisanya masuk Sampah lewat konfirmasi Android. */
@Composable
fun SimilarScreen(app: AppState, insets: PaddingValues, onBack: () -> Unit) {
    val p = palette
    var groups by remember { mutableStateOf<List<List<Long>>?>(null) }
    var dates by remember { mutableStateOf<Map<Long, PhotoInfo>>(emptyMap()) }
    LaunchedEffect(app.backend.revision.value) {
        val done = app.backend.setting("mirip")?.split(',')?.toHashSet() ?: HashSet<String>()
        val g = app.backend.similar().filter { it[0].toString() !in done }
        dates = g.take(200).mapNotNull { app.backend.photo(it[0]) }.associateBy { it.id }
        groups = g
    }
    val list = groups
    Column(Modifier.fillMaxSize().background(p.background)) {
        PlainHeader("Foto mirip", insets, onBack)
        if (list == null) return@Column
        if (list.isEmpty()) {
            Box(Modifier.fillMaxSize(), Alignment.Center) { EmptyNote("Sudah rapi", if (app.backend.scan.value != null) "Potretku masih membaca foto. Coba lihat lagi sebentar lagi." else "Tidak ada foto mirip yang perlu dipilih.") }
            return@Column
        }
        LazyColumn(contentPadding = PaddingValues(16.dp, 4.dp, 16.dp, insets.calculateBottomPadding() + 30.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            item { Label("Jepretan yang berdekatan dan mirip. Yang bertanda disimpan, sisanya masuk Sampah kalau kamu setuju.", type(14.sp, 500, p.ink2).copy(lineHeight = 20.sp), Modifier.padding(horizontal = 4.dp), 4) }
            items(list, key = { it[0] }) { g ->
                var keep by remember { mutableStateOf(setOf(g[0])) }
                Column(Modifier.clip(RoundedCornerShape(24.dp)).background(p.field).padding(vertical = 14.dp)) {
                    LazyRow(contentPadding = PaddingValues(horizontal = 14.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(g) { id ->
                            val on = id in keep
                            val k by animateFloatAsState(if (on) 1f else 0f, motion(LocalReduceMotion.current, pegas(420f, 0.7f)))
                            Box(Modifier.size(128.dp, 164.dp).press(if (on) "Disimpan" else "Dibuang") { keep = if (on) keep - id else keep + id }) {
                                Cover(app.backend.images, id, Modifier.fillMaxSize().graphicsLayer { alpha = 0.55f + 0.45f * k.coerceIn(0f, 1f) }, 16.dp)
                                Box(
                                    Modifier.align(Alignment.TopEnd).padding(8.dp).size(26.dp).clip(CircleShape).background(p.accent.copy(alpha = k.coerceIn(0f, 1f))).border(2.dp, Color.White, CircleShape),
                                    Alignment.Center,
                                ) { if (k > 0.1f) GlyphIcon(Glyph.Check, p.onAccent, 16.dp) }
                            }
                        }
                    }
                    dates[g[0]]?.let { Label(listOfNotNull(Fmt.fullDate(it.taken).substringAfter(", "), it.place).joinToString("  ·  "), type(13.sp, 500, p.ink2), Modifier.padding(horizontal = 16.dp).padding(top = 11.dp)) }
                    Row(Modifier.padding(horizontal = 14.dp).padding(top = 11.dp), Arrangement.spacedBy(8.dp)) {
                        PillButton("Simpan semua", {
                            app.backend.putSetting("mirip", listOfNotNull(app.backend.setting("mirip"), g[0].toString()).joinToString(","))
                            groups = groups?.minusElement(g)
                        }, Modifier.weight(1f), primary = false)
                        val rest = g - keep
                        PillButton(if (rest.isEmpty()) "Buang yang lain" else "Buang ${rest.size}", { if (rest.isNotEmpty() && keep.isNotEmpty()) app.trash(rest) }, Modifier.weight(1f).graphicsLayer { alpha = if (rest.isEmpty() || keep.isEmpty()) 0.45f else 1f })
                    }
                }
            }
        }
    }
}
