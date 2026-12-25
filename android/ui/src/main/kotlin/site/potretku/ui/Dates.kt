package site.potretku.ui

import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneOffset

/** Penulisan tanggal, angka, dan ukuran dalam bahasa Indonesia. */
object Fmt {
    val months = listOf("Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember")
    private val monthsShort = listOf("Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des")
    private val weekdays = listOf("Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu")

    fun monthName(i: Int) = months[i]
    fun date(day: Int): LocalDate = LocalDate.ofEpochDay(day.toLong())

    fun day(day: Int, today: Int): String {
        val d = date(day)
        return when {
            day == today -> "Hari ini"
            day == today - 1 -> "Kemarin"
            day in (today - 6) until today -> weekdays[d.dayOfWeek.value - 1]
            d.year == date(today).year -> "${weekdays[d.dayOfWeek.value - 1].take(3)}, ${d.dayOfMonth} ${months[d.monthValue - 1]}"
            else -> "${d.dayOfMonth} ${months[d.monthValue - 1]} ${d.year}"
        }
    }

    fun month(day: Int, today: Int): String {
        val d = date(day)
        return if (d.year == date(today).year) months[d.monthValue - 1] else "${months[d.monthValue - 1]} ${d.year}"
    }

    fun monthYear(day: Int) = date(day).let { "${monthsShort[it.monthValue - 1]} ${it.year}" }
    fun yearSpan(a: Int, b: Int) = if (date(b).year - date(a).year < 2) span(a, b) else "${date(a).year} sampai ${date(b).year}"
    fun span(a: Int, b: Int) = if (monthYear(a) == monthYear(b)) monthYear(a) else "${monthYear(a)} sampai ${monthYear(b)}"
    fun year(day: Int) = date(day).year.toString()

    fun fullDay(day: Int): String = date(day).let { "${weekdays[it.dayOfWeek.value - 1]}, ${it.dayOfMonth} ${months[it.monthValue - 1]} ${it.year}" }
    fun fullDate(taken: Long): String {
        val d = LocalDateTime.ofEpochSecond(taken, 0, ZoneOffset.UTC)
        return "${weekdays[d.dayOfWeek.value - 1]}, ${d.dayOfMonth} ${months[d.monthValue - 1]} ${d.year}"
    }

    fun clock(taken: Long): String {
        val d = LocalDateTime.ofEpochSecond(taken, 0, ZoneOffset.UTC)
        return "%02d.%02d".format(d.hour, d.minute)
    }

    fun duration(ms: Int): String {
        val s = (ms + 500) / 1000
        val (h, m) = s / 3600 to s / 60 % 60
        return if (h > 0) "%d:%02d:%02d".format(h, m, s % 60) else "%d:%02d".format(m, s % 60)
    }

    fun number(n: Int): String {
        val s = n.toString()
        val b = StringBuilder()
        for ((i, c) in s.withIndex()) {
            if (i > 0 && (s.length - i) % 3 == 0) b.append('.')
            b.append(c)
        }
        return b.toString()
    }

    fun size(bytes: Long): String = when {
        bytes >= 1L shl 40 -> "%.2f TB".format(bytes / 1099511627776.0).replace('.', ',')
        bytes >= 1L shl 30 -> "%.1f GB".format(bytes / 1073741824.0).replace('.', ',')
        bytes >= 1L shl 20 -> "%.1f MB".format(bytes / 1048576.0).replace('.', ',')
        else -> "${(bytes + 1023) / 1024} KB"
    }
}
