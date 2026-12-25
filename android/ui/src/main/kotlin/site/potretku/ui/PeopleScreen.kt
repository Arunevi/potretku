package site.potretku.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt
import kotlinx.coroutines.delay

private class PeopleData(val people: List<PersonInfo>, val hints: List<Pair<PersonInfo, PersonInfo>>)

/** Potret yang sedang diangkat jari. */
private class Lift(val person: PersonInfo, val from: Rect) {
    var move by mutableStateOf(Offset.Zero)
    var target by mutableStateOf<Long?>(null)
    var finger by mutableStateOf(Offset.Zero)
    var dragged by mutableStateOf(false)
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun PeopleScreen(app: AppState, insets: PaddingValues) {
    val b = app.backend
    val p = palette
    val d = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    var data by remember { mutableStateOf<PeopleData?>(null) }
    LaunchedEffect(b.revision.value) { data = PeopleData(b.people.people(), b.people.hints()) }
    val x = data
    val list = rememberLazyGridState()
    var lift by remember { mutableStateOf<Lift?>(null) }
    // Letak kartu yang sedang tampil, untuk tahu potret mana yang disentuh atau dituju.
    val spots = remember { HashMap<Long, Rect>() }
    var origin by remember { mutableStateOf(Offset.Zero) }
    val all by rememberUpdatedState(x?.people.orEmpty())
    val picked = app.merging
    val scan = b.people.status.value
    val scanOn = b.people.enabled.value
    LaunchedEffect(all) { if (picked != null) app.merging = picked.filter { k -> all.any { it.id == k } }.toSet() }

    // Potret yang ditahan di tepi layar ikut menggulirkan daftarnya.
    LaunchedEffect(lift) {
        val l = lift ?: return@LaunchedEffect
        val edge = with(d) { 110.dp.toPx() }
        while (true) {
            delay(16)
            val h = list.layoutInfo.viewportSize.height
            val y = l.finger.y
            if (!l.dragged) continue
            if (y < edge) list.scrollBy(-(edge - y) / 9f) else if (y > h - edge * 1.4f) list.scrollBy((y - h + edge * 1.4f) / 9f)
        }
    }

    Box(
        Modifier.fillMaxSize().background(p.background).onGloballyPositioned { origin = it.boundsInRoot().topLeft }.pointerInput(Unit) {
            awaitEachGesture {
                val down = awaitFirstDown(false, PointerEventPass.Initial)
                if (app.merging != null) return@awaitEachGesture
                val at = down.position + origin
                val id = spots.entries.firstOrNull { it.value.contains(at) }?.key ?: return@awaitEachGesture
                val moved = withTimeoutOrNull(420) {
                    while (true) {
                        val c = awaitPointerEvent(PointerEventPass.Final).changes.first()
                        // Putaran terakhir dari sentuhan pertama itu sendiri, yang sudah diambil tombol di kartunya.
                        if (!c.previousPressed) continue
                        if (!c.pressed || c.isConsumed || (c.position - down.position).getDistance() > viewConfiguration.touchSlop) break
                    }
                }
                val who = all.find { it.id == id }
                val r = spots[id]
                if (moved != null || who == null || r == null) return@awaitEachGesture
                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                val l = Lift(who, r).also { it.finger = down.position }
                lift = l
                while (true) {
                    val e = awaitPointerEvent(PointerEventPass.Initial)
                    val c = e.changes.first()
                    if (c.positionChanged()) {
                        l.move = c.position - down.position
                        l.finger = c.position
                        if (l.move.getDistance() > 12.dp.toPx()) l.dragged = true
                    }
                    e.changes.forEach { it.consume() }
                    val hit = if (l.dragged) spots.entries.firstOrNull { it.key != id && it.value.contains(c.position + origin) }?.key else null
                    if (hit != l.target) {
                        l.target = hit
                        if (hit != null) haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    }
                    if (!c.pressed) break
                }
                lift = null
                val to = all.find { it.id == l.target }
                if (to != null) app.askMerge(who, to) else if (!l.dragged) app.overlays.menu(r, personItems(app, who))
            }
        },
    ) {
        if (x == null) return@Box
        val shown = x.people.filter { !it.hidden }
        val named = shown.filter { it.name.isNotEmpty() }
        val unnamed = shown.filter { it.name.isEmpty() }
        val hidden = x.people.filter { it.hidden }
        LazyVerticalGrid(
            GridCells.Adaptive(104.dp), Modifier.fillMaxSize(), list,
            contentPadding = PaddingValues(16.dp, insets.calculateTopPadding() + 8.dp, 16.dp, insets.calculateBottomPadding() + BarHeight + 40.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            wide("kepala") {
                Row(Modifier.fillMaxWidth().height(48.dp).padding(start = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (picked != null) return@Row
                    Label("Orang", type(27.sp, 800), Modifier.weight(1f))
                    RoundButton(Glyph.Search, "Cari", { app.push(Route.Search) })
                    if (x.people.size > 1) RoundButton(Glyph.Merge, "Pilih untuk digabung", { app.merging = emptySet() })
                }
            }
            if (picked == null) {
                if (x.hints.isNotEmpty()) wide("usul") { HintCard(app, x.hints) }
                if (x.people.isNotEmpty() && scan.left > 0 && scanOn) wide("pindai") { ScanStrip(app, scan) }
            }
            items(named, { it.id }) { PersonCard(app, it, picked, lift, spots) }
            if (unnamed.isNotEmpty()) {
                wide("belum") { SectionTitle("Belum bernama") }
                items(unnamed, { it.id }) { PersonCard(app, it, picked, lift, spots) }
            }
            if (hidden.isNotEmpty()) {
                wide("sembunyi") { SectionTitle("Disembunyikan") }
                items(hidden, { it.id }) { PersonCard(app, it, picked, lift, spots) }
            }
            if (x.people.isNotEmpty()) wide("kaki") {
                Label("Wajah dikenali dan disimpan di HP ini.", type(13.sp, 500, p.ink2).copy(textAlign = TextAlign.Center), Modifier.fillMaxWidth().padding(top = 8.dp), 2)
            }
        }
        if (x.people.isEmpty()) NoPeople(app, Modifier.align(Alignment.Center))
        if (picked != null) MergeBar(app, x.people, picked, Modifier.align(Alignment.TopCenter).padding(top = insets.calculateTopPadding() + 4.dp))
        lift?.takeIf { it.dragged }?.let { l ->
            val size = with(d) { l.from.width.toDp() to l.from.height.toDp() }
            Portrait(
                b.people, l.person.face,
                Modifier.offset { IntOffset((l.from.left - origin.x + l.move.x).roundToInt(), (l.from.top - origin.y + l.move.y).roundToInt()) }
                    .graphicsLayer { scaleX = 0.86f; scaleY = 0.86f }.size(size.first, size.second).shadow(18.dp, Arch),
            )
        }
    }
}

private fun LazyGridScope.wide(key: String, content: @Composable () -> Unit) = item(key, { GridItemSpan(maxLineSpan) }) { content() }

@Composable
private fun PersonCard(app: AppState, q: PersonInfo, picked: Set<Long>?, lift: Lift?, spots: HashMap<Long, Rect>) {
    val p = palette
    val reduce = LocalReduceMotion.current
    val on = picked?.contains(q.id) == true
    val near = lift?.target == q.id
    val k by animateFloatAsState(if (on) 1f else 0f, motion(reduce, pegas(420f, 0.75f)))
    val grow by animateFloatAsState(if (near) 1f else 0f, motion(reduce, pegas(420f, 0.6f)))
    val gone = lift?.person?.id == q.id && lift.dragged
    var at by remember { mutableStateOf(Rect.Zero) }
    androidx.compose.runtime.DisposableEffect(q.id) { onDispose { spots.remove(q.id) } }
    Column(
        Modifier.fillMaxWidth().graphicsLayer { alpha = if (gone) 0.25f else if (q.hidden) 0.55f else 1f }.press("${q.title}, ${q.count} foto") {
            if (picked != null) app.merging = if (on) picked - q.id else picked + q.id else app.openPerson(q.id, q.face, at)
        },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            Modifier.size(108.dp, 132.5.dp).onGloballyPositioned { at = it.boundsInRoot(); spots[q.id] = at }.graphicsLayer {
                val s = 1f - 0.08f * k + 0.08f * grow
                scaleX = s
                scaleY = s
            }.drawBehind {
                val ring = maxOf(k, grow).coerceIn(0f, 1f)
                if (ring > 0f) {
                    val o = 6.dp.toPx()
                    drawPath(archPath(Rect(-o, -o, size.width + o, size.height + o)), p.accent, alpha = ring, style = Stroke(4.dp.toPx()))
                }
            },
        ) {
            Portrait(app.backend.people, q.face, Modifier.fillMaxSize())
            if (q.pinned) Box(Modifier.align(Alignment.TopCenter).padding(top = 7.dp).size(24.dp).clip(CircleShape).background(Color(0x73000000)), Alignment.Center) { GlyphIcon(Glyph.Pin, Color.White, 14.dp, 1f) }
            if (k > 0.01f) Box(Modifier.matchParentSize().clip(Arch)) {
                Box(Modifier.align(Alignment.BottomCenter).graphicsLayer { translationY = (1f - k) * size.height }.fillMaxWidth().height(34.dp).background(p.accent), Alignment.Center) { GlyphIcon(Glyph.Check, p.onAccent, 20.dp) }
            }
        }
        val known = q.name.isNotEmpty()
        val name = @Composable { m: Modifier -> Label(q.title, type(15.sp, 700, if (known) p.ink else p.accent).copy(textAlign = TextAlign.Center), m.padding(top = 9.dp)) }
        if (known || picked != null) name(Modifier) else name(Modifier.press("Beri nama") { app.namePerson(q) })
        Label("${Fmt.number(q.count)} foto", type(13.sp, 500, p.ink2))
    }
}

@Composable
private fun HintCard(app: AppState, hints: List<Pair<PersonInfo, PersonInfo>>) {
    val p = palette
    Row(
        Modifier.widthIn(max = 560.dp).fillMaxWidth().press("Ini orang yang sama?", scale = 0.98f) { reviewSheet(app) }.clip(RoundedCornerShape(26.dp)).background(p.accentSoft).padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy((-15).dp)) {
            hints.take(3).forEach { (a, _) ->
                Box(Modifier.clip(Arch).background(p.accentSoft).padding(2.dp)) { Portrait(app.backend.people, a.face, Modifier.size(40.dp, 49.dp)) }
            }
        }
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            Label("Ini orang yang sama?", type(15.sp, 800))
            Label("${Fmt.number(hints.size)} pasangan wajah menunggu jawabanmu", type(13.sp, 500, p.ink2), maxLines = 2)
        }
        Spacer(Modifier.width(8.dp))
        GlyphIcon(Glyph.Forward, p.ink2, 20.dp)
    }
}

/** Baris kecil selama masih ada foto yang belum dicari wajahnya. */
@Composable
private fun ScanStrip(app: AppState, s: FaceStatus) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Label(scanText(s), type(13.sp, 500, palette.ink2).copy(lineHeight = 18.sp), Modifier.weight(1f), 3)
        Spacer(Modifier.width(10.dp))
        ScanButton(app, s)
    }
}

fun scanText(s: FaceStatus): String {
    val n = "${Fmt.number(s.left)} dari ${Fmt.number(s.total)} foto"
    return when {
        s.left == 0 -> "Semua ${Fmt.number(s.total)} foto sudah dicari wajahnya"
        s.hot -> "HP sedang panas, jadi berhenti sebentar. Tersisa $n."
        s.running -> "Mencari wajah, tersisa $n"
        else -> "$n belum dicari wajahnya. Lanjut sendiri saat HP diisi daya."
    }
}

@Composable
fun ScanButton(app: AppState, s: FaceStatus) {
    val people = app.backend.people
    if (s.left == 0) return
    if (s.byHand) PillButton("Hentikan", people::stop, primary = false) else PillButton("Pindai sekarang", people::scanNow, primary = false)
}

@Composable
private fun NoPeople(app: AppState, modifier: Modifier) {
    val people = app.backend.people
    val s = people.status.value
    when {
        !people.enabled.value -> EmptyNote("Pengenalan wajah dimatikan", "Nyalakan untuk mengelompokkan foto menurut orangnya. Semua dikerjakan di HP ini.", modifier) { PillButton("Nyalakan", { people.enable(true) }) }
        s.total == 0 -> EmptyNote("Belum ada orang", "Orang yang sering muncul di fotomu akan tampil di sini.", modifier)
        s.left > 0 -> EmptyNote("Belum ada orang", scanText(s) + if (s.byHand) "" else " Semua dikerjakan di HP ini.", modifier) { ScanButton(app, s) }
        else -> EmptyNote("Belum ada orang", "Belum ada wajah yang muncul di tiga foto atau lebih. Untuk menandai sendiri, buka satu foto lalu ketuk tombol wajah.", modifier)
    }
}

@Composable
private fun MergeBar(app: AppState, all: List<PersonInfo>, picked: Set<Long>, modifier: Modifier) {
    val p = palette
    val ok = picked.size > 1
    Row(
        modifier.padding(horizontal = 12.dp).widthIn(max = 560.dp).fillMaxWidth().shadow(14.dp, RoundedCornerShape(28.dp)).clip(RoundedCornerShape(28.dp)).background(p.raised).padding(start = 18.dp, top = 6.dp, bottom = 6.dp, end = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Label(if (ok) "${picked.size} kelompok akan jadi satu" else "Pilih dua orang atau lebih yang sebenarnya sama", type(13.5.sp, 600).copy(lineHeight = 18.sp), Modifier.weight(1f), 2)
        RoundButton(Glyph.Close, "Batal menggabung", { app.merging = null })
        Spacer(Modifier.width(4.dp))
        PillButton("Gabungkan", {
            if (!ok) return@PillButton
            val who = all.filter { it.id in picked }
            val to = who.firstOrNull { it.name.isNotEmpty() } ?: who.maxBy { it.count }
            val names = who.map { it.name }.filter { it.isNotEmpty() }.distinct()
            app.merging = null
            val run = { app.mergePeople(who - to, to) }
            if (names.size < 2) run() else app.overlays.confirm("Gabungkan ${names.joinToString(" dan ")}?", "Namanya berbeda. Setelah digabung, semuanya bernama ${to.name}. Bisa diurungkan setelahnya.", "Gabungkan") { run() }
        }, Modifier.graphicsLayer { alpha = if (ok) 1f else 0.42f })
    }
}

/** Kepala halaman satu orang: potret, nama, jumlah, dan teman yang sering satu foto. */
@Composable
fun PersonHead(app: AppState, page: Page?, q: PersonInfo?, t: Timeline, bar: androidx.compose.ui.unit.Dp) {
    val p = palette
    val people = app.backend.people
    var friends by remember { mutableStateOf<List<PersonInfo>>(emptyList()) }
    LaunchedEffect(q?.id, app.backend.revision.value) {
        val ids = q?.let { people.seenWith(it.id) } ?: return@LaunchedEffect
        val all = if (ids.isEmpty()) emptyMap() else people.people().associateBy { it.id }
        friends = ids.mapNotNull { all[it] }
    }
    Column(Modifier.fillMaxWidth().padding(bottom = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Spacer(Modifier.height(bar - 6.dp))
        Portrait(people, q?.face ?: (page?.route as? Route.Person)?.face, Modifier.size(HeroPortrait.width, HeroPortrait.height).graphicsLayer { alpha = if (page != null && page.landed < 1f) 0f else 1f })
        Label(q?.title ?: " ", type(31.sp, 800).copy(lineHeight = 35.sp, textAlign = TextAlign.Center), Modifier.padding(horizontal = 18.dp).padding(top = 14.dp), 2)
        val sub = if (t.isEmpty) " " else "${Fmt.number(t.size)} foto  ·  ${Fmt.span(t.days.last(), t.days.first())}"
        Label(sub, type(14.5.sp, 500, p.ink2), Modifier.padding(top = 4.dp))
        if (friends.isNotEmpty()) {
            Label("Sering bersama", type(13.sp, 500, p.ink2), Modifier.padding(top = 14.dp, bottom = 6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (f in friends) {
                    var at by remember { mutableStateOf(Rect.Zero) }
                    Portrait(people, f.face, Modifier.press(f.name) { app.openPerson(f.id, f.face, at) }.size(44.dp, 54.dp).onGloballyPositioned { at = it.boundsInRoot() })
                }
            }
        }
        if (q != null) Row(Modifier.padding(top = 15.dp), Arrangement.spacedBy(9.dp)) {
            PillButton(if (q.name.isEmpty()) "Beri nama" else "Ubah nama", { app.namePerson(q) }, primary = q.name.isEmpty(), glyph = Glyph.Edit)
            if (t.size > 1) PillButton("Putar", { app.play(t.reversed(), q.title, sub) }, primary = false, glyph = Glyph.Play)
        }
    }
}

val HeroPortrait = androidx.compose.ui.unit.DpSize(144.dp, 176.6.dp)
