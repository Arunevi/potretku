import androidx.compose.runtime.mutableStateOf
import site.potretku.ui.*

class FakeSyncer : Syncer {
    override val view = mutableStateOf(SyncView())
    override val rules = mutableStateOf(SyncRules())
    override val offer = mutableStateOf<PairOffer?>(null)
    override val showPage = mutableStateOf(false)
    override val restricted = mutableStateOf(true)
    override val hasAutostart = true
    override suspend fun pair(address: String, code: String): String? = if (code == "SALAH") "Kodenya salah, sudah dipakai, atau sudah kedaluwarsa." else { offer.value = null; ready(); null }
    fun ready() { offer.value = null; view.value = SyncView(SyncStatus.Ready, "NAS di rumah", "https://nas.contoh.ts.net", 11_842, 0, 11_842, 73_400_000_000) }
    override fun dropOffer() { offer.value = null }
    override fun unpair() { view.value = SyncView() }
    override fun start() {
        view.value = view.value.copy(status = SyncStatus.Sending, safe = 7_310, queued = 4_532, queuedBytes = 28_100_000_000, lastDone = NOW - 38 * 60, now = SyncNow(12, "VID_20261224_193012.mp4", "Mengirim per potongan", 0.43f, 41_300_000))
    }
    override fun pause() { view.value = view.value.copy(status = SyncStatus.Paused, now = null) }
    override fun check() = Unit
    override fun setRules(r: SyncRules) { rules.value = r }
    override suspend fun folders() = listOf("Camera", "WhatsApp Images", "Screenshots", "Download", "Instagram", "WhatsApp Video", "Telegram", "Twitter").mapIndexed { i, n -> SyncFolderInfo(i.toLong(), n, 4800 - i * 600, i + 7L, i != 2) }
    override suspend fun setFolder(id: Long, on: Boolean) = Unit
    override suspend fun queue() = (12L..30L).toList()
    override suspend fun history() = (40L..52L).map { SyncEntryInfo(it, "IMG_202612${it - 28}_101530.jpg", "2026/12/IMG_202612${it - 28}_101530.jpg", NOW - (it - 39) * 900, null) }
    override suspend fun troubled() = listOf(SyncEntryInfo(60, "IMG_20261220_070000.heic", "", 0, "Filenya tidak bisa dibuka"))
    override suspend fun safeCount(ids: List<Long>) = ids.size
    override val showsNas = mutableStateOf(true)
    override fun setShowsNas(on: Boolean) { showsNas.value = on }

    /** Foto contoh yang berpura-pura hanya ada di NAS. */
    var far: Set<Long> = emptySet()
    val gone = mutableListOf<Long>()
    override suspend fun onlyOnNas(ids: List<Long>) = ids.filter { it in far }
    override suspend fun fetch(ids: List<Long>): String? = null
    override suspend fun dropFromNas(ids: List<Long>): NasDrop { gone += ids; return NasDrop(ids.size, ids.map { "$it" }, null) }
    override suspend fun nasTrash() = (gone.ifEmpty { listOf(70L, 71L, 72L) }).mapIndexed { i, id -> NasTrashInfo("$id", "IMG_201908${10 + i}_0915.jpg", 3_400_000L + i * 310_000, NOW - i * 172_800, NOW + (30 - i * 2) * 86_400L) }
    override suspend fun nasTrashThumb(key: String): androidx.compose.ui.graphics.ImageBitmap? = null
    override suspend fun restoreOnNas(keys: List<String>): String? { gone -= keys.map { it.toLong() }.toSet(); return null }
    override suspend fun nas() = NasView("NAS di rumah", "0.1.0", 1_320_000_000_000, 3_760_000_000_000, 53_687_091_200, "2026/12", 31_204, 48_606)
    override suspend fun devices() = listOf(NasDeviceInfo(1, "Poco F6", false, NOW, true), NasDeviceInfo(2, "MacBook Air", true, NOW - 90_000, false))
    override suspend fun removeDevice(id: Long): String? = null
    override suspend fun newCode() = PairOffer("https://nas.contoh.ts.net", "ABCD-2345")
    override fun hideBattery() { restricted.value = false }
    override fun openBattery() = Unit
    override fun openAutostart() = Unit
    override fun now() = NOW
}

private const val NOW = 1_798_185_600L
