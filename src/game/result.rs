use super::foul::{Foul, validate_move_depth};
use super::position::Position;
use super::rules::{has_legal_move, in_check};
use super::shogi_move::Move;
use super::types::Color;

/// 千日手の判定結果。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RepetitionResult {
    /// 通常の千日手（引き分け）。
    Draw,
    /// 連続王手の千日手。王手を掛け続けた側の負け。
    PerpetualCheck { loser: Color },
}

/// 合法手を適用した結果。
#[derive(Clone, Debug)]
pub struct MoveOutcome {
    pub position: Position,
    pub check: bool,
    pub checkmate: bool,
    pub repetition: Option<RepetitionResult>,
}

impl Position {
    /// 指し手を検証して適用する。反則の場合は局面を変更せず `Err(Foul)` を返す。
    pub fn try_move(&self, mv: Move) -> Result<MoveOutcome, Foul> {
        if let Err(reason) = validate_move_depth(self, mv, 0) {
            return Err(Foul {
                reason,
                side: self.side_to_move,
            });
        }
        let next = self.apply_unchecked(mv);
        let check = in_check(&next, next.side_to_move);
        let repetition = next.repetition_result();
        let checkmate = check && !has_legal_move(&next);
        Ok(MoveOutcome {
            position: next,
            check,
            checkmate,
            repetition,
        })
    }

    /// 同一局面が 4 回出現していれば千日手判定を返す。
    pub fn repetition_result(&self) -> Option<RepetitionResult> {
        let current = self.hash();
        let indices: Vec<usize> = self
            .history
            .iter()
            .enumerate()
            .filter_map(|(i, &h)| (h == current).then_some(i))
            .collect();
        if indices.len() < 4 {
            return None;
        }
        let first = indices[0];
        let mut black_moves = 0u32;
        let mut white_moves = 0u32;
        let mut black_all_check = true;
        let mut white_all_check = true;
        for &(color, gave_check) in &self.checks[first.min(self.checks.len())..] {
            match color {
                Color::Black => {
                    black_moves += 1;
                    black_all_check &= gave_check;
                }
                Color::White => {
                    white_moves += 1;
                    white_all_check &= gave_check;
                }
            }
        }
        let black_perpetual = black_moves > 0 && black_all_check;
        let white_perpetual = white_moves > 0 && white_all_check;
        match (black_perpetual, white_perpetual) {
            (true, false) => Some(RepetitionResult::PerpetualCheck {
                loser: Color::Black,
            }),
            (false, true) => Some(RepetitionResult::PerpetualCheck {
                loser: Color::White,
            }),
            _ => Some(RepetitionResult::Draw),
        }
    }
}

/// 対局結果。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameResult {
    BlackWin,
    WhiteWin,
    Draw,
}

impl GameResult {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BlackWin => "black_win",
            Self::WhiteWin => "white_win",
            Self::Draw => "draw",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "black_win" => Some(Self::BlackWin),
            "white_win" => Some(Self::WhiteWin),
            "draw" => Some(Self::Draw),
            _ => None,
        }
    }

    pub fn winner(self) -> Option<Color> {
        match self {
            Self::BlackWin => Some(Color::Black),
            Self::WhiteWin => Some(Color::White),
            Self::Draw => None,
        }
    }

    pub fn for_winner(color: Color) -> Self {
        match color {
            Color::Black => Self::BlackWin,
            Color::White => Self::WhiteWin,
        }
    }
}

/// 終局理由。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EndReason {
    Resign,
    Foul(super::foul::FoulReason),
    Mate,
    Sennichite,
    PerpetualCheck,
    EnteringKing,
    EngineError,
    Aborted,
}

impl EndReason {
    pub fn as_str(&self) -> String {
        match self {
            Self::Resign => "resign".to_string(),
            Self::Foul(reason) => format!("foul:{}", reason.as_str()),
            Self::Mate => "mate".to_string(),
            Self::Sennichite => "sennichite".to_string(),
            Self::PerpetualCheck => "perpetual_check".to_string(),
            Self::EnteringKing => "entering_king".to_string(),
            Self::EngineError => "engine_error".to_string(),
            Self::Aborted => "aborted".to_string(),
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        if let Some(rest) = text.strip_prefix("foul:") {
            return super::foul::FoulReason::parse(rest).map(Self::Foul);
        }
        match text {
            "resign" => Some(Self::Resign),
            "mate" => Some(Self::Mate),
            "sennichite" => Some(Self::Sennichite),
            "perpetual_check" => Some(Self::PerpetualCheck),
            "entering_king" => Some(Self::EnteringKing),
            "engine_error" => Some(Self::EngineError),
            "aborted" => Some(Self::Aborted),
            _ => None,
        }
    }
}
