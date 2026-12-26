use super::types::{PieceKind, Square};

/// 指し手。USI 形式と相互変換できる。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Move {
    Normal {
        from: Square,
        to: Square,
        promote: bool,
    },
    Drop {
        kind: PieceKind,
        to: Square,
    },
}

impl Move {
    pub fn to(self) -> Square {
        match self {
            Self::Normal { to, .. } | Self::Drop { to, .. } => to,
        }
    }

    pub fn from(self) -> Option<Square> {
        match self {
            Self::Normal { from, .. } => Some(from),
            Self::Drop { .. } => None,
        }
    }

    pub fn is_promote(self) -> bool {
        matches!(self, Self::Normal { promote: true, .. })
    }

    /// USI 形式（例: "7g7f", "8h2b+", "P*5e"）から変換。
    pub fn from_usi(text: &str) -> Option<Self> {
        let text = text.trim();
        let mut chars = text.chars();
        let first = chars.next()?;
        if let Some(kind) = PieceKind::from_usi_letter(first) {
            if chars.next()? != '*' {
                return None;
            }
            let to = Square::from_usi(chars.as_str())?;
            return Some(Self::Drop { kind, to });
        }
        if !text.is_ascii() || text.len() < 4 {
            return None;
        }
        let from = Square::from_usi(&text[..2])?;
        let rest = &text[2..];
        let to = Square::from_usi(&rest[..2])?;
        let promote = match &rest[2..] {
            "" => false,
            "+" => true,
            _ => return None,
        };
        Some(Self::Normal { from, to, promote })
    }

    /// USI 形式へ変換。
    pub fn to_usi(self) -> String {
        match self {
            Self::Normal { from, to, promote } => {
                let mut s = format!("{}{}", from.to_usi(), to.to_usi());
                if promote {
                    s.push('+');
                }
                s
            }
            Self::Drop { kind, to } => {
                let letter = kind.to_usi_letter().unwrap_or('?');
                format!("{}*{}", letter, to.to_usi())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usi_move_roundtrip() {
        for text in ["7g7f", "8h2b+", "P*5e", "G*4d", "1a1b"] {
            let mv = Move::from_usi(text).unwrap();
            assert_eq!(mv.to_usi(), text);
        }
    }

    #[test]
    fn invalid_usi_moves() {
        for text in ["", "7g", "7g7f++", "K*5e", "P5e", "7g7f ", "9i9j"] {
            if text == "7g7f " {
                assert!(Move::from_usi(text).is_some());
            } else {
                assert!(Move::from_usi(text).is_none(), "{text}");
            }
        }
    }
}
