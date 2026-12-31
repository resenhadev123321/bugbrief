use bugbrief_core::Environment;
use std::process::Command;

pub fn capture_local_environment(url: Option<String>, app_version: Option<String>) -> Environment {
    let os = format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH);
    let language = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LANG"))
        .ok()
        .map(|s| s.split('.').next().unwrap_or(&s).replace('_', "-"));

    let commit_hash = detect_git_commit();

    Environment {
        browser: None,
        os: Some(os),
        viewport: None,
        url,
        user_agent: None,
        language,
        app_version,
        commit_hash,
        runtime: Some(format!("bugbrief-cli {}", env!("CARGO_PKG_VERSION"))),
    }
}

fn detect_git_commit() -> Option<String> {
    let output = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let sha = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if sha.is_empty() {
        None
    } else {
        Some(sha)
    }
}
