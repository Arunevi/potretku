package site.potretku.ui

import androidx.compose.animation.core.animate
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt

@Composable
fun MenuView(m: Overlays.Menu, insets: PaddingValues, gone: () -> Unit) {
    val p = palette
    val reduce = LocalReduceMotion.current
    var t by remember { mutableFloatStateOf(0f) }
    var above by remember { mutableStateOf(false) }
    LaunchedEffect(m.leaving) {
        animate(t, if (m.leaving) 0f else 1f, 0f, motion(reduce, if (m.leaving) pegas(700f, 1f, 0.01f) else pegas(480f, 0.78f, 0.002f))) { v, _ -> t = v }
        if (m.leaving) gone()
    }
    Box(Modifier.fillMaxSize().clickable(remember { MutableInteractionSource() }, null) { m.leaving = true }) {
        Column(
            Modifier.layout { box, c ->
                val w = c.maxWidth
                val h = c.maxHeight
                val gap = 6.dp.roundToPx()
                val edge = 10.dp.roundToPx()
                val b = box.measure(c.copy(minWidth = 0, minHeight = 0, maxHeight = h - insets.calculateTopPadding().roundToPx() - insets.calculateBottomPadding().roundToPx() - 2 * edge))
                above = m.anchor.center.y > h * 0.55f
                val x = (if (m.anchor.center.x > w / 2) m.anchor.right.roundToInt() - b.width else m.anchor.left.roundToInt()).coerceIn(edge, (w - b.width - edge).coerceAtLeast(edge))
                val y = if (above) m.anchor.top.roundToInt() - b.height - gap else m.anchor.bottom.roundToInt() + gap
                layout(w, h) { b.place(x, y.coerceIn(insets.calculateTopPadding().roundToPx() + edge, (h - b.height - insets.calculateBottomPadding().roundToPx() - edge).coerceAtLeast(edge))) }
            }.graphicsLayer {
                val s = 0.7f + 0.3f * t
                scaleX = s
                scaleY = s
                alpha = (t * 1.6f).coerceIn(0f, 1f)
                transformOrigin = TransformOrigin(0.92f, if (above) 1f else 0f)
            }.width(256.dp).shadow(24.dp, RoundedCornerShape(24.dp)).clip(RoundedCornerShape(24.dp)).background(p.raised)
                .clickable(remember { MutableInteractionSource() }, null) {}.padding(vertical = 7.dp),
        ) {
            for (i in m.items) {
                if (i == null) {
                    Box(Modifier.padding(horizontal = 16.dp, vertical = 5.dp).fillMaxWidth().height(1.dp).background(p.line))
                    continue
                }
                val c = if (i.danger) p.danger else p.ink
                Row(
                    Modifier.fillMaxWidth().press(i.label, scale = 0.97f) {
                        m.leaving = true
                        i.run()
                    }.padding(horizontal = 16.dp, vertical = 11.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    GlyphIcon(i.glyph, if (i.danger) c else p.ink2, 21.dp)
                    Spacer(Modifier.width(14.dp))
                    Label(i.label, type(14.5.sp, 600, c), maxLines = 2)
                }
            }
        }
    }
}

/** Tombol bulat yang tahu letaknya sendiri, jadi menunya bisa tumbuh dari situ. */
@Composable
fun MenuButton(label: String, modifier: Modifier = Modifier, glyph: Glyph = Glyph.More, color: Color = palette.ink, back: Color = Color.Transparent, side: Dp = 44.dp, onOpen: (Rect) -> Unit) {
    var at by remember { mutableStateOf(Rect.Zero) }
    RoundButton(glyph, label, { onOpen(at) }, modifier.onGloballyPositioned { at = it.boundsInRoot() }, color, back, side = side)
}
