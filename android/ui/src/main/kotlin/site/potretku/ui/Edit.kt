package site.potretku.ui

import androidx.compose.ui.geometry.Rect
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt

/** Piksel ARGB, baris demi baris. */
class Pixels(val width: Int, val height: Int, val argb: IntArray)

enum class Tune(val label: String, val signed: Boolean = true) {
    Light("Cahaya"), Contrast("Kontras"), Highlight("Bagian terang"), Shadow("Bagian gelap"),
    Color("Warna"), Warm("Kehangatan"), Fade("Pudar", false), Vignette("Tepi gelap", false),
}

/** Nilai tiap [Tune], -1 sampai 1. */
class Look(vararg v: Pair<Tune, Float>) {
    val values = FloatArray(Tune.entries.size).also { a -> v.forEach { a[it.first.ordinal] = it.second } }

    operator fun get(t: Tune) = values[t.ordinal]
    fun with(t: Tune, v: Float) = Look().also { n ->
        values.copyInto(n.values)
        n.values[t.ordinal] = v
    }

    fun plus(o: Look, k: Float) = Look().also { n -> for (i in values.indices) n.values[i] = (values[i] + o.values[i] * k).coerceIn(-1f, 1f) }
    val isNeutral get() = values.all { it == 0f }
    override fun equals(other: Any?) = other is Look && values.contentEquals(other.values)
    override fun hashCode() = values.contentHashCode()
}

enum class Filter(val label: String, val look: Look) {
    None("Asli", Look()),
    Morning("Pagi", Look(Tune.Light to .1f, Tune.Warm to .18f, Tune.Shadow to .2f, Tune.Color to .08f)),
    Dusk("Senja", Look(Tune.Warm to .5f, Tune.Contrast to .1f, Tune.Color to .16f, Tune.Highlight to -.2f)),
    Sea("Laut", Look(Tune.Warm to -.38f, Tune.Color to .12f, Tune.Contrast to .12f)),
    Paper("Kertas", Look(Tune.Fade to .5f, Tune.Color to -.28f, Tune.Warm to .14f)),
    Film("Film", Look(Tune.Contrast to .22f, Tune.Fade to .3f, Tune.Color to -.1f, Tune.Warm to .1f, Tune.Vignette to .3f)),
    Crisp("Tajam", Look(Tune.Contrast to .36f, Tune.Color to .26f, Tune.Shadow to -.1f)),
    Silver("Perak", Look(Tune.Color to -1f, Tune.Contrast to .16f)),
    Charcoal("Arang", Look(Tune.Color to -1f, Tune.Contrast to .5f, Tune.Shadow to -.25f, Tune.Vignette to .4f)),
}

enum class Ratio(val label: String, val value: Float) {
    Free("Bebas", 0f), Original("Asli", -1f), Square("1:1", 1f), Portrait("4:5", .8f), Classic("3:2", 1.5f), Wide("16:9", 16f / 9), Tall("9:16", 9f / 16)
}

private val WHOLE = Rect(0f, 0f, 1f, 1f)

/** Semua perubahan pada satu foto. [crop] memakai pecahan dari gambar yang sudah diputar. */
data class Edit(
    val look: Look = Look(), val filter: Filter = Filter.None, val strength: Float = 1f,
    val turns: Int = 0, val flip: Boolean = false, val tilt: Float = 0f, val crop: Rect = WHOLE, val ratio: Ratio = Ratio.Free,
) {
    val total get() = look.plus(filter.look, strength)
    val touched get() = !total.isNeutral || turns != 0 || flip || tilt != 0f || crop != WHOLE

    /** Lebar dibagi tinggi setelah diputar. */
    fun aspect(w: Int, h: Int) = if (turns % 2 == 0) w / h.toFloat() else h / w.toFloat()

    /** Diperbesar secukupnya supaya foto yang diluruskan tidak menyisakan sudut kosong. */
    fun fill(aspect: Float): Float {
        val r = abs(tilt) * PI.toFloat() / 180
        return cos(r) + sin(r) * max(aspect, 1 / aspect)
    }

    fun turned() = copy(turns = (turns + 1) % 4, crop = WHOLE, tilt = 0f)

    /** Selalu membalik kiri dan kanan seperti yang terlihat di layar. */
    fun mirrored() = copy(flip = !flip, turns = (4 - turns) % 4, tilt = -tilt, crop = Rect(1 - crop.right, crop.top, 1 - crop.left, crop.bottom))

    fun fitted(r: Ratio, aspect: Float): Edit {
        val q = if (r == Ratio.Original) aspect else r.value
        if (q == 0f) return copy(ratio = r, crop = WHOLE)
        val w = if (aspect / q > 1f) q / aspect else 1f
        val h = if (aspect / q > 1f) 1f else aspect / q
        return copy(ratio = r, crop = Rect((1 - w) / 2, (1 - h) / 2, (1 + w) / 2, (1 + h) / 2))
    }
}

/**
 * Mengolah warna. Pratinjau dan hasil simpan memakai hitungan yang sama. [top] dan [full] dipakai
 * saat foto besar diolah sepotong demi sepotong, supaya tepi gelapnya tetap mengikuti foto utuh.
 */
fun develop(src: IntArray, dst: IntArray, width: Int, height: Int, p: Look, top: Int = 0, full: Int = height) {
    if (p.isNeutral) {
        src.copyInto(dst, 0, 0, width * height)
        return
    }
    val lut = Array(3) { IntArray(256) }
    val gamma = 2f.pow(-p[Tune.Light] * .95f)
    val c = p[Tune.Contrast]
    val slope = if (c >= 0) 1 + c * 1.15f else 1 + c * .6f
    val warm = floatArrayOf(.1f, .015f, -.12f)
    val fade = p[Tune.Fade]
    for (i in 0..255) {
        var v = (i / 255f).pow(gamma)
        v += p[Tune.Shadow] * .34f * (1 - v) * (1 - v) * sqrt(v + .02f) * 1.6f + p[Tune.Highlight] * .34f * v * v * (1 - v * .35f)
        v = (v - .5f) * slope + .5f
        for (k in 0..2) {
            val w = v + p[Tune.Warm] * warm[k] * (.35f + v * .9f)
            lut[k][i] = ((w * (1 - .2f * fade) + .13f * fade) * 255).toInt().coerceIn(0, 255)
        }
    }
    val (red, green, blue) = lut
    val s = p[Tune.Color]
    val sat = ((if (s >= 0) 1 + s * 1.1f else 1 + s) * 256).toInt()
    val edge = p[Tune.Vignette] * .85f
    val cx = width / 2f
    val cy = full / 2f
    val q = 1 / (cx * cx + cy * cy)
    var i = 0
    for (y in 0 until height) {
        val dy = (y + top - cy) * (y + top - cy)
        for (x in 0 until width) {
            val o = src[i]
            var r = red[o shr 16 and 255]
            var g = green[o shr 8 and 255]
            var b = blue[o and 255]
            if (sat != 256) {
                val l = (r * 77 + g * 150 + b * 29) shr 8
                r = l + ((r - l) * sat shr 8)
                g = l + ((g - l) * sat shr 8)
                b = l + ((b - l) * sat shr 8)
            }
            if (edge > 0f) {
                val d = ((x - cx) * (x - cx) + dy) * q
                val k = ((1 - edge * d * d) * 256).toInt()
                r = r * k shr 8
                g = g * k shr 8
                b = b * k shr 8
            }
            if (r or g or b and 255.inv() != 0) {
                r = r.coerceIn(0, 255)
                g = g.coerceIn(0, 255)
                b = b.coerceIn(0, 255)
            }
            dst[i++] = 0xFF shl 24 or (r shl 16) or (g shl 8) or b
        }
    }
}

fun Pixels.developed(p: Look) = Pixels(width, height, IntArray(argb.size).also { develop(argb, it, width, height, p) })

/** Potongan persegi dari tengah, untuk contoh filter. */
fun Pixels.square(side: Int): Pixels {
    val m = minOf(width, height)
    val x0 = (width - m) / 2
    val y0 = (height - m) / 2
    return Pixels(side, side, IntArray(side * side) { i -> argb[(y0 + (i / side) * m / side) * width + x0 + (i % side) * m / side] })
}
