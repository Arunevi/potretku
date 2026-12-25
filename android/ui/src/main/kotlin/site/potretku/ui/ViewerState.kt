package site.potretku.ui

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.animate
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Potongan tajam yang ditumpuk di atas foto saat di-zoom. [part] dalam pecahan 0 sampai 1. */
class Detail(val id: Long, val part: Rect, val thumb: Thumb)

/**
 * Keadaan penampil layar penuh. Semua gerak berupa pegas yang bisa disela jari kapan saja,
 * termasuk saat foto sedang terbang kembali ke grid.
 */
@Stable
class ViewerState(
    timeline: Timeline,
    start: Int,
    private val scope: CoroutineScope,
    private val images: ImageSource,
    private val cell: (Long, Boolean) -> Rect?,
    private val onHide: (Long) -> Unit,
    private val onClosed: () -> Unit,
    private val reduceMotion: Boolean = false,
) {
    var timeline by mutableStateOf(timeline)
        private set
    var index by mutableIntStateOf(start.coerceIn(0, max(0, timeline.size - 1)))
        private set
    var size by mutableStateOf(Size.Zero)

    var page by mutableFloatStateOf(0f)
        private set
    var zoom by mutableFloatStateOf(1f)
        private set
    var pan by mutableStateOf(Offset.Zero)
        private set
    var pull by mutableStateOf(Offset.Zero)
        private set
    var info by mutableFloatStateOf(0f)
        private set
    var chrome by mutableStateOf(true)
    var faces by mutableStateOf(FaceMode.Off)

    /** 0 di grid, 1 di layar penuh. */
    var open by mutableFloatStateOf(0f)
        private set
    private var origin by mutableStateOf<Rect?>(null)
    private var leaving by mutableStateOf<Rect?>(null)
    var closing by mutableStateOf(false)
        private set

    val sharp = mutableStateMapOf<Long, Thumb>()
    var detail by mutableStateOf<Detail?>(null)
        private set

    private var opening: Job? = null
    private var paging: Job? = null
    private var zooming: Job? = null
    private var pulling: Job? = null
    private var informing: Job? = null
    private var loading: Job? = null
    private var detailing: Job? = null

    val id get() = if (timeline.isEmpty) -1L else timeline.ids[index]
    val settled get() = open == 1f && !closing && page == 0f
    private val gap get() = size.width * 0.06f

    private fun <T> spec(s: AnimationSpec<T>) = motion(reduceMotion, s)

    fun enter() {
        val r = cell(id, true)
        origin = r
        onHide(id)
        load()
        opening = scope.launch {
            animate(0f, 1f, 0f, spec(pegas(330f, if (r == null) 1f else 0.88f, 0.001f))) { v, _ -> open = v }
            open = 1f
            onHide(-1L)
        }
    }

    /** Ruang untuk foto. Panel info mendorongnya ke atas. */
    fun fit(i: Int): Rect {
        val h = size.height * (1f - INFO * info.coerceIn(0f, 1f))
        val ratio = timeline.ratios[i].coerceIn(0.05f, 20f)
        val w = min(size.width, h * ratio)
        val hh = w / ratio
        return Rect(Offset((size.width - w) / 2, (h - hh) / 2), Size(w, hh))
    }

    /** Letak foto ke-[i] di layar saat ini. */
    fun rectOf(i: Int): Rect {
        val f = fit(i)
        if (i != index) return f.translate((i - index) * (size.width + gap) + page, 0f)
        val shrink = 1f - min(0.42f, abs(pull.y) / max(1f, size.height) * 0.62f)
        val s = zoom * shrink
        val c = f.center + pan + pull + Offset(page, 0f)
        val free = Rect(c - Offset(f.width * s / 2, f.height * s / 2), Size(f.width * s, f.height * s))
        val from = (if (closing) leaving else origin) ?: return if (open == 1f) free else {
            val k = 0.92f + 0.08f * open
            Rect(free.center - Offset(free.width * k / 2, free.height * k / 2), Size(free.width * k, free.height * k))
        }
        return if (open == 1f) free else lerp(from, free, open)
    }

    val backdrop: Float
        get() = (1f - abs(pull.y) / max(1f, size.height * 0.5f)).coerceIn(0f, 1f) * open.coerceIn(0f, 1f)

    /** Tombol dan judul ikut memudar saat foto ditarik. */
    val chromeAlpha: Float get() = (1f - abs(pull.y) / max(1f, size.height * 0.12f)).coerceIn(0f, 1f) * ((open - 0.4f) / 0.6f).coerceIn(0f, 1f)
    val corner: Float get() = max((1f - open.coerceIn(0f, 1f)) * 7f, min(18f, abs(pull.y) / 22f))

    fun alphaOf(i: Int): Float = if (i == index && origin == null && !closing || i == index && closing && leaving == null) open.coerceIn(0f, 1f) else 1f

    // --- Menutup ---

    fun close(velocity: Offset = Offset.Zero) {
        if (closing) return
        // Letak sekarang menjadi titik berangkat, jadi tarikan jari tidak melompat.
        leaving = cell(id, true)
        closing = true
        onHide(id)
        listOf(paging, zooming, pulling, informing, opening).forEach { it?.cancel() }
        opening = scope.launch {
            if (page != 0f) launch { animate(page, 0f, 0f, spec(pegas(500f, 1f))) { v, _ -> page = v } }
            if (info != 0f) launch { animate(info, 0f, 0f, spec(pegas(500f, 1f))) { v, _ -> info = v } }
            val push = (velocity.y / max(1f, size.height)).coerceIn(0f, 6f) * 0.5f
            animate(open, 0f, -push, spec(pegas(340f, 0.96f, 0.002f))) { v, _ -> open = v }
            open = 0f
            onHide(-1L)
            onClosed()
        }
    }

    /** Disentuh saat menutup: foto kembali membesar. */
    fun reopen() {
        if (!closing) return
        opening?.cancel()
        origin = leaving
        closing = false
        opening = scope.launch {
            launch { settlePull(Offset.Zero) }
            launch { animateZoom(1f, Offset.Zero) }
            animate(open, 1f, 0f, spec(pegas(330f, 0.9f, 0.001f))) { v, _ -> open = v }
            open = 1f
            onHide(-1L)
        }
    }

    // --- Pindah foto ---

    fun holdPage() = paging?.cancel()

    fun dragPage(dx: Float) {
        val atEnd = page + dx > 0 && index == 0 || page + dx < 0 && index == timeline.size - 1
        page += if (atEnd) dx * 0.35f else dx
    }

    fun releasePage(vx: Float) {
        val w = size.width + gap
        val step = when {
            page < -w * 0.4f || page < 0 && vx < -500f -> 1
            page > w * 0.4f || page > 0 && vx > 500f -> -1
            else -> 0
        }
        if (step != 0 && index + step in 0 until timeline.size) {
            index += step
            page += step * w
            zoom = 1f
            pan = Offset.Zero
            detail = null
            load()
        }
        paging = scope.launch { animate(page, 0f, vx, spec(pegas(280f, 1f, 0.5f))) { v, _ -> page = v } }
    }

    fun step(d: Int) {
        if (index + d !in 0 until timeline.size) return
        paging?.cancel()
        index += d
        page += d * (size.width + gap)
        zoom = 1f
        pan = Offset.Zero
        detail = null
        load()
        paging = scope.launch { animate(page, 0f, 0f, spec(pegas(280f, 1f, 0.5f))) { v, _ -> page = v } }
    }

    fun jumpTo(id: Long) = jump(timeline.indexOf(id))

    fun jump(to: Int) {
        if (to == index || to !in 0 until timeline.size) return
        paging?.cancel()
        index = to
        page = 0f
        zoom = 1f
        pan = Offset.Zero
        detail = null
        load()
    }

    /** Isi berubah, misalnya foto dibuang. Benar kalau masih ada yang bisa ditampilkan. */
    fun submit(next: Timeline): Boolean {
        val now = id
        if (next.isEmpty) return false
        val at = next.indexOf(now)
        val i = if (at >= 0) at else min(index, next.size - 1)
        timeline = next
        index = i
        if (at < 0) {
            zoom = 1f
            pan = Offset.Zero
            detail = null
            page = size.width * 0.25f
            paging?.cancel()
            paging = scope.launch { animate(page, 0f, 0f, spec(pegas(280f, 1f, 0.5f))) { v, _ -> page = v } }
        }
        load()
        return true
    }

    // --- Zoom ---

    fun holdZoom() {
        zooming?.cancel()
        detailing?.cancel()
    }

    private fun bound(z: Float, p: Offset): Offset {
        val f = fit(index)
        val h = size.height * (1f - INFO * info)
        val mx = max(0f, (f.width * z - size.width) / 2)
        val my = max(0f, (f.height * z - h) / 2)
        return Offset(p.x.coerceIn(-mx, mx), p.y.coerceIn(-my, my))
    }

    fun pinch(factor: Float, at: Offset, move: Offset) {
        val next = (zoom * factor).coerceIn(0.4f, 14f)
        val k = next / zoom
        val c = fit(index).center
        pan = (at - c) - (at - c - pan) * k + move
        zoom = next
    }

    /** Menggeser foto yang sedang di-zoom. Mengembalikan sisa gerak mendatar yang mentok di tepi. */
    fun dragPan(d: Offset): Float {
        val want = pan + d
        val ok = bound(zoom, want)
        pan = Offset(ok.x, ok.y + (want.y - ok.y) * 0.4f)
        return want.x - ok.x
    }

    fun releaseZoom(velocity: Offset = Offset.Zero) {
        if (zoom < 0.8f) {
            pull += pan
            close()
            return
        }
        val z = if (zoom < 1.03f) 1f else min(zoom, 10f)
        zooming = scope.launch {
            animateZoom(z, bound(z, if (z == 1f) Offset.Zero else pan + velocity * 0.12f))
            sharpen()
        }
    }

    fun toggleZoom(at: Offset) {
        holdZoom()
        val f = fit(index)
        val z = if (zoom > 1.05f) 1f else max(2.4f, max(size.width / f.width, size.height / f.height)).coerceAtMost(5f)
        val c = f.center
        val k = z / zoom
        val p = if (z == 1f) Offset.Zero else bound(z, (at - c) - (at - c - pan) * k)
        if (z > 1f) chrome = false
        zooming = scope.launch {
            animateZoom(z, p)
            sharpen()
        }
    }

    private suspend fun animateZoom(z: Float, p: Offset) {
        val z0 = zoom
        val p0 = pan
        animate(0f, 1f, 0f, spec(pegas(300f, 0.95f, 0.001f))) { t, _ ->
            zoom = z0 + (z - z0) * t
            pan = p0 + (p - p0) * t
        }
        zoom = z
        pan = p
    }

    fun resetZoom() {
        holdZoom()
        zooming = scope.launch { animateZoom(1f, Offset.Zero) }
    }

    private fun sharpen() {
        detailing?.cancel()
        if (zoom < 1.35f || timeline.isVideo(index)) return
        detailing = scope.launch {
            delay(60)
            val r = rectOf(index)
            val pad = 0.15f
            val part = Rect(
                ((-r.left) / r.width - pad / zoom).coerceIn(0f, 1f), ((-r.top) / r.height - pad / zoom).coerceIn(0f, 1f),
                ((size.width - r.left) / r.width + pad / zoom).coerceIn(0f, 1f), ((size.height - r.top) / r.height + pad / zoom).coerceIn(0f, 1f),
            )
            if (part.width <= 0f || part.height <= 0f) return@launch
            val at = id
            val b = images.region(at, part, (max(size.width, size.height) * 1.3f).toInt()) ?: return@launch
            if (at == id) detail = Detail(at, part, Thumb(b))
        }
    }

    // --- Tarik ke bawah dan panel info ---

    fun holdPull() {
        pulling?.cancel()
        // Tempatnya di grid kosong selama fotonya di tangan.
        cell(id, true)
        onHide(id)
    }

    fun dragPull(d: Offset) {
        pull += d
    }

    private suspend fun settlePull(v: Offset) {
        val from = pull
        val s = max(1f, from.getDistance())
        animate(0f, 1f, -v.y / s * 0.2f, spec(pegas(360f, 0.92f, 0.001f))) { t, _ -> pull = from * (1f - t) }
        pull = Offset.Zero
    }

    fun releasePull(v: Offset) {
        if (pull.y > size.height * 0.12f || v.y > 900f) close(v) else pulling = scope.launch {
            settlePull(v)
            onHide(-1L)
        }
    }

    fun holdInfo() = informing?.cancel()

    fun dragInfo(dy: Float) {
        info = (info - dy / max(1f, size.height * INFO)).coerceIn(0f, 1.04f)
    }

    fun releaseInfo(vy: Float) = showInfo(if (abs(vy) > 500f) vy < 0 else info > 0.45f, -vy / max(1f, size.height * INFO))

    fun showInfo(on: Boolean, v: Float = 0f) {
        informing?.cancel()
        if (on) chrome = true
        informing = scope.launch { animate(info, if (on) 1f else 0f, v, spec(pegas(300f, 0.95f, 0.001f))) { x, _ -> info = x } }
    }

    /** Tombol Kembali: info dulu, lalu zoom, lalu tutup. */
    fun back() {
        when {
            faces == FaceMode.Draw -> faces = FaceMode.Off
            info > 0.5f -> showInfo(false)
            zoom > 1.02f -> resetZoom()
            else -> close()
        }
    }

    private fun load() {
        loading?.cancel()
        loading = scope.launch {
            val px = max(size.width, size.height).toInt().coerceAtLeast(1600)
            for (d in intArrayOf(0, 1, -1)) {
                val i = index + d
                if (i !in 0 until timeline.size || sharp.containsKey(timeline.ids[i])) continue
                val at = timeline.ids[i]
                images.full(at, px)?.let { sharp[at] = Thumb(it) }
            }
            val keep = (index - 2..index + 2).mapNotNull { timeline.ids.getOrNull(it) }.toSet()
            sharp.keys.filter { it !in keep }.forEach(sharp::remove)
        }
    }

    companion object {
        const val INFO = 0.54f
    }
}
