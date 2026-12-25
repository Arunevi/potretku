package site.potretku.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredHeight
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.inset
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventTimeoutCancellationException
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

/** Kendali video yang dipakai bersama oleh tombol di layar dan pemutar milik perangkat. */
@Stable
class VideoControl(val mediaId: Long, val motionPhoto: Boolean) {
    var playing by mutableStateOf(true)
    var muted by mutableStateOf(false)
    var position by mutableLongStateOf(0L)
    var duration by mutableLongStateOf(0L)
    var seek by mutableStateOf<Long?>(null)

    /** Gambar pertama video sudah tampil, jadi sampulnya boleh disembunyikan. */
    var shown by mutableStateOf(false)
    var ended by mutableStateOf(false)
    var failed by mutableStateOf(false)
}

class ViewerActions(
    val share: (Long) -> Unit,
    val favorite: (Long) -> Unit,
    val edit: (Long) -> Unit,
    val trash: (Long) -> Unit,
    val menu: (PhotoInfo, Rect) -> Unit,
    val showOnMap: (PhotoInfo) -> Unit,
    val openAlbum: (Long, String) -> Unit,
    val addToAlbum: (Long) -> Unit,
    val caption: (Long, String) -> Unit,
    val date: (Long) -> Unit,
    val place: (Long) -> Unit,
    val faces: FaceActions,
)

@Composable
fun Viewer(
    state: ViewerState,
    images: ImageSource,
    insets: PaddingValues,
    revision: Int,
    details: suspend (Long) -> PhotoInfo?,
    places: Map<Int, String>,
    actions: ViewerActions,
    map: suspend () -> MapData,
    video: @Composable (VideoControl, Modifier) -> Unit,
) {
    var control by remember { mutableStateOf<VideoControl?>(null) }
    var info by remember { mutableStateOf<PhotoInfo?>(null) }
    val i = state.index
    val t = state.timeline
    if (t.isEmpty) return
    val id = state.id
    LaunchedEffect(id, t, revision) { info = details(id) }
    var faces by remember(id) { mutableStateOf<List<PhotoFace>>(emptyList()) }
    LaunchedEffect(id, revision) { faces = actions.faces.people.faces(id) }
    LaunchedEffect(id, state.settled) {
        if (control != null && control!!.mediaId != t.mediaIds[i]) control = null
        if (state.settled && t.isVideo(i) && control == null) control = VideoControl(t.mediaIds[i], false)
    }
    LaunchedEffect(control?.ended) { if (control?.ended == true && control?.motionPhoto == true) control = null }

    val p = palette
    val bare by animateFloatAsState(if (state.chrome || state.closing) 0f else 1f, tween(240))
    Box(Modifier.fillMaxSize().onSizeChanged {
        val first = state.size == Size.Zero
        state.size = Size(it.width.toFloat(), it.height.toFloat())
        if (first) state.enter()
    }) {
        // Sentuhan ditangkap di induknya, karena video menutupi gambar di bawahnya.
        Box(Modifier.fillMaxSize().pointerInput(state) { viewerGestures(state) }) {
            Canvas(
                Modifier.fillMaxSize()
                    .semantics { contentDescription = info?.let { "${if (it.video) "Video" else "Foto"}, ${Fmt.fullDate(it.taken)}" } ?: "Foto" },
            ) {
                if (state.size == Size.Zero) return@Canvas
                drawRect(androidx.compose.ui.graphics.lerp(p.background, Color.Black, bare), alpha = state.backdrop)
                images.tick.value
                val shown = control?.shown == true
                for (k in intArrayOf(state.index - 1, state.index + 1, state.index)) {
                    if (k !in 0 until state.timeline.size) continue
                    if (k != state.index && (state.page == 0f || state.open < 1f)) continue
                    val r = state.rectOf(k)
                    if (r.right < 0 || r.left > size.width) continue
                    val pid = state.timeline.ids[k]
                    val a = state.alphaOf(k)
                    val thumb = state.sharp[pid] ?: images.peek(pid, ThumbSize.Medium)
                    val corner = if (k == state.index) state.corner * density else 0f
                    if (thumb == null) {
                        drawPlaceholder(state.timeline.colors[k], p.blank, r, corner, a)
                    } else if (!(shown && k == state.index && state.settled)) {
                        drawThumb(thumb, r, corner, a)
                    }
                    val d = state.detail
                    if (k == state.index && d != null && d.id == pid && state.zoom > 1.2f) {
                        drawThumb(
                            d.thumb,
                            Rect(r.left + d.part.left * r.width, r.top + d.part.top * r.height, r.left + d.part.right * r.width, r.top + d.part.bottom * r.height), 0f,
                        )
                    }
                }
            }

            control?.let { c ->
                if (c.mediaId == t.mediaIds[i] && !state.closing) {
                    Box(
                        Modifier.fillMaxSize().graphicsLayer {
                            val f = state.fit(state.index)
                            val r = state.rectOf(state.index)
                            transformOrigin = TransformOrigin(0.5f, f.center.y / size.height.coerceAtLeast(1f))
                            val s = r.width / f.width
                            scaleX = s
                            scaleY = s
                            translationX = r.center.x - f.center.x
                            translationY = r.center.y - f.center.y
                        },
                    ) {
                        val f = state.fit(i)
                        val d = androidx.compose.ui.platform.LocalDensity.current
                        with(d) {
                            video(c, Modifier.padding(start = f.left.coerceAtLeast(0f).toDp(), top = f.top.coerceAtLeast(0f).toDp()).size(f.width.toDp(), f.height.toDp()))
                        }
                    }
                }
            }
        }

        if (state.settled && !t.isVideo(i)) FaceLayer(state, faces, actions.faces)
        if (state.faces != FaceMode.Draw) Chrome(state, images, insets, info, places, actions, control, faces.isEmpty()) {
            control = VideoControl(t.mediaIds[i], true)
        }
        InfoPanel(state, info?.takeIf { it.id == id }, faces, insets, actions, map)
    }
}

@Composable
private fun Chrome(
    state: ViewerState, images: ImageSource, insets: PaddingValues, info: PhotoInfo?, places: Map<Int, String>, actions: ViewerActions,
    control: VideoControl?, noFaces: Boolean, playMotion: () -> Unit,
) {
    val show by animateFloatAsState(if (state.chrome && !state.closing) 1f else 0f, motion(LocalReduceMotion.current, tween(200)))
    if (show == 0f && !state.chrome) return
    val i = state.index
    val t = state.timeline
    val id = state.id
    val p = palette
    val Ink = p.ink
    val Ink2 = p.ink2
    Box(Modifier.fillMaxSize().graphicsLayer { alpha = show * state.chromeAlpha }) {
        Row(
            Modifier.fillMaxWidth()
                .graphicsLayer { translationY = -(1f - show) * 24.dp.toPx() }
                .background(p.glass)
                .padding(top = insets.calculateTopPadding() + 4.dp, bottom = 6.dp, start = 6.dp, end = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RoundButton(Glyph.Back, "Kembali", { state.close() }, color = Ink)
            Column(Modifier.weight(1f).padding(horizontal = 6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                val place = places[t.places[i]]
                val now = info?.takeIf { it.id == id }
                Label(Fmt.fullDay(t.days[i]).let { if (t.isMotion(i)) it.substringAfter(", ") else it }, type(15.sp, 700, Ink))
                Label(listOfNotNull(now?.let { Fmt.clock(it.taken) }, place).joinToString("  ·  ").ifEmpty { " " }, type(12.5.sp, 500, Ink2))
            }
            if (t.isMotion(i) && control == null) {
                Row(
                    Modifier.press("Putar foto bergerak", onClick = playMotion).clip(CircleShape).background(p.field).padding(horizontal = 12.dp, vertical = 7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    GlyphIcon(Glyph.Play, Ink, 13.dp, 1f)
                    Spacer(Modifier.width(6.dp))
                    Label("Bergerak", type(12.5.sp, 700, Ink))
                }
            }
            if (!t.isVideo(i)) {
                val on = state.faces == FaceMode.Show
                RoundButton(Glyph.Face, if (on) "Sembunyikan nama" else "Tampilkan nama", {
                    state.faces = if (on) FaceMode.Off else FaceMode.Show
                    if (!on && noFaces) actions.faces.say("Belum ada wajah di foto ini", "Tandai") { actions.faces.startDrawing(state) }
                }, color = if (on) p.accent else Ink)
            }
            MenuButton("Lainnya", color = Ink) { at -> info?.takeIf { it.id == id }?.let { actions.menu(it, at) } }
        }
        Column(
            Modifier.align(Alignment.BottomCenter).fillMaxWidth()
                .graphicsLayer {
                    translationY = (1f - show) * 30.dp.toPx() + state.info * size.height * 0.4f
                    alpha = (1f - state.info * 2.2f).coerceIn(0f, 1f)
                }
                .background(p.glass)
                .padding(top = 8.dp, bottom = insets.calculateBottomPadding() + 6.dp),
        ) {
            if (control != null && !control.motionPhoto) VideoBar(control)
            if (t.size > 1) Filmstrip(state, images)
            Row(Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 4.dp), Arrangement.SpaceEvenly) {
                FavoriteButton(id, t.isFavorite(i)) { actions.favorite(id) }
                Tool(Glyph.Share, "Bagikan") { actions.share(id) }
                if (!t.isVideo(i)) Tool(Glyph.Edit, "Edit") { actions.edit(id) }
                Tool(Glyph.Info, "Info") { state.showInfo(true) }
                Tool(Glyph.Trash, "Buang") { actions.trash(id) }
            }
        }
    }
}

@Composable
private fun Tool(glyph: Glyph, label: String, color: Color = palette.ink, fill: Float = 0f, icon: Modifier = Modifier, run: () -> Unit) {
    Column(Modifier.press(label, scale = 0.9f, onClick = run).width(66.dp).padding(vertical = 7.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Box(icon) { GlyphIcon(glyph, color, 25.dp, fill) }
        Label(label, type(11.5.sp, 600, color), Modifier.padding(top = 3.dp))
    }
}

/** Saat ditekan, kawung mekar di belakang hatinya. */
@Composable
private fun FavoriteButton(id: Long, on: Boolean, run: () -> Unit) {
    val p = palette
    val reduce = LocalReduceMotion.current
    val k by animateFloatAsState(if (on) 1f else 0f, motion(reduce, pegas(420f, 0.5f)))
    val bloom = remember(id) { androidx.compose.animation.core.Animatable(1f) }
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    Tool(
        Glyph.Heart, "Favorit", if (on) p.accent else p.ink, k.coerceIn(0f, 1f),
        Modifier.drawBehind {
            val b = bloom.value
            if (b >= 1f) return@drawBehind
            val side = size.width * (1.2f + 2.3f * b)
            translate((size.width - side) / 2, (size.height - side) / 2) {
                inset(0f, 0f, size.width - side, size.height - side) { drawKawung(p.accent.copy(alpha = (1f - b) * 0.7f), 0.3f + 0.7f * b, b * 45f) }
            }
        }.graphicsLayer {
            val s = 1f + 0.9f * k * (1f - k)
            scaleX = s
            scaleY = s
        },
    ) {
        if (!on && !reduce) scope.launch {
            bloom.snapTo(0f)
            bloom.animateTo(1f, tween(620))
        }
        run()
    }
}

@Composable
private fun VideoBar(c: VideoControl) {
    val Ink = palette.ink
    val Ink2 = palette.ink2
    val track = palette.ink.copy(alpha = 0.18f)
    Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        RoundButton(if (c.playing) Glyph.Pause else Glyph.Play, if (c.playing) "Jeda" else "Putar", {
            if (c.ended) c.seek = 0L
            c.ended = false
            c.playing = !c.playing
        }, color = Ink, fill = if (c.playing) 0f else 1f)
        Label(Fmt.duration(c.position.toInt()), type(12.sp, 600, Ink), Modifier.width(44.dp))
        fun at(x: Float, w: Int) {
            c.seek = (c.duration * (x / w).coerceIn(0f, 1f)).toLong()
            c.position = c.seek!!
        }
        Canvas(
            Modifier.weight(1f).height(36.dp)
                .pointerInput(c) { detectTapGestures { at(it.x, size.width) } }
                .pointerInput(c) { detectHorizontalDragGestures { ch, _ -> ch.consume(); at(ch.position.x, size.width) } }
                .semantics { contentDescription = "Posisi video" },
        ) {
            val k = if (c.duration > 0) (c.position / c.duration.toFloat()).coerceIn(0f, 1f) else 0f
            val h = 4.dp.toPx()
            val y = size.height / 2 - h / 2
            drawRoundRect(track, Offset(0f, y), Size(size.width, h), CornerRadius(h))
            drawRoundRect(Ink, Offset(0f, y), Size(size.width * k, h), CornerRadius(h))
            drawCircle(Ink, 6.5.dp.toPx(), Offset(size.width * k, size.height / 2))
        }
        Label(Fmt.duration(c.duration.toInt()), type(12.sp, 600, Ink2), Modifier.padding(start = 10.dp))
        RoundButton(if (c.muted) Glyph.Muted else Glyph.Sound, if (c.muted) "Nyalakan suara" else "Bisukan", { c.muted = !c.muted }, color = Ink, icon = 21.dp)
    }
}

/** Pita foto kecil di bawah. Ikut bergerak bersama jari, dan bisa digeser cepat. */
@Composable
private fun Filmstrip(state: ViewerState, images: ImageSource) {
    var drag by remember { mutableStateOf<Float?>(null) }
    val blank = palette.blank
    Canvas(
        Modifier.fillMaxWidth().height(50.dp)
            .pointerInput(state) {
                detectTapGestures { at ->
                    val d = ((at.x - size.width / 2) / 30.dp.toPx())
                    state.jump((state.index + d.roundToInt()).coerceIn(0, state.timeline.size - 1))
                }
            }
            .pointerInput(state) {
                detectHorizontalDragGestures(
                    onDragStart = { drag = state.index.toFloat() },
                    onDragEnd = { drag = null },
                    onDragCancel = { drag = null },
                ) { ch, d ->
                    ch.consume()
                    val n = ((drag ?: state.index.toFloat()) - d / 30.dp.toPx()).coerceIn(0f, state.timeline.size - 1f)
                    drag = n
                    state.jump(n.roundToInt())
                }
            }
            .semantics { contentDescription = "Geser untuk pindah foto" },
    ) {
        images.tick.value
        val t = state.timeline
        val at = drag ?: (state.index - state.page / (state.size.width * 1.06f).coerceAtLeast(1f))
        val w = 28.dp.toPx()
        val gap = 2.dp.toPx()
        val h = 42.dp.toPx()
        val grow = 14.dp.toPx()
        val n = (size.width / 2 / (w + gap)).toInt() + 2
        val lo = (at.toInt() - n).coerceAtLeast(0)
        val hi = (at.toInt() + n).coerceAtMost(t.size - 1)
        for (i in lo..hi) {
            val d = i - at
            val near = (1f - abs(d)).coerceIn(0f, 1f)
            // Foto yang aktif lebih lebar, tetangganya menyingkir sedikit.
            val push = d.coerceIn(-1f, 1f) * (grow / 2 + 4.dp.toPx())
            val cw = w + grow * near
            val x = size.width / 2 + d * (w + gap) + push - cw / 2
            val r = Rect(Offset(x, (size.height - h) / 2), Size(cw, h))
            val thumb = images.peek(t.ids[i], ThumbSize.Small)
            if (thumb == null) drawPlaceholder(t.colors[i], blank, r, 4.dp.toPx()) else drawThumb(thumb, r, 4.dp.toPx())
        }
        val idx = IntArray(hi - lo + 1) { k -> (state.index + if (k % 2 == 0) k / 2 else -(k + 1) / 2) }.filter { it in 0 until t.size }
        images.want(state, LongArray(idx.size) { t.ids[idx[it]] }, ThumbSize.Small)
    }
}

@Composable
private fun InfoPanel(state: ViewerState, info: PhotoInfo?, faces: List<PhotoFace>, insets: PaddingValues, actions: ViewerActions, map: suspend () -> MapData) {
    if (state.info <= 0.001f) return
    val p = palette
    Box(Modifier.fillMaxSize().graphicsLayer { translationY = size.height * (1f - ViewerState.INFO * state.info) }) {
        Column(
            Modifier.fillMaxWidth().fillMaxHeight(ViewerState.INFO).clip(RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp)).background(p.raised)
                .pointerInput(state) { infoDrag(state) }
                .verticalScroll(rememberScrollState()).imePadding()
                .padding(bottom = insets.calculateBottomPadding() + 24.dp),
        ) {
            Box(Modifier.fillMaxWidth().padding(top = 10.dp, bottom = 6.dp), Alignment.Center) {
                Box(Modifier.size(38.dp, 4.5.dp).clip(CircleShape).background(p.ink3.copy(alpha = 0.5f)))
            }
            if (info != null) {
                Caption(info, actions.caption)
                if (!info.video) FaceRow(info.id, faces, actions.faces) { actions.faces.startDrawing(state) }
                ListRow(Fmt.fullDate(info.taken), glyph = Glyph.Calendar, sub = "Pukul ${Fmt.clock(info.taken)}", onClick = { actions.date(info.id) }) { Label("Ubah", type(13.sp, 700, p.accent)) }
                val mp = info.width.toLong() * info.height / 1_000_000.0
                val shape = if (info.width > 0) "${info.width} × ${info.height}" else null
                ListRow(
                    info.name, glyph = if (info.video) Glyph.Video else Glyph.Photos,
                    sub = listOfNotNull(Fmt.size(info.size), shape, if (!info.video && mp >= 0.1) "%.1f MP".format(mp).replace('.', ',') else null, if (info.video) Fmt.duration(info.durationMs.toInt()) else null).joinToString("  ·  "),
                )
                if (info.camera != null) ListRow(info.camera, glyph = Glyph.Camera, sub = info.exposure.joinToString("  ·  ").ifEmpty { null })
                ListRow(info.folder, glyph = Glyph.Folder, sub = info.path)
                if (info.far) ListRow("Hanya ada di NAS", glyph = Glyph.Far, sub = "File aslinya diambil saat kamu memperbesar atau membagikannya")
                else if (info.nas != null) ListRow(if (info.nas.isEmpty()) "Menunggu dikirim ke NAS" else "Aman di NAS", glyph = if (info.nas.isEmpty()) Glyph.Cloud else Glyph.Safe, sub = info.nas.ifEmpty { null })
                val region = listOfNotNull(info.region, info.country).filter { it.isNotEmpty() && it != info.place }.joinToString(", ").ifEmpty { null }
                ListRow(info.place ?: "Belum ada lokasi", sub = region, glyph = Glyph.Places, onClick = { actions.place(info.id) }) { Label(if (info.place == null) "Tambah" else "Ubah", type(13.sp, 700, p.accent)) }
                if (info.lat != null && info.lon != null) MiniMap(map, info.lat, info.lon, Modifier.padding(horizontal = 20.dp, vertical = 6.dp).fillMaxWidth().height(130.dp).press("Buka di peta", scale = 0.98f) { actions.showOnMap(info) }.clip(RoundedCornerShape(20.dp)))
                Label("Album", type(13.5.sp, 700, p.ink2), Modifier.padding(start = 20.dp, top = 12.dp, bottom = 8.dp))
                androidx.compose.foundation.lazy.LazyRow(contentPadding = PaddingValues(horizontal = 20.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(info.albums.size) { k -> info.albums[k].let { (id, name) -> Chip(name, false) { actions.openAlbum(id, name) } } }
                    item { Chip("+ Tambah", false) { actions.addToAlbum(info.id) } }
                }
            }
            Spacer(Modifier.requiredHeight(40.dp))
        }
    }
}

@Composable
private fun Caption(info: PhotoInfo, save: (Long, String) -> Unit) {
    val p = palette
    var text by remember(info.id) { mutableStateOf(info.caption ?: "") }
    LaunchedEffect(info.id, text) {
        if (text.trim() == (info.caption ?: "")) return@LaunchedEffect
        kotlinx.coroutines.delay(500)
        save(info.id, text.trim())
    }
    Box(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp)) {
        if (text.isEmpty()) Label("Tulis keterangan", type(18.sp, 600, p.ink3))
        androidx.compose.foundation.text.BasicTextField(
            text, { if (it.length <= 300) text = it }, Modifier.fillMaxWidth().semantics { contentDescription = "Keterangan foto" }, textStyle = type(18.sp, 700),
            cursorBrush = androidx.compose.ui.graphics.SolidColor(p.accent),
            keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(androidx.compose.ui.text.input.KeyboardCapitalization.Sentences),
        )
    }
}

/** Potongan peta diam dengan satu titik. */
@Composable
fun MiniMap(source: suspend () -> MapData, lat: Double, lon: Double, modifier: Modifier) {
    val p = palette
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val data by androidx.compose.runtime.produceState<MapData?>(null) { value = source() }
    val tiles = remember(data, p.dark) { data?.let { MapTiles(it, p, scope, kotlinx.coroutines.Dispatchers.Default) } }
    Canvas(modifier.background(p.sea)) {
        tiles?.draw(this, Mercator.x(lon), Mercator.y(lat), 256 * 90.5 * density)
        drawCircle(p.accent, 15.dp.toPx(), center, 0.22f)
        drawCircle(Color.White, 8.dp.toPx(), center)
        drawCircle(p.accent, 5.5.dp.toPx(), center)
    }
}

private suspend fun PointerInputScope.infoDrag(state: ViewerState) = awaitEachGesture {
    val down = awaitFirstDown(requireUnconsumed = false)
    // Hanya bagian atas panel yang menarik turun, sisanya untuk menggulir isi.
    if (down.position.y > 72.dp.toPx()) return@awaitEachGesture
    val tracker = VelocityTracker()
    state.holdInfo()
    var moved = false
    while (true) {
        val c = awaitPointerEvent().changes.first()
        // Panel ikut bergerak bersama jari, jadi posisinya diukur terhadap layar.
        tracker.addPosition(c.uptimeMillis, Offset(0f, c.position.y + size.height * (1f - ViewerState.INFO * state.info)))
        if (!c.pressed) break
        val d = c.position.y - down.position.y
        if (moved || abs(d) > viewConfiguration.touchSlop) {
            moved = true
            state.dragInfo(d)
            c.consume()
        }
    }
    state.releaseInfo(if (moved) tracker.calculateVelocity().y else 0f)
}

private enum class Hold { Undecided, Page, Pan, Pinch, Pull, Info }

private suspend fun PointerInputScope.viewerGestures(state: ViewerState) {
    var lastTap = 0L
    var lastTapAt = Offset.Zero
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        if (state.closing) {
            state.reopen()
            do { val e = awaitPointerEvent() } while (e.changes.any { it.pressed })
            return@awaitEachGesture
        }
        state.holdPage()
        state.holdZoom()
        var hold = if (state.page != 0f) Hold.Page else Hold.Undecided
        val slop = viewConfiguration.touchSlop
        val tracker = VelocityTracker()
        tracker.addPosition(down.uptimeMillis, down.position)
        var span = 0f
        var mid = Offset.Zero
        var total = Offset.Zero
        var id = down.id
        while (true) {
            val e = awaitPointerEvent()
            val fingers = e.changes.filter { it.pressed }
            if (fingers.size >= 2 && hold != Hold.Pull && hold != Hold.Info) {
                val (a, b) = fingers
                val s = hypot(a.position.x - b.position.x, a.position.y - b.position.y).coerceAtLeast(1f)
                val c = (a.position + b.position) / 2f
                if (hold == Hold.Pinch && span > 0f) state.pinch(s / span, c, c - mid)
                hold = Hold.Pinch
                state.chrome = state.chrome && state.zoom < 1.2f
                span = s
                mid = c
                e.changes.forEach { it.consume() }
                continue
            }
            if (fingers.isEmpty()) {
                val c = e.changes.first()
                if (hold == Hold.Undecided) {
                    if (c.isConsumed) break
                    c.consume()
                    val now = c.uptimeMillis
                    if (now - lastTap < 300 && (c.position - lastTapAt).getDistance() < 60.dp.toPx()) {
                        lastTap = 0L
                        state.chrome = true
                        state.toggleZoom(c.position)
                    } else {
                        lastTap = now
                        lastTapAt = c.position
                        state.chrome = !state.chrome
                    }
                }
                break
            }
            if (hold == Hold.Pinch) {
                // Satu jari terangkat: lanjut menggeser foto yang sudah di-zoom.
                span = 0f
                id = fingers.first().id
                hold = Hold.Pan
                tracker.resetTracking()
            }
            val c = fingers.firstOrNull { it.id == id } ?: fingers.first().also { id = it.id }
            if (c.isConsumed) break
            tracker.addPosition(c.uptimeMillis, c.position)
            var d = c.positionChange()
            total += d
            if (hold == Hold.Undecided) {
                if (total.getDistance() < slop) continue
                hold = when {
                    state.zoom > 1.02f -> Hold.Pan
                    abs(total.x) > abs(total.y) -> Hold.Page
                    total.y < 0 || state.info > 0.01f -> Hold.Info
                    else -> Hold.Pull
                }
                if (hold == Hold.Pull) state.holdPull()
                if (hold == Hold.Info) state.holdInfo()
                d = total * (1f - slop / total.getDistance())
            }
            when (hold) {
                Hold.Page -> state.dragPage(d.x)
                Hold.Pan -> {
                    val left = state.dragPan(d)
                    if (left != 0f || state.page != 0f) state.dragPage(left)
                }
                Hold.Pull -> state.dragPull(d)
                Hold.Info -> state.dragInfo(d.y)
                else -> Unit
            }
            c.consume()
        }
        val v: Velocity = tracker.calculateVelocity()
        when (hold) {
            Hold.Page -> state.releasePage(v.x)
            Hold.Pan -> {
                if (abs(state.page) > 1f) state.releasePage(v.x) else state.releaseZoom(Offset(v.x, v.y))
            }
            Hold.Pinch -> state.releaseZoom()
            Hold.Pull -> state.releasePull(Offset(v.x, v.y))
            Hold.Info -> state.releaseInfo(v.y)
            Hold.Undecided -> if (state.page != 0f) state.releasePage(0f)
        }
    }
}
