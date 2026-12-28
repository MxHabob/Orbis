package orbis.live

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.MediaRecorder
import android.media.ToneGenerator
import android.os.Build
import android.os.Handler
import android.os.Looper
import expo.modules.kotlin.functions.Queues
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import kotlin.math.abs
import kotlin.math.max

class LivePreviewAudioModule : Module() {
  private val main = Handler(Looper.getMainLooper())
  @Volatile private var tone: ToneGenerator? = null
  private val toneLock = Any()
  private val releaseTone = Runnable {
    val current = synchronized(toneLock) {
      val t = tone
      tone = null
      t
    }
    runCatching { current?.release() }
  }
  private var unregister: (() -> Unit)? = null
  @Volatile private var recorder: AudioRecord? = null
  private var reader: Thread? = null

  private fun audio(): AudioManager =
    requireNotNull(appContext.reactContext?.getSystemService(AudioManager::class.java))

  private fun output(): Map<String, Any> {
    val manager = audio()
    val outputs = manager.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
    val device = if (Build.VERSION.SDK_INT >= 31 && manager.mode == AudioManager.MODE_IN_COMMUNICATION) {
      manager.communicationDevice
    } else null
    val external = outputs.firstOrNull {
      it.type in listOf(AudioDeviceInfo.TYPE_WIRED_HEADSET, AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
        AudioDeviceInfo.TYPE_USB_HEADSET, AudioDeviceInfo.TYPE_BLUETOOTH_SCO,
        AudioDeviceInfo.TYPE_BLUETOOTH_A2DP, AudioDeviceInfo.TYPE_BLE_HEADSET)
    }
    val route = device ?: external
    val kind = when (route?.type) {
      AudioDeviceInfo.TYPE_BUILTIN_EARPIECE -> "earpiece"
      AudioDeviceInfo.TYPE_BUILTIN_SPEAKER -> "speaker"
      null -> "default"
      else -> "headset"
    }
    return mapOf(
      "kind" to kind,
      "name" to if (kind == "headset") route?.productName?.toString().orEmpty() else "",
      "hasReceiver" to outputs.any { it.type == AudioDeviceInfo.TYPE_BUILTIN_EARPIECE }
    )
  }

  private fun watchRoutes() {
    val manager = audio()
    val callback = object : AudioDeviceCallback() {
      override fun onAudioDevicesAdded(added: Array<AudioDeviceInfo>) = changed()
      override fun onAudioDevicesRemoved(removed: Array<AudioDeviceInfo>) = changed()
    }
    manager.registerAudioDeviceCallback(callback, main)
    if (Build.VERSION.SDK_INT >= 31) {
      val listener = AudioManager.OnCommunicationDeviceChangedListener { changed() }
      manager.addOnCommunicationDeviceChangedListener(requireNotNull(appContext.reactContext).mainExecutor, listener)
      unregister = {
        manager.removeOnCommunicationDeviceChangedListener(listener)
        manager.unregisterAudioDeviceCallback(callback)
      }
    } else {
      unregister = { manager.unregisterAudioDeviceCallback(callback) }
    }
  }

  private fun changed() {
    if (unregister != null) sendEvent("onOutputChanged", emptyMap<String, String>())
  }

  // Only the peak crosses the bridge. PCM never leaves this buffer.
  @Synchronized
  private fun startMeter() {
    if (recorder != null) return
    val context = requireNotNull(appContext.reactContext)
    check(context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED)
    val rate = 16000
    val mono = AudioFormat.CHANNEL_IN_MONO
    val pcm = AudioFormat.ENCODING_PCM_16BIT
    val samples = ShortArray(rate / 10)
    val buffer = max(AudioRecord.getMinBufferSize(rate, mono, pcm), samples.size * 4)
    val input = AudioRecord(MediaRecorder.AudioSource.VOICE_COMMUNICATION, rate, mono, pcm, buffer)
    try {
      input.startRecording()
      check(input.recordingState == AudioRecord.RECORDSTATE_RECORDING)
    } catch (error: RuntimeException) {
      input.release()
      throw error
    }
    recorder = input
    reader = Thread({
      while (recorder === input) {
        val n = input.read(samples, 0, samples.size)
        if (recorder !== input) break
        if (n <= 0) {
          sendEvent("onMicInterrupted", emptyMap<String, String>())
          break
        }
        var peak = 0
        for (i in 0 until n) peak = max(peak, abs(samples[i].toInt()))
        sendEvent("onMicLevel", mapOf("level" to peak / 32768.0))
      }
    }, "LiveMicCheck").apply { start() }
  }

  @Synchronized
  private fun stopMeter() {
    val input = recorder ?: return
    recorder = null
    try {
      input.stop()
    } finally {
      reader?.join()
      reader = null
      input.release()
    }
  }

  private fun close() {
    main.removeCallbacks(releaseTone)
    releaseTone.run()
    stopMeter()
  }

  override fun definition() = ModuleDefinition {
    Name("OrbisLivePreviewAudio")
    Events("onOutputChanged", "onMicLevel", "onMicInterrupted")
    OnStartObserving("onOutputChanged") { watchRoutes() }
    OnStopObserving("onOutputChanged") {
      unregister?.invoke()
      unregister = null
    }
    AsyncFunction("output") { output() }
    AsyncFunction("monitorMic") { enabled: Boolean ->
      if (enabled) startMeter() else stopMeter()
    }
    AsyncFunction("testOutput") {
      main.removeCallbacks(releaseTone)
      releaseTone.run()
      val player = ToneGenerator(AudioManager.STREAM_VOICE_CALL, 45)
      synchronized(toneLock) {
        tone = player
      }
      main.postDelayed(releaseTone, 650)
      check(player.startTone(ToneGenerator.TONE_PROP_ACK, 450))
    }.runOnQueue(Queues.MAIN)
    AsyncFunction("close") { close() }
    OnActivityEntersBackground { close() }
    OnDestroy {
      unregister?.invoke()
      unregister = null
      close()
    }
  }
}
