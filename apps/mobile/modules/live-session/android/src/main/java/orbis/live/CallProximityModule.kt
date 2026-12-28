package orbis.live

import android.content.Context
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.util.Log
import androidx.annotation.RequiresApi
import expo.modules.kotlin.functions.Queues
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition

// The system blanks the display and blocks touch only while the sensor is covered.
class CallProximityModule : Module() {
  private var audio: AudioManager? = null
  private var wakeLock: PowerManager.WakeLock? = null
  private var speaker = true
  private val main = Handler(Looper.getMainLooper())
  private val refresh = Runnable { updateRoute() }
  private var removeListener: (() -> Unit)? = null

  private val devices = object : AudioDeviceCallback() {
    override fun onAudioDevicesAdded(addedDevices: Array<AudioDeviceInfo>) = refreshLegacyRoute()
    override fun onAudioDevicesRemoved(removedDevices: Array<AudioDeviceInfo>) = refreshLegacyRoute()
  }

  // AudioSwitch applies its pre-Android 12 routing on the main queue.
  private fun refreshLegacyRoute() {
    main.removeCallbacks(refresh)
    main.postDelayed(refresh, 250)
  }

  @RequiresApi(31)
  private fun observeRoute(manager: AudioManager, context: Context) {
    val listener = AudioManager.OnCommunicationDeviceChangedListener { updateRoute() }
    manager.addOnCommunicationDeviceChangedListener(context.mainExecutor, listener)
    removeListener = { manager.removeOnCommunicationDeviceChangedListener(listener) }
  }

  @Suppress("DEPRECATION")
  private fun updateRoute() {
    val manager = audio ?: return
    val lock = wakeLock ?: return
    val receiver = if (Build.VERSION.SDK_INT >= 31) {
      manager.communicationDevice?.type == AudioDeviceInfo.TYPE_BUILTIN_EARPIECE
    } else {
      !speaker && !manager.isSpeakerphoneOn && !manager.isBluetoothScoOn &&
        !manager.isWiredHeadsetOn && manager.getDevices(AudioManager.GET_DEVICES_OUTPUTS).any {
          it.type == AudioDeviceInfo.TYPE_BUILTIN_EARPIECE
        }
    }
    if (receiver && !lock.isHeld) runCatching { lock.acquire() }
    if (!receiver && lock.isHeld) runCatching { lock.release() }
  }

  private fun stop() {
    main.removeCallbacks(refresh)
    runCatching { removeListener?.invoke() }
    removeListener = null
    audio = null
    wakeLock?.let { if (it.isHeld) runCatching { it.release() } }
    wakeLock = null
  }

  private fun monitor(connected: Boolean, speakerOn: Boolean) {
    if (!connected) {
      stop()
      return
    }
    speaker = speakerOn
    if (audio == null) {
      val context = appContext.reactContext?.applicationContext ?: return
      val power = context.getSystemService(PowerManager::class.java) ?: return
      if (!power.isWakeLockLevelSupported(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK)) return
      val manager = context.getSystemService(AudioManager::class.java) ?: return
      wakeLock = power.newWakeLock(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK, "Orbis:CallProximity")
      audio = manager
      if (Build.VERSION.SDK_INT >= 31) {
        observeRoute(manager, context)
      } else {
        manager.registerAudioDeviceCallback(devices, main)
        removeListener = { manager.unregisterAudioDeviceCallback(devices) }
      }
    }
    updateRoute()
    if (Build.VERSION.SDK_INT < 31) refreshLegacyRoute()
  }

  override fun definition() = ModuleDefinition {
    Name("OrbisCallProximity")
    AsyncFunction("monitor") { connected: Boolean, speakerOn: Boolean ->
      try {
        monitor(connected, speakerOn)
      } catch (error: RuntimeException) {
        stop()
        Log.w("OrbisLive", "Proximity monitoring unavailable", error)
      }
    }.runOnQueue(Queues.MAIN)
    OnActivityDestroys { stop() }
    OnDestroy { stop() }
  }
}
