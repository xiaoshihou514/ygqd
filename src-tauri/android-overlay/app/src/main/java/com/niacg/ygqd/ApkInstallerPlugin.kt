package com.niacg.ygqd

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.os.Build
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.util.Log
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
 * 并在 AndroidManifest.xml 里登记 REQUEST_INSTALL_PACKAGES 权限与
 * InstallResultReceiver(系统安装结果回调)。
 * Rust 侧插件注册名 "apk-installer"(register_android_plugin),command 为 install。
 *
 * 安装流程:Rust 下载 APK 到 cacheDir/updates 并校验 sha256 → 本插件经
 * PackageInstaller 会话把包交给系统(API 21+,无需 FileProvider/存储权限)→
 * 系统回 STATUS_PENDING_USER_ACTION,由 InstallResultReceiver 拉起确认弹窗,
 * 用户点确认后覆盖安装(签名须与当前一致,即同一把 release.keystore)。
 */
@InvokeArg
class InstallArgs {
  lateinit var path: String
}

/**
 * 安装会话状态回调。
 *
 * commit 的 PendingIntent 必须指向这里而不是 Activity:系统要求用户确认时
 * 只回 STATUS_PENDING_USER_ACTION + EXTRA_INTENT(确认页),需要应用自己
 * startActivity 才会出现系统安装界面;指向 MainActivity 只会把主界面拉到
 * 前台、弹窗永远不出现。清单注册(exported=false,显式广播,同进程投递)。
 */
class InstallResultReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, -1)) {
      PackageInstaller.STATUS_PENDING_USER_ACTION -> {
        val confirm =
          if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java)
          } else {
            @Suppress("DEPRECATION")
            intent.getParcelableExtra(Intent.EXTRA_INTENT)
          }
        if (confirm != null) {
          confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
          context.startActivity(confirm)
        }
      }
      PackageInstaller.STATUS_SUCCESS ->
        Log.i(TAG, "更新安装完成")
      else ->
        Log.w(
          TAG,
          "更新安装未成功: status=${intent.getIntExtra(PackageInstaller.EXTRA_STATUS, -1)}" +
            " msg=${intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}",
        )
    }
  }

  private companion object {
    const val TAG = "ApkInstaller"
  }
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
        // commit 后系统经该广播回安装状态;用户确认弹窗由接收器拉起
        val callback = Intent(activity, InstallResultReceiver::class.java)
        val pending = PendingIntent.getBroadcast(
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
