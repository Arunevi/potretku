import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import java.io.File
import site.potretku.ui.*

const val TODAY = 20812
val PLACES = mapOf(1 to "Bandung", 2 to "Lembang", 3 to "Jakarta", 4 to "Yogyakarta", 5 to "Ubud")

fun scenes(out: File, images: SampleImages): Map<String, () -> Stage> = mapOf(
    "grid" to {
        val t = sampleTimeline(images, 20000, TODAY)
        lateinit var g: GridState
        val sel = Selection()
        val s = Stage(out) {
            PotretkuTheme(ThemeChoice.Light, jakarta) {
                val scope = rememberCoroutineScope()
                g = remember { GridState(scope).also { it.submit(t) } }
                Box(Modifier.fillMaxSize().background(palette.background)) {
                    PhotoGrid(g, images, sel, GridLabels(TODAY, PLACES), topPad = 240, bottomPad = 300) {}
                }
            }
        }
        s.frames(3); s.shot("grid-1-hari")
        s.drag(200f, 700f, 200f, 200f, 6); s.frames(20); s.shot("grid-2-lempar"); s.frames(80)
        s.pinch(200f, 420f, 300f, 170f) { if (it == 4) s.shot("grid-3a"); if (it == 8) s.shot("grid-3b"); if (it == 11) s.shot("grid-3c") }; s.frames(40); s.shot("grid-4-bulan")
        s.pinch(200f, 420f, 300f, 170f); s.frames(40); s.shot("grid-5-tahun")
        g.changeDensity(Density5.Comfy); s.frames(60); s.shot("grid-6-nyaman")
        s.drag(100f, 300f, 330f, 620f, 10, hold = 26); s.frames(20); s.shot("grid-7-pilih")
        s
    },
)
