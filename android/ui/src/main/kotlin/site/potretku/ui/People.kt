package site.potretku.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import kotlinx.coroutines.launch

/** Satu wajah di satu foto. [area] pecahan 0 sampai 1 dari foto yang sudah tegak. */
data class FaceRef(val photo: Long, val area: Rect)

/** Satu kelompok wajah. [name] kosong kalau belum bernama. */
data class PersonInfo(val id: Long, val uid: String, val name: String, val hidden: Boolean, val pinned: Boolean, val count: Int, val face: FaceRef)

data class PhotoFace(val id: Long, val area: Rect, val person: Long?, val name: String)

/** Pencarian wajah. [left] foto yang belum dibuka. [byHand] dimulai lewat Pindai sekarang. */
data class FaceStatus(val left: Int = 0, val total: Int = 0, val running: Boolean = false, val byHand: Boolean = false, val hot: Boolean = false)

/** Mengembalikan keadaan sebelum satu perubahan. */
typealias Undo = suspend () -> Unit

/** Orang dan wajahnya. Semua perubahan diingat, jadi pengelompokan berikutnya tidak mengulang kesalahan yang sama. */
interface PeopleBackend {
    val status: State<FaceStatus>
    val enabled: State<Boolean>
    fun enable(on: Boolean)

    /** Mencari wajah di semua foto sekarang juga, dengan pemberitahuan selama berjalan. */
    fun scanNow()
    fun stop()

    suspend fun people(): List<PersonInfo>

    /** Null kalau sudah digabung ke orang lain atau fotonya tidak ada lagi. */
    suspend fun person(id: Long): PersonInfo?
    suspend fun seenWith(id: Long): List<Long>
    suspend fun faces(photo: Long): List<PhotoFace>

    /** Pasangan yang mungkin orang yang sama. Yang pertama akan melebur ke yang kedua. */
    suspend fun hints(): List<Pair<PersonInfo, PersonInfo>>

    /** Potongan wajah yang sudah ada di memori. */
    fun peek(face: FaceRef): Thumb?
    suspend fun portrait(face: FaceRef): Thumb?

    suspend fun name(id: Long, name: String): Undo
    suspend fun hide(id: Long, on: Boolean): Undo
    suspend fun pin(id: Long, on: Boolean): Undo
    suspend fun cover(id: Long, photo: Long): Undo
    suspend fun merge(from: List<Long>, to: Long): Undo
    suspend fun keepApart(a: Long, b: Long): Undo

    /** Wajah ini adalah [person], atau orang baru bernama [name]. */
    suspend fun setFace(face: Long, person: Long?, name: String): Undo

    /** Bukan [person]: wajahnya di foto-foto ini lepas dan tidak masuk ke orang itu lagi. */
    suspend fun reject(faces: List<Long>): Undo
    suspend fun dropFace(face: Long): Undo
    suspend fun drawFace(photo: Long, area: Rect, person: Long?, name: String): Undo
}

val PersonInfo.title get() = name.ifEmpty { "Siapa ini?" }
private val PersonInfo.mention get() = name.ifEmpty { "wajah ini" }

/** Bentuk potret: melengkung di atas seperti foto kenangan lama. */
val Arch = object : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density) = Outline.Generic(archPath(Rect(Offset.Zero, size)))
}

fun archPath(r: Rect, bottom: Float = 0.13f): Path = Path().apply {
    val top = minOf(r.width / 2, r.height * 0.6f)
    val b = r.width * bottom
    moveTo(r.left, r.top + top)
    arcTo(Rect(r.left, r.top, r.right, r.top + top * 2), 180f, 180f, false)
    lineTo(r.right, r.bottom - b)
    quadraticBezierTo(r.right, r.bottom, r.right - b, r.bottom)
    lineTo(r.left + b, r.bottom)
    quadraticBezierTo(r.left, r.bottom, r.left, r.bottom - b)
    close()
}

/** Lebar dibanding tinggi potret. */
const val PORTRAIT = 150f / 184f

@Composable
fun Portrait(people: PeopleBackend, face: FaceRef?, modifier: Modifier = Modifier) {
    var thumb by remember(face) { mutableStateOf(face?.let(people::peek)) }
    val ready = remember(face) { thumb != null }
    LaunchedEffect(face) { if (thumb == null && face != null) thumb = people.portrait(face) }
    val a by animateFloatAsState(if (thumb != null) 1f else 0f, if (ready) motion(true, tween()) else tween(220))
    val blank = palette.blank
    Canvas(modifier.clip(Arch)) {
        if (a < 1f) drawRect(blank)
        thumb?.let { drawThumb(it, Rect(Offset.Zero, size), 0f, a) }
    }
}

// --- Tindakan ---

/** Mengubah, mengabari hasilnya, dan menawarkan Urungkan. */
private fun AppState.decide(text: String, glyph: Glyph, run: suspend PeopleBackend.() -> Undo) = scope.launch {
    val undo = backend.people.run()
    selection.clear()
    overlays.say(text, glyph, "Urungkan") { scope.launch { undo() } }
}

private fun AppState.leavePerson(id: Long) = pages.filter { (it.route as? Route.Person)?.id == id }.forEach { it.leaving = true }

fun AppState.openPerson(id: Long, face: FaceRef? = null, from: Rect? = null) {
    viewer?.close()
    if ((pages.lastOrNull { !it.leaving }?.route as? Route.Person)?.id != id) push(Route.Person(id, face), from)
}

fun AppState.mergePeople(from: List<PersonInfo>, to: PersonInfo) {
    val name = to.name.ifEmpty { from.firstOrNull { it.name.isNotEmpty() }?.name ?: "" }
    val n = from.sumOf { it.count }
    decide("${Fmt.number(n)} foto digabung ke ${name.ifEmpty { "satu orang" }}", Glyph.Merge) { merge(from.map { it.id }, to.id) }
    // Halaman orang yang melebur diganti halaman orang tujuannya.
    val open = from.firstOrNull { f -> pages.any { !it.leaving && (it.route as? Route.Person)?.id == f.id } }
    if (open != null) {
        leavePerson(open.id)
        openPerson(to.id, to.face)
    }
}

fun AppState.askMerge(a: PersonInfo, b: PersonInfo) {
    // Yang bernama selalu jadi tujuan, apa pun arah seretannya.
    val (from, to) = if (b.name.isEmpty() && a.name.isNotEmpty()) b to a else a to b
    overlays.confirm("Gabungkan ${from.mention} dengan ${to.name.ifEmpty { "yang ini" }}?", "Semua fotonya jadi satu orang. Bisa diurungkan setelahnya.", "Gabungkan") { mergePeople(listOf(from), to) }
}

/** Memberi nama satu kelompok. Memilih orang yang sudah ada berarti menggabungkannya. */
fun AppState.namePerson(q: PersonInfo) {
    if (q.name.isEmpty()) {
        personSheet(this, "Siapa ini?", q.id) { who, name ->
            if (who != null) mergePeople(listOf(q), who) else decide("Dinamai $name", Glyph.People) { name(q.id, name) }
        }
        return
    }
    overlays.ask("Ubah nama", "Nama", "Simpan", q.name) { n ->
        scope.launch {
            val same = backend.people.people().find { it.id != q.id && it.name.equals(n, true) }
            when {
                n == q.name -> Unit
                same == null -> decide("Namanya sekarang $n", Glyph.People) { name(q.id, n) }
                else -> overlays.confirm("Gabungkan dengan ${same.name}?", "Sudah ada orang bernama ${same.name}. Fotonya akan jadi satu.", "Gabungkan") { mergePeople(listOf(q), same) }
            }
        }
    }
}

fun personItems(app: AppState, q: PersonInfo): List<Overlays.Item> = listOf(
    Overlays.Item(if (q.name.isEmpty()) "Beri nama" else "Ubah nama", Glyph.Edit) { app.namePerson(q) },
    Overlays.Item(if (q.pinned) "Lepas sematan" else "Sematkan di atas", Glyph.Pin) {
        app.decide(if (q.pinned) "Sematan dilepas" else "Disematkan di atas", Glyph.Pin) { pin(q.id, !q.pinned) }
    },
    Overlays.Item("Gabungkan dengan orang lain", Glyph.Merge) {
        personSheet(app, "Gabungkan ${q.mention} dengan", q.id, unnamed = true) { who, name ->
            if (who != null) app.mergePeople(listOf(q), who) else app.decide("Dinamai $name", Glyph.People) { name(q.id, name) }
        }
    },
    Overlays.Item(if (q.hidden) "Tampilkan lagi" else "Sembunyikan", Glyph.Hidden) {
        val who = q.name.ifEmpty { "Wajah ini" }
        app.decide(if (q.hidden) "$who tampil lagi" else "$who disembunyikan dari Orang", Glyph.Hidden) { hide(q.id, !q.hidden) }
    },
)

/** Pilihan tambahan untuk foto yang dibuka dari halaman seseorang. */
fun personPhotoItems(app: AppState, person: Long, name: String, ids: List<Long>): List<Overlays.Item> = buildList {
    if (ids.size == 1) add(Overlays.Item("Jadikan foto wajah utama", Glyph.Pin) { app.decide("Foto wajah utama diganti", Glyph.Pin) { cover(person, ids[0]) } })
    val who = name.ifEmpty { "dia" }
    add(
        Overlays.Item("Ini bukan $who", Glyph.Face) {
            app.scope.launch {
                val wrong = ids.flatMap { app.backend.people.faces(it) }.filter { it.person == person }.map { it.id }
                if (wrong.isNotEmpty()) app.decide("Dicatat: ini bukan $who", Glyph.Face) { reject(wrong) }
            }
        },
    )
}

/** Menu satu kotak wajah di penampil. */
fun faceItems(app: AppState, f: PhotoFace): List<Overlays.Item> = buildList {
    val known = f.name.isNotEmpty()
    add(
        Overlays.Item(if (known) "Ganti orang" else "Beri nama", Glyph.Edit) {
            personSheet(app, if (known) "Bukan ${f.name}? Pilih yang benar" else "Siapa ini?", f.person) { who, name ->
                // Kelompok yang belum bernama dinamai seluruhnya, bukan hanya satu wajah ini.
                if (!known && f.person != null) {
                    app.decide("Ditandai sebagai ${who?.name ?: name}", Glyph.Face) { if (who != null) merge(listOf(f.person), who.id) else name(f.person, name) }
                } else {
                    app.decide("Ditandai sebagai ${who?.name ?: name}", Glyph.Face) { setFace(f.id, who?.id, name) }
                }
            }
        },
    )
    if (known) add(Overlays.Item("Ini bukan ${f.name}", Glyph.Face) { app.decide("Dicatat: ini bukan ${f.name}", Glyph.Face) { reject(listOf(f.id)) } })
    if (f.person != null) add(Overlays.Item(if (known) "Lihat semua foto ${f.name}" else "Lihat semua fotonya", Glyph.People) { app.openPerson(f.person) })
    add(Overlays.Item("Hapus tanda ini", Glyph.Close) { app.decide("Tanda wajah dihapus", Glyph.Face) { dropFace(f.id) } })
}

fun AppState.drawFace(photo: Long, area: Rect) = personSheet(this, "Siapa ini?", null) { who, name ->
    decide("Wajah ditandai sebagai ${who?.name ?: name}", Glyph.Face) { drawFace(photo, area, who?.id, name) }
}

/** Bagian foto untuk potret: wajahnya di tengah, dengan rambut dan bahu. [w] dan [h] ukuran foto dalam piksel. */
fun portraitPart(face: Rect, w: Int, h: Int): Rect {
    val fw = face.width * w
    val fh = face.height * h
    var tall = maxOf(fh * 1.75f, fw * 1.75f / PORTRAIT)
    tall = minOf(tall, h.toFloat(), w / PORTRAIT)
    val wide = tall * PORTRAIT
    // Pembulatan bisa membuat sisanya sedikit di bawah nol.
    val left = (face.center.x * w - wide / 2).coerceIn(0f, maxOf(0f, w - wide))
    val top = (face.center.y * h - tall * 0.5f).coerceIn(0f, maxOf(0f, h - tall))
    return Rect(left / w, top / h, minOf(1f, (left + wide) / w), minOf(1f, (top + tall) / h))
}
