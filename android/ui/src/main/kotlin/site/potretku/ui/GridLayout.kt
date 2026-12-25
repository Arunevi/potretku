package site.potretku.ui

import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** Lima kerapatan grid, dari yang paling rapat. Cubit berpindah satu langkah. */
enum class Density5(val label: String, val rowDp: Float) {
    Year("Tahun", 31f),
    Month("Bulan", 55f),
    Day("Hari", 124f),
    Comfy("Nyaman", 208f),
    Large("Besar", 0f),
    ;

    val dense get() = this == Year || this == Month
    val headerDp get() = when (this) {
        Year -> 62f
        Month -> 54f
        else -> 58f
    }
}

data class GridStyle(val square: Boolean = false, val roomy: Boolean = false, val headers: Boolean = true)

/** Letak semua foto dan kepala kelompok, dalam piksel. Dihitung sekali, lalu dicari dengan pencarian biner. */
class GridLayout(
    val density: Density5,
    val width: Float,
    val x: FloatArray,
    val y: DoubleArray,
    val w: FloatArray,
    val h: FloatArray,
    val sectionStart: IntArray,
    val sectionY: DoubleArray,
    val headerHeight: Float,
    val height: Double,
    val columns: Int,
) {
    val size get() = x.size

    fun sectionEnd(s: Int) = if (s + 1 < sectionStart.size) sectionStart[s + 1] else size

    /** Foto pertama yang tepi bawahnya melewati [at]. */
    fun firstBelow(at: Double): Int {
        var a = 0
        var b = size
        while (a < b) {
            val m = (a + b) ushr 1
            if (y[m] + h[m] < at) a = m + 1 else b = m
        }
        return a
    }

    /** Foto pertama yang tepi atasnya melewati [at]. */
    fun firstAfter(at: Double): Int {
        var a = 0
        var b = size
        while (a < b) {
            val m = (a + b) ushr 1
            if (y[m] <= at) a = m + 1 else b = m
        }
        return a
    }

    fun firstSectionAt(at: Double): Int {
        var a = 0
        var b = sectionY.size
        while (a < b) {
            val m = (a + b) ushr 1
            if (sectionY[m] + headerHeight < at) a = m + 1 else b = m
        }
        return a
    }

    fun sectionOf(index: Int): Int {
        var a = 0
        var b = sectionStart.size
        while (a < b) {
            val m = (a + b) ushr 1
            if (sectionStart[m] <= index) a = m + 1 else b = m
        }
        return a - 1
    }

    /** Foto di titik itu, atau yang paling dekat dalam jarak [slack], atau -1. */
    fun hit(px: Float, py: Double, slack: Float = 0f): Int {
        var i = firstBelow(py - slack)
        var best = -1
        var dist = Double.MAX_VALUE
        while (i < size && y[i] <= py + slack) {
            val dx = max(0f, max(x[i] - px, px - x[i] - w[i])).toDouble()
            val dy = max(0.0, max(y[i] - py, py - y[i] - h[i]))
            val d = dx * dx + dy * dy
            if (dx <= slack && dy <= slack && d < dist) {
                if (d == 0.0) return i
                dist = d
                best = i
            }
            i++
        }
        return best
    }

    fun nearest(px: Float, py: Double): Int {
        if (size == 0) return -1
        val from = max(0, firstBelow(py) - 40)
        var best = from
        var dist = Double.MAX_VALUE
        for (i in from until min(size, from + 80)) {
            val dx = max(0f, max(x[i] - px, px - x[i] - w[i])).toDouble()
            val dy = max(0.0, max(y[i] - py, py - y[i] - h[i]))
            val d = dx * dx + dy * dy
            if (d < dist) {
                dist = d
                best = i
            }
        }
        return best
    }

    companion object {
        fun build(t: Timeline, outer: Float, density: Density5, style: GridStyle, dp: Float): GridLayout {
            val side = (if (density == Density5.Large) 0f else if (density.dense) 6f else 8f) * dp
            val widthPx = outer - side * 2
            val n = t.size
            val wide = widthPx / dp >= 640f
            val target = density.rowDp * (if (wide) 1.3f else 1f) * dp
            val gap = when {
                density == Density5.Year -> 1f
                density == Density5.Month -> 2f
                style.roomy -> 8f
                else -> 3f
            } * dp
            val header = if (style.headers) density.headerDp * dp else 0f
            val x = FloatArray(n)
            val y = DoubleArray(n)
            val w = FloatArray(n)
            val h = FloatArray(n)

            val starts = sections(t, density, style.headers)
            val sectionY = DoubleArray(starts.size)
            var top = if (style.headers) 0.0 else gap.toDouble()
            val square = density.dense || (style.square && density != Density5.Large)
            val columns = if (density == Density5.Large) 1 else max(if (density == Density5.Comfy) 2 else 3, ((widthPx + gap) / (target + gap)).roundToInt())

            for (s in starts.indices) {
                val a = starts[s]
                val b = if (s + 1 < starts.size) starts[s + 1] else n
                sectionY[s] = top
                top += header
                if (square) {
                    val cell = (widthPx - gap * (columns - 1)) / columns
                    for (i in a until b) {
                        val k = i - a
                        x[i] = k % columns * (cell + gap)
                        y[i] = top + (k / columns) * (cell + gap).toDouble()
                        w[i] = cell
                        h[i] = cell
                    }
                    top += ceil((b - a) / columns.toFloat()) * (cell + gap).toDouble() + (if (density.dense) 8 else 16) * dp
                } else if (density == Density5.Large) {
                    val cw = if (wide) min(widthPx, 720 * dp) else widthPx
                    for (i in a until b) {
                        val hh = min(cw * 1.33f, cw / t.ratios[i].coerceIn(0.2f, 5f))
                        x[i] = (widthPx - cw) / 2
                        y[i] = top
                        w[i] = cw
                        h[i] = hh
                        top += hh + gap + 3 * dp
                    }
                    top += 14 * dp
                } else {
                    top = justify(t, a, b, top, widthPx, target, gap, x, y, w, h) + 14 * dp
                }
            }
            for (i in 0 until n) x[i] += side
            return GridLayout(density, outer, x, y, w, h, starts, sectionY, header, top, columns)
        }

        /** Baris rata kiri kanan: lebar mengikuti bentuk foto, tinggi sebaris sama. */
        private fun justify(
            t: Timeline, a: Int, b: Int, from: Double, width: Float, target: Float, gap: Float,
            x: FloatArray, y: DoubleArray, w: FloatArray, h: FloatArray,
        ): Double {
            fun ratio(i: Int) = t.ratios[i].coerceIn(0.5f, 2.4f)
            var top = from
            var i = a
            while (i < b) {
                var sum = 0f
                var j = i
                while (j < b) {
                    sum += ratio(j)
                    j++
                    if (sum * target + (j - i - 1) * gap >= width) break
                }
                if (j - i > 1 && sum * target + (j - i - 1) * gap > width) {
                    val shorter = sum - ratio(j - 1)
                    val with = (width - (j - i - 1) * gap) / sum
                    val without = (width - (j - i - 2) * gap) / shorter
                    if (abs(without - target) < abs(with - target)) {
                        j--
                        sum = shorter
                    }
                }
                var hh = (width - (j - i - 1) * gap) / sum
                if (j == b && hh > target * 1.45f) hh = target * 1.12f
                var left = 0f
                while (i < j) {
                    x[i] = left
                    y[i] = top
                    w[i] = ratio(i) * hh
                    h[i] = hh
                    left += w[i] + gap
                    i++
                }
                top += hh + gap
            }
            return top
        }

        private fun sections(t: Timeline, density: Density5, headers: Boolean): IntArray {
            if (t.isEmpty) return IntArray(0)
            if (!headers) return intArrayOf(0)
            val out = ArrayList<Int>()
            var key = Int.MIN_VALUE
            var day = Int.MIN_VALUE
            for (i in 0 until t.size) {
                if (t.days[i] == day) continue
                day = t.days[i]
                val k = when (density) {
                    Density5.Year -> Fmt.date(day).year
                    Density5.Month -> Fmt.date(day).let { it.year * 12 + it.monthValue }
                    else -> day
                }
                if (k != key) out += i
                key = k
            }
            return out.toIntArray()
        }
    }
}
