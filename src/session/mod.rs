//! 対局セッション（アプリ層）。

pub mod analysis;
pub mod resume;
pub mod state;

pub use analysis::{EvalPoint, EvalValue, detect_blunders, eval_points, format_score};
pub use resume::winner_label;
pub use state::{EngineMoveOutcome, GameSession, HumanMoveOutcome, SessionPhase};
