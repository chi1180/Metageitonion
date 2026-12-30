use super::option::UsiOption;
use crate::game::Color;

/// 評価値。cp はセンチポーン、mate は詰み手数（正なら手番側の勝ち）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Score {
    Cp(i32),
    Mate(i32),
}

impl Score {
    /// 手番側視点の評価値を先手視点へ正規化する。
    pub fn normalize_for_black(self, side_to_move: Color) -> Self {
        if side_to_move == Color::Black {
            return self;
        }
        match self {
            Self::Cp(v) => Self::Cp(-v),
            Self::Mate(v) => Self::Mate(-v),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SearchInfo {
    pub depth: Option<u32>,
    pub seldepth: Option<u32>,
    pub time: Option<u64>,
    pub nodes: Option<u64>,
    pub nps: Option<u64>,
    pub multipv: Option<u32>,
    pub score: Option<Score>,
    pub pv: Vec<String>,
}

/// エンジンから UI へ送るイベント。
#[derive(Clone, Debug, PartialEq)]
pub enum EngineEvent {
    UsiOk,
    /// `readyok`。
    Ready,
    IdName(String),
    IdAuthor(String),
    OptionDef(UsiOption),
    Info(SearchInfo),
    InfoString(String),
    BestMove {
        mv: String,
        ponder: Option<String>,
    },
    Resign,
    Win,
    Error(String),
    Exited(Option<i32>),
}

/// エンジンの1行出力をイベントへパースする。未知の行は None。
pub fn parse_line(line: &str) -> Option<EngineEvent> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    if line == "usiok" {
        return Some(EngineEvent::UsiOk);
    }
    if line == "readyok" {
        return Some(EngineEvent::Ready);
    }
    if let Some(rest) = line.strip_prefix("id name ") {
        return Some(EngineEvent::IdName(rest.trim().to_string()));
    }
    if let Some(rest) = line.strip_prefix("id author ") {
        return Some(EngineEvent::IdAuthor(rest.trim().to_string()));
    }
    if line.starts_with("option name ") {
        return UsiOption::parse_line(line).map(EngineEvent::OptionDef);
    }
    if let Some(rest) = line.strip_prefix("info") {
        let rest = rest.trim_start();
        if let Some(text) = rest.strip_prefix("string ") {
            return Some(EngineEvent::InfoString(text.to_string()));
        }
        return parse_info(rest).map(EngineEvent::Info);
    }
    if let Some(rest) = line.strip_prefix("bestmove") {
        let mut tokens = rest.split_whitespace();
        let first = tokens.next()?;
        return match first {
            "resign" => Some(EngineEvent::Resign),
            "win" => Some(EngineEvent::Win),
            mv => {
                let mut ponder = None;
                while let Some(tok) = tokens.next() {
                    if tok == "ponder" {
                        ponder = tokens.next().map(str::to_string);
                    }
                }
                Some(EngineEvent::BestMove {
                    mv: mv.to_string(),
                    ponder,
                })
            }
        };
    }
    None
}

fn parse_info(rest: &str) -> Option<SearchInfo> {
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    let mut info = SearchInfo::default();
    let mut i = 0;
    while i < tokens.len() {
        let token = tokens[i];
        let next_num = |i: &mut usize| -> Option<u64> {
            *i += 1;
            tokens.get(*i).and_then(|v| v.parse::<u64>().ok())
        };
        match token {
            "depth" => info.depth = next_num(&mut i).map(|v| v as u32),
            "seldepth" => info.seldepth = next_num(&mut i).map(|v| v as u32),
            "time" => info.time = next_num(&mut i),
            "nodes" => info.nodes = next_num(&mut i),
            "nps" => info.nps = next_num(&mut i),
            "multipv" => info.multipv = next_num(&mut i).map(|v| v as u32),
            "score" => {
                let kind = tokens.get(i + 1).copied();
                let value = tokens.get(i + 2).and_then(|v| v.parse::<i32>().ok());
                if let (Some(kind), Some(value)) = (kind, value) {
                    info.score = match kind {
                        "cp" => Some(Score::Cp(value)),
                        "mate" => Some(Score::Mate(value)),
                        _ => None,
                    };
                    i += 2;
                }
            }
            "pv" => {
                info.pv = tokens[i + 1..].iter().map(|s| s.to_string()).collect();
                break;
            }
            _ => {}
        }
        i += 1;
    }
    Some(info)
}
