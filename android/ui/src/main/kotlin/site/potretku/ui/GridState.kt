package site.potretku.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.AnimationState
import androidx.compose.animation.core.DecayAnimationSpec
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateDecay
import androidx.compose.animation.core.exponentialDecay
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.geometry.Rect
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sign
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** Foto yang sedang dipilih, dipakai bersama oleh grid dan bilah tindakan. */
@Stable
class Selection {
    var ids by mutableStateOf<Set<Long>>(emptySet())

    /** Mode memilih sudah dibuka walau belum ada yang dipilih. */
    var forced by mutableStateOf(false)
    val active get() = forced || ids.isNotEmpty()

    fun toggle(id: Long) {
        ids = if (id in ids) ids - id else ids + id
    }

    fun clear() {
        ids = emptySet()
        forced = false
    }
}

/** Peralihan antara dua kerapatan, dari 0 (asal) sampai 1 (tujuan). */
class Morph(
    val from: GridLayout, val to: GridLayout, val scrollFrom: Double, val scrollTo: Double,
    /** Foto di bawah jari, titik tumpu kedua susunan. */
    val anchor: Int,
)

@Stable
class GridState(
    private val scope: CoroutineScope,
    initialDensity: Density5 = Density5.Day,
    private val decay: DecayAnimationSpec<Float> = exponentialDecay(),
) {
    var timeline by mutableStateOf(Timeline.Empty)
        private set
    var density by mutableStateOf(initialDensity)
        private set
    var style by mutableStateOf(GridStyle())
        private set
    var layout by mutableStateOf<GridLayout?>(null)
        private set
    var width = 0f
        private set
    var height by mutableIntStateOf(0)
        private set
    private var dp = 1f

    /** Ruang di atas dan bawah grid untuk judul dan menu, ikut tergulir. */
    var topPad by mutableIntStateOf(0)
        private set
    var bottomPad by mutableIntStateOf(0)
        private set

    var scroll by mutableDoubleStateOf(0.0)
        private set
    var stretch by mutableFloatStateOf(0f)
        private set
    var morphProgress by mutableFloatStateOf(0f)
        private set
    var morph by mutableStateOf<Morph?>(null)
        private set
    private var morphTarget = initialDensity

    /** Foto yang sedang terbang ke penampil tidak digambar di grid. */
    var hidden by mutableLongStateOf(-1L)
    var reduceMotion = false
    var velocity = 0f
        private set
    var onDensity: (Density5) -> Unit = {}

    /** Posisi lama tiap foto setelah isi berubah, supaya sisanya meluncur ke tempat baru. */
    var shift: Map<Long, Rect>? = null
        private set
    val shiftProgress = Animatable(1f)

    private var motion: Job? = null
    val maxScroll get() = max(0.0, (layout?.height ?: 0.0) + topPad + bottomPad - height)
    val scrolling get() = motion?.isActive == true

    fun measure(width: Float, height: Int, topPad: Int, bottomPad: Int, dp: Float) {
        if (width <= 0f || height <= 0) return
        val same = this.width == width && this.dp == dp && layout != null
        if (same && this.height == height && this.topPad == topPad && this.bottomPad == bottomPad) return
        val anchor = if (same) null else anchor()
        this.height = height
        this.topPad = topPad
        this.bottomPad = bottomPad
        this.dp = dp
        if (!same) {
            this.width = width
            relayout()
        }
        anchor?.let(::restore)
        scroll = scroll.coerceIn(0.0, maxScroll)
    }

    private fun relayout() {
        if (width > 0f) layout = GridLayout.build(timeline, width, density, style, dp)
    }

    fun restyle(style: GridStyle) {
        if (style == this.style) return
        val a = anchor()
        this.style = style
        relayout()
        a?.let(::restore)
        scroll = scroll.coerceIn(0.0, maxScroll)
    }

    /** Mengganti isi. Posisi gulir bertahan pada foto yang sedang terlihat. */
    fun submit(next: Timeline) {
        if (next === timeline) return
        val before = visibleRects()
        val a = anchor()
        endMorph()
        val fresh = timeline.isEmpty
        val same = next.ids.contentEquals(timeline.ids) && next.ratios.contentEquals(timeline.ratios)
        timeline = next
        if (same && layout != null && next.days.contentEquals(layoutDays)) return
        layoutDays = next.days
        relayout()
        a?.let(::restore)
        scroll = scroll.coerceIn(0.0, maxScroll)
        if (fresh || reduceMotion || before.isEmpty()) return
        shift = before
        scope.launch {
            shiftProgress.snapTo(0f)
            shiftProgress.animateTo(1f, pegas(260f, 1f))
            shift = null
        }
    }

    private var layoutDays: IntArray? = null

    private fun visibleRects(): Map<Long, Rect> {
        val l = layout ?: return emptyMap()
        val (a, b) = visible(l, scroll, 200f)
        if (b - a > 260) return emptyMap()
        return (a until b).associate { timeline.ids[it] to rect(l, scroll, it) }
    }

    private class Anchor(val id: Long, val offset: Double)

    private fun anchor(): Anchor? {
        val l = layout ?: return null
        if (scroll < 40 || l.size == 0) return null
        val i = l.firstBelow(scroll - topPad + 90 * dp)
        return if (i < l.size) Anchor(timeline.ids[i], l.y[i] + topPad - scroll) else null
    }

    private fun restore(a: Anchor) {
        val i = timeline.indexOf(a.id)
        val l = layout
        if (i >= 0 && l != null) scroll = l.y[i] + topPad - a.offset
    }

    fun visible(l: GridLayout, scroll: Double, extra: Float): Pair<Int, Int> =
        l.firstBelow(scroll - topPad - extra) to l.firstAfter(scroll - topPad + height + extra)

    fun rect(l: GridLayout, scroll: Double, i: Int): Rect {
        val top = (l.y[i] + topPad - scroll).toFloat()
        return Rect(l.x[i], top, l.x[i] + l.w[i], top + l.h[i])
    }

    /** Letak foto di layar. [reveal] menggulir dulu kalau fotonya tertutup. */
    fun cellRect(id: Long, reveal: Boolean, topClear: Float = 0f, bottomClear: Float = 0f): Rect? {
        val l = layout ?: return null
        val i = timeline.indexOf(id)
        if (i < 0 || i >= l.size) return null
        if (reveal) {
            val r = rect(l, scroll, i)
            if (r.top < topClear || r.bottom > height - bottomClear) {
                stop()
                scroll = (l.y[i] + topPad - (height - l.h[i]) / 2).coerceIn(0.0, maxScroll)
            }
        }
        return rect(l, scroll, i)
    }

    fun indexAt(x: Float, y: Float, slack: Float = 0f): Int = layout?.hit(x, y + scroll - topPad, slack) ?: -1

    /** Foto pertama di layar, untuk judul bulan yang sedang dilihat. */
    fun leading(): Int {
        val l = layout ?: return -1
        return if (l.size == 0) -1 else min(l.firstBelow(scroll - topPad + topPad * 0.6 + 40 * dp), l.size - 1)
    }

    // --- Gulir ---

    /** Menghentikan gerakan yang sedang jalan. Benar kalau memang ada yang bergerak. */
    fun stop(): Boolean {
        val moving = scrolling
        motion?.cancel()
        motion = null
        velocity = 0f
        return moving
    }

    fun jumpTo(value: Double) {
        stop()
        scroll = value.coerceIn(0.0, maxScroll)
    }

    /** Menggeser sejauh [delta] piksel. Di ujung, gerakannya melambat seperti karet. */
    fun drag(delta: Float) {
        var d = delta
        val s = stretch
        if (s != 0f) {
            val left = s - d
            if (abs(left) > abs(s)) {
                stretch = s - d * rubber(s)
                return
            }
            if (sign(left) == sign(s)) {
                stretch = left
                return
            }
            stretch = 0f
            d = -left
        }
        val target = scroll + d
        val clamped = target.coerceIn(0.0, maxScroll)
        scroll = clamped
        val rest = (target - clamped).toFloat()
        if (rest != 0f) stretch = -rest * rubber(0f)
    }

    private fun rubber(s: Float): Float = 0.5f / (1f + abs(s) / (height * 0.12f + 1f)).let { it * it }

    /** [v] kecepatan jari dalam piksel per detik, positif ke bawah. */
    fun release(v: Float) {
        motion?.cancel()
        motion = scope.launch {
            if (stretch != 0f) {
                animate(stretch, 0f, v * 0.3f, pegas(260f, 1f)) { x, _ -> stretch = x }
                return@launch
            }
            if (abs(v) < 60f) return@launch
            var last = 0f
            var hit = 0f
            AnimationState(0f, -v).animateDecay(decay) {
                val d = value - last
                last = value
                this@GridState.velocity = this.velocity
                val target = scroll + d
                scroll = target.coerceIn(0.0, maxScroll)
                if (target != scroll) {
                    hit = this.velocity
                    cancelAnimation()
                }
            }
            this@GridState.velocity = 0f
            if (hit != 0f && !reduceMotion) animate(0f, 0f, -hit.coerceIn(-9000f, 9000f) * 0.35f, pegas(300f, 1f)) { x, _ -> stretch = x }
        }
    }

    fun toTop() {
        motion?.cancel()
        motion = scope.launch {
            if (reduceMotion) {
                scroll = 0.0
                return@launch
            }
            if (scroll > height * 3) scroll = height * 1.6
            val a = Animatable(scroll.toFloat())
            a.animateTo(0f, pegas(180f, 1f)) { scroll = value.toDouble().coerceIn(0.0, maxScroll) }
        }
    }

    fun toDay(day: Int) {
        val l = layout ?: return
        val days = timeline.days
        var a = 0
        var b = days.size
        while (a < b) {
            val m = (a + b) ushr 1
            if (days[m] > day) a = m + 1 else b = m
        }
        if (days.isEmpty()) return
        jumpTo(l.y[min(a, days.size - 1)] - l.headerHeight - 12 * dp)
    }

    // --- Cubit ---

    private fun beginMorph(target: Density5, fx: Float, fy: Float): Boolean {
        val a = layout ?: return false
        if (a.size == 0) return false
        val b = GridLayout.build(timeline, width, target, style, dp)
        val at = a.nearest(fx, fy + scroll - topPad)
        val rel = ((fy + scroll - topPad - a.y[at]) / a.h[at]).coerceIn(0.0, 1.0)
        val end = max(0.0, b.height + topPad + bottomPad - height)
        val to = if (scroll < 8) 0.0 else (b.y[at] + b.h[at] * rel + topPad - fy).coerceIn(0.0, end)
        morphTarget = target
        morph = Morph(a, b, scroll, to, at)
        return true
    }

    private fun endMorph(done: Boolean = morphProgress > 0.5f) {
        val m = morph ?: return
        if (done) {
            density = morphTarget
            layout = m.to
            scroll = m.scrollTo
            onDensity(density)
        } else {
            scroll = m.scrollFrom
        }
        morph = null
    }

    private var pinchShift = 0f
    private var pinchDir = 0

    fun pinchStart() {
        stop()
        endMorph()
        morphProgress = 0f
        pinchShift = 0f
        pinchDir = 0
    }

    /** [scale] perbandingan jarak dua jari terhadap awal cubitan. */
    fun pinch(scale: Float, fx: Float, fy: Float) {
        val l = kotlin.math.log2(scale) * 1.25f - pinchShift
        if (morph == null) {
            if (abs(l) < 0.05f) return
            pinchDir = sign(l).toInt()
            val target = Density5.entries.getOrNull(density.ordinal + pinchDir) ?: return
            morphProgress = 0f
            if (!beginMorph(target, fx, fy)) return
        }
        val p = l * pinchDir
        if (p >= 1f) {
            pinchShift += pinchDir
            endMorph(true)
            morphProgress = 0f
        } else if (p <= -0.04f) {
            endMorph(false)
            morphProgress = 0f
        } else {
            morphProgress = p.coerceIn(0f, 1f)
        }
    }

    /** [v] perubahan log2 skala per detik saat jari dilepas. */
    fun pinchEnd(v: Float) {
        if (morph == null) return
        val dir = morphTarget.ordinal - density.ordinal
        val done = morphProgress > 0.42f || v * dir > 0.9f
        settle(done)
    }

    private fun settle(done: Boolean) {
        motion = scope.launch {
            val end = if (done) 1f else 0f
            if (reduceMotion) morphProgress = end else animate(morphProgress, end, 0f, pegas(240f, 1f, 0.0008f)) { x, _ -> morphProgress = x }
            endMorph(done)
        }
    }

    fun changeDensity(target: Density5, fx: Float = width / 2, fy: Float = height * 0.42f) {
        if (target == density && morph == null) return
        stop()
        endMorph()
        morphProgress = 0f
        if (beginMorph(target, fx, fy)) {
            settle(true)
        } else {
            density = target
            relayout()
            onDensity(target)
        }
    }

    /** Menggulir terus selama jari menahan di dekat tepi saat memilih. */
    suspend fun autoScroll(speed: () -> Float, step: () -> Unit) {
        while (true) {
            withFrameNanos {}
            val s = speed()
            if (s != 0f) {
                scroll = (scroll + s).coerceIn(0.0, maxScroll)
                step()
            }
        }
    }
}
