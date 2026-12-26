use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};

use super::schema::DbError;
use crate::engine::{ThinkConfig, ThinkMode};

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, DbError> {
    let value = conn
        .query_row(
            "SELECT value FROM settings WHERE key=?1",
            params![key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(value)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), DbError> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn all_settings(conn: &Connection) -> Result<BTreeMap<String, String>, DbError> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut out = BTreeMap::new();
    for row in rows {
        let (k, v) = row?;
        out.insert(k, v);
    }
    Ok(out)
}

/// 設定キーの既定値と取得ヘルパー。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppSettings {
    pub flip_board: bool,
    pub highlight_last_move: bool,
    pub show_analysis: bool,
    pub show_eval_during_game: bool,
    pub board_theme: String,
    pub piece_theme: String,
    pub think: ThinkConfig,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            flip_board: false,
            highlight_last_move: true,
            show_analysis: true,
            show_eval_during_game: true,
            board_theme: "wood".to_string(),
            piece_theme: "kanji".to_string(),
            think: ThinkConfig::default(),
        }
    }
}

impl AppSettings {
    pub fn from_map(map: &BTreeMap<String, String>) -> Self {
        let mut s = Self::default();
        let get_bool = |key: &str, default: bool| {
            map.get(key)
                .map(|v| v == "true" || v == "1")
                .unwrap_or(default)
        };
        s.flip_board = get_bool("flip_board", s.flip_board);
        s.highlight_last_move = get_bool("highlight_last_move", s.highlight_last_move);
        s.show_analysis = get_bool("show_analysis", s.show_analysis);
        s.show_eval_during_game = get_bool("show_eval_during_game", s.show_eval_during_game);
        if let Some(v) = map.get("board_theme") {
            s.board_theme = v.clone();
        }
        if let Some(v) = map.get("piece_theme") {
            s.piece_theme = v.clone();
        }
        if let Some(v) = map.get("think_mode").and_then(|v| ThinkMode::parse(v)) {
            s.think.mode = v;
        }
        if let Some(v) = map.get("think_value").and_then(|v| v.parse().ok()) {
            s.think.value = v;
        }
        s
    }

    pub fn pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            ("flip_board", self.flip_board.to_string()),
            ("highlight_last_move", self.highlight_last_move.to_string()),
            ("show_analysis", self.show_analysis.to_string()),
            (
                "show_eval_during_game",
                self.show_eval_during_game.to_string(),
            ),
            ("board_theme", self.board_theme.clone()),
            ("piece_theme", self.piece_theme.clone()),
            ("think_mode", self.think.mode.as_str().to_string()),
            ("think_value", self.think.value.to_string()),
        ]
    }
}
