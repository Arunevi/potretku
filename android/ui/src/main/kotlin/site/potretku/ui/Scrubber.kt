package site.potretku.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay

/** Pegangan di tepi kanan untuk melompat ke tanggal mana pun, dengan tanda tahun di sepanjang jalurnya. */
@Composable
fun BoxScope.Scrubber(state: GridState, top: Dp, bottom: Dp) {
    val p = palette
    val d = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    val measurer = rememberTextMeasurer(48)
    var held by remember { mutableStateOf(false) }
    var awake by remember { mutableStateOf(false) }
    var lastYear by remember { mutableIntStateOf(0) }
    val l = state.layout ?: return
    if (l.height < state.height * 1.8) return
    LaunchedEffect(state.scroll, held) {
        if (state.scroll > 0 || held) awake = true
        delay(1200)
        if (!held) awake = false
    }
    val show by animateFloatAsState(if (awake || held) 1f else 0f, tween(if (awake) 120 else 320))
    val grip by animateFloatAsState(if (held) 1f else 0f, motion(LocalReduceMotion.current, pegas(420f, 0.8f)))
    val yearStyle = type(11.5.sp, 700, p.ink2)
    val bubble = type(15.sp, 800, p.onAccent, tight = false)
    val years = remember(l, state.timeline) {
        val out = ArrayList<Pair<Int, Float>>()
        for (s in l.sectionStart.indices) {
            val y = Fmt.date(state.timeline.days[l.sectionStart[s]]).year
            if (out.isEmpty() || out.last().first != y) out += y to (l.sectionY[s] / l.height).toFloat()
        }
        out
    }
    val knob = 50.dp
    Canvas(
        Modifier.align(Alignment.TopEnd).fillMaxHeight().width(if (awake || held) 34.dp else 0.dp)
            .semantics { contentDescription = "Geser cepat ke tanggal" }
            .pointerInput(state) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    val t0 = top.toPx()
                    val room = size.height - t0 - bottom.toPx() - knob.toPx()
                    val now = t0 + room * (state.scroll / state.maxScroll.coerceAtLeast(1.0)).toFloat()
                    if (down.position.y !in now - 24.dp.toPx()..now + knob.toPx() + 24.dp.toPx()) return@awaitEachGesture
                    val grab = down.position.y - now
                    down.consume()
                    held = true
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    while (true) {
                        val c = awaitPointerEvent().changes.first()
                        c.consume()
                        if (!c.pressed) break
                        val k = ((c.position.y - grab - t0) / room).coerceIn(0f, 1f)
                        state.jumpTo(state.maxScroll * k)
                        val i = state.leading()
                        if (i >= 0) {
                            val y = Fmt.date(state.timeline.days[i]).year
                            if (y != lastYear) {
                                lastYear = y
                                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            }
                        }
                    }
                    held = false
                }
            },
    ) {
        if (show == 0f || state.morph != null) return@Canvas
        val t0 = top.toPx()
        val kh = knob.toPx()
        val room = size.height - t0 - bottom.toPx() - kh
        val y = t0 + room * (state.scroll / state.maxScroll.coerceAtLeast(1.0)).toFloat().coerceIn(0f, 1f)
        val right = size.width
        if (grip > 0f) {
            var last = -1e9f
            for ((year, k) in years) {
                val yy = t0 + kh / 2 + room * k
                if (yy - last < 24.dp.toPx() || kotlin.math.abs(yy - y - kh / 2) < 30.dp.toPx()) continue
                last = yy
                val m = measurer.measure(year.toString(), yearStyle)
                val pw = m.size.width + 14.dp.toPx()
                val ph = m.size.height + 6.dp.toPx()
                drawRoundRect(p.raised, Offset(right - 14.dp.toPx() - pw, yy - ph / 2), Size(pw, ph), CornerRadius(ph / 2), alpha = 0.94f * grip)
                drawText(m, topLeft = Offset(right - 7.dp.toPx() - pw, yy - m.size.height / 2), alpha = grip)
            }
        }
        val w = 5.dp.toPx() + 2.dp.toPx() * grip
        drawRoundRect(if (held) p.accent else p.ink3, Offset(right - w - 5.dp.toPx() + (1f - show) * 14.dp.toPx(), y), Size(w, kh), CornerRadius(w), alpha = show * 0.9f)
        if (grip > 0f) {
            val i = state.leading()
            if (i >= 0) {
                val day = state.timeline.days[i]
                val m = measurer.measure(if (state.density == Density5.Year) Fmt.year(day) else Fmt.monthYear(day), bubble)
                val bw = m.size.width + 30.dp.toPx()
                val bh = 42.dp.toPx()
                val x = right - 26.dp.toPx() - bw * (0.7f + 0.3f * grip)
                drawRoundRect(p.accent, Offset(x, y + kh / 2 - bh / 2), Size(bw, bh), CornerRadius(bh / 2), alpha = grip.coerceIn(0f, 1f))
                drawText(m, topLeft = Offset(x + 15.dp.toPx(), y + kh / 2 - m.size.height / 2f), alpha = grip.coerceIn(0f, 1f))
            }
        }
    }
}
