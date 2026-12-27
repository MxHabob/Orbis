package orbis.live

import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import java.io.File
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.atomic.AtomicBoolean
import javax.net.ssl.HttpsURLConnection

class AppUpdateFileProvider : FileProvider()

class AppUpdateModule : Module() {
  private val busy = AtomicBoolean(false)

  private fun download(source: URL, target: File, checksum: String) {
    var url = source
    val maxSize = 512L * 1024 * 1024
    repeat(5) {
      require(url.protocol == "https" && url.userInfo == null && url.port in listOf(-1, 443))
      require(url.host == "mulverse.com" || url.host.endsWith(".mulverse.com"))
      val connection = url.openConnection() as HttpsURLConnection
      try {
        connection.instanceFollowRedirects = false
        connection.connectTimeout = 15000
        connection.readTimeout = 30000
        connection.setRequestProperty("Accept-Encoding", "identity")
        if (connection.responseCode in listOf(301, 302, 303, 307, 308)) {
          url = URL(url, requireNotNull(connection.getHeaderField("Location")))
          return@repeat
        }
        check(connection.responseCode == 200)
        val length = connection.contentLengthLong
        check(length <= maxSize)
        val digest = MessageDigest.getInstance("SHA-256")
        var total = 0L
        var lastPercent = -1
        connection.inputStream.use { input ->
          target.outputStream().buffered().use { output ->
            val buffer = ByteArray(64 * 1024)
            while (true) {
              val bytes = input.read(buffer)
              if (bytes < 0) break
              total += bytes
              check(total <= maxSize)
              digest.update(buffer, 0, bytes)
              output.write(buffer, 0, bytes)
              if (length > 0) {
                val percent = (100 * total / length).toInt()
                if (percent != lastPercent) {
                  lastPercent = percent
                  sendEvent("onProgress", mapOf("percent" to percent))
                }
              }
            }
          }
        }
        check(total > 0 && (length < 0 || total == length))
        if (checksum.isNotEmpty()) {
          val actual = digest.digest().joinToString("") { "%02x".format(it) }
          check(actual.equals(checksum, ignoreCase = true))
        }
        return
      } finally {
        connection.disconnect()
      }
    }
    error("Too many redirects")
  }

  @Suppress("DEPRECATION")
  private fun verify(context: Context, apk: File, version: String) {
    val pm = context.packageManager
    val flags = if (Build.VERSION.SDK_INT >= 28) PackageManager.GET_SIGNING_CERTIFICATES
                else PackageManager.GET_SIGNATURES
    val current = pm.getPackageInfo(context.packageName, flags)
    val update = requireNotNull(pm.getPackageArchiveInfo(apk.path, flags))
    check(update.packageName == current.packageName && update.versionName == version)
    fun code(info: PackageInfo) =
      if (Build.VERSION.SDK_INT >= 28) info.longVersionCode else info.versionCode.toLong()
    fun signers(info: PackageInfo) =
      if (Build.VERSION.SDK_INT >= 28) info.signingInfo?.apkContentsSigners?.toSet()
      else info.signatures?.toSet()
    check(code(update) > code(current))
    val installed = signers(current)
    check(!installed.isNullOrEmpty() && installed == signers(update))
  }

  override fun definition() = ModuleDefinition {
    Name("OrbisAppUpdate")
    Events("onProgress")
    AsyncFunction("install") { url: String, version: String, checksum: String ->
      check(busy.compareAndSet(false, true))
      try {
        val activity = requireNotNull(appContext.currentActivity)
        val pm = activity.packageManager
        val declared = pm.getPackageInfo(activity.packageName, PackageManager.GET_PERMISSIONS)
          .requestedPermissions?.contains(android.Manifest.permission.REQUEST_INSTALL_PACKAGES) == true
        if (!declared) return@AsyncFunction "store"
        if (Build.VERSION.SDK_INT >= 26 && !pm.canRequestPackageInstalls()) {
          activity.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
            Uri.fromParts("package", activity.packageName, null)))
          return@AsyncFunction "permission"
        }
        require(checksum.isEmpty() || checksum.matches(Regex("[a-fA-F0-9]{64}")))
        val directory = File(activity.cacheDir, "app-updates").apply { mkdirs() }
        val apk = File(directory, "update.apk")
        try {
          download(URL(url), apk, checksum)
          verify(activity, apk, version)
          check(appContext.currentActivity === activity && !activity.isFinishing)
          val uri = FileProvider.getUriForFile(activity, activity.packageName + ".updates", apk)
          activity.startActivity(Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
          })
          "installer"
        } catch (failure: Exception) {
          apk.delete()
          throw failure
        }
      } finally {
        busy.set(false)
      }
    }
  }
}
