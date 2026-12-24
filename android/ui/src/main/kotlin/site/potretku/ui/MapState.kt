package site.potretku.ui

import androidx.compose.animation.core.AnimationState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateDecay
import androidx.compose.animation.core.exponentialDecay
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.hypot
import kotlin.math.log2
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** Kamera peta dan kumpulan foto di atasnya. Zoom 0 berarti seluruh dunia selebar 256 dp. */
@Stable
class MapState(private val scope: CoroutineScope) {
    var x by mutableDoubleStateOf(Mercator.x(114.0))
        private set
    var y by mutableDoubleStateOf(Mercator.y(-3.0))
        private set
    var zoom by mutableDoubleStateOf(3.4)
        private set
    var size by mutableStateOf(Size.Zero)
        private set
    private var dp = 1f
    var tree by mutableStateOf(MapTree.Empty)
        private set
    var reduceMotion = false

    /** Tingkat kumpulan yang tampil: [split] 0 berarti [level], 1 berarti [level] + 1. */
    var level by mutableIntStateOf(2)
        private set
    var split by mutableFloatStateOf(0f)
        private set
    private var splitting: Job? = null
    private var moving: Job? = null
    private var placed = false

    val world get() = 256.0 * 2.0.pow(zoom) * dp

    fun measure(s: Size, dp: Float) {
        size = s
        this.dp = dp
        if (!placed && s.width > 0f) {
            placed = true
            if (tree.order.isEmpty()) zoom = log2(s.width / dp / 256 / (Mercator.x(142.0) - Mercator.x(94.0)) * 0.94) else fitAll()
            level = goal()
        }
    }

    fun submit(t: MapTree) {
        val first = tree.order.isEmpty() && t.order.isNotEmpty()
        splitting?.cancel()
        split = 0f
        tree = t
        if (first && size.width > 0f) fitAll()
        level = goal()
    }

    /** Memperlihatkan sebagian besar foto, tanpa ikut tertarik satu foto yang jauh sendirian. */
    fun showAll() = fitAll(true)

    private fun fitAll(fly: Boolean = false) {
        val l = tree.levels.getOrNull(7) ?: return
        if (l.size == 0) return
        fun mid(a: DoubleArray, q: Double): Double {
            val o = a.indices.sortedBy { a[it] }
            val total = l.count.sum()
            var n = 0
            for (i in o) {
                n += l.count[i]
                if (n >= total * q) return a[i]
            }
            return a[o.last()]
        }
        fit(mid(l.x, 0.04), mid(l.y, 0.04), mid(l.x, 0.96), mid(l.y, 0.96), fly, 250 * dp)
    }

    fun toScreen(px: Double, py: Double) = Offset((size.width / 2 + (px - x) * world).toFloat(), (size.height / 2 + (py - y) * world).toFloat())

    private fun goal(): Int = (zoom - 1).roundToInt().coerceIn(0, max(0, tree.levels.size - 1))

    private fun moved() {
        zoom = zoom.coerceIn(1.6, 13.0)
        x = x.coerceIn(0.0, 1.0)
        y = y.coerceIn(0.08, 0.92)
        regroup()
    }

    /** Kumpulan pecah atau menyatu satu tingkat demi satu tingkat, mengikuti zoom. */
    private fun regroup() {
        if (splitting?.isActive == true || tree.levels.isEmpty()) return
        val g = goal()
        if (g == level) return
        val spec = pegas<Float>(320f, 0.86f, 0.002f)
        splitting = scope.launch {
            while (true) {
                val to = goal()
                if (to == level) break
                if (abs(to - level) > 2) level = to - if (to > level) 1 else -1
                if (reduceMotion) {
                    level = to
                } else if (to > level) {
                    animate(0f, 1f, 0f, spec) { v, _ -> split = v }
                    level++
                    split = 0f
                } else {
                    level--
                    split = 1f
                    animate(1f, 0f, 0f, spec) { v, _ -> split = v }
                    split = 0f
                }
            }
        }
    }

    fun stop() = moving?.cancel()

    fun drag(d: Offset) {
        x -= d.x / world
        y -= d.y / world
        moved()
    }

    fun pinch(factor: Float, at: Offset) {
        val w0 = world
        val fx = x + (at.x - size.width / 2) / w0
        val fy = y + (at.y - size.height / 2) / w0
        zoom = (zoom + log2(factor)).coerceIn(1.6, 13.0)
        x = fx - (at.x - size.width / 2) / world
        y = fy - (at.y - size.height / 2) / world
        moved()
    }

    fun fling(v: Offset, zoomSpeed: Float, at: Offset) {
        if (reduceMotion || hypot(v.x, v.y) < 80f && abs(zoomSpeed) < 0.4f) return
        moving = scope.launch {
            launch {
                var last = 0f
                val speed = hypot(v.x, v.y)
                if (speed > 80f) AnimationState(0f, speed).animateDecay(exponentialDecay(1.6f)) {
                    val d = value - last
                    last = value
                    drag(Offset(v.x / speed * d, v.y / speed * d))
                }
            }
            launch {
                var last = 0f
                if (abs(zoomSpeed) > 0.4f) AnimationState(0f, zoomSpeed.coerceIn(-6f, 6f)).animateDecay(exponentialDecay(3.2f)) {
                    val d = value - last
                    last = value
                    pinch(2f.pow(d), at)
                }
            }
        }
    }

    fun zoomBy(d: Double, at: Offset = Offset(size.width / 2, size.height / 2)) {
        stop()
        moving = scope.launch {
            var last = 0f
            animate(0f, d.toFloat(), 0f, motion(reduceMotion, pegas(200f, 1f, 0.002f))) { v, _ ->
                pinch(2f.pow(v - last), at)
                last = v
            }
        }
    }

    /** Terbang ke titik tujuan. Perjalanan jauh naik dulu supaya arahnya terlihat. */
    fun flyTo(tx: Double, ty: Double, tz: Double) {
        stop()
        val z1 = tz.coerceIn(1.6, 13.0)
        if (reduceMotion || size.width == 0f) {
            x = tx
            y = ty
            zoom = z1
            moved()
            return
        }
        val (x0, y0, z0) = Triple(x, y, zoom)
        val far = hypot(tx - x0, ty - y0) * 256 * 2.0.pow(min(z0, z1)) * dp / size.width
        val hop = if (far > 1.5) min(log2(far) * 0.9, min(z0, z1) - 2.0).coerceAtLeast(0.0) else 0.0
        val ms = (420 + 130 * ceil(abs(z1 - z0) + hop * 2)).toInt().coerceAtMost(1500)
        moving = scope.launch {
            animate(0f, 1f, 0f, tween(ms, easing = FastOutSlowInEasing)) { t, _ ->
                val z = z0 + (z1 - z0) * t - hop * 4 * t * (1 - t)
                // Geser mengikuti skala saat itu, supaya tujuan mendekat dengan laju yang terasa tetap.
                val r = 2.0.pow(z1 - z0)
                val k = if (hop > 0 || abs(z1 - z0) < 0.01) t.toDouble() else (1 - r.pow(-t.toDouble())) / (1 - 1 / r)
                x = x0 + (tx - x0) * k
                y = y0 + (ty - y0) * k
                zoom = z
                moved()
            }
        }
    }

    fun fit(left: Double, top: Double, right: Double, bottom: Double, fly: Boolean = true, bottomClear: Float = 0f) {
        val w = max(1e-9, right - left)
        val h = max(1e-9, bottom - top)
        val room = Size(size.width * 0.7f, (size.height - bottomClear) * 0.5f)
        val z = log2(min(room.width / w, room.height / h) / dp / 256).coerceIn(2.2, 11.5)
        val cy = (top + bottom) / 2 + bottomClear / 2 / (256 * 2.0.pow(z) * dp)
        if (fly) {
            flyTo((left + right) / 2, cy, z)
        } else {
            x = (left + right) / 2
            y = cy
            zoom = z
        }
    }
}

/** Nama yang tidak saling menumpuk, dihitung per setengah tingkat zoom supaya tidak berkedip saat digeser. */
class LabelPicker(private val labels: List<PlaceLabel>) {
    private val cache = HashMap<Int, IntArray>()

    fun at(zoom: Double): IntArray = cache.getOrPut((zoom * 2).roundToInt()) {
        val z = (zoom * 2).roundToInt() / 2.0
        val world = 256 * 2.0.pow(z)
        val used = HashMap<Long, MutableList<FloatArray>>()
        val out = ArrayList<Int>()
        for ((i, l) in labels.withIndex()) {
            if (if (l.country) z < l.zoom || z > l.zoom + 3.4 else z < l.zoom) continue
            val cx = (l.x * world).toFloat()
            val cy = (l.y * world).toFloat()
            val w = l.text.length * 7.6f + 14
            val box = if (l.country) floatArrayOf(cx - w / 2, cy - 11, cx + w / 2, cy + 11) else floatArrayOf(cx - 7, cy - 11, cx + w + 8, cy + 11)
            val gx = (cx / 160).toInt()
            val gy = (cy / 160).toInt()
            var clash = false
            for (a in gx - 1..gx + 1) for (b in gy - 1..gy + 1) used[a.toLong() shl 32 or b.toLong()]?.forEach {
                if (box[0] < it[2] && box[2] > it[0] && box[1] < it[3] && box[3] > it[1]) clash = true
            }
            if (clash) continue
            used.getOrPut(gx.toLong() shl 32 or gy.toLong()) { ArrayList() } += box
            out += i
        }
        out.toIntArray()
    }
}
