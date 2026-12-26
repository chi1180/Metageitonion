use super::foul::validate_move_depth;
use super::position::Position;
use super::shogi_move::Move;
use super::types::{Color, Piece, PieceKind, Square};

/// 段が成り zone（敵陣）に入っているか。
pub fn in_promotion_zone(color: Color, rank: u8) -> bool {
    match color {
        Color::Black => rank <= 3,
        Color::White => rank >= 7,
    }
}

/// 成らずに進むと行き所のない駒になるか（歩・香の最奥段、桂の奥2段）。
pub fn is_dead_unpromoted(kind: PieceKind, color: Color, rank: u8) -> bool {
    match kind {
        PieceKind::Pawn | PieceKind::Lance => match color {
            Color::Black => rank == 1,
            Color::White => rank == 9,
        },
        PieceKind::Knight => match color {
            Color::Black => rank <= 2,
            Color::White => rank >= 8,
        },
        _ => false,
    }
}

/// 強制成りとなる手か。
pub fn is_forced_promotion(kind: PieceKind, color: Color, to: Square) -> bool {
    kind.can_promote() && is_dead_unpromoted(kind.unpromote(), color, to.rank())
}

pub fn is_slider(kind: PieceKind) -> bool {
    matches!(
        kind,
        PieceKind::Lance
            | PieceKind::Bishop
            | PieceKind::Rook
            | PieceKind::PromotedBishop
            | PieceKind::PromotedRook
    )
}

/// 駒の移動形状（盤上の障害物は無視）が正しいか。
pub fn move_shape_ok(kind: PieceKind, color: Color, from: Square, to: Square) -> bool {
    let df = i8::try_from(to.file()).unwrap_or(0) - i8::try_from(from.file()).unwrap_or(0);
    let dr = i8::try_from(to.rank()).unwrap_or(0) - i8::try_from(from.rank()).unwrap_or(0);
    if df == 0 && dr == 0 {
        return false;
    }
    let f = match color {
        Color::Black => -dr,
        Color::White => dr,
    };
    let gold = (df == 0 && f == 1) || (df.abs() == 1 && (f == 1 || f == 0)) || (df == 0 && f == -1);
    let king = df.abs() <= 1 && f.abs() <= 1;
    match kind {
        PieceKind::Pawn => df == 0 && f == 1,
        PieceKind::Lance => df == 0 && f >= 1,
        PieceKind::Knight => f == 2 && df.abs() == 1,
        PieceKind::Silver => df == 0 && f == 1 || df.abs() == 1 && (f == 1 || f == -1),
        PieceKind::Gold
        | PieceKind::PromotedPawn
        | PieceKind::PromotedLance
        | PieceKind::PromotedKnight
        | PieceKind::PromotedSilver => gold,
        PieceKind::Bishop => df.abs() == f.abs() && f.abs() > 0,
        PieceKind::Rook => (df == 0) != (dr == 0),
        PieceKind::King => king,
        PieceKind::PromotedBishop => (df.abs() == f.abs() && f.abs() > 0) || king,
        PieceKind::PromotedRook => ((df == 0) != (dr == 0)) || king,
    }
}

/// from と to の間（両端を除く）に駒がないか。
pub fn path_clear(pos: &Position, from: Square, to: Square) -> bool {
    let df = i8::try_from(to.file()).unwrap_or(0) - i8::try_from(from.file()).unwrap_or(0);
    let dr = i8::try_from(to.rank()).unwrap_or(0) - i8::try_from(from.rank()).unwrap_or(0);
    let step_f = df.signum();
    let step_r = dr.signum();
    let mut cur = from;
    loop {
        let Some(next) = cur.offset(step_f, step_r) else {
            return true;
        };
        if next == to {
            return true;
        }
        if pos.piece_at(next).is_some() {
            return false;
        }
        cur = next;
    }
}

/// 駒が from から to を攻撃しているか（to の駒は無視）。
pub fn piece_attacks(pos: &Position, from: Square, piece: Piece, to: Square) -> bool {
    if !move_shape_ok(piece.kind, piece.color, from, to) {
        return false;
    }
    if is_slider(piece.kind) && !path_clear(pos, from, to) {
        return false;
    }
    true
}

/// color の玉が王手されているか。
pub fn in_check(pos: &Position, color: Color) -> bool {
    let Some(king_sq) = pos.king_square(color) else {
        return false;
    };
    for (idx, cell) in pos.board().iter().enumerate() {
        let Some(piece) = cell else { continue };
        if piece.color == color {
            continue;
        }
        let Some(from) = Square::from_index(idx) else {
            continue;
        };
        if piece_attacks(pos, from, *piece, king_sq) {
            return true;
        }
    }
    false
}

/// 疑似合法手（自玉の王手は未検証）を列挙する。
pub fn generate_candidate_moves(pos: &Position) -> Vec<Move> {
    let side = pos.side_to_move();
    let mut moves = Vec::new();
    for (idx, cell) in pos.board().iter().enumerate() {
        let Some(piece) = cell else { continue };
        if piece.color != side {
            continue;
        }
        let Some(from) = Square::from_index(idx) else {
            continue;
        };
        for to_idx in 0..81 {
            let Some(to) = Square::from_index(to_idx) else {
                continue;
            };
            if let Some(target) = pos.piece_at(to)
                && target.color == side
            {
                continue;
            }
            if !move_shape_ok(piece.kind, side, from, to) {
                continue;
            }
            if is_slider(piece.kind) && !path_clear(pos, from, to) {
                continue;
            }
            let can_promote = piece.kind.can_promote()
                && (in_promotion_zone(side, from.rank()) || in_promotion_zone(side, to.rank()));
            if can_promote {
                moves.push(Move::Normal {
                    from,
                    to,
                    promote: false,
                });
                moves.push(Move::Normal {
                    from,
                    to,
                    promote: true,
                });
            } else {
                moves.push(Move::Normal {
                    from,
                    to,
                    promote: false,
                });
            }
        }
    }
    for (kind_idx, kind) in super::types::HAND_ORDER.iter().enumerate() {
        if pos.hand(side)[kind_idx] == 0 {
            continue;
        }
        for to_idx in 0..81 {
            let Some(to) = Square::from_index(to_idx) else {
                continue;
            };
            if pos.piece_at(to).is_none() {
                moves.push(Move::Drop { kind: *kind, to });
            }
        }
    }
    moves
}

/// 合法手が1つでも存在するか（depth は打ち歩詰め再帰の抑止用）。
pub fn has_legal_move_depth(pos: &Position, depth: u32) -> bool {
    generate_candidate_moves(pos)
        .into_iter()
        .any(|mv| validate_move_depth(pos, mv, depth).is_ok())
}

/// 合法手が1つでも存在するか。
pub fn has_legal_move(pos: &Position) -> bool {
    has_legal_move_depth(pos, 0)
}

/// 詰み（王手されていて合法手がない）か。
pub fn is_checkmate(pos: &Position) -> bool {
    in_check(pos, pos.side_to_move()) && !has_legal_move(pos)
}
