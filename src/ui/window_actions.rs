use crate::db::engine_repo::list_engines;
use crate::game::{
    Color, GameResult, HAND_ORDER, Move, Position, Square, classify_foul, in_promotion_zone,
    is_forced_promotion,
};
use crate::kifu::KifuRecord;
use crate::session::HumanMoveOutcome;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use gtk4 as gtk;

use super::dialogs::{choose_promotion, confirm, show_alert, show_foul, show_result};
use super::engine_manager::show_engine_manager;
use super::game_setup::show_new_game;
use super::history_view::show_history;
use super::kifu_actions;
use super::move_list::MoveListView;
use super::preferences::show_preferences;
use super::window::MetageitonionWindow;

impl MetageitonionWindow {
    pub(crate) fn setup_ui(&self) {
        let imp = self.imp_ref();
        let move_list = MoveListView::new(imp.move_list_view.get());
        let weak = self.downgrade();
        move_list.set_on_activate(move |idx| {
            if let Some(window) = weak.upgrade() {
                window.on_move_list_activate(idx);
            }
        });
        self.state_mut().move_list = Some(move_list);

        let weak = self.downgrade();
        imp.board.connect_square_clicked(move |_, file, rank| {
            if let Some(window) = weak.upgrade() {
                window.on_board_click(file, rank);
            }
        });
        let weak = self.downgrade();
        imp.board.connect_move_dragged(move |_, ff, fr, tf, tr| {
            if let Some(window) = weak.upgrade() {
                window.on_board_drag(ff, fr, tf, tr);
            }
        });
        let weak = self.downgrade();
        imp.white_hand.connect_piece_clicked(move |_, idx| {
            if let Some(window) = weak.upgrade() {
                window.on_hand_click(idx);
            }
        });
        let weak = self.downgrade();
        imp.black_hand.connect_piece_clicked(move |_, idx| {
            if let Some(window) = weak.upgrade() {
                window.on_hand_click(idx);
            }
        });

        let weak = self.downgrade();
        imp.first_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.navigate_to(0);
            }
        });
        let weak = self.downgrade();
        imp.prev_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.navigate_step(-1);
            }
        });
        let weak = self.downgrade();
        imp.next_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.navigate_step(1);
            }
        });
        let weak = self.downgrade();
        imp.last_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.navigate_to_last();
            }
        });
        let weak = self.downgrade();
        imp.flip_button.connect_toggled(move |button| {
            if let Some(w) = weak.upgrade() {
                w.on_flip_toggled(button.is_active());
            }
        });
        let weak = self.downgrade();
        imp.new_game_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.open_new_game();
            }
        });
        let weak = self.downgrade();
        imp.resign_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.on_resign_clicked();
            }
        });
        let weak = self.downgrade();
        imp.abort_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.on_abort_clicked();
            }
        });

        let weak = self.downgrade();
        self.connect_close_request(move |_| match weak.upgrade() {
            Some(w) => w.on_close_request(),
            None => glib::Propagation::Proceed,
        });

        self.install_action("new-game", |w| w.open_new_game());
        self.install_action("import-kifu", |w| w.open_import_kifu());
        self.install_action("export-kifu", |w| w.open_export_kifu());
        self.install_action("show-history", |w| w.open_history());
        self.install_action("manage-engines", |w| w.open_engine_manager());
        self.install_action("preferences", |w| w.open_preferences());
    }

    fn install_action<F: Fn(&Self) + 'static>(&self, name: &str, f: F) {
        let action = gio::SimpleAction::new(name, None);
        let weak = self.downgrade();
        action.connect_activate(move |_, _| {
            if let Some(w) = weak.upgrade() {
                f(&w);
            }
        });
        self.add_action(&action);
    }

    pub(crate) fn open_new_game(&self) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        let settings = self.state_ref().settings.clone();
        let weak = self.downgrade();
        let parent = self.parent_widget();
        glib::spawn_future_local(async move {
            let rx = db.call(|conn| list_engines(conn));
            let Ok(result) = rx.recv().await else {
                return;
            };
            let Some(window) = weak.upgrade() else {
                return;
            };
            match result {
                Ok(profiles) => {
                    let weak = window.downgrade();
                    show_new_game(&parent, profiles, settings, move |profile, side, think| {
                        if let Some(w) = weak.upgrade() {
                            w.start_new_game(profile, side, think);
                        }
                    });
                }
                Err(err) => show_alert(
                    &parent,
                    "Database error",
                    &format!("Could not load engines: {err}"),
                ),
            }
        });
    }

    pub(crate) fn open_preferences(&self) {
        let settings = self.state_ref().settings.clone();
        let weak = self.downgrade();
        let parent = self.parent_widget();
        show_preferences(&parent, settings, move |new_settings| {
            if let Some(w) = weak.upgrade() {
                w.apply_settings(new_settings);
            }
        });
    }

    pub(crate) fn open_engine_manager(&self) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        let default_think = self.state_ref().settings.think;
        show_engine_manager(self, db, default_think, || {});
    }

    pub(crate) fn open_history(&self) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        let weak = self.downgrade();
        show_history(self, db, move |detail, resume| {
            if let Some(w) = weak.upgrade() {
                w.enter_review(detail, resume);
            }
        });
    }

    pub(crate) fn open_export_kifu(&self) {
        let record = {
            let st = self.state_ref();
            if let Some(active) = &st.active {
                Some(active.session.kifu_record())
            } else {
                st.review.as_ref().map(|review| KifuRecord {
                    start_sfen: review.start_sfen.clone(),
                    moves: review
                        .moves
                        .iter()
                        .filter_map(|r| Move::from_usi(&r.usi_move))
                        .collect(),
                })
            }
        };
        let Some(record) = record else {
            show_alert(
                &self.parent_widget(),
                "Save Kifu",
                "There is no game or kifu to save.",
            );
            return;
        };
        let default_name = format!(
            "metageitonion-{}.kif",
            chrono::Local::now().format("%Y%m%d-%H%M%S")
        );
        kifu_actions::export_kifu(self, record, &default_name);
    }

    pub(crate) fn open_import_kifu(&self) {
        let weak = self.downgrade();
        kifu_actions::import_kifu(self, move |record| {
            if let Some(w) = weak.upgrade() {
                w.enter_kifu_review(record);
            }
        });
    }

    fn on_flip_toggled(&self, active: bool) {
        if self.state_ref().suppress_flip {
            return;
        }
        self.state_mut().settings.flip_board = active;
        self.save_setting("flip_board", active.to_string());
        self.refresh_board();
        self.refresh_controls();
    }

    pub(crate) fn on_move_list_activate(&self, position: usize) {
        if self.state_ref().review.is_some() {
            self.navigate_to(position + 1);
        }
    }

    pub(crate) fn navigate_to(&self, target: usize) {
        let changed = {
            let mut st = self.state_mut();
            if let Some(review) = st.review.as_mut() {
                let index = target.min(review.moves.len());
                review.index = index;
                true
            } else if let Some(active) = st.active.as_mut() {
                let max = active.positions.len().saturating_sub(1);
                active.view_index = target.min(max);
                active.selected_square = None;
                active.selected_hand = None;
                true
            } else {
                false
            }
        };
        if changed {
            self.refresh_all();
        }
    }

    fn navigate_step(&self, delta: i64) {
        let current = {
            let st = self.state_ref();
            if let Some(review) = &st.review {
                review.index as i64
            } else if let Some(active) = &st.active {
                active.view_index as i64
            } else {
                return;
            }
        };
        let target = (current + delta).max(0) as usize;
        self.navigate_to(target);
    }

    fn navigate_to_last(&self) {
        let max = {
            let st = self.state_ref();
            if let Some(review) = &st.review {
                review.moves.len()
            } else if let Some(active) = &st.active {
                active.positions.len().saturating_sub(1)
            } else {
                return;
            }
        };
        self.navigate_to(max);
    }

    pub(crate) fn on_resign_clicked(&self) {
        let can_resign = self
            .state_ref()
            .active
            .as_ref()
            .map(|a| a.session.is_active())
            .unwrap_or(false);
        if !can_resign {
            return;
        }
        let weak = self.downgrade();
        confirm(
            &self.parent_widget(),
            "Resign",
            "Resign and mark this game as a loss?",
            "Resign",
            true,
            move || {
                if let Some(w) = weak.upgrade() {
                    w.confirm_resign();
                }
            },
        );
    }

    pub(crate) fn on_abort_clicked(&self) {
        let Some(human_color) = self
            .state_ref()
            .active
            .as_ref()
            .filter(|a| a.session.is_active())
            .map(|a| a.session.human_color)
        else {
            return;
        };
        let (game_id, reason) = {
            let mut st = self.state_mut();
            let Some(active) = st.active.as_mut() else {
                return;
            };
            active.session.abort();
            (active.session.game_id, active.session.end_reason.clone())
        };
        let _ = human_color;
        if let Some(game_id) = game_id {
            self.abort_game_async(game_id, reason);
        }
        self.gameover_and_stop(None, human_color);
        self.refresh_all();
    }

    fn human_turn_live(&self) -> Option<(Color, Option<Square>, Option<usize>, Position)> {
        let st = self.state_ref();
        let active = st.active.as_ref()?;
        if st.review.is_some() {
            return None;
        }
        if !active.session.is_human_turn() {
            return None;
        }
        if active.view_index + 1 != active.positions.len() {
            return None;
        }
        Some((
            active.session.human_color,
            active.selected_square,
            active.selected_hand,
            active.session.position.clone(),
        ))
    }

    fn set_selection(&self, square: Option<Square>, hand: Option<usize>) {
        {
            let mut st = self.state_mut();
            let Some(active) = st.active.as_mut() else {
                return;
            };
            active.selected_square = square;
            active.selected_hand = hand;
        }
        self.refresh_board();
    }

    pub(crate) fn on_board_click(&self, file: u8, rank: u8) {
        let Some(sq) = Square::new(file, rank) else {
            return;
        };
        let Some((human_color, selected_square, selected_hand, pos)) = self.human_turn_live()
        else {
            return;
        };
        let own_piece = matches!(pos.piece_at(sq), Some(piece) if piece.color == human_color);
        if let Some(kind_idx) = selected_hand {
            if own_piece {
                self.set_selection(Some(sq), None);
            } else {
                self.set_selection(None, None);
                self.attempt_drop(kind_idx, sq);
            }
            return;
        }
        if let Some(from) = selected_square {
            if own_piece {
                if from == sq {
                    self.set_selection(None, None);
                } else {
                    self.set_selection(Some(sq), None);
                }
            } else {
                self.set_selection(None, None);
                self.attempt_move(from, sq);
            }
            return;
        }
        if own_piece {
            self.set_selection(Some(sq), None);
        }
    }

    pub(crate) fn on_board_drag(&self, ff: u8, fr: u8, tf: u8, tr: u8) {
        let Some((human_color, _, _, pos)) = self.human_turn_live() else {
            return;
        };
        let (Some(from), Some(to)) = (Square::new(ff, fr), Square::new(tf, tr)) else {
            return;
        };
        if from == to {
            return;
        }
        let own_piece = matches!(pos.piece_at(from), Some(piece) if piece.color == human_color);
        if !own_piece {
            return;
        }
        self.set_selection(None, None);
        self.attempt_move(from, to);
    }

    pub(crate) fn on_hand_click(&self, kind_idx: i32) {
        let Some((human_color, selected_square, selected_hand, pos)) = self.human_turn_live()
        else {
            return;
        };
        let index = kind_idx.clamp(0, 6) as usize;
        let kind = HAND_ORDER[index];
        if pos.hand_count(human_color, kind) == 0 {
            return;
        }
        let next = if selected_hand == Some(index) && selected_square.is_none() {
            None
        } else {
            Some(index)
        };
        self.set_selection(None, next);
    }

    fn attempt_drop(&self, kind_idx: usize, to: Square) {
        let Some(kind) = HAND_ORDER.get(kind_idx).copied() else {
            return;
        };
        self.apply_human_move(Move::Drop { kind, to });
    }

    fn attempt_move(&self, from: Square, to: Square) {
        let Some((human_color, _, _, pos)) = self.human_turn_live() else {
            return;
        };
        let Some(piece) = pos.piece_at(from) else {
            return;
        };
        if piece.color != human_color {
            return;
        }
        let forced = is_forced_promotion(piece.kind, piece.color, to);
        if forced {
            self.apply_human_move(Move::Normal {
                from,
                to,
                promote: true,
            });
            return;
        }
        let in_zone = in_promotion_zone(piece.color, from.rank())
            || in_promotion_zone(piece.color, to.rank());
        if piece.kind.can_promote() && in_zone {
            let probe = Move::Normal {
                from,
                to,
                promote: false,
            };
            if classify_foul(&pos, probe).is_some() {
                self.apply_human_move(probe);
                return;
            }
            let weak = self.downgrade();
            choose_promotion(&self.parent_widget(), move |promote| {
                if let Some(w) = weak.upgrade() {
                    w.apply_human_move(Move::Normal { from, to, promote });
                }
            });
            return;
        }
        self.apply_human_move(Move::Normal {
            from,
            to,
            promote: false,
        });
    }

    pub(crate) fn apply_human_move(&self, mv: Move) {
        let (outcome, human_color) = {
            let mut st = self.state_mut();
            let Some(active) = st.active.as_mut() else {
                return;
            };
            active.selected_square = None;
            active.selected_hand = None;
            let color = active.session.human_color;
            let outcome = active.session.human_move(mv);
            match &outcome {
                HumanMoveOutcome::Applied | HumanMoveOutcome::GameEnded { .. } => {
                    active.positions.push(active.session.position.clone());
                    active.view_index = active.positions.len() - 1;
                }
                _ => {}
            }
            (outcome, color)
        };
        match outcome {
            HumanMoveOutcome::Applied => {
                self.persist_recent_moves();
                self.refresh_all();
                self.start_search();
            }
            HumanMoveOutcome::GameEnded { result, reason } => {
                self.persist_recent_moves();
                let game_id = self
                    .state_ref()
                    .active
                    .as_ref()
                    .and_then(|a| a.session.game_id);
                if let Some(game_id) = game_id {
                    self.finish_game_async(game_id, result, reason.clone());
                }
                self.gameover_and_stop(Some(result), human_color);
                self.refresh_all();
                let human_won = result == GameResult::for_winner(human_color);
                show_result(&self.parent_widget(), result, &reason, human_won);
            }
            HumanMoveOutcome::Foul { reason } => {
                let (game_id, result, end_reason) = {
                    let st = self.state_ref();
                    let Some(active) = st.active.as_ref() else {
                        return;
                    };
                    (
                        active.session.game_id,
                        active.session.result,
                        active.session.end_reason.clone(),
                    )
                };
                if let (Some(game_id), Some(result), Some(end_reason)) =
                    (game_id, result, end_reason)
                {
                    self.finish_game_async(game_id, result, end_reason);
                }
                self.gameover_and_stop(result, human_color);
                self.refresh_all();
                show_foul(&self.parent_widget(), reason);
            }
            HumanMoveOutcome::NotYourTurn => {}
        }
    }
}
