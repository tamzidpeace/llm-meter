//! Async wrapper around the `codexbar` CLI (the data engine, design doc "Approach B").
//!
//! JSON only (`--format json`); every call has a timeout; API keys go to stdin and
//! are never placed in argv, logs, or any file we write.

use std::path::{Path, PathBuf};
use std::os::unix::process::ExitStatusExt;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::AsyncWriteExt;

use crate::models::{parse_cost, parse_usage, CostEntry, UsageEntry};

#[derive(Debug)]
pub enum CliError {
    /// Binary not on PATH / path invalid.
    NotFound,
    /// Call exceeded the timeout.
    Timeout,
    /// Process killed by a signal (e.g. segfault) — upstream CLI bug.
    Crashed { signal: i32 },
    /// Non-zero exit; stderr captured for display.
    NonZero { stderr: String },
    /// Output wasn't the JSON shape we expect.
    Parse(String),
    Io(String),
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CliError::NotFound => write!(f, "codexbar CLI not found — install it per the README"),
            CliError::Timeout => write!(f, "codexbar call timed out"),
            CliError::Crashed { signal } => write!(
                f,
                "codexbar CLI crashed (terminated by signal {signal}) — upstream bug; run `codexbar diagnose` for this provider or update the CLI"
            ),
            CliError::NonZero { stderr } => {
                let s = stderr.trim();
                if s.is_empty() {
                    write!(f, "codexbar exited with an error")
                } else {
                    write!(f, "{s}")
                }
            }
            CliError::Parse(e) => write!(f, "unexpected codexbar output: {e}"),
            CliError::Io(e) => write!(f, "codexbar call failed: {e}"),
        }
    }
}

impl std::error::Error for CliError {}

#[derive(Debug, Clone)]
pub struct Cli {
    pub binary: PathBuf,
    pub timeout: Duration,
}

impl Default for Cli {
    fn default() -> Self {
        Self {
            binary: PathBuf::from("codexbar"),
            timeout: Duration::from_secs(20),
        }
    }
}

impl Cli {
    pub async fn usage(&self, provider: &str) -> Result<Vec<UsageEntry>, CliError> {
        let out = self
            .run(&["usage", "--provider", provider, "--format", "json"], None)
            .await?;
        parse_usage(&out).map_err(|e| CliError::Parse(e.to_string()))
    }

    pub async fn cost(&self, provider: &str, days: u32) -> Result<Vec<CostEntry>, CliError> {
        let days = days.to_string();
        let out = self
            .run(
                &["cost", "--provider", provider, "--format", "json", "--days", &days],
                None,
            )
            .await?;
        parse_cost(&out).map_err(|e| CliError::Parse(e.to_string()))
    }

    /// Pipes `key` to `codexbar config set-api-key --provider P --stdin`.
    pub async fn set_api_key(&self, provider: &str, key: &str) -> Result<(), CliError> {
        self.run(
            &["config", "set-api-key", "--provider", provider, "--stdin"],
            Some(key),
        )
        .await
        .map(|_| ())
    }

    pub async fn enable(&self, provider: &str) -> Result<(), CliError> {
        self.run(&["config", "enable", "--provider", provider], None)
            .await
            .map(|_| ())
    }

    /// One CLI invocation with timeout, JSON stdout, stderr capture, optional stdin.
    async fn run(&self, args: &[&str], stdin_data: Option<&str>) -> Result<String, CliError> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let path_env = std::env::var("PATH").ok();
        let bin = resolve_binary_with_home(&self.binary, path_env.as_deref(), home.as_deref());
        let child_path = augmented_path(path_env.as_deref(), home.as_deref());

        let mut cmd = tokio::process::Command::new(bin);
        cmd.args(args)
            .env("PATH", child_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // A timed-out call must not leave an orphan doing network work
            // (Claude's probe times out on every poll without a login).
            .kill_on_drop(true);

        // Linux can transiently refuse exec with ETXTBSY ("Text file busy")
        // when a freshly written file is exec'd immediately after — retry briefly.
        let mut child = {
            const ETXTBSY: i32 = 26;
            let mut tries = 0u32;
            loop {
                match cmd.spawn() {
                    Ok(c) => break c,
                    Err(e) if e.raw_os_error() == Some(ETXTBSY) && tries < 5 => {
                        tries += 1;
                        tokio::time::sleep(Duration::from_millis(20 * tries as u64)).await;
                    }
                    Err(e) => {
                        return Err(match e.kind() {
                            std::io::ErrorKind::NotFound => CliError::NotFound,
                            _ => CliError::Io(e.to_string()),
                        })
                    }
                }
            }
        };

        if let Some(data) = stdin_data {
            let mut stdin = child
                .stdin
                .take()
                .ok_or_else(|| CliError::Io("stdin unavailable".into()))?;
            stdin
                .write_all(data.as_bytes())
                .await
                .map_err(|e| CliError::Io(e.to_string()))?;
            stdin.flush().await.ok();
            drop(stdin); // EOF so the CLI knows the key ended
        }

        let output = tokio::time::timeout(self.timeout, child.wait_with_output())
            .await
            .map_err(|_| CliError::Timeout)?
            .map_err(|e| CliError::Io(e.to_string()))?;

        if !output.status.success() {
            if let Some(signal) = output.status.signal() {
                return Err(CliError::Crashed { signal });
            }
            return Err(CliError::NonZero {
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            });
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const AG: &str = include_str!("../samples/antigravity.json");
    const AG_COST: &str = include_str!("../samples/antigravity-cost.json");

    struct Sandbox {
        #[allow(dead_code)]
        dir: PathBuf,
        script: PathBuf,
        args_log: PathBuf,
        keyfile: PathBuf,
    }

    /// Writes a fake `codexbar` whose behavior is keyed on $1, with paths baked
    /// into the script text (no shared process env — tests run in parallel).
    fn sandbox(tag: &str, fixture: Option<&str>, exit_code: i32, prelude: &str) -> Sandbox {
        let dir = std::env::temp_dir().join(format!(
            "llm-watch-cli-{tag}-{}-{}",
            std::process::id(),
            fastrand::u64(..)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("fake-codexbar");
        let args_log = dir.join("args.log");
        let keyfile = dir.join("keyfile");
        let fix_line = fixture
            .map(|_f| dir.join("fixture.json").to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Some(f) = fixture {
            std::fs::write(dir.join("fixture.json"), f).unwrap();
        }
        let body = format!(
            "#!/usr/bin/env bash\nprintf '%s\\n' \"$@\" >> '{args}'\n{prelude}\ncase \"$1\" in\n  usage) cat '{fix}' ;;\n  cost) cat '{fix}' ;;\n  config) if [ \"$2\" = \"set-api-key\" ]; then cat > '{key}'; fi ;;\nesac\nexit {code}\n",
            args = args_log.display(),
            fix = fix_line,
            key = keyfile.display(),
            code = exit_code,
        );
        std::fs::write(&script, body).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        Sandbox { dir, script, args_log, keyfile }
    }

    impl Sandbox {
        fn cli(&self, timeout: Duration) -> Cli {
            Cli { binary: self.script.clone(), timeout }
        }
        fn cli_default_timeout(&self) -> Cli {
            self.cli(Duration::from_secs(20))
        }
        fn args(&self) -> String {
            std::fs::read_to_string(&self.args_log).unwrap_or_default()
        }
    }

    #[tokio::test]
    async fn usage_parses_fixture() {
        let sb = sandbox("usage", Some(AG), 0, "");
        let got = sb.cli_default_timeout().usage("antigravity").await.unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].provider, "antigravity");
    }

    #[tokio::test]
    async fn cost_parses_fixture() {
        let sb = sandbox("cost", Some(AG_COST), 0, "");
        let got = sb.cli_default_timeout().cost("antigravity", 30).await.unwrap();
        assert_eq!(got[0].daily[0].total_tokens, 2_520_366);
    }

    #[tokio::test]
    async fn missing_binary_is_not_found() {
        let cli = Cli { binary: PathBuf::from("/nonexistent/llm-fake-codexbar"), timeout: Duration::from_secs(1) };
        match cli.usage("antigravity").await.unwrap_err() {
            CliError::NotFound => {}
            other => panic!("expected NotFound, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn nonzero_exit_carries_stderr() {
        let sb = sandbox("nonzero", None, 1, "echo 'boom happened' >&2");
        match sb.cli_default_timeout().usage("zai").await.unwrap_err() {
            CliError::NonZero { stderr } => assert!(stderr.contains("boom happened")),
            other => panic!("expected NonZero, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn set_api_key_pipes_stdin_not_argv() {
        let sb = sandbox("key", None, 0, "");
        let key = "sk-SECRET-123";
        sb.cli_default_timeout().set_api_key("zai", key).await.unwrap();
        let written = std::fs::read_to_string(&sb.keyfile).unwrap();
        assert_eq!(written, key, "stdin must carry the key verbatim");
        let args = sb.args();
        assert!(args.contains("--stdin"));
        assert!(args.contains("--provider"));
        assert!(!args.contains(key), "key must never appear in argv");
    }

    #[tokio::test]
    async fn enable_uses_config_subcommand() {
        let sb = sandbox("enable", None, 0, "");
        sb.cli_default_timeout().enable("antigravity").await.unwrap();
        let args = sb.args();
        assert!(args.contains("config") && args.contains("enable") && args.contains("antigravity"));
    }

    #[tokio::test]
    async fn segfault_maps_to_crashed() {
        let sb = sandbox("segv", None, 0, "kill -SEGV $$");
        match sb.cli_default_timeout().usage("zai").await.unwrap_err() {
            CliError::Crashed { signal } => assert_eq!(signal, libc_like_sigsegv()),
            other => panic!("expected Crashed, got {other:?}"),
        }
    }

    // SIGSEGV = 11 on x86_64 Linux; keep the test free of libc dep.
    fn libc_like_sigsegv() -> i32 {
        11
    }

    #[tokio::test]
    async fn timeout_kills_child_process() {
        let dir = std::env::temp_dir().join(format!(
            "llm-watch-kill-{}-{}",
            std::process::id(),
            fastrand::u64(..)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let pidfile = dir.join("pid");
        let script = dir.join("fake-codexbar");
        std::fs::write(
            &script,
            format!(
                "#!/usr/bin/env bash\necho $$ > '{}'\nsleep 30\n",
                pidfile.display()
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

        let cli = Cli { binary: script, timeout: Duration::from_millis(300) };
        match cli.usage("antigravity").await.unwrap_err() {
            CliError::Timeout => {}
            other => panic!("expected Timeout, got {other:?}"),
        }

        // The child must be dead shortly after the timeout (kill_on_drop).
        let pid = std::fs::read_to_string(&pidfile).unwrap().trim().to_string();
        let proc_path = std::path::PathBuf::from("/proc").join(&pid);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while proc_path.exists() {
            assert!(
                std::time::Instant::now() < deadline,
                "child pid {pid} still alive 3s after timeout — process leak"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    #[tokio::test]
    async fn slow_call_times_out() {
        let sb = sandbox("timeout", None, 0, "sleep 5");
        match sb.cli(Duration::from_millis(300)).usage("antigravity").await.unwrap_err() {
            CliError::Timeout => {}
            other => panic!("expected Timeout, got {other:?}"),
        }
    }

    #[test]
    fn resolves_codexbar_from_local_bin_when_missing_from_path() {
        let dir = std::env::temp_dir().join(format!(
            "llm-watch-resolve-{}-{}",
            std::process::id(),
            fastrand::u64(..)
        ));
        let local_bin = dir.join(".local/bin");
        std::fs::create_dir_all(&local_bin).unwrap();
        let bin = local_bin.join("codexbar");
        std::fs::write(&bin, "#!/bin/sh\n").unwrap();

        let got = resolve_binary_with_home(
            Path::new("codexbar"),
            Some("/usr/bin:/bin"),
            Some(&dir),
        );
        assert_eq!(got, bin);
    }

    #[test]
    fn explicit_path_does_not_fallback() {
        let got = resolve_binary_with_home(
            Path::new("/nonexistent/codexbar"),
            Some("/usr/bin:/bin"),
            Some(Path::new("/tmp")),
        );
        assert_eq!(got, PathBuf::from("/nonexistent/codexbar"));
    }

    #[test]
    fn augmented_path_adds_local_bin_without_duplicates() {
        let home = Path::new("/home/testuser");
        let got = augmented_path(Some("/usr/bin:/bin"), Some(home));
        assert!(got.contains("/home/testuser/.local/bin"));
        assert!(got.starts_with("/usr/bin:/bin:"));

        let already = "/home/testuser/.local/bin:/usr/bin:/bin";
        let dedup = augmented_path(Some(already), Some(home));
        assert_eq!(
            dedup.matches("/home/testuser/.local/bin").count(),
            1,
            "must not duplicate ~/.local/bin in {dedup}"
        );
    }
}

fn resolve_binary_with_home(
    configured: &Path,
    path_env: Option<&str>,
    home: Option<&Path>,
) -> PathBuf {
    if configured.parent().is_some_and(|p| !p.as_os_str().is_empty()) {
        return configured.to_path_buf();
    }
    if let Some(p) = path_env {
        for dir in std::env::split_paths(p) {
            let cand = dir.join(configured);
            if cand.is_file() {
                return cand;
            }
        }
    }
    let mut fallbacks: Vec<PathBuf> = Vec::new();
    if let Some(h) = home {
        fallbacks.push(h.join(".local/bin").join(configured));
        fallbacks.push(h.join(".local/lib/codexbar-cli").join(configured));
    }
    fallbacks.push(Path::new("/home/linuxbrew/.linuxbrew/bin").join(configured));
    fallbacks.push(Path::new("/usr/local/bin").join(configured));
    for cand in fallbacks {
        if cand.is_file() {
            return cand;
        }
    }
    configured.to_path_buf()
}

fn augmented_path(current_path: Option<&str>, home: Option<&Path>) -> String {
    let mut entries: Vec<PathBuf> = current_path
        .map(|s| std::env::split_paths(s).filter(|p| !p.as_os_str().is_empty()).collect())
        .unwrap_or_default();
    let mut extras: Vec<PathBuf> = Vec::new();
    if let Some(h) = home {
        extras.push(h.join(".local/bin"));
        extras.push(h.join(".cargo/bin"));
    }
    extras.push(PathBuf::from("/home/linuxbrew/.linuxbrew/bin"));
    extras.push(PathBuf::from("/usr/local/bin"));
    for extra in extras {
        if !entries.iter().any(|e| e == &extra) {
            entries.push(extra);
        }
    }
    entries
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(":")
}
