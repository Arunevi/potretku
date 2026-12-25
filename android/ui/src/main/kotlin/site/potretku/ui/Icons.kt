package site.potretku.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Ikon garis buatan sendiri, kotak 24. */
enum class Glyph(private val data: String) {
    Photos("M7.5 4.5h9a4 4 0 0 1 4 4v7a4 4 0 0 1 -4 4h-9a4 4 0 0 1 -4 -4v-7a4 4 0 0 1 4 -4Z M4 16.5l4.2-4.3a1.8 1.8 0 0 1 2.6 0l5.8 6.1 M14 14.6l1.6-1.6a1.8 1.8 0 0 1 2.5 0l2.2 2.1 M14.3 8.9a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0 -2.6 0Z"),
    Places("M12 21c4.4-4.2 6.8-7.8 6.8-11A6.8 6.8 0 0 0 5.2 10c0 3.2 2.4 6.8 6.8 11Z M9.5 10a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0Z"),
    Albums("M7 8.5h10a3.5 3.5 0 0 1 3.5 3.5v5a3.5 3.5 0 0 1 -3.5 3.5h-10a3.5 3.5 0 0 1 -3.5 -3.5v-5a3.5 3.5 0 0 1 3.5 -3.5Z M6 5.7h12M8.3 3h7.4"),
    Search("M4.5 10.8a6.3 6.3 0 1 0 12.6 0a6.3 6.3 0 1 0 -12.6 0Z M15.6 15.6l4.9 4.9"),
    Settings("M4 7.5h9M17.5 7.5H20M4 16.5h2.5M11 16.5h9 M12.9 7.5a2.3 2.3 0 1 0 4.6 0a2.3 2.3 0 1 0 -4.6 0Z M6.5 16.5a2.3 2.3 0 1 0 4.6 0a2.3 2.3 0 1 0 -4.6 0Z"),
    Heart("M12 20s-7.8-4.5-7.8-10.3A4.4 4.4 0 0 1 12 7.2a4.4 4.4 0 0 1 7.8 2.5C19.8 15.5 12 20 12 20Z"),
    Share("M12 15V4m-3.6 3.4L12 3.8l3.6 3.6 M7.5 11H6.8A2.3 2.3 0 0 0 4.5 13.3v4.4A2.3 2.3 0 0 0 6.8 20h10.4a2.3 2.3 0 0 0 2.3-2.3v-4.4a2.3 2.3 0 0 0-2.3-2.3h-.7"),
    Info("M3.5 12a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0 -17 0Z M12 11.3v5M12 7.9v.1"),
    Trash("M4.5 7h15M9.5 7V5.3A1.3 1.3 0 0 1 10.8 4h2.4a1.3 1.3 0 0 1 1.3 1.3V7M6.3 7l.8 11.2A2 2 0 0 0 9.1 20h5.8a2 2 0 0 0 2-1.8L17.7 7M10.3 11v5M13.7 11v5"),
    Close("M6 6l12 12M18 6 6 18"),
    Back("M14.5 5l-7 7 7 7"),
    Forward("M9.5 5l7 7-7 7"),
    Down("M5.5 9.5l6.5 6.5 6.5-6.5"),
    More("M4.4 12a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0 -2.2 0Z M10.9 12a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0 -2.2 0Z M17.4 12a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0 -2.2 0Z"),
    Check("M5 12.5l4.6 4.6L19 7.4"),
    Add("M12 5v14M5 12h14"),
    Remove("M5 12h14"),
    Play("M8 5.3v13.4a.8.8 0 0 0 1.2.7l10.3-6.7a.8.8 0 0 0 0-1.4L9.2 4.6A.8.8 0 0 0 8 5.3Z"),
    Pause("M8.5 5.5v13M15.5 5.5v13"),
    Lock("M8 10.5h8a3 3 0 0 1 3 3v4a3 3 0 0 1 -3 3h-8a3 3 0 0 1 -3 -3v-4a3 3 0 0 1 3 -3Z M8 10.5V8a4 4 0 0 1 8 0v2.5M12 14.5v2"),
    Video("M6.5 6h5.5a3.5 3.5 0 0 1 3.5 3.5v5a3.5 3.5 0 0 1 -3.5 3.5h-5.5a3.5 3.5 0 0 1 -3.5 -3.5v-5a3.5 3.5 0 0 1 3.5 -3.5Z M15.5 10.6l5-2.8v8.4l-5-2.8"),
    Screen("M9.8 3h4.4a2.8 2.8 0 0 1 2.8 2.8v12.4a2.8 2.8 0 0 1 -2.8 2.8h-4.4a2.8 2.8 0 0 1 -2.8 -2.8v-12.4a2.8 2.8 0 0 1 2.8 -2.8Z M10.8 18.2h2.4"),
    Folder("M3.5 17.5v-11A2 2 0 0 1 5.5 4.5h3.6l2.2 2.6h7.2a2 2 0 0 1 2 2v8.4a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2Z"),
    Calendar("M7.5 5.5h9a3.5 3.5 0 0 1 3.5 3.5v7.5a3.5 3.5 0 0 1 -3.5 3.5h-9a3.5 3.5 0 0 1 -3.5 -3.5v-7.5a3.5 3.5 0 0 1 3.5 -3.5Z M4 10.3h16M8.5 3.5v3.8M15.5 3.5v3.8"),
    Hidden("M4 4l16 16M9.9 6.1A9 9 0 0 1 12 5.9c4.6 0 7.5 3.8 8.5 6.1a13 13 0 0 1-2.3 3.3M6.5 7.6A13 13 0 0 0 3.5 12c1 2.3 3.9 6.1 8.5 6.1a9 9 0 0 0 4-.9 M10 10.2a2.8 2.8 0 0 0 3.9 3.9"),
    Restore("M5 9h9.5a5 5 0 0 1 0 10H9 M8.5 5 4.5 9l4 4"),
    Edit("M4 20l1-4.2L15.7 5.1a2.1 2.1 0 0 1 3 0l.2.2a2.1 2.1 0 0 1 0 3L8.2 19 4 20Z M13.8 7l3.2 3.2"),
    Sun("M8.2 12a3.8 3.8 0 1 0 7.6 0a3.8 3.8 0 1 0 -7.6 0Z M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M18.4 5.6 17 7M7 17l-1.4 1.4"),
    Moon("M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10Z"),
    Select("M3.5 12a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0 -17 0Z M8.3 12.4l2.6 2.6 4.9-5.4"),
    Camera("M3.5 9.5a2.5 2.5 0 0 1 2.5-2.5h1.7l1.2-2h6.2l1.2 2H18a2.5 2.5 0 0 1 2.5 2.5v7A2.5 2.5 0 0 1 18 19H6a2.5 2.5 0 0 1-2.5-2.5Z M8.5 12.8a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0Z"),
    Expand("M9 4H6.5A2.5 2.5 0 0 0 4 6.5V9M15 4h2.5A2.5 2.5 0 0 1 20 6.5V9M20 15v2.5a2.5 2.5 0 0 1-2.5 2.5H15M9 20H6.5A2.5 2.5 0 0 1 4 17.5V15"),
    Motion("M5 19l9.3-9.3M12.3 7.7l4 4 M18 3v4M16 5h4M7 4v3M5.5 5.5h3M19 14v3M17.5 15.5h3"),
    People("M6 20.5V11a6 6 0 0 1 12 0v9.5Z M9.7 11a2.3 2.3 0 1 0 4.6 0a2.3 2.3 0 1 0 -4.6 0Z M8.6 20.5v-1.6a3.4 3.4 0 0 1 6.8 0v1.6"),
    Face("M4 8.5V7a3 3 0 0 1 3-3h1.5M15.5 4H17a3 3 0 0 1 3 3v1.5M20 15.5V17a3 3 0 0 1-3 3h-1.5M8.5 20H7a3 3 0 0 1-3-3v-1.5 M9.3 10v.5M14.7 10v.5M9 14.3a4 4 0 0 0 6 0"),
    Merge("M5 5v3.5a4 4 0 0 0 4 4h6a4 4 0 0 1 4 4V19M5 19v-2.5a4 4 0 0 1 4-4 M19 5v3a4.5 4.5 0 0 1-4.5 4.5"),
    Grid("M6 4h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2h-3a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2Z M15 4h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2h-3a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2Z M6 13h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2h-3a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2Z M15 13h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2h-3a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2Z"),
    Archive("M5.5 4.5h13A1.5 1.5 0 0 1 20 6v2.5H4V6a1.5 1.5 0 0 1 1.5-1.5Z M5.5 8.5v8.700a2.300 2.300 0 0 0 2.300 2.300h8.400a2.300 2.300 0 0 0 2.300-2.300V8.5 M9.800 12.5h4.400"),
    Pin("M9 4h6l-.8 5.200 3.300 3.300v1.5H6.5v-1.5L9.800 9.200Z M12 14v6"),
    Magic("M5 19L15 9M13 7l4 4M18.5 3.5v3M17 5h3M7 4.5v2.5M5.800 5.700h2.5M19 14.5v3M17.5 16h3"),
    Route("M6 19.5a2 2 0 1 0 0-4a2 2 0 1 0 0 4Z M18 8.5a2 2 0 1 0 0-4a2 2 0 1 0 0 4Z M8 17.5h7a3.300 3.300 0 0 0 0-6.600H9A3.200 3.200 0 0 1 9 4.5h4"),
    Finger("M6.5 17.5c.9-1.700 1.200-3.400 1.200-5.5a4.300 4.300 0 0 1 8.600 0c0 1 0 2-.1 3M12 11.5c0 3.300-.5 5.900-1.900 8.5M15.5 17.5c-.2 1-.5 1.900-.9 2.800M4.5 13.5c.1-.5.1-1 .1-1.5a7.400 7.400 0 0 1 12.300-5.5M18.800 9c.4.9.6 1.900.6 3 0 1.200 0 2.300-.2 3.400"),
    Crop("M7 3.5V15a2 2 0 0 0 2 2h11.5M3.5 7H15a2 2 0 0 1 2 2v11.5"),
    Turn("M19 12a7 7 0 1 1-2.300-5.200L19.5 9.5M19.5 4.5v5h-5"),
    Flip("M12 3.5v17M9 7l-5.5 10H9ZM15 7l5.5 10H15Z"),
    Twins("M9.5 4h7A3.5 3.5 0 0 1 20 7.5v7M7.5 7.5h5A3.5 3.5 0 0 1 16 11v5a3.5 3.5 0 0 1-3.5 3.5h-5A3.5 3.5 0 0 1 4 16v-5a3.5 3.5 0 0 1 3.5-3.5Z"),
    Sliders("M4 7h8M18 7h2M4 17h2M12 17h8M15 9.5a2.5 2.5 0 1 0 0-5a2.5 2.5 0 1 0 0 5ZM9 19.5a2.5 2.5 0 1 0 0-5a2.5 2.5 0 1 0 0 5Z"),
    Undo("M8.5 5L4.5 9l4 4M4.5 9h9.5a5.5 5.5 0 0 1 0 11h-4"),
    Compare("M12 3.5v17M9 6H6.5A2.5 2.5 0 0 0 4 8.5v7A2.5 2.5 0 0 0 6.5 18H9M15 6h2.5A2.5 2.5 0 0 1 20 8.5v7a2.5 2.5 0 0 1-2.5 2.5H15"),
    Sound("M4 10v4a1 1 0 0 0 1 1h2.6l4.2 3.6a.7.7 0 0 0 1.2-.5V5.9a.7.7 0 0 0-1.2-.5L7.6 9H5a1 1 0 0 0-1 1Z M16 9.2a4 4 0 0 1 0 5.6M18.6 6.8a7.5 7.5 0 0 1 0 10.4"),
    Muted("M4 10v4a1 1 0 0 0 1 1h2.6l4.2 3.6a.7.7 0 0 0 1.2-.5V5.9a.7.7 0 0 0-1.2-.5L7.6 9H5a1 1 0 0 0-1 1Z M16.5 9.700l4.6 4.6M21.100 9.700l-4.6 4.6"),
    Cloud("M7.2 18.5a4.4 4.4 0 0 1-.5-8.8 5.6 5.6 0 0 1 10.800-.6 4.700 4.700 0 0 1-.3 9.400M12 20.500v-8m-2.800 2.700L12 12.400l2.800 2.800"),
    Safe("M7 18.500a4.400 4.400 0 0 1-.3-8.800 5.600 5.600 0 0 1 10.800-.6 4.700 4.700 0 0 1 0 9.400Z M9.300 13.800l2 2 3.500-3.700"),
    /** Awan tanpa panah: hanya ada di NAS. */
    Far("M7 18.500a4.400 4.400 0 0 1-.3-8.800 5.600 5.600 0 0 1 10.800-.6 4.700 4.700 0 0 1 0 9.400Z"),
    Nas("M7.500 3.500h9a3.500 3.500 0 0 1 3.500 3.500v10a3.500 3.500 0 0 1-3.500 3.500h-9a3.500 3.500 0 0 1-3.500-3.500v-10a3.500 3.500 0 0 1 3.500-3.500Z M9.300 7v10M14.700 7v10"),
    Computer("M6 5h12a2 2 0 0 1 2 2v7.500a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2Z M2.500 19.500h19"),
    ;

    val path: Path by lazy(LazyThreadSafetyMode.NONE) { PathParser().parsePathString(data).toPath() }
}

private val outline = Stroke(1.75f, cap = StrokeCap.Round, join = StrokeJoin.Round)

/** [fill] dari 0 sampai 1 mengisi bagian dalam ikon, misalnya saat jadi favorit. */
fun DrawScope.drawGlyph(glyph: Glyph, topLeft: Offset, side: Float, color: Color, fill: Float = 0f, alpha: Float = 1f) {
    withTransform({
        translate(topLeft.x, topLeft.y)
        scale(side / 24f, side / 24f, Offset.Zero)
    }) {
        if (fill > 0f) drawPath(glyph.path, color, alpha = alpha * fill, style = Fill)
        drawPath(glyph.path, color, alpha = alpha, style = outline)
    }
}

@Composable
fun GlyphIcon(glyph: Glyph, color: Color = LocalPalette.current.ink, size: Dp = 24.dp, fill: Float = 0f, modifier: Modifier = Modifier) {
    Canvas(modifier.size(size)) { drawGlyph(glyph, Offset.Zero, this.size.minDimension, color, fill) }
}

private val petal: Path by lazy(LazyThreadSafetyMode.NONE) {
    PathParser().parsePathString("M53.5 46.5C49 24 62 9 90 10 91 38 76 51 53.5 46.5Z").toPath()
}

/** Lambang Potretku: kawung empat kelopak yang membuka seperti rana kamera. [open] 0 sampai 1. */
fun DrawScope.drawKawung(color: Color, open: Float = 1f, spin: Float = 0f) = drawKawung(color, spin) { open }

/** Setiap kelopak punya bukaannya sendiri. */
fun DrawScope.drawKawung(color: Color, spin: Float, opened: (Int) -> Float) {
    val s = size.minDimension / 100f
    withTransform({ scale(s, s, Offset.Zero) }) {
        for (k in 0 until 4) {
            val open = opened(k)
            if (open <= 0f) continue
            rotate(k * 90f + spin, Offset(50f, 50f)) {
                withTransform({ scale(open, open, Offset(50f, 50f)) }) { drawPath(petal, color, alpha = open.coerceIn(0f, 1f)) }
            }
        }
    }
}
