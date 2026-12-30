use std::rc::Rc;
use std::time::Duration;

use crate::game::{
    Color, GameResult, HAND_ORDER, Move, Position, Square, classify_foul, in_promotion_zone,
    is_forced_promotion,
};
use crate::kifu::KifuRecord;
use crate::session::HumanMoveOutcome;
use gtk::gdk;
use gtk::gio;
use gtk::glib;
use gtk4 as gtk;
use libadwaita::prelude::*;

use super::dialogs::{choose_promotion, confirm, show_alert, show_foul, show_result};
use super::engine_manager::show_engine_manager;
use super::kifu_actions;
use super::move_list::MoveListView;
use super::preferences::show_preferences;
use super::shortcuts;
use super::window::{MetageitonionWindow, takeback_target};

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
        self.setup_history_ui();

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
                w.stop_replay();
                w.navigate_to(0);
            }
        });
        let weak = self.downgrade();
        imp.prev_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.stop_replay();
                w.navigate_step(-1);
            }
        });
        let weak = self.downgrade();
        imp.next_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.stop_replay();
                w.navigate_step(1);
            }
        });
        let weak = self.downgrade();
        imp.last_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.stop_replay();
                w.navigate_to_last();
            }
        });
        let weak = self.downgrade();
        imp.replay_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.toggle_replay();
            }
        });
        let weak = self.downgrade();
        imp.new_game_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.open_new_game();
            }
        });
        let weak = self.downgrade();
        imp.preview_home_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.back_to_history();
            }
        });
        let weak = self.downgrade();
        imp.left_panel_button.connect_toggled(move |button| {
            if let Some(w) = weak.upgrade() {
                w.on_panel_toggled(true, button.is_active());
            }
        });
        let weak = self.downgrade();
        imp.right_panel_button.connect_toggled(move |button| {
            if let Some(w) = weak.upgrade() {
                w.on_panel_toggled(false, button.is_active());
            }
        });
        let weak = self.downgrade();
        imp.left_sidebar.connect_show_sidebar_notify(move |_| {
            if let Some(w) = weak.upgrade() {
                w.on_sidebar_visibility_changed(true);
            }
        });
        let weak = self.downgrade();
        imp.right_sidebar.connect_show_sidebar_notify(move |_| {
            if let Some(w) = weak.upgrade() {
                w.on_sidebar_visibility_changed(false);
            }
        });
        let weak = self.downgrade();
        imp.takeback_button.connect_clicked(move |_| {
            if let Some(w) = weak.upgrade() {
                w.on_takeback_clicked();
            }
        });
        let weak = self.downgrade();
        imp.main_stack
            .connect_notify_local(Some("visible-child-name"), move |_, _| {
                if let Some(w) = weak.upgrade() {
                    w.on_page_changed();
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

        // Keyboard navigation: arrows step through moves, Home/End jump to the
        // first/last position, and P toggles replay in review mode. Text entries
        // keep their own key handling because focused widgets consume the key
        // event first.
        let key = gtk::EventControllerKey::new();
        let weak = self.downgrade();
        key.connect_key_pressed(move |_ctrl, keyval, _keycode, state| {
            let Some(w) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            match keyval {
                gdk::Key::Left => {
                    w.stop_replay();
                    w.navigate_step(-1);
                    glib::Propagation::Stop
                }
                gdk::Key::Right => {
                    w.stop_replay();
                    w.navigate_step(1);
                    glib::Propagation::Stop
                }
                gdk::Key::Home => {
                    w.stop_replay();
                    w.navigate_to(0);
                    glib::Propagation::Stop
                }
                gdk::Key::End => {
                    w.stop_replay();
                    w.navigate_to_last();
                    glib::Propagation::Stop
                }
                gdk::Key::p | gdk::Key::P => {
                    let modifiers = gdk::ModifierType::CONTROL_MASK
                        | gdk::ModifierType::ALT_MASK
                        | gdk::ModifierType::SUPER_MASK
                        | gdk::ModifierType::META_MASK;
                    if state.intersects(modifiers) || w.text_input_focused() {
                        return glib::Propagation::Proceed;
                    }
                    let can_replay = w
                        .state_ref()
                        .review
                        .as_ref()
                        .is_some_and(|review| !review.moves.is_empty());
                    if can_replay {
                        w.toggle_replay();
                        glib::Propagation::Stop
                    } else {
                        glib::Propagation::Proceed
                    }
                }
                _ => glib::Propagation::Proceed,
            }
        });
        self.add_controller(key);

        self.install_action("new-game", |w| w.open_new_game());
        self.install_action("import-kifu", |w| w.open_import_kifu());
        self.install_action("export-kifu", |w| w.open_export_kifu());
        self.install_action("show-game", |w| w.switch_to_page("game"));
        self.install_action("show-history", |w| w.open_history());
        self.install_action("manage-engines", |w| w.open_engine_manager());
        self.install_action("preferences", |w| w.open_preferences());
        self.install_action("toggle-left-sidebar", |w| w.toggle_sidebar(true));
        self.install_action("toggle-right-sidebar", |w| w.toggle_sidebar(false));
        self.install_action("show-kifu-tab", |w| w.show_left_tab("kifu"));
        self.install_action("show-config-tab", |w| w.show_left_tab("config"));
        self.install_action("replay-toggle", |w| {
            if !w.text_input_focused() {
                w.toggle_replay();
            }
        });
        self.install_action("takeback", |w| {
            if !w.text_input_focused() {
                w.on_takeback_clicked();
            }
        });
        self.install_action("resign", |w| {
            if !w.text_input_focused() {
                w.on_resign_clicked();
            }
        });
        self.install_action("abort", |w| {
            if !w.text_input_focused() {
                w.on_abort_clicked();
            }
        });
        self.install_action("focus-history-search", |w| w.focus_history_search());
        self.install_action("show-shortcuts", |w| w.show_shortcuts_dialog());
    }

    pub(crate) fn text_input_focused(&self) -> bool {
        let mut widget = gtk::prelude::RootExt::focus(self);
        while let Some(current) = widget {
            if current.is::<gtk::Text>()
                || current.is::<gtk::Editable>()
                || current.is::<gtk::SearchEntry>()
            {
                return true;
            }
            widget = current.parent();
        }
        false
    }

    pub(crate) fn toggle_sidebar(&self, left: bool) {
        let imp = self.imp_ref();
        let button = if left {
            &imp.left_panel_button
        } else {
            &imp.right_panel_button
        };
        button.set_active(!button.is_active());
    }

    pub(crate) fn show_left_tab(&self, name: &str) {
        if self.current_page_is_history() {
            self.switch_to_page("game");
        }
        self.imp_ref().left_stack.set_visible_child_name(name);
    }

    pub(crate) fn focus_history_search(&self) {
        self.open_history();
        self.imp_ref().history_search_entry.grab_focus();
    }

    pub(crate) fn show_shortcuts_dialog(&self) {
        let dialog = shortcuts::build_dialog();
        dialog.present(Some(&self.parent_widget()));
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
        if self.active_game_in_progress() {
            let weak = self.downgrade();
            confirm(
                &self.parent_widget(),
                "Start a New Game",
                "The current game is still in progress and will be aborted. Start a new game?",
                "New Game",
                true,
                move || {
                    if let Some(w) = weak.upgrade() {
                        w.new_game_with_current_config();
                    }
                },
            );
            return;
        }
        self.new_game_with_current_config();
    }

    pub(crate) fn active_game_in_progress(&self) -> bool {
        self.state_ref()
            .active
            .as_ref()
            .is_some_and(|active| active.session.is_active())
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
        let weak = self.downgrade();
        show_engine_manager(self, db, default_think, move || {
            if let Some(w) = weak.upgrade() {
                w.load_engines_and_refresh_async();
            }
        });
    }

    pub(crate) fn open_history(&self) {
        self.switch_to_page("history");
        self.refresh_history_async();
    }

    pub(crate) fn back_to_history(&self) {
        self.stop_replay();
        let had_review = {
            let mut st = self.state_mut();
            st.review.take().is_some()
        };
        if had_review {
            self.refresh_all();
        }
        self.switch_to_page("history");
        self.refresh_history_async();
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
        if self.active_game_in_progress() {
            let weak = self.downgrade();
            confirm(
                &self.parent_widget(),
                "Open Kifu",
                "Opening a kifu file will abort the current game. Continue?",
                "Open Kifu",
                true,
                move || {
                    if let Some(w) = weak.upgrade() {
                        w.start_import_kifu();
                    }
                },
            );
            return;
        }
        self.start_import_kifu();
    }

    fn start_import_kifu(&self) {
        let weak = self.downgrade();
        kifu_actions::import_kifu(self, move |record| {
            if let Some(w) = weak.upgrade() {
                w.enter_kifu_review(record);
            }
        });
    }

    pub(crate) fn on_move_list_activate(&self, position: usize) {
        if self.state_ref().review.is_some() || self.state_ref().active.is_some() {
            self.stop_replay();
            self.navigate_to(position + 1);
        }
    }

    pub(crate) fn on_takeback_clicked(&self) {
        let target = {
            let st = self.state_ref();
            if st.review.is_some() {
                return;
            }
            st.active.as_ref().and_then(takeback_target)
        };
        let Some(target) = target else {
            return;
        };
        let weak = self.downgrade();
        confirm(
            &self.parent_widget(),
            "Take Back",
            "Undo your last move and any moves after it? The removed moves are deleted from the saved game.",
            "Take Back",
            true,
            move || {
                if let Some(w) = weak.upgrade() {
                    w.rewind_active_to(target);
                }
            },
        );
    }

    /// When the player is viewing a past human-turn position during an active
    /// game, return that index so input can rewind the game there first.
    fn rewind_target_for_input(&self) -> Option<usize> {
        let st = self.state_ref();
        if st.review.is_some() {
            return None;
        }
        let active = st.active.as_ref()?;
        if !active.session.is_active() {
            return None;
        }
        let live = active.positions.len().saturating_sub(1);
        if active.view_index < live
            && active
                .positions
                .get(active.view_index)
                .map(|position| position.side_to_move() == active.session.human_color)
                .unwrap_or(false)
        {
            Some(active.view_index)
        } else {
            None
        }
    }

    /// Prepare for board/hand input: start a game if needed, and confirm before
    /// rewinding a past position (which deletes later moves from the saved game).
    fn with_active_input<F: Fn(&Self) + 'static>(&self, action: F) {
        if !self.ensure_active_game_for_input() {
            return;
        }
        if let Some(target) = self.rewind_target_for_input() {
            let action = Rc::new(action);
            let weak = self.downgrade();
            confirm(
                &self.parent_widget(),
                "Rewind Game",
                "Playing from a past position will remove all later moves from the saved game. Continue?",
                "Rewind and Play",
                true,
                move || {
                    if let Some(w) = weak.upgrade()
                        && w.rewind_active_to(target)
                    {
                        action(&w);
                    }
                },
            );
            return;
        }
        action(self);
    }

    /// Stops the automatic replay timer, if one is running.
    pub(crate) fn stop_replay(&self) {
        if let Some(source) = self.state_mut().replay_timer.take() {
            source.remove();
        }
    }

    /// Starts or pauses automatic replay of the game currently in review mode.
    pub(crate) fn toggle_replay(&self) {
        if self.state_ref().replay_timer.is_some() {
            self.stop_replay();
            self.refresh_controls();
            return;
        }
        let (index, max) = match &self.state_ref().review {
            Some(review) => (review.index, review.moves.len()),
            None => return,
        };
        if max == 0 {
            return;
        }
        if index >= max {
            self.navigate_to(0);
        }
        let weak = self.downgrade();
        let source = glib::timeout_add_local(Duration::from_millis(700), move || {
            let Some(window) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            window.step_replay()
        });
        self.state_mut().replay_timer = Some(source);
        self.refresh_controls();
    }

    fn step_replay(&self) -> glib::ControlFlow {
        let next = {
            let st = self.state_ref();
            let Some(review) = &st.review else {
                return glib::ControlFlow::Break;
            };
            if review.index >= review.moves.len() {
                None
            } else {
                Some(review.index + 1)
            }
        };
        let Some(next) = next else {
            self.state_mut().replay_timer = None;
            self.refresh_controls();
            return glib::ControlFlow::Break;
        };
        self.navigate_to(next);
        let finished = {
            let st = self.state_ref();
            st.review
                .as_ref()
                .map(|review| review.index >= review.moves.len())
                .unwrap_or(true)
        };
        if finished {
            self.state_mut().replay_timer = None;
            self.refresh_controls();
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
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

    pub(crate) fn navigate_step(&self, delta: i64) {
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

    pub(crate) fn navigate_to_last(&self) {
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
        if !self.active_game_in_progress() {
            return;
        }
        let weak = self.downgrade();
        confirm(
            &self.parent_widget(),
            "Abort Game",
            "Abort this game? It will be saved as aborted and can be resumed later from History.",
            "Abort",
            true,
            move || {
                if let Some(w) = weak.upgrade() {
                    w.abort_active_game();
                }
            },
        );
    }

    fn abort_active_game(&self) {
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
        self.with_active_input(move |window| window.board_click_ready(sq));
    }

    fn board_click_ready(&self, sq: Square) {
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
        self.with_active_input(move |window| window.board_drag_ready(ff, fr, tf, tr));
    }

    fn board_drag_ready(&self, ff: u8, fr: u8, tf: u8, tr: u8) {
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
        self.with_active_input(move |window| window.hand_click_ready(kind_idx));
    }

    fn hand_click_ready(&self, kind_idx: i32) {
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
            let piece_theme = self.state_ref().settings.piece_theme.clone();
            let kind = piece.kind;
            let weak = self.downgrade();
            choose_promotion(&self.parent_widget(), kind, &piece_theme, move |promote| {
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
                self.play_move_sound();
                self.persist_recent_moves();
                self.refresh_all();
                self.start_search();
            }
            HumanMoveOutcome::GameEnded { result, reason } => {
                self.play_move_sound();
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
