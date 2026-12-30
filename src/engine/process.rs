use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use thiserror::Error;

use super::protocol::{EngineEvent, parse_line};
use super::think::ThinkConfig;
use crate::game::START_SFEN;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("Failed to start engine: {0}")]
    Spawn(#[from] std::io::Error),
    #[error("Engine response timed out")]
    Timeout,
}

/// USI エンジンの子プロセスと入出力スレッドを管理する。
pub struct EngineProcess {
    child: Arc<Mutex<Child>>,
    stdin_tx: Sender<String>,
    pub events: async_channel::Receiver<EngineEvent>,
}

/// エンジン起動コマンドを組み立てる。
///
/// Flatpak サンドボックス内では、ユーザーがホスト側に置いた USI エンジンを
/// 直接実行できないため、`flatpak-spawn --host` 経由でホストのエンジンを起動する。
/// この方式を使うには Flatpak の finish-args に
/// `--talk-name=org.freedesktop.Flatpak` が必要。
fn build_engine_command(path: &Path) -> Command {
    if std::env::var_os("FLATPAK_ID").is_some() {
        let mut cmd = Command::new("flatpak-spawn");
        cmd.arg("--host");
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            let mut dir_arg = OsString::from("--directory=");
            dir_arg.push(parent);
            cmd.arg(dir_arg);
        }
        cmd.arg(path);
        cmd
    } else {
        let mut cmd = Command::new(path);
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            cmd.current_dir(parent);
        }
        cmd
    }
}

impl EngineProcess {
    pub fn spawn(path: &Path) -> Result<Self, EngineError> {
        let mut child = build_engine_command(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let child = Arc::new(Mutex::new(child));
        let (stdin_tx, stdin_rx) = mpsc::channel::<String>();
        let (event_tx, event_rx) = async_channel::unbounded();

        thread::Builder::new()
            .name("usi-writer".into())
            .spawn(move || {
                let Some(mut stdin) = stdin else { return };
                while let Ok(line) = stdin_rx.recv() {
                    tracing::debug!(target: "usi", ">> {line}");
                    if writeln!(stdin, "{line}").is_err() || stdin.flush().is_err() {
                        break;
                    }
                }
            })
            .ok();

        let child_for_reader = Arc::clone(&child);
        if let Some(stdout) = stdout {
            thread::Builder::new()
                .name("usi-reader".into())
                .spawn(move || {
                    let reader = BufReader::new(stdout);
                    for line in reader.lines().map_while(Result::ok) {
                        tracing::debug!(target: "usi", "<< {line}");
                        if let Some(event) = parse_line(&line) {
                            let _ = event_tx.send_blocking(event);
                        }
                    }
                    let code = child_for_reader
                        .lock()
                        .ok()
                        .and_then(|mut c| c.try_wait().ok().flatten())
                        .and_then(|s| s.code());
                    let _ = event_tx.send_blocking(EngineEvent::Exited(code));
                })
                .ok();
        }

        if let Some(stderr) = stderr {
            thread::Builder::new()
                .name("usi-stderr".into())
                .spawn(move || {
                    let reader = BufReader::new(stderr);
                    for line in reader.lines().map_while(Result::ok) {
                        tracing::warn!(target: "usi-stderr", "{line}");
                    }
                })
                .ok();
        }

        Ok(Self {
            child,
            stdin_tx,
            events: event_rx,
        })
    }

    pub fn send(&self, line: impl Into<String>) {
        let line = line.into();
        if self.stdin_tx.send(line).is_err() {
            tracing::warn!(target: "usi", "Failed to send to engine");
        }
    }

    pub fn send_usi(&self) {
        self.send("usi");
    }

    pub fn set_option(&self, name: &str, value: Option<&str>) {
        match value {
            Some(v) => self.send(format!("setoption name {name} value {v}")),
            None => self.send(format!("setoption name {name}")),
        }
    }

    pub fn isready(&self) {
        self.send("isready");
    }

    pub fn usinewgame(&self) {
        self.send("usinewgame");
    }

    pub fn position(&self, start_sfen: &str, moves: &[String]) {
        let mut line = if start_sfen == START_SFEN {
            "position startpos".to_string()
        } else {
            format!("position sfen {start_sfen}")
        };
        if !moves.is_empty() {
            line.push_str(" moves ");
            line.push_str(&moves.join(" "));
        }
        self.send(line);
    }

    pub fn go(&self, config: ThinkConfig) {
        self.send(config.go_command());
    }

    pub fn stop(&self) {
        self.send("stop");
    }

    pub fn gameover(&self, result: &str) {
        self.send(format!("gameover {result}"));
    }

    /// `quit` を送り、タイムアウト後に kill する。ゾンビを残さない。
    pub fn terminate(&self, timeout: Duration) {
        self.send("quit");
        let deadline = Instant::now() + timeout;
        loop {
            let exited = self
                .child
                .lock()
                .ok()
                .and_then(|mut c| c.try_wait().ok().flatten())
                .is_some();
            if exited {
                return;
            }
            if Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for EngineProcess {
    fn drop(&mut self) {
        self.terminate(Duration::from_millis(300));
    }
}
