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
            PotretkuTheme(ThemeChoice.Light, Accent.Kesumba, jakarta) {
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
    "utama" to {
        val (s, app) = whole(out, images)
        s.shot("utama-1-foto")
        s.drag(200f, 700f, 200f, 480f, 6); s.frames(12); s.shot("utama-2-gulir"); s.frames(200)
        s.drag(100f, 300f, 330f, 520f, 8, hold = 26); s.frames(20); s.shot("utama-3-pilih")
        app.back(); s.frames(20)
        app.pick(Tab.Albums); s.frames(30); s.shot("utama-4-album")
        app.push(Route.Grid(Source.Album(2), "Liburan Bali", 2)); s.frames(5); s.shot("utama-5-masuk"); s.frames(40); s.shot("utama-6-isi")
        app.back(); s.frames(40); app.push(Route.Settings); s.frames(40); s.shot("utama-7-atur")
        app.back(); s.frames(40); app.push(Route.Search); s.frames(50); s.shot("utama-8-cari")
        s
    },
    "penampil" to {
        val (s, app) = whole(out, images)
        s.tap(80f, 390f); s.frames(4); s.shot("lihat-1-buka"); s.frames(40); s.shot("lihat-2-penuh")
        s.drag(300f, 400f, 120f, 410f, 6) { if (it == 4) s.shot("lihat-3-geser") }; s.frames(40)
        s.drag(200f, 400f, 240f, 560f, 8, release = false); s.shot("lihat-4-tarik"); s.release(240f, 560f); s.frames(6); s.shot("lihat-5-tutup"); s.frames(40); s.shot("lihat-6-kembali")
        s.tap(80f, 390f); s.frames(40); s.drag(200f, 500f, 200f, 250f, 8); s.frames(40); s.shot("lihat-7-info")
        app.back(); s.frames(40); s.tap(200f, 400f); s.tap(200f, 400f); s.frames(40); s.shot("lihat-8-zoom")
        s
    },
    "peta" to {
        val (s, app) = whole(out, images)
        app.pick(Tab.Places); repeat(30) { Thread.sleep(15); s.frames(1) }; s.shot("peta-1")
        s.pinch(200f, 380f, 120f, 300f, 14) { if (it % 5 == 0) s.shot("peta-2-$it") }; repeat(50) { Thread.sleep(12); s.frames(1) }; s.shot("peta-3")
        app.mapTarget = -6.9 to 107.6; repeat(120) { Thread.sleep(8); s.frames(1) }; s.shot("peta-4")
        s.tap(187f, 470f); repeat(70) { Thread.sleep(8); s.frames(1) }; s.shot("peta-5")
        app.changeTheme(ThemeChoice.Dark); repeat(40) { Thread.sleep(8); s.frames(1) }; s.shot("peta-6")
        s
    },
    "sisa" to {
        val (s, app) = whole(out, images)
        s.drag(100f, 300f, 330f, 420f, 8, hold = 40); s.frames(30); s.shot("sisa-1-pilih")
        app.back(); s.frames(20)
        app.push(Route.Search); s.frames(40); s.tap(60f, 335f); repeat(50) { Thread.sleep(10); s.frames(1) }; s.shot("sisa-2-hasil")
        app.back(); s.frames(40); app.push(Route.Grid(Source.Trash, "Sampah")); s.frames(50); s.shot("sisa-3-sampah")
        app.back(); s.frames(40); s.tap(80f, 390f); s.frames(40); s.shot("sisa-4-lihat")
        s
    },
    "gelap" to {
        val (s, app) = whole(out, images)
        app.changeTheme(ThemeChoice.Dark); s.frames(10); s.shot("gelap-1")
        app.pick(Tab.Albums); s.frames(30); s.shot("gelap-2")
        gridSheet(app); s.frames(40); s.shot("gelap-3"); app.back(); s.frames(30)
        app.newAlbum(); s.frames(40); s.shot("gelap-4")
        s
    },
)

fun whole(out: File, images: SampleImages): Pair<Stage, AppState> {
    lateinit var app: AppState
    val b = FakeBackend(images, sampleTimeline(images, 20000, TODAY))
    b.putSetting("tema", "terang")
    val s = Stage(out) {
        val scope = rememberCoroutineScope()
        app = remember { AppState(b, scope) }
        PotretkuApp(app, jakarta, false, androidx.compose.foundation.layout.PaddingValues(top = androidx.compose.ui.unit.Dp(34f), bottom = androidx.compose.ui.unit.Dp(18f)))
    }
    s.frames(12)
    return s to app
}

fun info(t: Timeline, id: Long): PhotoInfo {
    val i = t.indexOf(id)
    return PhotoInfo(
        id, "IMG_20261224_101530.jpg", "DCIM/Camera/", "Camera", "image/jpeg", 4_812_331, 4000, 3000, 12_000, t.days[i] * 86_400L + 36_930, t.isVideo(i), t.isFavorite(i),
        t.isMotion(i), -6.9, 107.6, PLACES[t.places[i]], "Jawa Barat", "Indonesia", "POCO F5", null, listOf("f/1,8", "1/120 dtk", "ISO 200", "5,6 mm"), listOf("Keluarga"),
    )
}
