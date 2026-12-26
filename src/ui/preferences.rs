use gtk4 as gtk;
use std::cell::RefCell;
use std::rc::Rc;

use crate::db::AppSettings;
use crate::engine::{ThinkConfig, ThinkMode};
use libadwaita as adw;
use libadwaita::prelude::*;

use super::text::think_mode_label;

const BOARD_THEMES: [(&str, &str); 3] = [("wood", "木目"), ("light", "明るい"), ("dark", "暗い")];
const PIECE_THEMES: [(&str, &str); 2] = [("kanji", "漢字"), ("labeled", "駒名表示")];

pub fn show_preferences<F: Fn(AppSettings) + 'static>(
    parent: &impl IsA<gtk::Widget>,
    initial: AppSettings,
    on_change: F,
) {
    let settings = Rc::new(RefCell::new(initial.clone()));
    let on_change = Rc::new(on_change);
    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("設定");
    dialog.set_search_enabled(false);

    let page = adw::PreferencesPage::new();
    page.set_title("表示とエンジン");
    page.set_icon_name(Some("preferences-system-symbolic"));

    let board_group = adw::PreferencesGroup::new();
    board_group.set_title("盤面");
    let flip_row = switch_row(
        "盤面を反転",
        "起動時・対局中の盤面の向き",
        initial.flip_board,
    );
    let highlight_row = switch_row(
        "最終手をハイライト",
        "直前の手の移動元と移動先を強調します",
        initial.highlight_last_move,
    );
    board_group.add(&flip_row);
    board_group.add(&highlight_row);
    let board_theme_row = combo_row(
        "盤テーマ",
        &BOARD_THEMES.map(|(_, label)| label),
        BOARD_THEMES
            .iter()
            .position(|(key, _)| *key == initial.board_theme)
            .unwrap_or(0),
    );
    board_group.add(&board_theme_row);
    let piece_theme_row = combo_row(
        "駒テーマ",
        &PIECE_THEMES.map(|(_, label)| label),
        PIECE_THEMES
            .iter()
            .position(|(key, _)| *key == initial.piece_theme)
            .unwrap_or(0),
    );
    board_group.add(&piece_theme_row);
    page.add(&board_group);

    let analysis_group = adw::PreferencesGroup::new();
    analysis_group.set_title("解析表示");
    let show_analysis_row = switch_row(
        "解析パネルを表示",
        "評価値・読み筋・深さ・NPS のパネルを表示します",
        initial.show_analysis,
    );
    let show_eval_row = switch_row(
        "対局中の評価値表示",
        "対局中に受け取った解析情報を表示します（オフでも保存はします）",
        initial.show_eval_during_game,
    );
    analysis_group.add(&show_analysis_row);
    analysis_group.add(&show_eval_row);
    page.add(&analysis_group);

    let think_group = adw::PreferencesGroup::new();
    think_group.set_title("エンジンの思考設定");
    think_group.set_description(Some("新規プロファイルと対局開始時の既定値として使われます"));
    let mode_row = combo_row(
        "思考モード",
        &[
            think_mode_label(ThinkMode::Movetime),
            think_mode_label(ThinkMode::Depth),
            think_mode_label(ThinkMode::Nodes),
        ],
        match initial.think.mode {
            ThinkMode::Movetime => 0,
            ThinkMode::Depth => 1,
            ThinkMode::Nodes => 2,
        },
    );
    think_group.add(&mode_row);
    let value_row = adw::SpinRow::with_range(1.0, 600_000.0, 100.0);
    value_row.set_title("値");
    value_row.set_digits(0);
    configure_spin_range(&value_row, initial.think.mode);
    value_row.set_value(initial.think.value as f64);
    think_group.add(&value_row);
    page.add(&think_group);

    let close_group = adw::PreferencesGroup::new();
    let close_row = adw::ActionRow::new();
    close_row.set_title("閉じる");
    close_row.set_activatable(true);
    let dialog_for_close = dialog.clone();
    close_row.connect_activated(move |_| {
        dialog_for_close.close();
    });
    close_group.add(&close_row);
    page.add(&close_group);

    dialog.add(&page);

    let emit = {
        let settings = Rc::clone(&settings);
        let on_change = Rc::clone(&on_change);
        move || on_change(settings.borrow().clone())
    };

    {
        let settings = Rc::clone(&settings);
        let emit = emit.clone();
        flip_row.connect_active_notify(move |row| {
            settings.borrow_mut().flip_board = row.is_active();
            emit();
        });
    }
    {
        let settings = Rc::clone(&settings);
        let emit = emit.clone();
        highlight_row.connect_active_notify(move |row| {
            settings.borrow_mut().highlight_last_move = row.is_active();
            emit();
        });
    }
    {
        let settings = Rc::clone(&settings);
        let emit = emit.clone();
        show_analysis_row.connect_active_notify(move |row| {
            settings.borrow_mut().show_analysis = row.is_active();
            emit();
        });
    }
    {
        let settings = Rc::clone(&settings);
        let emit = emit.clone();
        show_eval_row.connect_active_notify(move |row| {
            settings.borrow_mut().show_eval_during_game = row.is_active();
            emit();
        });
    }
    {
        let settings = Rc::clone(&settings);
        let emit = emit.clone();
        board_theme_row.connect_selected_notify(move |row| {
            let index = row.selected() as usize;
            if let Some((key, _)) = BOARD_THEMES.get(index) {
                settings.borrow_mut().board_theme = (*key).to_string();
                emit();
            }
        });
    }
    {
        let settings = Rc::clone(&settings);
        let emit = emit.clone();
        piece_theme_row.connect_selected_notify(move |row| {
            let index = row.selected() as usize;
            if let Some((key, _)) = PIECE_THEMES.get(index) {
                settings.borrow_mut().piece_theme = (*key).to_string();
                emit();
            }
        });
    }
    {
        let settings = Rc::clone(&settings);
        let emit = emit.clone();
        let value_for_mode = value_row.clone();
        mode_row.connect_selected_notify(move |row| {
            let mode = match row.selected() {
                1 => ThinkMode::Depth,
                2 => ThinkMode::Nodes,
                _ => ThinkMode::Movetime,
            };
            settings.borrow_mut().think.mode = mode;
            configure_spin_range(&value_for_mode, mode);
            let current = settings.borrow().think.value;
            value_for_mode.set_value(current as f64);
            emit();
        });
    }
    {
        let settings = Rc::clone(&settings);
        let emit = emit.clone();
        value_row.connect_value_notify(move |row| {
            let value = row.value().round().max(1.0) as u32;
            settings.borrow_mut().think.value = value;
            emit();
        });
    }

    dialog.present(Some(parent));
}

fn switch_row(title: &str, subtitle: &str, active: bool) -> adw::SwitchRow {
    let row = adw::SwitchRow::new();
    row.set_title(title);
    row.set_subtitle(subtitle);
    row.set_active(active);
    row
}

fn combo_row(title: &str, labels: &[&str], selected: usize) -> adw::ComboRow {
    let row = adw::ComboRow::new();
    row.set_title(title);
    let model = gtk::StringList::new(labels);
    row.set_model(Some(&model));
    row.set_selected(selected as u32);
    row
}

fn configure_spin_range(row: &adw::SpinRow, mode: ThinkMode) {
    match mode {
        ThinkMode::Movetime => {
            row.set_range(100.0, 600_000.0);
            row.set_adjustment(Some(&gtk::Adjustment::new(
                3000.0, 100.0, 600_000.0, 100.0, 1000.0, 0.0,
            )));
        }
        ThinkMode::Depth => {
            row.set_range(1.0, 100.0);
            row.set_adjustment(Some(&gtk::Adjustment::new(
                12.0, 1.0, 100.0, 1.0, 10.0, 0.0,
            )));
        }
        ThinkMode::Nodes => {
            row.set_range(1_000.0, 100_000_000.0);
            row.set_adjustment(Some(&gtk::Adjustment::new(
                100_000.0,
                1_000.0,
                100_000_000.0,
                10_000.0,
                100_000.0,
                0.0,
            )));
        }
    }
}

#[allow(dead_code)]
fn _default_think() -> ThinkConfig {
    ThinkConfig::default()
}
