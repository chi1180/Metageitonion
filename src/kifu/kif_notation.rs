use super::KifuError;
use crate::game::{Move, PieceKind, Position, Square};

/// 升を KIF の日本語表記（例: ７六）へ変換する。
pub fn square_to_kif(sq: Square) -> String {
    let file = char::from_u32('０' as u32 + sq.file() as u32).unwrap_or('?');
    let rank = ['一', '二', '三', '四', '五', '六', '七', '八', '九'][(sq.rank() - 1) as usize];
    format!("{file}{rank}")
}

/// KIF の升表記（例: ７六）を読み取り、升と消費した文字数を返す。
pub fn parse_kif_square(text: &str) -> Option<(Square, usize)> {
    let mut chars = text.chars();
    let file_char = chars.next()?;
    let file = match file_char {
        '１'..='９' => (file_char as u32 - '１' as u32 + 1) as u8,
        '1'..='9' => file_char as u8 - b'0',
        _ => return None,
    };
    let rank_char = chars.next()?;
    let rank = match rank_char {
        '一' => 1,
        '二' => 2,
        '三' => 3,
        '四' => 4,
        '五' => 5,
        '六' => 6,
        '七' => 7,
        '八' => 8,
        '九' => 9,
        _ => return None,
    };
    let consumed = file_char.len_utf8() + rank_char.len_utf8();
    Square::new(file, rank).map(|sq| (sq, consumed))
}

/// 成り駒を含む駒名。
pub fn piece_name(kind: PieceKind) -> &'static str {
    match kind {
        PieceKind::Pawn => "歩",
        PieceKind::Lance => "香",
        PieceKind::Knight => "桂",
        PieceKind::Silver => "銀",
        PieceKind::Gold => "金",
        PieceKind::Bishop => "角",
        PieceKind::Rook => "飛",
        PieceKind::King => "玉",
        PieceKind::PromotedPawn => "と",
        PieceKind::PromotedLance => "成香",
        PieceKind::PromotedKnight => "成桂",
        PieceKind::PromotedSilver => "成銀",
        PieceKind::PromotedBishop => "馬",
        PieceKind::PromotedRook => "龍",
    }
}

/// 基本駒（成る前）の駒名。
pub fn base_piece_name(kind: PieceKind) -> &'static str {
    piece_name(kind.unpromote())
}

/// KIF の駒名から駒種へ変換する。
pub fn parse_piece_name(text: &str) -> Option<PieceKind> {
    Some(match text {
        "歩" => PieceKind::Pawn,
        "香" => PieceKind::Lance,
        "桂" => PieceKind::Knight,
        "銀" => PieceKind::Silver,
        "金" => PieceKind::Gold,
        "角" => PieceKind::Bishop,
        "飛" => PieceKind::Rook,
        "玉" | "王" => PieceKind::King,
        "と" | "と金" => PieceKind::PromotedPawn,
        "成香" => PieceKind::PromotedLance,
        "成桂" => PieceKind::PromotedKnight,
        "成銀" => PieceKind::PromotedSilver,
        "馬" => PieceKind::PromotedBishop,
        "龍" | "竜" => PieceKind::PromotedRook,
        _ => return None,
    })
}

/// 指し手を KIF の指し手表記へ変換する（例: ７六歩(77), ５五角打, ２二角成(88)）。
pub fn move_to_kif(pos: &Position, mv: Move) -> String {
    let target = square_to_kif(mv.to());
    match mv {
        Move::Drop { kind, .. } => {
            format!("{target}{}打", base_piece_name(kind))
        }
        Move::Normal { from, to, promote } => {
            let piece = pos.piece_at(from);
            let name = match piece {
                Some(p) if promote => format!("{}成", base_piece_name(p.kind)),
                Some(p) => piece_name(p.kind).to_string(),
                None => "?".to_string(),
            };
            let _ = to;
            format!("{target}{name}({}{})", from.file(), from.rank())
        }
    }
}

/// KIF の指し手表記を解析する。`last_to` は「同」表記用。
pub fn parse_kif_move(
    pos: &Position,
    text: &str,
    last_to: Option<Square>,
) -> Result<Move, KifuError> {
    let text = text.trim();
    let (to, rest) = if let Some(rest) = text.strip_prefix('同') {
        let to = last_to
            .ok_or_else(|| KifuError::Parse("Nothing to refer to with \"same square\"".into()))?;
        (to, rest.trim_start())
    } else {
        let (sq, consumed) = parse_kif_square(text)
            .ok_or_else(|| KifuError::Parse(format!("Cannot parse square: {text}")))?;
        (sq, &text[consumed..])
    };
    let mut rest = rest.trim();
    let mut is_drop = false;
    let mut suffix_promote = false;
    let mut origin: Option<(u8, u8)> = None;

    if let Some(open) = rest.rmatch_indices('(').find_map(|(open, _)| {
        let close = rest[open + 1..].find(')')?;
        let inner = &rest[open + 1..open + 1 + close];
        let digits: Vec<char> = inner.chars().collect();
        (digits.len() == 2 && digits.iter().all(|c| c.is_ascii_digit())).then_some(open)
    }) {
        let close = rest[open + 1..]
            .find(')')
            .map(|i| open + 1 + i)
            .unwrap_or(rest.len());
        let inner = &rest[open + 1..close];
        let digits: Vec<u32> = inner.chars().filter_map(|c| c.to_digit(10)).collect();
        if digits[0] == 0 && digits[1] == 0 {
            is_drop = true;
        } else {
            origin = Some((digits[0] as u8, digits[1] as u8));
        }
        rest = rest[..open].trim();
    }
    if let Some(stripped) = rest.strip_suffix('打') {
        is_drop = true;
        rest = stripped;
    }
    if let Some(stripped) = rest.strip_suffix("不成") {
        rest = stripped;
    } else if let Some(stripped) = rest.strip_suffix('成') {
        suffix_promote = true;
        rest = stripped;
    }
    let name_kind = parse_piece_name(rest)
        .ok_or_else(|| KifuError::Parse(format!("Cannot parse piece name: {rest}")))?;

    if is_drop {
        if name_kind.is_promoted() || name_kind == PieceKind::King {
            return Err(KifuError::Parse(format!(
                "This piece cannot be dropped: {rest}"
            )));
        }
        return Ok(Move::Drop {
            kind: name_kind,
            to,
        });
    }
    let (ff, fr) =
        origin.ok_or_else(|| KifuError::Parse(format!("Missing source square: {text}")))?;
    let from = Square::new(ff, fr)
        .ok_or_else(|| KifuError::Parse(format!("Invalid source square: {ff}{fr}")))?;
    let Some(piece) = pos.piece_at(from) else {
        return Err(KifuError::IllegalMove(format!(
            "No piece on the source square: {text}"
        )));
    };
    if piece.color != pos.side_to_move() {
        return Err(KifuError::Parse(format!(
            "Piece color does not match side to move: {text}"
        )));
    }
    let promote = if suffix_promote {
        true
    } else if name_kind == piece.kind {
        false
    } else if piece.kind.can_promote() && name_kind == piece.kind.promote().unwrap_or(piece.kind) {
        true
    } else {
        return Err(KifuError::Parse(format!(
            "Piece name does not match the piece on the source square: {text}"
        )));
    };
    Ok(Move::Normal { from, to, promote })
}
