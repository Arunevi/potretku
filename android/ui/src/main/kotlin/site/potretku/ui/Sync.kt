package site.potretku.ui

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

enum class SyncStatus {
    /** Belum dipasangkan ke NAS. */
    Off,

    /** Sudah dipasangkan, tapi belum ada yang boleh dikirim. */
    Ready,
    Sending,
    Checking,

    /** Isi galeri di HP belum selesai dibaca, jadi belum diketahui ada foto baru atau tidak. */
    Looking,
    Done,

    /** Kirim otomatis mati, dan masih ada antrean. */
    Waiting,
    Paused,
    NoAccess,
    NoLocation,
    NoWifi,
    NoPower,
    NasAway,
    NasBusy,
    NasFull,
    NasReadOnly,
    Unpaired,
    Version,
}

/** File yang sedang dikerjakan. [part] dari 0 sampai 1, [speed] byte per detik. */
data class SyncNow(val id: Long, val name: String, val step: String, val part: Float, val speed: Long)

data class SyncView(
    val status: SyncStatus = SyncStatus.Off,
    val nas: String = "",
    val address: String = "",
    val total: Int = 0,
    val safe: Int = 0,
    val queued: Int = 0,
    val queuedBytes: Long = 0,
    val troubled: Int = 0,
    /** Detik Unix, 0 kalau belum pernah. */
    val lastDone: Long = 0,
    val now: SyncNow? = null,
    /** Android hanya memperlihatkan sebagian foto, jadi yang lain tidak ikut dihitung di sini. */
    val partial: Boolean = false,
) {
    val part get() = if (total == 0) 1f else ((safe + (now?.part ?: 0f)) / total).coerceIn(0f, 1f)

    /** Semua foto di HP sudah tersalin, bukan hanya yang boleh dilihat Potretku. */
    val allSafe get() = status == SyncStatus.Done && !partial
}

data class SyncRules(val auto: Boolean = true, val wifi: Boolean = true, val charging: Boolean = false, val videos: Boolean = true)
data class SyncFolderInfo(val id: Long, val name: String, val count: Int, val cover: Long, val on: Boolean)
data class SyncEntryInfo(val id: Long, val name: String, val path: String, val at: Long, val problem: String?)
data class NasView(val name: String, val version: String, val free: Long, val total: Long, val reserve: Long, val layout: String, val known: Int, val files: Int)
data class NasDeviceInfo(val id: Long, val name: String, val computer: Boolean, val seen: Long, val self: Boolean)
/** Hasil membuang dari NAS. [keys] untuk mengembalikannya, [problem] alasan untuk yang tidak dibuang. */
data class NasDrop(val done: Int, val keys: List<String>, val problem: String?)

/** [until] kapan dihapus selamanya, null kalau disimpan terus. Keduanya detik Unix. */
data class NasTrashInfo(val key: String, val name: String, val size: Long, val at: Long, val until: Long?)
data class PairOffer(val address: String, val code: String)

/** Kiriman ke NAS. Di HP isinya antrean di inti Rust. */
interface Syncer {
    val view: State<SyncView>
    val rules: State<SyncRules>

    /** Tautan dari kode QR yang baru dibuka, menunggu persetujuan pengguna. */
    val offer: State<PairOffer?>

    /** Halaman sync diminta dari luar aplikasi. Dikembalikan ke salah setelah terbuka. */
    val showPage: MutableState<Boolean>

    /** Android masih boleh mematikan Potretku di latar belakang. */
    val restricted: State<Boolean>

    /** HP yang punya izin mulai otomatis sendiri, seperti Xiaomi dan Poco. */
    val hasAutostart: Boolean

    /** Null kalau berhasil, selain itu kalimat untuk pengguna. */
    suspend fun pair(address: String, code: String): String?
    fun dropOffer()
    fun unpair()
    fun start()
    fun pause()

    /** Mencocokkan lagi semua foto dengan isi NAS. */
    fun check()
    fun setRules(r: SyncRules)
    suspend fun folders(): List<SyncFolderInfo>
    suspend fun setFolder(id: Long, on: Boolean)
    suspend fun queue(): List<Long>
    suspend fun history(): List<SyncEntryInfo>
    suspend fun troubled(): List<SyncEntryInfo>
    suspend fun safeCount(ids: List<Long>): Int

    /** Foto yang hanya ada di NAS ikut tampil di HP ini. */
    val showsNas: State<Boolean>
    fun setShowsNas(on: Boolean)

    /** Dari [ids], yang hanya ada di NAS. */
    suspend fun onlyOnNas(ids: List<Long>): List<Long>

    /** Mengambil file aslinya dari NAS. Null kalau berhasil, selain itu kalimat untuk pengguna. */
    suspend fun fetch(ids: List<Long>): String?

    /** Memindahkan foto yang hanya ada di NAS ke tempat sampah di sana. */
    suspend fun dropFromNas(ids: List<Long>): NasDrop
    suspend fun nasTrash(): List<NasTrashInfo>?
    suspend fun nasTrashThumb(key: String): androidx.compose.ui.graphics.ImageBitmap?

    /** Null kalau semuanya kembali. */
    suspend fun restoreOnNas(keys: List<String>): String?

    /** Keduanya bertanya ke NAS, null kalau tidak terjangkau. */
    suspend fun nas(): NasView?
    suspend fun devices(): List<NasDeviceInfo>?
    suspend fun removeDevice(id: Long): String?

    /** Kode untuk perangkat lain, atau null kalau NAS tidak terjangkau. */
    suspend fun newCode(): PairOffer?
    fun hideBattery()
    fun openBattery()
    fun openAutostart()
    fun now(): Long
}

private class Face(val title: String, val body: String, val button: String, val primary: Boolean = true)

private fun face(v: SyncView): Face = when (v.status) {
    SyncStatus.Off -> Face("Simpan salinan di NAS", "", "")
    SyncStatus.Ready -> Face("Siap mengirim", "Pilih dulu folder yang ikut di bawah. Belum ada foto yang dikirim sebelum kamu menekan Mulai.", "Mulai kirim ${photos(v.queued)}")
    SyncStatus.Sending -> Face(
        "Mengirim ${photos(v.queued)}",
        Fmt.size(v.queuedBytes) + " lagi" + (v.now?.speed?.takeIf { it > 0 }?.let { ", ${Fmt.size(it)} per detik" } ?: ""), "Jeda", false,
    )
    SyncStatus.Checking -> Face("Mencocokkan", "Menanyakan satu per satu ke NAS, apakah semuanya masih ada di sana.", "Jeda", false)
    SyncStatus.Looking -> Face("Membaca foto di HP", "Sebentar, Potretku sedang mencari foto yang belum tersalin.", "Periksa sekarang", false)
    SyncStatus.Done -> if (v.partial) {
        Face("Foto yang diizinkan aman di NAS", "Potretku hanya boleh melihat sebagian foto di HP ini. Foto lainnya belum tentu tersalin.", "Izinkan semua foto")
    } else {
        Face("Semua foto aman di NAS", "Sudah dicocokkan satu per satu dengan SHA-256.", "Periksa sekarang", false)
    }
    SyncStatus.Waiting -> Face("${photos(v.queued)} menunggu", if (v.troubled > 0) "Sebagian gagal dikirim, dan dicoba lagi nanti." else "Kirim otomatis sedang mati.", "Kirim sekarang")
    SyncStatus.Paused -> Face("Dijeda", "Kiriman berhenti sampai kamu melanjutkannya.", "Lanjutkan")
    SyncStatus.NoAccess -> Face("Butuh izin foto", "Potretku belum boleh melihat fotomu.", "Beri izin")
    SyncStatus.NoLocation -> Face("Butuh izin lokasi", "Tanpa izin ini, Android menghapus lokasi dari foto yang dikirim. Sync menunggu sampai izinnya diberikan.", "Beri izin")
    SyncStatus.NoWifi -> Face("Menunggu Wi-Fi", "Kiriman lanjut sendiri dari potongan terakhir begitu Wi-Fi tersambung.", "Pakai data seluler", false)
    SyncStatus.NoPower -> Face("Menunggu dicas", "Kiriman lanjut sendiri saat HP dicas.", "Kirim sekarang", false)
    SyncStatus.NasAway -> Face("NAS tidak terjangkau", "Fotomu tetap aman di HP. Potretku mencoba lagi sendiri begitu Tailscale tersambung.", "Coba lagi")
    SyncStatus.NasBusy -> Face("NAS sedang bersiap", "NAS sedang mendata foto yang sudah ada, supaya tidak ada yang tersimpan dua kali. Kiriman mulai sendiri setelah itu.", "Coba lagi", false)
    SyncStatus.NasFull -> Face("Ruang NAS habis", "Kiriman berhenti supaya disknya tidak penuh. Kosongkan ruang di NAS, lalu coba lagi.", "Coba lagi")
    SyncStatus.NasReadOnly -> Face("Folder di NAS tidak bisa ditulis", "Periksa disk dan izin foldernya di NAS. Tidak ada foto yang hilang.", "Coba lagi")
    SyncStatus.Unpaired -> Face("Akses HP ini dicabut", "NAS tidak mengenali HP ini lagi. Pasangkan ulang untuk melanjutkan.", "Pasangkan ulang")
    SyncStatus.Version -> Face("Versinya berbeda", "Perbarui Potretku di HP dan di NAS, supaya keduanya sama.", "Coba lagi")
}

private fun photos(n: Int) = "${Fmt.number(n)} foto"

/** Singkat, untuk baris di Pengaturan. */
fun syncLine(v: SyncView): String = when (v.status) {
    SyncStatus.Off -> "Salin foto otomatis ke NAS-mu sendiri"
    SyncStatus.Sending -> "Mengirim, tersisa ${photos(v.queued)}"
    else -> face(v).title
}

private fun ago(at: Long, now: Long): String {
    val m = (now - at) / 60
    return when {
        at == 0L -> "Belum"
        m < 1 -> "Baru saja"
        m < 60 -> "$m mnt lalu"
        m < 24 * 60 -> "${m / 60} jam lalu"
        else -> "${m / 60 / 24} hari lalu"
    }
}

@Composable
fun SyncScreen(app: AppState, insets: PaddingValues, onBack: () -> Unit) {
    val p = palette
    val s = app.backend.syncer
    val v = s.view.value
    Column(Modifier.fillMaxSize().background(p.background)) {
        PlainHeader("Sync ke NAS", insets, onBack)
        Column(
            Modifier.verticalScroll(rememberScrollState()).imePadding().padding(horizontal = 16.dp).padding(bottom = insets.calculateBottomPadding() + 30.dp),
            Arrangement.spacedBy(12.dp), Alignment.CenterHorizontally,
        ) {
            if (v.status == SyncStatus.Off || s.offer.value != null) Pairing(app) else Paired(app, v)
        }
    }
}

// --- Memasangkan ---

@Composable
private fun Pairing(app: AppState) {
    val p = palette
    val s = app.backend.syncer
    val offer = s.offer.value
    var address by remember(offer) { mutableStateOf(offer?.address ?: "") }
    var code by remember(offer) { mutableStateOf(offer?.code ?: "") }
    var busy by remember { mutableStateOf(false) }
    var problem by remember(offer) { mutableStateOf<String?>(null) }
    fun go() {
        if (busy) return
        // Tautan QR yang ditempel utuh sudah memuat kodenya.
        if (address.isBlank() || code.isBlank() && '#' !in address) {
            problem = "Isi alamat dan kodenya dulu."
            return
        }
        busy = true
        problem = null
        app.scope.launch {
            problem = s.pair(address, code)
            busy = false
            if (problem == null) app.overlays.say("Tersambung ke ${s.view.value.nas}", Glyph.Safe)
        }
    }
    Petals(0f, false, p.accent, Modifier.padding(top = 8.dp))
    Centered("Simpan salinan di NAS", "Foto baru tersalin utuh ke NAS-mu lewat Tailscale. Yang ada di HP tidak pernah dihapus.")
    Card(if (offer != null) "Sambungkan ke NAS ini?" else "Pasangkan") {
        if (offer == null) Note("Pindai kode QR di log layanan Potretku di NAS dengan kamera HP, atau ketik di sini.")
        Field(address, { address = it }, "Alamat, misalnya https://nas.contoh.ts.net", "Alamat NAS", KeyboardType.Uri, ImeAction.Next) {}
        Spacer(Modifier.height(8.dp))
        Field(code, { code = it.uppercase() }, "Kode, misalnya ABCD-2345", "Kode", KeyboardType.Password, ImeAction.Done, ::go)
        if (offer != null) Note("Lanjutkan hanya kalau alamat ini memang NAS milikmu. Semua foto akan dikirim ke sana.")
        if (offer != null && s.view.value.status != SyncStatus.Off) Note("HP ini sekarang tersambung ke ${s.view.value.nas}. Sambungan itu akan diganti.")
        problem?.let { Label(it, type(14.sp, 600, p.danger).copy(lineHeight = 20.sp), Modifier.padding(top = 10.dp), 4) }
        Row(Modifier.fillMaxWidth().padding(top = 14.dp), Arrangement.spacedBy(10.dp)) {
            if (offer != null) PillButton("Batal", s::dropOffer, Modifier.weight(1f), primary = false)
            PillButton(if (busy) "Menyambungkan" else "Pasangkan", ::go, Modifier.weight(1f))
        }
    }
}

@Composable
private fun Field(value: String, onChange: (String) -> Unit, hint: String, label: String, kind: KeyboardType, action: ImeAction, done: () -> Unit) {
    val p = palette
    Box(Modifier.fillMaxWidth().clip(RoundedCornerShape(15.dp)).background(p.field).padding(horizontal = 16.dp, vertical = 15.dp)) {
        if (value.isEmpty()) Label(hint, type(15.sp, 500, p.ink3))
        BasicTextField(
            value, { if (it.length <= 200) onChange(it.replace("\n", "")) }, Modifier.fillMaxWidth().semantics { contentDescription = label },
            textStyle = type(15.sp, 600), singleLine = true, cursorBrush = SolidColor(p.accent),
            keyboardOptions = KeyboardOptions(KeyboardCapitalization.None, false, kind, action),
            keyboardActions = KeyboardActions(onDone = { done() }),
        )
    }
}

// --- Sudah terpasang ---

@Composable
private fun Paired(app: AppState, v: SyncView) {
    val p = palette
    val b = app.backend
    val s = b.syncer
    val f = face(v)
    val live = v.status == SyncStatus.Sending || v.status == SyncStatus.Checking || v.allSafe || v.status == SyncStatus.Ready
    Petals(v.part, v.status == SyncStatus.Sending || v.status == SyncStatus.Checking, if (live) p.accent else p.ink3, Modifier.padding(top = 8.dp))
    Centered(f.title, f.body)
    PillButton(f.button, { act(app, v.status) }, primary = f.primary)
    if (v.queued > 0 && v.status != SyncStatus.Ready) Current(app, v)
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(9.dp)) {
        Stat("Aman di NAS", Fmt.number(v.safe), Modifier.weight(1f))
        Stat("Antrean", Fmt.number(v.queued), Modifier.weight(1f))
        Stat("Sync terakhir", ago(v.lastDone, s.now()).removeSuffix(" lalu"), Modifier.weight(1f))
    }
    Troubled(app, v)
    if (v.status != SyncStatus.Ready) KeepAlive(s)
    Folders(app)
    Rules(app)
    Space(app, v)
    History(app, v)
    DevicesCard(app, v)
}

private fun act(app: AppState, status: SyncStatus) {
    val b = app.backend
    val s = b.syncer
    when (status) {
        SyncStatus.Sending, SyncStatus.Checking -> s.pause()
        SyncStatus.Looking -> s.check()
        SyncStatus.Done -> if (s.view.value.partial) b.requestAccess() else s.check()
        SyncStatus.NoAccess -> b.requestAccess()
        SyncStatus.NoLocation -> b.requestLocation()
        SyncStatus.NoWifi -> app.overlays.confirm("Pakai data seluler?", "Tersisa ${Fmt.size(s.view.value.queuedBytes)}. Foto dan video asli bisa menghabiskan banyak kuota.", "Pakai") {
            s.setRules(s.rules.value.copy(wifi = false))
            s.start()
        }
        SyncStatus.NoPower -> {
            s.setRules(s.rules.value.copy(charging = false))
            s.start()
        }
        SyncStatus.Unpaired -> s.unpair()
        else -> s.start()
    }
}

/** Empat kelopak kawung yang terisi satu per satu. */
@Composable
private fun Petals(part: Float, turning: Boolean, color: Color, modifier: Modifier) {
    val p = palette
    val reduce = LocalReduceMotion.current
    val k by animateFloatAsState(part, if (reduce) tween(0) else tween(500))
    var spin by remember { mutableFloatStateOf(0f) }
    if (turning && !reduce) LaunchedEffect(Unit) {
        var last = 0L
        while (true) withFrameNanos {
            if (last != 0L) spin = (spin + (it - last) / 1e9f * 360f / 14f) % 360f
            last = it
        }
    }
    Canvas(modifier.size(132.dp)) {
        drawKawung(p.field, spin = spin)
        drawKawung(color, spin = spin) { ((k * 4f) - it).coerceIn(0f, 1f) }
    }
}

@Composable
private fun Centered(title: String, body: String) {
    Column(Modifier.widthIn(max = 430.dp).padding(horizontal = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Label(title, type(26.sp, 800).copy(textAlign = TextAlign.Center), maxLines = 2)
        if (body.isNotEmpty()) Label(body, type(14.5.sp, 500, palette.ink2).copy(textAlign = TextAlign.Center, lineHeight = 21.sp), Modifier.padding(top = 6.dp), 5)
    }
}

@Composable
private fun Card(title: String?, content: @Composable () -> Unit) {
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(palette.surface).padding(16.dp)) {
        if (title != null) Label(title, type(17.sp, 800), Modifier.padding(bottom = 8.dp), 2)
        content()
    }
}

@Composable
private fun Note(text: String) = Label(text, type(13.5.sp, 500, palette.ink2).copy(lineHeight = 19.sp), Modifier.padding(vertical = 6.dp), 6)

@Composable
private fun Stat(label: String, value: String, modifier: Modifier) {
    Column(modifier.clip(RoundedCornerShape(20.dp)).background(palette.surface).padding(14.dp)) {
        Label(label, type(12.5.sp, 500, palette.ink2))
        Label(value, type(17.5.sp, 800), Modifier.padding(top = 3.dp))
    }
}

@Composable
private fun Bar(part: Float, modifier: Modifier = Modifier, color: Color = palette.accent, height: Int = 6) {
    val back = palette.field
    val k by animateFloatAsState(part.coerceIn(0f, 1f), tween(160, easing = LinearEasing))
    Canvas(modifier.fillMaxWidth().height(height.dp).clip(CircleShape)) {
        drawRect(back)
        drawRoundRect(color, size = Size(size.width * k, size.height), cornerRadius = androidx.compose.ui.geometry.CornerRadius(size.height / 2))
    }
}

/** Foto yang sedang dikirim, dan beberapa berikutnya. */
@Composable
private fun Current(app: AppState, v: SyncView) {
    val b = app.backend
    var queue by remember { mutableStateOf<List<Long>>(emptyList()) }
    LaunchedEffect(v.now?.id, v.queued) { queue = b.syncer.queue() }
    val id = v.now?.id?.takeIf { it > 0 } ?: queue.firstOrNull() ?: return
    var name by remember { mutableStateOf("") }
    LaunchedEffect(id) { name = b.photo(id)?.name ?: "" }
    Card(null) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Cover(b.images, id, Modifier.size(52.dp))
            Column(Modifier.weight(1f).padding(horizontal = 13.dp)) {
                Label(v.now?.name ?: name, type(15.sp, 700))
                Label(v.now?.step ?: "Menunggu", type(13.sp, 500, palette.ink2))
            }
            if (v.now != null) Label("${(v.now.part * 100).toInt()}%", type(15.sp, 700))
        }
        Bar(v.now?.part ?: 0f, Modifier.padding(vertical = 13.dp))
        val rest = queue.filter { it != id }.take(8)
        if (rest.isNotEmpty()) Row(Modifier.fillMaxWidth().height(40.dp).clip(RoundedCornerShape(12.dp)), Arrangement.spacedBy(6.dp)) {
            for (q in rest) androidx.compose.runtime.key(q) { Cover(b.images, q, Modifier.size(40.dp), 12.dp, ThumbSize.Small) }
        }
    }
}

@Composable
private fun Troubled(app: AppState, v: SyncView) {
    if (v.troubled == 0) return
    val b = app.backend
    var list by remember { mutableStateOf<List<SyncEntryInfo>>(emptyList()) }
    LaunchedEffect(v.troubled) { list = b.syncer.troubled() }
    Card("${photos(v.troubled)} belum berhasil") {
        Note("Dicoba lagi sendiri. Foto lain tetap dikirim.")
        for (e in list.take(5)) Entry(b, e, e.problem ?: "", "")
    }
}

@Composable
private fun Entry(b: Backend, e: SyncEntryInfo, sub: String, end: String) {
    Row(Modifier.fillMaxWidth().padding(vertical = 5.dp), verticalAlignment = Alignment.CenterVertically) {
        Cover(b.images, e.id, Modifier.size(40.dp), 12.dp, ThumbSize.Small)
        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
            Label(e.name, type(14.sp, 600))
            Label(sub, type(12.5.sp, 500, palette.ink2))
        }
        if (end.isNotEmpty()) Label(end, type(12.5.sp, 500, palette.ink2))
    }
}

/** Tanpa ini, Xiaomi dan beberapa merek lain mematikan kiriman di latar belakang. */
@Composable
private fun KeepAlive(s: Syncer) {
    if (!s.restricted.value) return
    Card("Supaya tetap jalan sendiri") {
        Note("HP ini suka mematikan aplikasi di latar belakang. Tanpa langkah ini, foto baru dikirim saat Potretku dibuka.")
        if (s.hasAutostart) Step("Nyalakan Mulai otomatis", "Cari Potretku di daftarnya, lalu nyalakan", s::openAutostart)
        Step("Lepas batas baterai", "Pilih Baterai, lalu Tanpa batasan", s::openBattery)
        PillButton("Sudah saya atur", s::hideBattery, Modifier.fillMaxWidth().padding(top = 8.dp), primary = false)
    }
}

@Composable
private fun Step(title: String, sub: String, onClick: () -> Unit) {
    Row(Modifier.fillMaxWidth().press(title, scale = 0.985f, onClick = onClick).padding(vertical = 9.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Label(title, type(15.sp, 600), maxLines = 2)
            Label(sub, type(13.sp, 500, palette.ink2), maxLines = 3)
        }
        GlyphIcon(Glyph.Forward, palette.ink3, 18.dp)
    }
}

@Composable
private fun Switch(title: String, sub: String?, on: Boolean, onChange: (Boolean) -> Unit, cover: @Composable () -> Unit = {}) {
    Row(Modifier.fillMaxWidth().press(title, scale = 0.985f) { onChange(!on) }.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        cover()
        Column(Modifier.weight(1f).padding(end = 12.dp)) {
            Label(title, type(15.sp, 600), maxLines = 2)
            if (sub != null) Label(sub, type(13.sp, 500, palette.ink2), maxLines = 3)
        }
        Toggle(on, onChange, title)
    }
}

@Composable
private fun Folders(app: AppState) {
    val b = app.backend
    var list by remember { mutableStateOf<List<SyncFolderInfo>>(emptyList()) }
    var all by remember { mutableStateOf(false) }
    LaunchedEffect(b.revision.value) { list = b.syncer.folders() }
    Card("Folder yang dikirim") {
        for (f in if (all) list else list.take(6)) androidx.compose.runtime.key(f.id) {
            Switch(f.name, photos(f.count), f.on, { on ->
                list = list.map { if (it.id == f.id) it.copy(on = on) else it }
                app.scope.launch { b.syncer.setFolder(f.id, on) }
            }) { Cover(b.images, f.cover, Modifier.padding(end = 12.dp).size(42.dp), 12.dp, ThumbSize.Small) }
        }
        if (!all && list.size > 6) Box(Modifier.press("Tampilkan semua folder") { all = true }.padding(vertical = 10.dp)) { Label("Tampilkan ${list.size - 6} folder lain", type(14.sp, 700, palette.accent)) }
        Note("Foto di folder terkunci dan di sampah tidak ikut dikirim.")
    }
}

@Composable
private fun Rules(app: AppState) {
    val s = app.backend.syncer
    val r = s.rules.value
    Card("Aturan") {
        Switch("Kirim otomatis", "Setiap ada foto baru. Waktunya diatur Android, jadi tidak selalu seketika.", r.auto, { s.setRules(r.copy(auto = it)) })
        Switch("Hanya lewat Wi-Fi", null, r.wifi, { s.setRules(r.copy(wifi = it)) })
        Switch("Hanya saat dicas", null, r.charging, { s.setRules(r.copy(charging = it)) })
        Switch("Ikutkan video", null, r.videos, { s.setRules(r.copy(videos = it)) })
    }
    Card("Foto di NAS") {
        Switch("Tampilkan foto yang hanya ada di NAS", "Bertanda awan, dan tidak memakan tempat di HP. Isinya diambil saat dibuka.", s.showsNas.value, s::setShowsNas)
        Step("Tempat sampah NAS", "Foto yang dibuang dari NAS masih bisa dikembalikan dari sini") { nasTrashSheet(app) }
    }
}

@Composable
private fun Space(app: AppState, v: SyncView) {
    val s = app.backend.syncer
    var n by remember { mutableStateOf<NasView?>(null) }
    LaunchedEffect(v.status == SyncStatus.NasAway, v.lastDone) { n = s.nas() ?: n }
    val i = n ?: return
    Card(i.name) {
        val used = if (i.total > 0) (i.total - i.free).toFloat() / i.total else 0f
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            GlyphIcon(Glyph.Nas, palette.ink2, 20.dp)
            Label("Ruang NAS", type(14.sp, 600), Modifier.weight(1f).padding(start = 8.dp))
            Label("${Fmt.size(i.free)} kosong", type(13.sp, 500, palette.ink2))
        }
        Bar(used, Modifier.padding(vertical = 9.dp), if (used > 0.9f) palette.danger else palette.ink2.copy(alpha = 0.6f), 10)
        Note("Foto bulan ini masuk ke folder ${i.layout}. Kiriman berhenti kalau ruang kosongnya tinggal ${Fmt.size(i.reserve)}.")
        if (i.known < i.files) Note("Foto lama di NAS yang sudah dikenali: ${Fmt.number(i.known)} dari ${Fmt.number(i.files)}. Ini jalan sendiri di NAS.")
        Note("NAS juga perlu cadangan kedua. Kalau disknya rusak, foto yang hanya ada di sana hilang.")
    }
}

@Composable
private fun History(app: AppState, v: SyncView) {
    val b = app.backend
    var list by remember { mutableStateOf<List<SyncEntryInfo>>(emptyList()) }
    LaunchedEffect(v.safe) { list = b.syncer.history() }
    if (list.isEmpty()) return
    Card("Riwayat") { for (e in list.take(8)) androidx.compose.runtime.key(e.id) { Entry(b, e, e.path.substringBeforeLast('/', ""), ago(e.at, b.syncer.now())) } }
}

@Composable
private fun DevicesCard(app: AppState, v: SyncView) {
    val s = app.backend.syncer
    var list by remember { mutableStateOf<List<NasDeviceInfo>?>(null) }
    var turn by remember { mutableStateOf(0) }
    LaunchedEffect(turn, v.status == SyncStatus.NasAway) { list = s.devices() ?: list }
    Card("Perangkat terhubung") {
        for (d in list.orEmpty()) Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            GlyphIcon(if (d.computer) Glyph.Computer else Glyph.Screen, palette.ink, 23.dp)
            Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
                Label(d.name, type(15.sp, 600))
                Label(if (d.self) "HP ini" else "Terakhir aktif ${ago(d.seen, s.now()).lowercase()}", type(13.sp, 500, palette.ink2))
            }
            if (!d.self) Box(Modifier.press("Cabut ${d.name}") {
                app.overlays.confirm("Cabut ${d.name}?", "Perangkat itu tidak bisa lagi membuka fotomu di NAS sampai dipasangkan ulang.", "Cabut", true) {
                    app.scope.launch {
                        app.overlays.say(s.removeDevice(d.id) ?: "${d.name} dicabut", Glyph.Nas)
                        turn++
                    }
                }
            }.padding(8.dp)) { Label("Cabut", type(14.sp, 700, palette.danger)) }
        }
        Step("Pasangkan perangkat lain", "Misalnya Potretku di komputer") {
            app.scope.launch {
                val c = s.newCode()
                if (c == null) app.overlays.say("NAS tidak terjangkau, coba lagi nanti", Glyph.Nas) else codeSheet(app, c)
            }
        }
        Step("Lepaskan HP ini", "Foto di HP dan di NAS tetap ada") {
            app.overlays.confirm("Lepaskan HP ini dari ${v.nas}?", "Foto baru tidak dikirim lagi. Yang sudah ada di HP dan di NAS tidak berubah.", "Lepaskan", true, s::unpair)
        }
    }
}

fun nasTrashSheet(app: AppState) = app.overlays.sheet("Tempat sampah NAS") { _ ->
    val s = app.backend.syncer
    var list by remember { mutableStateOf<List<NasTrashInfo>?>(null) }
    var away by remember { mutableStateOf(false) }
    var turn by remember { mutableStateOf(0) }
    LaunchedEffect(turn) { s.nasTrash().let { away = it == null; list = it ?: list } }
    LazyColumn(Modifier.padding(horizontal = 20.dp)) {
        val all = list
        item {
            when {
                away -> Note("NAS tidak terjangkau. Coba lagi nanti.")
                all == null -> Note("Membaca isinya.")
                all.isEmpty() -> Note("Kosong. Foto yang dibuang dari NAS masuk ke sini dulu.")
                else -> Note("${photos(all.size)}. Yang dikembalikan masuk lagi ke tempat asalnya di NAS.")
            }
        }
        items(all.orEmpty(), key = { it.key }) { e ->
            var image by remember { mutableStateOf<androidx.compose.ui.graphics.ImageBitmap?>(null) }
            LaunchedEffect(e.key) { image = s.nasTrashThumb(e.key) }
            Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(46.dp).clip(RoundedCornerShape(12.dp)).background(palette.field), Alignment.Center) {
                    image?.let { androidx.compose.foundation.Image(it, null, Modifier.fillMaxSize(), contentScale = androidx.compose.ui.layout.ContentScale.Crop) } ?: GlyphIcon(Glyph.Photos, palette.ink3, 20.dp)
                }
                Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                    Label(e.name, type(14.sp, 600))
                    val left = e.until?.let { (it - s.now()).coerceAtLeast(0) / 86_400 }
                    Label("${Fmt.size(e.size)}  ·  ${if (left == null) "disimpan terus" else if (left == 0L) "dihapus hari ini" else "dihapus $left hari lagi"}", type(12.5.sp, 500, palette.ink2))
                }
                Box(Modifier.press("Kembalikan ${e.name}") {
                    app.scope.launch {
                        val problem = s.restoreOnNas(listOf(e.key))
                        app.overlays.say(problem ?: "${e.name} kembali ke NAS", Glyph.Restore)
                        turn++
                    }
                }.padding(8.dp)) { Label("Kembalikan", type(14.sp, 700, palette.accent)) }
            }
        }
    }
}

private fun codeSheet(app: AppState, c: PairOffer) = app.overlays.sheet("Pasangkan perangkat lain") { close ->
    Column(Modifier.padding(horizontal = 20.dp)) {
        Note("Ketik ini di Potretku pada perangkat itu. Kodenya berlaku 10 menit dan hanya untuk satu perangkat.")
        Label("Alamat", type(13.sp, 600, palette.ink2), Modifier.padding(top = 8.dp))
        Label(c.address, type(16.sp, 700), maxLines = 3)
        Label("Kode", type(13.sp, 600, palette.ink2), Modifier.padding(top = 12.dp))
        Label(c.code, type(30.sp, 800))
        PillButton("Selesai", close, Modifier.fillMaxWidth().padding(top = 18.dp), primary = false)
    }
}

/** Tombol awan di kepala layar, dengan cincin kemajuan. */
@Composable
fun SyncButton(app: AppState) {
    val v = app.backend.syncer.view.value
    if (v.status == SyncStatus.Off) return
    val p = palette
    val k by animateFloatAsState(v.part, tween(300, easing = LinearEasing))
    val live = v.status == SyncStatus.Sending || v.status == SyncStatus.Checking
    val done = v.allSafe
    val color = if (live) p.accent else p.ink2
    Box(Modifier.size(44.dp).press("Sync ke NAS, ${syncLine(v)}", scale = 0.86f) { app.push(Route.Sync) }, Alignment.Center) {
        if (!done) Canvas(Modifier.size(34.dp)) {
            val w = Stroke(2.4.dp.toPx(), cap = StrokeCap.Round)
            drawArc(p.line, 0f, 360f, false, Offset.Zero, size, style = w)
            drawArc(color, -90f, 360f * k, false, Offset.Zero, size, style = w)
        }
        GlyphIcon(if (done) Glyph.Safe else Glyph.Cloud, if (done) p.ink else color, if (done) 24.dp else 17.dp)
    }
}
