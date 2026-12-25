import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import site.potretku.ui.Density5
import site.potretku.ui.GridLayout
import site.potretku.ui.GridStyle
import site.potretku.ui.Timeline

class GridTest {
    @Test
    fun `jari di dalam foto selalu mengenai foto itu, juga di dekat tepinya`() {
        val r = Random(5)
        val n = 400
        val t = Timeline(
            LongArray(n) { it + 1L }, LongArray(n) { it + 1L }, IntArray(n) { 20_000 - it / 30 }, IntArray(n), IntArray(n), IntArray(n) { -1 },
            FloatArray(n) { listOf(0.56f, 0.75f, 1f, 1.33f, 1.78f, 3f)[r.nextInt(6)] }, ByteArray(n),
        )
        val dp = 2.6f
        for (d in Density5.entries) {
            val l = GridLayout.build(t, 1080f, d, GridStyle(), dp)
            for (i in 0 until l.size) {
                for ((a, b) in listOf(0.5f to 0.5f, 0.5f to 0.01f, 0.5f to 0.99f, 0.01f to 0.5f, 0.99f to 0.5f)) {
                    // Kelonggaran 12 dp dipakai saat memilih sambil menggeser jari.
                    assertEquals(i, l.hit(l.x[i] + l.w[i] * a, l.y[i] + l.h[i] * b.toDouble(), 12 * dp), "$d foto $i di $a $b")
                }
            }
        }
    }
}
