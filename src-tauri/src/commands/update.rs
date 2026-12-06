//! 应用更新(重构笔 3:按域分组)
//!
//! 发布形态:两条 CI 流水线把 APK / AppImage 滚动发布到仓库的 `nightly`
//! 预发布(release body 记录构建 commit,资产旁挂同名 .sha256)。
//! 本模块:nightly 检查(commit 主判、资产时间兜底)+ 下载(进度经 Channel
//! 回传 + sha256 校验)+ 安装(Android 走 Kotlin 插件调起系统安装器,
//! Linux 原位替换 AppImage 并重启)。

use crate::models::*;
use crate::reqwest_error;
use sha2::Digest;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

/// nightly 预发布的 GitHub API 地址(与 .github/workflows/*-nightly.yml 发布目标一致)
const RELEASE_API: &str = "https://api.github.com/repos/xiaoshihou514/ygqd/releases/tags/nightly";
/// GitHub API 要求 UA;顺带带出版本号便于服务端观察
const UA: &str = concat!("ygqd/", env!("CARGO_PKG_VERSION"));
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const TIMEOUT: Duration = Duration::from_secs(30);

/// 当前平台对应的 nightly 资产名;其余平台不支持应用内更新
#[cfg(target_os = "android")]
const ASSET_NAME: &str = "ygqd-nightly.apk";
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const ASSET_NAME: &str = "ygqd-linux-x86_64.AppImage";

#[cfg(not(any(
    target_os = "android",
    all(target_os = "linux", target_arch = "x86_64")
)))]
const UNSUPPORTED: &str = "当前平台暂无应用内更新,请到发布页手动下载";

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(UA)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(TIMEOUT)
        .build()
        .map_err(reqwest_error)
}

#[tauri::command(async)]
pub(crate) fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        commit: env!("YGQD_COMMIT").into(),
        built_at: env!("YGQD_BUILD_EPOCH_MS").parse().ok(),
        platform: if cfg!(target_os = "android") {
            "android"
        } else {
            "linux"
        }
        .into(),
    }
}

/// days-from-civil(Howard Hinnant):公历日期 → 自 1970-01-01 的天数
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (m + 9).rem_euclid(12);
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// GitHub API 时间(固定 `YYYY-MM-DDTHH:MM:SSZ` 形态)→ epoch 毫秒
fn github_time_ms(s: &str) -> Option<i64> {
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-');
    let (y, m, day) = (
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
    );
    let mut t = time.strip_suffix('Z')?.split(':');
    let (hh, mm, ss) = (
        t.next()?.parse::<i64>().ok()?,
        t.next()?.parse::<i64>().ok()?,
        t.next()?.parse::<i64>().ok()?,
    );
    Some((days_from_civil(y, m, day) * 86400 + hh * 3600 + mm * 60 + ss) * 1000)
}

#[tauri::command]
pub(crate) async fn check_update() -> Result<UpdateInfo, String> {
    #[cfg(not(any(
        target_os = "android",
        all(target_os = "linux", target_arch = "x86_64")
    )))]
    return Err(UNSUPPORTED.into());

    #[cfg(any(
        target_os = "android",
        all(target_os = "linux", target_arch = "x86_64")
    ))]
    {
        let release: serde_json::Value = http_client()?
            .get(RELEASE_API)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(reqwest_error)?
            .json()
            .await
            .map_err(reqwest_error)?;
        let assets = release["assets"].as_array().ok_or("更新信息格式异常")?;
        let asset = assets
            .iter()
            .find(|a| a["name"].as_str() == Some(ASSET_NAME))
            .ok_or("该平台的安装包尚未发布,请稍后再试")?;
        let sha256_url = assets
            .iter()
            .find(|a| a["name"].as_str() == Some(&format!("{ASSET_NAME}.sha256")))
            .and_then(|a| a["browser_download_url"].as_str())
            .ok_or("更新校验文件缺失,请稍后再试")?;
        // release body 首行形如 "Automated nightly from `<commit>`."
        let latest_commit = release["body"]
            .as_str()
            .and_then(|body| body.split('`').nth(1))
            .unwrap_or_default()
            .to_string();
        let remote_built_at = asset["updated_at"].as_str().and_then(github_time_ms);
        let local_built_at: Option<i64> = env!("YGQD_BUILD_EPOCH_MS").parse().ok();
        // 正式构建按 commit 精确判断;本地 dev 构建退化为资产时间比较;都缺信息则不打扰
        let update_available = if env!("YGQD_COMMIT") != "dev" && !latest_commit.is_empty() {
            latest_commit != env!("YGQD_COMMIT")
        } else if let (Some(local), Some(remote)) = (local_built_at, remote_built_at) {
            remote > local
        } else {
            false
        };
        Ok(UpdateInfo {
            update_available,
            latest_commit,
            built_at: remote_built_at,
            asset_name: ASSET_NAME.into(),
            size: asset["size"].as_u64().unwrap_or(0),
            download_url: asset["browser_download_url"]
                .as_str()
                .ok_or("更新信息格式异常")?
                .into(),
            sha256_url: sha256_url.into(),
        })
    }
}

/// 下载安装包到应用缓存目录(校验通过后覆盖同名旧文件),进度百分比经 channel 回传。
/// 返回安装包路径,由 `install_update` 消费
/// 更新包下载目录:cacheDir/updates(与 overlay 里 FileProvider 授权的 cache-path 对齐)
const DOWNLOAD_DIR: &str = "updates";

#[tauri::command]
pub(crate) async fn download_update(
    info: UpdateInfo,
    on_progress: Channel<i32>,
    app: AppHandle,
) -> Result<String, String> {
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join(DOWNLOAD_DIR);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("ygqd-update-{}", info.asset_name));

    // blocking 客户端在专用线程跑:几十 MB 的流式下载不占异步运行时;
    // Channel::send 本身是同步的,可直接在线程内回报进度
    let sha256_url = info.sha256_url.clone();
    let path_clone = path.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        // 下载不设总超时(安装包较大),只限制连接建立
        let client = reqwest::blocking::Client::builder()
            .user_agent(UA)
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .map_err(reqwest_error)?;
        let mut response = client
            .get(&info.download_url)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(reqwest_error)?;
        let total = response.content_length().unwrap_or(info.size).max(1);
        let mut file = std::fs::File::create(&path_clone).map_err(|e| e.to_string())?;
        let mut received = 0u64;
        let mut last_percent = -1i32;
        let mut buf = [0u8; 128 * 1024];
        loop {
            use std::io::Read;
            let n = response.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            use std::io::Write;
            file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            received += n as u64;
            let percent = (received * 100 / total) as i32;
            if percent != last_percent {
                last_percent = percent;
                let _ = on_progress.send(percent);
            }
        }

        // 旁挂的 .sha256 文件首段为十六进制摘要,不一致即视为损坏并删除
        let expect = client
            .get(&sha256_url)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(reqwest_error)?
            .text()
            .map_err(reqwest_error)?;
        let expect = expect.split_whitespace().next().unwrap_or_default();
        let actual = {
            use std::io::Read;
            let mut hasher = sha2::Sha256::new();
            let mut file = std::fs::File::open(&path_clone).map_err(|e| e.to_string())?;
            let mut buf = [0u8; 128 * 1024];
            loop {
                let n = file.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
            }
            hasher
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        };
        if expect.is_empty() || !expect.eq_ignore_ascii_case(&actual) {
            let _ = std::fs::remove_file(&path_clone);
            return Err("安装包校验失败,请重试".into());
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;

    Ok(path.to_string_lossy().into_owned())
}

/// 安装已下载并校验通过的更新包:Android 调起系统安装器(确认后由系统覆盖安装);
/// Linux 原位替换 AppImage 并重启(仅 APPIMAGE 形态)
#[tauri::command(async)]
pub(crate) fn install_update(path: String, app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        let installer = app
            .try_state::<ApkInstaller>()
            .ok_or("安装组件未就绪,请重启应用后重试")?;
        installer
            .0
            .run_mobile_plugin::<serde_json::Value>("install", serde_json::json!({ "path": path }))
            .map_err(|e| e.to_string())?;
        return Ok(());
    }

    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = &app;
        // AppImage 运行时进程本体在挂载点里,要替换的是 APPIMAGE 指向的磁盘文件
        let target = std::env::var_os("APPIMAGE")
            .map(std::path::PathBuf::from)
            .ok_or("仅 AppImage 版本支持应用内更新,请到发布页手动下载")?;
        let tmp = target.with_extension("AppImage.new");
        std::fs::copy(&path, &tmp).map_err(|e| format!("写入新版本失败: {e}"))?;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &target).map_err(|e| format!("替换旧版本失败: {e}"))?;
        std::process::Command::new(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
        app.exit(0);
        #[allow(unreachable_code)]
        return Ok(());
    }

    #[cfg(not(any(target_os = "android", target_os = "linux")))]
    {
        let _ = (path, app);
        Err(UNSUPPORTED.into())
    }
}

/// Android 安装器桥:Rust 侧注册的内部插件,command 经其拿到 Kotlin
/// `ApkInstallerPlugin` 句柄(FileProvider + 系统安装 Intent 都在 Kotlin 侧)
#[cfg(target_os = "android")]
pub(crate) struct ApkInstaller(tauri::plugin::PluginHandle<tauri::Wry>);

#[cfg(target_os = "android")]
pub(crate) fn apk_installer_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("apk-installer")
        .setup(|app, api| {
            let handle = api.register_android_plugin("com.niacg.ygqd", "ApkInstallerPlugin")?;
            app.manage(ApkInstaller(handle));
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_time_parses_fixed_shape() {
        // 与 GitHub API 返回的 updated_at 形态对齐
        assert_eq!(github_time_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(github_time_ms("1970-01-02T00:00:00Z"), Some(86_400_000));
        assert_eq!(
            github_time_ms("2000-02-29T12:00:00Z"),
            Some(951_825_600_000)
        );
        assert_eq!(
            github_time_ms("2026-11-30T20:19:43Z"),
            Some(1_796_069_983_000)
        );
        assert_eq!(github_time_ms("2026-11-30"), None);
        assert_eq!(github_time_ms("not-a-date"), None);
    }

    #[test]
    fn app_info_reports_platform_and_commit() {
        let info = app_info();
        assert!(!info.version.is_empty());
        assert!(!info.commit.is_empty());
        assert!(matches!(info.platform.as_str(), "android" | "linux"));
    }
}
