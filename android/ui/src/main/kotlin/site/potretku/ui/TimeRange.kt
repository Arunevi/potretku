package site.potretku.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/** Rentang waktu yang tampil di peta. [start] dan [end] pecahan dari seluruh waktu. */
@Stable
class TimeRange {
    var bins by mutableStateOf(IntArray(BINS))
        private set
    private var first by mutableIntStateOf(0)
    private var last by mutableIntStateOf(0)
    var start by mutableFloatStateOf(0f)
    var end by mutableFloatStateOf(1f)

    /** [days] terurut dari yang terbaru, hanya foto yang punya tempat. */
    fun submit(days: IntArray) {
        if (days.isEmpty()) return
        last = days.first()
        first = days.last()
        val n = IntArray(BINS)
        for (d in days) n[min(BINS - 1, ((d - first) / max(1f, (last - first).toFloat()) * BINS).toInt())]++
        bins = n
    }

    val whole get() = start <= 0f && end >= 1f
    val usable get() = last - first > 30
    val from get() = if (whole) Int.MIN_VALUE else first + ((last - first) * start).toInt()
    val to get() = if (whole) Int.MAX_VALUE else first + ((last - first) * end).toInt()

    fun label() = if (whole) "Semua waktu" else Fmt.span(from, to)

    companion object {
        const val BINS = 44
    }
}

/** Batang banyaknya foto dengan dua pegangan. Bagian tengahnya bisa digeser sekaligus. */
@Composable
fun TimeRangeBar(r: TimeRange, modifier: Modifier = Modifier) {
    val p = palette
    Column(modifier) {
        Canvas(
            Modifier.fillMaxWidth().height(44.dp).semantics {
                contentDescription = "Rentang waktu"
                stateDescription = r.label()
            }.pointerInput(r) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    fun at(x: Float) = (x / size.width).coerceIn(0f, 1f)
                    val t0 = at(down.position.x)
                    val (a0, b0) = r.start to r.end
                    val near = 28.dp.toPx() / size.width
                    val left = abs(t0 - a0) <= abs(t0 - b0)
                    val grip = when {
                        min(abs(t0 - a0), abs(t0 - b0)) < near -> if (left) 0 else 1
                        t0 > a0 && t0 < b0 && b0 - a0 < 0.98f -> 2
                        else -> if (left) 0 else 1
                    }
                    var c = down
                    while (c.pressed) {
                        val t = at(c.position.x)
                        when (grip) {
                            0 -> r.start = min(t, r.end - 0.03f).coerceAtLeast(0f)
                            1 -> r.end = max(t, r.start + 0.03f).coerceAtMost(1f)
                            else -> {
                                val d = (t - t0).coerceIn(-a0, 1f - b0)
                                r.start = a0 + d
                                r.end = b0 + d
                            }
                        }
                        c.consume()
                        c = awaitPointerEvent().changes.first()
                    }
                }
            },
        ) {
            val n = r.bins.size
            val top = max(1, r.bins.max())
            val gap = 2.dp.toPx()
            val w = (size.width - gap * (n - 1)) / n
            for (i in 0 until n) {
                val k = if (r.bins[i] == 0) 0.05f else 0.14f + 0.86f * sqrt(r.bins[i] / top.toFloat())
                val h = max(3.dp.toPx(), size.height * 0.86f * k)
                val out = (i + 1f) / n <= r.start + 0.001f || i.toFloat() / n >= r.end - 0.001f
                drawRoundRect(if (out) p.ink2.copy(alpha = 0.28f) else p.accent, Offset(i * (w + gap), size.height * 0.93f - h), Size(w, h), CornerRadius(2.dp.toPx()))
            }
            for (k in floatArrayOf(r.start, r.end)) {
                val x = (k * size.width).coerceIn(3.dp.toPx(), size.width - 3.dp.toPx())
                val b = 2.5.dp.toPx()
                drawRoundRect(p.raised, Offset(x - 3.dp.toPx() - b, 0f), Size(6.dp.toPx() + 2 * b, size.height), CornerRadius(6.dp.toPx()))
                drawRoundRect(p.ink, Offset(x - 3.dp.toPx(), b), Size(6.dp.toPx(), size.height - 2 * b), CornerRadius(3.dp.toPx()))
            }
        }
        Label(r.label(), type(12.5.sp, 600, p.ink2), Modifier.padding(top = 4.dp))
    }
}
