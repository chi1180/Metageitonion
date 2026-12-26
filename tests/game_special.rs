use metageitonion::game::{Color, EndReason, FoulReason, Move, Position, RepetitionResult};

fn mv(text: &str) -> Move {
    Move::from_usi(text).expect("テスト用 USI は妥当")
}

#[test]
fn sennichite_draw_after_four_occurrences() {
    let mut p = Position::from_sfen("4k4/9/9/9/9/9/9/9/4K4 b - 1").unwrap();
    let cycle = ["5i4i", "5a4a", "4i5i", "4a5a"];
    for round in 0..3 {
        for (i, text) in cycle.iter().enumerate() {
            let out = p.try_move(mv(text)).unwrap();
            let is_last = round == 2 && i == 3;
            if is_last {
                assert_eq!(out.repetition, Some(RepetitionResult::Draw));
            } else {
                assert!(out.repetition.is_none(), "途中の手で千日手になった: {text}");
            }
            p = out.position;
        }
    }
    let last = p.repetition_result();
    assert_eq!(last, Some(RepetitionResult::Draw));
    assert_eq!(p.repetition_count(), 4);
}

#[test]
fn perpetual_check_loses_for_checker() {
    let mut p = Position::from_sfen("4k4/9/3R5/9/9/9/9/9/K8 b - 1").unwrap();
    let moves = [
        "6c5c", "5a4a", "5c4c", "4a5a", "4c5c", "5a4a", "5c4c", "4a5a", "4c5c", "5a4a", "5c4c",
        "4a5a", "4c5c",
    ];
    let mut final_rep = None;
    for text in moves {
        let out = p.try_move(mv(text)).expect("合法な連続王手");
        p = out.position;
        if let Some(rep) = out.repetition {
            final_rep = Some(rep);
            break;
        }
    }
    assert_eq!(
        final_rep,
        Some(RepetitionResult::PerpetualCheck {
            loser: Color::Black
        })
    );
}

#[test]
fn result_and_reason_serialization() {
    let reason = EndReason::Foul(FoulReason::PawnDropMate);
    assert_eq!(reason.as_str(), "foul:pawn_drop_mate");
    assert_eq!(EndReason::parse(&reason.as_str()), Some(reason));
    assert_eq!(EndReason::parse("resign"), Some(EndReason::Resign));
    assert_eq!(EndReason::parse("unknown"), None);
    assert_eq!(
        metageitonion::game::GameResult::parse("black_win"),
        Some(metageitonion::game::GameResult::BlackWin)
    );
}
