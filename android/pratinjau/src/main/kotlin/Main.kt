import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ComposeScene
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.toComposeImageBitmap
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerId
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.unit.Density
import androidx.compose.ui.text.platform.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import java.io.File
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image
import org.jetbrains.skia.Surface
import org.jetbrains.skia.SamplingMode
import site.potretku.ui.*

const val W = 1080
const val H = 2400
const val DP = 2.75f

/** Panggung uji: menggambar layar di memori, menjalankan jam sendiri, dan meniru jari. */
@OptIn(ExperimentalComposeUiApi::class)
class Stage(val out: File, content: @Composable () -> Unit) {
    private val scene = ComposeScene(density = Density(DP)).also {
        it.constraints = Constraints.fixed(W, H)
        it.setContent(content)
    }
    private val surface = Surface.makeRasterN32Premul(W, H)
    private var now = 0L
    val times = ArrayList<Double>()

    fun frames(n: Int) = repeat(n) {
        now += 16_666_667
        val t = System.nanoTime()
        scene.render(surface.canvas, now)
        times += (System.nanoTime() - t) / 1e6
    }

    fun shot(name: String) {
        now += 16_666_667
        scene.render(surface.canvas, now)
        val img = surface.makeImageSnapshot()
        val s = Surface.makeRasterN32Premul(W / 2, H / 2)
        s.canvas.scale(0.5f, 0.5f)
        s.canvas.drawImageRect(img, org.jetbrains.skia.Rect.makeWH(W.toFloat(), H.toFloat()), org.jetbrains.skia.Rect.makeWH(W.toFloat(), H.toFloat()), SamplingMode.MITCHELL, null, true)
        File(out, "$name.png").writeBytes(s.makeImageSnapshot().encodeToData(EncodedImageFormat.PNG)!!.bytes)
        img.close()
    }

    private fun send(type: PointerEventType, vararg p: Pair<Offset, Boolean>) = scene.sendPointerEvent(
        type,
        p.mapIndexed { i, (o, down) -> ComposeScene.Pointer(PointerId(i + 1L), o * DP, down, PointerType.Touch) },
        timeMillis = now / 1_000_000,
    )

    /** Semua posisi dalam dp. */
    fun tap(x: Float, y: Float) {
        send(PointerEventType.Press, Offset(x, y) to true)
        frames(2)
        send(PointerEventType.Release, Offset(x, y) to false)
        frames(1)
    }

    fun drag(x0: Float, y0: Float, x1: Float, y1: Float, steps: Int = 12, hold: Int = 0, release: Boolean = true, mid: (Int) -> Unit = {}) {
        send(PointerEventType.Press, Offset(x0, y0) to true)
        frames(1)
        repeat(hold) { Thread.sleep(17); frames(1) }
        for (i in 1..steps) {
            val k = i / steps.toFloat()
            send(PointerEventType.Move, Offset(x0 + (x1 - x0) * k, y0 + (y1 - y0) * k) to true)
            frames(1)
            mid(i)
        }
        if (release) send(PointerEventType.Release, Offset(x1, y1) to false)
        frames(1)
    }

    fun release(x: Float, y: Float) = send(PointerEventType.Release, Offset(x, y) to false)

    fun pinch(cx: Float, cy: Float, from: Float, to: Float, steps: Int = 14, mid: (Int) -> Unit = {}) {
        fun at(s: Float) = Offset(cx, cy - s / 2) to Offset(cx, cy + s / 2)
        val (a, b) = at(from)
        send(PointerEventType.Press, a to true)
        send(PointerEventType.Press, a to true, b to true)
        frames(1)
        for (i in 1..steps) {
            val (p, q) = at(from + (to - from) * i / steps)
            send(PointerEventType.Move, p to true, q to true)
            frames(1)
            mid(i)
        }
        val (p, q) = at(to)
        send(PointerEventType.Release, p to false, q to true)
        send(PointerEventType.Release, q to false)
        frames(1)
    }

    fun close() = scene.close()
}

/** Gambar contoh dari sebuah folder, tidak ikut masuk repo. */
class SampleImages(val dir: File, val count: Int) : ImageSource {
    override val tick = mutableIntStateOf(0)
    val files = dir.listFiles()!!.filter { it.extension in setOf("webp", "jpg", "png") }.sorted()
    private val raw = files.map { Image.makeFromEncoded(it.readBytes()) }
    val ratios = raw.map { it.width.toFloat() / it.height }
    private val cache = HashMap<Pair<Int, ThumbSize>, Thumb>()
    fun picture(id: Long) = raw[file(id)]
    fun file(id: Long) = (id * 7919 % raw.size).toInt()
    private fun scaled(i: Image, short: Int): ImageBitmap {
        val k = short / minOf(i.width, i.height).toFloat()
        val s = Surface.makeRasterN32Premul((i.width * k).toInt().coerceAtLeast(1), (i.height * k).toInt().coerceAtLeast(1))
        s.canvas.drawImageRect(i, org.jetbrains.skia.Rect.makeWH(i.width.toFloat(), i.height.toFloat()), org.jetbrains.skia.Rect.makeWH(s.width.toFloat(), s.height.toFloat()), SamplingMode.MITCHELL, null, true)
        return s.makeImageSnapshot().toComposeImageBitmap()
    }
    override fun peek(id: Long, size: ThumbSize): Thumb? = cache.getOrPut(file(id) to size) { Thumb(scaled(raw[file(id)], size.px)) }
    override fun want(owner: Any, ids: LongArray, size: ThumbSize) = Unit
    override suspend fun thumb(id: Long, size: ThumbSize) = peek(id, size)
    override suspend fun full(id: Long, maxPx: Int): ImageBitmap = raw[file(id)].toComposeImageBitmap()
    override suspend fun region(id: Long, part: Rect, maxPx: Int): ImageBitmap? = null
}

fun sampleTimeline(images: SampleImages, n: Int, today: Int): Timeline {
    val r = java.util.Random(4)
    val days = IntArray(n)
    val places = IntArray(n)
    var d = today
    var left = 6
    var place = 1
    for (i in 0 until n) {
        if (left-- == 0) {
            d -= 1 + if (r.nextInt(3) == 0) r.nextInt(16) else 0
            left = 1 + r.nextInt(if (r.nextInt(4) == 0) 26 else 7)
            place = r.nextInt(7)
        }
        days[i] = d
        places[i] = place
    }
    return Timeline(
        LongArray(n) { it + 1L }, LongArray(n) { it + 1L }, days, IntArray(n) { 4000 + r.nextInt(90000) }, IntArray(n) { 0xFF8A8478.toInt() }, places,
        FloatArray(n) { images.ratios[images.file(it + 1L)] }, ByteArray(n) { (if (r.nextInt(11) == 0) 1 else 0 or (if (r.nextInt(14) == 0) 2 else 0) or (if (r.nextInt(17) == 0) 4 else 0)).toByte() },
    )
}

val jakarta = FontFamily(
    *listOf(400, 500, 600, 700, 800).map { w -> Font(File(System.getenv("POTRETKU_FONT") ?: "/tmp/pjs-$w.ttf"), FontWeight(w)) }.toTypedArray(),
)

fun main(args: Array<String>) {
    val out = File(args.getOrElse(0) { "/tmp/pratinjau" }).also { it.mkdirs() }
    val images = SampleImages(File(System.getenv("POTRETKU_CONTOH") ?: error("Isi POTRETKU_CONTOH dengan folder foto contoh")), 20000)
    val only = args.getOrNull(1)
    scenes(out, images).filter { only == null || it.key in only.split(",") }.forEach { (n, f) ->
        val t = System.nanoTime()
        // Compose juga bekerja di utas tampilan milik Java. Kalau digambar dari utas lain, keduanya bisa saling menunggu selamanya.
        lateinit var s: Stage
        javax.swing.SwingUtilities.invokeAndWait { s = f() }
        val d = s.times.drop(5).sorted()
        println("%-12s %5.0f ms, frame tengah %.1f ms, p95 %.1f ms".format(n, (System.nanoTime() - t) / 1e6, d[d.size / 2], d[(d.size * 0.95).toInt()]))
        s.close()
    }
}
