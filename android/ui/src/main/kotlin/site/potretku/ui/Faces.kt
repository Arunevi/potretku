package site.potretku.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt
import kotlinx.coroutines.delay

/** Kotak wajah di penampil: tersembunyi, tampil, atau sedang digambar sendiri. */
enum class FaceMode { Off, Show, Draw }

class FaceActions(
    val people: PeopleBackend,
    val menu: (PhotoFace, Rect) -> Unit,
    val open: (PhotoFace) -> Unit,
    val draw: (Long, Rect) -> Unit,
    val say: (String, String?, () -> Unit) -> Unit,
)

fun FaceActions.startDrawing(state: ViewerState) {
    state.showInfo(false)
    state.resetZoom()
    state.faces = FaceMode.Draw
    say("Seret kotak di sekitar wajahnya", "Batal") { state.faces = FaceMode.Off }
}

/** Kotak pengenal wajah pas di muka. Sedikit dilonggarkan supaya rambut dan dagu ikut. */
private fun Rect.loose() = Rect(left - width * 0.12f, top - height * 0.14f, right + width * 0.12f, bottom + height * 0.08f)

@Composable
fun FaceLayer(state: ViewerState, faces: List<PhotoFace>, actions: FaceActions) {
    if (state.closing) return
    val reduce = LocalReduceMotion.current
    if (state.faces != FaceMode.Off) faces.forEachIndexed { i, f ->
        key(f.id) {
            var at by remember { mutableStateOf(Rect.Zero) }
            val t = remember { Animatable(0f) }
            LaunchedEffect(Unit) {
                if (!reduce) delay(i * 45L)
                t.animateTo(1f, motion(reduce, pegas(420f, 0.7f)))
            }
            val name = f.name.ifEmpty { "Siapa ini?" }
            Layout(
                {
                    Box(
                        Modifier.press(name, enabled = state.faces == FaceMode.Show) { actions.menu(f, at) }.onGloballyPositioned { at = it.boundsInRoot() }.graphicsLayer {
                            alpha = t.value.coerceIn(0f, 1f)
                            val s = 1.18f - 0.18f * t.value
                            scaleX = s
                            scaleY = s
                        }.drawBehind {
                            val path = archPath(Rect(Offset.Zero, size), 0.16f)
                            drawPath(path, Color.Black, alpha = 0.28f, style = Stroke(5.dp.toPx()))
                            drawPath(path, Color.White, style = Stroke(2.5.dp.toPx()))
                        },
                    )
                    Box(Modifier.graphicsLayer { alpha = t.value.coerceIn(0f, 1f) }.clip(RoundedCornerShape(14.dp)).background(Color(0xD6140E16)).padding(horizontal = 12.dp, vertical = 5.dp)) {
                        Label(name, type(13.sp, 700, Color.White))
                    }
                },
                Modifier.fillMaxSize(),
            ) { m, c ->
                val photo = state.rectOf(state.index)
                val a = f.area.loose()
                val r = Rect(photo.left + a.left * photo.width, photo.top + a.top * photo.height, photo.left + a.right * photo.width, photo.top + a.bottom * photo.height)
                val box = m[0].measure(Constraints.fixed(r.width.roundToInt().coerceIn(1, 9000), r.height.roundToInt().coerceIn(1, 9000)))
                val label = m[1].measure(Constraints(maxWidth = c.maxWidth / 2))
                layout(c.maxWidth, c.maxHeight) {
                    box.place(r.left.roundToInt(), r.top.roundToInt())
                    label.place((r.center.x - label.width / 2).roundToInt().coerceIn(0, (c.maxWidth - label.width).coerceAtLeast(0)), (r.bottom + 7.dp.toPx()).roundToInt())
                }
            }
        }
    }
    if (state.faces == FaceMode.Draw) DrawFace(state, actions)
}

@Composable
private fun DrawFace(state: ViewerState, actions: FaceActions) {
    val accent = palette.accent
    var from by remember { mutableStateOf<Offset?>(null) }
    var to by remember { mutableStateOf(Offset.Zero) }
    Canvas(
        Modifier.fillMaxSize().semantics { contentDescription = "Gambar kotak wajah" }.pointerInput(state) {
            detectDragGestures(
                onDragStart = { from = it; to = it },
                onDragCancel = { from = null },
                onDragEnd = {
                    val a = from ?: return@detectDragGestures
                    from = null
                    val photo = state.rectOf(state.index)
                    val r = Rect(minOf(a.x, to.x), minOf(a.y, to.y), maxOf(a.x, to.x), maxOf(a.y, to.y)).intersect(photo)
                    state.faces = FaceMode.Show
                    if (r.width < 24.dp.toPx() || r.height < 24.dp.toPx()) {
                        actions.say("Kotaknya terlalu kecil", "Coba lagi") { actions.startDrawing(state) }
                    } else {
                        actions.draw(state.id, Rect((r.left - photo.left) / photo.width, (r.top - photo.top) / photo.height, (r.right - photo.left) / photo.width, (r.bottom - photo.top) / photo.height))
                    }
                },
            ) { c, _ ->
                c.consume()
                to = c.position
            }
        },
    ) {
        val a = from ?: return@Canvas
        val r = Rect(minOf(a.x, to.x), minOf(a.y, to.y), maxOf(a.x, to.x), maxOf(a.y, to.y))
        if (r.width < 4f || r.height < 4f) return@Canvas
        val path = archPath(r, 0.16f)
        drawPath(path, accent, alpha = 0.16f)
        drawPath(path, accent, style = Stroke(3.dp.toPx()))
    }
}

/** Baris Orang di panel info. */
@Composable
fun FaceRow(photo: Long, faces: List<PhotoFace>, actions: FaceActions, onDraw: () -> Unit) {
    val p = palette
    Label("Orang", type(13.5.sp, 700, p.ink2), Modifier.padding(start = 20.dp, top = 12.dp, bottom = 8.dp))
    LazyRow(contentPadding = PaddingValues(horizontal = 20.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        items(faces, key = { it.id }) { f ->
            val name = f.name.ifEmpty { "Siapa ini?" }
            var at by remember { mutableStateOf(Rect.Zero) }
            FaceChip(name, Modifier.press(name) { if (f.person != null && f.name.isNotEmpty()) actions.open(f) else actions.menu(f, at) }) {
                Portrait(actions.people, FaceRef(photo, f.area), Modifier.size(58.dp, 71.dp).onGloballyPositioned { at = it.boundsInRoot() })
            }
        }
        item {
            FaceChip("Tandai wajah", Modifier.press("Tandai wajah", onClick = onDraw)) {
                Box(Modifier.size(58.dp, 71.dp).clip(Arch).background(p.field), Alignment.Center) { GlyphIcon(Glyph.Add, p.ink2) }
            }
        }
    }
}

@Composable
private fun FaceChip(name: String, modifier: Modifier, face: @Composable () -> Unit) {
    Column(modifier.width(70.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        face()
        Label(name, type(13.sp, 600).copy(textAlign = TextAlign.Center), Modifier.padding(top = 5.dp), 2)
    }
}
