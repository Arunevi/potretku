package site.potretku.app

import android.Manifest
import android.content.Intent
import android.content.IntentSender
import android.content.pm.PackageManager
import android.app.KeyguardManager
import android.graphics.Color
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.CancellationSignal
import android.provider.Settings
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.PredictiveBackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import kotlinx.coroutines.CancellationException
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
    private var relock: (() -> Unit)? = null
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

    /** Ditolak pun kiriman tetap jalan, hanya tanpa notifikasi kemajuan. */
    private val notifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) {}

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
            LaunchedEffect(dark, app.viewer?.chrome, app.story == null) {
                val black = dark || app.viewer?.chrome == false || app.story != null
                val style = if (black) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                enableEdgeToEdge(style, style)
                window.isNavigationBarContrastEnforced = false
            }
            // Halaman ikut tertarik jari, dan kembali ke tempatnya kalau gerakannya dibatalkan.
            PredictiveBackHandler(app.canGoBack) { moves ->
                try {
                    moves.collect { app.backGesture(it.progress) }
                    app.back()
                } catch (e: CancellationException) {
                    app.backGesture(0f)
                    throw e
                }
            }
            DisposableEffect(app) {
                relock = app::lockAgain
                onDispose { relock = null }
            }
            // Isi folder terkunci tidak ikut tampil di daftar aplikasi terakhir atau tangkapan layar.
            LaunchedEffect(app.unlocked) {
                if (app.unlocked) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE) else window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
            }
            PotretkuApp(app, jakarta, animationsOff(), WindowInsets.safeDrawing.asPaddingValues())
        }
        if (savedInstanceState == null) opened(intent)
        if (savedInstanceState == null && !Permissions.canRead(this)) permission.launch(Permissions.wanted())
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        opened(intent)
    }

    /** Dibuka dari kode QR di NAS, atau dari notifikasi kiriman. */
    private fun opened(i: Intent) {
        backend.syncer.openLink(i.data)
        if (i.getBooleanExtra(OPEN_SYNC, false)) backend.syncer.showPage.value = true
    }

    override fun onStart() {
        super.onStart()
        backend.attach(this)
        backend.permissionsChanged()
    }

    override fun onStop() {
        relock?.invoke()
        backend.detach(this)
        super.onStop()
    }

    fun askNotifications() {
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) notifications.launch(Manifest.permission.POST_NOTIFICATIONS)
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

    /** Sidik jari, wajah, atau kunci layar. HP yang tidak dikunci sama sekali tidak bisa ditanya. */
    suspend fun unlock(): Boolean {
        if (!getSystemService(KeyguardManager::class.java).isDeviceSecure) return true
        val answer = CompletableDeferred<Boolean>()
        BiometricPrompt.Builder(this).setTitle("Buka folder terkunci").setAllowedAuthenticators(Authenticators.BIOMETRIC_WEAK or Authenticators.DEVICE_CREDENTIAL).build()
            .authenticate(CancellationSignal(), mainExecutor, object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult?) {
                    answer.complete(true)
                }

                override fun onAuthenticationError(code: Int, text: CharSequence?) {
                    answer.complete(false)
                }
            })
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

    companion object {
        const val OPEN_SYNC = "sync"
    }
}
