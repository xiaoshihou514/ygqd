//! 构建期注入版本/构建信息(供应用内「关于」与更新检测):
//! CI 经 `YGQD_COMMIT` / `YGQD_BUILD_EPOCH_MS` 环境变量传入;
//! 本地构建回退到 git 仓库信息;均无则记为 dev/空

fn main() {
    println!("cargo:rerun-if-env-changed=YGQD_COMMIT");
    println!("cargo:rerun-if-env-changed=YGQD_BUILD_EPOCH_MS");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let env_or = |key: &str| std::env::var(key).ok().filter(|s| !s.is_empty());
    let commit = env_or("YGQD_COMMIT")
        .or_else(|| git(&["rev-parse", "HEAD"]))
        .unwrap_or("dev".into());
    let epoch_ms = env_or("YGQD_BUILD_EPOCH_MS")
        .or_else(|| git(&["log", "-1", "--format=%ct"]).map(|s| format!("{s}000")))
        .unwrap_or_default();
    println!("cargo:rustc-env=YGQD_COMMIT={commit}");
    println!("cargo:rustc-env=YGQD_BUILD_EPOCH_MS={epoch_ms}");
    tauri_build::build()
}
