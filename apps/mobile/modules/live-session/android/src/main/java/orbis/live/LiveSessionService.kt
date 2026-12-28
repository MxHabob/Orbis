package orbis.live

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import androidx.core.app.NotificationCompat
import androidx.core.content.IntentCompat
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.ResultReceiver
import android.util.Log

class LiveSessionService : Service() {
  companion object {
    const val STARTED = 1
    const val FAILED = 2
  }

  override fun onBind(intent: Intent?) = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    if (intent == null) {
      stopSelfResult(startId)
      return START_NOT_STICKY
    }
    val result = IntentCompat.getParcelableExtra(intent, "result", ResultReceiver::class.java)
    try {
      val channel = "orbis.live"
      val title = intent.getStringExtra("title") ?: applicationInfo.loadLabel(packageManager).toString()
      if (Build.VERSION.SDK_INT >= 26) {
        getSystemService(NotificationManager::class.java)?.createNotificationChannel(
          NotificationChannel(channel, title, NotificationManager.IMPORTANCE_LOW)
        )
      }
      val notification = NotificationCompat.Builder(this, channel)
        .setSmallIcon(applicationInfo.icon)
        .setContentTitle(title)
        .setContentIntent(PendingIntent.getActivity(this, 0,
          packageManager.getLaunchIntentForPackage(packageName), PendingIntent.FLAG_IMMUTABLE))
        .setOngoing(true)
        .setOnlyAlertOnce(true)
        .build()
      if (Build.VERSION.SDK_INT >= 30) {
        var type = ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
        if (intent.getBooleanExtra("mic", false)) type = type or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
        if (intent.getBooleanExtra("camera", false)) type = type or ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA
        try {
          startForeground(7612, notification, type)
        } catch (securityError: SecurityException) {
          Log.w("OrbisLive", "Falling back to mediaPlayback foreground service", securityError)
          startForeground(7612, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
        }
      } else {
        startForeground(7612, notification)
      }
      result?.send(STARTED, null)
    } catch (error: RuntimeException) {
      Log.w("OrbisLive", "Foreground media unavailable", error)
      result?.send(FAILED, null)
      stopSelfResult(startId)
    }
    return START_NOT_STICKY
  }
}
