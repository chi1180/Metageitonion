use metageitonion::engine::{
    EngineEvent, Score, SearchInfo, ThinkConfig, ThinkMode, UsiOption, UsiOptionKind, parse_line,
};
use metageitonion::game::Color;

#[test]
fn parses_usi_handshake_and_options() {
    assert_eq!(parse_line("usiok"), Some(EngineEvent::UsiOk));
    assert_eq!(parse_line("readyok"), Some(EngineEvent::Ready));
    assert_eq!(
        parse_line("id name TaneuraOu 1.0"),
        Some(EngineEvent::IdName("TaneuraOu 1.0".into()))
    );
    assert_eq!(
        parse_line("id author some author"),
        Some(EngineEvent::IdAuthor("some author".into()))
    );
    assert_eq!(
        parse_line("info string loading eval file : eval/nn.bin"),
        Some(EngineEvent::InfoString(
            "loading eval file : eval/nn.bin".into()
        ))
    );
    let opt =
        UsiOption::parse_line("option name USI_Hash type spin default 1024 min 1 max 33554432")
            .unwrap();
    assert_eq!(
        opt,
        UsiOption {
            name: "USI_Hash".into(),
            kind: UsiOptionKind::Spin {
                default: 1024,
                min: 1,
                max: 33554432
            }
        }
    );
    assert_eq!(opt.default_value(), Some("1024".into()));

    let skill =
        UsiOption::parse_line("option name SkillLevel type spin default 20 min 0 max 20").unwrap();
    assert_eq!(
        skill,
        UsiOption {
            name: "SkillLevel".into(),
            kind: UsiOptionKind::Spin {
                default: 20,
                min: 0,
                max: 20
            }
        }
    );
    assert_eq!(skill.default_value(), Some("20".into()));

    let combo = UsiOption::parse_line(
        "option name Style type combo default Static search var Static search var Dynamic search",
    )
    .unwrap();
    assert_eq!(
        combo.kind,
        UsiOptionKind::Combo {
            default: "Static search".into(),
            vars: vec!["Static search".into(), "Dynamic search".into()],
        }
    );

    let check = UsiOption::parse_line("option name USI_Ponder type check default true").unwrap();
    assert_eq!(check.kind, UsiOptionKind::Check { default: true });
    let filename =
        UsiOption::parse_line("option name BookFile type filename default <empty>").unwrap();
    assert_eq!(
        filename.kind,
        UsiOptionKind::Filename {
            default: "<empty>".into()
        }
    );
    let button = UsiOption::parse_line("option name ClearHash type button").unwrap();
    assert_eq!(button.kind, UsiOptionKind::Button);
    assert!(UsiOption::parse_line("option name Broken type unknown").is_none());
}

#[test]
fn parses_info_lines() {
    let line = "info depth 12 seldepth 18 score cp 34 nodes 12345 nps 67890 time 182 multipv 1 pv 7g7f 3c3d 2g2f";
    let Some(EngineEvent::Info(info)) = parse_line(line) else {
        panic!("info イベントにならない");
    };
    assert_eq!(
        info,
        SearchInfo {
            depth: Some(12),
            seldepth: Some(18),
            time: Some(182),
            nodes: Some(12345),
            nps: Some(67890),
            multipv: Some(1),
            score: Some(Score::Cp(34)),
            pv: vec!["7g7f".into(), "3c3d".into(), "2g2f".into()],
        }
    );
    assert_eq!(
        Score::Cp(34).normalize_for_black(Color::White),
        Score::Cp(-34)
    );
    assert_eq!(
        Score::Mate(3).normalize_for_black(Color::White),
        Score::Mate(-3)
    );
    assert_eq!(
        Score::Cp(34).normalize_for_black(Color::Black),
        Score::Cp(34)
    );

    let Some(EngineEvent::Info(mate)) = parse_line("info score mate -2 pv 1a1b") else {
        panic!("mate info にならない");
    };
    assert_eq!(mate.score, Some(Score::Mate(-2)));
}

#[test]
fn parses_bestmove_and_ignores_unknown() {
    assert_eq!(
        parse_line("bestmove 2g2f ponder 8c8d"),
        Some(EngineEvent::BestMove {
            mv: "2g2f".into(),
            ponder: Some("8c8d".into())
        })
    );
    assert_eq!(
        parse_line("bestmove 7g7f"),
        Some(EngineEvent::BestMove {
            mv: "7g7f".into(),
            ponder: None
        })
    );
    assert_eq!(parse_line("bestmove resign"), Some(EngineEvent::Resign));
    assert_eq!(parse_line("bestmove win"), Some(EngineEvent::Win));
    assert_eq!(parse_line("some unknown output"), None);
    assert_eq!(parse_line(""), None);
}

#[test]
fn think_config_go_commands() {
    assert_eq!(
        ThinkConfig {
            mode: ThinkMode::Movetime,
            value: 3000
        }
        .go_command(),
        "go movetime 3000"
    );
    assert_eq!(
        ThinkConfig {
            mode: ThinkMode::Depth,
            value: 12
        }
        .go_command(),
        "go depth 12"
    );
    assert_eq!(ThinkMode::parse("nodes"), Some(ThinkMode::Nodes));
    assert_eq!(ThinkConfig::default().value, 3000);
}
