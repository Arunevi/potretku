package site.potretku.ui

import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.ImageBitmapConfig
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.PaintingStyle
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.PI
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** Proyeksi peta web: seluruh dunia menjadi 0 sampai 1 di kedua sumbu. */
object Mercator {
    fun x(lon: Double) = lon / 360 + 0.5
    fun y(lat: Double): Double {
        val s = sin(Math.toRadians(lat.coerceIn(-85.05, 85.05)))
        return 0.5 - ln((1 + s) / (1 - s)) / (4 * PI)
    }
}

class PlaceLabel(val text: String, val x: Double, val y: Double, val zoom: Float, val country: Boolean)

/** Isi peta.bin, dibuat oleh alat/buat_peta.py. Bentuknya baru dibaca saat ubinnya digambar. */
class MapData(private val bytes: ByteArray) {
    private class Shape(val points: IntArray, val left: Int, val top: Int, val right: Int, val bottom: Int)
    private class Layer(val kind: Int, val shapes: List<Shape>)

    private val far: List<Layer>
    private val cells = HashMap<Int, IntArray>()
    private val body: Int
    val labels: List<PlaceLabel>
    private val cache = object : LinkedHashMap<Int, List<Layer>>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: Map.Entry<Int, List<Layer>>) = size > 14
    }

    init {
        val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        require(b.getInt() == 0x31505450) { "peta.bin rusak" }
        val farLen = b.getInt()
        val cellCount = b.getInt()
        val bodyLen = b.getInt()
        val labelCount = b.getInt()
        b.getInt()
        far = layers(24, 24 + farLen)
        b.position(24 + farLen)
        repeat(cellCount) {
            val x = b.getShort().toInt()
            val y = b.getShort().toInt()
            cells[y * CELLS + x] = intArrayOf(b.getInt(), b.getInt())
        }
        body = b.position()
        b.position(body + bodyLen)
        labels = List(labelCount) {
            val country = b.get().toInt() == 0
            val zoom = b.getFloat()
            val x = b.getInt() / Q
            val y = b.getInt() / Q
            val n = ByteArray(b.get().toInt() and 0xFF).also(b::get)
            PlaceLabel(String(n, Charsets.UTF_8), x, y, zoom, country)
        }.let { all ->
            // Pulau jauh ikut membawa nama negaranya, misalnya "Australia" di selatan Jawa. Cukup satu nama per negara.
            val main = all.filter { it.country }.groupBy { it.text }.mapValues { e -> e.value.minBy { it.zoom } }
            all.filter { !it.country || main[it.text] === it }
        }
    }

    private fun layers(from: Int, to: Int): List<Layer> {
        var p = from
        fun varint(): Int {
            var v = 0
            var s = 0
            while (true) {
                val c = bytes[p++].toInt()
                v = v or ((c and 127) shl s)
                if (c >= 0) return (v ushr 1) xor -(v and 1)
                s += 7
            }
        }

        val out = ArrayList<Layer>()
        while (p < to) {
            val kind = bytes[p].toInt()
            val n = ByteBuffer.wrap(bytes, p + 1, 4).order(ByteOrder.LITTLE_ENDIAN).getInt()
            p += 5
            out += Layer(kind, List(n) {
                val pts = IntArray(varint() * 2)
                var x = 0
                var y = 0
                var l = Int.MAX_VALUE
                var t = Int.MAX_VALUE
                var r = Int.MIN_VALUE
                var bt = Int.MIN_VALUE
                for (i in pts.indices step 2) {
                    x += varint()
                    y += varint()
                    pts[i] = x
                    pts[i + 1] = y
                    l = min(l, x)
                    r = max(r, x)
                    t = min(t, y)
                    bt = max(bt, y)
                }
                Shape(pts, l, t, r, bt)
            })
        }
        return out
    }

    private fun layersAt(z: Int, x: Int, y: Int): List<Layer> {
        if (z < CELL_ZOOM) return far
        val k = (y shr (z - CELL_ZOOM)) * CELLS + (x shr (z - CELL_ZOOM))
        synchronized(cache) { cache[k]?.let { return it } }
        val c = cells[k]
        val l = if (c == null) emptyList() else layers(body + c[0], body + c[0] + c[1])
        synchronized(cache) { cache[k] = l }
        return l
    }

    /** Menggambar satu ubin. Dipanggil di luar utas tampilan. */
    fun render(z: Int, x: Int, y: Int, p: Palette): ImageBitmap {
        val image = ImageBitmap(TILE, TILE, ImageBitmapConfig.Argb8888, false)
        val canvas = Canvas(image)
        val fill = Paint().apply { isAntiAlias = true }
        val line = Paint().apply {
            isAntiAlias = true
            style = PaintingStyle.Stroke
            strokeCap = StrokeCap.Round
            strokeJoin = StrokeJoin.Round
        }
        fill.color = p.sea
        canvas.drawRect(Rect(0f, 0f, TILE.toFloat(), TILE.toFloat()), fill)
        val span = Q / (1 shl z)
        val k = (TILE / span).toFloat()
        val ox = x * span
        val oy = y * span
        val pad = 12 / k
        val l = ox - pad
        val t = oy - pad
        val r = ox + span + pad
        val b = oy + span + pad
        for (layer in layersAt(z, x, y)) {
            val width = when (layer.kind) {
                SHORE -> 1.6f
                COUNTRY -> if (z < 5) 1.6f else 2.6f
                PROVINCE -> if (z < 5) 0f else 1.5f
                ROAD -> if (z < 6) 0f else (1.6f + (z - 6) * 0.9f).coerceAtMost(6f)
                LANE -> if (z < 8) 0f else (1.2f + (z - 8) * 0.8f).coerceAtMost(4f)
                RIVER -> if (z < 6) 0f else 1.8f
                TOWN -> if (z < 7) 0f else -1f
                else -> -1f
            }
            if (width == 0f) continue
            val closed = layer.kind == LAND || layer.kind == LAKE || layer.kind == TOWN
            val path = Path()
            path.fillType = PathFillType.EvenOdd
            var any = false
            for (s in layer.shapes) {
                if (s.right < l || s.left > r || s.bottom < t || s.top > b) continue
                any = true
                val pts = s.points
                // Titik yang jaraknya kurang dari setengah piksel dilewati.
                var px = ((pts[0] - ox) * k).toFloat()
                var py = ((pts[1] - oy) * k).toFloat()
                path.moveTo(px, py)
                var i = 2
                while (i < pts.size) {
                    val nx = ((pts[i] - ox) * k).toFloat()
                    val ny = ((pts[i + 1] - oy) * k).toFloat()
                    if (i == pts.size - 2 || kotlin.math.abs(nx - px) + kotlin.math.abs(ny - py) > 0.7f) {
                        path.lineTo(nx, ny)
                        px = nx
                        py = ny
                    }
                    i += 2
                }
                if (closed) path.close()
            }
            if (!any) continue
            val color = when (layer.kind) {
                LAND -> p.land
                LAKE -> p.sea
                TOWN -> p.town
                SHORE, RIVER -> p.shore
                ROAD, LANE -> p.road
                else -> p.border
            }
            if (width < 0f) {
                fill.color = color
                canvas.drawPath(path, fill)
            } else {
                line.color = color
                line.strokeWidth = width
                canvas.drawPath(path, line)
            }
        }
        image.prepareToDraw()
        return image
    }

    companion object {
        const val TILE = 512
        const val MAX_TILE_ZOOM = 12
        private const val Q = 4194304.0
        private const val CELL_ZOOM = 5
        private const val CELLS = 32
        private const val LAND = 0
        private const val LAKE = 1
        private const val TOWN = 2
        private const val SHORE = 3
        private const val COUNTRY = 4
        private const val PROVINCE = 5
        private const val ROAD = 6
        private const val LANE = 7
        private const val RIVER = 8
    }
}

/** Ubin peta yang digambar di latar belakang. Selama belum siap, ubin tingkat lain dipakai dulu. */
@Stable
class MapTiles(private val data: MapData, private val palette: Palette, private val scope: CoroutineScope, private val worker: CoroutineDispatcher) {
    private val tick = mutableIntStateOf(0)
    private val busy = HashSet<Long>()
    private var wanted: List<Long> = emptyList()
    private val tiles = object : LinkedHashMap<Long, ImageBitmap>(64, 0.75f, true) {
        override fun removeEldestEntry(eldest: Map.Entry<Long, ImageBitmap>) = size > 70
    }

    private fun key(z: Int, x: Int, y: Int) = (z.toLong() shl 40) or (x.toLong() shl 20) or y.toLong()

    /** [cx], [cy] titik tengah layar dalam proyeksi, [world] lebar dunia dalam piksel. */
    fun draw(scope: DrawScope, cx: Double, cy: Double, world: Double) = with(scope) {
        tick.intValue
        drawRect(palette.sea)
        val z = (ln(world / MapData.TILE) / ln(2.0)).roundToInt().coerceIn(1, MapData.MAX_TILE_ZOOM)
        val n = 1 shl z
        val s = world / n
        val left = size.width / 2 - cx * world
        val top = size.height / 2 - cy * world
        val x0 = floor(-left / s).toInt().coerceIn(0, n - 1)
        val x1 = floor((size.width - left) / s).toInt().coerceIn(0, n - 1)
        val y0 = floor(-top / s).toInt().coerceIn(0, n - 1)
        val y1 = floor((size.height - top) / s).toInt().coerceIn(0, n - 1)
        val need = ArrayList<Long>()
        for (y in y0..y1) for (x in x0..x1) {
            val l = (left + x * s).roundToInt()
            val t = (top + y * s).roundToInt()
            val r = (left + (x + 1) * s).roundToInt()
            val b = (top + (y + 1) * s).roundToInt()
            val own = tiles[key(z, x, y)]
            if (own != null) {
                drawImage(own, dstOffset = IntOffset(l, t), dstSize = IntSize(r - l, b - t), filterQuality = FilterQuality.Low)
                continue
            }
            need += key(z, x, y)
            for (up in 1..5) {
                if (z - up < 1) break
                val old = tiles[key(z - up, x shr up, y shr up)] ?: continue
                val part = MapData.TILE shr up
                val mask = (1 shl up) - 1
                drawImage(old, IntOffset((x and mask) * part, (y and mask) * part), IntSize(part, part), IntOffset(l, t), IntSize(r - l, b - t), filterQuality = FilterQuality.Low)
                break
            }
        }
        val mx = (x0 + x1) / 2.0
        val my = (y0 + y1) / 2.0
        wanted = need.sortedBy { k -> ((k shr 20 and 0xFFFFF) - mx).pow(2) + ((k and 0xFFFFF) - my).pow(2) }
        pump()
    }

    private fun pump() {
        for (k in wanted) {
            if (busy.size >= 3) return
            if (k in busy || tiles.containsKey(k)) continue
            busy += k
            scope.launch {
                val image = kotlinx.coroutines.withContext(worker) { data.render((k shr 40).toInt(), (k shr 20 and 0xFFFFF).toInt(), (k and 0xFFFFF).toInt(), palette) }
                tiles[k] = image
                busy -= k
                tick.intValue++
                pump()
            }
        }
    }
}
