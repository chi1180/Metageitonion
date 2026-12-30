use gtk4 as gtk;
use std::collections::HashMap;

use crate::db::game_repo::{delete_game, list_games, load_game};
use crate::db::{GameDetail, GameStatus, GameSummary};
use crate::game::{EndReason, GameResult};
use chrono::{Datelike, Duration, Local, NaiveDate};
use gtk::cairo;
use gtk::{gdk, glib, pango};
use libadwaita as adw;
use libadwaita::prelude::*;

use super::dialogs::{confirm, show_alert};
use super::history_query::matches as query_matches;
use super::search_suggest;
use super::text::{end_reason_text, result_text};
use super::window::MetageitonionWindow;

impl MetageitonionWindow {
    pub(crate) fn setup_history_ui(&self) {
        install_history_css();
        let imp = self.imp_ref();
        let store = gtk::StringList::new(&[]);
        let selection = gtk::SingleSelection::new(Some(store));
        selection.set_autoselect(false);
        selection.set_can_unselect(true);
        imp.history_list_view.set_model(Some(&selection));
        imp.history_list_view.set_single_click_activate(false);

        let factory = gtk::SignalListItemFactory::new();
        let weak_for_factory = self.downgrade();
        factory.connect_setup(move |_factory, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row.set_margin_top(6);
            row.set_margin_bottom(6);
            row.set_margin_start(10);
            row.set_margin_end(10);
            let text_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
            text_box.set_hexpand(true);
            let title = gtk::Label::new(None);
            title.set_halign(gtk::Align::Start);
            title.set_ellipsize(pango::EllipsizeMode::End);
            title.add_css_class("heading");
            let subtitle = gtk::Label::new(None);
            subtitle.set_halign(gtk::Align::Start);
            subtitle.set_ellipsize(pango::EllipsizeMode::End);
            subtitle.add_css_class("dim-label");
            text_box.append(&title);
            text_box.append(&subtitle);
            let badge = gtk::Label::new(None);
            badge.set_valign(gtk::Align::Center);
            badge.set_halign(gtk::Align::End);
            badge.add_css_class("result-badge");
            let open_button = gtk::Button::from_icon_name("document-open-symbolic");
            open_button.set_tooltip_text(Some("Open game"));
            open_button.set_valign(gtk::Align::Center);
            open_button.add_css_class("flat");
            open_button.add_css_class("history-action-button");
            {
                let item_for_click = item.clone();
                let weak = weak_for_factory.clone();
                open_button.connect_clicked(move |_| {
                    let Some(window) = weak.upgrade() else {
                        return;
                    };
                    let position = item_for_click.position();
                    if position != gtk::INVALID_LIST_POSITION {
                        window.on_history_open_clicked(position as usize);
                    }
                });
            }
            let delete_button = gtk::Button::from_icon_name("user-trash-symbolic");
            delete_button.set_tooltip_text(Some("Delete game"));
            delete_button.set_valign(gtk::Align::Center);
            delete_button.add_css_class("flat");
            delete_button.add_css_class("history-action-button");
            {
                let item_for_click = item.clone();
                let weak = weak_for_factory.clone();
                delete_button.connect_clicked(move |_| {
                    let Some(window) = weak.upgrade() else {
                        return;
                    };
                    let position = item_for_click.position();
                    if position != gtk::INVALID_LIST_POSITION {
                        window.on_history_delete_clicked(position as usize);
                    }
                });
            }
            row.append(&text_box);
            row.append(&badge);
            row.append(&open_button);
            row.append(&delete_button);
            item.set_child(Some(&row));
        });
        factory.connect_bind(|_factory, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let Some(row) = item.child().and_downcast::<gtk::Box>() else {
                return;
            };
            let text = item
                .item()
                .and_downcast::<gtk::StringObject>()
                .map(|s| s.string().to_string())
                .unwrap_or_default();
            let mut parts = text.splitn(4, '\n');
            if let Some(text_box) = row.first_child().and_downcast::<gtk::Box>() {
                if let Some(title) = text_box.first_child().and_downcast::<gtk::Label>() {
                    title.set_label(parts.next().unwrap_or(""));
                }
                if let Some(subtitle) = text_box.last_child().and_downcast::<gtk::Label>() {
                    subtitle.set_label(parts.next().unwrap_or(""));
                }
                if let Some(badge) = text_box.next_sibling().and_downcast::<gtk::Label>() {
                    let badge_text = parts.next().unwrap_or("");
                    let badge_kind = parts.next().unwrap_or("neutral");
                    for class in ["win", "lose", "draw", "neutral"] {
                        badge.remove_css_class(class);
                    }
                    if badge_text.is_empty() {
                        badge.set_visible(false);
                    } else {
                        badge.set_visible(true);
                        badge.set_label(badge_text);
                        badge.add_css_class(badge_kind);
                    }
                }
            }
        });
        imp.history_list_view.set_factory(Some(&factory));

        let sort_model =
            gtk::StringList::new(&["Newest first", "Oldest first", "Most moves", "Fewest moves"]);
        imp.history_sort_dropdown.set_model(Some(&sort_model));
        imp.history_sort_dropdown.set_selected(0);
        imp.history_summary_label
            .set_label("No games recorded yet.");
        render_history_detail_empty(&imp.history_detail_box);

        self.state_mut().history_selection = Some(selection.clone());

        {
            let weak = self.downgrade();
            imp.history_search_entry.connect_search_changed(move |_| {
                if let Some(window) = weak.upgrade() {
                    window.render_history();
                    window.update_history_search_suggestions();
                }
            });
        }

        // Autocomplete popup anchored under the search entry.
        let popover = gtk::Popover::new();
        popover.set_has_arrow(false);
        popover.set_autohide(true);
        popover.set_position(gtk::PositionType::Bottom);
        popover.add_css_class("search-suggestion-popover");
        let scrolled = gtk::ScrolledWindow::new();
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scrolled.set_propagate_natural_height(true);
        scrolled.set_max_content_height(260);
        let suggestion_list = gtk::ListBox::new();
        suggestion_list.set_selection_mode(gtk::SelectionMode::Single);
        suggestion_list.set_activate_on_single_click(true);
        suggestion_list.add_css_class("search-suggestion-list");
        scrolled.set_child(Some(&suggestion_list));
        popover.set_child(Some(&scrolled));
        popover.set_parent(&*imp.history_search_entry);
        {
            let weak = self.downgrade();
            suggestion_list.connect_row_activated(move |_list, row| {
                if let Some(window) = weak.upgrade() {
                    let index = row.index().max(0) as usize;
                    window.apply_history_suggestion(index);
                }
            });
        }
        {
            let weak = self.downgrade();
            let focus = gtk::EventControllerFocus::new();
            focus.connect_enter(move |_| {
                if let Some(window) = weak.upgrade() {
                    window.update_history_search_suggestions();
                }
            });
            imp.history_search_entry.add_controller(focus);
        }
        {
            let weak = self.downgrade();
            let key = gtk::EventControllerKey::new();
            key.set_propagation_phase(gtk::PropagationPhase::Capture);
            key.connect_key_pressed(move |_controller, keyval, _keycode, _state| {
                let Some(window) = weak.upgrade() else {
                    return glib::Propagation::Proceed;
                };
                let popup_visible = window
                    .state_ref()
                    .history_search_popover
                    .as_ref()
                    .is_some_and(|p| p.is_visible());
                if !popup_visible {
                    return glib::Propagation::Proceed;
                }
                match keyval {
                    gdk::Key::Down => {
                        window.move_history_suggestion(1);
                        glib::Propagation::Stop
                    }
                    gdk::Key::Up => {
                        window.move_history_suggestion(-1);
                        glib::Propagation::Stop
                    }
                    gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::Tab => {
                        window.apply_selected_history_suggestion();
                        glib::Propagation::Stop
                    }
                    gdk::Key::Escape => {
                        window.hide_history_search_popover();
                        glib::Propagation::Stop
                    }
                    _ => glib::Propagation::Proceed,
                }
            });
            imp.history_search_entry.add_controller(key);
        }
        {
            let weak = self.downgrade();
            imp.history_search_entry.connect_activate(move |_| {
                if let Some(window) = weak.upgrade() {
                    window.hide_history_search_popover();
                }
            });
        }
        self.state_mut().history_search_popover = Some(popover);
        self.state_mut().history_search_suggestions_box = Some(suggestion_list);
        {
            let weak = self.downgrade();
            imp.history_sort_dropdown
                .connect_selected_notify(move |row| {
                    if let Some(window) = weak.upgrade() {
                        window.state_mut().history_sort = row.selected() as u8;
                        window.render_history();
                    }
                });
        }
        {
            let weak = self.downgrade();
            selection.connect_selected_notify(move |_| {
                if let Some(window) = weak.upgrade() {
                    window.update_history_selection();
                }
            });
        }
        {
            let weak = self.downgrade();
            imp.history_see_more_button.connect_clicked(move |_| {
                if let Some(window) = weak.upgrade() {
                    window.on_history_see_more();
                }
            });
        }
        {
            let weak = self.downgrade();
            imp.history_calendar
                .set_draw_func(move |_area, cr, width, height| {
                    let (games, selected) = weak
                        .upgrade()
                        .map(|window| {
                            let st = window.state_ref();
                            (st.history_all_games.clone(), st.history_date_filter)
                        })
                        .unwrap_or_default();
                    draw_history_calendar(cr, width, height, &games, selected);
                });
        }
        {
            let weak = self.downgrade();
            let click = gtk::GestureClick::new();
            click.set_button(gdk::BUTTON_PRIMARY);
            click.connect_pressed(move |_gesture, _n, x, y| {
                let Some(window) = weak.upgrade() else {
                    return;
                };
                let area = &window.imp_ref().history_calendar;
                if let Some(date) =
                    calendar_date_at(x, y, area.width() as f64, area.height() as f64)
                {
                    window.toggle_history_date_filter(date);
                }
            });
            imp.history_calendar.add_controller(click);
        }
        {
            let weak = self.downgrade();
            adw::StyleManager::default().connect_dark_notify(move |_| {
                if let Some(window) = weak.upgrade() {
                    window.imp_ref().history_calendar.queue_draw();
                }
            });
        }
    }

    pub(crate) fn toggle_history_date_filter(&self, date: NaiveDate) {
        {
            let mut st = self.state_mut();
            if st.history_date_filter == Some(date) {
                st.history_date_filter = None;
            } else {
                st.history_date_filter = Some(date);
            }
        }
        self.render_history();
        self.imp_ref().history_calendar.queue_draw();
    }

    pub(crate) fn update_history_search_suggestions(&self) {
        let entry = self.imp_ref().history_search_entry.clone();
        if !entry.has_focus() {
            self.hide_history_search_popover();
            return;
        }
        let (Some(popover), Some(list)) = (
            self.state_ref().history_search_popover.clone(),
            self.state_ref().history_search_suggestions_box.clone(),
        ) else {
            return;
        };
        let text = entry.text().to_string();
        let cursor_chars = entry.position().max(0) as usize;
        let cursor_byte = byte_index_for_char(&text, cursor_chars);
        let (engines, dates) = {
            let st = self.state_ref();
            (
                suggestion_engines(&st.history_all_games),
                suggestion_dates(&st.history_all_games),
            )
        };
        let completion = search_suggest::complete(&text, cursor_byte, &engines, &dates);
        if completion.suggestions.is_empty() {
            self.hide_history_search_popover();
            return;
        }
        list.remove_all();
        for suggestion in &completion.suggestions {
            let row = gtk::ListBoxRow::new();
            row.add_css_class("search-suggestion-row");
            let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            let token = gtk::Label::new(Some(&suggestion.text));
            token.set_xalign(0.0);
            token.add_css_class("search-suggestion-token");
            let detail = gtk::Label::new(Some(&suggestion.detail));
            detail.set_xalign(1.0);
            detail.set_hexpand(true);
            detail.set_ellipsize(pango::EllipsizeMode::End);
            detail.add_css_class("caption");
            detail.add_css_class("dim-label");
            content.append(&token);
            content.append(&detail);
            row.set_child(Some(&content));
            list.append(&row);
        }
        list.select_row(list.row_at_index(0).as_ref());
        let width = entry.width().max(360);
        list.set_size_request(width, -1);
        popover.set_pointing_to(Some(&gdk::Rectangle::new(0, entry.height(), width, 1)));
        let suggestions = completion.suggestions.clone();
        {
            let mut st = self.state_mut();
            st.history_suggestions = suggestions;
            st.history_completion = Some(completion);
        }
        if !popover.is_visible() {
            popover.popup();
        }
    }

    pub(crate) fn hide_history_search_popover(&self) {
        let popover = self.state_ref().history_search_popover.clone();
        if let Some(popover) = popover {
            popover.popdown();
        }
        let mut st = self.state_mut();
        st.history_suggestions.clear();
        st.history_completion = None;
    }

    fn move_history_suggestion(&self, delta: i64) {
        let list = self.state_ref().history_search_suggestions_box.clone();
        let count = self.state_ref().history_suggestions.len();
        let Some(list) = list else {
            return;
        };
        if count == 0 {
            return;
        }
        let current = list
            .selected_row()
            .map(|row| row.index())
            .filter(|index| *index >= 0)
            .map(|index| index as usize);
        let next = match (current, delta.cmp(&0)) {
            (Some(current), std::cmp::Ordering::Less) => (current + count - 1) % count,
            (Some(current), std::cmp::Ordering::Greater) => (current + 1) % count,
            (Some(current), std::cmp::Ordering::Equal) => current,
            (None, std::cmp::Ordering::Less) => count - 1,
            (None, _) => 0,
        };
        list.select_row(list.row_at_index(next as i32).as_ref());
    }

    fn apply_selected_history_suggestion(&self) {
        let list = self.state_ref().history_search_suggestions_box.clone();
        let index = list
            .and_then(|list| list.selected_row())
            .map(|row| row.index().max(0) as usize)
            .unwrap_or(0);
        self.apply_history_suggestion(index);
    }

    fn apply_history_suggestion(&self, index: usize) {
        let Some(completion) = self.state_ref().history_completion.clone() else {
            return;
        };
        let Some(suggestion) = completion.suggestions.get(index).cloned() else {
            return;
        };
        let text = self.imp_ref().history_search_entry.text().to_string();
        let (new_text, cursor) = search_suggest::apply(&text, &completion, &suggestion.text);
        let entry = self.imp_ref().history_search_entry.clone();
        entry.set_text(&new_text);
        entry.set_position(cursor);
        self.render_history();
        if suggestion.text.ends_with(':') {
            self.update_history_search_suggestions();
        } else {
            self.hide_history_search_popover();
        }
    }

    fn update_history_filter_label(&self) {
        let label = match self.state_ref().history_date_filter {
            Some(date) => format!(
                "Showing games on {} — click the day again to clear",
                date.format("%Y-%m-%d")
            ),
            None => "Click a day to filter games".to_string(),
        };
        self.imp_ref().history_calendar_hint_label.set_label(&label);
    }

    pub(crate) fn refresh_history_async(&self) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let rx = db.call(|conn| list_games(conn, None));
            let Ok(result) = rx.recv().await else {
                return;
            };
            let Some(window) = weak.upgrade() else {
                return;
            };
            match result {
                Ok(games) => {
                    window.state_mut().history_all_games = games;
                    window.render_history();
                    window.update_history_overview();
                }
                Err(err) => {
                    tracing::error!("Failed to load game history: {err}");
                }
            }
        });
    }

    pub(crate) fn render_history(&self) {
        let query = self.imp_ref().history_search_entry.text().to_string();
        let (sort, previous_id, date_filter) = {
            let st = self.state_ref();
            (
                st.history_sort,
                st.history_selected.as_ref().map(|game| game.id),
                st.history_date_filter,
            )
        };
        let mut list: Vec<GameSummary> = {
            let st = self.state_ref();
            st.history_all_games
                .iter()
                .filter(|game| {
                    query_matches(game, &query) && history_matches_date(game, date_filter)
                })
                .cloned()
                .collect()
        };
        sort_history_games(&mut list, sort);
        self.update_history_filter_label();
        let lines: Vec<String> = list.iter().map(format_history_summary).collect();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let store = gtk::StringList::new(&refs);
        self.state_mut().history_visible_games = list.clone();

        let selection = self.state_ref().history_selection.clone();
        if let Some(selection) = selection {
            selection.set_model(Some(&store));
            let target = previous_id
                .and_then(|id| list.iter().position(|game| game.id == id))
                .or(if list.is_empty() { None } else { Some(0) });
            match target {
                Some(index) => selection.set_selected(index as u32),
                None => selection.set_selected(gtk::INVALID_LIST_POSITION),
            }
        }
        self.update_history_selection();
    }

    pub(crate) fn update_history_selection(&self) {
        let index = self
            .state_ref()
            .history_selection
            .as_ref()
            .map(|selection| selection.selected())
            .unwrap_or(gtk::INVALID_LIST_POSITION);
        let selected = if index == gtk::INVALID_LIST_POSITION {
            None
        } else {
            self.state_ref()
                .history_visible_games
                .get(index as usize)
                .cloned()
        };
        self.state_mut().history_selected = selected.clone();
        let imp = self.imp_ref();
        match &selected {
            Some(game) => {
                render_history_detail(&imp.history_detail_box, game);
                imp.history_see_more_button.set_sensitive(true);
            }
            None => {
                render_history_detail_empty(&imp.history_detail_box);
                imp.history_see_more_button.set_sensitive(false);
            }
        }
    }

    pub(crate) fn update_history_overview(&self) {
        let games = self.state_ref().history_all_games.clone();
        let overview = history_overview(&games);
        let imp = self.imp_ref();
        imp.history_wins_value.set_label(&overview.wins.to_string());
        imp.history_losses_value
            .set_label(&overview.losses.to_string());
        imp.history_draws_value
            .set_label(&overview.draws.to_string());
        let rate = overview
            .win_rate
            .map(|rate| format!("{rate:.1}%"))
            .unwrap_or_else(|| "—".to_string());
        imp.history_win_rate_value.set_label(&rate);
        imp.history_summary_label
            .set_label(&overview_summary(&overview));
        imp.history_calendar.queue_draw();
    }

    pub(crate) fn on_history_open_clicked(&self, index: usize) {
        let Some(id) = self
            .state_ref()
            .history_visible_games
            .get(index)
            .map(|game| game.id)
        else {
            return;
        };
        self.load_history_game(id);
    }

    pub(crate) fn on_history_delete_clicked(&self, index: usize) {
        let Some(game) = self.state_ref().history_visible_games.get(index).cloned() else {
            return;
        };
        let engine = game.engine_name.as_deref().unwrap_or("No engine");
        let active = self
            .state_ref()
            .active
            .as_ref()
            .and_then(|active| active.session.game_id)
            == Some(game.id);
        let mut body = format!(
            "Delete the game from {} against {engine}? This cannot be undone.",
            pretty_datetime(&game.started_at)
        );
        if active {
            body.push_str("\n\nThe game is currently in progress and will be stopped.");
        }
        let weak = self.downgrade();
        confirm(
            &self.parent_widget(),
            "Delete Game",
            &body,
            "Delete",
            true,
            move || {
                if let Some(window) = weak.upgrade() {
                    window.delete_history_game(game.id);
                }
            },
        );
    }

    fn delete_history_game(&self, id: i64) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let rx = db.call(move |conn| delete_game(conn, id));
            let Ok(result) = rx.recv().await else {
                return;
            };
            let Some(window) = weak.upgrade() else {
                return;
            };
            match result {
                Ok(()) => {
                    let active_matches = window
                        .state_ref()
                        .active
                        .as_ref()
                        .and_then(|active| active.session.game_id)
                        == Some(id);
                    if active_matches {
                        window.stop_active_game_abort_db();
                        window.refresh_all();
                    }
                    {
                        let mut st = window.state_mut();
                        st.history_all_games.retain(|game| game.id != id);
                        st.history_visible_games.retain(|game| game.id != id);
                        if st
                            .history_selected
                            .as_ref()
                            .is_some_and(|game| game.id == id)
                        {
                            st.history_selected = None;
                        }
                    }
                    window.render_history();
                    window.update_history_overview();
                }
                Err(err) => show_alert(
                    &window.parent_widget(),
                    "Delete Game",
                    &format!("Could not delete the game: {err}"),
                ),
            }
        });
    }

    fn on_history_see_more(&self) {
        let id = self
            .state_ref()
            .history_selected
            .as_ref()
            .map(|game| game.id);
        if let Some(id) = id {
            self.load_history_game(id);
        }
    }

    fn load_history_game(&self, id: i64) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let rx = db.call(move |conn| load_game(conn, id));
            let Ok(result) = rx.recv().await else {
                return;
            };
            let Some(window) = weak.upgrade() else {
                return;
            };
            match result {
                Ok(Some(detail)) => {
                    if window.active_game_in_progress() {
                        let weak = window.downgrade();
                        let parent = window.parent_widget();
                        super::dialogs::confirm(
                            &parent,
                            "Leave Current Game",
                            "Opening another game will abort the current game in progress. Continue?",
                            "Open Game",
                            true,
                            move || {
                                if let Some(w) = weak.upgrade() {
                                    w.open_history_detail(detail.clone());
                                }
                            },
                        );
                    } else {
                        window.open_history_detail(detail);
                    }
                }
                Ok(None) => show_alert(
                    &window.parent_widget(),
                    "Game History",
                    "The selected game was not found.",
                ),
                Err(err) => show_alert(
                    &window.parent_widget(),
                    "Database error",
                    &format!("Could not load game: {err}"),
                ),
            }
        });
    }

    fn open_history_detail(&self, detail: GameDetail) {
        if detail.summary.status == GameStatus::Finished {
            self.show_review_detail(detail, false);
            return;
        }
        let alert = adw::AlertDialog::new(
            Some("Saved Game"),
            Some("Do you want to review this game or resume it?"),
        );
        alert.add_response("cancel", "Cancel");
        alert.add_response("review", "Review");
        alert.add_response("resume", "Resume");
        alert.set_response_appearance("resume", adw::ResponseAppearance::Suggested);
        alert.set_default_response(Some("resume"));
        alert.set_close_response("cancel");
        let weak = self.downgrade();
        alert.connect_response(None, move |alert, response| {
            alert.close();
            let Some(window) = weak.upgrade() else {
                return;
            };
            if response == "review" {
                window.show_review_detail(detail.clone(), false);
            } else if response == "resume" {
                window.show_review_detail(detail.clone(), true);
            }
        });
        alert.present(Some(&self.parent_widget()));
    }

    fn show_review_detail(&self, detail: GameDetail, resume: bool) {
        self.enter_review(detail, resume);
        self.switch_to_page("game");
        self.imp_ref().left_stack.set_visible_child_name("kifu");
        self.refresh_all();
    }
}

fn sort_history_games(games: &mut [GameSummary], sort: u8) {
    match sort {
        1 => games.sort_by(|a, b| a.started_at.cmp(&b.started_at)),
        2 => games.sort_by_key(|game| std::cmp::Reverse(game.ply_count)),
        3 => games.sort_by_key(|game| game.ply_count),
        _ => games.sort_by(|a, b| b.started_at.cmp(&a.started_at)),
    }
}

fn status_text(status: GameStatus) -> &'static str {
    match status {
        GameStatus::InProgress => "In progress",
        GameStatus::Finished => "Finished",
        GameStatus::Aborted => "Aborted",
    }
}

fn side_label(color: crate::game::Color) -> &'static str {
    match color {
        crate::game::Color::Black => "Black",
        crate::game::Color::White => "White",
    }
}

fn pretty_datetime(value: &str) -> String {
    let date = value.replace('T', " ");
    date.chars().take(19).collect()
}

fn format_history_summary(game: &GameSummary) -> String {
    let date = pretty_datetime(&game.started_at);
    let engine = game.engine_name.as_deref().unwrap_or("No engine");
    let subtitle = format!(
        "{date} · Human: {} · {} moves",
        side_label(game.human_side),
        game.ply_count
    );
    let (badge, badge_class) = result_badge(game);
    format!("{engine}\n{subtitle}\n{badge}\n{badge_class}")
}

fn result_badge(game: &GameSummary) -> (&'static str, &'static str) {
    match game.status {
        GameStatus::InProgress => ("In progress", "neutral"),
        GameStatus::Aborted => ("Aborted", "neutral"),
        GameStatus::Finished => match game.result {
            Some(GameResult::Draw) => ("Draw", "draw"),
            Some(result) if result == GameResult::for_winner(game.human_side) => ("Win", "win"),
            Some(_) => ("Loss", "lose"),
            None => ("No result", "neutral"),
        },
    }
}

fn history_matches_date(game: &GameSummary, date: Option<NaiveDate>) -> bool {
    let Some(date) = date else {
        return true;
    };
    let started: String = game.started_at.chars().take(10).collect();
    started == date.format("%Y-%m-%d").to_string()
}

fn byte_index_for_char(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

fn suggestion_engines(games: &[GameSummary]) -> Vec<String> {
    let mut engines: Vec<String> = Vec::new();
    for game in games {
        let Some(name) = game.engine_name.as_deref().map(str::trim) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        if engines
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(name))
        {
            continue;
        }
        engines.push(name.to_string());
    }
    engines
}

fn suggestion_dates(games: &[GameSummary]) -> Vec<String> {
    let mut dates: Vec<String> = Vec::new();
    for game in games {
        let date: String = game.started_at.chars().take(10).collect();
        if date.len() >= 4 {
            dates.push(date[..4].to_string());
        }
        if date.len() >= 7 {
            dates.push(date[..7].to_string());
        }
        if date.len() == 10 {
            dates.push(date);
        }
    }
    dates.sort();
    dates.dedup();
    dates.reverse();
    dates
}

fn install_history_css() {
    use std::sync::OnceLock;
    static INSTALLED: OnceLock<()> = OnceLock::new();
    if INSTALLED.set(()).is_err() {
        return;
    }
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(
        r#"
        .result-badge {
            border-radius: 9999px;
            padding: 1px 9px;
            font-weight: 700;
            font-size: 0.82em;
        }
        .result-badge.win {
            color: @success_color;
            background: alpha(@success_color, 0.16);
        }
        .result-badge.lose {
            color: @error_color;
            background: alpha(@error_color, 0.16);
        }
        .result-badge.draw {
            color: @warning_color;
            background: alpha(@warning_color, 0.18);
        }
        .result-badge.neutral {
            color: @window_fg_color;
            background: alpha(@window_fg_color, 0.08);
        }
        .result-badge-lg {
            font-size: 1em;
            padding: 4px 14px;
        }
        .history-action-button {
            min-width: 32px;
            min-height: 32px;
            padding: 0;
        }
        .stat-tile {
            padding: 8px 6px;
            border-radius: 10px;
            background: alpha(@window_fg_color, 0.05);
        }
        .stat-tile.stat-win {
            background: alpha(@success_color, 0.12);
        }
        .stat-tile.stat-lose {
            background: alpha(@error_color, 0.12);
        }
        .stat-tile.stat-draw {
            background: alpha(@warning_color, 0.15);
        }
        .stat-tile.stat-rate {
            background: alpha(@accent_color, 0.12);
        }
        .stat-win-text {
            color: @success_color;
        }
        .stat-lose-text {
            color: @error_color;
        }
        .stat-draw-text {
            color: @warning_color;
        }
        .stat-rate-text {
            color: @accent_color;
        }
        popover.search-suggestion-popover {
            padding: 4px;
        }
        .search-suggestion-list {
            background: transparent;
        }
        .search-suggestion-list row.search-suggestion-row {
            padding: 6px 10px;
            border-radius: 6px;
        }
        .search-suggestion-token {
            font-weight: 700;
        }
        "#,
    );
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn format_outcome(game: &GameSummary) -> String {
    match (game.result, game.result_reason.as_ref()) {
        (Some(result), reason) => result_text(Some(result), reason),
        (None, Some(reason)) if *reason == EndReason::Aborted => "Aborted".to_string(),
        (None, Some(reason)) => format!("Aborted ({})", end_reason_text(reason)),
        (None, None) => {
            if game.status == GameStatus::InProgress {
                "In progress".to_string()
            } else {
                "No result".to_string()
            }
        }
    }
}

struct HistoryOverview {
    total: usize,
    finished: usize,
    aborted: usize,
    in_progress: usize,
    wins: usize,
    losses: usize,
    draws: usize,
    win_rate: Option<f64>,
}

fn history_overview(games: &[GameSummary]) -> HistoryOverview {
    let mut overview = HistoryOverview {
        total: games.len(),
        finished: 0,
        aborted: 0,
        in_progress: 0,
        wins: 0,
        losses: 0,
        draws: 0,
        win_rate: None,
    };
    for game in games {
        match game.status {
            GameStatus::Finished => overview.finished += 1,
            GameStatus::Aborted => overview.aborted += 1,
            GameStatus::InProgress => overview.in_progress += 1,
        }
        match game.result {
            Some(GameResult::Draw) => overview.draws += 1,
            Some(result) if result == GameResult::for_winner(game.human_side) => overview.wins += 1,
            Some(_) => overview.losses += 1,
            None => {}
        }
    }
    let decided = overview.wins + overview.losses + overview.draws;
    if decided > 0 {
        overview.win_rate = Some(overview.wins as f64 * 100.0 / decided as f64);
    }
    overview
}

fn overview_summary(overview: &HistoryOverview) -> String {
    if overview.total == 0 {
        return "No games recorded yet.".to_string();
    }
    format!(
        "{} games · {} finished · {} aborted · {} in progress",
        overview.total, overview.finished, overview.aborted, overview.in_progress
    )
}

fn clear_detail_box(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn render_history_detail_empty(container: &gtk::Box) {
    clear_detail_box(container);
    let label = gtk::Label::new(Some("Select a game to see its details."));
    label.add_css_class("dim-label");
    label.set_wrap(true);
    label.set_justify(gtk::Justification::Center);
    label.set_halign(gtk::Align::Center);
    label.set_margin_top(24);
    label.set_margin_bottom(24);
    container.append(&label);
}

fn render_history_detail(container: &gtk::Box, game: &GameSummary) {
    clear_detail_box(container);

    let hero = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let (badge_text, badge_class) = result_badge(game);
    let badge = gtk::Label::new(Some(badge_text));
    badge.add_css_class("result-badge");
    badge.add_css_class("result-badge-lg");
    badge.add_css_class(badge_class);
    badge.set_halign(gtk::Align::Start);
    hero.append(&badge);

    let title = gtk::Label::new(Some(game.engine_name.as_deref().unwrap_or("No engine")));
    title.add_css_class("title-2");
    title.set_halign(gtk::Align::Start);
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_wrap_mode(pango::WrapMode::WordChar);
    hero.append(&title);

    let subtitle = gtk::Label::new(Some(&format!(
        "{} · You play {}",
        pretty_datetime(&game.started_at),
        side_label(game.human_side)
    )));
    subtitle.add_css_class("dim-label");
    subtitle.set_halign(gtk::Align::Start);
    subtitle.set_xalign(0.0);
    hero.append(&subtitle);
    container.append(&hero);

    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    let finished = game
        .finished_at
        .as_deref()
        .map(pretty_datetime)
        .unwrap_or_else(|| "—".to_string());
    let rows = [
        ("Result", format_outcome(game)),
        ("Status", status_text(game.status).to_string()),
        ("Moves", format!("{} moves", game.ply_count)),
        ("Human side", side_label(game.human_side).to_string()),
        (
            "Engine",
            game.engine_name
                .clone()
                .unwrap_or_else(|| "No engine".to_string()),
        ),
        ("Started", pretty_datetime(&game.started_at)),
        ("Finished", finished),
        ("Game ID", format!("#{}", game.id)),
    ];
    for (label, value) in rows {
        list.append(&history_detail_row(label, &value));
    }
    container.append(&list);
}

fn history_detail_row(label: &str, value: &str) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    row.set_selectable(false);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(12);
    content.set_margin_end(12);
    let caption = gtk::Label::new(Some(label));
    caption.add_css_class("caption");
    caption.add_css_class("dim-label");
    caption.set_halign(gtk::Align::Start);
    let value_label = gtk::Label::new(Some(value));
    value_label.set_halign(gtk::Align::Start);
    value_label.set_xalign(0.0);
    value_label.set_wrap(true);
    value_label.set_wrap_mode(pango::WrapMode::WordChar);
    value_label.set_selectable(true);
    content.append(&caption);
    content.append(&value_label);
    row.set_child(Some(&content));
    row
}

fn history_date_counts(games: &[GameSummary]) -> HashMap<NaiveDate, usize> {
    let mut counts = HashMap::new();
    for game in games {
        let date_text: String = game.started_at.chars().take(10).collect();
        if let Ok(date) = NaiveDate::parse_from_str(&date_text, "%Y-%m-%d") {
            *counts.entry(date).or_insert(0) += 1;
        }
    }
    counts
}

const CALENDAR_WEEKS: i64 = 12;

fn calendar_geometry(width: f64, height: f64) -> (NaiveDate, f64, f64, f64, f64) {
    let today = Local::now().date_naive();
    let offset = today.weekday().num_days_from_monday() as i64;
    let start = today - Duration::days((CALENDAR_WEEKS - 1) * 7 + offset);
    let gap = 3.0;
    let cell = ((width - gap * (CALENDAR_WEEKS as f64 + 1.0)) / CALENDAR_WEEKS as f64)
        .min((height - gap * 8.0) / 7.0)
        .max(4.0);
    let total_w = cell * CALENDAR_WEEKS as f64 + gap * (CALENDAR_WEEKS as f64 - 1.0);
    let x0 = ((width - total_w) / 2.0).max(0.0);
    let y0 = ((height - (cell * 7.0 + gap * 6.0)) / 2.0).max(0.0);
    (start, x0, y0, cell, gap)
}

fn calendar_date_at(x: f64, y: f64, width: f64, height: f64) -> Option<NaiveDate> {
    let (start, x0, y0, cell, gap) = calendar_geometry(width, height);
    let today = Local::now().date_naive();
    for week in 0..CALENDAR_WEEKS {
        for day in 0..7 {
            let date = start + Duration::days(week * 7 + day);
            if date > today {
                continue;
            }
            let cx = x0 + week as f64 * (cell + gap);
            let cy = y0 + day as f64 * (cell + gap);
            if x >= cx && x <= cx + cell && y >= cy && y <= cy + cell {
                return Some(date);
            }
        }
    }
    None
}

fn draw_history_calendar(
    cr: &cairo::Context,
    width: i32,
    height: i32,
    games: &[GameSummary],
    selected: Option<NaiveDate>,
) {
    let counts = history_date_counts(games);
    let today = Local::now().date_naive();
    let (start, x0, y0, cell, gap) = calendar_geometry(width as f64, height as f64);
    let dark = adw::StyleManager::default().is_dark();
    let palette = if dark {
        [
            (0.28, 0.28, 0.27),
            (0.19, 0.42, 0.27),
            (0.22, 0.56, 0.34),
            (0.28, 0.70, 0.42),
            (0.40, 0.86, 0.52),
        ]
    } else {
        [
            (0.86, 0.86, 0.84),
            (0.62, 0.82, 0.64),
            (0.35, 0.68, 0.42),
            (0.20, 0.52, 0.30),
            (0.12, 0.36, 0.20),
        ]
    };
    let outline = if dark {
        (0.47, 0.68, 1.0)
    } else {
        (0.11, 0.44, 0.84)
    };

    for week in 0..CALENDAR_WEEKS {
        for day in 0..7 {
            let date = start + Duration::days(week * 7 + day);
            if date > today {
                continue;
            }
            let count = counts.get(&date).copied().unwrap_or(0);
            let (r, g, b) = match count {
                0 => palette[0],
                1 => palette[1],
                2..=3 => palette[2],
                4..=6 => palette[3],
                _ => palette[4],
            };
            cr.set_source_rgb(r, g, b);
            let x = x0 + week as f64 * (cell + gap);
            let y = y0 + day as f64 * (cell + gap);
            let radius = (cell * 0.22).min(4.0);
            rounded_rect(cr, x, y, cell, cell, radius);
            let _ = cr.fill();
            if selected == Some(date) {
                cr.set_source_rgb(outline.0, outline.1, outline.2);
                cr.set_line_width(2.0);
                rounded_rect(cr, x + 1.0, y + 1.0, cell - 2.0, cell - 2.0, radius);
                let _ = cr.stroke();
            }
        }
    }
}

fn rounded_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(
        x + r,
        y + h - r,
        r,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
    );
    cr.arc(
        x + r,
        y + r,
        r,
        std::f64::consts::PI,
        3.0 * std::f64::consts::FRAC_PI_2,
    );
    cr.close_path();
}
