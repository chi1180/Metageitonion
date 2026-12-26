use crate::game::{Color, HAND_ORDER, Move, Piece, PieceKind, Position, Square};

use super::csa_code::{cell_to_csa, parse_cell, parse_piece_code, piece_code};
use super::{KifuError, KifuRecord};

/// KifuRecord を CSA 形式の文字列へ書き出す。
pub fn write_csa(record: &KifuRecord) -> Result<String, KifuError> {
    let mut pos = Position::from_sfen(&record.start_sfen)?;
    let mut out = String::new();
    out.push_str("V2.2\n");
    out.push_str("N+先手\n");
    out.push_str("N-後手\n");
    out.push_str(&format!("' SFEN: {}\n", record.start_sfen));
    for rank in 1..=9u8 {
        out.push_str(&format!("P{rank}"));
        for file in (1..=9u8).rev() {
            let sq = Square::new(file, rank).expect("1..=9 is valid");
            out.push_str(&cell_to_csa(pos.piece_at(sq)));
        }
        out.push('\n');
    }
    for color in [Color::Black, Color::White] {
        let mut line = String::from(match color {
            Color::Black => "P+",
            Color::White => "P-",
        });
        for (idx, kind) in HAND_ORDER.iter().enumerate() {
            let count = pos.hand(color)[idx];
            for _ in 0..count {
                line.push_str("00");
                line.push_str(piece_code(*kind));
            }
        }
        if line.len() > 2 {
            out.push_str(&line);
            out.push('\n');
        }
    }
    for &mv in &record.moves {
        let sign = match pos.side_to_move() {
            Color::Black => '+',
            Color::White => '-',
        };
        let text = match mv {
            Move::Drop { kind, to } => {
                format!("{sign}00{}{}{}", to.file(), to.rank(), piece_code(kind))
            }
            Move::Normal { from, to, promote } => {
                let piece = pos.piece_at(from).ok_or_else(|| {
                    KifuError::IllegalMove("No piece on the source square".into())
                })?;
                let kind = if promote {
                    piece.kind.promote().unwrap_or(piece.kind)
                } else {
                    piece.kind
                };
                format!(
                    "{sign}{}{}{}{}{}",
                    from.file(),
                    from.rank(),
                    to.file(),
                    to.rank(),
                    piece_code(kind)
                )
            }
        };
        out.push_str(&text);
        out.push('\n');
        let outcome = pos
            .try_move(mv)
            .map_err(|f| KifuError::IllegalMove(format!("{}: {:?}", mv.to_usi(), f.reason)))?;
        pos = outcome.position;
    }
    Ok(out)
}

/// CSA 形式の文字列から KifuRecord を読み込む。
pub fn read_csa(text: &str) -> Result<KifuRecord, KifuError> {
    let mut sfen_comment: Option<String> = None;
    let mut board: [Option<Piece>; 81] = [None; 81];
    let mut hands = [[0u8; 7]; 2];
    let mut has_position_lines = false;
    let mut move_lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("' SFEN:") {
            sfen_comment = Some(rest.trim().to_string());
            continue;
        }
        if trimmed.starts_with('\'') || trimmed.starts_with('#') {
            continue;
        }
        if trimmed == "PI" {
            has_position_lines = true;
            continue;
        }
        if let Some(rest) = line.strip_prefix('P') {
            let mut chars = rest.chars();
            if let Some(first) = chars.next() {
                if let Some(rank) = first.to_digit(10) {
                    has_position_lines = true;
                    parse_board_row(rank as u8, &rest[first.len_utf8()..], &mut board)?;
                } else if first == '+' || first == '-' {
                    has_position_lines = true;
                    let color = if first == '+' {
                        Color::Black
                    } else {
                        Color::White
                    };
                    parse_hand_line(&rest[first.len_utf8()..], color, &mut hands)?;
                }
            }
            continue;
        }
        if trimmed.starts_with('+') || trimmed.starts_with('-') {
            move_lines.push(trimmed.to_string());
        }
    }
    let start_sfen = if let Some(sfen) = sfen_comment {
        sfen
    } else {
        if !has_position_lines {
            return Err(KifuError::Parse("CSA has no initial position".into()));
        }
        let side = move_lines
            .first()
            .and_then(|l| l.chars().next())
            .map(|c| if c == '-' { Color::White } else { Color::Black })
            .unwrap_or(Color::Black);
        Position::from_parts(board, hands, side, 1).to_sfen()
    };
    let mut pos = Position::from_sfen(&start_sfen)?;
    let mut moves = Vec::new();
    for line in move_lines {
        let mv = parse_csa_move(&pos, &line)?;
        let outcome = pos
            .try_move(mv)
            .map_err(|f| KifuError::IllegalMove(format!("{line}: {:?}", f.reason)))?;
        pos = outcome.position;
        moves.push(mv);
    }
    Ok(KifuRecord { start_sfen, moves })
}

fn parse_board_row(rank: u8, rest: &str, board: &mut [Option<Piece>; 81]) -> Result<(), KifuError> {
    if !(1..=9).contains(&rank) || rest.chars().count() < 27 {
        return Err(KifuError::Parse(format!(
            "Invalid board row: P{rank}{rest}"
        )));
    }
    let cells: Vec<&str> = rest
        .as_bytes()
        .chunks(3)
        .take(9)
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or(""))
        .collect();
    for (i, cell) in cells.iter().enumerate() {
        let file = 9 - i as u8;
        let sq = Square::new(file, rank).expect("1..=9 is valid");
        let piece =
            parse_cell(cell).ok_or_else(|| KifuError::Parse(format!("Invalid cell: {cell}")))?;
        board[sq.index()] = piece;
    }
    Ok(())
}

fn parse_hand_line(rest: &str, color: Color, hands: &mut [[u8; 7]; 2]) -> Result<(), KifuError> {
    let bytes = rest.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return Err(KifuError::Parse(format!("Invalid hand row: {rest}")));
    }
    for chunk in bytes.chunks(4) {
        let code = std::str::from_utf8(&chunk[2..4]).unwrap_or("");
        let kind = parse_piece_code(code)
            .ok_or_else(|| KifuError::Parse(format!("Invalid hand piece code: {code}")))?;
        let idx = kind
            .hand_index()
            .ok_or_else(|| KifuError::Parse(format!("Piece cannot be in hand: {code}")))?;
        hands[color.index()][idx] += 1;
    }
    Ok(())
}

fn parse_csa_move(pos: &Position, line: &str) -> Result<Move, KifuError> {
    let chars: Vec<char> = line.chars().collect();
    if chars.len() < 7 {
        return Err(KifuError::Parse(format!("Invalid CSA move: {line}")));
    }
    let sign = match chars[0] {
        '+' => Color::Black,
        '-' => Color::White,
        _ => return Err(KifuError::Parse(format!("Invalid CSA turn: {line}"))),
    };
    if sign != pos.side_to_move() {
        return Err(KifuError::Parse(format!("Turn does not match: {line}")));
    }
    let from_file = chars[1].to_digit(10).unwrap_or(0) as u8;
    let from_rank = chars[2].to_digit(10).unwrap_or(0) as u8;
    let to_file = chars[3].to_digit(10).unwrap_or(0) as u8;
    let to_rank = chars[4].to_digit(10).unwrap_or(0) as u8;
    let to = Square::new(to_file, to_rank)
        .ok_or_else(|| KifuError::Parse(format!("Invalid CSA destination: {line}")))?;
    let code: String = chars[5..7].iter().collect();
    let target_kind = parse_piece_code(&code)
        .ok_or_else(|| KifuError::Parse(format!("Invalid CSA piece code: {line}")))?;
    if from_file == 0 && from_rank == 0 {
        if target_kind.is_promoted() || target_kind == PieceKind::King {
            return Err(KifuError::Parse(format!(
                "Invalid CSA dropped piece: {line}"
            )));
        }
        return Ok(Move::Drop {
            kind: target_kind,
            to,
        });
    }
    let from = Square::new(from_file, from_rank)
        .ok_or_else(|| KifuError::Parse(format!("Invalid CSA source: {line}")))?;
    let piece = pos
        .piece_at(from)
        .ok_or_else(|| KifuError::IllegalMove(format!("No piece on the source square: {line}")))?;
    let promote = if target_kind == piece.kind {
        false
    } else if piece.kind.can_promote() && target_kind == piece.kind.promote().unwrap_or(piece.kind)
    {
        true
    } else {
        return Err(KifuError::Parse(format!(
            "CSA piece code does not match: {line}"
        )));
    };
    Ok(Move::Normal { from, to, promote })
}
