package site.potretku.app

import android.net.Uri
import android.view.TextureView
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import kotlinx.coroutines.delay
import site.potretku.ui.VideoControl

/** Pemutar video yang mengikuti [control]. TextureView dipakai supaya video ikut membesar dan bergeser bersama foto. */
@Composable
fun VideoSurface(uri: Uri, control: VideoControl, modifier: Modifier) {
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val player = remember(uri) {
        ExoPlayer.Builder(context).build().apply {
            setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MOVIE).build(), !control.motionPhoto)
            setHandleAudioBecomingNoisy(true)
            setMediaItem(MediaItem.fromUri(uri))
            prepare()
        }
    }
    DisposableEffect(player) {
        val listener = object : Player.Listener {
            override fun onRenderedFirstFrame() {
                control.shown = true
            }

            override fun onPlaybackStateChanged(state: Int) {
                if (state == Player.STATE_READY) control.duration = player.duration.coerceAtLeast(0)
                if (state == Player.STATE_ENDED) {
                    control.playing = false
                    control.ended = true
                }
            }

            override fun onPlayerError(error: PlaybackException) {
                control.failed = true
                control.shown = false
            }

            override fun onPlayWhenReadyChanged(ready: Boolean, reason: Int) {
                if (reason != Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST) control.playing = ready
            }
        }
        val pause = LifecycleEventObserver { _, e -> if (e == Lifecycle.Event.ON_STOP) control.playing = false }
        player.addListener(listener)
        owner.lifecycle.addObserver(pause)
        onDispose {
            owner.lifecycle.removeObserver(pause)
            player.removeListener(listener)
            player.release()
        }
    }
    LaunchedEffect(player, control.playing) {
        player.playWhenReady = control.playing
        while (control.playing) {
            control.position = player.currentPosition
            delay(33)
        }
    }
    LaunchedEffect(player, control.muted) { player.volume = if (control.muted) 0f else 1f }
    LaunchedEffect(player, control.seek) {
        control.seek?.let {
            player.seekTo(it)
            control.position = it
            control.seek = null
        }
    }
    AndroidView({ TextureView(it).also(player::setVideoTextureView) }, modifier.graphicsLayer { alpha = if (control.shown) 1f else 0f })
}
