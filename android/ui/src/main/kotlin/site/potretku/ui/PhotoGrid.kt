package site.potretku.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventTimeoutCancellationException
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** Teks kepala kelompok. [places] memberi nama untuk nomor tempat. */
class GridLabels(val today: Int, val places: Map<Int, String>)

/**
 * Grid foto. Semuanya digambar di satu kanvas, jadi banyaknya foto tidak menambah beban:
 * yang dikerjakan tiap frame hanya foto yang terlihat.
 */
@Composable
fun PhotoGrid(
    state: GridState,
    images: ImageSource,
    selection: Selection,
    labels: GridLabels,
    modifier: Modifier = Modifier,
    topPad: Int = 0,
    bottomPad: Int = 0,
    selectable: Boolean = true,
    /** Isi yang menumpang di atas grid. Menyeretnya tetap menggulir grid. */
    overlay: @Composable androidx.compose.foundation.layout.BoxScope.() -> Unit = {},
    onOpen: (Int) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    val density = LocalDensity.current
    val p = palette
    val measurer = rememberTextMeasurer(64)
    val painter = remember(state, images) { GridPainter(state, images) }
    painter.labels = labels
    painter.palette = p
    painter.text = HeaderText(
        measurer,
        big = type(27.sp, 800),
        mid = type(20.sp, 800),
        day = type(16.sp, 700, tight = false),
        sub = type(12.5.sp, 500, p.ink2),
        badge = type(11.5.sp, 700, Color.White),
    )
    val open by rememberUpdatedState(onOpen)
    val canSelect by rememberUpdatedState(selectable)
    state.reduceMotion = LocalReduceMotion.current
    painter.reduce = state.reduceMotion

    LaunchedEffect(selection.ids, selection.active) { painter.select(selection.ids, selection.active) }
    LaunchedEffect(painter) {
        // Jam untuk pudar masuk dan pilihan. Diam kalau tidak ada yang bergerak.
        while (true) {
            painter.awaitWork()
            withFrameNanos { painter.advance(it) }
        }
    }
    SideEffect { if (state.width > 0f) state.measure(state.width, state.height, topPad, bottomPad, density.density) }

    Box(
        modifier
            .fillMaxSize()
            .onSizeChanged { state.measure(it.width.toFloat(), it.height, topPad, bottomPad, density.density) }
            .pointerInput(state) {
                gridGestures(state, selection, scope, { canSelect }, { haptics.performHapticFeedback(HapticFeedbackType.LongPress) }) { open(it) }
            }
            .semantics { contentDescription = "Foto, ${state.timeline.size} buah" },
    ) {
        Canvas(Modifier.fillMaxSize()) { with(painter) { paint() } }
        overlay()
    }
}

class HeaderText(
    val measurer: TextMeasurer, val big: TextStyle, val mid: TextStyle, val day: TextStyle, val sub: TextStyle, val badge: TextStyle,
) {
    private val cache = HashMap<Pair<String, TextStyle>, TextLayoutResult>()

    fun get(s: String, style: TextStyle, width: Float): TextLayoutResult {
        if (cache.size > 400) cache.clear()
        return cache.getOrPut(s to style) {
            measurer.measure(s, style, TextOverflow.Ellipsis, softWrap = false, maxLines = 1, constraints = Constraints(maxWidth = max(1, width.toInt())))
        }
    }
}

private class GridPainter(val state: GridState, val images: ImageSource) {
    lateinit var labels: GridLabels
    lateinit var palette: Palette
    var text: HeaderText? = null
        set(v) {
            // Gaya yang sama tidak perlu mengukur ulang semua teks.
            if (field == null || field!!.day != v!!.day || field!!.sub != v.sub || field!!.measurer !== v.measurer) field = v
        }
    var reduce = false

    private var clock by mutableLongStateOf(0L)
    private val waiting = HashSet<Long>()
    private val arrived = HashMap<Long, Long>()
    private val picked = HashMap<Long, Float>()
    private var target: Set<Long> = emptySet()
    private var wantedKey = 0L
    private val wake = kotlinx.coroutines.channels.Channel<Unit>(kotlinx.coroutines.channels.Channel.CONFLATED)

    fun select(ids: Set<Long>, active: Boolean) {
        picking = active
        for (id in ids) if (id !in target) picked.putIfAbsent(id, 0f)
        target = ids
        clock++
        wake.trySend(Unit)
    }

    suspend fun awaitWork() {
        if (arrived.isEmpty() && picked.none { (id, v) -> v != if (id in target) 1f else 0f } && selecting == (if (picking) 1f else 0f)) wake.receive()
    }

    private var picking = false
    private var selecting = 0f
    private var last = 0L

    fun advance(now: Long) {
        val dt = if (last == 0L || now - last > 100_000_000L) 0.016f else (now - last) / 1e9f
        last = now
        val step = if (reduce) 1f else dt / 0.17f
        val end = if (picking) 1f else 0f
        selecting = approach(selecting, end, step)
        val it = picked.entries.iterator()
        while (it.hasNext()) {
            val e = it.next()
            val goal = if (e.key in target) 1f else 0f
            val v = approach(e.value, goal, step)
            if (v == 0f && goal == 0f) it.remove() else e.setValue(v)
        }
        arrived.entries.removeAll { now - it.value > FADE }
        clock = now
    }

    private fun approach(v: Float, goal: Float, step: Float) = if (v < goal) min(goal, v + step) else max(goal, v - step)

    fun DrawScope.paint() {
        val now = clock
        images.tick.value
        val l = state.layout ?: return
        val stretch = state.stretch
        val m = state.morph
        drawContext.transform.translate(0f, stretch)
        if (m != null) paintMorph(m, state.morphProgress, now) else paintStill(l, now)
        drawContext.transform.translate(0f, -stretch)
        if (arrived.isNotEmpty()) wake.trySend(Unit)
    }

    private fun DrawScope.paintStill(l: GridLayout, now: Long) {
        val t = state.timeline
        if (l.size != t.size) return
        val scroll = state.scroll
        val (a, b) = state.visible(l, scroll, 0f)
        val size = sizeFor(l)
        request(t, l, a, b, size)
        val shift = state.shift
        val sp = state.shiftProgress.value
        for (i in a until b) {
            val id = t.ids[i]
            if (id == state.hidden) continue
            var r = state.rect(l, scroll, i)
            var alpha = 1f
            if (shift != null && sp < 1f) {
                val old = shift[id]
                if (old != null) r = lerp(old, r, sp) else alpha = sp
            }
            cell(t, i, id, r, radius(l.density), l.density.dense, size, now, alpha)
        }
        headers(l, scroll, 1f)
    }

    /**
     * Kedua susunan membesar atau mengecil bersama di sekitar foto yang dicubit, sambil bertukar pudar.
     * Foto itu sendiri selalu menumpuk tepat, jadi mata punya pegangan.
     */
    private fun DrawScope.paintMorph(m: Morph, p: Float, now: Long) {
        val t = state.timeline
        if (m.from.size != t.size) return
        val (a, b) = m.from to m.to
        val k = b.h[m.anchor] / a.h[m.anchor]
        val from = state.rect(a, m.scrollFrom, m.anchor)
        val to = state.rect(b, m.scrollTo, m.anchor)
        val cx = from.center.x + (to.center.x - from.center.x) * p
        val cy = from.center.y + (to.center.y - from.center.y) * p
        layer(t, a, m.anchor, m.scrollFrom, Offset(cx, cy), k.pow(p), 1f - ease(((p - 0.35f) / 0.55f).coerceIn(0f, 1f)), p < 0.5f, now)
        layer(t, b, m.anchor, m.scrollTo, Offset(cx, cy), k.pow(p - 1f), ease((p / 0.6f).coerceIn(0f, 1f)), p >= 0.5f, now)
    }

    private fun DrawScope.layer(t: Timeline, l: GridLayout, anchor: Int, scroll: Double, center: Offset, scale: Float, alpha: Float, main: Boolean, now: Long) {
        if (alpha <= 0.004f) return
        val c = state.rect(l, scroll, anchor).center
        // Bagian susunan yang masuk layar setelah diskalakan.
        val top = c.y - center.y / scale
        val bottom = c.y + (size.height - center.y) / scale
        val lo = l.firstBelow(scroll - state.topPad + top)
        val hi = l.firstAfter(scroll - state.topPad + bottom)
        val thumbs = sizeFor(l)
        if (main) request(t, l, lo, hi, thumbs)
        val rad = radius(l.density) * scale
        for (i in lo until hi) {
            val r = state.rect(l, scroll, i)
            val x = center.x + (r.left - c.x) * scale
            val y = center.y + (r.top - c.y) * scale
            if (x > size.width || x + r.width * scale < 0f) continue
            cell(t, i, t.ids[i], Rect(x, y, x + r.width * scale, y + r.height * scale), rad, true, thumbs, now, alpha)
        }
        withTransform({
            translate(center.x - c.x * scale, center.y - c.y * scale)
            scale(scale, scale, Offset.Zero)
        }) { headers(l, scroll, (alpha * 1.6f - 0.6f).coerceIn(0f, 1f), top, bottom) }
    }

    private fun DrawScope.radius(d: Density5) = (if (d == Density5.Year) 0f else if (d == Density5.Month) 2f else 7f) * density

    private fun DrawScope.sizeFor(l: GridLayout) = if (l.density.dense || l.density.rowDp * density < 150f && l.density != Density5.Large) ThumbSize.Small else ThumbSize.Medium

    /** Minta gambar yang terlihat dulu, lalu satu layar ke arah gulir. */
    private fun DrawScope.request(t: Timeline, l: GridLayout, a: Int, b: Int, size: ThumbSize) {
        val key = (a.toLong() shl 34) xor (b.toLong() shl 4) xor size.ordinal.toLong() xor (System.identityHashCode(t).toLong() shl 48)
        if (key == wantedKey) return
        wantedKey = key
        val ahead = if (l.density.dense) 0 else (b - a) * 2
        val up = state.velocity < 0f
        val out = LongArray((b - a) + ahead + (b - a) / 2)
        var n = 0
        for (i in a until b) out[n++] = t.ids[i]
        for (k in 0 until ahead) (if (up) a - 1 - k else b + k).let { if (it in 0 until t.size) out[n++] = t.ids[it] }
        for (k in 0 until (b - a) / 2) (if (up) b + k else a - 1 - k).let { if (it in 0 until t.size) out[n++] = t.ids[it] }
        images.want(this@GridPainter, out.copyOf(n), size)
    }

    private fun DrawScope.cell(t: Timeline, i: Int, id: Long, r: Rect, radius: Float, bare: Boolean, size: ThumbSize, now: Long, alpha: Float) {
        val pick = picked[id]?.let(::ease) ?: 0f
        var box = r
        if (pick > 0f) {
            val inset = min(r.width, r.height) * 0.09f * pick
            drawRoundRect(palette.accentSoft, r.topLeft, r.size, CornerRadius(radius))
            box = Rect(r.left + inset, r.top + inset, r.right - inset, r.bottom - inset)
        }
        val rad = radius + pick * 3 * density
        val thumb = images.peek(id, size)
        if (thumb == null) {
            waiting += id
            drawPlaceholder(t.colors[i], palette.blank, box, rad, alpha)
        } else {
            var fade = 1f
            if (waiting.remove(id) && !reduce) arrived[id] = if (now == 0L) System.nanoTime() else now
            arrived[id]?.let { fade = ((now - it) / FADE.toFloat()).coerceIn(0f, 1f) }
            if (fade < 1f) drawPlaceholder(t.colors[i], palette.blank, box, rad, alpha)
            drawThumb(thumb, box, rad, fade * alpha)
        }
        if (bare && r.width < 84 * density) {
            if (pick > 0f) check(Offset(box.right - 8 * density, box.bottom - 8 * density), 7 * density, pick)
            return
        }
        badges(t, i, box, alpha)
        val mark = if (t.isWaiting(i)) Glyph.Cloud else if (t.isFar(i)) Glyph.Far else null
        if (mark != null) {
            val s = 15 * density
            val at = Offset(box.right - s - 6 * density, box.top + 6 * density)
            drawGlyph(mark, at + Offset(0f, density), s, Color.Black, 0f, alpha * 0.35f)
            drawGlyph(mark, at, s, Color.White, 0f, alpha)
        }
        if (selecting > 0f) {
            val c = Offset(box.left + 15 * density, box.top + 15 * density)
            if (pick < 1f) {
                drawCircle(Color.Black, 9.5f * density, c, alpha = 0.18f * ease(selecting))
                drawCircle(Color.White, 9.5f * density, c, alpha = 0.95f * ease(selecting), style = androidx.compose.ui.graphics.drawscope.Stroke(1.8f * density))
            }
            if (pick > 0f) check(c, 10.5f * density, pick)
        }
    }

    private fun DrawScope.check(c: Offset, radius: Float, k: Float) {
        drawCircle(Color.White, (radius + 1.6f * density) * k, c)
        drawCircle(palette.accent, radius * k, c)
        val s = radius * 1.35f * k
        drawGlyph(Glyph.Check, Offset(c.x - s / 2, c.y - s / 2), s, palette.onAccent)
    }

    private fun DrawScope.badges(t: Timeline, i: Int, r: Rect, alpha: Float) {
        val video = t.isVideo(i)
        val motion = t.isMotion(i)
        val fav = t.isFavorite(i)
        if (!video && !motion && !fav) return
        val hh = 30 * density
        drawRoundRect(
            Brush.verticalGradient(listOf(Color.Transparent, Color(0x73000000)), r.bottom - hh, r.bottom),
            Offset(r.left, r.bottom - hh), Size(r.width, hh), CornerRadius(7 * density), alpha = alpha,
        )
        val s = 15 * density
        if (fav) drawGlyph(Glyph.Heart, Offset(r.left + 7 * density, r.bottom - s - 6 * density), s, Color.White, 1f, alpha)
        if (video) {
            val label = text!!.get(Fmt.duration(t.durations[i]), text!!.badge, r.width)
            val x = r.right - label.size.width - 8 * density
            drawText(label, topLeft = Offset(x, r.bottom - label.size.height - 5.5f * density), alpha = alpha)
            val ps = 11 * density
            if (x - ps - 3 * density > r.left + (if (fav) 26 else 4) * density) {
                drawGlyph(Glyph.Play, Offset(x - ps - 3 * density, r.bottom - 5.5f * density - label.size.height / 2f - ps / 2), ps, Color.White, 1f, alpha)
            }
        } else if (motion) {
            drawGlyph(Glyph.Motion, Offset(r.right - s - 7 * density, r.bottom - s - 6 * density), s, Color.White, 0f, alpha)
        }
    }

    private fun DrawScope.headers(l: GridLayout, scroll: Double, alpha: Float, top: Float = 0f, bottom: Float = size.height) {
        if (alpha <= 0f || l.headerHeight == 0f) return
        val tx = text ?: return
        val t = state.timeline
        var s = l.firstSectionAt(scroll - state.topPad + top)
        while (s < l.sectionY.size) {
            val y = (l.sectionY[s] + state.topPad - scroll).toFloat()
            if (y > bottom) break
            val day = t.days[l.sectionStart[s]]
            val end = l.sectionEnd(s)
            val (title, sub, style) = when (l.density) {
                Density5.Year -> Triple(Fmt.year(day), "${Fmt.number(end - l.sectionStart[s])} foto", tx.big)
                Density5.Month -> Triple(Fmt.month(day, labels.today), "", tx.mid)
                else -> Triple(Fmt.day(day, labels.today), subtitle(s, l, t), tx.day)
            }
            val room = size.width - 60 * density
            val a = tx.get(title, style, room)
            val left = 12 * density
            if (l.density == Density5.Year) {
                val base = y + l.headerHeight - 9 * density
                drawText(a, topLeft = Offset(left, base - a.size.height), alpha = alpha)
                val b = tx.get(sub, tx.sub, room)
                drawText(b, topLeft = Offset(left + a.size.width + 8 * density, base - b.size.height - 4 * density), alpha = alpha)
            } else if (sub.isEmpty()) {
                drawText(a, topLeft = Offset(left, y + l.headerHeight - a.size.height - 9 * density), alpha = alpha)
            } else {
                val b = tx.get(sub, tx.sub, room)
                val top = y + l.headerHeight - a.size.height - b.size.height - 8 * density
                drawText(a, topLeft = Offset(left, top), alpha = alpha)
                drawText(b, topLeft = Offset(left, top + a.size.height), alpha = alpha)
            }
            if (selecting > 0f && l.density != Density5.Year) {
                val full = (l.sectionStart[s] until end).all { t.ids[it] in target }
                val c = Offset(size.width - 24 * density, y + l.headerHeight - 26 * density)
                val k = ease(selecting) * alpha
                if (full) check(c, 10.5f * density, k) else drawCircle(palette.ink3, 10 * density * k, c, alpha = k, style = androidx.compose.ui.graphics.drawscope.Stroke(1.7f * density))
            }
            s++
        }
    }

    private val subtitles = HashMap<Long, String>()
    private var subtitleOf: Any? = null

    private fun subtitle(s: Int, l: GridLayout, t: Timeline): String {
        if (subtitleOf !== t) {
            subtitles.clear()
            subtitleOf = t
        }
        return subtitles.getOrPut(l.sectionStart[s].toLong()) {
            val names = LinkedHashSet<String>()
            for (i in l.sectionStart[s] until min(l.sectionEnd(s), l.sectionStart[s] + 80)) labels.places[t.places[i]]?.let { names += it }
            names.take(2).joinToString(", ") + if (names.size > 2) ", dan lainnya" else ""
        }
    }

    companion object {
        const val FADE = 190_000_000L
    }
}

private fun ease(t: Float) = t * t * (3 - 2 * t)

fun lerp(a: Rect, b: Rect, t: Float) = Rect(
    a.left + (b.left - a.left) * t, a.top + (b.top - a.top) * t, a.right + (b.right - a.right) * t, a.bottom + (b.bottom - a.bottom) * t,
)

private enum class Mode { Undecided, Scroll, Select, Pinch, Ignore }

private suspend fun PointerInputScope.gridGestures(
    state: GridState, selection: Selection, scope: CoroutineScope, selectable: () -> Boolean, buzz: () -> Unit, onOpen: (Int) -> Unit,
) = awaitEachGesture {
    val down = awaitFirstDown(requireUnconsumed = false)
    val wasMoving = state.stop()
    var mode = Mode.Undecided
    val slop = viewConfiguration.touchSlop
    val tracker = VelocityTracker()
    tracker.addPosition(down.uptimeMillis, down.position)
    var pos = down.position
    var auto: Job? = null
    var origin = -1L
    // Selama jarinya diam, hanya foto yang ditekan yang terpilih. Isi grid bisa bergeser sendiri di bawahnya,
    // misalnya saat nama tempatnya baru terbaca.
    var wandered = false
    var base = emptySet<Long>()
    var adding = true
    var startSpan = 1f
    var lastScale = 1f
    var lastTime = 0L
    var scaleSpeed = 0f
    var pending = 0f

    fun extend() {
        val from = state.timeline.indexOf(origin)
        val to = if (wandered) state.indexAt(pos.x, pos.y.coerceIn(0f, size.height.toFloat()), 12.dp.toPx()) else from
        if (from < 0 || to < 0) return
        val range = (min(from, to)..max(from, to)).map { state.timeline.ids[it] }
        val next = if (adding) base + range else base - range.toSet()
        if (next != selection.ids) selection.ids = next
    }

    while (true) {
        val event = if (mode == Mode.Undecided && !wasMoving && selectable()) {
            try {
                withTimeout(max(1L, 380L - (currentEvent.changes.first().uptimeMillis - down.uptimeMillis))) { awaitPointerEvent() }
            } catch (_: PointerEventTimeoutCancellationException) {
                val i = state.indexAt(down.position.x, down.position.y, 2.5.dp.toPx())
                if (i < 0) {
                    mode = Mode.Ignore
                } else {
                    mode = Mode.Select
                    origin = state.timeline.ids[i]
                    base = selection.ids
                    adding = origin !in base
                    buzz()
                    extend()
                    auto = scope.launch {
                        val edge = 110.dp.toPx()
                        state.autoScroll({
                            when {
                                !wandered -> 0f
                                pos.y < edge -> (pos.y - edge) / 7
                                pos.y > size.height - edge -> (pos.y - size.height + edge) / 7
                                else -> 0f
                            }
                        }, ::extend)
                    }
                }
                continue
            }
        } else {
            awaitPointerEvent()
        }
        if (event.type == PointerEventType.Scroll) continue
        val fingers = event.changes.filter { it.pressed }
        if (fingers.size >= 2 && mode != Mode.Select) {
            val (a, b) = fingers
            val span = hypot(a.position.x - b.position.x, a.position.y - b.position.y).coerceAtLeast(1f)
            val c = (a.position + b.position) / 2f
            if (mode != Mode.Pinch) {
                mode = Mode.Pinch
                startSpan = span
                lastScale = 1f
                lastTime = a.uptimeMillis
                state.pinchStart()
            } else {
                val scale = span / startSpan
                val dt = (a.uptimeMillis - lastTime).coerceAtLeast(1L) / 1000f
                scaleSpeed = scaleSpeed * 0.5f + (kotlin.math.log2(scale) - kotlin.math.log2(lastScale)) / dt * 0.5f
                lastScale = scale
                lastTime = a.uptimeMillis
                state.pinch(scale, c.x, c.y)
            }
            event.changes.forEach { it.consume() }
            continue
        }
        if (mode == Mode.Pinch) {
            event.changes.forEach { it.consume() }
            if (fingers.isEmpty()) break
            continue
        }
        val change = event.changes.firstOrNull { it.id == down.id } ?: event.changes.first()
        if (!change.pressed) {
            if (mode == Mode.Undecided && !wasMoving && !change.isConsumed) {
                change.consume()
                tap(state, selection, down.position, selectable(), 14.dp.toPx(), onOpen)
            }
            break
        }
        tracker.addPosition(change.uptimeMillis, change.position)
        pos = change.position
        when (mode) {
            Mode.Undecided -> {
                if (change.isConsumed) {
                    mode = Mode.Ignore
                } else {
                    pending += change.positionChange().y
                    val dx = abs(pos.x - down.position.x)
                    if (abs(pending) > slop || wasMoving && pending != 0f) {
                        mode = Mode.Scroll
                        val d = if (wasMoving) pending else pending - slop * kotlin.math.sign(pending)
                        state.drag(-d)
                        change.consume()
                    } else if (dx > slop * 2) {
                        mode = Mode.Ignore
                    }
                }
            }
            Mode.Scroll -> {
                val d = change.positionChange().y
                state.drag(-d)
                change.consume()
            }
            Mode.Select -> {
                wandered = wandered || (pos - down.position).getDistance() > slop
                extend()
                change.consume()
            }
            else -> Unit
        }
    }
    auto?.cancel()
    when (mode) {
        Mode.Scroll -> {
            val v = tracker.calculateVelocity().y
            state.release(v.coerceIn(-26000f, 26000f))
        }
        Mode.Pinch -> state.pinchEnd(scaleSpeed)
        else -> if (state.stretch != 0f) state.release(0f)
    }
}

private fun tap(state: GridState, selection: Selection, at: Offset, selectable: Boolean, slack: Float, onOpen: (Int) -> Unit) {
    val l = state.layout ?: return
    // Celah tipis antar foto ikut dihitung milik fotonya.
    val i = state.indexAt(at.x, at.y, min(slack, 8f))
    if (i < 0) {
        val y = at.y + state.scroll - state.topPad
        val s = l.firstSectionAt(y)
        if (s < l.sectionY.size && y >= l.sectionY[s] && y <= l.sectionY[s] + l.headerHeight) {
            if (selection.active && l.density != Density5.Year && at.x > state.width - slack * 4) {
                val ids = (l.sectionStart[s] until l.sectionEnd(s)).map { state.timeline.ids[it] }.toSet()
                selection.ids = if (selection.ids.containsAll(ids)) selection.ids - ids else selection.ids + ids
            } else if (l.density.dense) {
                state.changeDensity(Density5.entries[l.density.ordinal + 1], at.x, at.y + l.headerHeight)
            }
        }
        return
    }
    when {
        selection.active && selectable -> selection.toggle(state.timeline.ids[i])
        l.density.dense -> state.changeDensity(Density5.Day, at.x, at.y)
        else -> onOpen(i)
    }
}
