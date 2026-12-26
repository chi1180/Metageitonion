use metageitonion::db::engine_repo::{
    EngineProfile, delete_engine, get_engine, insert_engine, list_engines, update_engine,
};
use metageitonion::db::game_repo::{
    MoveRecord, NewGame, abort_game, append_move, create_game, finish_game, list_games, load_game,
};
use metageitonion::db::schema::open_in_memory;
use metageitonion::db::settings_repo::{AppSettings, all_settings, get_setting, set_setting};
use metageitonion::db::worker::DbHandle;
use metageitonion::db::{DbError, GameStatus};
use metageitonion::engine::{ThinkConfig, ThinkMode};
use metageitonion::game::{Color, EndReason, GameResult};

#[test]
fn engine_crud_roundtrip() {
    let conn = open_in_memory().unwrap();
    let mut profile = EngineProfile::new("TaneuraOu", "/usr/bin/taneuraou");
    profile.usi_name = Some("TaneuraOu 1.0".into());
    profile.think = ThinkConfig {
        mode: ThinkMode::Depth,
        value: 10,
    };
    profile.options.insert("USI_Hash".into(), "2048".into());
    let id = insert_engine(&conn, &profile).unwrap();
    let mut loaded = get_engine(&conn, id).unwrap().unwrap();
    assert_eq!(loaded.name, "TaneuraOu");
    assert_eq!(
        loaded.options.get("USI_Hash").map(String::as_str),
        Some("2048")
    );
    assert_eq!(loaded.think.mode, ThinkMode::Depth);
    assert_eq!(list_engines(&conn).unwrap().len(), 1);

    loaded.name = "TaneuraOu 2".into();
    update_engine(&conn, &loaded).unwrap();
    assert_eq!(get_engine(&conn, id).unwrap().unwrap().name, "TaneuraOu 2");
    delete_engine(&conn, id).unwrap();
    assert!(list_engines(&conn).unwrap().is_empty());
}

#[test]
fn game_save_load_finish_and_abort() {
    let conn = open_in_memory().unwrap();
    let engine_id = insert_engine(&conn, &EngineProfile::new("E", "/bin/true")).unwrap();
    let game_id = create_game(
        &conn,
        &NewGame {
            engine_id: Some(engine_id),
            human_side: Color::White,
            start_sfen: metageitonion::game::START_SFEN.into(),
            handicap: None,
        },
    )
    .unwrap();
    append_move(
        &conn,
        game_id,
        &MoveRecord {
            ply: 1,
            usi_move: "7g7f".into(),
            eval_cp: Some(20),
            eval_mate: None,
            depth: Some(12),
            pv: Some("7g7f 3c3d".into()),
        },
    )
    .unwrap();
    let detail = load_game(&conn, game_id).unwrap().unwrap();
    assert_eq!(detail.moves.len(), 1);
    assert_eq!(detail.moves[0].usi_move, "7g7f");
    assert_eq!(detail.summary.human_side, Color::White);
    assert_eq!(detail.summary.engine_name.as_deref(), Some("E"));

    finish_game(
        &conn,
        game_id,
        GameResult::WhiteWin,
        &EndReason::Foul(metageitonion::game::FoulReason::Nifu),
    )
    .unwrap();
    let detail = load_game(&conn, game_id).unwrap().unwrap();
    assert_eq!(detail.summary.status, GameStatus::Finished);
    assert_eq!(detail.summary.result, Some(GameResult::WhiteWin));
    assert_eq!(
        detail.summary.result_reason,
        Some(EndReason::Foul(metageitonion::game::FoulReason::Nifu))
    );

    let second = create_game(
        &conn,
        &NewGame {
            engine_id: None,
            human_side: Color::Black,
            start_sfen: metageitonion::game::START_SFEN.into(),
            handicap: None,
        },
    )
    .unwrap();
    abort_game(&conn, second, Some(&EndReason::Aborted)).unwrap();
    let games = list_games(&conn, Some("white_win")).unwrap();
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].id, game_id);
    assert_eq!(list_games(&conn, None).unwrap().len(), 2);
}

#[test]
fn settings_roundtrip_and_defaults() {
    let conn = open_in_memory().unwrap();
    assert_eq!(get_setting(&conn, "flip_board").unwrap(), None);
    set_setting(&conn, "flip_board", "true").unwrap();
    set_setting(&conn, "board_theme", "dark").unwrap();
    assert_eq!(
        get_setting(&conn, "flip_board").unwrap().as_deref(),
        Some("true")
    );
    let map = all_settings(&conn).unwrap();
    let settings = AppSettings::from_map(&map);
    assert!(settings.flip_board);
    assert_eq!(settings.board_theme, "dark");
    assert!(settings.highlight_last_move);
}

#[test]
fn db_worker_processes_requests_in_order() {
    let db = DbHandle::spawn_in_memory().unwrap();
    let engine_id = db
        .call(|conn| {
            let id = insert_engine(conn, &EngineProfile::new("Worker", "/bin/true"))?;
            Ok::<i64, DbError>(id)
        })
        .recv_blocking()
        .unwrap()
        .unwrap();
    assert!(engine_id > 0);
    let count = db
        .call(|conn| {
            let list = list_engines(conn)?;
            Ok::<usize, DbError>(list.len())
        })
        .recv_blocking()
        .unwrap()
        .unwrap();
    assert_eq!(count, 1);
}
