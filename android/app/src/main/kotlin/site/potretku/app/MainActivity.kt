package site.potretku.app

import android.content.Intent
import android.content.IntentSender
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import kotlinx.coroutines.CompletableDeferred
import site.potretku.ui.AppState
import site.potretku.ui.PotretkuApp
import site.potretku.ui.ThemeChoice

private val jakarta = FontFamily(
    Font(R.font.jakarta_500, FontWeight.Normal),
    Font(R.font.jakarta_500, FontWeight.Medium),
    Font(R.font.jakarta_600, FontWeight.SemiBold),
    Font(R.font.jakarta_700, FontWeight.Bold),
    Font(R.font.jakarta_800, FontWeight.ExtraBold),
)

class MainActivity : ComponentActivity() {
    private val backend get() = (application as PotretkuApplication).backend
    private var waiting: CompletableDeferred<Boolean>? = null

    private val confirm = registerForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) {
        waiting?.complete(it.resultCode == RESULT_OK)
        waiting = null
    }
    private val permission = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { result ->
        backend.permissionsChanged()
        // Android tidak lagi menampilkan pertanyaannya setelah ditolak dua kali. Satu-satunya jalan lewat Pengaturan.
        if (result.isNotEmpty() && result.values.none { it } && Permissions.wanted().none(::shouldShowRequestPermissionRationale)) openSettings()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        useFastestDisplay()
        setContent {
            val scope = rememberCoroutineScope()
            val app = remember { AppState(backend, scope) }
            val dark = when (app.theme) {
                ThemeChoice.System -> isSystemInDarkTheme()
                ThemeChoice.Dark -> true
                ThemeChoice.Light -> false
            }
            LaunchedEffect(dark, app.viewer?.chrome) {
                val black = dark || app.viewer?.chrome == false
                val style = if (black) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                enableEdgeToEdge(style, style)
                window.isNavigationBarContrastEnforced = false
            }
            BackHandler(app.canGoBack) { app.back() }
            PotretkuApp(app, jakarta, animationsOff(), WindowInsets.safeDrawing.asPaddingValues())
        }
        if (savedInstanceState == null && !Permissions.canRead(this)) permission.launch(Permissions.wanted())
    }

    override fun onStart() {
        super.onStart()
        backend.attach(this)
        backend.permissionsChanged()
    }

    override fun onStop() {
        backend.detach(this)
        super.onStop()
    }

    fun askPermission() = permission.launch(Permissions.wanted())

    /** Menampilkan konfirmasi Android, misalnya untuk membuang foto, lalu menunggu jawabannya. */
    suspend fun confirm(sender: IntentSender): Boolean {
        waiting?.complete(false)
        val answer = CompletableDeferred<Boolean>()
        waiting = answer
        confirm.launch(IntentSenderRequest.Builder(sender).build())
        return answer.await()
    }

    private fun openSettings() = startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))

    private fun animationsOff() = Settings.Global.getFloat(contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f

    /** Banyak HP menahan aplikasi baru di 60 Hz. Minta kecepatan layar tertinggi pada resolusi yang sama. */
    private fun useFastestDisplay() {
        val display = display ?: return
        val now = display.mode
        val best = display.supportedModes.filter { it.physicalWidth == now.physicalWidth && it.physicalHeight == now.physicalHeight }.maxByOrNull { it.refreshRate } ?: return
        window.attributes = window.attributes.apply { preferredDisplayModeId = best.modeId }
    }
}
