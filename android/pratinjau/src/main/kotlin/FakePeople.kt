import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.toComposeImageBitmap
import java.io.File
import org.jetbrains.skia.SamplingMode
import org.jetbrains.skia.Surface
import site.potretku.ui.*

/** Orang tiruan. Letak wajahnya dibaca dari `wajah.txt` di folder contoh: file, orang, x, y, lebar, tinggi. */
class FakePeople(private val images: SampleImages, private val all: Timeline, private val bump: () -> Unit) : PeopleBackend {
    private class Face(val id: Long, val photo: Long, val area: Rect, var person: Long?)
    private class Who(var name: String, var hidden: Boolean = false, var pinned: Boolean = false, var cover: Long? = null)

    override val status = mutableStateOf(FaceStatus(5200, 20000))
    override val enabled = mutableStateOf(true)
    private val names = listOf("Contoh A", "Contoh B", "Contoh C", "Contoh D", "Contoh E", "Contoh F", "Contoh G")
    private val who = LinkedHashMap<Long, Who>()
    private val faces = ArrayList<Face>()
    private val pairs = ArrayList<Pair<Long, Long>>()

    init {
        val boxes = File(images.dir, "wajah.txt").takeIf { it.exists() }?.readLines().orEmpty().map { it.split(" ") }.groupBy { it[0] }
        for (i in 0 until 600) {
            val id = all.ids[i]
            if (!all.isVideo(i)) boxes[images.files[images.file(id)].name]?.forEach { b ->
                val (x, y, w, h) = b.drop(2).map { it.toFloat() }
                val p = b[1].toLong() + 1
                who.getOrPut(p) { Who(names.getOrElse(p.toInt() - 1) { "" }, hidden = p == 12L, pinned = p == 3L) }
                faces += Face(faces.size + 1L, id, Rect(x, y, x + w, y + h), p)
            }
        }
        pairs += listOf(9L to 1L, 10L to 4L, 11L to 8L).filter { it.first in who && it.second in who }
    }

    private fun info(id: Long): PersonInfo? {
        val w = who[id] ?: return null
        val f = faces.filter { it.person == id }
        val c = f.find { it.photo == w.cover } ?: f.firstOrNull() ?: return null
        return PersonInfo(id, "u$id", w.name, w.hidden, w.pinned, f.map { it.photo }.distinct().size, FaceRef(c.photo, c.area))
    }

    fun photos(id: Long) = faces.filter { it.person == id }.map { it.photo }.toSet()
    override fun enable(on: Boolean) { enabled.value = on }
    override fun scanNow() { status.value = status.value.copy(running = true, byHand = true) }
    override fun stop() { status.value = status.value.copy(running = false, byHand = false) }
    override suspend fun people() = who.keys.mapNotNull(::info).sortedWith(compareBy({ !it.pinned }, { it.name.isEmpty() }, { -it.count }))
    override suspend fun person(id: Long) = info(id)
    override suspend fun seenWith(id: Long) = photos(id).let { at -> faces.filter { it.photo in at && it.person != id && who[it.person]?.name?.isNotEmpty() == true }.mapNotNull { it.person }.distinct().take(6) }
    override suspend fun faces(photo: Long) = faces.filter { it.photo == photo }.map { PhotoFace(it.id, it.area, it.person, who[it.person]?.name ?: "") }
    override suspend fun hints() = pairs.mapNotNull { (a, b) -> info(a)?.let { x -> info(b)?.let { x to it } } }

    private val cache = HashMap<FaceRef, Thumb>()
    override fun peek(face: FaceRef) = cache[face]
    override suspend fun portrait(face: FaceRef) = cache.getOrPut(face) {
        val i = images.picture(face.photo)
        val (l, t, r, b) = portraitPart(face.area, i.width, i.height).let { listOf(it.left * i.width, it.top * i.height, it.right * i.width, it.bottom * i.height) }
        val s = Surface.makeRasterN32Premul(326, 400)
        s.canvas.drawImageRect(i, org.jetbrains.skia.Rect(l, t, r, b), org.jetbrains.skia.Rect.makeWH(326f, 400f), SamplingMode.MITCHELL, null, true)
        Thumb(s.makeImageSnapshot().toComposeImageBitmap())
    }

    private fun change(run: () -> Unit): Undo {
        val f = faces.map { it.person }
        val w = who.mapValues { Who(it.value.name, it.value.hidden, it.value.pinned, it.value.cover) }
        val p = pairs.toList()
        val n = faces.size
        run()
        bump()
        return {
            while (faces.size > n) faces.removeLast()
            faces.zip(f) { x, y -> x.person = y }
            who.clear()
            who += w
            pairs.clear()
            pairs += p
            bump()
        }
    }

    private fun fresh(name: String) = (who.keys.max() + 1).also { who[it] = Who(name) }
    override suspend fun name(id: Long, name: String) = change { who[id]!!.name = name }
    override suspend fun hide(id: Long, on: Boolean) = change { who[id]!!.hidden = on }
    override suspend fun pin(id: Long, on: Boolean) = change { who[id]!!.pinned = on }
    override suspend fun cover(id: Long, photo: Long) = change { who[id]!!.cover = photo }
    override suspend fun merge(from: List<Long>, to: Long) = change {
        for (a in from) {
            if (who[to]!!.name.isEmpty()) who[to]!!.name = who[a]!!.name
            faces.filter { it.person == a }.forEach { it.person = to }
            who.remove(a)
            pairs.removeAll { it.first == a || it.second == a }
        }
    }
    override suspend fun keepApart(a: Long, b: Long) = change { pairs.removeAll { setOf(it.first, it.second) == setOf(a, b) } }
    override suspend fun setFace(face: Long, person: Long?, name: String) = change { faces.first { it.id == face }.person = person ?: fresh(name) }
    override suspend fun reject(faces: List<Long>) = change { this.faces.filter { it.id in faces }.forEach { it.person = null } }
    override suspend fun dropFace(face: Long) = change { faces.removeAll { it.id == face } }
    override suspend fun drawFace(photo: Long, area: Rect, person: Long?, name: String) = change { faces += Face(faces.size + 1L, photo, area, person ?: fresh(name)) }
}
