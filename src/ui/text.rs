//! UI 層で使う日本語文言と表示ヘルパー（ゲーム層に文言を持たせないため）。

use crate::game::{EndReason, FoulReason, GameResult};

pub fn foul_reason_text(reason: FoulReason) -> &'static str {
    match reason {
        FoulReason::Nifu => "二歩（同じ筋に自分の歩が既にあります）",
        FoulReason::PawnDropMate => "打ち歩詰め（歩を打って相手を詰ませることはできません）",
        FoulReason::DeadPiece => "行き所のない駒です",
        FoulReason::KingLeftInCheck => "王手を放置しています",
        FoulReason::SelfCheck => "自玉が王手になる手です",
        FoulReason::IllegalMove => "駒の動きとして不正です",
        FoulReason::IllegalPromotion => "成りの規則に反しています",
        FoulReason::HandViolation => "持ち駒として使えない駒です",
        FoulReason::DropOnOccupiedSquare => "駒のある升には打てません",
        FoulReason::WrongTurn => "手番が違います",
        FoulReason::PerpetualCheck => "連続王手の千日手です",
    }
}

pub fn end_reason_text(reason: &EndReason) -> String {
    match reason {
        EndReason::Resign => "投了".to_string(),
        EndReason::Foul(foul) => format!("反則負け: {}", foul_reason_text(*foul)),
        EndReason::Mate => "詰み".to_string(),
        EndReason::Sennichite => "千日手（引き分け）".to_string(),
        EndReason::PerpetualCheck => "連続王手の千日手".to_string(),
        EndReason::EnteringKing => "入玉宣言勝ち".to_string(),
        EndReason::EngineError => "エンジンエラー".to_string(),
        EndReason::Aborted => "中断".to_string(),
    }
}

pub fn result_text(result: Option<GameResult>, reason: Option<&EndReason>) -> String {
    let base = match result {
        Some(GameResult::BlackWin) => "先手の勝ち",
        Some(GameResult::WhiteWin) => "後手の勝ち",
        Some(GameResult::Draw) => "引き分け",
        None => "対局中",
    };
    match reason {
        Some(r) => format!("{base}（{}）", end_reason_text(r)),
        None => base.to_string(),
    }
}

pub fn side_text(color: crate::game::Color) -> &'static str {
    match color {
        crate::game::Color::Black => "先手",
        crate::game::Color::White => "後手",
    }
}

pub fn think_mode_label(mode: crate::engine::ThinkMode) -> &'static str {
    use crate::engine::ThinkMode;
    match mode {
        ThinkMode::Movetime => "思考時間 (movetime)",
        ThinkMode::Depth => "探索深さ (depth)",
        ThinkMode::Nodes => "ノード数 (nodes)",
    }
}
