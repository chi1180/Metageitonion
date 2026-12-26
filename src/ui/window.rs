use gtk4 as gtk;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use crate::db::settings_repo::{all_settings, set_setting};
use crate::db::{AppSettings, DbHandle, EngineProfile, MoveRecord};
use crate::engine::{EngineProcess, SearchInfo};
use crate::game::{Color, EndReason, GameResult, Move, Position, START_SFEN, Square};
use crate::session::{GameSession, detect_blunders, eval_points};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{CompositeTemplate, gio, glib};
use libadwaita as adw;

use super::analysis_panel::AnalysisPanel;
use super::board_widget::BoardWidget;
use super::hand_widget::HandWidget;
use super::move_list::MoveListView;
use super::text::{result_text, side_text};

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
    pub result: Option<GameResult>,
    pub end_reason: Option<EndReason>,
    pub title: String,
}

#[derive(Default)]
pub(crate) struct WindowState {
    pub db: Option<Rc<DbHandle>>,
    pub settings: AppSettings,
    pub active: Option<ActiveGame>,
    pub review: Option<ReviewState>,
    pub engine: Option<EngineRuntime>,
    pub engine_generation: u64,
    pub session_token: u64,
    pub move_list: Option<MoveListView>,
    pub suppress_flip: bool,
    pub closing: bool,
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
        pub sidebar_stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub move_list_view: TemplateChild<gtk::ListView>,
        #[template_child]
        pub analysis_panel: TemplateChild<AnalysisPanel>,
        #[template_child]
        pub flip_button: TemplateChild<gtk::ToggleButton>,
        #[template_child]
        pub new_game_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub white_hand: TemplateChild<HandWidget>,
        #[template_child]
        pub board: TemplateChild<BoardWidget>,
        #[template_child]
        pub black_hand: TemplateChild<HandWidget>,
        #[template_child]
        pub resign_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub abort_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub result_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub first_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub prev_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub nav_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub next_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub last_button: TemplateChild<gtk::Button>,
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
            }
            window.apply_settings_to_widgets();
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
        {
            let mut st = self.state_mut();
            st.suppress_flip = true;
            imp.flip_button.set_active(settings.flip_board);
            st.suppress_flip = false;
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
            flipped,
            highlight,
            moves,
            index,
        ) = {
            let st = self.state_ref();
            let position = self.displayed_position();
            let flipped = st.settings.flip_board;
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
                    let interactive = live && active.session.is_human_turn();
                    (active.selected_square, active.selected_hand, interactive)
                }
                _ => (None, None, false),
            };
            (
                position,
                selected_square,
                selected_hand,
                interactive,
                flipped,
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
        imp.board.set_position(Some(&position));
        imp.board.set_flipped(flipped);
        imp.board.set_selected(selected_square);
        imp.board.set_last_move(last_move);
        imp.board.set_interactive(interactive);

        let top_color = if flipped { Color::Black } else { Color::White };
        let bottom_color = top_color.opposite();
        let human_color = human_side(&self.state_ref());
        imp.white_hand.set_label(if top_color == human_color {
            "You"
        } else {
            "AI"
        });
        imp.white_hand.set_color(top_color);
        imp.white_hand.set_counts(*position.hand(top_color));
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
            imp.analysis_panel.show_search_info(Some(info), side);
        } else {
            imp.analysis_panel
                .show_move_record(moves.get(index.wrapping_sub(1)), Some(index as i64));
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
        let (index, max, is_active_game, phase_label, result, review_title) = {
            if let Some(review) = &st.review {
                (
                    review.index,
                    review.moves.len(),
                    false,
                    "Review mode".to_string(),
                    Some((review.result, review.end_reason.clone())),
                    Some(review.title.clone()),
                )
            } else if let Some(active) = &st.active {
                let max = active.positions.len().saturating_sub(1);
                let live = active.view_index == max;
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
                )
            } else {
                (
                    0,
                    0,
                    false,
                    "Start a new game to play.".to_string(),
                    None,
                    None,
                )
            }
        };
        let active_game = is_active_game;
        imp.resign_button.set_sensitive(active_game);
        imp.abort_button.set_sensitive(active_game);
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
        imp.status_label.set_label(&status);
        let result_text_value = match result {
            Some((Some(r), ref reason)) => result_text(Some(r), reason.as_ref()),
            Some((None, Some(ref reason))) => result_text(None, Some(reason)),
            _ => String::new(),
        };
        imp.result_label.set_label(&result_text_value);

        // 解析パネルの表示切り替え。
        let panel = imp.analysis_panel.get();
        let page = imp.sidebar_stack.page(&panel);
        page.set_visible(settings.show_analysis);
        if !settings.show_analysis {
            imp.sidebar_stack.set_visible_child_name("moves");
        }
    }
}

fn human_side(st: &WindowState) -> Color {
    st.active
        .as_ref()
        .map(|a| a.session.human_color)
        .unwrap_or(Color::Black)
}
