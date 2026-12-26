use crate::db::{GameDetail, GameStatus, MoveRecord};
use crate::game::{Color, EndReason, GameResult, Move, Position};

use super::state::{GameSession, SessionPhase};

impl GameSession {
    /// DB に保存された対局から再開用のセッションを復元する。
    pub fn from_saved(detail: &GameDetail) -> Result<Self, String> {
        let summary = &detail.summary;
        let mut position = Position::from_sfen(&summary.start_sfen)
            .map_err(|e| format!("Could not restore the starting position: {e}"))?;
        let mut last_move = None;
        for record in &detail.moves {
            let mv = Move::from_usi(&record.usi_move)
                .ok_or_else(|| format!("Could not restore move: {}", record.usi_move))?;
            let outcome = position.try_move(mv).map_err(|f| {
                format!(
                    "Saved move is illegal: {} ({:?})",
                    record.usi_move, f.reason
                )
            })?;
            position = outcome.position;
            last_move = Some(mv);
        }
        let (phase, result, end_reason) = match summary.status {
            GameStatus::Finished => (
                SessionPhase::Finished,
                summary.result,
                summary.result_reason.clone(),
            ),
            GameStatus::Aborted => (
                SessionPhase::Aborted,
                None,
                summary.result_reason.clone().or(Some(EndReason::Aborted)),
            ),
            GameStatus::InProgress => {
                let phase = if position.side_to_move() == summary.human_side {
                    SessionPhase::HumanTurn
                } else {
                    SessionPhase::EngineTurn
                };
                (phase, None, None)
            }
        };
        let mut moves: Vec<MoveRecord> = detail.moves.clone();
        normalize_ply_numbers(&mut moves);
        Ok(Self {
            game_id: Some(summary.id),
            start_sfen: summary.start_sfen.clone(),
            position,
            human_color: summary.human_side,
            engine_id: summary.engine_id,
            engine_name: summary
                .engine_name
                .clone()
                .unwrap_or_else(|| "Engine".to_string()),
            phase,
            result: result.or(summary.result),
            end_reason,
            moves,
            last_move,
        })
    }

    /// 中断・終局した対局を再開するためのセッションを復元する。
    pub fn from_saved_for_resume(detail: &GameDetail) -> Result<Self, String> {
        let mut session = Self::from_saved(detail)?;
        let phase = if session.position.side_to_move() == session.human_color {
            SessionPhase::HumanTurn
        } else {
            SessionPhase::EngineTurn
        };
        session.phase = phase;
        session.result = None;
        session.end_reason = None;
        Ok(session)
    }

    /// 開始局面から現在までの局面列（positions[0] が開始局面）を返す。
    pub fn position_history(&self) -> Vec<Position> {
        let mut positions = Vec::new();
        let Ok(mut pos) = Position::from_sfen(&self.start_sfen) else {
            return positions;
        };
        positions.push(pos.clone());
        for record in &self.moves {
            let Some(mv) = Move::from_usi(&record.usi_move) else {
                break;
            };
            match pos.try_move(mv) {
                Ok(outcome) => {
                    pos = outcome.position;
                    positions.push(pos.clone());
                }
                Err(_) => break,
            }
        }
        positions
    }

    /// 現在の対局内容を棋譜レコード（開始局面 + 指し手列）へ変換する。
    pub fn kifu_record(&self) -> crate::kifu::KifuRecord {
        let moves = self
            .moves
            .iter()
            .filter_map(|r| Move::from_usi(&r.usi_move))
            .collect();
        crate::kifu::KifuRecord {
            start_sfen: self.start_sfen.clone(),
            moves,
        }
    }

    /// 開始局面の手数を返す。
    pub fn start_ply(&self) -> u32 {
        Position::from_sfen(&self.start_sfen)
            .map(|p| p.ply())
            .unwrap_or(1)
    }

    /// 人間側の色を返す（UI 用ヘルパー）。
    pub fn human_side_label(&self) -> &'static str {
        match self.human_color {
            Color::Black => "Black",
            Color::White => "White",
        }
    }
}

fn normalize_ply_numbers(moves: &mut [MoveRecord]) {
    for (i, record) in moves.iter_mut().enumerate() {
        record.ply = i as i64 + 1;
    }
}

/// 結果表示用の勝者を返す。
pub fn winner_label(result: Option<GameResult>) -> &'static str {
    match result {
        Some(GameResult::BlackWin) => "Black wins",
        Some(GameResult::WhiteWin) => "White wins",
        Some(GameResult::Draw) => "Draw",
        None => "In progress",
    }
}
