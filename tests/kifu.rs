use metageitonion::game::{Move, Position, START_SFEN};
use metageitonion::kifu::{KifuFormat, KifuRecord, export, import};

fn sample_moves() -> Vec<Move> {
    [
        "7g7f", "3c3d", "2g2f", "8c8d", "2f2e", "8d8e", "2e2d", "2b3c", "2d2c+", "3a2b",
    ]
    .iter()
    .map(|t| Move::from_usi(t).unwrap())
    .collect()
}

fn sample_record() -> KifuRecord {
    KifuRecord {
        start_sfen: START_SFEN.to_string(),
        moves: sample_moves(),
    }
}

#[test]
fn kif_roundtrip() {
    let record = sample_record();
    let text = export(&record, KifuFormat::Kif).unwrap();
    assert!(text.contains("７六歩(77)"));
    let back = import(&text, KifuFormat::Kif).unwrap();
    assert_eq!(back, record);
    assert_eq!(
        back.final_position().unwrap(),
        record.final_position().unwrap()
    );
}

#[test]
fn csa_roundtrip() {
    let record = sample_record();
    let text = export(&record, KifuFormat::Csa).unwrap();
    assert!(text.contains("+7776FU"));
    assert!(text.contains("+2423TO"));
    let back = import(&text, KifuFormat::Csa).unwrap();
    assert_eq!(back, record);
    assert_eq!(
        back.final_position().unwrap(),
        record.final_position().unwrap()
    );
}

#[test]
fn kif_supports_drops_and_custom_start() {
    let start = "4k4/9/9/9/9/9/9/9/4K4 b P 1";
    let record = KifuRecord {
        start_sfen: start.to_string(),
        moves: vec![
            Move::from_usi("P*5e").unwrap(),
            Move::from_usi("5a5b").unwrap(),
        ],
    };
    let kif = export(&record, KifuFormat::Kif).unwrap();
    assert!(kif.contains("５五歩打"));
    assert_eq!(import(&kif, KifuFormat::Kif).unwrap(), record);
    let csa = export(&record, KifuFormat::Csa).unwrap();
    assert!(csa.contains("+0055FU"));
    assert_eq!(import(&csa, KifuFormat::Csa).unwrap(), record);
}

#[test]
fn sfen_position_roundtrip() {
    let record = sample_record();
    let sfen = export(&record, KifuFormat::Sfen).unwrap();
    let back = import(&sfen, KifuFormat::Sfen).unwrap();
    assert!(back.moves.is_empty());
    let pos = Position::from_sfen(&back.start_sfen).unwrap();
    assert_eq!(pos, record.final_position().unwrap());
}

#[test]
fn csa_without_sfen_comment_uses_board_lines() {
    let record = sample_record();
    let full = export(&record, KifuFormat::Csa).unwrap();
    let without_comment: String = full
        .lines()
        .filter(|line| !line.starts_with("' SFEN:"))
        .collect::<Vec<_>>()
        .join("\n");
    let back = import(&without_comment, KifuFormat::Csa).unwrap();
    assert_eq!(back.start_sfen, START_SFEN);
    assert_eq!(back.moves, record.moves);
}
