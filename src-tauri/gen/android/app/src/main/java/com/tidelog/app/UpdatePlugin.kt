package com.tidelog.app

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.security.MessageDigest

@InvokeArg
class InstallApkArgs {
  lateinit var path: String
  lateinit var sha256: String
  var size: Long = 0
}

@TauriPlugin
class UpdatePlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun appVersion(invoke: Invoke) {
    val info = activity.packageManager.getPackageInfo(activity.packageName, 0)
    val code = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
      info.longVersionCode
    } else {
      @Suppress("DEPRECATION")
      info.versionCode.toLong()
    }
    val result = JSObject()
    result.put("versionName", info.versionName ?: "")
    result.put("versionCode", code)
    invoke.resolve(result)
  }

  @Command
  fun installApk(invoke: Invoke) {
    val args = invoke.parseArgs(InstallApkArgs::class.java)
    val updatesDir = File(activity.cacheDir, "updates").canonicalFile
    val file = File(args.path).canonicalFile
    if (!file.path.startsWith(updatesDir.path + File.separator) || !file.name.endsWith(".apk")) {
      invoke.reject("更新包路径无效")
      return
    }
    if (!file.isFile) {
      invoke.reject("更新包不存在，请重新下载")
      return
    }
    if (args.size <= 0 || file.length() != args.size) {
      invoke.reject("更新包大小不一致，请重新下载")
      return
    }
    if (!digest(file).equals(args.sha256.trim(), ignoreCase = true)) {
      invoke.reject("更新包校验失败，请重新下载")
      return
    }
    val result = JSObject()
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
      !activity.packageManager.canRequestPackageInstalls()
    ) {
      result.put("status", "permission_required")
      invoke.resolve(result)
      return
    }
    try {
      val uri = FileProvider.getUriForFile(
        activity,
        activity.packageName + ".fileprovider",
        file
      )
      val intent = Intent(Intent.ACTION_VIEW).apply {
        setDataAndType(uri, "application/vnd.android.package-archive")
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      }
      activity.startActivity(intent)
      result.put("status", "started")
      invoke.resolve(result)
    } catch (_: ActivityNotFoundException) {
      invoke.reject("未找到系统安装器")
    } catch (error: Exception) {
      invoke.reject("无法启动系统安装器：${error.message ?: error.javaClass.simpleName}")
    }
  }

  @Command
  fun openInstallSettings(invoke: Invoke) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      val intent = Intent(
        Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
        Uri.parse("package:${activity.packageName}")
      ).apply {
        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      }
      activity.startActivity(intent)
    }
    invoke.resolve()
  }

  private fun digest(file: File): String {
    val md = MessageDigest.getInstance("SHA-256")
    file.inputStream().use { input ->
      val buffer = ByteArray(64 * 1024)
      while (true) {
        val read = input.read(buffer)
        if (read <= 0) break
        md.update(buffer, 0, read)
      }
    }
    return md.digest().joinToString("") { "%02x".format(it.toInt() and 0xff) }
  }
}
