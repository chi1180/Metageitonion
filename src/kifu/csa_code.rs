use crate::game::{Color, PieceKind};

pub fn piece_code(kind: PieceKind) -> &'static str {
    match kind {
        PieceKind::Pawn => "FU",
        PieceKind::Lance => "KY",
        PieceKind::Knight => "KE",
        PieceKind::Silver => "GI",
        PieceKind::Gold => "KI",
        PieceKind::Bishop => "KA",
        PieceKind::Rook => "HI",
        PieceKind::King => "OU",
        PieceKind::PromotedPawn => "TO",
        PieceKind::PromotedLance => "NY",
        PieceKind::PromotedKnight => "NK",
        PieceKind::PromotedSilver => "NG",
        PieceKind::PromotedBishop => "UM",
        PieceKind::PromotedRook => "RY",
    }
}

pub fn parse_piece_code(code: &str) -> Option<PieceKind> {
    Some(match code {
        "FU" => PieceKind::Pawn,
        "KY" => PieceKind::Lance,
        "KE" => PieceKind::Knight,
        "GI" => PieceKind::Silver,
        "KI" => PieceKind::Gold,
        "KA" => PieceKind::Bishop,
        "HI" => PieceKind::Rook,
        "OU" => PieceKind::King,
        "TO" => PieceKind::PromotedPawn,
        "NY" => PieceKind::PromotedLance,
        "NK" => PieceKind::PromotedKnight,
        "NG" => PieceKind::PromotedSilver,
        "UM" => PieceKind::PromotedBishop,
        "RY" => PieceKind::PromotedRook,
        _ => return None,
    })
}

/// 盤上の1マスを CSA 表記（3文字）へ。
pub fn cell_to_csa(piece: Option<crate::game::Piece>) -> String {
    match piece {
        None => " * ".to_string(),
        Some(p) => {
            let sign = match p.color {
                Color::Black => '+',
                Color::White => '-',
            };
            format!("{sign}{}", piece_code(p.kind))
        }
    }
}

/// CSA の3文字セルをパースする。
pub fn parse_cell(cell: &str) -> Option<Option<crate::game::Piece>> {
    if cell == " * " || cell == " *" || cell == "*  " {
        return Some(None);
    }
    let bytes = cell.as_bytes();
    if bytes.len() < 3 {
        return None;
    }
    let color = match bytes[0] as char {
        '+' => Color::Black,
        '-' => Color::White,
        _ => return None,
    };
    let kind = parse_piece_code(&cell[1..3])?;
    Some(Some(crate::game::Piece::new(color, kind)))
}
