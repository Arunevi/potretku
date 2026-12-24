package site.potretku.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.min
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private enum class Bench(val label: String, val glyph: Glyph) { Tune("Atur", Glyph.Sliders), Filter("Filter", Glyph.Magic), Crop("Potong", Glyph.Crop) }

@Stable
class EditorState(val id: Long, val app: AppState) {
    var edit by mutableStateOf(Edit())
    val past = mutableStateListOf<Edit>()
    var leaving by mutableStateOf(false)
    var saving by mutableStateOf(false)

    /** Dicatat sebelum sebuah gerakan dimulai, jadi satu geseran sama dengan satu urungkan. */
    fun mark() {
        if (past.lastOrNull() != edit) past += edit
        if (past.size > 40) past.removeAt(0)
    }

    fun undo() {
        while (past.isNotEmpty()) {
            val e = past.removeAt(past.size - 1)
            if (e != edit) {
                edit = e
                return
            }
        }
    }

    fun leave(overlays: Overlays) {
        if (saving) return
        if (!edit.touched) leaving = true
        else overlays.confirm("Buang perubahan?", "Editan yang belum disimpan akan hilang.", "Buang", true) { leaving = true }
    }

    fun save() {
        if (saving) return
        if (!edit.touched) {
            leaving = true
            return
        }
        saving = true
        app.scope.launch {
            val ok = app.backend.saveEdit(id, edit)
            saving = false
            if (ok) leaving = true
            app.overlays.say(if (ok) "Disimpan sebagai foto baru, aslinya tetap ada" else "Hasil edit belum bisa disimpan", if (ok) Glyph.Check else Glyph.Info)
        }
    }
}

@Composable
fun Editor(s: EditorState, insets: PaddingValues) {
    val p = palette
    val app = s.app
    val reduce = LocalReduceMotion.current
    val open = remember { Animatable(0f) }
    var base by remember { mutableStateOf<Pixels?>(null) }
    var shown by remember { mutableStateOf<ImageBitmap?>(null) }
    var before by remember { mutableStateOf<ImageBitmap?>(null) }
    var samples by remember { mutableStateOf<Map<Filter, ImageBitmap>>(emptyMap()) }
    var bench by remember { mutableStateOf(Bench.Tune) }
    var compare by remember { mutableStateOf(false) }
    val spin = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()

    LaunchedEffect(s.leaving) {
        open.animateTo(if (s.leaving) 0f else 1f, motion(reduce, tween(if (s.leaving) 180 else 240)))
        if (s.leaving) app.editing = null
    }
    LaunchedEffect(Unit) {
        val px = app.backend.pixels(s.id, 1100)
        if (px == null) {
            app.overlays.say("Foto ini tidak bisa dibuka untuk diedit", Glyph.Info)
            s.leaving = true
            return@LaunchedEffect
        }
        before = app.backend.picture(px)
        shown = before
        base = px
        val tiny = px.square(168)
        samples = withContext(Dispatchers.Default) { Filter.entries.associateWith { app.backend.picture(tiny.developed(it.look)) } }
    }
    // Hanya keadaan terakhir yang diolah, jadi penggeser tidak pernah menunggu antrean.
    LaunchedEffect(base) {
        val px = base ?: return@LaunchedEffect
        snapshotFlow { s.edit.total }.conflate().collect { look ->
            shown = withContext(Dispatchers.Default) { app.backend.picture(px.developed(look)) }
        }
    }

    Column(Modifier.fillMaxSize().graphicsLayer {
        alpha = open.value
        translationY = (1 - open.value) * 24.dp.toPx()
    }.background(p.background).pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent() } }.padding(top = insets.calculateTopPadding())) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            PillButton("Batal", { s.leave(app.overlays) }, primary = false)
            Row {
                RoundButton(Glyph.Undo, "Urungkan", { s.undo() }, color = if (s.past.isEmpty()) p.ink3 else p.ink)
                Box(
                    Modifier.size(44.dp).semantics { contentDescription = "Tahan untuk melihat aslinya" }.pointerInput(Unit) {
                        awaitEachGesture {
                            awaitFirstDown().consume()
                            compare = true
                            while (awaitPointerEvent().changes.any { it.pressed }) Unit
                            compare = false
                        }
                    },
                    Alignment.Center,
                ) { GlyphIcon(Glyph.Compare, if (compare) p.accent else p.ink, 24.dp) }
            }
            PillButton(if (s.saving) "Menyimpan" else "Simpan", { s.save() })
        }
        Stage(s, if (compare) before else shown, bench == Bench.Crop, compare, spin.value, Modifier.weight(1f))
        Column(Modifier.padding(bottom = insets.calculateBottomPadding() + 10.dp, top = 6.dp)) {
            Box(Modifier.fillMaxWidth().height(196.dp)) {
                androidx.compose.animation.Crossfade(bench, animationSpec = tween(if (reduce) 0 else 200)) { b ->
                    when (b) {
                        Bench.Tune -> Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 4.dp)) {
                            for (t in Tune.entries) Slider(t.label, s.edit.look[t], if (t.signed) -1f else 0f, 1f, { "${(it * 100).roundToInt()}" }, s::mark) { s.edit = s.edit.copy(look = s.edit.look.with(t, it)) }
                        }
                        Bench.Filter -> Column {
                            LazyRow(contentPadding = PaddingValues(horizontal = 18.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                items(Filter.entries) { f -> FilterTile(f, samples[f], f == s.edit.filter) { s.mark(); s.edit = s.edit.copy(filter = f) } }
                            }
                            if (s.edit.filter != Filter.None) Column(Modifier.padding(horizontal = 20.dp)) {
                                Slider("Kekuatan", s.edit.strength, 0f, 1f, { "${(it * 100).roundToInt()}%" }, s::mark) { s.edit = s.edit.copy(strength = it) }
                            }
                        }
                        Bench.Crop -> Column {
                            val a = base?.let { s.edit.aspect(it.width, it.height) } ?: 1f
                            LazyRow(contentPadding = PaddingValues(horizontal = 18.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                items(Ratio.entries) { r -> Chip(r.label, r == s.edit.ratio) { s.mark(); s.edit = s.edit.fitted(r, a) } }
                            }
                            Column(Modifier.padding(horizontal = 20.dp)) {
                                Slider("Luruskan", s.edit.tilt, -20f, 20f, { "%.1f°".format(it).replace('.', ',') }, s::mark) { s.edit = s.edit.copy(tilt = (it * 2).roundToInt() / 2f) }
                            }
                            Row(Modifier.padding(horizontal = 18.dp, vertical = 8.dp), Arrangement.spacedBy(8.dp)) {
                                PillButton("Putar", {
                                    s.mark()
                                    val t = s.edit.turned()
                                    s.edit = if (t.ratio == Ratio.Free || base == null) t else t.fitted(t.ratio, t.aspect(base!!.width, base!!.height))
                                    scope.launch {
                                        spin.snapTo(-90f)
                                        spin.animateTo(0f, motion(reduce, pegas(300f, 0.86f)))
                                    }
                                }, primary = false, glyph = Glyph.Turn)
                                PillButton("Balik", { s.mark(); s.edit = s.edit.mirrored() }, primary = false, glyph = Glyph.Flip)
                            }
                        }
                    }
                }
            }
            Row(Modifier.fillMaxWidth().padding(horizontal = 18.dp).padding(top = 6.dp), Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally)) {
                for (b in Bench.entries) {
                    val on = b == bench
                    val bg by androidx.compose.animation.animateColorAsState(if (on) p.accentSoft else p.accentSoft.copy(alpha = 0f), tween(200))
                    Column(
                        Modifier.weight(1f).press(b.label) { bench = b }.height(54.dp).clip(RoundedCornerShape(27.dp)).background(bg),
                        Arrangement.Center, Alignment.CenterHorizontally,
                    ) {
                        GlyphIcon(b.glyph, if (on) p.accent else p.ink2, 22.dp)
                        Label(b.label, type(12.5.sp, 600, if (on) p.accent else p.ink2))
                    }
                }
            }
        }
    }
}

@Composable
private fun FilterTile(f: Filter, image: ImageBitmap?, on: Boolean, pick: () -> Unit) {
    val p = palette
    val k by animateFloatAsState(if (on) 1f else 0f, motion(LocalReduceMotion.current, pegas(420f, 0.7f)))
    Column(Modifier.press(f.label, onClick = pick), horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.size(80.dp).border(3.dp, p.accent.copy(alpha = k.coerceIn(0f, 1f)), RoundedCornerShape(22.dp)).padding(6.dp * k.coerceIn(0f, 1f)).clip(RoundedCornerShape(17.dp)).background(p.field)) {
            if (image != null) Image(image, null, Modifier.fillMaxSize())
        }
        Label(f.label, type(13.sp, 600, if (on) p.accent else p.ink2), Modifier.padding(top = 6.dp))
    }
}

@Composable
fun Chip(text: String, on: Boolean, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val p = palette
    val c by androidx.compose.animation.animateColorAsState(if (on) p.accent else p.field, tween(180))
    Box(modifier.press(text, onClick = onClick).clip(RoundedCornerShape(19.dp)).background(c).padding(horizontal = 15.dp, vertical = 9.dp)) {
        Label(text, type(14.sp, 600, if (on) p.onAccent else p.ink))
    }
}

@Composable
fun Slider(label: String, value: Float, min: Float, max: Float, text: (Float) -> String, onStart: () -> Unit = {}, onChange: (Float) -> Unit) {
    val p = palette
    val change by rememberUpdatedState(onChange)
    val start by rememberUpdatedState(onStart)
    val now by rememberUpdatedState(value)
    Column(Modifier.padding(vertical = 5.dp)) {
        Row {
            Label(label, type(14.5.sp, 600), Modifier.weight(1f))
            Label(text(value), type(14.sp, 600, p.ink2))
        }
        Canvas(
            Modifier.fillMaxWidth().height(36.dp).semantics { contentDescription = label }.pointerInput(min, max) {
                val pad = 11.dp.toPx()
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val w = size.width - 2 * pad
                    fun at(x: Float) {
                        var v = min + (max - min) * ((x - pad) / w).coerceIn(0f, 1f)
                        // Melekat ringan di nol, supaya mudah kembali ke asal.
                        if (min < 0 && abs(v) < (max - min) * 0.015f) v = 0f
                        if (v != now) change(v)
                    }
                    var dx = 0f
                    var dy = 0f
                    var on = false
                    while (true) {
                        val c = awaitPointerEvent().changes.first()
                        if (!c.pressed) {
                            if (!on && !c.isConsumed) {
                                start()
                                at(c.position.x)
                            }
                            break
                        }
                        if (!on) {
                            dx = abs(c.position.x - down.position.x)
                            dy = abs(c.position.y - down.position.y)
                            if (c.isConsumed || dy > viewConfiguration.touchSlop && dy > dx) break
                            if (dx > viewConfiguration.touchSlop * 0.6f) {
                                on = true
                                start()
                            }
                        }
                        if (on) {
                            at(c.position.x)
                            c.consume()
                        }
                    }
                }
            },
        ) {
            val pad = 11.dp.toPx()
            val h = 5.dp.toPx()
            val w = size.width - 2 * pad
            val y = center.y
            fun x(v: Float) = pad + w * (v - min) / (max - min)
            val r = androidx.compose.ui.geometry.CornerRadius(h)
            drawRoundRect(p.field, Offset(pad, y - h / 2), Size(w, h), r)
            val a = x(if (min < 0) 0f else min)
            val b = x(value)
            drawRoundRect(p.accent, Offset(min(a, b), y - h / 2), Size(abs(b - a), h), r)
            if (min < 0) drawCircle(p.ink3, 2.dp.toPx(), Offset(a, y - 10.dp.toPx()))
            drawCircle(Color(0x26000000), 12.dp.toPx(), Offset(b, y + 1.dp.toPx()))
            drawCircle(p.accent, 11.dp.toPx(), Offset(b, y))
            drawCircle(p.onAccent, 4.5.dp.toPx(), Offset(b, y))
        }
    }
}

private enum class Grip(val l: Int, val t: Int, val r: Int, val b: Int) {
    TopLeft(1, 1, 0, 0), TopRight(0, 1, 1, 0), BottomLeft(1, 0, 0, 1), BottomRight(0, 0, 1, 1), Left(1, 0, 0, 0), Right(0, 0, 1, 0), Top(0, 1, 0, 0), Bottom(0, 0, 0, 1), Move(0, 0, 0, 0)
}

/** Foto di tengah. Di mode potong seluruh foto tampil dengan bingkai yang bisa ditarik. */
@Composable
private fun Stage(s: EditorState, image: ImageBitmap?, cropping: Boolean, compare: Boolean, spin: Float, modifier: Modifier) {
    val p = palette
    val reduce = LocalReduceMotion.current
    val whole by animateFloatAsState(if (cropping || compare) 1f else 0f, motion(reduce, pegas(320f, 0.95f)))
    val frame by animateFloatAsState(if (cropping) 1f else 0f, motion(reduce, tween(200)))
    var held by remember { mutableStateOf(false) }
    val grid by animateFloatAsState(if (held) 1f else 0.45f, tween(180))
    val e = if (compare) Edit() else s.edit
    fun place(size: Size, density: Float): Triple<Rect, Rect, Float> {
        val w = image!!.width
        val h = image.height
        val a = e.aspect(w, h)
        val c = e.crop
        val v = Rect(c.left * (1 - whole), c.top * (1 - whole), c.right + (1 - c.right) * whole, c.bottom + (1 - c.bottom) * whole)
        val k = min((size.width - 36 * density) / (v.width * a), (size.height - (24 + 18 * frame) * density) / v.height)
        val out = Size(v.width * a * k, v.height * k)
        val dst = Rect(Offset((size.width - out.width) / 2, (size.height - out.height) / 2), out)
        // Seluruh foto, termasuk bagian yang terpotong.
        val full = Rect(Offset(dst.left - v.left * a * k, dst.top - v.top * k), Size(a * k, k))
        return Triple(dst, full, a)
    }
    Canvas(
        modifier.fillMaxWidth().semantics { contentDescription = if (cropping) "Bingkai potong" else "Pratinjau hasil edit" }
            .pointerInput(cropping, image == null) {
                if (!cropping || image == null) return@pointerInput
                awaitEachGesture {
                    val down = awaitFirstDown()
                    val (_, f, a) = place(Size(size.width.toFloat(), size.height.toFloat()), density)
                    val c0 = s.edit.crop
                    val box = Rect(f.left + c0.left * f.width, f.top + c0.top * f.height, f.left + c0.right * f.width, f.top + c0.bottom * f.height)
                    val m = 26.dp.toPx()
                    val at = down.position
                    val near = Grip.entries.filter { it != Grip.Move }.minByOrNull { g -> gripDistance(g, box, at) }!!
                    val g = if (gripDistance(near, box, at) < m) near else if (box.contains(at)) Grip.Move else return@awaitEachGesture
                    s.mark()
                    held = true
                    val q = if (s.edit.ratio == Ratio.Original) a else s.edit.ratio.value
                    while (true) {
                        val c = awaitPointerEvent().changes.first()
                        if (!c.pressed) break
                        s.edit = s.edit.copy(crop = drag(c0, g, (c.position.x - at.x) / f.width, (c.position.y - at.y) / f.height, if (q > 0) a / q else 0f))
                        c.consume()
                    }
                    held = false
                }
            },
    ) {
        if (image == null) return@Canvas
        val (dst, full, a) = place(size, density)
        clipRect(dst.left, dst.top, dst.right, dst.bottom) { picture(image, e, full, a, spin) }
        if (frame > 0f) {
            val c = e.crop
            val r = Rect(full.left + c.left * full.width, full.top + c.top * full.height, full.left + c.right * full.width, full.top + c.bottom * full.height)
            val veil = p.background.copy(alpha = 0.68f * frame)
            drawRect(veil, Offset(full.left, full.top), Size(full.width, r.top - full.top))
            drawRect(veil, Offset(full.left, r.bottom), Size(full.width, full.bottom - r.bottom))
            drawRect(veil, Offset(full.left, r.top), Size(r.left - full.left, r.height))
            drawRect(veil, Offset(r.right, r.top), Size(full.right - r.right, r.height))
            for (i in 1..2) {
                val line = Color.White.copy(alpha = 0.7f * grid * frame)
                drawLine(line, Offset(r.left + r.width * i / 3, r.top), Offset(r.left + r.width * i / 3, r.bottom), 1.dp.toPx())
                drawLine(line, Offset(r.left, r.top + r.height * i / 3), Offset(r.right, r.top + r.height * i / 3), 1.dp.toPx())
            }
            val white = Color.White.copy(alpha = frame)
            drawRect(Color(0x40000000).copy(alpha = 0.25f * frame), r.topLeft, r.size, style = Stroke(3.5.dp.toPx()))
            drawRect(white, r.topLeft, r.size, style = Stroke(1.6.dp.toPx()))
            val n = 20.dp.toPx()
            val t = 4.dp.toPx()
            for ((x, sx) in listOf(r.left to 1f, r.right to -1f)) for ((y, sy) in listOf(r.top to 1f, r.bottom to -1f)) {
                drawLine(white, Offset(x - sx * t / 2, y), Offset(x + sx * n, y), t)
                drawLine(white, Offset(x, y - sy * t / 2), Offset(x, y + sy * n), t)
            }
        }
    }
}

private fun DrawScope.picture(image: ImageBitmap, e: Edit, full: Rect, aspect: Float, spin: Float) {
    val k = full.height / (if (e.turns % 2 == 0) image.height else image.width)
    // Saat diputar, foto mengecil sebentar supaya tidak keluar dari bingkainya.
    val turn = abs(spin) / 90f
    val shrink = 1f - (1f - min(aspect, 1 / aspect)) * turn
    withTransform({
        translate(full.center.x, full.center.y)
        rotate(e.tilt + spin, Offset.Zero)
        (k * e.fill(aspect) * shrink).let { scale(it, it, Offset.Zero) }
        rotate(e.turns * 90f, Offset.Zero)
        if (e.flip) scale(-1f, 1f, Offset.Zero)
    }) {
        drawImage(image, IntOffset.Zero, IntSize(image.width, image.height), IntOffset(-image.width / 2, -image.height / 2), IntSize(image.width, image.height), filterQuality = FilterQuality.Medium)
    }
}

private fun gripDistance(g: Grip, b: Rect, at: Offset): Float {
    val x = when { g.l == 1 -> b.left; g.r == 1 -> b.right; else -> at.x.coerceIn(b.left, b.right) }
    val y = when { g.t == 1 -> b.top; g.b == 1 -> b.bottom; else -> at.y.coerceIn(b.top, b.bottom) }
    // Sudut menang atas sisi yang bertemu di sana.
    val corner = g.l + g.r + g.t + g.b == 2
    return (Offset(x, y) - at).getDistance() + if (corner) 0f else 8f
}

/** [lock] adalah tinggi per lebar yang harus dijaga, 0 berarti bebas. */
private fun drag(c: Rect, g: Grip, dx: Float, dy: Float, lock: Float): Rect {
    if (g == Grip.Move) {
        val x = (c.left + dx).coerceIn(0f, 1 - c.width)
        val y = (c.top + dy).coerceIn(0f, 1 - c.height)
        return Rect(x, y, x + c.width, y + c.height)
    }
    val m = 0.12f
    var l = if (g.l == 1) (c.left + dx).coerceIn(0f, c.right - m) else c.left
    var r = if (g.r == 1) (c.right + dx).coerceIn(c.left + m, 1f) else c.right
    var t = if (g.t == 1) (c.top + dy).coerceIn(0f, c.bottom - m) else c.top
    var b = if (g.b == 1) (c.bottom + dy).coerceIn(c.top + m, 1f) else c.bottom
    if (lock == 0f) return Rect(l, t, r, b)
    if (g.l + g.r > 0) {
        var w = r - l
        var h = w * lock
        val room = if (g.t == 1) b else 1 - t
        if (h > room) {
            h = room
            w = h / lock
        }
        if (g.t == 1) t = b - h else b = t + h
        if (g.l == 1) l = r - w else r = l + w
    } else {
        var h = b - t
        var w = h / lock
        if (l + w > 1) {
            w = 1 - l
            h = w * lock
        }
        r = l + w
        if (g.t == 1) t = b - h else b = t + h
    }
    return Rect(l, t, r, b)
}
