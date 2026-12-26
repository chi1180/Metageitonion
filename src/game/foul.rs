use super::position::Position;
use super::rules::{
    has_legal_move_depth, in_check, in_promotion_zone, is_dead_unpromoted, is_forced_promotion,
    is_slider, move_shape_ok, path_clear,
};
use super::shogi_move::Move;
use super::types::{Color, PieceKind, Square};

/// 反則理由。UI に表示する日本語文言は UI 層側で対応付ける。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FoulReason {
    Nifu,
    PawnDropMate,
    DeadPiece,
    KingLeftInCheck,
    SelfCheck,
    IllegalMove,
    IllegalPromotion,
    HandViolation,
    DropOnOccupiedSquare,
    WrongTurn,
    PerpetualCheck,
}

impl FoulReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nifu => "nifu",
            Self::PawnDropMate => "pawn_drop_mate",
            Self::DeadPiece => "dead_piece",
            Self::KingLeftInCheck => "king_left_in_check",
            Self::SelfCheck => "self_check",
            Self::IllegalMove => "illegal_move",
            Self::IllegalPromotion => "illegal_promotion",
            Self::HandViolation => "hand_violation",
            Self::DropOnOccupiedSquare => "drop_on_occupied",
            Self::WrongTurn => "wrong_turn",
            Self::PerpetualCheck => "perpetual_check",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "nifu" => Self::Nifu,
            "pawn_drop_mate" => Self::PawnDropMate,
            "dead_piece" => Self::DeadPiece,
            "king_left_in_check" => Self::KingLeftInCheck,
            "self_check" => Self::SelfCheck,
            "illegal_move" => Self::IllegalMove,
            "illegal_promotion" => Self::IllegalPromotion,
            "hand_violation" => Self::HandViolation,
            "drop_on_occupied" => Self::DropOnOccupiedSquare,
            "wrong_turn" => Self::WrongTurn,
            "perpetual_check" => Self::PerpetualCheck,
            _ => return None,
        })
    }
}

/// 反則と、反則を犯した側。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Foul {
    pub reason: FoulReason,
    pub side: Color,
}

/// 指し手が合法か検証する（depth は打ち歩詰め判定の再帰抑止用）。
pub(crate) fn validate_move_depth(pos: &Position, mv: Move, depth: u32) -> Result<(), FoulReason> {
    match mv {
        Move::Normal { from, to, promote } => validate_normal(pos, from, to, promote),
        Move::Drop { kind, to } => validate_drop(pos, kind, to, depth),
    }
}

fn validate_normal(
    pos: &Position,
    from: Square,
    to: Square,
    promote: bool,
) -> Result<(), FoulReason> {
    let Some(piece) = pos.piece_at(from) else {
        return Err(FoulReason::IllegalMove);
    };
    if piece.color != pos.side_to_move {
        return Err(FoulReason::WrongTurn);
    }
    if !move_shape_ok(piece.kind, piece.color, from, to) {
        return Err(FoulReason::IllegalMove);
    }
    if let Some(target) = pos.piece_at(to)
        && (target.color == piece.color || target.kind == PieceKind::King)
    {
        return Err(FoulReason::IllegalMove);
    }
    if is_slider(piece.kind) && !path_clear(pos, from, to) {
        return Err(FoulReason::IllegalMove);
    }
    if promote {
        let in_zone = in_promotion_zone(piece.color, from.rank())
            || in_promotion_zone(piece.color, to.rank());
        if !piece.kind.can_promote() || !in_zone {
            return Err(FoulReason::IllegalPromotion);
        }
    } else if is_forced_promotion(piece.kind, piece.color, to) {
        return Err(FoulReason::DeadPiece);
    }
    let was_in_check = in_check(pos, piece.color);
    let next = pos.apply_simulated(Move::Normal { from, to, promote });
    if in_check(&next, piece.color) {
        return Err(if was_in_check {
            FoulReason::KingLeftInCheck
        } else {
            FoulReason::SelfCheck
        });
    }
    Ok(())
}

fn validate_drop(
    pos: &Position,
    kind: PieceKind,
    to: Square,
    depth: u32,
) -> Result<(), FoulReason> {
    let side = pos.side_to_move;
    if kind.hand_index().is_none() || kind.is_promoted() {
        return Err(FoulReason::HandViolation);
    }
    if pos.hand_count(side, kind) == 0 {
        return Err(FoulReason::HandViolation);
    }
    if pos.piece_at(to).is_some() {
        return Err(FoulReason::DropOnOccupiedSquare);
    }
    if is_dead_unpromoted(kind, side, to.rank()) {
        return Err(FoulReason::DeadPiece);
    }
    if kind == PieceKind::Pawn && has_unpromoted_pawn_on_file(pos, side, to.file()) {
        return Err(FoulReason::Nifu);
    }
    let was_in_check = in_check(pos, side);
    let next = pos.apply_simulated(Move::Drop { kind, to });
    if in_check(&next, side) {
        return Err(if was_in_check {
            FoulReason::KingLeftInCheck
        } else {
            FoulReason::SelfCheck
        });
    }
    if depth == 0 && kind == PieceKind::Pawn {
        let opp = side.opposite();
        if in_check(&next, opp) && !has_legal_move_depth(&next, 1) {
            return Err(FoulReason::PawnDropMate);
        }
    }
    Ok(())
}

fn has_unpromoted_pawn_on_file(pos: &Position, color: Color, file: u8) -> bool {
    (1..=9u8).any(|rank| {
        let Some(sq) = Square::new(file, rank) else {
            return false;
        };
        matches!(
            pos.piece_at(sq),
            Some(p) if p.color == color && p.kind == PieceKind::Pawn
        )
    })
}

/// 反則ならその理由を返す。合法なら None。
pub fn classify_foul(pos: &Position, mv: Move) -> Option<FoulReason> {
    validate_move_depth(pos, mv, 0).err()
}

/// 指し手の合法性を検証する。
pub fn validate_move(pos: &Position, mv: Move) -> Result<(), Foul> {
    validate_move_depth(pos, mv, 0).map_err(|reason| Foul {
        reason,
        side: pos.side_to_move,
    })
}
