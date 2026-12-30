//! UI-layer wording and display helpers (the game layer carries no UI strings).

use crate::game::{EndReason, FoulReason, GameResult, Move, Position};
use crate::kifu::kif_notation::move_to_kif;

/// Convert a PV of USI moves (e.g. "7g7f 3c3c") to readable KIF notation,
/// replaying from `pos`. Falls back to the raw USI text when nothing parses.
pub fn pv_to_notation(pos: &Position, pv: &[String]) -> String {
    let mut current = pos.clone();
    let mut out: Vec<String> = Vec::new();
    for usi in pv {
        let Some(mv) = Move::from_usi(usi) else {
            break;
        };
        match current.try_move(mv) {
            Ok(outcome) => {
                out.push(move_to_kif(&current, mv));
                current = outcome.position;
            }
            Err(_) => break,
        }
    }
    if out.is_empty() {
        pv.join(" ")
    } else {
        out.join(" ")
    }
}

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

pub fn strength_level_label(level: crate::engine::StrengthLevel) -> &'static str {
    use crate::engine::StrengthLevel;
    match level {
        StrengthLevel::BeginnerTo10Kyu => "Beginner – 10 kyu",
        StrengthLevel::Kyu5To9 => "5–9 kyu",
        StrengthLevel::Kyu1To4 => "1–4 kyu",
        StrengthLevel::Dan1To3 => "1–3 dan",
        StrengthLevel::Dan4To6 => "4–6 dan",
        StrengthLevel::Dan7Plus => "7 dan and up",
        StrengthLevel::FullPower => "Full power (analysis)",
    }
}

pub fn strength_level_help(level: crate::engine::StrengthLevel) -> &'static str {
    use crate::engine::StrengthLevel;
    match level {
        StrengthLevel::BeginnerTo10Kyu => {
            "Practical lower bound for YaneuraOu; may still be too strong"
        }
        StrengthLevel::Kyu5To9 => "Loose moves appear; if slow, use 1 second per move",
        StrengthLevel::Kyu1To4 => "Middlegame has gaps, but endgame attacks are sharp",
        StrengthLevel::Dan1To3 => "Node limit balances strength and speed",
        StrengthLevel::Dan4To6 => "Upper band; raising it slightly jumps in strength",
        StrengthLevel::Dan7Plus => "About 300 Elo weaker than SkillLevel 20",
        StrengthLevel::FullPower => "Restore Threads to 6–12 before analysis",
    }
}
