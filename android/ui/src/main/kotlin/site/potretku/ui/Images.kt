package site.potretku.ui

import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.ImageShader
import androidx.compose.ui.graphics.Shader
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.geometry.CornerRadius
import kotlin.math.max

/** Gambar kecil yang siap digambar, dengan bentuk aslinya (belum dipotong persegi). */
@Stable
class Thumb(val image: ImageBitmap) {
    val width = image.width
    val height = image.height

    /** Digambar sebagai tekstur, sehingga sudut membulat tidak butuh klip per foto. */
    val brush: ShaderBrush by lazy(LazyThreadSafetyMode.NONE) {
        object : ShaderBrush() {
            val shader = ImageShader(image)
            override fun createShader(size: Size): Shader = shader
        }
    }
}

enum class ThumbSize(val px: Int) { Small(128), Medium(400) }

interface ImageSource {
    /** Berubah setiap ada gambar baru yang siap. */
    val tick: State<Int>

    /** Gambar yang sudah ada di memori, ukuran apa pun, yang terdekat dengan [size]. Tidak pernah menunggu. */
    fun peek(id: Long, size: ThumbSize): Thumb?

    /** Mengganti antrean milik [owner]: yang paling penting lebih dulu. Permintaan lama yang belum jalan dibuang. */
    fun want(owner: Any, t: Timeline, indices: IntArray, size: ThumbSize)

    /** Satu gambar kecil, untuk sampul dan daftar. */
    suspend fun thumb(id: Long, size: ThumbSize = ThumbSize.Medium): Thumb?

    /** Foto utuh, sisi terpanjang kira-kira [maxPx]. */
    suspend fun full(id: Long, mediaId: Long, maxPx: Int): ImageBitmap?

    /** Potongan foto dalam ketajaman penuh. [part] memakai pecahan 0 sampai 1. */
    suspend fun region(id: Long, mediaId: Long, part: Rect, maxPx: Int): ImageBitmap?
}

/** Menggambar [thumb] memenuhi [dst], dipotong di tengah, dengan sudut membulat. */
fun DrawScope.drawThumb(thumb: Thumb, dst: Rect, radius: Float, alpha: Float = 1f) {
    if (dst.width <= 0f || dst.height <= 0f) return
    val s = max(dst.width / thumb.width, dst.height / thumb.height)
    val sw = dst.width / s
    val sh = dst.height / s
    val sx = (thumb.width - sw) / 2
    val sy = (thumb.height - sh) / 2
    withTransform({
        translate(dst.left - sx * s, dst.top - sy * s)
        scale(s, s, Offset.Zero)
    }) {
        if (radius > 0.5f) {
            drawRoundRect(thumb.brush, Offset(sx, sy), Size(sw, sh), CornerRadius(radius / s), alpha = alpha)
        } else {
            drawRect(thumb.brush, Offset(sx, sy), Size(sw, sh), alpha = alpha)
        }
    }
}

fun DrawScope.drawPlaceholder(color: Int, fallback: Color, dst: Rect, radius: Float, alpha: Float = 1f) {
    val c = if (color == 0) fallback else Color(color or (0xFF shl 24))
    if (radius > 0.5f) drawRoundRect(c, dst.topLeft, dst.size, CornerRadius(radius), alpha = alpha) else drawRect(c, dst.topLeft, dst.size, alpha)
}
