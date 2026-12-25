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
                    PhotoGrid(g, images, sel, GridLabels(TODAY, PLACES), topPad = 240, bottomPad = 300, overlay = {}) {}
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
        // Ditahan di dekat tepi bawah tanpa digeser: tetap satu foto, walau gridnya bisa bergulir sendiri di sana.
        s.drag(100f, 770f, 100f, 770f, 1, hold = 90); s.frames(10); s.shot("utama-3b-tahan")
        check(app.selection.ids.size == 1) { "Yang terpilih ${app.selection.ids.size} foto, padahal jarinya diam" }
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
        app.overlays.toast = null
        s.tap(195f, 330f); repeat(70) { Thread.sleep(8); s.frames(1) }; s.shot("peta-5")
app.changeTheme(ThemeChoice.Dark); repeat(40) { Thread.sleep(8); s.frames(1) }; s.shot("peta-6")
        s
    },
    "jalan" to {
        val (s, app) = whole(out, images)
        app.pick(Tab.Places); repeat(40) { Thread.sleep(15); s.frames(1) }
        s.tap(50f, 118f); repeat(150) { Thread.sleep(8); s.frames(1) }; s.shot("peta-7-jalan")
        s.tap(60f, 118f); repeat(30) { s.frames(1) }; s.tap(355f, 250f); repeat(20) { s.frames(1) }; s.tap(355f, 206f); repeat(100) { Thread.sleep(8); s.frames(1) }; s.shot("peta-8-jejak")
        s.drag(34f, 553f, 190f, 553f, 8); repeat(40) { Thread.sleep(8); s.frames(1) }; s.shot("peta-9-rentang")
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
    "baru" to {
        val (s, app) = whole(out, images)
        fun run(n: Int) = repeat(n) { Thread.sleep(8); s.frames(1) }
        run(20)
        s.tap(80f, 200f); run(8); s.shot("baru-01-cerita-buka"); run(60); s.shot("baru-02-cerita"); app.back(); run(40)
        s.tap(352f, 62f); run(20); s.shot("baru-03-menu"); app.back(); run(20)
        jumpSheet(app, app.grids[Source.All]!!); run(40); s.shot("baru-04-lompat"); app.back(); run(30)
        app.pick(Tab.Albums); run(20); s.shot("baru-05-album")
        s.tap(100f, 460f); run(5); s.shot("baru-06-terbang"); run(60); s.shot("baru-07-sampul"); app.back(); run(6); s.shot("baru-08-pulang"); run(40)
        newAlbumSheet(app); run(30); app.back(); run(30)
        smartSheet(app, null); run(50); s.tap(60f, 330f); run(50); s.shot("baru-09-pintar"); app.back(); run(40)
        app.push(Route.PickFor(2, "Liburan Bali")); run(50); s.tap(80f, 200f); s.tap(200f, 200f); run(40); s.shot("baru-10-isi"); app.back(); run(40)
        app.push(Route.Locked); run(40); s.shot("baru-11-kunci"); app.back(); run(40)
        app.push(Route.Similar); run(50); s.shot("baru-12-mirip"); app.back(); run(40)
        s
    },
    "olah" to {
        val (s, app) = whole(out, images)
        fun run(n: Int) = repeat(n) { Thread.sleep(8); s.frames(1) }
        run(20)
        val g = app.grids[Source.All]!!
        val i = (0 until g.timeline.size).first { !g.timeline.isVideo(it) }
        if (System.getenv("PENDEK") == null) {
        app.openViewer(g, i, 0f, 0f, false); run(50); s.shot("olah-1-lihat")
        app.viewer!!.showInfo(true); run(50); s.shot("olah-2-info"); app.viewer!!.showInfo(false); run(30)
        shareSheet(app, listOf(g.timeline.ids[i])); run(40); s.shot("olah-3-bagi"); app.back(); run(30)
        dateSheet(app, listOf(g.timeline.ids[i])); run(40); s.shot("olah-4-tanggal"); app.back(); run(30)
        placeSheet(app, listOf(g.timeline.ids[i])); run(40); s.shot("olah-5-lokasi"); app.back(); run(30)
        }
        app.edit(g.timeline.ids[i]); run(60); s.shot("olah-6-atur")
        s.tap(195f, 812f); run(40); s.tap(270f, 640f); run(30); s.shot("olah-7-filter")
        s.tap(320f, 812f); run(40); s.tap(200f, 630f); run(30); app.editing!!.let { it.edit = it.edit.copy(tilt = 8f) }; run(30); s.shot("olah-8-potong")
        app.changeTheme(ThemeChoice.Dark); run(20); s.shot("olah-9-gelap")
        s
    },
    "orang" to {
        val (s, app) = whole(out, images)
        fun run(n: Int) = repeat(n) { Thread.sleep(8); s.frames(1) }
        app.pick(Tab.People); run(40); s.shot("orang-01-tab")
        s.drag(70f, 330f, 195f, 330f, 10, hold = 30, release = false); run(10); s.shot("orang-02-seret"); s.release(195f, 330f); run(40); s.shot("orang-03-tanya"); app.back(); run(30)
        s.drag(195f, 330f, 195f, 330f, 1, hold = 30); run(30); s.shot("orang-04-menu"); app.back(); run(20)
        reviewSheet(app); run(50); s.shot("orang-05-periksa")
        s.drag(190f, 600f, 300f, 600f, 8, release = false); s.shot("orang-06-geser"); s.release(300f, 600f); run(50); s.shot("orang-07-berikut"); app.back(); run(40)
        app.merging = emptySet(); run(10); s.tap(70f, 330f); s.tap(195f, 330f); run(30); s.shot("orang-08-gabung"); app.back(); run(20)
        s.tap(195f, 330f); run(5); s.shot("orang-09-terbang"); run(60); s.shot("orang-10-halaman")
        val g = app.grids.entries.first { it.key is Source.Person }.value
        app.openViewer(g, 0, 0f, 0f, false); run(50); app.viewer!!.faces = FaceMode.Show; run(40); s.shot("orang-11-kotak")
        app.viewer!!.showInfo(true); run(50); s.shot("orang-12-info"); app.viewer!!.showInfo(false); run(30)
        app.viewer!!.faces = FaceMode.Draw; run(10); s.drag(120f, 300f, 260f, 470f, 8, release = false); s.shot("orang-13-gambar"); s.release(260f, 470f); run(50); s.shot("orang-14-siapa")
        app.back(); run(30); app.back(); run(50); app.back(); run(50)
        app.push(Route.Search); run(50); s.shot("orang-15-cari"); app.back(); run(40)
        smartSheet(app, null); run(50); s.shot("orang-16-pintar"); app.back(); run(40)
        app.push(Route.Settings); run(40); s.drag(200f, 700f, 200f, 300f, 6); run(60); s.shot("orang-17-atur"); app.back(); run(40)
        app.changeTheme(ThemeChoice.Dark); run(20); s.shot("orang-18-gelap")
        s
    },
    "pembaruan" to {
        val (s, app) = whole(out, images)
        val u = app.backend.updater as FakeUpdater
        u.found.value = NewVersion("0.2.0", 16_707_669, listOf("Sinkron ke NAS lewat Wi-Fi rumah, foto asli tetap di HP.", "Pencarian lebih cepat.", "Peta tidak lagi berkedip saat diperbesar."))
        s.frames(40); s.shot("baru-a-kartu")
        updateSheet(app); s.frames(40); s.shot("baru-b-lembar")
        u.install(); s.frames(40); s.shot("baru-c-unduh")
        u.step.value = UpdateStep.Failed("Unduhan terputus. Ketuk Perbarui untuk melanjutkan."); s.frames(40); s.shot("baru-d-gagal")
        app.back(); s.frames(40); app.changeTheme(ThemeChoice.Dark); s.frames(20); s.shot("baru-e-gelap")
        app.push(Route.Settings); s.frames(40); s.drag(200f, 700f, 200f, 100f, 6); s.frames(60); s.shot("baru-f-atur")
        s
    },
    "sync" to {
        val (s, app) = whole(out, images)
        val f = app.backend.syncer as FakeSyncer
        app.push(Route.Settings); s.frames(40); s.drag(200f, 700f, 200f, 420f, 8); s.frames(60); s.shot("sync-0-atur"); app.back(); s.frames(40)
        app.push(Route.Sync); s.frames(50); s.shot("sync-1-pasang")
        f.offer.value = PairOffer("https://nas.contoh.ts.net", "ABCD-2345"); s.frames(30); s.shot("sync-2-qr")
        f.ready(); s.frames(60); s.shot("sync-3-siap")
        f.start(); s.frames(80); s.shot("sync-4-kirim")
        for (n in 5..8) { s.drag(200f, 760f, 200f, 200f, 12, hold = 1); s.frames(90); s.shot("sync-$n") }
        app.back(); s.frames(40); (app.backend.revision as androidx.compose.runtime.MutableIntState).intValue++; s.frames(40); s.shot("sync-9-foto")
        s.tap(80f, 390f); s.frames(40); s.drag(200f, 500f, 200f, 250f, 8); s.frames(40); s.drag(200f, 700f, 200f, 450f, 8); s.frames(40); s.shot("sync-a-info")
        app.changeTheme(ThemeChoice.Dark); app.openSync(); f.view.value = f.view.value.copy(status = SyncStatus.NasAway, now = null, troubled = 3); s.frames(80); s.shot("sync-b-gelap")
        f.view.value = f.view.value.copy(status = SyncStatus.Done, safe = 11_842, queued = 0, troubled = 0); s.frames(80); s.shot("sync-c-beres")
        f.view.value = f.view.value.copy(partial = true); s.frames(80); s.shot("sync-d-sebagian")
        s
    },
    "nas" to {
        val (s, app) = whole(out, images)
        val f = app.backend.syncer as FakeSyncer
        f.ready(); f.view.value = f.view.value.copy(status = SyncStatus.Done, queued = 0); f.far = (2L..4000L step 3).toSet()
        (app.backend.revision as androidx.compose.runtime.MutableIntState).intValue++; s.frames(60); s.shot("nas-1-foto")
        s.tap(238f, 390f); s.frames(40); s.drag(200f, 500f, 200f, 250f, 8); s.frames(40); s.drag(200f, 700f, 200f, 450f, 8); s.frames(40); s.shot("nas-2-info"); app.back(); s.frames(40); app.back(); s.frames(40)
        val far = f.far.first()
        app.trash(listOf(far, 1L)); s.frames(50); s.shot("nas-3-tanya")
        check(1L !in (app.backend as FakeBackend).trashed && f.gone.isEmpty()) { "Foto dibuang sebelum disetujui" }
        app.back(); s.frames(40)
        app.push(Route.Sync); s.frames(50); s.drag(200f, 760f, 200f, 100f, 12, hold = 1); s.frames(60); s.drag(200f, 760f, 200f, 100f, 12, hold = 1); s.frames(90); s.shot("nas-4-atur")
        nasTrashSheet(app); s.frames(60); s.shot("nas-5-sampah")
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
        t.isMotion(i), -6.9, 107.6, PLACES[t.places[i]], "Jawa Barat", "Indonesia", "POCO F5", null, listOf("f/1,8", "1/120 dtk", "ISO 200", "5,6 mm"), listOf(1L to "Keluarga"),
    )
}
