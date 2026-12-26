use std::path::Path;

use rusqlite::Connection;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite エラー: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON エラー: {0}")]
    Json(#[from] serde_json::Error),
    #[error("入出力エラー: {0}")]
    Io(#[from] std::io::Error),
    #[error("データが不正です: {0}")]
    InvalidData(String),
    #[error("データベース接続が閉じられています")]
    Closed,
}

const MIGRATIONS: &[&str] = &[include_str!("../../migrations/0001_init.sql")];

/// ファイルから DB を開き、マイグレーションを適用する。
pub fn open(path: &Path) -> Result<Connection, DbError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    apply_migrations(&mut conn)?;
    Ok(conn)
}

/// インメモリ DB を開き、マイグレーションを適用する。
pub fn open_in_memory() -> Result<Connection, DbError> {
    let mut conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    apply_migrations(&mut conn)?;
    Ok(conn)
}

/// `PRAGMA user_version` で未適用のマイグレーションを順に適用する。
pub fn apply_migrations(conn: &mut Connection) -> Result<(), DbError> {
    let current: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let mut version = current.max(0) as usize;
    while version < MIGRATIONS.len() {
        let sql = MIGRATIONS[version];
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (version + 1) as i64)?;
        tx.commit()?;
        version += 1;
    }
    Ok(())
}

/// XDG データディレクトリ配下の DB ファイルパスを返す。
pub fn default_db_path() -> std::path::PathBuf {
    let data_dir = glib::user_data_dir();
    data_dir.join("metageitonion").join("metageitonion.db")
}

pub fn now_iso() -> String {
    chrono::Local::now().to_rfc3339()
}
