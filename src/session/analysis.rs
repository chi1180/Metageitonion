use crate::db::MoveRecord;
use crate::engine::{Score, SearchInfo};
use crate::game::Color;

/// 評価値グラフ用の1点。
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct EvalPoint {
    pub ply: i64,
    pub value: EvalValue,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum EvalValue {
    Cp(i32),
    Mate(i32),
}

impl EvalValue {
    /// グラフ描画用に [-1.0, 1.0] へ正規化する（先手視点、正で先手有利）。
    pub fn normalized(self) -> f32 {
        match self {
            Self::Cp(v) => (v as f32 / 1000.0).clamp(-1.0, 1.0),
            Self::Mate(v) => {
                if v > 0 {
                    1.0
                } else {
                    -1.0
                }
            }
        }
    }

    pub fn is_mate(self) -> bool {
        matches!(self, Self::Mate(_))
    }
}

/// DB の指し手記録から評価値点列を取り出す（先手視点）。
pub fn eval_points(moves: &[MoveRecord]) -> Vec<EvalPoint> {
    let mut points = Vec::new();
    for record in moves {
        if let Some(cp) = record.eval_cp {
            points.push(EvalPoint {
                ply: record.ply,
                value: EvalValue::Cp(cp),
            });
        } else if let Some(mate) = record.eval_mate {
            points.push(EvalPoint {
                ply: record.ply,
                value: EvalValue::Mate(mate),
            });
        }
    }
    points
}

/// 評価値の急落箇所を悪手候補として返す（閾値はセンチポーン）。
pub fn detect_blunders(moves: &[MoveRecord], threshold_cp: i32) -> Vec<i64> {
    let points = eval_points(moves);
    let mut out = Vec::new();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (EvalValue::Cp(av), EvalValue::Cp(bv)) = (a.value, b.value) else {
            continue;
        };
        let delta = bv - av;
        // 手番は ply の偶奇で決まる（1手目は先手）。
        let mover_is_black = a.ply % 2 == 1;
        let blunder = if mover_is_black {
            delta <= -threshold_cp
        } else {
            delta >= threshold_cp
        };
        if blunder {
            out.push(b.ply);
        }
    }
    out
}

/// SearchInfo から表示用の評価値文字列を作る（先手視点）。
pub fn format_score(info: &SearchInfo, side_to_move: Color) -> Option<String> {
    let score = info.score?.normalize_for_black(side_to_move);
    Some(match score {
        Score::Cp(v) => {
            let sign = if v > 0 { "+" } else { "" };
            format!("{sign}{v}")
        }
        Score::Mate(v) => {
            if v > 0 {
                format!("mate in {v}")
            } else {
                format!("mated in {}", -v)
            }
        }
    })
}
