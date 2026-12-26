use std::path::Path;
use std::thread::{self, JoinHandle};

use rusqlite::Connection;

use super::schema::{self, DbError};

type Job = Box<dyn FnOnce(&mut Connection) + Send>;

/// DB アクセスを専用スレッドに集約するハンドル。
pub struct DbHandle {
    tx: Option<async_channel::Sender<Job>>,
    join: Option<JoinHandle<()>>,
}

impl DbHandle {
    /// 指定パスの DB を開いてワーカースレッドを起動する。
    pub fn spawn(path: &Path) -> Result<Self, DbError> {
        let conn = schema::open(path)?;
        Ok(Self::from_connection(conn))
    }

    pub fn spawn_in_memory() -> Result<Self, DbError> {
        let conn = schema::open_in_memory()?;
        Ok(Self::from_connection(conn))
    }

    fn from_connection(mut conn: Connection) -> Self {
        let (tx, rx) = async_channel::unbounded::<Job>();
        let join = thread::Builder::new()
            .name("db-worker".into())
            .spawn(move || {
                while let Ok(job) = rx.recv_blocking() {
                    job(&mut conn);
                }
            })
            .ok();
        Self { tx: Some(tx), join }
    }

    /// 任意の DB 処理をワーカーに依頼し、結果を非同期チャネルで受け取る。
    pub fn call<T, F>(&self, f: F) -> async_channel::Receiver<Result<T, DbError>>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T, DbError> + Send + 'static,
    {
        let (reply_tx, reply_rx) = async_channel::bounded(1);
        let job: Job = Box::new(move |conn| {
            let result = f(conn);
            let _ = reply_tx.send_blocking(result);
        });
        if let Some(tx) = &self.tx
            && tx.send_blocking(job).is_err()
        {
            tracing::error!("Failed to send request to DB worker");
        }
        reply_rx
    }
}

impl Drop for DbHandle {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}
