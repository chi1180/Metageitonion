use super::position::Position;
use super::types::{Color, HAND_ORDER, Piece, PieceKind, Square};
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PositionError {
    #[error("Invalid SFEN: {0}")]
    InvalidSfen(String),
}

impl Position {
    /// SFEN 文字列から局面を復元する。
    pub fn from_sfen(sfen: &str) -> Result<Self, PositionError> {
        let fields: Vec<&str> = sfen.split_whitespace().collect();
        if fields.len() < 3 || fields.len() > 4 {
            return Err(PositionError::InvalidSfen(sfen.to_string()));
        }
        let mut pos = Position::empty();
        parse_board(fields[0], &mut pos)?;
        pos.side_to_move = match fields[1] {
            "b" => Color::Black,
            "w" => Color::White,
            _ => return Err(PositionError::InvalidSfen(sfen.to_string())),
        };
        parse_hands(fields[2], &mut pos)?;
        pos.ply = fields
            .get(3)
            .map(|s| {
                s.parse::<u32>()
                    .map_err(|_| PositionError::InvalidSfen(sfen.to_string()))
            })
            .transpose()?
            .unwrap_or(1);
        pos.history = vec![pos.hash()];
        Ok(pos)
    }

    /// SFEN 文字列へ変換する。
    pub fn to_sfen(&self) -> String {
        format!("{} {}", self.base_sfen(), self.ply)
    }

    /// 手数を含まない SFEN（局面同一性の比較用）。
    pub fn base_sfen(&self) -> String {
        let mut out = String::new();
        for rank in 1..=9u8 {
            if rank > 1 {
                out.push('/');
            }
            let mut empties = 0;
            for file in (1..=9u8).rev() {
                let sq = Square::new(file, rank).expect("1..=9 is valid");
                match self.piece_at(sq) {
                    Some(piece) => {
                        if empties > 0 {
                            out.push(char::from(b'0' + empties));
                            empties = 0;
                        }
                        out.push_str(&piece.to_sfen());
                    }
                    None => empties += 1,
                }
            }
            if empties > 0 {
                out.push(char::from(b'0' + empties));
            }
        }
        out.push(' ');
        out.push(match self.side_to_move {
            Color::Black => 'b',
            Color::White => 'w',
        });
        out.push(' ');
        let hand = format_hands(&self.hands);
        if hand.is_empty() {
            out.push('-');
        } else {
            out.push_str(&hand);
        }
        out
    }
}

fn parse_board(text: &str, pos: &mut Position) -> Result<(), PositionError> {
    let rows: Vec<&str> = text.split('/').collect();
    if rows.len() != 9 {
        return Err(PositionError::InvalidSfen(text.to_string()));
    }
    for (rank_idx, row) in rows.iter().enumerate() {
        let rank = rank_idx as u8 + 1;
        let mut file: i32 = 9;
        let mut chars = row.chars().peekable();
        while let Some(c) = chars.next() {
            if let Some(digit) = c.to_digit(10) {
                if digit == 0 || digit > 9 {
                    return Err(PositionError::InvalidSfen(text.to_string()));
                }
                file -= digit as i32;
                if file < 0 {
                    return Err(PositionError::InvalidSfen(text.to_string()));
                }
                continue;
            }
            let promoted = c == '+';
            let base_char = if promoted {
                chars
                    .next()
                    .ok_or_else(|| PositionError::InvalidSfen(text.to_string()))?
            } else {
                c
            };
            if file < 1 {
                return Err(PositionError::InvalidSfen(text.to_string()));
            }
            let color = if base_char.is_ascii_uppercase() {
                Color::Black
            } else {
                Color::White
            };
            let base = PieceKind::from_sfen_base(base_char.to_ascii_uppercase())
                .ok_or_else(|| PositionError::InvalidSfen(text.to_string()))?;
            let kind = if promoted {
                base.promote()
                    .ok_or_else(|| PositionError::InvalidSfen(text.to_string()))?
            } else {
                base
            };
            let sq = Square::new(file as u8, rank)
                .ok_or_else(|| PositionError::InvalidSfen(text.to_string()))?;
            pos.board[sq.index()] = Some(Piece::new(color, kind));
            file -= 1;
        }
        if file != 0 {
            return Err(PositionError::InvalidSfen(text.to_string()));
        }
    }
    Ok(())
}

fn parse_hands(text: &str, pos: &mut Position) -> Result<(), PositionError> {
    if text == "-" {
        return Ok(());
    }
    let mut count: u32 = 0;
    let mut has_digits = false;
    for c in text.chars() {
        if let Some(d) = c.to_digit(10) {
            count = count * 10 + d;
            has_digits = true;
            continue;
        }
        let color = if c.is_ascii_uppercase() {
            Color::Black
        } else {
            Color::White
        };
        let kind = PieceKind::from_sfen_base(c.to_ascii_uppercase())
            .filter(|k| k.hand_index().is_some())
            .ok_or_else(|| PositionError::InvalidSfen(text.to_string()))?;
        let idx = kind.hand_index().expect("hand piece kind");
        let amount = if has_digits { count } else { 1 };
        pos.hands[color.index()][idx] = (pos.hands[color.index()][idx] as u32 + amount) as u8;
        count = 0;
        has_digits = false;
    }
    if has_digits {
        return Err(PositionError::InvalidSfen(text.to_string()));
    }
    Ok(())
}

fn format_hands(hands: &[[u8; 7]; 2]) -> String {
    let mut out = String::new();
    for (color_idx, color) in [Color::Black, Color::White].into_iter().enumerate() {
        for (kind_idx, kind) in HAND_ORDER.iter().enumerate() {
            let count = hands[color_idx][kind_idx];
            if count == 0 {
                continue;
            }
            if count > 1 {
                out.push_str(&count.to_string());
            }
            let letter = kind
                .to_usi_letter()
                .expect("hand pieces have ASCII letters");
            out.push(match color {
                Color::Black => letter,
                Color::White => letter.to_ascii_lowercase(),
            });
        }
    }
    out
}
