//! ゲーム層（GTK 非依存）: 局面、合法手判定、反則分類、終局判定。

pub mod foul;
pub mod position;
pub mod result;
pub mod rules;
pub mod sfen;
pub mod shogi_move;
pub mod types;

pub use foul::{Foul, FoulReason, classify_foul, validate_move};
pub use position::{Position, START_SFEN};
pub use result::{EndReason, GameResult, MoveOutcome, RepetitionResult};
pub use rules::{
    generate_candidate_moves, has_legal_move, in_check, in_promotion_zone, is_checkmate,
    is_forced_promotion,
};
pub use sfen::PositionError;
pub use shogi_move::Move;
pub use types::{Color, HAND_ORDER, Piece, PieceKind, Square};
