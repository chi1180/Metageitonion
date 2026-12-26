use crate::db::MoveRecord;
use crate::engine::{Score, SearchInfo};
use crate::game::{
    Color, EndReason, FoulReason, GameResult, Move, MoveOutcome, Position, PositionError,
    RepetitionResult, has_legal_move,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SessionPhase {
    HumanTurn,
    EngineTurn,
    Finished,
    Aborted,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HumanMoveOutcome {
    Applied,
    GameEnded {
        result: GameResult,
        reason: EndReason,
    },
    Foul {
        reason: FoulReason,
    },
    NotYourTurn,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EngineMoveOutcome {
    Applied,
    GameEnded {
        result: GameResult,
        reason: EndReason,
    },
    EngineFoul {
        reason: FoulReason,
    },
    NotEngineTurn,
}

/// 1局分の対局セッション（アプリ層）。
#[derive(Clone, Debug)]
pub struct GameSession {
    pub game_id: Option<i64>,
    pub start_sfen: String,
    pub position: Position,
    pub human_color: Color,
    pub engine_id: Option<i64>,
    pub engine_name: String,
    pub phase: SessionPhase,
    pub result: Option<GameResult>,
    pub end_reason: Option<EndReason>,
    pub moves: Vec<MoveRecord>,
    pub last_move: Option<Move>,
}

impl GameSession {
    pub fn new(
        start_sfen: String,
        human_color: Color,
        engine_id: Option<i64>,
        engine_name: String,
    ) -> Result<Self, PositionError> {
        let position = Position::from_sfen(&start_sfen)?;
        let phase = if position.side_to_move() == human_color {
            SessionPhase::HumanTurn
        } else {
            SessionPhase::EngineTurn
        };
        Ok(Self {
            game_id: None,
            start_sfen,
            position,
            human_color,
            engine_id,
            engine_name,
            phase,
            result: None,
            end_reason: None,
            moves: Vec::new(),
            last_move: None,
        })
    }

    pub fn engine_color(&self) -> Color {
        self.human_color.opposite()
    }

    pub fn is_human_turn(&self) -> bool {
        self.phase == SessionPhase::HumanTurn
    }

    pub fn is_active(&self) -> bool {
        matches!(
            self.phase,
            SessionPhase::HumanTurn | SessionPhase::EngineTurn
        )
    }

    /// 人間の着手を検証・適用する。反則時は盤面を変更せず敗北を確定する。
    pub fn human_move(&mut self, mv: Move) -> HumanMoveOutcome {
        if self.phase != SessionPhase::HumanTurn {
            return HumanMoveOutcome::NotYourTurn;
        }
        let outcome = match self.position.try_move(mv) {
            Ok(outcome) => outcome,
            Err(foul) => {
                self.result = Some(GameResult::for_winner(self.human_color.opposite()));
                self.end_reason = Some(EndReason::Foul(foul.reason));
                self.phase = SessionPhase::Finished;
                return HumanMoveOutcome::Foul {
                    reason: foul.reason,
                };
            }
        };
        self.push_move(mv, None);
        self.position = outcome.position.clone();
        if let Some((result, reason)) = self.detect_end(&outcome, self.human_color) {
            self.result = Some(result);
            self.end_reason = Some(reason.clone());
            self.phase = SessionPhase::Finished;
            return HumanMoveOutcome::GameEnded { result, reason };
        }
        self.phase = SessionPhase::EngineTurn;
        HumanMoveOutcome::Applied
    }

    /// エンジンの `bestmove` を検証・適用する。反則時は盤面を変更せず中断する。
    pub fn engine_move(&mut self, mv: Move, info: Option<&SearchInfo>) -> EngineMoveOutcome {
        if self.phase != SessionPhase::EngineTurn {
            return EngineMoveOutcome::NotEngineTurn;
        }
        if let Some(info) = info {
            self.update_eval_from_info(info);
        }
        let outcome = match self.position.try_move(mv) {
            Ok(outcome) => outcome,
            Err(foul) => {
                self.phase = SessionPhase::Aborted;
                self.end_reason = Some(EndReason::EngineError);
                return EngineMoveOutcome::EngineFoul {
                    reason: foul.reason,
                };
            }
        };
        self.push_move(mv, None);
        self.position = outcome.position.clone();
        if let Some((result, reason)) = self.detect_end(&outcome, self.engine_color()) {
            self.result = Some(result);
            self.end_reason = Some(reason.clone());
            self.phase = SessionPhase::Finished;
            return EngineMoveOutcome::GameEnded { result, reason };
        }
        self.phase = SessionPhase::HumanTurn;
        EngineMoveOutcome::Applied
    }

    /// エンジンの探索情報を直前の手（人間の手）の評価値として記録する。
    pub fn update_eval_from_info(&mut self, info: &SearchInfo) {
        let side_to_move = self.position.side_to_move();
        let Some(record) = self.moves.last_mut() else {
            return;
        };
        if let Some(score) = info.score {
            match score.normalize_for_black(side_to_move) {
                Score::Cp(v) => {
                    record.eval_cp = Some(v);
                    record.eval_mate = None;
                }
                Score::Mate(v) => {
                    record.eval_mate = Some(v);
                    record.eval_cp = None;
                }
            }
        }
        if let Some(depth) = info.depth {
            record.depth = Some(depth);
        }
        if !info.pv.is_empty() {
            record.pv = Some(info.pv.join(" "));
        }
    }

    pub fn resign(&mut self) -> (GameResult, EndReason) {
        let result = GameResult::for_winner(self.engine_color());
        let reason = EndReason::Resign;
        self.finish(result, reason.clone());
        (result, reason)
    }

    pub fn engine_resign(&mut self) -> (GameResult, EndReason) {
        let result = GameResult::for_winner(self.human_color);
        let reason = EndReason::Resign;
        self.finish(result, reason.clone());
        (result, reason)
    }

    pub fn engine_win(&mut self) -> (GameResult, EndReason) {
        let result = GameResult::for_winner(self.engine_color());
        let reason = EndReason::EnteringKing;
        self.finish(result, reason.clone());
        (result, reason)
    }

    pub fn abort(&mut self) {
        self.phase = SessionPhase::Aborted;
        self.end_reason = Some(EndReason::Aborted);
    }

    pub fn abort_engine_error(&mut self) {
        self.phase = SessionPhase::Aborted;
        self.end_reason = Some(EndReason::EngineError);
    }

    fn finish(&mut self, result: GameResult, reason: EndReason) {
        self.result = Some(result);
        self.end_reason = Some(reason);
        self.phase = SessionPhase::Finished;
    }

    fn push_move(&mut self, mv: Move, eval: Option<Score>) {
        let ply = self.moves.len() as i64 + 1;
        let (eval_cp, eval_mate) = match eval {
            Some(Score::Cp(v)) => (Some(v), None),
            Some(Score::Mate(v)) => (None, Some(v)),
            None => (None, None),
        };
        self.moves.push(MoveRecord {
            ply,
            usi_move: mv.to_usi(),
            eval_cp,
            eval_mate,
            depth: None,
            pv: None,
        });
        self.last_move = Some(mv);
    }

    fn detect_end(&self, outcome: &MoveOutcome, mover: Color) -> Option<(GameResult, EndReason)> {
        if outcome.checkmate || !has_legal_move(&outcome.position) {
            return Some((GameResult::for_winner(mover), EndReason::Mate));
        }
        if let Some(repetition) = outcome.repetition {
            return Some(match repetition {
                RepetitionResult::Draw => (GameResult::Draw, EndReason::Sennichite),
                RepetitionResult::PerpetualCheck { loser } => (
                    GameResult::for_winner(loser.opposite()),
                    EndReason::PerpetualCheck,
                ),
            });
        }
        None
    }
}
