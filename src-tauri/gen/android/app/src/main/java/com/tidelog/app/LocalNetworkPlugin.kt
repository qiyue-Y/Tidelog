package com.tidelog.app

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.ActivityCompat
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

@TauriPlugin(
  permissions = [
    Permission(
      alias = "localNetwork",
      strings = [Manifest.permission.ACCESS_LOCAL_NETWORK]
    )
  ]
)
class LocalNetworkPlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun ensurePermission(invoke: Invoke) {
    if (Build.VERSION.SDK_INT < 37 || isGranted()) {
      invoke.resolve()
      return
    }
    requestPermissionForAlias("localNetwork", invoke, "onPermissionResult")
  }

  @PermissionCallback
  fun onPermissionResult(invoke: Invoke) {
    if (Build.VERSION.SDK_INT < 37 || isGranted()) {
      invoke.resolve()
    } else {
      invoke.reject("未允许访问本地网络，无法扫描附近电脑；可在系统设置中开启")
    }
  }

  private fun isGranted(): Boolean {
    return ActivityCompat.checkSelfPermission(
      activity,
      Manifest.permission.ACCESS_LOCAL_NETWORK
    ) == PackageManager.PERMISSION_GRANTED
  }
}
