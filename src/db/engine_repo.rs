use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};

use super::schema::{DbError, now_iso};
use crate::engine::{ThinkConfig, ThinkMode, UsiOption};

#[derive(Clone, Debug, PartialEq)]
pub struct EngineProfile {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub usi_name: Option<String>,
    pub usi_author: Option<String>,
    pub option_defs: Vec<UsiOption>,
    pub options: BTreeMap<String, String>,
    pub think: ThinkConfig,
    pub created_at: String,
}

impl EngineProfile {
    pub fn new(name: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            id: 0,
            name: name.into(),
            path: path.into(),
            usi_name: None,
            usi_author: None,
            option_defs: Vec::new(),
            options: BTreeMap::new(),
            think: ThinkConfig::default(),
            created_at: now_iso(),
        }
    }
}

pub fn insert_engine(conn: &Connection, profile: &EngineProfile) -> Result<i64, DbError> {
    let defs = serde_json::to_string(&profile.option_defs)?;
    let options = serde_json::to_string(&profile.options)?;
    conn.execute(
        "INSERT INTO engines
         (name, path, usi_name, usi_author, option_defs, options_json,
          think_mode, think_value, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            profile.name,
            profile.path,
            profile.usi_name,
            profile.usi_author,
            defs,
            options,
            profile.think.mode.as_str(),
            profile.think.value,
            if profile.created_at.is_empty() {
                now_iso()
            } else {
                profile.created_at.clone()
            }
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update_engine(conn: &Connection, profile: &EngineProfile) -> Result<(), DbError> {
    let defs = serde_json::to_string(&profile.option_defs)?;
    let options = serde_json::to_string(&profile.options)?;
    conn.execute(
        "UPDATE engines SET name=?1, path=?2, usi_name=?3, usi_author=?4,
         option_defs=?5, options_json=?6, think_mode=?7, think_value=?8 WHERE id=?9",
        params![
            profile.name,
            profile.path,
            profile.usi_name,
            profile.usi_author,
            defs,
            options,
            profile.think.mode.as_str(),
            profile.think.value,
            profile.id
        ],
    )?;
    Ok(())
}

pub fn delete_engine(conn: &Connection, id: i64) -> Result<(), DbError> {
    conn.execute("DELETE FROM engines WHERE id=?1", params![id])?;
    Ok(())
}

pub fn list_engines(conn: &Connection) -> Result<Vec<EngineProfile>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, path, usi_name, usi_author, option_defs, options_json,
                think_mode, think_value, created_at
         FROM engines ORDER BY id",
    )?;
    let rows = stmt.query_map([], row_to_profile)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn get_engine(conn: &Connection, id: i64) -> Result<Option<EngineProfile>, DbError> {
    let profile = conn
        .query_row(
            "SELECT id, name, path, usi_name, usi_author, option_defs, options_json,
                    think_mode, think_value, created_at
             FROM engines WHERE id=?1",
            params![id],
            row_to_profile,
        )
        .optional()?;
    Ok(profile)
}

fn row_to_profile(row: &rusqlite::Row<'_>) -> rusqlite::Result<EngineProfile> {
    let defs_json: Option<String> = row.get(5)?;
    let options_json: String = row.get(6)?;
    let mode: String = row.get(7)?;
    let value: u32 = row.get(8)?;
    let option_defs: Vec<UsiOption> = defs_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let options: BTreeMap<String, String> = serde_json::from_str(&options_json).unwrap_or_default();
    Ok(EngineProfile {
        id: row.get(0)?,
        name: row.get(1)?,
        path: row.get(2)?,
        usi_name: row.get(3)?,
        usi_author: row.get(4)?,
        option_defs,
        options,
        think: ThinkConfig {
            mode: ThinkMode::parse(&mode).unwrap_or(ThinkMode::Movetime),
            value,
        },
        created_at: row.get(9)?,
    })
}
