use gtk4 as gtk;
use std::cell::RefCell;
use std::rc::Rc;

use crate::db::game_repo::{list_games, load_game};
use crate::db::{DbHandle, GameDetail, GameStatus, GameSummary};
use libadwaita as adw;
use libadwaita::prelude::*;

use super::dialogs::show_alert;
use super::text::result_text;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortOrder {
    Newest,
    Oldest,
    MostMoves,
    FewestMoves,
}

pub fn show_history<F: Fn(GameDetail, bool) + 'static>(
    parent: &impl IsA<gtk::Window>,
    db: Rc<DbHandle>,
    on_open: F,
) {
    let dialog = adw::Dialog::new();
    dialog.set_title("対局履歴");
    dialog.set_content_width(760);
    dialog.set_content_height(620);
    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_show_start_title_buttons(false);
    header.set_show_end_title_buttons(false);
    let title = gtk::Label::new(Some("対局履歴"));
    title.add_css_class("title");
    header.set_title_widget(Some(&title));
    let close_button = gtk::Button::with_label("閉じる");
    header.pack_start(&close_button);
    let dialog_for_close = dialog.clone();
    close_button.connect_clicked(move |_| {
        dialog_for_close.close();
    });
    toolbar.add_top_bar(&header);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(12);
    content.set_margin_end(12);
    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let search_entry = gtk::SearchEntry::new();
    search_entry.set_hexpand(true);
    search_entry.set_placeholder_text(Some("エンジン名・結果・日付で検索"));
    let sort_dropdown =
        gtk::DropDown::from_strings(&["新しい順", "古い順", "手数が多い順", "手数が少ない順"]);
    controls.append(&search_entry);
    controls.append(&sort_dropdown);
    content.append(&controls);

    let list_view = gtk::ListView::new(None::<gtk::SelectionModel>, None::<gtk::ListItemFactory>);
    list_view.set_single_click_activate(true);
    list_view.set_vexpand(true);
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&list_view));
    content.append(&scrolled);
    toolbar.set_content(Some(&content));
    dialog.set_child(Some(&toolbar));

    let store = gtk::StringList::new(&[]);
    let selection = gtk::SingleSelection::new(Some(store));
    selection.set_autoselect(false);
    selection.set_can_unselect(true);
    list_view.set_model(Some(&selection));

    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_factory, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
        row.set_margin_top(6);
        row.set_margin_bottom(6);
        row.set_margin_start(10);
        row.set_margin_end(10);
        let title = gtk::Label::new(None);
        title.set_halign(gtk::Align::Start);
        title.add_css_class("heading");
        let subtitle = gtk::Label::new(None);
        subtitle.set_halign(gtk::Align::Start);
        subtitle.add_css_class("dim-label");
        row.append(&title);
        row.append(&subtitle);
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
        let mut parts = text.splitn(2, '\n');
        if let Some(title) = row.first_child().and_downcast::<gtk::Label>() {
            title.set_label(parts.next().unwrap_or(""));
        }
        if let Some(subtitle) = row.last_child().and_downcast::<gtk::Label>() {
            subtitle.set_label(parts.next().unwrap_or(""));
        }
    });
    list_view.set_factory(Some(&factory));

    let all_games: Rc<RefCell<Vec<GameSummary>>> = Rc::new(RefCell::new(Vec::new()));
    let visible_games: Rc<RefCell<Vec<GameSummary>>> = Rc::new(RefCell::new(Vec::new()));
    let sort_order = Rc::new(RefCell::new(SortOrder::Newest));
    let selection_rc = Rc::new(RefCell::new(selection));
    let parent_widget: gtk::Widget = parent.as_ref().clone().upcast();
    let on_open = Rc::new(on_open);
    let dialog_rc = Rc::new(dialog.clone());

    let rebuild: Rc<dyn Fn()> = {
        let all_games = Rc::clone(&all_games);
        let visible_games = Rc::clone(&visible_games);
        let sort_order = Rc::clone(&sort_order);
        let selection_rc = Rc::clone(&selection_rc);
        let search_entry = search_entry.clone();
        Rc::new(move || {
            let query = search_entry.text().to_lowercase();
            let order = *sort_order.borrow();
            let mut list: Vec<GameSummary> = all_games
                .borrow()
                .iter()
                .filter(|game| matches_query(game, &query))
                .cloned()
                .collect();
            sort_games(&mut list, order);
            let lines: Vec<String> = list.iter().map(format_summary).collect();
            let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
            let store = gtk::StringList::new(&refs);
            selection_rc.borrow().set_model(Some(&store));
            *visible_games.borrow_mut() = list;
        })
    };

    {
        let rebuild = Rc::clone(&rebuild);
        search_entry.connect_search_changed(move |_| rebuild());
    }
    {
        let rebuild = Rc::clone(&rebuild);
        let sort_order = Rc::clone(&sort_order);
        sort_dropdown.connect_selected_notify(move |dropdown| {
            *sort_order.borrow_mut() = match dropdown.selected() {
                1 => SortOrder::Oldest,
                2 => SortOrder::MostMoves,
                3 => SortOrder::FewestMoves,
                _ => SortOrder::Newest,
            };
            rebuild();
        });
    }
    {
        let db = Rc::clone(&db);
        let parent_widget = parent_widget.clone();
        list_view.connect_activate(move |_view, position| {
            let summary = visible_games.borrow().get(position as usize).cloned();
            let Some(summary) = summary else {
                return;
            };
            let db = Rc::clone(&db);
            let parent_widget = parent_widget.clone();
            let on_open = Rc::clone(&on_open);
            let dialog = Rc::clone(&dialog_rc);
            glib::spawn_future_local(async move {
                let id = summary.id;
                let result = db.call(move |conn| load_game(conn, id)).recv().await;
                match result {
                    Ok(Ok(Some(detail))) => {
                        if detail.summary.status == GameStatus::Finished {
                            dialog.close();
                            on_open(detail, false);
                        } else {
                            present_resume_choice(&parent_widget, dialog, detail, on_open);
                        }
                    }
                    Ok(Ok(None)) => show_alert(
                        &parent_widget,
                        "対局履歴",
                        "指定された対局が見つかりませんでした。",
                    ),
                    Ok(Err(err)) => show_alert(
                        &parent_widget,
                        "データベースエラー",
                        &format!("対局を読み込めませんでした: {err}"),
                    ),
                    Err(_) => {}
                }
            });
        });
    }

    {
        let db = Rc::clone(&db);
        let parent_widget = parent_widget.clone();
        let all_games = Rc::clone(&all_games);
        let rebuild = Rc::clone(&rebuild);
        glib::spawn_future_local(async move {
            let result = db.call(|conn| list_games(conn, None)).recv().await;
            match result {
                Ok(Ok(games)) => {
                    *all_games.borrow_mut() = games;
                    rebuild();
                }
                Ok(Err(err)) => show_alert(
                    &parent_widget,
                    "データベースエラー",
                    &format!("対局履歴を読み込めませんでした: {err}"),
                ),
                Err(_) => {}
            }
        });
    }

    dialog.present(Some(parent.as_ref()));
}

fn present_resume_choice(
    parent: &gtk::Widget,
    dialog: Rc<adw::Dialog>,
    detail: GameDetail,
    on_open: Rc<dyn Fn(GameDetail, bool)>,
) {
    let alert = adw::AlertDialog::new(
        Some("中断された対局"),
        Some("この対局を再開しますか？ 閲覧のみ行うこともできます。"),
    );
    alert.add_response("cancel", "キャンセル");
    alert.add_response("review", "閲覧");
    alert.add_response("resume", "再開");
    alert.set_response_appearance("resume", adw::ResponseAppearance::Suggested);
    alert.set_default_response(Some("resume"));
    alert.set_close_response("cancel");
    alert.connect_response(None, move |alert, response| {
        alert.close();
        if response == "resume" {
            dialog.close();
            on_open(detail.clone(), true);
        } else if response == "review" {
            dialog.close();
            on_open(detail.clone(), false);
        }
    });
    alert.present(Some(parent));
}

fn matches_query(game: &GameSummary, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {} {}",
        game.engine_name.clone().unwrap_or_default(),
        game.started_at,
        result_text(game.result, game.result_reason.as_ref()),
        status_text(game.status)
    )
    .to_lowercase();
    haystack.contains(query)
}

fn sort_games(games: &mut [GameSummary], order: SortOrder) {
    match order {
        SortOrder::Newest => games.sort_by(|a, b| b.started_at.cmp(&a.started_at)),
        SortOrder::Oldest => games.sort_by(|a, b| a.started_at.cmp(&b.started_at)),
        SortOrder::MostMoves => games.sort_by_key(|a| std::cmp::Reverse(a.ply_count)),
        SortOrder::FewestMoves => games.sort_by_key(|a| a.ply_count),
    }
}

fn status_text(status: GameStatus) -> &'static str {
    match status {
        GameStatus::InProgress => "対局中",
        GameStatus::Finished => "終局",
        GameStatus::Aborted => "中断",
    }
}

fn format_summary(game: &GameSummary) -> String {
    let date = game.started_at.replace('T', " ");
    let date = date.chars().take(19).collect::<String>();
    let engine = game.engine_name.as_deref().unwrap_or("エンジンなし");
    let side = match game.human_side {
        crate::game::Color::Black => "先手",
        crate::game::Color::White => "後手",
    };
    let result = result_text(game.result, game.result_reason.as_ref());
    let title = format!("{date} / {engine} / 人間: {side}");
    let subtitle = format!(
        "{} / {}手 / {}",
        result,
        game.ply_count,
        status_text(game.status)
    );
    format!("{title}\n{subtitle}")
}
