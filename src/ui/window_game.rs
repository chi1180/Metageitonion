use gtk4 as gtk;
use std::sync::Arc;

use crate::db::engine_repo::get_engine;
use crate::db::game_repo::{
    NewGame, abort_game, append_move, create_game, finish_game, reopen_game, truncate_moves,
};
use crate::db::{DbError, EngineProfile, GameDetail, MoveRecord};
use crate::engine::ThinkConfig;
use crate::game::{Color, Move, Position, START_SFEN};
use crate::game::{EndReason, GameResult};
use crate::kifu::KifuRecord;
use crate::session::{GameSession, SessionPhase};
use glib::prelude::*;
use gtk::glib;

use super::dialogs::{show_alert, show_result};
use super::window::{ActiveGame, MetageitonionWindow, ReviewState};

fn replay_positions(start_sfen: &str, moves: &[MoveRecord]) -> Result<Vec<Position>, String> {
    let mut position = Position::from_sfen(start_sfen)
        .map_err(|e| format!("Could not restore the starting position: {e}"))?;
    let mut positions = vec![position.clone()];
    for record in moves {
        let mv = Move::from_usi(&record.usi_move)
            .ok_or_else(|| format!("Could not restore move: {}", record.usi_move))?;
        let outcome = position.try_move(mv).map_err(|f| {
            format!(
                "Saved move is illegal: {} ({:?})",
                record.usi_move, f.reason
            )
        })?;
        position = outcome.position;
        positions.push(position.clone());
    }
    Ok(positions)
}

impl MetageitonionWindow {
    pub(crate) fn start_new_game(
        &self,
        mut profile: EngineProfile,
        side: Color,
        think: ThinkConfig,
    ) {
        self.stop_active_game_abort_db();
        profile.think = think;
        let session = match GameSession::new(
            START_SFEN.to_string(),
            side,
            Some(profile.id),
            profile.name.clone(),
        ) {
            Ok(session) => session,
            Err(err) => {
                show_alert(
                    &self.parent_widget(),
                    "New Game",
                    &format!("Could not initialize the starting position: {err}"),
                );
                return;
            }
        };
        let positions = vec![session.position.clone()];
        let token = {
            let mut st = self.state_mut();
            st.session_token = st.session_token.wrapping_add(1);
            let token = st.session_token;
            st.review = None;
            st.active = Some(ActiveGame {
                session,
                profile: profile.clone(),
                positions,
                view_index: 0,
                selected_square: None,
                selected_hand: None,
            });
            token
        };
        self.refresh_all();
        let Some(db) = self.state_ref().db() else {
            return;
        };
        let weak = self.downgrade();
        let engine_id = profile.id;
        glib::spawn_future_local(async move {
            let rx = db.call(move |conn| {
                create_game(
                    conn,
                    &NewGame {
                        engine_id: Some(engine_id),
                        human_side: side,
                        start_sfen: START_SFEN.to_string(),
                        handicap: None,
                    },
                )
            });
            let Ok(result) = rx.recv().await else {
                return;
            };
            let Some(window) = weak.upgrade() else {
                return;
            };
            match result {
                Ok(id) => {
                    let still_same = {
                        let mut st = window.state_mut();
                        if st.session_token != token {
                            false
                        } else if let Some(active) = st.active.as_mut() {
                            active.session.game_id = Some(id);
                            true
                        } else {
                            false
                        }
                    };
                    if !still_same {
                        window.abort_game_async(id, Some(EndReason::Aborted));
                        return;
                    }
                    // The first move can be played before the DB row is created.
                    // Save any moves already made and start/stop according to the phase.
                    let snapshot = {
                        let st = window.state_ref();
                        st.active.as_ref().map(|active| {
                            (
                                active.session.moves.clone(),
                                active.session.phase,
                                active.session.result,
                                active.session.end_reason.clone(),
                            )
                        })
                    };
                    let Some((moves, phase, result, end_reason)) = snapshot else {
                        return;
                    };
                    if !moves.is_empty() {
                        let rx = db.call(move |conn| {
                            for record in &moves {
                                append_move(conn, id, record)?;
                            }
                            Ok::<(), DbError>(())
                        });
                        let _ = rx.recv().await;
                    }
                    match phase {
                        SessionPhase::HumanTurn | SessionPhase::EngineTurn => {
                            if window.state_ref().session_token == token {
                                window.start_engine(profile);
                            }
                        }
                        SessionPhase::Finished => {
                            if let (Some(result), Some(reason)) = (result, end_reason) {
                                window.finish_game_async(id, result, reason);
                            }
                        }
                        SessionPhase::Aborted => {
                            window.abort_game_async(id, end_reason.or(Some(EndReason::Aborted)));
                        }
                    }
                }
                Err(err) => {
                    if window.state_ref().session_token == token {
                        window.stop_active_game_abort_db();
                        window.refresh_all();
                        show_alert(
                            &window.parent_widget(),
                            "Database error",
                            &format!("Could not save game: {err}"),
                        );
                    }
                }
            }
        });
    }

    pub(crate) fn new_game_with_current_config(&self) {
        let Some(profile) = self.selected_profile() else {
            show_alert(
                &self.parent_widget(),
                "No engine registered",
                "To start a game, register a USI engine from \"Engine Manager\" in the menu.",
            );
            return;
        };
        let side = self.state_ref().settings.human_side;
        let think = profile.think;
        self.start_new_game(profile, side, think);
    }

    pub(crate) fn ensure_active_game_for_input(&self) -> bool {
        let (has_review, has_active) = {
            let st = self.state_ref();
            (st.review.is_some(), st.active.is_some())
        };
        if has_review {
            return false;
        }
        if has_active {
            return true;
        }
        self.new_game_with_current_config();
        self.state_ref().active.is_some()
    }

    pub(crate) fn stop_active_game_abort_db(&self) {
        self.stop_replay();
        let active = self.state_mut().active.take();
        if let Some(active) = active
            && active.session.is_active()
            && let Some(game_id) = active.session.game_id
        {
            self.abort_game_async(game_id, Some(EndReason::Aborted));
        }
        self.stop_engine();
        let mut st = self.state_mut();
        st.session_token = st.session_token.wrapping_add(1);
    }

    pub(crate) fn enter_review(&self, detail: GameDetail, resume: bool) {
        if resume {
            self.resume_game(detail);
            return;
        }
        self.stop_active_game_abort_db();
        let summary = &detail.summary;
        let moves = detail.moves.clone();
        let positions = match replay_positions(&summary.start_sfen, &moves) {
            Ok(positions) => positions,
            Err(err) => {
                show_alert(&self.parent_widget(), "Game History", &err);
                return;
            }
        };
        let date = summary.started_at.replace('T', " ");
        let date: String = date.chars().take(19).collect();
        let engine = summary
            .engine_name
            .clone()
            .unwrap_or_else(|| "No engine".to_string());
        let review = ReviewState {
            start_sfen: summary.start_sfen.clone(),
            positions,
            index: moves.len(),
            moves,
            human_color: summary.human_side,
            result: summary.result,
            end_reason: summary.result_reason.clone(),
            title: format!("{date} / {engine}"),
        };
        {
            let mut st = self.state_mut();
            st.review = Some(review);
        }
        self.refresh_all();
    }

    pub(crate) fn enter_kifu_review(&self, record: KifuRecord) {
        self.stop_active_game_abort_db();
        let moves: Vec<MoveRecord> = record
            .moves
            .iter()
            .enumerate()
            .map(|(i, mv)| MoveRecord {
                ply: i as i64 + 1,
                usi_move: mv.to_usi(),
                eval_cp: None,
                eval_mate: None,
                depth: None,
                pv: None,
            })
            .collect();
        let positions = match replay_positions(&record.start_sfen, &moves) {
            Ok(positions) => positions,
            Err(err) => {
                show_alert(&self.parent_widget(), "Open Kifu", &err);
                return;
            }
        };
        let human_color = self.state_ref().settings.human_side;
        let review = ReviewState {
            start_sfen: record.start_sfen,
            positions,
            index: moves.len(),
            moves,
            human_color,
            result: None,
            end_reason: None,
            title: "Loaded kifu".to_string(),
        };
        {
            let mut st = self.state_mut();
            st.review = Some(review);
        }
        self.refresh_all();
    }

    fn resume_game(&self, detail: GameDetail) {
        self.stop_active_game_abort_db();
        let session = match GameSession::from_saved_for_resume(&detail) {
            Ok(session) => session,
            Err(err) => {
                show_alert(&self.parent_widget(), "Resume Game", &err);
                return;
            }
        };
        let Some(engine_id) = detail.summary.engine_id else {
            show_alert(
                &self.parent_widget(),
                "Resume Game",
                "This game cannot be resumed because no engine was recorded.",
            );
            return;
        };
        let Some(db) = self.state_ref().db() else {
            return;
        };
        let game_id = detail.summary.id;
        let token = {
            let mut st = self.state_mut();
            st.session_token = st.session_token.wrapping_add(1);
            st.session_token
        };
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let rx = db.call(move |conn| {
                let profile = get_engine(conn, engine_id)?;
                reopen_game(conn, game_id)?;
                Ok(profile)
            });
            let Ok(result) = rx.recv().await else {
                return;
            };
            let Some(window) = weak.upgrade() else {
                return;
            };
            match result {
                Ok(Some(profile)) => {
                    if window.state_ref().session_token != token {
                        window.abort_game_async(game_id, Some(EndReason::Aborted));
                        return;
                    }
                    let positions = session.position_history();
                    let view_index = positions.len().saturating_sub(1);
                    {
                        let mut st = window.state_mut();
                        st.review = None;
                        st.active = Some(ActiveGame {
                            session,
                            profile: profile.clone(),
                            positions,
                            view_index,
                            selected_square: None,
                            selected_hand: None,
                        });
                    }
                    window.refresh_all();
                    window.start_engine(profile);
                }
                Ok(None) => {
                    window.abort_game_async(game_id, Some(EndReason::Aborted));
                    show_alert(
                        &window.parent_widget(),
                        "Resume Game",
                        "This game cannot be resumed because the engine it used has been deleted.",
                    );
                }
                Err(err) => {
                    window.abort_game_async(game_id, Some(EndReason::Aborted));
                    show_alert(
                        &window.parent_widget(),
                        "Database error",
                        &format!("Could not resume game: {err}"),
                    );
                }
            }
        });
    }

    pub(crate) fn confirm_resign(&self) {
        let (game_id, result, reason, human_color) = {
            let mut st = self.state_mut();
            let Some(active) = st.active.as_mut() else {
                return;
            };
            if !active.session.is_active() {
                return;
            }
            let (result, reason) = active.session.resign();
            (
                active.session.game_id,
                result,
                reason,
                active.session.human_color,
            )
        };
        if let Some(game_id) = game_id {
            self.finish_game_async(game_id, result, reason.clone());
        }
        self.gameover_and_stop(Some(result), human_color);
        self.refresh_all();
        show_result(&self.parent_widget(), result, &reason, false);
    }

    pub(crate) fn persist_recent_moves(&self) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        let Some((game_id, records)) = ({
            let st = self.state_ref();
            st.active.as_ref().and_then(|active| {
                let game_id = active.session.game_id?;
                let len = active.session.moves.len();
                let start = len.saturating_sub(2);
                Some((game_id, active.session.moves[start..].to_vec()))
            })
        }) else {
            return;
        };
        // Enqueue immediately so pending moves are written before any later
        // takeback truncation that the player triggers.
        let rx = db.call(move |conn| {
            for record in &records {
                append_move(conn, game_id, record)?;
            }
            Ok::<(), DbError>(())
        });
        glib::spawn_future_local(async move {
            if let Ok(Err(err)) = rx.recv().await {
                tracing::error!("Failed to save moves: {err}");
            }
        });
    }

    /// Rewind the active game to an earlier position so the player can retry
    /// from there. Any moves after `target_index` are removed from memory and
    /// the database, and the engine is restarted for the new line.
    pub(crate) fn rewind_active_to(&self, target_index: usize) -> bool {
        let (profile, game_id) = {
            let mut st = self.state_mut();
            if st.review.is_some() {
                return false;
            }
            let Some(active) = st.active.as_mut() else {
                return false;
            };
            if !active.session.is_active()
                || target_index + 1 >= active.positions.len()
                || target_index > active.session.moves.len()
            {
                return false;
            }
            let position = active.positions[target_index].clone();
            let phase = if position.side_to_move() == active.session.human_color {
                SessionPhase::HumanTurn
            } else {
                SessionPhase::EngineTurn
            };
            active.session.position = position;
            active.session.moves.truncate(target_index);
            active.session.last_move = active
                .session
                .moves
                .last()
                .and_then(|record| Move::from_usi(&record.usi_move));
            active.session.phase = phase;
            active.session.result = None;
            active.session.end_reason = None;
            active.positions.truncate(target_index + 1);
            active.view_index = target_index;
            active.selected_square = None;
            active.selected_hand = None;
            (active.profile.clone(), active.session.game_id)
        };
        self.stop_engine();
        if let Some(game_id) = game_id {
            self.truncate_moves_async(game_id, target_index as i64);
        }
        self.refresh_all();
        self.start_engine(profile);
        true
    }

    pub(crate) fn truncate_moves_async(&self, game_id: i64, keep_plies: i64) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        // Enqueue the delete before returning so any move played afterwards is
        // appended after the truncation on the DB worker thread.
        let rx = db.call(move |conn| truncate_moves(conn, game_id, keep_plies));
        glib::spawn_future_local(async move {
            if let Ok(Err(err)) = rx.recv().await {
                tracing::error!("Failed to truncate saved moves: {err}");
            }
        });
    }

    pub(crate) fn finish_game_async(&self, game_id: i64, result: GameResult, reason: EndReason) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        glib::spawn_future_local(async move {
            let rx = db.call(move |conn| finish_game(conn, game_id, result, &reason));
            if let Ok(Err(err)) = rx.recv().await {
                tracing::error!("Failed to save game result: {err}");
            }
        });
    }

    pub(crate) fn abort_game_async(&self, game_id: i64, reason: Option<EndReason>) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        glib::spawn_future_local(async move {
            let rx = db.call(move |conn| abort_game(conn, game_id, reason.as_ref()));
            if let Ok(Err(err)) = rx.recv().await {
                tracing::error!("Failed to save aborted game: {err}");
            }
        });
    }

    pub(crate) fn gameover_and_stop(&self, result: Option<GameResult>, human_color: Color) {
        if let Some(result) = result {
            let engine_color = human_color.opposite();
            let text = match result {
                GameResult::Draw => "draw",
                other if other == GameResult::for_winner(engine_color) => "win",
                _ => "lose",
            };
            let process = self
                .state_ref()
                .engine
                .as_ref()
                .map(|runtime| Arc::clone(&runtime.process));
            if let Some(process) = process {
                process.gameover(text);
            }
        }
        self.stop_engine();
    }
}
