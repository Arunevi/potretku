package site.potretku.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

/** Memilih orang yang sudah ada atau menulis nama baru. */
fun personSheet(app: AppState, title: String, except: Long?, unnamed: Boolean = false, pick: (PersonInfo?, String) -> Unit) = app.overlays.sheet(title) { close ->
    var all by remember { mutableStateOf<List<PersonInfo>?>(null) }
    var q by remember { mutableStateOf("") }
    LaunchedEffect(Unit) { all = app.backend.people.people().filter { it.id != except && !it.hidden && (unnamed || it.name.isNotEmpty()) } }
    val list = all ?: return@sheet
    val text = q.trim()
    val hits = if (text.isEmpty()) list else list.filter { it.name.contains(text, true) }
    val exact = list.find { it.name.equals(text, true) }
    fun done(who: PersonInfo?) {
        if (who == null && text.isEmpty()) return
        close()
        pick(who, text)
    }
    Column(Modifier.imePadding()) {
        Box(Modifier.padding(horizontal = 20.dp)) { SearchField(if (list.isEmpty()) "Tulis namanya" else "Cari atau tulis nama baru", q, Glyph.People, focus = list.isEmpty(), onDone = { done(exact) }) { if (it.length <= 60) q = it } }
        if (text.isNotEmpty() && exact == null) ListRow("Orang baru: $text", glyph = Glyph.Add, tint = palette.accent, onClick = { done(null) })
        LazyVerticalGrid(
            GridCells.Adaptive(76.dp), Modifier.heightIn(max = 380.dp), contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            items(hits, key = { it.id }) { p ->
                Column(Modifier.press(p.title) { done(p) }, horizontalAlignment = Alignment.CenterHorizontally) {
                    Portrait(app.backend.people, p.face, Modifier.size(60.dp, 73.dp))
                    Label(p.title, type(13.sp, 600).copy(textAlign = TextAlign.Center), Modifier.padding(top = 6.dp))
                }
            }
        }
        if (list.isEmpty() && text.isEmpty()) Label("Nama hanya disimpan di HP ini.", type(13.sp, 500, palette.ink2), Modifier.padding(horizontal = 20.dp))
    }
}

/** Kartu pasangan wajah: geser ke kanan untuk ya, ke kiri untuk bukan. */
fun reviewSheet(app: AppState) = app.overlays.sheet("Ini orang yang sama?") {
    val p = palette
    val people = app.backend.people
    val scope = rememberCoroutineScope()
    val reduce = LocalReduceMotion.current
    val d = LocalDensity.current
    var queue by remember { mutableStateOf<List<Pair<PersonInfo, PersonInfo>>?>(null) }
    // Orang yang sudah melebur selama menjawab, supaya pasangan berikutnya menunjuk ke tujuannya.
    val moved = remember { HashMap<Long, PersonInfo>() }
    var last by remember { mutableStateOf<Pair<Pair<PersonInfo, PersonInfo>, Undo?>?>(null) }
    val x = remember { Animatable(0f) }
    val enter = remember { Animatable(0f) }
    var busy by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { queue = people.hints() }
    fun now(q: PersonInfo): PersonInfo = moved[q.id]?.let(::now) ?: q
    val pair = queue?.map { now(it.first) to now(it.second) }?.firstOrNull { it.first.id != it.second.id }
    LaunchedEffect(pair) {
        x.snapTo(0f)
        enter.snapTo(0f)
        enter.animateTo(1f, motion(reduce, pegas(380f, 0.85f)))
    }
    fun answer(same: Boolean?, speed: Float = 0f) {
        val (a, b) = pair ?: return
        if (busy) return
        busy = true
        scope.launch {
            val width = with(d) { 460.dp.toPx() }
            if (same == null) enter.animateTo(0f, motion(reduce, tween(140))) else x.animateTo(if (same) width else -width, motion(reduce, pegas(260f, 1f)), speed)
            val undo = if (same == null) null else if (same) people.merge(listOf(a.id), b.id) else people.keepApart(a.id, b.id)
            if (same == true) moved[a.id] = b.copy(count = a.count + b.count)
            last = (a to b) to undo
            val rest = queue.orEmpty().filterNot { val u = now(it.first).id; val v = now(it.second).id; u == v || setOf(u, v) == setOf(a.id, b.id) }
            queue = rest
            busy = false
        }
    }
    Box(Modifier.fillMaxWidth().height(290.dp), Alignment.Center) {
        when {
            queue == null -> Unit
            pair == null -> Column(Modifier.widthIn(max = 300.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                val open by animateFloatAsState(1f, motion(reduce, pegas(200f, 0.6f)))
                Canvas(Modifier.size(64.dp)) { drawKawung(p.accent, open) }
                Label("Sudah semua", type(19.sp, 800), Modifier.padding(top = 16.dp))
                Label("Jawabanmu dipakai supaya kesalahan yang sama tidak muncul lagi.", type(14.sp, 500, p.ink2).copy(textAlign = TextAlign.Center), Modifier.padding(top = 6.dp), 3)
            }
            else -> Box(
                Modifier.graphicsLayer {
                    translationX = x.value
                    rotationZ = x.value / density / 26f
                    alpha = enter.value.coerceIn(0f, 1f)
                    val s = 0.9f + 0.1f * enter.value
                    scaleX = s
                    scaleY = s
                }.widthIn(max = 330.dp).fillMaxWidth().padding(horizontal = 4.dp).shadow(14.dp, RoundedCornerShape(32.dp)).clip(RoundedCornerShape(32.dp)).background(p.surface)
                    .draggable(
                        rememberDraggableState { v -> scope.launch { x.snapTo(x.value + v) } }, Orientation.Horizontal, enabled = !busy,
                        onDragStopped = { v ->
                            val far = with(d) { 100.dp.toPx() }
                            when {
                                x.value > far || v > 1500f -> answer(true, v)
                                x.value < -far || v < -1500f -> answer(false, v)
                                else -> x.animateTo(0f, motion(reduce, pegas(300f, 0.8f)), v)
                            }
                        },
                    ).padding(vertical = 22.dp, horizontal = 14.dp),
            ) {
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally)) {
                    for (q in listOf(pair.first, pair.second)) Column(Modifier.weight(1f, false), horizontalAlignment = Alignment.CenterHorizontally) {
                        Portrait(people, q.face, Modifier.size(130.dp, 159.dp))
                        Label(q.name.ifEmpty { "Belum bernama" }, type(15.sp, 700), Modifier.padding(top = 9.dp))
                        Label("${Fmt.number(q.count)} foto", type(13.sp, 500, p.ink2))
                    }
                }
                Stamp("Sama", p.accent, p.onAccent, Modifier.align(Alignment.TopStart).graphicsLayer { rotationZ = -10f; alpha = (x.value / 90.dp.toPx()).coerceIn(0f, 1f) })
                Stamp("Bukan", p.ink, p.background, Modifier.align(Alignment.TopEnd).graphicsLayer { rotationZ = 10f; alpha = (-x.value / 90.dp.toPx()).coerceIn(0f, 1f) })
            }
        }
    }
    if (pair != null) Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp).padding(top = 12.dp), Arrangement.spacedBy(8.dp)) {
        PillButton("Bukan", { answer(false) }, Modifier.weight(1f), primary = false)
        PillButton("Belum yakin", { answer(null) }, Modifier.weight(1.25f), primary = false)
        PillButton("Ya, sama", { answer(true) }, Modifier.weight(1f))
    }
    Box(Modifier.fillMaxWidth().padding(top = 10.dp).height(36.dp), Alignment.Center) {
        val before = last
        if (before == null) {
            Label("Geser kartu ke kanan untuk ya, ke kiri untuk bukan.", type(13.sp, 500, p.ink2))
        } else {
            Box(
                Modifier.press("Kembali ke pasangan sebelumnya") {
                    if (busy) return@press
                    last = null
                    moved.remove(before.first.first.id)
                    queue = listOf(before.first) + queue.orEmpty()
                    before.second?.let { scope.launch { it() } }
                }.padding(8.dp),
            ) { Label("Kembali ke pasangan sebelumnya", type(13.5.sp, 700, p.accent)) }
        }
    }
    Spacer(Modifier.height(2.dp))
}

@Composable
private fun Stamp(text: String, back: Color, ink: Color, modifier: Modifier) {
    Box(modifier.clip(RoundedCornerShape(17.dp)).background(back).padding(horizontal = 15.dp, vertical = 6.dp)) { Label(text, type(15.sp, 800, ink)) }
}
