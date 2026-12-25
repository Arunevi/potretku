import androidx.compose.ui.geometry.Rect
import kotlin.math.abs
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertTrue
import site.potretku.ui.PORTRAIT
import site.potretku.ui.portraitPart

class PotretTest {
    @Test
    fun `potongan potret selalu di dalam foto dan sebentuk potret`() {
        val r = Random(3)
        repeat(200_000) {
            val w = r.nextInt(40, 9000)
            val h = r.nextInt(40, 9000)
            // Wajah boleh lebih besar dari fotonya, misalnya swafoto yang sangat dekat.
            val x = r.nextFloat() - 0.2f
            val y = r.nextFloat() - 0.2f
            val face = Rect(x, y, x + r.nextFloat() * 1.3f + 0.001f, y + r.nextFloat() * 1.3f + 0.001f)
            val p = portraitPart(face, w, h)
            assertTrue(p.left >= 0f && p.top >= 0f && p.right <= 1f && p.bottom <= 1f && p.width > 0f && p.height > 0f, "$face $w $h $p")
            assertTrue(abs(p.width * w / (p.height * h) / PORTRAIT - 1) < 0.01f, "$face $w $h $p")
        }
    }
}
