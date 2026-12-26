use metageitonion::game::{FoulReason, Move, Position, START_SFEN, classify_foul, is_checkmate};

fn pos(sfen: &str) -> Position {
    Position::from_sfen(sfen).expect("テスト用 SFEN は妥当")
}

fn mv(text: &str) -> Move {
    Move::from_usi(text).expect("テスト用 USI は妥当")
}

#[test]
fn startpos_sfen_roundtrip_and_apply() {
    let start = Position::startpos();
    assert_eq!(start.to_sfen(), START_SFEN);
    let out = start.try_move(mv("7g7f")).unwrap();
    assert!(!out.check);
    assert_eq!(out.position.to_sfen().split(' ').next_back(), Some("2"));
    let parsed = Position::from_sfen(&out.position.to_sfen()).unwrap();
    assert_eq!(parsed, out.position);
    assert_eq!(
        out.position.side_to_move(),
        metageitonion::game::Color::White
    );
}

#[test]
fn invalid_sfen_rejected() {
    assert!(Position::from_sfen("bad").is_err());
    assert!(Position::from_sfen("9/9/9/9/9/9/9/9/9 x - 1").is_err());
}

#[test]
fn nifu_and_boundaries() {
    let p = pos("4k4/9/9/9/9/9/4P4/9/4K4 b P 1");
    assert_eq!(classify_foul(&p, mv("P*5e")), Some(FoulReason::Nifu));
    assert_eq!(classify_foul(&p, mv("P*4e")), None);
    let promoted = pos("4k4/9/9/9/9/9/4+P4/9/4K4 b P 1");
    assert_eq!(classify_foul(&promoted, mv("P*5e")), None);
}

#[test]
fn pawn_drop_mate_and_boundaries() {
    let mate = pos("8k/9/6NG1/9/9/9/9/9/4K4 b P 1");
    assert_eq!(
        classify_foul(&mate, mv("P*1b")),
        Some(FoulReason::PawnDropMate)
    );

    let escape = pos("8k/9/9/9/9/9/9/9/4K4 b P 1");
    assert_eq!(classify_foul(&escape, mv("P*1b")), None);

    let lance_mate = pos("8k/9/6NG1/9/9/9/9/9/4K4 b L 1");
    assert_eq!(classify_foul(&lance_mate, mv("L*1b")), None);

    let push_mate = pos("8k/9/6NGP/9/9/9/9/9/4K4 b - 1");
    assert_eq!(classify_foul(&push_mate, mv("1c1b")), None);
    assert!(push_mate.try_move(mv("1c1b")).unwrap().checkmate);
}

#[test]
fn dead_piece_and_forced_promotion() {
    let p = pos("4k4/9/9/9/9/9/9/9/4K4 b PLN 1");
    assert_eq!(classify_foul(&p, mv("P*4a")), Some(FoulReason::DeadPiece));
    assert_eq!(classify_foul(&p, mv("L*4a")), Some(FoulReason::DeadPiece));
    assert_eq!(classify_foul(&p, mv("N*4b")), Some(FoulReason::DeadPiece));

    let pawn_move = pos("4k4/5P3/9/9/9/9/9/9/4K4 b - 1");
    assert_eq!(
        classify_foul(&pawn_move, mv("4b4a")),
        Some(FoulReason::DeadPiece)
    );
    assert_eq!(classify_foul(&pawn_move, mv("4b4a+")), None);

    let knight_move = pos("4k4/9/9/5N3/9/9/9/9/4K4 b - 1");
    assert_eq!(
        classify_foul(&knight_move, mv("4d3b")),
        Some(FoulReason::DeadPiece)
    );
    assert_eq!(classify_foul(&knight_move, mv("4d3b+")), None);
}

#[test]
fn promotion_rules() {
    let p = pos("4k4/9/9/9/4G4/9/9/9/4K4 b - 1");
    assert_eq!(
        classify_foul(&p, mv("5e5d+")),
        Some(FoulReason::IllegalPromotion)
    );

    let pawn = pos("4k4/9/9/9/4P4/9/9/9/4K4 b - 1");
    assert_eq!(
        classify_foul(&pawn, mv("5e5d+")),
        Some(FoulReason::IllegalPromotion)
    );

    let zone = pos("4k4/9/9/5P3/9/9/9/9/4K4 b - 1");
    assert_eq!(classify_foul(&zone, mv("4d4c+")), None);
    assert_eq!(classify_foul(&zone, mv("4d4c")), None);
}

#[test]
fn check_rules_and_pin() {
    let checked = pos("4r3k/9/9/9/9/9/8P/9/4K4 b - 1");
    assert_eq!(
        classify_foul(&checked, mv("1g1f")),
        Some(FoulReason::KingLeftInCheck)
    );
    assert_eq!(classify_foul(&checked, mv("5i4i")), None);
    assert_eq!(
        classify_foul(&checked, mv("5i5h")),
        Some(FoulReason::KingLeftInCheck)
    );

    let pinned = pos("4r3k/9/9/9/4G4/9/9/9/4K4 b - 1");
    assert_eq!(
        classify_foul(&pinned, mv("5e4d")),
        Some(FoulReason::SelfCheck)
    );
    assert_eq!(classify_foul(&pinned, mv("5e5d")), None);

    let king_step = pos("k4r3/9/9/9/9/9/9/9/4K4 b - 1");
    assert_eq!(
        classify_foul(&king_step, mv("5i4i")),
        Some(FoulReason::SelfCheck)
    );
    assert_eq!(classify_foul(&king_step, mv("5i5h")), None);
}

#[test]
fn movement_turn_and_drop_fouls() {
    let p = pos("4k4/9/9/9/4P4/9/9/4R4/K8 b - 1");
    assert_eq!(classify_foul(&p, mv("5h5c")), Some(FoulReason::IllegalMove));
    assert_eq!(classify_foul(&p, mv("5h5e")), Some(FoulReason::IllegalMove));
    assert_eq!(classify_foul(&p, mv("5h4g")), Some(FoulReason::IllegalMove));
    assert_eq!(classify_foul(&p, mv("5e5f")), Some(FoulReason::IllegalMove));
    assert_eq!(classify_foul(&p, mv("5a5b")), Some(FoulReason::WrongTurn));
    assert_eq!(classify_foul(&p, mv("1i1h")), Some(FoulReason::IllegalMove));

    let drops = pos("4k4/9/9/9/4P4/9/9/9/K8 b P 1");
    assert_eq!(
        classify_foul(&drops, mv("P*5e")),
        Some(FoulReason::DropOnOccupiedSquare)
    );
    assert_eq!(classify_foul(&drops, mv("P*4d")), None);
    let empty_hand = pos("4k4/9/9/9/4P4/9/9/9/K8 b - 1");
    assert_eq!(
        classify_foul(&empty_hand, mv("P*4d")),
        Some(FoulReason::HandViolation)
    );
}

#[test]
fn checkmate_detection() {
    let mate = pos("8k/7G1/9/6N2/9/9/9/9/K8 w - 1");
    assert!(is_checkmate(&mate));
    let not_mate = pos("8k/9/9/9/9/9/9/9/4K4 w - 1");
    assert!(!is_checkmate(&not_mate));
}
