package site.potretku.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.max
import kotlin.math.min
import kotlinx.coroutines.launch

/** Kartu kilas balik di atas grid Foto. */
@Composable
fun MemoryRow(app: AppState, list: List<MemoryInfo>, modifier: Modifier) {
    LazyRow(modifier.fillMaxWidth().height(180.dp), contentPadding = PaddingValues(horizontal = 16.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        items(list, key = { "${it.from}-${it.to}" }) { m ->
            var at by remember { mutableStateOf(Rect.Zero) }
            Box(
                Modifier.size(128.dp, 172.dp).onGloballyPositioned { at = it.boundsInRoot() }
                    .press("${m.label}, ${m.title}", scale = 0.96f) { app.playMemory(m, at) }.clip(RoundedCornerShape(22.dp)),
            ) {
                Cover(app.backend.images, m.cover, Modifier.fillMaxSize(), 22.dp)
                Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0.36f to Color.Transparent, 1f to Color(0xCC0C060E))))
                Column(Modifier.align(Alignment.BottomStart).padding(12.dp)) {
                    Label(m.label, type(12.5.sp, 500, Color(0xDBFFFFFF)))
                    Label(m.title, type(15.sp, 700, Color.White), maxLines = 2)
                }
            }
        }
    }
}

/** Foto bergantian dengan gerak kamera pelan. */
@Stable
class Story(
    val timeline: Timeline, val title: String, val sub: String?, val from: Rect?, start: Int = 0, val onAll: (() -> Unit)? = null, val onClose: (Long) -> Unit = {},
) {
    var index by mutableIntStateOf(start.coerceIn(0, max(0, timeline.size - 1)))
    var leaving by mutableStateOf(false)
}

private const val SLIDE = 4600f

@Composable
fun StoryPlayer(app: AppState, s: Story, insets: PaddingValues) {
    val images = app.backend.images
    val reduce = LocalReduceMotion.current
    val t = s.timeline
    val open = remember { Animatable(if (s.from == null) 0.001f else 0f) }
    val pull = remember { Animatable(0f) }
    var at by remember { mutableFloatStateOf(0f) }
    var paused by remember { mutableStateOf(false) }
    var held by remember { mutableStateOf(false) }
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val sharp = remember { mutableStateMapOf<Int, Thumb>() }
    val mix = remember { Animatable(1f) }
    var before by remember { mutableIntStateOf(-1) }
    var drift by remember { mutableFloatStateOf(0f) }
    var info by remember { mutableStateOf<PhotoInfo?>(null) }
    var video by remember { mutableStateOf<VideoControl?>(null) }

    fun go(to: Int) {
        if (to >= t.size) {
            s.leaving = true
            return
        }
        val n = to.coerceAtLeast(0)
        at = 0f
        if (n == s.index) return
        before = s.index
        s.index = n
    }
    LaunchedEffect(s.leaving) {
        if (!s.leaving) open.animateTo(1f, motion(reduce, pegas(240f, 1f, 0.001f))) else {
            open.animateTo(0f, motion(reduce, pegas(340f, 1f, 0.004f)))
            app.story = null
            s.onClose(t.ids[s.index])
        }
    }
    LaunchedEffect(s.index) {
        video = null
        launch {
            mix.snapTo(if (before < 0) 1f else 0f)
            mix.animateTo(1f, motion(reduce, tween(620)))
            if (t.isVideo(s.index)) video = VideoControl(t.mediaIds[s.index], false).also { it.muted = true }
        }
        launch { info = app.backend.photo(t.ids[s.index]) }
        for (k in listOf(s.index, s.index + 1)) if (k < t.size && k !in sharp) images.full(t.ids[k], 1600)?.let { sharp[k] = Thumb(it) }
        sharp.keys.filter { it < s.index - 2 || it > s.index + 2 }.forEach { sharp.remove(it) }
    }
    LaunchedEffect(Unit) {
        var last = 0L
        while (true) withFrameNanos { now ->
            val d = if (last == 0L) 0f else ((now - last) / 1e6f).coerceAtMost(100f)
            last = now
            if (!paused && !held && !s.leaving && open.value > 0.9f) {
                at += d
                drift += d
                if (at >= SLIDE) go(s.index + 1)
            }
        }
    }

    val chrome by androidx.compose.animation.core.animateFloatAsState(if (held) 0f else 1f, tween(200))
    val clip = remember { Path() }
    Box(
        Modifier.fillMaxSize().graphicsLayer {
            translationY = pull.value
            val k = 1f - pull.value / size.height * 0.25f
            scaleX = k
            scaleY = k
            if (s.from == null) alpha = open.value
        }.drawWithContent {
            val r = s.from
            val q = 1f - open.value
            if (pull.value > 0f || r != null && q > 0.001f) {
                val b = if (r == null || pull.value > 0f && !s.leaving) Rect(Offset.Zero, size) else lerp(Rect(Offset.Zero, size), r, q.coerceIn(0f, 1f))
                val c = if (pull.value > 0f) 26.dp.toPx() else 22.dp.toPx() * q
                clip.reset()
                clip.addRoundRect(RoundRect(b, CornerRadius(c)))
                clipPath(clip) { this@drawWithContent.drawContent() }
            } else {
                drawContent()
            }
        }.background(Color(0xFF0B090C)).semantics { contentDescription = "Cerita ${s.title}" }
            .pointerInput(s) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    val tracker = VelocityTracker()
                    var total = Offset.Zero
                    var moved = false
                    held = false
                    val hold = scope.launch {
                        kotlinx.coroutines.delay(180)
                        held = true
                    }
                    while (true) {
                        val c = awaitPointerEvent().changes.first()
                        tracker.addPosition(c.uptimeMillis, c.position + Offset(0f, pull.value))
                        if (!c.pressed) {
                            hold.cancel()
                            val long = held
                            held = false
                            if (moved) {
                                if (pull.value > 130.dp.toPx() || tracker.calculateVelocity().y > 1600f) s.leaving = true
                                else scope.launch { pull.animateTo(0f, motion(reduce, pegas(360f, 0.9f))) }
                            } else if (!long && !c.isConsumed) {
                                go(if (c.position.x < size.width * 0.32f) s.index - 1 else s.index + 1)
                            }
                            break
                        }
                        total += c.positionChange()
                        if (!moved && total.y > viewConfiguration.touchSlop) {
                            moved = true
                            hold.cancel()
                            held = true
                        }
                        if (moved) {
                            val y = (pull.value + c.positionChange().y).coerceAtLeast(0f)
                            scope.launch { pull.snapTo(y) }
                            c.consume()
                        }
                    }
                }
            },
    ) {
        Canvas(Modifier.fillMaxSize()) {
            images.tick.value
            if (before >= 0 && mix.value < 1f) slide(images, sharp[before], t, before, 1f, drift, reduce)
            slide(images, sharp[s.index], t, s.index, mix.value, at, reduce)
            drawRect(Brush.verticalGradient(0f to Color(0x8C08040A), 0.2f to Color.Transparent, 0.55f to Color.Transparent, 1f to Color(0xBD08040A)), alpha = chrome)
        }
        video?.let { v ->
            val r = t.ratios[s.index]
            Box(Modifier.fillMaxSize(), Alignment.Center) {
                androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize(), Alignment.Center) {
                    val w = min(maxWidth.value, maxHeight.value * r)
                    app.backend.Video(v, Modifier.size(w.dp, (w / r).dp))
                }
            }
        }
        Column(Modifier.fillMaxSize().graphicsLayer { alpha = chrome }.padding(top = insets.calculateTopPadding() + 10.dp, bottom = insets.calculateBottomPadding() + 26.dp)) {
            Canvas(Modifier.fillMaxWidth().padding(horizontal = 12.dp).height(3.dp)) {
                val many = t.size > 24
                val n = if (many) 1 else t.size
                val gap = 4.dp.toPx()
                val w = (size.width - gap * (n - 1)) / n
                for (i in 0 until n) {
                    val k = if (many) (s.index + at / SLIDE) / t.size else if (i < s.index) 1f else if (i > s.index) 0f else at / SLIDE
                    val x = i * (w + gap)
                    drawRoundRect(Color(0x57FFFFFF), Offset(x, 0f), Size(w, size.height), CornerRadius(size.height))
                    if (k > 0f) drawRoundRect(Color.White, Offset(x, 0f), Size(w * k.coerceAtMost(1f), size.height), CornerRadius(size.height))
                }
            }
            Row(Modifier.fillMaxWidth().padding(start = 18.dp, end = 8.dp, top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Label(s.title, type(15.sp, 700, Color.White))
                    Label("${s.index + 1} dari ${t.size}", type(12.5.sp, 500, Color(0xD9FFFFFF)))
                }
                RoundButton(if (paused) Glyph.Play else Glyph.Pause, if (paused) "Putar" else "Jeda", {
                    paused = !paused
                    video?.playing = !paused
                }, color = Color.White, fill = if (paused) 1f else 0f)
                RoundButton(Glyph.Close, "Tutup", { s.leaving = true }, color = Color.White)
            }
            Spacer(Modifier.weight(1f))
            val i = info?.takeIf { it.id == t.ids[s.index] }
            val first = s.index == 0 && s.sub != null
            val head = if (first) s.title else i?.caption ?: i?.place ?: i?.let { Fmt.fullDate(it.taken).substringBefore(",") }
            val foot = if (first) s.sub!! else i?.let { listOfNotNull(Fmt.fullDate(it.taken).substringAfter(", "), it.place).joinToString("  ·  ") }
            val rise = remember(s.index, head) { Animatable(if (reduce) 1f else 0f) }
            LaunchedEffect(rise) { rise.animateTo(1f, tween(560)) }
            Column(Modifier.padding(horizontal = 22.dp)) {
                if (head != null) Label(head, type(33.sp, 800, Color.White).copy(lineHeight = 37.sp), Modifier.graphicsLayer { alpha = rise.value; translationY = (1f - rise.value) * 16.dp.toPx() }, 3)
                if (foot != null) Label(foot, type(14.5.sp, 500, Color(0xEBFFFFFF)), Modifier.padding(top = 8.dp).graphicsLayer { alpha = rise.value; translationY = (1f - rise.value) * 24.dp.toPx() }, 2)
                if (s.onAll != null) Box(
                    Modifier.padding(top = 18.dp).press("Lihat semua") {
                        s.leaving = true
                        s.onAll.invoke()
                    }.clip(RoundedCornerShape(23.dp)).background(Color.White).padding(horizontal = 20.dp, vertical = 13.dp),
                ) { Label("Lihat semua", type(14.5.sp, 700, Color(0xFF17131A))) }
            }
        }
    }
}

/** Latarnya foto yang sama dibesarkan, depannya bergerak pelan. */
private fun DrawScope.slide(images: ImageSource, sharp: Thumb?, t: Timeline, i: Int, alpha: Float, time: Float, still: Boolean) {
    val id = t.ids[i]
    val small = images.peek(id, ThumbSize.Small)
    val all = Rect(Offset.Zero, size)
    if (small != null) {
        drawThumb(small, all.inflate(size.width * 0.15f), 0f, alpha)
        drawRect(Color(0x8C000000), alpha = alpha)
    } else {
        drawPlaceholder(t.colors[i], Color.Black, all, 0f, alpha)
    }
    val th = sharp ?: images.peek(id, ThumbSize.Medium) ?: small ?: return
    val ratio = t.ratios[i]
    val screen = size.width / size.height
    val fits = ratio / screen in 0.66f..1.5f
    val k = (time / (SLIDE + 1200f)).coerceIn(0f, 1f)
    val (zoom, dx, dy) = if (still) Triple(1f, 0f, 0f) else when (i % 4) {
        0 -> Triple(1.03f + 0.11f * k, -0.015f * k, -0.01f * k)
        1 -> Triple(1.14f - 0.11f * k, 0.016f * (1 - k), 0.01f * (1 - k))
        2 -> Triple(1.08f + 0.02f * k, -0.02f + 0.04f * k, 0f)
        else -> Triple(1.12f - 0.06f * k, 0f, 0.018f - 0.036f * k)
    }
    val base = if (fits) size else {
        val w = min(size.width, size.height * ratio)
        Size(w, w / ratio)
    }
    val w = base.width * if (fits) zoom else 1f + (zoom - 1f) * 0.5f
    val h = base.height * w / base.width
    val c = Offset(size.width * (0.5f + dx), size.height * (0.5f + dy))
    drawThumb(th, Rect(c.x - w / 2, c.y - h / 2, c.x + w / 2, c.y + h / 2), 0f, alpha)
}
