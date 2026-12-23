use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

const OUTPUT_LIMIT: usize = 80_000;

static UPDATE_RUNNING: AtomicBool = AtomicBool::new(false);

pub struct UpdateGuard;

impl Drop for UpdateGuard {
    fn drop(&mut self) {
        UPDATE_RUNNING.store(false, Ordering::SeqCst);
    }
}

pub fn try_acquire() -> Option<UpdateGuard> {
    UPDATE_RUNNING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .ok()
        .map(|_| UpdateGuard)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangePlan {
    pub install: bool,
    pub cargo: bool,
    pub package_changed: bool,
}

#[derive(Debug, Serialize)]
pub struct UpdateReport {
    pub ok: bool,
    pub success: bool,
    pub output: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub package_changed: bool,
    pub installed: bool,
    pub built: bool,
    pub restarting: bool,
    pub message: String,
}

pub fn repo_root() -> PathBuf {
    let beside = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    beside.canonicalize().unwrap_or(beside)
}

pub fn plan(paths: &[String], force: bool) -> ChangePlan {
    let mut package_json = false;
    let mut package_lock = false;
    let mut cargo_toml = false;
    let mut cargo_lock = false;
    let mut rust_source = false;
    for path in paths {
        match file_name(path) {
            "package.json" => package_json = true,
            "package-lock.json" => package_lock = true,
            "Cargo.toml" => cargo_toml = true,
            "Cargo.lock" => cargo_lock = true,
            _ => {}
        }
        if is_server_rust(path) {
            rust_source = true;
        }
    }
    // package.json or Cargo.toml (or the force flag) runs both install and the Rust build.
    // A lockfile or a server source change still builds the side that changed.
    let both = force || package_json || cargo_toml;
    ChangePlan {
        install: both || package_lock,
        cargo: both || cargo_lock || rust_source,
        package_changed: package_json || package_lock || cargo_toml,
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn is_server_rust(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    if !normalized.starts_with("server/") || normalized.split('/').any(|part| part == "target") {
        return false;
    }
    normalized.ends_with(".rs")
}

pub async fn run_update(force: bool) -> UpdateReport {
    let root = repo_root();
    let mut output = String::new();

    let (head_ok, before) = run_cmd(&root, "git", &["rev-parse", "HEAD"], 15).await;
    let before = before.trim().to_string();
    if !head_ok {
        push_section(&mut output, "[git rev-parse]", &before);
        return finish(
            false,
            output,
            false,
            false,
            false,
            "Could not read the current commit.",
        );
    }

    let (pull_ok, pull_log) = run_cmd(&root, "git", &["pull"], 90).await;
    push_section(&mut output, "[git pull]", &pull_log);
    if !pull_ok {
        return finish(false, output, false, false, false, "git pull failed.");
    }

    let (diff_ok, diff_log) =
        run_cmd(&root, "git", &["diff", "--name-only", &before, "HEAD"], 15).await;
    let change = if diff_ok {
        plan(&changed_paths(&diff_log), force)
    } else {
        push_section(&mut output, "[git diff]", &diff_log);
        plan_from_pull(&pull_log, force)
    };

    let mut installed = false;
    if change.install {
        let (ok, log) = run_cmd(&root, "npm", &["install"], 300).await;
        push_section(
            &mut output,
            if ok {
                "[npm install]"
            } else {
                "[npm install failed]"
            },
            &log,
        );
        if !ok {
            return finish(
                false,
                output,
                change.package_changed,
                false,
                false,
                "npm install failed.",
            );
        }
        installed = true;
    }

    if change.cargo {
        let (ok, log) = run_cmd(
            &root,
            "cargo",
            &["build", "--release", "--manifest-path", "server/Cargo.toml"],
            900,
        )
        .await;
        push_section(
            &mut output,
            if ok {
                "[cargo build --release]"
            } else {
                "[cargo build --release failed]"
            },
            &log,
        );
        if !ok {
            return finish(
                false,
                output,
                change.package_changed,
                installed,
                false,
                "cargo build failed.",
            );
        }
    }

    // Axum serves the static build/ directory, so the UI is rebuilt on every successful pull.
    let (build_ok, build_log) = run_cmd(&root, "npm", &["run", "build"], 180).await;
    push_section(
        &mut output,
        if build_ok {
            "[npm run build]"
        } else {
            "[npm run build failed]"
        },
        &build_log,
    );
    if !build_ok {
        return finish(
            false,
            output,
            change.package_changed,
            installed,
            false,
            "npm run build failed.",
        );
    }

    let message = match (installed, change.cargo) {
        (true, true) => "Git pull, npm install, and build succeeded. Service is restarting.",
        (false, true) => "Git pull and cargo build succeeded. Service is restarting.",
        (true, false) => "Git pull and npm install succeeded. Service is restarting.",
        (false, false) => "Git pull and UI build succeeded. Service is restarting.",
    };
    finish(
        true,
        output,
        change.package_changed,
        installed,
        true,
        message,
    )
}

fn finish(
    success: bool,
    output: String,
    package_changed: bool,
    installed: bool,
    built: bool,
    message: &str,
) -> UpdateReport {
    let output = output.trim().to_string();
    UpdateReport {
        ok: success,
        success,
        error: if success { None } else { Some(output.clone()) },
        output,
        package_changed,
        installed,
        built,
        restarting: success,
        message: message.to_string(),
    }
}

/// Try `systemctl restart tm-lms`, then `sudo -n`. If neither works, write
/// `run/restart-requested` and exit so `deploy/tm-lms-run.sh` can start the new binary.
pub async fn signal_restart() {
    tokio::time::sleep(Duration::from_millis(600)).await;
    let root = repo_root();
    let systemctl = if Path::new("/bin/systemctl").is_file() {
        "/bin/systemctl"
    } else {
        "systemctl"
    };
    tracing::info!("restarting tm-lms");
    let (ok, log) = run_cmd(&root, systemctl, &["restart", "tm-lms"], 30).await;
    if ok {
        return;
    }
    tracing::warn!(output = %log.trim(), "systemctl restart tm-lms failed");
    let (ok, log) = run_cmd(&root, "sudo", &["-n", systemctl, "restart", "tm-lms"], 30).await;
    if ok {
        return;
    }
    tracing::warn!(output = %log.trim(), "sudo systemctl restart tm-lms failed");
    let run_dir = root.join("run");
    if let Err(err) = std::fs::create_dir_all(&run_dir) {
        tracing::error!(%err, "could not create the restart flag directory");
    }
    let flag = run_dir.join("restart-requested");
    if let Err(err) = std::fs::write(&flag, "1\n") {
        tracing::error!(%err, path = %flag.display(), "could not write the restart flag");
    } else {
        tracing::info!(path = %flag.display(), "restart flag written");
    }
    std::process::exit(0);
}

fn changed_paths(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

fn plan_from_pull(output: &str, force: bool) -> ChangePlan {
    if force {
        return plan(&[], true);
    }
    let mut paths = Vec::new();
    if output.contains("package.json") {
        paths.push("package.json".to_string());
    }
    if output.contains("package-lock.json") {
        paths.push("package-lock.json".to_string());
    }
    if output.contains("Cargo.toml") {
        paths.push("Cargo.toml".to_string());
    }
    if output.contains("Cargo.lock") {
        paths.push("Cargo.lock".to_string());
    }
    plan(&paths, false)
}

fn push_section(output: &mut String, title: &str, body: &str) {
    if !output.is_empty() {
        output.push_str("\n\n");
    }
    output.push_str(title);
    output.push('\n');
    let body = body.trim();
    if body.is_empty() {
        output.push_str("(no output)");
    } else {
        output.push_str(body);
    }
}

pub async fn run_cmd(
    cwd: &Path,
    program: &str,
    args: &[&str],
    timeout_secs: u64,
) -> (bool, String) {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true)
        .env("GIT_TERMINAL_PROMPT", "0");
    #[cfg(unix)]
    cmd.process_group(0);

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(err) => return (false, format!("{program} failed to start: {err}")),
    };
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stdout_task = tokio::spawn(async move { read_pipe(stdout).await });
    let stderr_task = tokio::spawn(async move { read_pipe(stderr).await });

    let waited = tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait()).await;
    let status = match waited {
        Ok(Ok(status)) => Some(status),
        Ok(Err(err)) => {
            let _ = stdout_task.await;
            let _ = stderr_task.await;
            return (false, format!("{program} failed: {err}"));
        }
        Err(_) => {
            if let Some(pid) = child.id() {
                kill_group(pid);
            }
            let _ = child.start_kill();
            let _ = child.wait().await;
            None
        }
    };

    let out = stdout_task.await.unwrap_or_default();
    let err = stderr_task.await.unwrap_or_default();
    let mut text = String::from_utf8_lossy(&out).into_owned();
    if !text.is_empty() && !err.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&String::from_utf8_lossy(&err));
    match status {
        Some(status) if status.success() => (true, clip(&text)),
        Some(_) => (false, clip(&text)),
        None => {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&format!("{program} timed out"));
            (false, clip(&text))
        }
    }
}

async fn read_pipe<R>(pipe: Option<R>) -> Vec<u8>
where
    R: tokio::io::AsyncRead + Unpin,
{
    let Some(mut pipe) = pipe else {
        return Vec::new();
    };
    let mut buf = Vec::new();
    let _ = pipe.read_to_end(&mut buf).await;
    buf
}

fn kill_group(pid: u32) {
    let _ = std::process::Command::new("kill")
        .args(["-KILL", &format!("-{pid}")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

fn clip(text: &str) -> String {
    let text = text.trim();
    if text.len() <= OUTPUT_LIMIT {
        return text.to_string();
    }
    let mut start = text.len() - OUTPUT_LIMIT;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    format!("…(truncated)\n{}", &text[start..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn force_runs_install_and_cargo() {
        let plan = plan(&[], true);
        assert!(plan.install && plan.cargo);
    }

    #[test]
    fn package_json_runs_both() {
        let plan = plan(&["package.json".to_string()], false);
        assert!(plan.install && plan.cargo);
        assert!(plan.package_changed);
    }

    #[test]
    fn cargo_toml_runs_both() {
        let plan = plan(&["server/Cargo.toml".to_string()], false);
        assert!(plan.install && plan.cargo);
        assert!(plan.package_changed);
    }

    #[test]
    fn rust_source_builds_cargo_only() {
        let plan = plan(&["server/src/routes.rs".to_string()], false);
        assert!(!plan.install && plan.cargo);
        assert!(!plan.package_changed);
    }

    #[test]
    fn frontend_change_skips_install_and_cargo() {
        let plan = plan(&["src/routes/+page.svelte".to_string()], false);
        assert!(!plan.install && !plan.cargo);
    }

    #[test]
    fn package_lock_installs_without_cargo() {
        let plan = plan(&["package-lock.json".to_string()], false);
        assert!(plan.install && !plan.cargo);
    }

    #[test]
    fn try_acquire_blocks_concurrent_updates_until_dropped() {
        let guard = try_acquire().expect("first acquire should succeed");
        assert!(try_acquire().is_none());
        drop(guard);
        assert!(try_acquire().is_some());
    }

    #[tokio::test]
    async fn run_cmd_returns_stdout_and_failure() {
        let (ok, text) = run_cmd(Path::new("/tmp"), "echo", &["hello-update"], 5).await;
        assert!(ok);
        assert!(text.contains("hello-update"));
        let (ok, _) = run_cmd(Path::new("/tmp"), "false", &[], 5).await;
        assert!(!ok);
    }
}
