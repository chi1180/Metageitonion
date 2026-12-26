use std::fmt;

/// 手番。Black が先手、White が後手。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Color {
    Black,
    White,
}

impl Color {
    pub fn opposite(self) -> Self {
        match self {
            Self::Black => Self::White,
            Self::White => Self::Black,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Black => 0,
            Self::White => 1,
        }
    }

    /// 前進方向（段の増減）。先手は rank が減り、後手は増える。
    pub fn forward(self) -> i8 {
        match self {
            Self::Black => -1,
            Self::White => 1,
        }
    }
}

/// 将棋盤の升。file 1..=9, rank 1..=9。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Square {
    file: u8,
    rank: u8,
}

impl Square {
    pub fn new(file: u8, rank: u8) -> Option<Self> {
        if (1..=9).contains(&file) && (1..=9).contains(&rank) {
            Some(Self { file, rank })
        } else {
            None
        }
    }

    pub fn file(self) -> u8 {
        self.file
    }

    pub fn rank(self) -> u8 {
        self.rank
    }

    pub fn index(self) -> usize {
        ((self.rank - 1) * 9 + (self.file - 1)) as usize
    }

    pub fn from_index(index: usize) -> Option<Self> {
        if index >= 81 {
            return None;
        }
        let file = (index % 9) as u8 + 1;
        let rank = (index / 9) as u8 + 1;
        Some(Self { file, rank })
    }

    pub fn offset(self, df: i8, dr: i8) -> Option<Self> {
        let file = self.file as i8 + df;
        let rank = self.rank as i8 + dr;
        if (1..=9).contains(&file) && (1..=9).contains(&rank) {
            Some(Self {
                file: file as u8,
                rank: rank as u8,
            })
        } else {
            None
        }
    }

    /// USI 形式（例: "7g"）から変換。
    pub fn from_usi(text: &str) -> Option<Self> {
        let mut chars = text.chars();
        let file = chars.next()?.to_digit(10)? as u8;
        let rank = match chars.next()? {
            c @ 'a'..='i' => c as u8 - b'a' + 1,
            _ => return None,
        };
        if chars.next().is_some() {
            return None;
        }
        Self::new(file, rank)
    }

    /// USI 形式（例: "7g"）へ変換。
    pub fn to_usi(self) -> String {
        let rank = (b'a' + self.rank - 1) as char;
        format!("{}{}", self.file, rank)
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_usi())
    }
}

/// 駒の種類（成り駒を含む）。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PieceKind {
    Pawn,
    Lance,
    Knight,
    Silver,
    Gold,
    Bishop,
    Rook,
    King,
    PromotedPawn,
    PromotedLance,
    PromotedKnight,
    PromotedSilver,
    PromotedBishop,
    PromotedRook,
}

/// SFEN の持ち駒順（飛・角・金・銀・桂・香・歩）。
pub const HAND_ORDER: [PieceKind; 7] = [
    PieceKind::Rook,
    PieceKind::Bishop,
    PieceKind::Gold,
    PieceKind::Silver,
    PieceKind::Knight,
    PieceKind::Lance,
    PieceKind::Pawn,
];

impl PieceKind {
    pub fn is_promoted(self) -> bool {
        matches!(
            self,
            Self::PromotedPawn
                | Self::PromotedLance
                | Self::PromotedKnight
                | Self::PromotedSilver
                | Self::PromotedBishop
                | Self::PromotedRook
        )
    }

    pub fn can_promote(self) -> bool {
        matches!(
            self,
            Self::Pawn | Self::Lance | Self::Knight | Self::Silver | Self::Bishop | Self::Rook
        )
    }

    pub fn promote(self) -> Option<Self> {
        match self {
            Self::Pawn => Some(Self::PromotedPawn),
            Self::Lance => Some(Self::PromotedLance),
            Self::Knight => Some(Self::PromotedKnight),
            Self::Silver => Some(Self::PromotedSilver),
            Self::Bishop => Some(Self::PromotedBishop),
            Self::Rook => Some(Self::PromotedRook),
            _ => None,
        }
    }

    pub fn unpromote(self) -> Self {
        match self {
            Self::PromotedPawn => Self::Pawn,
            Self::PromotedLance => Self::Lance,
            Self::PromotedKnight => Self::Knight,
            Self::PromotedSilver => Self::Silver,
            Self::PromotedBishop => Self::Bishop,
            Self::PromotedRook => Self::Rook,
            other => other,
        }
    }

    /// 持ち駒にできる駒なら HAND_ORDER の添字を返す。
    pub fn hand_index(self) -> Option<usize> {
        HAND_ORDER.iter().position(|&kind| kind == self)
    }

    /// 持ち駒にできる駒を USI の駒文字（P/L/N/S/G/B/R）から変換。
    pub fn from_usi_letter(c: char) -> Option<Self> {
        match c {
            'P' => Some(Self::Pawn),
            'L' => Some(Self::Lance),
            'N' => Some(Self::Knight),
            'S' => Some(Self::Silver),
            'G' => Some(Self::Gold),
            'B' => Some(Self::Bishop),
            'R' => Some(Self::Rook),
            _ => None,
        }
    }

    pub fn to_usi_letter(self) -> Option<char> {
        match self.unpromote() {
            Self::Pawn => Some('P'),
            Self::Lance => Some('L'),
            Self::Knight => Some('N'),
            Self::Silver => Some('S'),
            Self::Gold => Some('G'),
            Self::Bishop => Some('B'),
            Self::Rook => Some('R'),
            _ => None,
        }
    }

    pub fn from_sfen_base(c: char) -> Option<Self> {
        match c {
            'P' => Some(Self::Pawn),
            'L' => Some(Self::Lance),
            'N' => Some(Self::Knight),
            'S' => Some(Self::Silver),
            'G' => Some(Self::Gold),
            'B' => Some(Self::Bishop),
            'R' => Some(Self::Rook),
            'K' => Some(Self::King),
            _ => None,
        }
    }

    pub fn sfen_base(self) -> char {
        match self.unpromote() {
            Self::Pawn => 'P',
            Self::Lance => 'L',
            Self::Knight => 'N',
            Self::Silver => 'S',
            Self::Gold => 'G',
            Self::Bishop => 'B',
            Self::Rook => 'R',
            Self::King => 'K',
            _ => unreachable!("unpromote only returns base pieces"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Piece {
    pub color: Color,
    pub kind: PieceKind,
}

impl Piece {
    pub fn new(color: Color, kind: PieceKind) -> Self {
        Self { color, kind }
    }

    /// SFEN の1駒表記（成駒は '+' を前置、先手は大文字）。
    pub fn to_sfen(self) -> String {
        let mut out = String::new();
        if self.kind.is_promoted() {
            out.push('+');
        }
        let base = self.kind.sfen_base();
        out.push(match self.color {
            Color::Black => base,
            Color::White => base.to_ascii_lowercase(),
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_usi_roundtrip() {
        for file in 1..=9 {
            for rank in 1..=9 {
                let sq = Square::new(file, rank).unwrap();
                assert_eq!(Square::from_usi(&sq.to_usi()), Some(sq));
                assert_eq!(Square::from_index(sq.index()), Some(sq));
            }
        }
        assert_eq!(Square::from_usi("0a"), None);
        assert_eq!(Square::from_usi("5j"), None);
    }
}
