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
)

val LightPalette = Palette(
    dark = false,
    background = Color(0xFFFFFFFF),
    surface = Color(0xFFF6F5F2),
    raised = Color(0xFFFFFFFF),
    field = Color(0xFFF1F0EC),
    ink = Color(0xFF191A1C),
    ink2 = Color(0xFF6A6B70),
    ink3 = Color(0xFF9FA0A5),
    line = Color(0x14000000),
    accent = Color(0xFF1F5EFF),
    onAccent = Color.White,
    accentSoft = Color(0xFFE6EDFF),
    danger = Color(0xFFD13438),
    blank = Color(0xFFE9E8E4),
    knob = Color(0xFFFFFFFF),
)

val DarkPalette = Palette(
    dark = true,
    background = Color(0xFF0E0F11),
    surface = Color(0xFF17181B),
    raised = Color(0xFF1B1C1F),
    field = Color(0xFF292A2F),
    ink = Color(0xFFF3F3F1),
    ink2 = Color(0xFFA5A6AC),
    ink3 = Color(0xFF6E7077),
    line = Color(0x1FFFFFFF),
    accent = Color(0xFF7DA2FF),
    onAccent = Color(0xFF071A4A),
    accentSoft = Color(0xFF1D2B52),
    danger = Color(0xFFFF7A78),
    blank = Color(0xFF26272B),
    knob = Color(0xFF45464E),
)

val LocalPalette = staticCompositionLocalOf { LightPalette }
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
        LocalPalette provides if (dark) DarkPalette else LightPalette,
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
