//! 棋譜入出力（KIF / CSA / SFEN）。GTK 非依存。

pub mod csa;
pub mod csa_code;
pub mod kif;
pub mod kif_notation;

use thiserror::Error;

use crate::game::{Move, Position, PositionError, START_SFEN};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum KifuError {
    #[error("Failed to parse kifu: {0}")]
    Parse(String),
    #[error("Illegal move: {0}")]
    IllegalMove(String),
    #[error("Failed to parse position: {0}")]
    Position(#[from] PositionError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KifuRecord {
    pub start_sfen: String,
    pub moves: Vec<Move>,
}

impl KifuRecord {
    pub fn startpos() -> Self {
        Self {
            start_sfen: START_SFEN.to_string(),
            moves: Vec::new(),
        }
    }

    pub fn from_position(position: &Position) -> Self {
        Self {
            start_sfen: position.to_sfen(),
            moves: Vec::new(),
        }
    }

    /// 開始局面から指し手を再生して最終局面を得る。
    pub fn final_position(&self) -> Result<Position, KifuError> {
        replay(&self.start_sfen, &self.moves)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KifuFormat {
    Kif,
    Csa,
    Sfen,
}

impl KifuFormat {
    pub fn from_extension(path: &std::path::Path) -> Option<Self> {
        match path
            .extension()
            .and_then(|e| e.to_str())?
            .to_lowercase()
            .as_str()
        {
            "kif" | "kifu" => Some(Self::Kif),
            "csa" => Some(Self::Csa),
            "sfen" => Some(Self::Sfen),
            _ => None,
        }
    }
}

/// 開始局面と指し手列を再生して局面を返す。
pub fn replay(start_sfen: &str, moves: &[Move]) -> Result<Position, KifuError> {
    let mut pos = Position::from_sfen(start_sfen)?;
    for mv in moves {
        let outcome = pos
            .try_move(*mv)
            .map_err(|f| KifuError::IllegalMove(format!("{}: {:?}", mv.to_usi(), f.reason)))?;
        pos = outcome.position;
    }
    Ok(pos)
}

/// 棋譜を指定形式で書き出す。
pub fn export(record: &KifuRecord, format: KifuFormat) -> Result<String, KifuError> {
    match format {
        KifuFormat::Kif => kif::write_kif(record),
        KifuFormat::Csa => csa::write_csa(record),
        KifuFormat::Sfen => Ok(record.final_position()?.to_sfen()),
    }
}

/// 指定形式の棋譜を読み込む。
pub fn import(text: &str, format: KifuFormat) -> Result<KifuRecord, KifuError> {
    match format {
        KifuFormat::Kif => kif::read_kif(text),
        KifuFormat::Csa => csa::read_csa(text),
        KifuFormat::Sfen => {
            let pos = Position::from_sfen(text.trim())?;
            Ok(KifuRecord::from_position(&pos))
        }
    }
}
