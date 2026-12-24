package site.potretku.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun Label(text: String, style: TextStyle, modifier: Modifier = Modifier, maxLines: Int = 1) =
    BasicText(text, modifier, style, overflow = TextOverflow.Ellipsis, maxLines = maxLines)

/** Menekan mengecil sedikit, melepas memantul kembali. */
fun Modifier.press(label: String? = null, enabled: Boolean = true, scale: Float = 0.94f, onClick: () -> Unit): Modifier = composed {
    var down by remember { mutableStateOf(false) }
    val s by animateFloatAsState(if (down) scale else 1f, motion(LocalReduceMotion.current, pegas(700f, 0.62f)))
    // Sentuhan diukur sebelum mengecil, supaya ketukan di tepi tombol tidak lepas.
    pointerInput(enabled) {
        if (enabled) awaitEachGesture {
            awaitFirstDown(requireUnconsumed = false)
            down = true
            waitForUpOrCancellation()
            down = false
        }
    }
        .clickable(remember { MutableInteractionSource() }, null, enabled, label, Role.Button, onClick)
        .then(if (label != null) Modifier.semantics { contentDescription = label } else Modifier)
        .graphicsLayer {
            scaleX = s
            scaleY = s
        }
}

@Composable
fun RoundButton(
    glyph: Glyph, label: String, onClick: () -> Unit, modifier: Modifier = Modifier, color: Color = palette.ink, back: Color = Color.Transparent,
    fill: Float = 0f, side: Dp = 44.dp, icon: Dp = 24.dp, enabled: Boolean = true,
) {
    Box(modifier.size(side).press(label, enabled, 0.86f, onClick).clip(CircleShape).background(back), Alignment.Center) {
        GlyphIcon(glyph, if (enabled) color else color.copy(alpha = 0.35f), icon, fill)
    }
}

@Composable
fun PillButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, primary: Boolean = true, danger: Boolean = false, glyph: Glyph? = null) {
    val p = palette
    val bg = if (danger) p.danger else if (primary) p.accent else p.field
    val fg = if (danger) (if (p.dark) p.background else Color.White) else if (primary) p.onAccent else p.ink
    Row(
        modifier.press(text, onClick = onClick).heightIn(min = 46.dp).clip(RoundedCornerShape(23.dp)).background(bg).padding(horizontal = 20.dp, vertical = 12.dp),
        Arrangement.Center, Alignment.CenterVertically,
    ) {
        if (glyph != null) {
            GlyphIcon(glyph, fg, 20.dp)
            Spacer(Modifier.width(8.dp))
        }
        Label(text, type(14.5.sp, 700, fg))
    }
}

/** Sampul atau gambar kecil. Warnanya tampil dulu, gambarnya memudar masuk. */
@Composable
fun Cover(images: ImageSource, id: Long?, modifier: Modifier = Modifier, radius: Dp = 14.dp, size: ThumbSize = ThumbSize.Medium) {
    var thumb by remember(id) { mutableStateOf(id?.let { images.peek(it, size) }) }
    val ready = remember(id) { thumb != null }
    LaunchedEffect(id) { if (thumb == null && id != null) thumb = images.thumb(id, size) }
    val a by animateFloatAsState(if (thumb != null) 1f else 0f, if (ready) motion(true, tween()) else tween(220))
    val blank = palette.blank
    Canvas(modifier) {
        val r = radius.toPx()
        if (a < 1f) drawRoundRect(blank, cornerRadius = CornerRadius(r))
        thumb?.let { drawThumb(it, Rect(Offset.Zero, this.size), r, a) }
    }
}

@Composable
fun Toggle(on: Boolean, onChange: (Boolean) -> Unit, label: String) {
    val p = palette
    val k by animateFloatAsState(if (on) 1f else 0f, motion(LocalReduceMotion.current, pegas(520f, 0.75f)))
    val c by animateColorAsState(if (on) p.accent else p.ink3.copy(alpha = 0.45f), tween(160))
    Box(
        Modifier.size(50.dp, 30.dp)
            .clickable(remember { MutableInteractionSource() }, null, role = Role.Switch) { onChange(!on) }
            .semantics { contentDescription = label + if (on) ", menyala" else ", mati" }
            .drawBehind {
                drawRoundRect(c, cornerRadius = CornerRadius(size.height / 2))
                val r = size.height / 2 - 3.dp.toPx()
                drawCircle(Color.White, r, Offset(size.height / 2 + (size.width - size.height) * k, size.height / 2))
            },
    )
}

/** Pilihan berdampingan dengan penanda yang meluncur. */
@Composable
fun <T> Segments(options: List<Pair<T, String>>, value: T, onPick: (T) -> Unit, modifier: Modifier = Modifier) {
    val p = palette
    val at = options.indexOfFirst { it.first == value }.coerceAtLeast(0)
    val x by animateFloatAsState(at.toFloat(), motion(LocalReduceMotion.current, pegas(420f, 0.82f)))
    Row(
        modifier.fillMaxWidth().height(42.dp).clip(RoundedCornerShape(13.dp)).background(p.field).drawBehind {
            val w = size.width / options.size
            val m = 3.dp.toPx()
            drawRoundRect(p.knob, Offset(w * x + m, m), Size(w - 2 * m, size.height - 2 * m), CornerRadius(10.5.dp.toPx()))
        },
    ) {
        for ((k, n) in options) {
            Box(Modifier.weight(1f).height(42.dp).press(n) { onPick(k) }, Alignment.Center) {
                Label(n, type(13.5.sp, if (k == value) 700 else 500, if (k == value) p.ink else p.ink2))
            }
        }
    }
}

@Composable
fun ListRow(
    title: String, modifier: Modifier = Modifier, sub: String? = null, glyph: Glyph? = null, tint: Color = palette.ink,
    onClick: (() -> Unit)? = null, trailing: @Composable RowScope.() -> Unit = {},
) {
    Row(
        modifier.fillMaxWidth().then(if (onClick != null) Modifier.press(title, scale = 0.985f, onClick = onClick) else Modifier)
            .heightIn(min = 54.dp).padding(horizontal = 20.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (glyph != null) {
            GlyphIcon(glyph, tint, 23.dp)
            Spacer(Modifier.width(16.dp))
        }
        Column(Modifier.weight(1f)) {
            Label(title, type(15.sp, 600, tint), maxLines = 2)
            if (sub != null) Label(sub, type(13.sp, 500, palette.ink2), maxLines = 4)
        }
        Spacer(Modifier.width(12.dp))
        trailing()
    }
}

@Composable
fun EmptyNote(title: String, body: String, modifier: Modifier = Modifier, action: @Composable () -> Unit = {}) {
    val p = palette
    Column(modifier.padding(horizontal = 40.dp), Arrangement.Center, Alignment.CenterHorizontally) {
        Canvas(Modifier.size(64.dp)) { drawKawung(p.accent.copy(alpha = 0.9f)) }
        Spacer(Modifier.height(20.dp))
        Label(title, type(19.sp, 800).copy(textAlign = androidx.compose.ui.text.style.TextAlign.Center), maxLines = 3)
        Spacer(Modifier.height(6.dp))
        Label(body, type(14.sp, 500, p.ink2).copy(textAlign = androidx.compose.ui.text.style.TextAlign.Center, lineHeight = 21.sp), maxLines = 8)
        Spacer(Modifier.height(20.dp))
        action()
    }
}
