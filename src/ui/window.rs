use gtk4 as gtk;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use crate::db::settings_repo::{all_settings, set_setting};
use crate::db::{AppSettings, DbHandle, EngineProfile, GameSummary, MoveRecord};
use crate::engine::{EngineProcess, SearchInfo};
use crate::game::{Color, EndReason, GameResult, Move, Position, START_SFEN, Square, in_check};
use crate::session::{GameSession, detect_blunders, eval_points};
use std::time::Instant;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{CompositeTemplate, gio, glib};
use libadwaita as adw;

use super::analysis_panel::AnalysisPanel;
use super::board_widget::BoardWidget;
use super::hand_widget::HandWidget;
use super::move_list::MoveListView;
use super::text::{pv_to_notation, result_text, side_text};

/// 進行中の対局。
pub(crate) struct ActiveGame {
    pub session: GameSession,
    pub profile: EngineProfile,
    pub positions: Vec<Position>,
    pub view_index: usize,
    pub selected_square: Option<Square>,
    pub selected_hand: Option<usize>,
}

/// 実行中のエンジンプロセスと探索状態。
pub(crate) struct EngineRuntime {
    pub process: Arc<EngineProcess>,
    pub generation: u64,
    pub ready: bool,
    pub waiting_bestmove: bool,
    pub last_info: Option<SearchInfo>,
    pub watchdog: Option<glib::SourceId>,
}

/// 保存済み対局や棋譜ファイルの閲覧状態。
pub(crate) struct ReviewState {
    pub start_sfen: String,
    pub positions: Vec<Position>,
    pub moves: Vec<MoveRecord>,
    pub index: usize,
    pub human_color: Color,
    pub result: Option<GameResult>,
    pub end_reason: Option<EndReason>,
    pub title: String,
}

#[derive(Default)]
pub(crate) struct WindowState {
    pub db: Option<Rc<DbHandle>>,
    pub settings: AppSettings,
    pub profiles: Vec<EngineProfile>,
    pub config_groups: Vec<adw::PreferencesGroup>,
    pub active: Option<ActiveGame>,
    pub review: Option<ReviewState>,
    pub engine: Option<EngineRuntime>,
    pub engine_generation: u64,
    pub session_token: u64,
    pub thinking_started: Option<Instant>,
    pub thinking_timer: Option<glib::SourceId>,
    pub replay_timer: Option<glib::SourceId>,
    pub move_list: Option<MoveListView>,
    pub sound_players: Vec<gtk::MediaFile>,
    pub suppress_panel_toggle: bool,
    pub closing: bool,
    pub history_all_games: Vec<GameSummary>,
    pub history_visible_games: Vec<GameSummary>,
    pub history_sort: u8,
    pub history_date_filter: Option<chrono::NaiveDate>,
    pub history_selection: Option<gtk::SingleSelection>,
    pub history_selected: Option<GameSummary>,
    pub history_search_popover: Option<gtk::Popover>,
    pub history_search_suggestions_box: Option<gtk::ListBox>,
    pub history_suggestions: Vec<super::search_suggest::Suggestion>,
    pub history_completion: Option<super::search_suggest::Completion>,
    pub settings_loaded: bool,
}

impl WindowState {
    pub fn db(&self) -> Option<Rc<DbHandle>> {
        self.db.clone()
    }
}

pub(crate) mod imp {
    use super::*;
    use gtk::TemplateChild;
    use libadwaita::subclass::prelude::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/io/github/chihiro/Metageitonion/ui/window.ui")]
    pub struct MetageitonionWindow {
        #[template_child]
        pub main_stack: TemplateChild<adw::ViewStack>,
        #[template_child]
        pub left_stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub config_page: TemplateChild<adw::PreferencesPage>,
        #[template_child]
        pub move_list_view: TemplateChild<gtk::ListView>,
        #[template_child]
        pub analysis_panel: TemplateChild<AnalysisPanel>,
        #[template_child]
        pub left_sidebar: TemplateChild<adw::OverlaySplitView>,
        #[template_child]
        pub right_sidebar: TemplateChild<adw::OverlaySplitView>,
        #[template_child]
        pub side_left_stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub side_right_stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub left_panel_button: TemplateChild<gtk::ToggleButton>,
        #[template_child]
        pub right_panel_button: TemplateChild<gtk::ToggleButton>,
        #[template_child]
        pub preview_home_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub new_game_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub white_hand: TemplateChild<HandWidget>,
        #[template_child]
        pub board: TemplateChild<BoardWidget>,
        #[template_child]
        pub black_hand: TemplateChild<HandWidget>,
        #[template_child]
        pub takeback_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub resign_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub abort_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub thinking_spinner: TemplateChild<gtk::Spinner>,
        #[template_child]
        pub status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub result_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub first_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub prev_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub replay_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub nav_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub next_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub last_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub history_list_view: TemplateChild<gtk::ListView>,
        #[template_child]
        pub history_search_entry: TemplateChild<gtk::SearchEntry>,
        #[template_child]
        pub history_sort_dropdown: TemplateChild<gtk::DropDown>,
        #[template_child]
        pub history_calendar: TemplateChild<gtk::DrawingArea>,
        #[template_child]
        pub history_calendar_hint_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub history_summary_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub history_wins_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub history_losses_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub history_draws_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub history_win_rate_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub history_detail_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub history_see_more_button: TemplateChild<gtk::Button>,
        pub(crate) state: RefCell<WindowState>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for MetageitonionWindow {
        const NAME: &'static str = "MetageitonionWindow";
        type Type = super::MetageitonionWindow;
        type ParentType = adw::ApplicationWindow;

        fn class_init(klass: &mut Self::Class) {
            Self::bind_template(klass);
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for MetageitonionWindow {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.setup_ui();
        }
    }

    impl WidgetImpl for MetageitonionWindow {}
    impl WindowImpl for MetageitonionWindow {}
    impl ApplicationWindowImpl for MetageitonionWindow {}
    impl AdwApplicationWindowImpl for MetageitonionWindow {}
}

glib::wrapper! {
    pub struct MetageitonionWindow(ObjectSubclass<imp::MetageitonionWindow>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible,
                    gtk::Buildable, gtk::ConstraintTarget, gtk::Native,
                    gtk::Root, gtk::ShortcutManager;
}

impl Default for MetageitonionWindow {
    fn default() -> Self {
        glib::Object::new()
    }
}

impl MetageitonionWindow {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn imp_ref(&self) -> &imp::MetageitonionWindow {
        self.imp()
    }

    pub(crate) fn state_ref(&self) -> std::cell::Ref<'_, WindowState> {
        self.imp().state.borrow()
    }

    pub(crate) fn state_mut(&self) -> std::cell::RefMut<'_, WindowState> {
        self.imp().state.borrow_mut()
    }

    pub(crate) fn parent_widget(&self) -> gtk::Widget {
        self.clone().upcast()
    }

    /// DB ハンドルと設定を注入して画面を初期化する。
    pub fn init(&self, db: Rc<DbHandle>, settings: AppSettings) {
        {
            let mut st = self.state_mut();
            st.db = Some(db);
            st.settings = settings;
        }
        self.apply_settings_to_widgets();
        self.refresh_all();
        self.load_settings_async();
        self.refresh_history_async();
    }

    fn load_settings_async(&self) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let rx = db.call(|conn| all_settings(conn));
            let Ok(Ok(map)) = rx.recv().await else {
                return;
            };
            let Some(window) = weak.upgrade() else {
                return;
            };
            let settings = AppSettings::from_map(&map);
            {
                let mut st = window.state_mut();
                st.settings = settings;
                st.settings_loaded = true;
            }
            window.load_engines_and_refresh_async();
            window.apply_settings_to_widgets();
            window.rebuild_config_panel();
            window.refresh_all();
        });
    }

    pub(crate) fn apply_settings_to_widgets(&self) {
        let settings = self.state_ref().settings.clone();
        let imp = self.imp_ref();
        imp.board
            .set_themes(&settings.board_theme, &settings.piece_theme);
        imp.white_hand
            .set_themes(&settings.board_theme, &settings.piece_theme);
        imp.black_hand
            .set_themes(&settings.board_theme, &settings.piece_theme);
        self.apply_panel_visibility();
    }

    pub(crate) fn current_page_is_history(&self) -> bool {
        self.imp_ref()
            .main_stack
            .visible_child_name()
            .map(|name| name == "history")
            .unwrap_or(false)
    }

    pub(crate) fn apply_panel_visibility(&self) {
        let imp = self.imp_ref();
        let settings = self.state_ref().settings.clone();
        let history = self.current_page_is_history();
        let page = if history { "history" } else { "game" };
        if imp.side_left_stack.visible_child_name().as_deref() != Some(page) {
            imp.side_left_stack.set_visible_child_name(page);
        }
        if imp.side_right_stack.visible_child_name().as_deref() != Some(page) {
            imp.side_right_stack.set_visible_child_name(page);
        }
        let (left_open, right_open) = if history {
            (settings.history_left_panel, settings.history_right_panel)
        } else {
            (settings.game_left_panel, settings.game_right_panel)
        };
        self.state_mut().suppress_panel_toggle = true;
        imp.left_sidebar.set_show_sidebar(left_open);
        imp.right_sidebar.set_show_sidebar(right_open);
        imp.left_panel_button.set_active(left_open);
        imp.right_panel_button.set_active(right_open);
        self.state_mut().suppress_panel_toggle = false;
    }

    pub(crate) fn on_panel_toggled(&self, left: bool, active: bool) {
        if self.state_ref().suppress_panel_toggle {
            return;
        }
        if left {
            self.imp_ref().left_sidebar.set_show_sidebar(active);
        } else {
            self.imp_ref().right_sidebar.set_show_sidebar(active);
        }
    }

    /// Called when the native split view changes sidebar visibility, including
    /// from built-in gestures, so the persisted state and toggle buttons stay
    /// in sync.
    pub(crate) fn on_sidebar_visibility_changed(&self, left: bool) {
        if self.state_ref().suppress_panel_toggle {
            return;
        }
        let imp = self.imp_ref();
        let visible = if left {
            imp.left_sidebar.shows_sidebar()
        } else {
            imp.right_sidebar.shows_sidebar()
        };
        let history = self.current_page_is_history();
        let key = match (history, left) {
            (true, true) => "history_left_panel",
            (true, false) => "history_right_panel",
            (false, true) => "game_left_panel",
            (false, false) => "game_right_panel",
        };
        {
            let mut st = self.state_mut();
            match key {
                "history_left_panel" => st.settings.history_left_panel = visible,
                "history_right_panel" => st.settings.history_right_panel = visible,
                "game_left_panel" => st.settings.game_left_panel = visible,
                _ => st.settings.game_right_panel = visible,
            }
        }
        self.state_mut().suppress_panel_toggle = true;
        if left {
            imp.left_panel_button.set_active(visible);
        } else {
            imp.right_panel_button.set_active(visible);
        }
        self.state_mut().suppress_panel_toggle = false;
        self.save_setting(key, visible.to_string());
    }

    pub(crate) fn switch_to_page(&self, name: &str) {
        let imp = self.imp_ref();
        if imp.main_stack.visible_child_name().as_deref() != Some(name) {
            imp.main_stack.set_visible_child_name(name);
        }
        self.apply_panel_visibility();
    }

    pub(crate) fn on_page_changed(&self) {
        self.apply_panel_visibility();
        if self.current_page_is_history() {
            if self.state_ref().replay_timer.is_some() {
                self.stop_replay();
                self.refresh_controls();
            }
            self.refresh_history_async();
        } else {
            self.hide_history_search_popover();
        }
    }

    pub(crate) fn apply_settings(&self, new_settings: AppSettings) {
        let old = {
            let mut st = self.state_mut();
            let old = st.settings.clone();
            st.settings = new_settings.clone();
            old
        };
        self.apply_settings_to_widgets();
        self.refresh_all();
        let old_pairs: std::collections::BTreeMap<_, _> = old.pairs().into_iter().collect();
        for (key, value) in new_settings.pairs() {
            if old_pairs.get(key).map(String::as_str) != Some(value.as_str()) {
                self.save_setting(key, value);
            }
        }
    }

    pub(crate) fn save_setting(&self, key: &'static str, value: String) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        glib::spawn_future_local(async move {
            let rx = db.call(move |conn| set_setting(conn, key, &value));
            if let Ok(Err(err)) = rx.recv().await {
                tracing::error!("Failed to save setting ({key}): {err}");
            }
        });
    }

    /// 画面全体を更新する。
    pub(crate) fn refresh_all(&self) {
        self.refresh_board();
        self.refresh_move_list();
        self.refresh_analysis();
        self.refresh_controls();
    }

    pub(crate) fn displayed_position(&self) -> Position {
        let st = self.state_ref();
        if let Some(review) = &st.review
            && let Some(pos) = review.positions.get(review.index)
        {
            return pos.clone();
        }
        if let Some(active) = &st.active
            && let Some(pos) = active.positions.get(active.view_index)
        {
            return pos.clone();
        }
        Position::startpos()
    }

    fn view_moves(&self) -> (String, Vec<MoveRecord>, usize) {
        let st = self.state_ref();
        if let Some(review) = &st.review {
            return (
                review.start_sfen.clone(),
                review.moves.clone(),
                review.index,
            );
        }
        if let Some(active) = &st.active {
            return (
                active.session.start_sfen.clone(),
                active.session.moves.clone(),
                active.view_index,
            );
        }
        (START_SFEN.to_string(), Vec::new(), 0)
    }

    pub(crate) fn refresh_board(&self) {
        let imp = self.imp_ref();
        let (
            position,
            selected_square,
            selected_hand,
            interactive,
            human_color,
            highlight,
            moves,
            index,
        ) = {
            let st = self.state_ref();
            let position = self.displayed_position();
            let human_color = human_side(&st);
            let highlight = st.settings.highlight_last_move;
            let (moves, index) = if let Some(review) = &st.review {
                (review.moves.clone(), review.index)
            } else if let Some(active) = &st.active {
                (active.session.moves.clone(), active.view_index)
            } else {
                (Vec::new(), 0)
            };
            let (selected_square, selected_hand, interactive) = match &st.active {
                Some(active) if st.review.is_none() => {
                    let live = active.view_index + 1 == active.positions.len();
                    let viewing_human_turn = active.session.is_active()
                        && active
                            .positions
                            .get(active.view_index)
                            .map(|position| position.side_to_move() == active.session.human_color)
                            .unwrap_or(false);
                    let interactive =
                        (live && active.session.is_human_turn()) || (!live && viewing_human_turn);
                    (active.selected_square, active.selected_hand, interactive)
                }
                None if st.review.is_none() => (None, None, true),
                _ => (None, None, false),
            };
            (
                position,
                selected_square,
                selected_hand,
                interactive,
                human_color,
                highlight,
                moves,
                index,
            )
        };
        let last_move = if highlight && index > 0 {
            moves
                .get(index - 1)
                .and_then(|record| Move::from_usi(&record.usi_move))
        } else {
            None
        };
        // Keep the human player's side at the bottom of the board. There is no
        // manual flip toggle; opponent pieces are drawn rotated 180 degrees.
        let bottom_color = human_color;
        let top_color = bottom_color.opposite();
        imp.board.set_position(Some(&position));
        imp.board.set_white_at_bottom(bottom_color == Color::White);
        imp.board.set_selected(selected_square);
        imp.board.set_last_move(last_move);
        let check_square = if in_check(&position, position.side_to_move()) {
            position.king_square(position.side_to_move())
        } else {
            None
        };
        imp.board.set_check(check_square);
        imp.board.set_interactive(interactive);

        imp.white_hand.set_label(if top_color == human_color {
            "You"
        } else {
            "AI"
        });
        imp.white_hand.set_color(top_color);
        imp.white_hand.set_counts(*position.hand(top_color));
        imp.white_hand.set_rotated(top_color != bottom_color);
        imp.white_hand
            .set_interactive(interactive && top_color == human_color);
        imp.white_hand
            .set_selected(if selected_hand.is_some() && top_color == human_color {
                selected_hand
            } else {
                None
            });
        imp.black_hand.set_label(if bottom_color == human_color {
            "You"
        } else {
            "AI"
        });
        imp.black_hand.set_color(bottom_color);
        imp.black_hand.set_counts(*position.hand(bottom_color));
        imp.black_hand.set_rotated(false);
        imp.black_hand
            .set_interactive(interactive && bottom_color == human_color);
        imp.black_hand
            .set_selected(if selected_hand.is_some() && bottom_color == human_color {
                selected_hand
            } else {
                None
            });
    }

    fn refresh_move_list(&self) {
        let (start_sfen, moves, index) = self.view_moves();
        let start_ply = Position::from_sfen(&start_sfen)
            .map(|p| p.ply())
            .unwrap_or(1);
        if let Some(move_list) = self.state_ref().move_list.as_ref() {
            move_list.set_moves(&start_sfen, &moves, start_ply);
            move_list.select(if index > 0 { Some(index - 1) } else { None });
        }
    }

    pub(crate) fn refresh_analysis(&self) {
        let imp = self.imp_ref();
        let st = self.state_ref();
        if !st.settings.show_analysis {
            return;
        }
        let (moves, index, position) = {
            let (_, moves, index) = if let Some(review) = &st.review {
                (
                    review.start_sfen.clone(),
                    review.moves.clone(),
                    review.index,
                )
            } else if let Some(active) = &st.active {
                (
                    active.session.start_sfen.clone(),
                    active.session.moves.clone(),
                    active.view_index,
                )
            } else {
                (START_SFEN.to_string(), Vec::new(), 0)
            };
            let position = if let Some(review) = &st.review {
                review
                    .positions
                    .get(review.index)
                    .cloned()
                    .unwrap_or_else(Position::startpos)
            } else if let Some(active) = &st.active {
                active
                    .positions
                    .get(active.view_index)
                    .cloned()
                    .unwrap_or_else(Position::startpos)
            } else {
                Position::startpos()
            };
            (moves, index, position)
        };
        let side = position.side_to_move();
        imp.analysis_panel
            .set_turn_text(&format!("Turn: {}", side_text(side)));
        let live_search = {
            let engine = st.engine.as_ref();
            let active_live = st
                .active
                .as_ref()
                .map(|a| a.view_index + 1 == a.positions.len())
                .unwrap_or(false);
            if st.review.is_none()
                && active_live
                && st.settings.show_eval_during_game
                && engine.map(|e| e.waiting_bestmove).unwrap_or(false)
            {
                engine.and_then(|e| e.last_info.as_ref())
            } else {
                None
            }
        };
        if let Some(info) = live_search {
            let pv = pv_to_notation(&position, &info.pv);
            imp.analysis_panel
                .show_search_info(Some(info), side, Some(&pv));
        } else {
            let pv = moves
                .get(index.wrapping_sub(1))
                .and_then(|record| record.pv.as_deref())
                .map(|pv| {
                    let usi: Vec<String> = pv.split_whitespace().map(String::from).collect();
                    pv_to_notation(&position, &usi)
                });
            imp.analysis_panel
                .show_move_record(moves.get(index.wrapping_sub(1)), pv.as_deref());
        }
        let points = eval_points(&moves);
        let blunders = detect_blunders(&moves, 150);
        let current_ply = if index > 0 {
            moves.get(index - 1).map(|r| r.ply)
        } else {
            None
        };
        imp.analysis_panel
            .set_graph_data(&points, &blunders, current_ply);
    }

    pub(crate) fn refresh_controls(&self) {
        let imp = self.imp_ref();
        let st = self.state_ref();
        let settings = st.settings.clone();
        let (index, max, is_active_game, phase_label, result, review_title, engine_thinking) = {
            if let Some(review) = &st.review {
                (
                    review.index,
                    review.moves.len(),
                    false,
                    "Review mode".to_string(),
                    Some((review.result, review.end_reason.clone())),
                    Some(review.title.clone()),
                    false,
                )
            } else if let Some(active) = &st.active {
                let max = active.positions.len().saturating_sub(1);
                let live = active.view_index == max;
                let thinking =
                    active.session.is_active() && live && !active.session.is_human_turn();
                let label = if active.session.is_active() {
                    if live {
                        if active.session.is_human_turn() {
                            format!("Your turn ({})", side_text(active.session.human_color))
                        } else {
                            format!(
                                "Engine is thinking ({})",
                                side_text(active.session.engine_color())
                            )
                        }
                    } else {
                        "Viewing past position".to_string()
                    }
                } else if active.session.phase == crate::session::SessionPhase::Aborted {
                    "Game aborted".to_string()
                } else {
                    "Game over".to_string()
                };
                (
                    active.view_index,
                    max,
                    active.session.is_active(),
                    label,
                    Some((active.session.result, active.session.end_reason.clone())),
                    None,
                    thinking,
                )
            } else {
                (
                    0,
                    0,
                    false,
                    "Click a piece on the board to start a game.".to_string(),
                    None,
                    None,
                    false,
                )
            }
        };
        let active_game = is_active_game;
        let review_active = st.review.is_some();
        let can_takeback = !review_active
            && st.active.as_ref().is_some_and(|active| {
                active.session.is_active() && takeback_target(active).is_some()
            });
        drop(st);
        imp.takeback_button.set_sensitive(can_takeback);
        imp.resign_button.set_sensitive(active_game);
        imp.abort_button.set_sensitive(active_game);
        imp.takeback_button.set_visible(!review_active);
        imp.resign_button.set_visible(!review_active);
        imp.abort_button.set_visible(!review_active);
        imp.preview_home_button.set_visible(review_active);
        let replaying = self.state_ref().replay_timer.is_some();
        imp.replay_button.set_visible(review_active && max > 0);
        imp.replay_button.set_sensitive(review_active && max > 0);
        imp.replay_button.set_icon_name(if replaying {
            "media-playback-pause-symbolic"
        } else {
            "media-playback-start-symbolic"
        });
        imp.replay_button.set_tooltip_text(Some(if replaying {
            "Pause replay"
        } else {
            "Replay moves"
        }));
        imp.first_button.set_sensitive(index > 0);
        imp.prev_button.set_sensitive(index > 0);
        imp.next_button.set_sensitive(index < max);
        imp.last_button.set_sensitive(index < max);
        let nav = if review_title.is_some() {
            format!("Review {index}/{max}")
        } else {
            format!("{index}/{max}")
        };
        imp.nav_label.set_label(&nav);
        let status = match &review_title {
            Some(title) => format!("{phase_label}: {title}"),
            None => phase_label,
        };
        imp.thinking_spinner.set_visible(engine_thinking);
        imp.thinking_spinner.set_spinning(engine_thinking);
        if engine_thinking {
            let started = {
                let mut st = self.state_mut();
                *st.thinking_started.get_or_insert_with(Instant::now)
            };
            let elapsed = started.elapsed().as_secs();
            imp.status_label
                .set_label(&format!("{status} — {elapsed}s"));
            let need_timer = self.state_ref().thinking_timer.is_none();
            if need_timer {
                let weak = self.downgrade();
                let source = glib::timeout_add_seconds_local(1, move || {
                    let Some(window) = weak.upgrade() else {
                        return glib::ControlFlow::Break;
                    };
                    window.tick_thinking_status()
                });
                self.state_mut().thinking_timer = Some(source);
            }
        } else {
            {
                let mut st = self.state_mut();
                st.thinking_started = None;
                if let Some(source) = st.thinking_timer.take() {
                    source.remove();
                }
            }
            imp.status_label.set_label(&status);
        }
        let result_text_value = match result {
            Some((Some(r), ref reason)) => result_text(Some(r), reason.as_ref()),
            Some((None, Some(ref reason))) => result_text(None, Some(reason)),
            _ => String::new(),
        };
        imp.result_label.set_label(&result_text_value);

        let analysis = imp.analysis_panel.get();
        analysis.set_visible(settings.show_analysis);
        self.apply_panel_visibility();
    }

    fn tick_thinking_status(&self) -> glib::ControlFlow {
        let label = {
            let st = self.state_ref();
            if st.review.is_some() {
                None
            } else {
                st.active.as_ref().and_then(|active| {
                    let live = active.view_index + 1 == active.positions.len();
                    if active.session.is_active() && live && !active.session.is_human_turn() {
                        let elapsed = st
                            .thinking_started
                            .map(|started| started.elapsed().as_secs())
                            .unwrap_or(0);
                        Some(format!(
                            "Engine is thinking ({}) — {}s",
                            side_text(active.session.engine_color()),
                            elapsed
                        ))
                    } else {
                        None
                    }
                })
            }
        };
        if let Some(label) = label {
            self.imp_ref().status_label.set_label(&label);
            glib::ControlFlow::Continue
        } else {
            self.state_mut().thinking_timer = None;
            glib::ControlFlow::Break
        }
    }
}

fn human_side(st: &WindowState) -> Color {
    if let Some(review) = &st.review {
        return review.human_color;
    }
    st.active
        .as_ref()
        .map(|a| a.session.human_color)
        .unwrap_or(st.settings.human_side)
}

/// Position index where the human can retry: the most recent human-turn
/// position strictly before the live end of an active game.
pub(crate) fn takeback_target(active: &ActiveGame) -> Option<usize> {
    let live = active.positions.len().checked_sub(1)?;
    (0..live)
        .rev()
        .find(|&index| active.positions[index].side_to_move() == active.session.human_color)
}
