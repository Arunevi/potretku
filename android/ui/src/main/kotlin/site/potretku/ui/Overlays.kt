package site.potretku.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animate
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.max
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Lembar bawah, dialog, dan pesan singkat. */
@Stable
class Overlays {
    class Sheet(val title: String?, val content: @Composable ColumnScope.(close: () -> Unit) -> Unit) {
        var leaving by mutableStateOf(false)
    }

    class Item(val label: String, val glyph: Glyph, val danger: Boolean = false, val run: () -> Unit)

    /** Menu kecil yang tumbuh dari tombolnya. Baris kosong menjadi garis pemisah. */
    class Menu(val anchor: androidx.compose.ui.geometry.Rect, val items: List<Item?>) {
        var leaving by mutableStateOf(false)
    }

    class Toast(val text: String, val glyph: Glyph?, val action: String?, val run: () -> Unit)

    val sheets = mutableStateListOf<Sheet>()
    var toast by mutableStateOf<Toast?>(null)
    var menu by mutableStateOf<Menu?>(null)

    fun menu(anchor: androidx.compose.ui.geometry.Rect, items: List<Item?>) {
        menu = Menu(anchor, items)
    }

    fun sheet(title: String? = null, content: @Composable ColumnScope.(close: () -> Unit) -> Unit) {
        sheets += Sheet(title, content)
    }

    fun say(text: String, glyph: Glyph? = null, action: String? = null, run: () -> Unit = {}) {
        toast = Toast(text, glyph, action, run)
    }

    fun confirm(title: String, body: String, yes: String, danger: Boolean = false, run: () -> Unit) = sheet(title) { close ->
        Label(body, type(14.5.sp, 500, palette.ink2).copy(lineHeight = 21.sp), Modifier.padding(horizontal = 20.dp), maxLines = 8)
        TwoButtons(yes, danger, close) {
            close()
            run()
        }
    }

    fun ask(title: String, hint: String, yes: String, initial: String = "", run: (String) -> Unit) = sheet(title) { close ->
        val p = palette
        var v by remember { mutableStateOf(TextFieldValue(initial, TextRange(0, initial.length))) }
        val focus = remember { FocusRequester() }
        LaunchedEffect(Unit) {
            delay(120)
            focus.requestFocus()
        }
        fun done() {
            val s = v.text.trim()
            if (s.isNotEmpty()) {
                close()
                run(s)
            }
        }
        Box(Modifier.padding(horizontal = 20.dp).fillMaxWidth().clip(RoundedCornerShape(15.dp)).background(p.field).padding(horizontal = 16.dp, vertical = 15.dp)) {
            if (v.text.isEmpty()) Label(hint, type(16.sp, 500, p.ink3))
            BasicTextField(
                v, { if (it.text.length <= 60) v = it }, Modifier.fillMaxWidth().focusRequester(focus), textStyle = type(16.sp, 600), singleLine = true,
                keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences, imeAction = ImeAction.Done), keyboardActions = KeyboardActions { done() },
                cursorBrush = SolidColor(p.accent),
            )
        }
        TwoButtons(yes, false, close, ::done)
    }

    /** Benar kalau ada yang ditutup. */
    fun back(): Boolean {
        menu?.takeIf { !it.leaving }?.let {
            it.leaving = true
            return true
        }
        val top = sheets.lastOrNull { !it.leaving } ?: return false
        top.leaving = true
        return true
    }
}

@Composable
private fun TwoButtons(yes: String, danger: Boolean, close: () -> Unit, run: () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp).padding(top = 20.dp, bottom = 6.dp), Arrangement.spacedBy(10.dp)) {
        PillButton("Batal", close, Modifier.weight(1f), primary = false)
        PillButton(yes, run, Modifier.weight(1f), danger = danger)
    }
}

@Composable
fun BoxScope.OverlayHost(o: Overlays, insets: PaddingValues, bottomClear: androidx.compose.ui.unit.Dp) {
    o.menu?.let { m -> androidx.compose.runtime.key(m) { MenuView(m, insets) { if (o.menu === m) o.menu = null } } }
    for (s in o.sheets) SheetView(s, insets) { o.sheets.remove(s) }
    o.toast?.let { t -> ToastView(t, Modifier.align(Alignment.BottomCenter).padding(bottom = insets.calculateBottomPadding() + bottomClear)) { if (o.toast === t) o.toast = null } }
}

@Composable
private fun SheetView(s: Overlays.Sheet, insets: PaddingValues, gone: () -> Unit) {
    val p = palette
    val reduce = LocalReduceMotion.current
    val scope = rememberCoroutineScope()
    // 1 berarti tersembunyi di bawah layar, 0 berarti terbuka penuh.
    var y by remember { mutableFloatStateOf(1f) }
    var h by remember { mutableFloatStateOf(1f) }
    var dragging by remember { mutableStateOf(false) }
    LaunchedEffect(s.leaving, dragging) {
        if (dragging) return@LaunchedEffect
        animate(y, if (s.leaving) 1f else 0f, 0f, motion(reduce, if (s.leaving) pegas(420f, 1f, 0.002f) else pegas(340f, 0.9f, 0.001f))) { v, _ -> y = v }
        if (s.leaving) gone()
    }
    Box(Modifier.fillMaxSize()) {
        Box(
            Modifier.fillMaxSize().graphicsLayer { alpha = (1f - y).coerceIn(0f, 1f) }.background(Color(0x73000000))
                .clickable(remember { MutableInteractionSource() }, null) { s.leaving = true },
        )
        Column(
            Modifier.align(Alignment.BottomCenter).widthIn(max = 560.dp).fillMaxWidth()
                .graphicsLayer { translationY = max(-0.02f, y) * size.height }
                .onSizeChanged { h = it.height.toFloat().coerceAtLeast(1f) }
                .clip(RoundedCornerShape(topStart = 26.dp, topEnd = 26.dp)).background(p.raised)
                .clickable(remember { MutableInteractionSource() }, null) {}
                .draggable(
                    rememberDraggableState { d -> y = (y + d / h).coerceAtLeast(-0.02f) }, Orientation.Vertical,
                    onDragStarted = { dragging = true },
                    onDragStopped = { v ->
                        if (y > 0.33f || v > 1400f) s.leaving = true
                        dragging = false
                    },
                )
                .padding(bottom = insets.calculateBottomPadding() + 14.dp).heightIn(max = 620.dp),
        ) {
            Box(Modifier.fillMaxWidth().padding(top = 10.dp, bottom = 10.dp), Alignment.Center) {
                Box(Modifier.size(38.dp, 4.5.dp).clip(CircleShape).background(p.ink3.copy(alpha = 0.45f)))
            }
            if (s.title != null) Label(s.title, type(19.sp, 800), Modifier.padding(horizontal = 20.dp).padding(top = 4.dp, bottom = 12.dp), maxLines = 2)
            s.content(this) { s.leaving = true }
        }
    }
}

@Composable
private fun ToastView(t: Overlays.Toast, modifier: Modifier, gone: () -> Unit) {
    val reduce = LocalReduceMotion.current
    val y = remember(t) { Animatable(1f) }
    val p = palette
    val scope = rememberCoroutineScope()
    LaunchedEffect(t) {
        y.animateTo(0f, motion(reduce, pegas(420f, 0.78f)))
        delay(if (t.action != null) 5200 else 2600)
        y.animateTo(1f, motion(reduce, pegas(500f, 1f)))
        gone()
    }
    Row(
        modifier.graphicsLayer {
            translationY = y.value * 70.dp.toPx()
            alpha = (1f - y.value).coerceIn(0f, 1f)
            val s = 1f - 0.08f * y.value
            scaleX = s
            scaleY = s
        }.padding(horizontal = 16.dp).widthIn(max = 480.dp).shadow(14.dp, RoundedCornerShape(25.dp)).clip(RoundedCornerShape(25.dp)).background(p.ink)
            .padding(start = 16.dp, end = if (t.action != null) 6.dp else 18.dp, top = 6.dp, bottom = 6.dp).heightIn(min = 38.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (t.glyph != null) {
            GlyphIcon(t.glyph, p.background, 20.dp)
            Spacer(Modifier.width(10.dp))
        }
        Label(t.text, type(14.sp, 600, p.background), Modifier.weight(1f, fill = false), maxLines = 3)
        if (t.action != null) {
            Box(
                Modifier.padding(start = 6.dp).press(t.action) {
                    t.run()
                    scope.launch { gone() }
                }.padding(horizontal = 12.dp, vertical = 10.dp),
            ) { Label(t.action, type(14.sp, 800, androidx.compose.ui.graphics.lerp(p.background, p.accent, 0.5f))) }
        }
    }
}
