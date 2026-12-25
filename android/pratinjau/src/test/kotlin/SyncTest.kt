import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import site.potretku.ui.SyncStatus
import site.potretku.ui.SyncView
import site.potretku.ui.syncLine

class SyncTest {
    private val done = SyncView(SyncStatus.Done, total = 40, safe = 40)

    @Test
    fun `semua foto disebut aman hanya kalau semua foto boleh dilihat`() {
        assertEquals("Semua foto aman di NAS", syncLine(done))
        assertTrue(done.allSafe)
        val some = done.copy(partial = true)
        assertEquals("Foto yang diizinkan aman di NAS", syncLine(some))
        assertFalse(some.allSafe)
    }

    @Test
    fun `izin sebagian tanpa foto yang dipilih juga tidak disebut aman semua`() {
        assertFalse(SyncView(SyncStatus.Done, partial = true).allSafe)
    }

    @Test
    fun `belum disebut aman sebelum foto di HP selesai dibaca`() {
        val early = done.copy(status = SyncStatus.Looking)
        assertEquals("Membaca foto di HP", syncLine(early))
        assertFalse(early.allSafe)
    }
}
