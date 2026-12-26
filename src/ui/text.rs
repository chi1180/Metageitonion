//! UI-layer wording and display helpers (the game layer carries no UI strings).

use crate::game::{EndReason, FoulReason, GameResult};

pub fn foul_reason_text(reason: FoulReason) -> &'static str {
    match reason {
        FoulReason::Nifu => "Nifu (a pawn is already on the same file)",
        FoulReason::PawnDropMate => "Pawn drop mate (a dropped pawn may not checkmate)",
        FoulReason::DeadPiece => "Piece would have no legal squares",
        FoulReason::KingLeftInCheck => "Your king is left in check",
        FoulReason::SelfCheck => "This move exposes your king to check",
        FoulReason::IllegalMove => "Illegal piece movement",
        FoulReason::IllegalPromotion => "Violates the promotion rules",
        FoulReason::HandViolation => "That piece cannot be dropped from hand",
        FoulReason::DropOnOccupiedSquare => "Cannot drop a piece on an occupied square",
        FoulReason::WrongTurn => "It is not your turn",
        FoulReason::PerpetualCheck => "Perpetual check",
    }
}

pub fn end_reason_text(reason: &EndReason) -> String {
    match reason {
        EndReason::Resign => "Resignation".to_string(),
        EndReason::Foul(foul) => format!("Foul loss: {}", foul_reason_text(*foul)),
        EndReason::Mate => "Checkmate".to_string(),
        EndReason::Sennichite => "Repetition (draw)".to_string(),
        EndReason::PerpetualCheck => "Perpetual check".to_string(),
        EndReason::EnteringKing => "Win by entering king".to_string(),
        EndReason::EngineError => "Engine error".to_string(),
        EndReason::Aborted => "Aborted".to_string(),
    }
}

pub fn result_text(result: Option<GameResult>, reason: Option<&EndReason>) -> String {
    let base = match result {
        Some(GameResult::BlackWin) => "Black wins",
        Some(GameResult::WhiteWin) => "White wins",
        Some(GameResult::Draw) => "Draw",
        None => "In progress",
    };
    match reason {
        Some(r) => format!("{base} ({})", end_reason_text(r)),
        None => base.to_string(),
    }
}

pub fn side_text(color: crate::game::Color) -> &'static str {
    match color {
        crate::game::Color::Black => "Black",
        crate::game::Color::White => "White",
    }
}

pub fn think_mode_label(mode: crate::engine::ThinkMode) -> &'static str {
    use crate::engine::ThinkMode;
    match mode {
        ThinkMode::Movetime => "Time (movetime)",
        ThinkMode::Depth => "Depth (depth)",
        ThinkMode::Nodes => "Nodes (nodes)",
    }
}
