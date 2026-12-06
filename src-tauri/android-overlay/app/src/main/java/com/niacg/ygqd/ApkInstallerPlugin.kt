package com.niacg.ygqd

import android.app.Activity
import android.app.PendingIntent
import android.content.Intent
import android.content.pm.PackageInstaller
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import java.io.File

/**
 * 应用内更新安装桥(与 src-tauri/src/commands/update.rs 对应)。
 *
 * 本文件属于仓库 overlay:由 scripts/apply-android-overlay.mjs 拷入 gen 工程,
 * 并在 AndroidManifest.xml 里登记 REQUEST_INSTALL_PACKAGES 权限。
 * Rust 侧插件注册名 "apk-installer"(register_android_plugin),command 为 install。
 *
 * 安装流程:Rust 下载 APK 到 cacheDir/updates 并校验 sha256 → 本插件经
 * PackageInstaller 会话把包交给系统(API 21+,无需 FileProvider/存储权限)→
 * 系统弹安装确认,用户点确认后覆盖安装(签名须与当前一致,即同一把 release.keystore)。
 */
@InvokeArg
class InstallArgs {
  lateinit var path: String
}

@TauriPlugin
class ApkInstallerPlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun install(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(InstallArgs::class.java)
      val file = File(args.path)
      if (!file.isFile) throw IllegalArgumentException("安装包不存在: ${args.path}")

      val installer = activity.packageManager.packageInstaller
      val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
      val sessionId = installer.createSession(params)
      installer.openSession(sessionId).use { session ->
        session.openWrite("base.apk", 0, -1).use { out ->
          file.inputStream().use { input -> input.copyTo(out) }
          session.fsync(out)
        }
        // 会话已持有完整包体,应用缓存里的副本可删
        file.delete()
        // commit 触发系统安装确认弹窗;结果不需要回来,PendingIntent 指向主界面即可
        val callback = Intent(activity, MainActivity::class.java)
        val pending = PendingIntent.getActivity(
          activity,
          sessionId,
          callback,
          PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE,
        )
        session.commit(pending.intentSender)
      }
      invoke.resolve()
    } catch (ex: Exception) {
      invoke.reject(ex.message)
    }
  }
}
