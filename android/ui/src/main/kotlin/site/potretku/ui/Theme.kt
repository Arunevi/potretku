package site.potretku.ui

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.SpringSpec
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

@Immutable
data class Palette(
    val dark: Boolean,
    val background: Color,
    val surface: Color,
    val raised: Color,
    val field: Color,
    val ink: Color,
    val ink2: Color,
    val ink3: Color,
    val line: Color,
    val accent: Color,
    val onAccent: Color,
    val accentSoft: Color,
    val danger: Color,
    val blank: Color,
    val knob: Color,
    val glass: Color,
    val sea: Color,
    val land: Color,
    val border: Color,
    val shore: Color,
    val town: Color,
    val road: Color,
)

/** Warna aksen dari pewarna Nusantara. */
enum class Accent(val key: String, val label: String, val light: Color, val lightSoft: Color, val dark: Color, val darkSoft: Color, val onDark: Color) {
    Kesumba("kesumba", "Kesumba", Color(0xFFD4145A), Color(0xFFFBE6EE), Color(0xFFFF6B9A), Color(0xFF3B1A27), Color(0xFF22040F)),
    Nila("nila", "Nila", Color(0xFF2743D3), Color(0xFFE7EAFC), Color(0xFF93A1FF), Color(0xFF1D2347), Color(0xFF0A0F33)),
    Pandan("pandan", "Pandan", Color(0xFF0B7A4B), Color(0xFFE0F3EA), Color(0xFF62D79D), Color(0xFF12301F), Color(0xFF04190E)),
    Kunyit("kunyit", "Kunyit", Color(0xFFA86200), Color(0xFFFBEED6), Color(0xFFFFC34D), Color(0xFF382A0C), Color(0xFF241700)),
    Arang("arang", "Arang", Color(0xFF17131A), Color(0xFFECEAEE), Color(0xFFF5F2F7), Color(0xFF322D37), Color(0xFF17131A)),
}

fun paletteOf(dark: Boolean, accent: Accent) = if (!dark) Palette(
    dark = false,
    background = Color(0xFFFFFFFF),
    surface = Color(0xFFF6F4F7),
    raised = Color(0xFFFFFFFF),
    field = Color(0xFFECEAEE),
    ink = Color(0xFF17131A),
    ink2 = Color(0xFF6A6270),
    ink3 = Color(0xFFA39CA8),
    line = Color(0xFFE6E2E8),
    accent = accent.light,
    onAccent = Color.White,
    accentSoft = accent.lightSoft,
    danger = Color(0xFFC22A1E),
    blank = Color(0xFFECEAEE),
    knob = Color(0xFFFFFFFF),
    glass = Color(0xF0FFFFFF),
    sea = Color(0xFFDCEBEE),
    land = Color(0xFFFCFBF9),
    border = Color(0xFFD8CFC8),
    shore = Color(0xFFB4CACE),
    town = Color(0xFFF0EAE4),
    road = Color(0xFFE6DDD5),
) else Palette(
    dark = true,
    background = Color(0xFF0E0C10),
    surface = Color(0xFF19161C),
    raised = Color(0xFF211D25),
    field = Color(0xFF2E2933),
    ink = Color(0xFFF5F2F7),
    ink2 = Color(0xFFA79FAE),
    ink3 = Color(0xFF6E6675),
    line = Color(0xFF2D2832),
    accent = accent.dark,
    onAccent = accent.onDark,
    accentSoft = accent.darkSoft,
    danger = Color(0xFFFF8A7D),
    blank = Color(0xFF27232B),
    knob = Color(0xFF4A4451),
    glass = Color(0xEB0E0C10),
    sea = Color(0xFF0D171B),
    land = Color(0xFF24212A),
    border = Color(0xFF3D3744),
    shore = Color(0xFF34464D),
    town = Color(0xFF2E2A35),
    road = Color(0xFF39343F),
)

val LocalPalette = staticCompositionLocalOf { paletteOf(false, Accent.Kesumba) }
val LocalFont = staticCompositionLocalOf<FontFamily> { FontFamily.Default }

/** Benar kalau pengguna meminta gerakan dikurangi, di perangkat atau di Pengaturan. */
val LocalReduceMotion = staticCompositionLocalOf { false }

enum class ThemeChoice(val key: String, val label: String) {
    System("sistem", "Ikuti HP"),
    Light("terang", "Terang"),
    Dark("gelap", "Gelap"),
}

@Composable
fun PotretkuTheme(
    choice: ThemeChoice = ThemeChoice.System,
    accent: Accent = Accent.Kesumba,
    font: FontFamily = FontFamily.Default,
    reduceMotion: Boolean = false,
    content: @Composable () -> Unit,
) {
    val dark = when (choice) {
        ThemeChoice.System -> isSystemInDarkTheme()
        ThemeChoice.Light -> false
        ThemeChoice.Dark -> true
    }
    CompositionLocalProvider(
        LocalPalette provides remember(dark, accent) { paletteOf(dark, accent) },
        LocalFont provides font,
        LocalReduceMotion provides reduceMotion,
        content = content,
    )
}

val palette: Palette
    @Composable @ReadOnlyComposable
    get() = LocalPalette.current

@Composable
@ReadOnlyComposable
fun type(size: TextUnit, weight: Int = 500, color: Color = LocalPalette.current.ink, tight: Boolean = size.value >= 18f) = TextStyle(
    fontFamily = LocalFont.current,
    fontSize = size,
    fontWeight = FontWeight(weight),
    color = color,
    letterSpacing = if (tight) (-0.02).em else 0.em,
    lineHeight = size * 1.3f,
)

/** Pegas bawaan: bisa dipotong di tengah jalan tanpa kehilangan kecepatan. */
fun <T> pegas(stiffness: Float = 320f, damping: Float = 0.9f, threshold: T? = null): SpringSpec<T> = spring(damping, stiffness, threshold)

fun <T> motion(reduce: Boolean, spec: AnimationSpec<T>): AnimationSpec<T> = if (reduce) snap() else spec
