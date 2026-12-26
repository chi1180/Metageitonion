use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::option::UsiOption;
use super::process::{EngineError, EngineProcess};
use super::protocol::EngineEvent;

/// `usi` ハンドシェイクで取得したエンジン情報。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineProbe {
    pub usi_name: Option<String>,
    pub usi_author: Option<String>,
    pub options: Vec<UsiOption>,
}

/// エンジンを起動して `usi` を送り、`usiok` までの情報を収集する（ブロッキング）。
/// UI スレッドから直接呼ばず、専用スレッドから呼ぶこと。
pub fn probe_engine(path: &Path, timeout: Duration) -> Result<EngineProbe, EngineError> {
    let process = Arc::new(EngineProcess::spawn(path)?);
    let (done_tx, done_rx) = mpsc::channel::<()>();
    let watchdog_process = Arc::clone(&process);
    let watchdog = thread::spawn(move || {
        if done_rx.recv_timeout(timeout).is_err() {
            watchdog_process.terminate(Duration::from_millis(100));
        }
    });

    process.send_usi();
    let mut probe = EngineProbe::default();
    let mut got_usiok = false;
    while let Ok(event) = process.events.recv_blocking() {
        match event {
            EngineEvent::IdName(name) => probe.usi_name = Some(name),
            EngineEvent::IdAuthor(author) => probe.usi_author = Some(author),
            EngineEvent::OptionDef(option) => probe.options.push(option),
            EngineEvent::UsiOk => {
                got_usiok = true;
                break;
            }
            EngineEvent::Exited(_) => break,
            _ => {}
        }
    }
    let _ = done_tx.send(());
    let _ = watchdog.join();
    process.terminate(Duration::from_millis(200));
    if !got_usiok {
        return Err(EngineError::Timeout);
    }
    Ok(probe)
}
