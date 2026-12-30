use gtk4 as gtk;
use std::sync::Arc;
use std::time::Duration;

use crate::db::EngineProfile;
use crate::engine::process::EngineError;
use crate::engine::{EngineEvent, EngineProcess, SearchInfo, ThinkMode, UsiOptionKind};
use crate::game::{Color, EndReason, GameResult, Move};
use crate::session::{EngineMoveOutcome, SessionPhase};
use gtk::glib;
use gtk::prelude::*;

use super::dialogs::{show_engine_error, show_result};
use super::text::foul_reason_text;
use super::window::{EngineRuntime, MetageitonionWindow};

impl MetageitonionWindow {
    pub(crate) fn start_engine(&self, profile: EngineProfile) {
        self.stop_engine();
        let generation = {
            let mut st = self.state_mut();
            st.engine_generation = st.engine_generation.wrapping_add(1);
            st.engine_generation
        };
        let path = std::path::PathBuf::from(&profile.path);
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let result = EngineProcess::spawn(&path);
            let _ = tx.send_blocking(result);
        });
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let Ok(result) = rx.recv().await else {
                return;
            };
            let Some(window) = weak.upgrade() else {
                return;
            };
            window.on_engine_spawned(generation, result);
        });
    }

    pub(crate) fn stop_engine(&self) {
        let runtime = {
            let mut st = self.state_mut();
            st.engine_generation = st.engine_generation.wrapping_add(1);
            let mut runtime = st.engine.take();
            if let Some(runtime) = runtime.as_mut()
                && let Some(watchdog) = runtime.watchdog.take()
            {
                watchdog.remove();
            }
            runtime
        };
        if let Some(runtime) = runtime {
            let process = runtime.process;
            std::thread::spawn(move || {
                process.terminate(Duration::from_millis(500));
            });
        }
    }

    /// ウィンドウを閉じる前にエンジンを終了させる。
    /// 終了処理（quit 送信・タイムアウト後 kill）は別スレッドで行い、UI をブロックしない。
    pub(crate) fn on_close_request(&self) -> glib::Propagation {
        self.stop_replay();
        let process = {
            let mut st = self.state_mut();
            if st.closing {
                return glib::Propagation::Proceed;
            }
            st.closing = true;
            st.engine_generation = st.engine_generation.wrapping_add(1);
            let mut runtime = st.engine.take();
            if let Some(runtime) = runtime.as_mut()
                && let Some(watchdog) = runtime.watchdog.take()
            {
                watchdog.remove();
            }
            runtime.map(|runtime| runtime.process)
        };
        let Some(process) = process else {
            return glib::Propagation::Proceed;
        };
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let (tx, rx) = async_channel::bounded::<()>(1);
            std::thread::spawn(move || {
                process.terminate(Duration::from_millis(500));
                let _ = tx.send_blocking(());
            });
            let _ = rx.recv().await;
            if let Some(window) = weak.upgrade() {
                window.destroy();
            }
        });
        glib::Propagation::Stop
    }

    fn append_log(&self, line: &str) {
        self.imp_ref().analysis_panel.append_log(line);
    }

    fn on_engine_spawned(&self, generation: u64, result: Result<EngineProcess, EngineError>) {
        if self.state_ref().engine_generation != generation {
            if let Ok(process) = result {
                let process = Arc::new(process);
                std::thread::spawn(move || {
                    process.terminate(Duration::from_millis(300));
                });
            }
            return;
        }
        match result {
            Err(err) => {
                self.engine_fail(generation, format!("Failed to start engine: {err}"));
            }
            Ok(process) => {
                let process = Arc::new(process);
                let events = process.events.clone();
                {
                    let mut st = self.state_mut();
                    st.engine = Some(EngineRuntime {
                        process: Arc::clone(&process),
                        generation,
                        ready: false,
                        waiting_bestmove: false,
                        last_info: None,
                        watchdog: None,
                    });
                }
                self.append_log("Engine started");
                process.send_usi();
                let weak = self.downgrade();
                glib::spawn_future_local(async move {
                    while let Ok(event) = events.recv().await {
                        let Some(window) = weak.upgrade() else {
                            break;
                        };
                        window.handle_engine_event(generation, event);
                    }
                });
            }
        }
    }

    fn handle_engine_event(&self, generation: u64, event: EngineEvent) {
        if self.state_ref().engine_generation != generation {
            return;
        }
        match event {
            EngineEvent::UsiOk => {
                let Some(profile) = self
                    .state_ref()
                    .active
                    .as_ref()
                    .map(|active| active.profile.clone())
                else {
                    return;
                };
                let process = self
                    .state_ref()
                    .engine
                    .as_ref()
                    .map(|runtime| Arc::clone(&runtime.process));
                let Some(process) = process else {
                    return;
                };
                for (name, value) in &profile.options {
                    let is_button = profile
                        .option_defs
                        .iter()
                        .any(|def| def.name == *name && matches!(def.kind, UsiOptionKind::Button));
                    if is_button {
                        continue;
                    }
                    process.set_option(name, Some(value));
                }
                process.isready();
                self.append_log("Received usiok; sending isready");
            }
            EngineEvent::Ready => {
                {
                    let mut st = self.state_mut();
                    if let Some(runtime) = st.engine.as_mut() {
                        runtime.ready = true;
                    }
                }
                let process = self
                    .state_ref()
                    .engine
                    .as_ref()
                    .map(|runtime| Arc::clone(&runtime.process));
                if let Some(process) = process {
                    process.usinewgame();
                }
                self.append_log("Received readyok");
                self.start_search();
            }
            EngineEvent::Info(info) => {
                self.on_engine_info(info);
            }
            EngineEvent::InfoString(text) => {
                self.append_log(&format!("info string {text}"));
            }
            EngineEvent::BestMove { mv, .. } => {
                self.on_bestmove(generation, &mv);
            }
            EngineEvent::Resign => {
                self.on_engine_resign(generation);
            }
            EngineEvent::Win => {
                self.on_engine_win(generation);
            }
            EngineEvent::Error(message) => {
                self.engine_fail(generation, format!("Engine returned an error: {message}"));
            }
            EngineEvent::Exited(code) => {
                self.engine_fail(generation, format!("Engine exited (code={code:?})"));
            }
            EngineEvent::IdName(name) => {
                self.append_log(&format!("id name {name}"));
            }
            EngineEvent::IdAuthor(author) => {
                self.append_log(&format!("id author {author}"));
            }
            EngineEvent::OptionDef(option) => {
                self.append_log(&format!("option name {}", option.name));
            }
        }
    }

    fn on_engine_info(&self, info: SearchInfo) {
        {
            let mut st = self.state_mut();
            if let Some(runtime) = st.engine.as_mut() {
                runtime.last_info = Some(info.clone());
            }
            if let Some(active) = st.active.as_mut()
                && active.session.phase == SessionPhase::EngineTurn
            {
                active.session.update_eval_from_info(&info);
            }
        }
        self.append_log(&format!(
            "info depth={:?} score={:?} pv={}",
            info.depth,
            info.score,
            info.pv.join(" ")
        ));
        self.refresh_analysis();
    }

    pub(crate) fn start_search(&self) {
        let Some((process, think, start_sfen, moves_usi)) = ({
            let mut st = self.state_mut();
            let (think, start_sfen, moves) = {
                let Some(active) = st.active.as_ref() else {
                    return;
                };
                if active.session.phase != SessionPhase::EngineTurn {
                    return;
                }
                let moves: Vec<String> = active
                    .session
                    .moves
                    .iter()
                    .map(|record| record.usi_move.clone())
                    .collect();
                (
                    active.profile.think,
                    active.session.start_sfen.clone(),
                    moves,
                )
            };
            let Some(runtime) = st.engine.as_mut() else {
                return;
            };
            if !runtime.ready || runtime.waiting_bestmove {
                return;
            }
            let process = Arc::clone(&runtime.process);
            runtime.waiting_bestmove = true;
            runtime.last_info = None;
            Some((process, think, start_sfen, moves))
        }) else {
            return;
        };
        let generation = self.state_ref().engine_generation;
        process.position(&start_sfen, &moves_usi);
        process.go(think);
        self.append_log(&format!(
            "position / {} ({} moves)",
            think.go_command(),
            moves_usi.len()
        ));
        let timeout_secs = match think.mode {
            ThinkMode::Movetime => (think.value / 1000 + 15).max(5),
            ThinkMode::Depth | ThinkMode::Nodes => 120,
        };
        let weak = self.downgrade();
        let source = glib::timeout_add_seconds_local(timeout_secs, move || {
            if let Some(window) = weak.upgrade() {
                window.on_engine_timeout(generation);
            }
            glib::ControlFlow::Break
        });
        let mut st = self.state_mut();
        if let Some(runtime) = st.engine.as_mut()
            && runtime.generation == generation
        {
            if let Some(old) = runtime.watchdog.take() {
                old.remove();
            }
            runtime.watchdog = Some(source);
            return;
        }
        drop(st);
        source.remove();
    }

    fn on_engine_timeout(&self, generation: u64) {
        let timed_out = {
            let mut st = self.state_mut();
            if st.engine_generation != generation {
                false
            } else if let Some(runtime) = st.engine.as_mut() {
                if runtime.waiting_bestmove {
                    runtime.watchdog = None;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        if timed_out {
            self.engine_fail(generation, "Engine response timed out".to_string());
        }
    }

    fn on_bestmove(&self, generation: u64, mv_text: &str) {
        let (info, waiting) = {
            let mut st = self.state_mut();
            if st.engine_generation != generation {
                return;
            }
            let Some(runtime) = st.engine.as_mut() else {
                return;
            };
            let waiting = runtime.waiting_bestmove;
            runtime.waiting_bestmove = false;
            if let Some(watchdog) = runtime.watchdog.take() {
                watchdog.remove();
            }
            (runtime.last_info.clone(), waiting)
        };
        if !waiting {
            return;
        }
        self.append_log(&format!("bestmove {mv_text}"));
        if mv_text == "resign" {
            self.on_engine_resign(generation);
            return;
        }
        if mv_text == "win" {
            self.on_engine_win(generation);
            return;
        }
        if mv_text == "none" {
            self.engine_fail(generation, "Engine did not return a move".to_string());
            return;
        }
        let Some(mv) = Move::from_usi(mv_text) else {
            self.engine_fail(
                generation,
                format!("Could not parse engine move: {mv_text}"),
            );
            return;
        };
        let outcome = {
            let mut st = self.state_mut();
            let Some(active) = st.active.as_mut() else {
                return;
            };
            if active.session.phase != SessionPhase::EngineTurn {
                return;
            }
            let outcome = active.session.engine_move(mv, info.as_ref());
            match &outcome {
                EngineMoveOutcome::Applied | EngineMoveOutcome::GameEnded { .. } => {
                    active.positions.push(active.session.position.clone());
                    active.view_index = active.positions.len() - 1;
                    active.selected_square = None;
                    active.selected_hand = None;
                }
                _ => {}
            }
            outcome
        };
        match outcome {
            EngineMoveOutcome::Applied => {
                self.play_move_sound();
                self.persist_recent_moves();
                self.refresh_all();
            }
            EngineMoveOutcome::GameEnded { result, reason } => {
                self.play_move_sound();
                let (game_id, human_color) = self
                    .state_ref()
                    .active
                    .as_ref()
                    .map(|active| (active.session.game_id, active.session.human_color))
                    .unwrap_or((None, Color::Black));
                self.persist_recent_moves();
                if let Some(game_id) = game_id {
                    self.finish_game_async(game_id, result, reason.clone());
                }
                self.gameover_and_stop(Some(result), human_color);
                self.refresh_all();
                let human_won = result == GameResult::for_winner(human_color);
                show_result(&self.parent_widget(), result, &reason, human_won);
            }
            EngineMoveOutcome::EngineFoul { reason } => {
                let (game_id, human_color) = self
                    .state_ref()
                    .active
                    .as_ref()
                    .map(|active| (active.session.game_id, active.session.human_color))
                    .unwrap_or((None, Color::Black));
                if let Some(game_id) = game_id {
                    self.abort_game_async(game_id, Some(EndReason::EngineError));
                }
                self.gameover_and_stop(None, human_color);
                self.refresh_all();
                show_engine_error(
                    &self.parent_widget(),
                    &format!("Engine played a foul move: {}", foul_reason_text(reason)),
                );
            }
            EngineMoveOutcome::NotEngineTurn => {}
        }
    }

    fn on_engine_resign(&self, generation: u64) {
        if self.state_ref().engine_generation != generation {
            return;
        }
        let Some((game_id, human_color, result, reason)) = ({
            let mut st = self.state_mut();
            let Some(active) = st.active.as_mut() else {
                return;
            };
            if active.session.phase != SessionPhase::EngineTurn {
                return;
            }
            let (result, reason) = active.session.engine_resign();
            Some((
                active.session.game_id,
                active.session.human_color,
                result,
                reason,
            ))
        }) else {
            return;
        };
        if let Some(game_id) = game_id {
            self.finish_game_async(game_id, result, reason.clone());
        }
        self.gameover_and_stop(Some(result), human_color);
        self.refresh_all();
        show_result(&self.parent_widget(), result, &reason, true);
    }

    fn on_engine_win(&self, generation: u64) {
        if self.state_ref().engine_generation != generation {
            return;
        }
        let Some((game_id, human_color, result, reason)) = ({
            let mut st = self.state_mut();
            let Some(active) = st.active.as_mut() else {
                return;
            };
            if active.session.phase != SessionPhase::EngineTurn {
                return;
            }
            let (result, reason) = active.session.engine_win();
            Some((
                active.session.game_id,
                active.session.human_color,
                result,
                reason,
            ))
        }) else {
            return;
        };
        if let Some(game_id) = game_id {
            self.finish_game_async(game_id, result, reason.clone());
        }
        self.gameover_and_stop(Some(result), human_color);
        self.refresh_all();
        show_result(&self.parent_widget(), result, &reason, false);
    }

    fn engine_fail(&self, generation: u64, detail: String) {
        if self.state_ref().engine_generation != generation {
            return;
        }
        tracing::warn!("{detail}");
        self.append_log(&format!("Error: {detail}"));
        let active_info = {
            let mut st = self.state_mut();
            match st.active.as_mut() {
                Some(active) if active.session.is_active() => {
                    active.session.abort_engine_error();
                    Some(active.session.game_id)
                }
                _ => None,
            }
        };
        let Some(game_id) = active_info else {
            self.stop_engine();
            return;
        };
        if let Some(game_id) = game_id {
            self.abort_game_async(game_id, Some(EndReason::EngineError));
        }
        self.stop_engine();
        self.refresh_all();
        show_engine_error(&self.parent_widget(), &detail);
    }
}
