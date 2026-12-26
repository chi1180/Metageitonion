use crate::game::{Move, Position, START_SFEN};

use super::kif_notation::{move_to_kif, parse_kif_move};
use super::{KifuError, KifuRecord, replay};

/// KifuRecord を KIF 形式の文字列へ書き出す。
pub fn write_kif(record: &KifuRecord) -> Result<String, KifuError> {
    let mut pos = Position::from_sfen(&record.start_sfen)?;
    let mut out = String::new();
    out.push_str("# KIF\n");
    out.push_str("手合割：平手\n");
    out.push_str("先手：先手\n");
    out.push_str("後手：後手\n");
    if record.start_sfen != START_SFEN {
        out.push_str(&format!("# SFEN: {}\n", record.start_sfen));
    }
    out.push_str("手数 ---- 指し手 ----\n");
    for (i, &mv) in record.moves.iter().enumerate() {
        let notation = move_to_kif(&pos, mv);
        out.push_str(&format!("{} {}\n", i + 1, notation));
        let outcome = pos
            .try_move(mv)
            .map_err(|f| KifuError::IllegalMove(format!("{}: {:?}", mv.to_usi(), f.reason)))?;
        pos = outcome.position;
    }
    Ok(out)
}

/// KIF 形式の文字列から KifuRecord を読み込む。
pub fn read_kif(text: &str) -> Result<KifuRecord, KifuError> {
    let mut start_sfen = START_SFEN.to_string();
    let mut move_lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("# SFEN:") {
            start_sfen = rest.trim().to_string();
            continue;
        }
        if trimmed.starts_with('#') || trimmed.starts_with('*') {
            continue;
        }
        if let Some(first) = trimmed.chars().next()
            && first.is_ascii_digit()
        {
            move_lines.push(trimmed.to_string());
        }
    }
    let mut pos = Position::from_sfen(&start_sfen)?;
    let mut moves: Vec<Move> = Vec::new();
    let mut last_to = None;
    for line in move_lines {
        let (ply_part, rest) = line
            .split_once(char::is_whitespace)
            .ok_or_else(|| KifuError::Parse(format!("Invalid move line: {line}")))?;
        if ply_part.parse::<u32>().is_err() {
            continue;
        }
        let rest = rest.trim();
        let rest = rest.trim_start_matches(['▲', '△', '☗', '☖']).trim();
        if rest.is_empty() || rest.starts_with("まで") {
            continue;
        }
        let mv = parse_kif_move(&pos, rest, last_to)?;
        let outcome = pos
            .try_move(mv)
            .map_err(|f| KifuError::IllegalMove(format!("{rest}: {:?}", f.reason)))?;
        pos = outcome.position;
        last_to = Some(mv.to());
        moves.push(mv);
    }
    Ok(KifuRecord { start_sfen, moves })
}

/// KIF を読み込んで最終局面を返す。
pub fn final_position(text: &str) -> Result<Position, KifuError> {
    let record = read_kif(text)?;
    replay(&record.start_sfen, &record.moves)
}
