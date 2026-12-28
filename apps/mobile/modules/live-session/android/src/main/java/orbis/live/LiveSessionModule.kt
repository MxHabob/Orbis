package orbis.live

import android.app.PendingIntent
import android.app.PictureInPictureParams
import android.app.RemoteAction
import android.content.BroadcastReceiver
import android.content.Context
import android.content.IntentFilter
import android.graphics.drawable.Icon
import androidx.core.content.ContextCompat
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.ResultReceiver
import android.util.Rational
import androidx.activity.ComponentActivity
import androidx.core.app.PictureInPictureModeChangedInfo
import androidx.core.util.Consumer
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import expo.modules.kotlin.records.Field
import expo.modules.kotlin.records.Record
import expo.modules.kotlin.functions.Queues

class LiveOptions : Record {
  @Field var connected = false
  @Field var allowPip = false
  @Field var mic = false
  @Field var camera = false
  @Field var title = ""
  @Field var stopLabel = ""
}

private data class MediaSettings(val mic: Boolean, val camera: Boolean, val title: String)

class LiveSessionModule : Module() {
  private var active = false
  private var allowPip = false
  private var owner: ComponentActivity? = null
  private var receiverRegistered = false
  private var stopLabel = ""
  private var mediaSettings: MediaSettings? = null
  private var requestedMedia: MediaSettings? = null
  private var generation = 0
  private val stopAction = "orbis.live.STOP_SHARING"
  private val receiver = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      if (active && stopLabel.isNotBlank() && intent.action == stopAction) {
        sendEvent("onStopSharing", emptyMap<String, Any>())
      }
    }
  }
  private val listener = Consumer<PictureInPictureModeChangedInfo> {
    sendEvent("onPip", mapOf("active" to it.isInPictureInPictureMode))
  }

  @android.annotation.TargetApi(26)
  private fun pipParams(activity: ComponentActivity): PictureInPictureParams {
    val builder = PictureInPictureParams.Builder().setAspectRatio(Rational(9, 16))
    if (Build.VERSION.SDK_INT >= 31) builder.setAutoEnterEnabled(allowPip)
    val actions = if (stopLabel.isBlank()) emptyList() else {
      val intent = Intent(stopAction).setPackage(activity.packageName)
      val pending = PendingIntent.getBroadcast(activity, 0, intent, PendingIntent.FLAG_IMMUTABLE)
      val icon = Icon.createWithResource(activity, android.R.drawable.ic_media_pause)
      listOf(RemoteAction(icon, stopLabel, stopLabel, pending))
    }
    return builder.setActions(actions).build()
  }

  private fun minimize(): Boolean {
    val activity = owner ?: return false
    if (Build.VERSION.SDK_INT < 26 || !active || !allowPip || activity.isFinishing || activity.isInPictureInPictureMode) return false
    return runCatching {
      activity.enterPictureInPictureMode(
        pipParams(activity)
      )
    }.getOrDefault(false)
  }

  private fun stop() {
    active = false
    allowPip = false
    stopLabel = ""
    generation++
    requestedMedia = null
    mediaSettings = null
    if (Build.VERSION.SDK_INT >= 26) {
      owner?.let { activity ->
        if (!activity.isDestroyed && activity.packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)) {
          runCatching { activity.setPictureInPictureParams(pipParams(activity)) }
        }
      }
    }
    if (receiverRegistered) {
      runCatching { owner?.unregisterReceiver(receiver) }
      receiverRegistered = false
    }
    runCatching { owner?.removeOnPictureInPictureModeChangedListener(listener) }
    owner = null
    runCatching {
      appContext.reactContext?.let { it.stopService(Intent(it, LiveSessionService::class.java)) }
    }
  }

  // Only media changes require service updates. PiP actions and sheets are independent.
  private fun updateMedia(activity: ComponentActivity, settings: MediaSettings) {
    if (requestedMedia == settings) return
    requestedMedia = settings
    val request = ++generation
    val result = object : ResultReceiver(Handler(Looper.getMainLooper())) {
      override fun onReceiveResult(resultCode: Int, resultData: Bundle?) {
        if (generation != request) return
        if (resultCode == LiveSessionService.STARTED) {
          mediaSettings = settings
        } else {
          mediaSettings = null
          sendEvent("onBackgroundError", emptyMap<String, Any>())
        }
      }
    }
    val intent = Intent(activity, LiveSessionService::class.java)
      .putExtra("title", settings.title)
      .putExtra("mic", settings.mic)
      .putExtra("camera", settings.camera)
      .putExtra("result", result)
    try {
      ContextCompat.startForegroundService(activity, intent)
    } catch (error: RuntimeException) {
      android.util.Log.w("OrbisLive", "Cannot start background audio", error)
      result.send(LiveSessionService.FAILED, null)
    }
  }

  override fun definition() = ModuleDefinition {
    Name("OrbisLiveSession")
    Events("onPip", "onStopSharing", "onBackgroundError")

    AsyncFunction("configure") { options: LiveOptions ->
      if (!options.connected) {
        stop()
        return@AsyncFunction false
      }
      val activity = appContext.currentActivity as? ComponentActivity
        ?: owner ?: return@AsyncFunction false
      if (owner !== activity) {
        runCatching { owner?.removeOnPictureInPictureModeChangedListener(listener) }
        if (receiverRegistered) {
          runCatching { owner?.unregisterReceiver(receiver) }
          receiverRegistered = false
        }
        runCatching {
          ContextCompat.registerReceiver(activity, receiver, IntentFilter(stopAction), ContextCompat.RECEIVER_NOT_EXPORTED)
          receiverRegistered = true
        }
        owner = activity
        runCatching { activity.addOnPictureInPictureModeChangedListener(listener) }
      }
      active = true
      stopLabel = options.stopLabel
      val supported = Build.VERSION.SDK_INT >= 26 &&
        activity.packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)
      allowPip = supported && options.allowPip
      if (Build.VERSION.SDK_INT >= 26 && supported) {
        runCatching { activity.setPictureInPictureParams(pipParams(activity)) }
      }
      updateMedia(activity, MediaSettings(options.mic, options.camera, options.title))
      supported
    }.runOnQueue(Queues.MAIN)

    AsyncFunction("stop") { stop() }.runOnQueue(Queues.MAIN)
    AsyncFunction("minimize") { minimize() }.runOnQueue(Queues.MAIN)
    OnUserLeavesActivity {
      if (Build.VERSION.SDK_INT < 31) minimize()
    }
    OnActivityEntersForeground {
      // New foreground service types can be denied while the app is hidden.
      val activity = owner
      val settings = requestedMedia
      if (activity != null && settings != null && settings != mediaSettings) {
        requestedMedia = null
        updateMedia(activity, settings)
      }
    }
    OnActivityDestroys { stop() }
    OnDestroy { stop() }
  }
}
