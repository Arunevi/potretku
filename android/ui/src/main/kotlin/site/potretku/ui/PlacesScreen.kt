package site.potretku.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.hypot
import kotlin.math.log2
import kotlin.math.min
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.withContext

/** Kumpulan yang sedang dipilih di peta. */
private class Group(val ids: List<Long>, val x: Double, val y: Double, val name: String? = null)

/** Garis antar perjalanan. Saat diputar, garis tumbuh sampai [step] sejauh [grow]. */
@androidx.compose.runtime.Stable
private class Journey {
    var trips by mutableStateOf<List<TripInfo>>(emptyList())
    var lines by mutableStateOf(false)
    var playing by mutableStateOf(false)
    var step by androidx.compose.runtime.mutableIntStateOf(0)
    var grow by androidx.compose.runtime.mutableFloatStateOf(1f)
}

private fun nearestPlace(places: List<PlaceInfo>, x: Double, y: Double): PlaceInfo? =
    places.minByOrNull { val dx = Mercator.x(it.lon) - x; val dy = Mercator.y(it.lat) - y; dx * dx + dy * dy }

@Composable
fun PlacesScreen(app: AppState, insets: PaddingValues, active: Boolean) {
    val b = app.backend
    val p = palette
    val scope = rememberCoroutineScope()
    val d = LocalDensity.current
    val map = remember { MapState(scope) }
    map.reduceMotion = LocalReduceMotion.current
    var places by remember { mutableStateOf<List<PlaceInfo>?>(null) }
    var group by remember { mutableStateOf<Group?>(null) }
    var trips by remember { mutableStateOf<List<TripInfo>>(emptyList()) }
    val range = remember { TimeRange() }
    val journey = remember { Journey() }
    LaunchedEffect(b.revision.value, active) {
        if (!active) return@LaunchedEffect
        places = b.places()
        trips = b.trips()
        val all = b.timeline(Source.All)
        val days = withContext(Dispatchers.Default) { all.ids.indices.filter { all.places[it] != 0 }.map { all.days[it] }.toIntArray() }
        range.submit(days)
    }
    LaunchedEffect(b.revision.value, active) {
        if (active) snapshotFlow { range.from to range.to }.conflate().collect { (from, to) ->
            map.submit(b.mapTree(from, to))
            delay(30)
        }
    }
    LaunchedEffect(group == null) {
        app.closeCard = if (group == null) null else { ->
            journey.playing = false
            group = null
        }
    }
    LaunchedEffect(trips, range.from, range.to) { journey.trips = trips.filter { it.to >= range.from && it.from <= range.to } }
    LaunchedEffect(journey.playing) {
        if (!journey.playing) return@LaunchedEffect
        val stops = journey.trips
        for ((i, t) in stops.withIndex()) {
            journey.step = i
            journey.grow = 0f
            val far = i == 0 || hypot(t.lon - stops[i - 1].lon, t.lat - stops[i - 1].lat) > 1
            val z = if (far) 6.4 else 7.6
            map.flyTo(Mercator.x(t.lon), Mercator.y(t.lat) + 110 / (256 * Math.pow(2.0, z)), z)
            val ids = b.timeline(Source.Days(t.from, t.to)).ids.toList()
            group = Group(ids, Mercator.x(t.lon), Mercator.y(t.lat), t.name)
            androidx.compose.animation.core.animate(0f, 1f, 0f, motion(map.reduceMotion, tween(1000))) { v, _ -> journey.grow = v }
            delay(1900)
        }
        group = null
        journey.playing = false
        map.showAll()
    }
    LaunchedEffect(app.mapTarget, map.size) {
        val t = app.mapTarget ?: return@LaunchedEffect
        if (map.size.width == 0f) return@LaunchedEffect
        map.flyTo(Mercator.x(t.second), Mercator.y(t.first), 11.0)
        app.mapTarget = null
    }
    val data by produceState<MapData?>(null) { value = app.map() }
    val card = insets.calculateBottomPadding() + BarHeight + 24.dp

    Box(Modifier.fillMaxSize().background(p.sea)) {
        data?.let { m ->
            MapCanvas(map, m, b.images, journey, Modifier.fillMaxSize()) { ids, x, y, split ->
                journey.playing = false
                group = if (ids.isEmpty()) null else Group(ids, x, y)
                if (ids.isNotEmpty()) map.flyTo(x, y + with(d) { 90.dp.toPx() } / map.world / split, map.zoom + (if (ids.size > 1) log2(split) else 0f))
            }
        }
        if (places?.isEmpty() == true) {
            Box(Modifier.fillMaxSize().background(p.background.copy(alpha = 0.72f)), Alignment.Center) {
                when {
                    !b.locationAccess.value -> EmptyNote("Tempat butuh izin lokasi foto", "Potretku membaca lokasi yang tersimpan di dalam foto, langsung di HP ini. Lokasimu sekarang tidak pernah diminta.") { PillButton("Beri izin", b::requestLocation) }
                    b.scan.value != null -> EmptyNote("Sedang membaca lokasi foto", "Tempat akan bermunculan sambil jalan. Tersisa ${Fmt.number(b.scan.value!!.left)} foto.")
                    else -> EmptyNote("Belum ada foto berlokasi", "Nyalakan penyimpanan lokasi di pengaturan kamera, supaya foto berikutnya muncul di peta.")
                }
            }
        }

        Row(Modifier.fillMaxWidth().padding(top = insets.calculateTopPadding() + 8.dp).padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Row(
                Modifier.shadow(10.dp, CircleShape).clip(CircleShape).background(p.glass).padding(horizontal = 18.dp, vertical = 11.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                Label("Tempat", type(16.sp, 800))
                b.scan.value?.let {
                    Spacer(Modifier.width(9.dp))
                    Label("membaca ${Fmt.number(it.left)} foto lagi", type(12.5.sp, 500, p.ink2))
                }
            }
            Spacer(Modifier.weight(1f))
            Box(Modifier.shadow(10.dp, CircleShape).clip(CircleShape).background(p.glass)) { RoundButton(Glyph.Search, "Cari", { app.push(Route.Search) }, icon = 21.dp) }
        }

        if (!places.isNullOrEmpty()) {
            Column(
                Modifier.align(Alignment.TopEnd).padding(top = insets.calculateTopPadding() + 66.dp, end = 12.dp).shadow(10.dp, RoundedCornerShape(24.dp)).clip(RoundedCornerShape(24.dp)).background(p.glass),
            ) {
                RoundButton(Glyph.Add, "Perbesar", { map.zoomBy(1.0) }, icon = 21.dp)
                RoundButton(Glyph.Remove, "Perkecil", { map.zoomBy(-1.0) }, icon = 21.dp)
                RoundButton(Glyph.Expand, "Tampilkan semua", {
                    group = null
                    journey.playing = false
                    map.showAll()
                }, icon = 21.dp)
                if (journey.trips.size > 1) RoundButton(Glyph.Route, if (journey.lines) "Sembunyikan jejak" else "Tampilkan jejak perjalanan", {
                    journey.lines = !journey.lines
                    if (journey.lines) app.overlays.say("Garis menghubungkan perjalanan sesuai urutan waktu", Glyph.Route)
                }, icon = 21.dp, color = if (journey.lines) p.accent else p.ink)
            }
            if (journey.trips.size > 1) Row(
                Modifier.align(Alignment.TopStart).padding(top = insets.calculateTopPadding() + 66.dp, start = 12.dp).shadow(10.dp, CircleShape)
                    .press("Putar perjalanan") {
                        if (journey.playing) group = null
                        journey.playing = !journey.playing
                    }.clip(CircleShape).background(if (journey.playing) p.accent else p.glass).padding(start = 13.dp, end = 17.dp, top = 10.dp, bottom = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val ink = if (journey.playing) p.onAccent else p.ink
                GlyphIcon(if (journey.playing) Glyph.Pause else Glyph.Play, ink, 17.dp, 1f)
                Spacer(Modifier.width(8.dp))
                Label(if (journey.playing) "Berhenti, ${journey.step + 1} dari ${journey.trips.size}" else "Putar perjalanan", type(13.5.sp, 700, ink))
            }
        }

        if (!places.isNullOrEmpty()) Box(
            Modifier.align(Alignment.BottomCenter).padding(bottom = card).padding(horizontal = 10.dp).fillMaxWidth()
                .shadow(20.dp, RoundedCornerShape(26.dp), ambientColor = Color(0x33000000), spotColor = Color(0x40000000)).clip(RoundedCornerShape(26.dp)).background(p.raised)
                .pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent() } },
        ) {
            AnimatedContent(group, transitionSpec = { ContentTransform(fadeIn(tween(200)), fadeOut(tween(120))) }, label = "kartu") { g ->
                if (g == null) CityCard(app, places!!, map, range) else GroupCard(app, g, places!!) {
                    journey.playing = false
                    group = null
                }
            }
        }
    }
}

@Composable
private fun CityCard(app: AppState, places: List<PlaceInfo>, map: MapState, range: TimeRange) {
    val p = palette
    Column(Modifier.padding(top = 12.dp, bottom = 14.dp)) {
        if (range.usable) TimeRangeBar(range, Modifier.padding(horizontal = 18.dp).padding(top = 4.dp, bottom = 2.dp))
        Row(Modifier.padding(start = 18.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Label("${Fmt.number(places.size)} tempat", type(15.5.sp, 800), Modifier.weight(1f))
            Box(Modifier.press("Lihat semua tempat") { app.push(Route.AllPlaces) }.padding(10.dp)) { Label("Lihat semua", type(13.5.sp, 700, p.accent)) }
        }
        LazyRow(contentPadding = PaddingValues(horizontal = 14.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            items(places.take(40), key = { it.id }) { c ->
                Column(Modifier.width(86.dp).press("${c.name}, ${c.count} foto") {
                    map.flyTo(Mercator.x(c.lon), Mercator.y(c.lat) + 100 / (256 * Math.pow(2.0, 9.4)), 9.4)
                }) {
                    Cover(app.backend.images, c.cover, Modifier.size(86.dp, 74.dp), 18.dp)
                    Label(c.name, type(13.sp, 700), Modifier.padding(start = 2.dp, top = 6.dp))
                    Label(Fmt.number(c.count), type(12.sp, 500, p.ink2), Modifier.padding(start = 2.dp))
                }
            }
        }
    }
}

@Composable
private fun GroupCard(app: AppState, g: Group, places: List<PlaceInfo>, close: () -> Unit) {
    val p = palette
    val reduce = LocalReduceMotion.current
    val near = remember(g) { nearestPlace(places, g.x, g.y) }
    val t by produceState(Timeline.Empty, g, app.backend.revision.value) { value = app.backend.timeline(Source.Photos(g.ids)) }
    val rects = remember(g) { HashMap<Long, Rect>() }
    val list = rememberLazyListState()
    var hidden by remember { mutableLongStateOf(-1L) }
    LaunchedEffect(t) { if (!t.isEmpty) app.sourceChanged(g, t) }
    val open = near?.let { { app.push(Route.Grid(if (g.ids.size > 900) Source.Place(it.id) else Source.Photos(g.ids), g.name ?: it.name)) } }
    Column(Modifier.padding(top = 8.dp, bottom = 14.dp)) {
        Row(Modifier.padding(start = 18.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Label(g.name ?: near?.name ?: "Di sekitar sini", type(15.5.sp, 800))
                Label("${Fmt.number(g.ids.size)} foto" + if (t.isEmpty) "" else "  ·  ${Fmt.yearSpan(t.days.last(), t.days.first())}", type(12.5.sp, 500, p.ink2))
            }
            if (open != null) Box(Modifier.press("Lihat semua") { open() }.padding(10.dp)) { Label("Lihat semua", type(13.5.sp, 700, p.accent)) }
            RoundButton(Glyph.Close, "Tutup", close, icon = 19.dp, color = p.ink2, side = 40.dp)
        }
        Spacer(Modifier.height(4.dp))
        LazyRow(Modifier.height(96.dp).fillMaxWidth(), list, PaddingValues(horizontal = 14.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            items(min(t.size, 400)) { i ->
                val id = t.ids[i]
                Box(
                    Modifier.size((96 * t.ratios[i].coerceIn(0.62f, 1.6f)).dp, 96.dp).graphicsLayer { alpha = if (hidden == id) 0f else 1f }
                        .onGloballyPositioned { rects[id] = it.boundsInRoot() }
                        .press("Buka foto") { app.openViewer(g, t, i, reduce, { x, _ -> rects[x]?.takeIf { it.width > 1f } }, { hidden = it }) },
                ) { Cover(app.backend.images, id, Modifier.fillMaxSize(), 12.dp) }
            }
        }
    }
}

@Composable
private fun MapCanvas(map: MapState, data: MapData, images: ImageSource, journey: Journey, modifier: Modifier, onPick: (List<Long>, Double, Double, Float) -> Unit) {
    val p = palette
    val d = LocalDensity.current
    val scope = rememberCoroutineScope()
    val tiles = remember(data, p.dark) { MapTiles(data, p, scope, Dispatchers.Default) }
    val picker = remember(data) { LabelPicker(data.labels) }
    val measurer = rememberTextMeasurer(400)
    val pick by rememberUpdatedState(onPick)
    val city = type(12.5.sp, 600, p.ink)
    val country = type(12.5.sp, 700, p.ink2)
    val badge = type(11.5.sp, 800, p.onAccent)
    val drawer = remember(map, data, images) { MapDrawer(map, data, images, picker) }
    SideEffect { drawer.style(p, measurer, city, country, badge) }
    Canvas(
        modifier.onSizeChanged { map.measure(Size(it.width.toFloat(), it.height.toFloat()), d.density) }
            .pointerInput(map) {
                mapGestures(map) { at ->
                    val hit = drawer.hit(at)
                    if (hit == null) pick(emptyList(), 0.0, 0.0, 1f) else pick(hit.ids, hit.x, hit.y, if (hit.ids.size > 1) 4f else 1f)
                }
            }
            .semantics { contentDescription = "Peta foto" },
    ) {
        if (map.size.width == 0f) return@Canvas
        tiles.draw(this, map.x, map.y, map.world)
        with(drawer) {
            place()
            labels()
            route(map, journey, p.accent)
            pins()
        }
    }
}

/** Lengkung antar perjalanan. */
private fun DrawScope.route(map: MapState, j: Journey, color: Color) {
    if (!j.lines && !j.playing) return
    val last = if (j.playing) j.step else j.trips.size - 1
    val path = androidx.compose.ui.graphics.Path()
    for (i in 1..min(last, j.trips.size - 1)) {
        val a = map.toScreen(Mercator.x(j.trips[i - 1].lon), Mercator.y(j.trips[i - 1].lat))
        val b = map.toScreen(Mercator.x(j.trips[i].lon), Mercator.y(j.trips[i].lat))
        val far = (b - a).getDistance()
        if (far < 14 * density || far > 40000) continue
        path.reset()
        path.moveTo(a.x, a.y)
        path.quadraticBezierTo((a.x + b.x) / 2 - (b.y - a.y) * .18f, (a.y + b.y) / 2 - kotlin.math.abs(b.x - a.x) * .16f, b.x, b.y)
        val now = j.playing && i == last
        val dash = when {
            now && j.grow < 1f -> floatArrayOf(far * 1.12f * j.grow, far * 3f)
            j.playing -> null
            else -> floatArrayOf(2 * density, 8 * density)
        }
        drawPath(path, color, if (j.playing && !now) .32f else .85f, Stroke(2.8f * density, cap = androidx.compose.ui.graphics.StrokeCap.Round, pathEffect = dash?.let { androidx.compose.ui.graphics.PathEffect.dashPathEffect(it) }))
    }
}

private class MapDrawer(val map: MapState, val data: MapData, val images: ImageSource, val picker: LabelPicker) {
    private lateinit var p: Palette
    private lateinit var measurer: TextMeasurer
    private lateinit var city: TextStyle
    private lateinit var country: TextStyle
    private lateinit var badge: TextStyle
    private val text = HashMap<String, TextLayoutResult>()
    private var dark: Palette? = null
    private val shown = ArrayList<Pair<Rect, Group>>()
    private var asked = 0

    fun style(p: Palette, m: TextMeasurer, city: TextStyle, country: TextStyle, badge: TextStyle) {
        if (dark != p) text.clear()
        dark = p
        this.p = p
        measurer = m
        this.city = city
        this.country = country
        this.badge = badge
    }

    private fun get(s: String, st: TextStyle) = text.getOrPut(s + st.fontWeight?.weight) { measurer.measure(s, st) }

    fun DrawScope.labels() {
        val world = map.world
        val halo = Stroke(3.2f * density, join = androidx.compose.ui.graphics.StrokeJoin.Round)
        for (i in picker.at(map.zoom)) {
            val l = data.labels[i]
            val at = map.toScreen(l.x, l.y)
            if (at.x < -200 * density || at.x > size.width + 60 * density || at.y < 0 || at.y > size.height) continue
            val a = ((map.zoom - l.zoom) / 0.5 + 0.55).toFloat().coerceIn(0.25f, 1f) * if (l.country) 0.85f else 1f
            val m = get(l.text, if (l.country) country else city)
            val o = if (l.country) Offset(at.x - m.size.width / 2, at.y - m.size.height / 2) else Offset(at.x + 7 * density, at.y - m.size.height / 2)
            val free = clear(if (l.country) o.x else at.x - 3 * density, o.y, o.x + m.size.width, o.y + m.size.height)
            if (free == 0f) continue
            drawText(m, p.land, o, a * free * 0.9f, drawStyle = halo)
            // Di Android, garis tepi tadi masih menempel pada teksnya kalau tidak dikembalikan.
            drawText(m, if (l.country) p.ink2 else p.ink, o, a * free, drawStyle = Fill)
            if (!l.country) drawCircle(p.ink2, 2.2f * density, at, a * free)
        }
    }

    /** Nama yang tertutup foto disembunyikan, dan memudar saat fotonya mendekat. */
    private fun DrawScope.clear(x0: Float, y0: Float, x1: Float, y1: Float): Float {
        var gap = Float.MAX_VALUE
        for (n in pins) {
            val r = n.at
            gap = minOf(gap, maxOf(maxOf(r.left - x1, x0 - r.right), maxOf(r.top - y1, y0 - r.bottom)))
        }
        return ((gap - 2 * density) / (6 * density)).coerceIn(0f, 1f)
    }

    private class Pin(val cover: Long, val count: Int, val at: Rect, val alpha: Float)

    private val pins = ArrayList<Pin>()

    fun DrawScope.pins() {
        images.tick.value
        for (n in pins) pin(n.cover, n.count, n.at, n.alpha)
    }

    fun DrawScope.place() {
        pins.clear()
        shown.clear()
        val levels = map.tree.levels
        val t = map.split
        val coarse = levels.getOrNull(map.level) ?: return
        val fine = if (t > 0f) levels.getOrNull(map.level + 1) else null
        val l = fine ?: coarse
        val side = 52 * density
        val margin = side
        val covers = ArrayList<Long>()
        // Pecahan yang bukan wakil induknya digambar lebih dulu, jadi tampak keluar dari baliknya.
        for (pass in 0..1) for (i in l.x.indices) {
            var x = l.x[i]
            var y = l.y[i]
            var main = true
            var count = l.count[i]
            if (fine != null) {
                val u = fine.parent[i]
                main = coarse.cover[u] == l.cover[i]
                x = coarse.x[u] + (x - coarse.x[u]) * t
                y = coarse.y[u] + (y - coarse.y[u]) * t
                if (t < 0.5f && main) count = coarse.count[u]
            }
            if (main != (pass == 1)) continue
            val at = map.toScreen(x, y)
            if (at.x < -margin || at.y < -margin || at.x > size.width + margin || at.y > size.height + margin) continue
            val grow = if (fine != null && !main) 0.55f + 0.45f * t.coerceIn(0f, 1.1f) else 1f
            val s = side * grow * if (count > 1) 1f else 0.86f
            val r = Rect(at.x - s / 2, at.y - s / 2, at.x + s / 2, at.y + s / 2)
            pins += Pin(l.cover[i], count, r, if (fine != null && !main) (t * 2f).coerceIn(0f, 1f) else 1f)
            covers += l.cover[i]
            if (fine == null) shown += r to Group(emptyList(), l.x[i], l.y[i]).also { index[it] = i }
        }
        val h = covers.hashCode()
        if (h != asked && covers.isNotEmpty()) {
            asked = h
            images.want(this@MapDrawer, covers.toLongArray(), ThumbSize.Medium)
        }
    }

    private val index = java.util.WeakHashMap<Group, Int>()

    private fun DrawScope.pin(cover: Long, count: Int, r: Rect, alpha: Float) {
        val b = 2.6f * density
        val rad = 15 * density * r.width / (52 * density)
        for (k in 3 downTo 1) drawRoundRect(Color.Black, Offset(r.left - b - k * density, r.top - b + k * 0.4f * density), Size(r.width + 2 * b + 2 * k * density, r.height + 2 * b + 1.6f * k * density), CornerRadius(rad + b + k * density), alpha = 0.055f * alpha)
        drawRoundRect(p.raised, Offset(r.left - b, r.top - b), Size(r.width + 2 * b, r.height + 2 * b), CornerRadius(rad + b), alpha = alpha)
        val th = images.peek(cover, ThumbSize.Medium)
        if (th == null) drawPlaceholder(0, p.blank, r, rad, alpha) else drawThumb(th, r, rad, alpha)
        if (count > 1) {
            val m = get(if (count > 9999) "${count / 1000} rb" else Fmt.number(count), badge)
            val h = m.size.height + 4 * density
            val w = maxOf(h, m.size.width + 11 * density)
            val o = Offset(r.right - w * 0.62f, r.top - h * 0.45f)
            drawRoundRect(p.raised, Offset(o.x - 1.6f * density, o.y - 1.6f * density), Size(w + 3.2f * density, h + 3.2f * density), CornerRadius(h), alpha = alpha)
            drawRoundRect(p.accent, o, Size(w, h), CornerRadius(h / 2), alpha = alpha)
            drawText(m, topLeft = Offset(o.x + (w - m.size.width) / 2, o.y + (h - m.size.height) / 2), alpha = alpha)
        }
    }

    fun hit(at: Offset): Group? {
        val (_, g) = shown.lastOrNull { it.first.inflate(it.first.width * 0.12f).contains(at) } ?: return null
        val l = map.tree.levels[map.level]
        val i = index[g] ?: return null
        return Group(map.tree.order.copyOfRange(l.start[i], l.start[i] + l.count[i]).toList(), l.x[i], l.y[i])
    }
}

private suspend fun PointerInputScope.mapGestures(map: MapState, onTap: (Offset) -> Unit) {
    var lastTap = 0L
    awaitEachGesture {
        val down = awaitFirstDown()
        map.stop()
        val tracker = VelocityTracker()
        tracker.addPosition(down.uptimeMillis, down.position)
        var total = Offset.Zero
        var moved = false
        var pinched = false
        var span = 0f
        var mid = down.position
        var lastTime = 0L
        var speed = 0f
        val slide = down.uptimeMillis - lastTap < 280
        while (true) {
            val e = awaitPointerEvent()
            val fingers = e.changes.filter { it.pressed }
            if (fingers.isEmpty()) {
                val c = e.changes.first()
                if (!moved && !pinched) {
                    if (slide) {
                        map.zoomBy(1.4, c.position)
                        lastTap = 0L
                    } else {
                        lastTap = c.uptimeMillis
                        onTap(c.position)
                    }
                }
                break
            }
            if (fingers.size >= 2) {
                val (a, b) = fingers
                val s = hypot(a.position.x - b.position.x, a.position.y - b.position.y).coerceAtLeast(1f)
                val c = (a.position + b.position) / 2f
                if (pinched && span > 0f) {
                    map.drag(c - mid)
                    map.pinch(s / span, c)
                    val dt = (a.uptimeMillis - lastTime).coerceAtLeast(1L) / 1000f
                    speed = speed * 0.5f + log2(s / span) / dt * 0.5f
                } else {
                    tracker.resetTracking()
                }
                lastTime = a.uptimeMillis
                pinched = true
                span = s
                mid = c
                tracker.addPosition(a.uptimeMillis, c)
            } else {
                val c = fingers.first()
                if (span > 0f) {
                    // Satu jari baru terangkat, jangan sampai peta melompat.
                    span = 0f
                    tracker.resetTracking()
                    tracker.addPosition(c.uptimeMillis, c.position)
                    c.consume()
                    continue
                }
                total += c.positionChange()
                tracker.addPosition(c.uptimeMillis, c.position)
                if (moved || pinched) {
                    if (slide && !pinched) map.pinch(Math.pow(2.0, c.positionChange().y / 110.0 / density).toFloat(), down.position) else map.drag(c.positionChange())
                    if (!pinched) speed = 0f
                } else if (total.getDistance() > viewConfiguration.touchSlop) {
                    moved = true
                }
            }
            e.changes.forEach { it.consume() }
        }
        val v = tracker.calculateVelocity()
        if (moved && !slide || pinched) map.fling(Offset(v.x, v.y), speed, mid)
    }
}

@Composable
fun AllPlacesScreen(app: AppState, insets: PaddingValues, onBack: () -> Unit) {
    val b = app.backend
    var places by remember { mutableStateOf<List<PlaceInfo>>(emptyList()) }
    LaunchedEffect(b.revision.value) { places = b.places() }
    val groups = remember(places) { places.groupBy { if (it.country == "Indonesia") it.region else it.country }.toList().sortedByDescending { (_, v) -> v.sumOf { it.count } } }
    Column(Modifier.fillMaxSize().background(palette.background)) {
        PlainHeader("Semua tempat", insets, onBack)
        LazyColumn(contentPadding = PaddingValues(bottom = insets.calculateBottomPadding() + 30.dp)) {
            for ((name, list) in groups) {
                item(key = name) { Label(name, type(18.sp, 800), Modifier.padding(start = 20.dp, top = 20.dp, bottom = 6.dp)) }
                items(list, key = { it.id }) { c ->
                    Row(Modifier.fillMaxWidth().press(c.name, scale = 0.985f) { app.push(Route.Grid(Source.Place(c.id), c.name)) }.padding(horizontal = 20.dp, vertical = 7.dp), verticalAlignment = Alignment.CenterVertically) {
                        Cover(b.images, c.cover, Modifier.size(58.dp), 16.dp)
                        Column(Modifier.padding(start = 14.dp).weight(1f)) {
                            Label(c.name, type(15.5.sp, 700))
                            Label("${Fmt.number(c.count)} foto", type(13.sp, 500, palette.ink2))
                        }
                        GlyphIcon(Glyph.Forward, palette.ink3, 18.dp)
                    }
                }
            }
        }
    }
}
