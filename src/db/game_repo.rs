use rusqlite::{Connection, OptionalExtension, params};

use super::schema::{DbError, now_iso};
use crate::game::{Color, EndReason, GameResult};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameStatus {
    InProgress,
    Finished,
    Aborted,
}

impl GameStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InProgress => "in_progress",
            Self::Finished => "finished",
            Self::Aborted => "aborted",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "in_progress" => Some(Self::InProgress),
            "finished" => Some(Self::Finished),
            "aborted" => Some(Self::Aborted),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct NewGame {
    pub engine_id: Option<i64>,
    pub human_side: Color,
    pub start_sfen: String,
    pub handicap: Option<String>,
}

#[derive(Clone, Debug)]
pub struct GameSummary {
    pub id: i64,
    pub engine_id: Option<i64>,
    pub engine_name: Option<String>,
    pub human_side: Color,
    pub start_sfen: String,
    pub handicap: Option<String>,
    pub status: GameStatus,
    pub result: Option<GameResult>,
    pub result_reason: Option<EndReason>,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub ply_count: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MoveRecord {
    pub ply: i64,
    pub usi_move: String,
    pub eval_cp: Option<i32>,
    pub eval_mate: Option<i32>,
    pub depth: Option<u32>,
    pub pv: Option<String>,
}

#[derive(Clone, Debug)]
pub struct GameDetail {
    pub summary: GameSummary,
    pub moves: Vec<MoveRecord>,
}

pub fn create_game(conn: &Connection, game: &NewGame) -> Result<i64, DbError> {
    let side = match game.human_side {
        Color::Black => "black",
        Color::White => "white",
    };
    conn.execute(
        "INSERT INTO games (engine_id, human_side, start_sfen, handicap, status, started_at)
         VALUES (?1, ?2, ?3, ?4, 'in_progress', ?5)",
        params![
            game.engine_id,
            side,
            game.start_sfen,
            game.handicap,
            now_iso()
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn append_move(conn: &Connection, game_id: i64, record: &MoveRecord) -> Result<(), DbError> {
    conn.execute(
        "INSERT OR REPLACE INTO moves (game_id, ply, usi_move, eval_cp, eval_mate, depth, pv)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            game_id,
            record.ply,
            record.usi_move,
            record.eval_cp,
            record.eval_mate,
            record.depth,
            record.pv
        ],
    )?;
    Ok(())
}

/// Delete saved moves after `keep_plies` (used when rewinding an active game).
pub fn truncate_moves(conn: &Connection, game_id: i64, keep_plies: i64) -> Result<(), DbError> {
    conn.execute(
        "DELETE FROM moves WHERE game_id=?1 AND ply>?2",
        params![game_id, keep_plies],
    )?;
    Ok(())
}

pub fn finish_game(
    conn: &Connection,
    game_id: i64,
    result: GameResult,
    reason: &EndReason,
) -> Result<(), DbError> {
    conn.execute(
        "UPDATE games SET status='finished', result=?1, result_reason=?2, finished_at=?3
         WHERE id=?4",
        params![result.as_str(), reason.as_str(), now_iso(), game_id],
    )?;
    Ok(())
}

pub fn abort_game(
    conn: &Connection,
    game_id: i64,
    reason: Option<&EndReason>,
) -> Result<(), DbError> {
    conn.execute(
        "UPDATE games SET status='aborted', result=NULL, result_reason=?1, finished_at=?2
         WHERE id=?3",
        params![reason.map(|r| r.as_str()), now_iso(), game_id],
    )?;
    Ok(())
}

/// 対局と紐づく指し手（ON DELETE CASCADE）を削除する。
pub fn delete_game(conn: &Connection, id: i64) -> Result<(), DbError> {
    conn.execute("DELETE FROM games WHERE id=?1", params![id])?;
    Ok(())
}

/// 中断された対局を対局中へ戻す（再開用）。
pub fn reopen_game(conn: &Connection, id: i64) -> Result<(), DbError> {
    conn.execute(
        "UPDATE games SET status='in_progress', result=NULL, result_reason=NULL,
         finished_at=NULL WHERE id=?1",
        params![id],
    )?;
    Ok(())
}

pub fn list_games(conn: &Connection, query: Option<&str>) -> Result<Vec<GameSummary>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT g.id, g.engine_id, e.name, g.human_side, g.start_sfen, g.handicap,
                g.status, g.result, g.result_reason, g.started_at, g.finished_at,
                (SELECT COUNT(*) FROM moves m WHERE m.game_id = g.id)
         FROM games g LEFT JOIN engines e ON e.id = g.engine_id
         ORDER BY g.started_at DESC, g.id DESC",
    )?;
    let rows = stmt.query_map([], row_to_summary)?;
    let mut out = Vec::new();
    for row in rows {
        let summary = row?;
        if let Some(q) = query
            && !q.is_empty()
            && !summary_matches(&summary, q)
        {
            continue;
        }
        out.push(summary);
    }
    Ok(out)
}

fn summary_matches(summary: &GameSummary, query: &str) -> bool {
    let q = query.to_lowercase();
    summary
        .engine_name
        .as_deref()
        .unwrap_or("")
        .to_lowercase()
        .contains(&q)
        || summary.started_at.to_lowercase().contains(&q)
        || summary
            .result
            .map(|r| r.as_str())
            .unwrap_or("")
            .contains(&q)
}

pub fn load_game(conn: &Connection, id: i64) -> Result<Option<GameDetail>, DbError> {
    let summary = conn
        .query_row(
            "SELECT g.id, g.engine_id, e.name, g.human_side, g.start_sfen, g.handicap,
                    g.status, g.result, g.result_reason, g.started_at, g.finished_at,
                    (SELECT COUNT(*) FROM moves m WHERE m.game_id = g.id)
             FROM games g LEFT JOIN engines e ON e.id = g.engine_id WHERE g.id=?1",
            params![id],
            row_to_summary,
        )
        .optional()?;
    let Some(summary) = summary else {
        return Ok(None);
    };
    let mut stmt = conn.prepare(
        "SELECT ply, usi_move, eval_cp, eval_mate, depth, pv
         FROM moves WHERE game_id=?1 ORDER BY ply",
    )?;
    let rows = stmt.query_map(params![id], |row| {
        Ok(MoveRecord {
            ply: row.get(0)?,
            usi_move: row.get(1)?,
            eval_cp: row.get(2)?,
            eval_mate: row.get(3)?,
            depth: row.get(4)?,
            pv: row.get(5)?,
        })
    })?;
    let mut moves = Vec::new();
    for row in rows {
        moves.push(row?);
    }
    Ok(Some(GameDetail { summary, moves }))
}

fn row_to_summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<GameSummary> {
    let side: String = row.get(3)?;
    let status: String = row.get(6)?;
    let result: Option<String> = row.get(7)?;
    let reason: Option<String> = row.get(8)?;
    Ok(GameSummary {
        id: row.get(0)?,
        engine_id: row.get(1)?,
        engine_name: row.get(2)?,
        human_side: if side == "white" {
            Color::White
        } else {
            Color::Black
        },
        start_sfen: row.get(4)?,
        handicap: row.get(5)?,
        status: GameStatus::parse(&status).unwrap_or(GameStatus::InProgress),
        result: result.as_deref().and_then(GameResult::parse),
        result_reason: reason.as_deref().and_then(EndReason::parse),
        started_at: row.get(9)?,
        finished_at: row.get(10)?,
        ply_count: row.get(11)?,
    })
}
