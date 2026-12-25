package site.potretku.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Versi yang lebih baru dari yang terpasang. [news] satu baris per hal yang baru. */
data class NewVersion(val name: String, val size: Long, val news: List<String>)

sealed interface UpdateStep {
    data object Idle : UpdateStep
    data object Checking : UpdateStep

    /** Baru saja dicek dan sudah yang terbaru. */
    data object Latest : UpdateStep

    /** [done] dari 0 sampai 1. */
    data class Downloading(val done: Float) : UpdateStep
    data object Installing : UpdateStep
    data class Failed(val reason: String) : UpdateStep
}

/** Pembaruan aplikasi. Di HP lewat halaman rilis GitHub dan pemasang Android. */
interface Updater {
    val found: State<NewVersion?>
    val step: State<UpdateStep>

    /** Kartu di layar Foto sudah ditutup untuk versi yang ditemukan. */
    val quiet: State<Boolean>

    /** Android masih akan menanyakan izin memasang aplikasi, cukup sekali. */
    fun asksPermission(): Boolean
    fun check()
    fun install()
    fun later()
}

private val UpdateStep.busy get() = this is UpdateStep.Downloading || this is UpdateStep.Installing

private fun status(v: NewVersion, s: UpdateStep) = when (s) {
    is UpdateStep.Downloading -> "Mengunduh ${(s.done * 100).toInt()}% dari ${Fmt.size(v.size)}"
    UpdateStep.Installing -> "Memasang. Potretku akan menutup sebentar."
    is UpdateStep.Failed -> s.reason
    else -> "Ketuk untuk melihat yang baru"
}

/** Kartu di atas foto. Hanya tampil kalau ada versi baru. */
@Composable
fun UpdateCard(app: AppState, modifier: Modifier = Modifier) {
    val u = app.backend.updater
    val v = u.found.value ?: return
    val s = u.step.value
    if (u.quiet.value && !s.busy) return
    val p = palette
    Column(
        modifier.fillMaxWidth().padding(horizontal = 16.dp).press("Potretku ${v.name} tersedia", scale = 0.98f) { updateSheet(app) }
            .clip(RoundedCornerShape(22.dp)).background(p.accentSoft).padding(start = 16.dp, top = 10.dp, bottom = 10.dp, end = 8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Label("Potretku ${v.name} tersedia", type(15.sp, 800))
                Label(status(v, s), type(13.sp, 500, p.ink2), Modifier.padding(top = 1.dp), 3)
            }
            if (!s.busy) {
                Spacer(Modifier.width(8.dp))
                PillButton("Perbarui", u::install)
                RoundButton(Glyph.Close, "Nanti saja", u::later, color = p.ink2, side = 38.dp, icon = 19.dp)
            }
        }
        if (s.busy) Progress(s, Modifier.padding(top = 9.dp, end = 8.dp, bottom = 3.dp))
    }
}

@Composable
private fun Progress(s: UpdateStep, modifier: Modifier) {
    val p = palette
    val k by animateFloatAsState((s as? UpdateStep.Downloading)?.done ?: 1f, motion(LocalReduceMotion.current, pegas(300f, 1f, 0.001f)))
    Box(
        modifier.fillMaxWidth().height(5.dp).clip(CircleShape).background(p.accent.copy(alpha = 0.22f))
            .drawBehind { drawRoundRect(p.accent, size = Size(size.width * k.coerceIn(0f, 1f), size.height), cornerRadius = CornerRadius(size.height)) },
    )
}

fun updateSheet(app: AppState) = app.overlays.sheet("Potretku ${app.backend.updater.found.value?.name.orEmpty()}") { close ->
    val u = app.backend.updater
    val v = u.found.value
    val s = u.step.value
    val p = palette
    if (v == null) return@sheet
    Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 20.dp), Arrangement.spacedBy(9.dp)) {
        for (n in v.news) Row {
            Box(Modifier.padding(top = 8.dp, end = 12.dp).size(6.dp).clip(CircleShape).background(p.accent))
            Label(n, type(14.5.sp, 500).copy(lineHeight = 21.sp), maxLines = 8)
        }
        Label(
            if (u.asksPermission()) "Sekali ini saja Android meminta izin memasang untuk Potretku. Nyalakan izinnya, lalu ikuti sampai terpasang. Foto dan albummu tetap ada."
            else "Dipasang di atas versi ${app.backend.version}. Foto dan albummu tetap ada, lalu buka Potretku lagi.",
            type(13.sp, 500, p.ink2).copy(lineHeight = 19.sp), Modifier.padding(top = 6.dp), 5,
        )
    }
    Column(Modifier.padding(horizontal = 20.dp).padding(top = 18.dp, bottom = 6.dp)) {
        if (s.busy) {
            Label(status(v, s), type(14.sp, 700))
            Progress(s, Modifier.padding(top = 10.dp, bottom = 12.dp))
        } else {
            if (s is UpdateStep.Failed) Label(s.reason, type(13.5.sp, 600, p.danger), Modifier.padding(bottom = 12.dp), 4)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                PillButton("Nanti", {
                    u.later()
                    close()
                }, Modifier.weight(1f), primary = false)
                PillButton("Perbarui (${Fmt.size(v.size)})", u::install, Modifier.weight(1.6f))
            }
        }
    }
}

/** Baris di Pengaturan untuk mengecek sendiri. */
@Composable
fun UpdateRow(app: AppState) {
    val u = app.backend.updater
    val v = u.found.value
    val s = u.step.value
    if (v != null) {
        ListRow("Potretku ${v.name} tersedia", sub = status(v, s), glyph = Glyph.Turn, tint = palette.accent, onClick = { updateSheet(app) }) { GlyphIcon(Glyph.Forward, palette.ink3, 18.dp) }
    } else {
        ListRow(
            "Cek versi baru", glyph = Glyph.Turn, onClick = u::check,
            sub = when (s) {
                UpdateStep.Checking -> "Mengecek"
                UpdateStep.Latest -> "Sudah versi terbaru"
                is UpdateStep.Failed -> s.reason
                else -> "Potretku juga mengecek sendiri saat dibuka"
            },
        )
    }
}
