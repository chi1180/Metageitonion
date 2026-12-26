use crate::game::{EndReason, FoulReason, GameResult};
use gtk4 as gtk;
use libadwaita as adw;
use libadwaita::prelude::*;

use super::text::{foul_reason_text, result_text};

pub fn show_alert(parent: &impl IsA<gtk::Widget>, heading: &str, body: &str) {
    let dialog = adw::AlertDialog::new(Some(heading), Some(body));
    dialog.add_response("ok", "OK");
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("ok");
    dialog.present(Some(parent));
}

pub fn confirm<F: Fn() + 'static>(
    parent: &impl IsA<gtk::Widget>,
    heading: &str,
    body: &str,
    confirm_label: &str,
    destructive: bool,
    on_confirm: F,
) {
    let dialog = adw::AlertDialog::new(Some(heading), Some(body));
    dialog.add_response("cancel", "キャンセル");
    dialog.add_response("confirm", confirm_label);
    if destructive {
        dialog.set_response_appearance("confirm", adw::ResponseAppearance::Destructive);
    } else {
        dialog.set_response_appearance("confirm", adw::ResponseAppearance::Suggested);
    }
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    dialog.connect_response(None, move |dialog, response| {
        if response == "confirm" {
            dialog.close();
            on_confirm();
        }
    });
    dialog.present(Some(parent));
}

pub fn choose_promotion<F: Fn(bool) + 'static>(parent: &impl IsA<gtk::Widget>, on_choice: F) {
    let dialog = adw::AlertDialog::new(
        Some("成りますか？"),
        Some("この手は成ることができます。成るか成らないかを選んでください。"),
    );
    dialog.add_response("promote", "成る");
    dialog.add_response("no-promote", "成らない");
    dialog.set_response_appearance("promote", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("promote"));
    dialog.set_close_response("no-promote");
    dialog.connect_response(None, move |dialog, response| {
        dialog.close();
        on_choice(response == "promote");
    });
    dialog.present(Some(parent));
}

pub fn show_foul(parent: &impl IsA<gtk::Widget>, reason: FoulReason) {
    let body = format!(
        "反則手が指されたため、盤面は変更せずに敗北が確定しました。\n\n理由: {}",
        foul_reason_text(reason)
    );
    show_alert(parent, "反則負け", &body);
}

pub fn show_result(
    parent: &impl IsA<gtk::Widget>,
    result: GameResult,
    reason: &EndReason,
    human_won: bool,
) {
    let heading = if result == GameResult::Draw {
        "引き分け"
    } else if human_won {
        "あなたの勝ちです"
    } else {
        "あなたの負けです"
    };
    let body = format!("結果: {}", result_text(Some(result), Some(reason)));
    show_alert(parent, heading, &body);
}

pub fn show_engine_error(parent: &impl IsA<gtk::Widget>, detail: &str) {
    let body = format!("エンジンに問題が発生したため、対局を中断しました。\n\n{detail}");
    show_alert(parent, "エンジンエラー", &body);
}

/// タイトル・ヘッダーバー・設定ページを持つフォーム用ダイアログ。
pub struct FormDialog {
    pub dialog: adw::Dialog,
    pub header: adw::HeaderBar,
    pub page: adw::PreferencesPage,
}

pub fn form_dialog(title: &str) -> FormDialog {
    let dialog = adw::Dialog::new();
    dialog.set_title(title);
    dialog.set_content_width(560);
    dialog.set_content_height(640);
    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_show_start_title_buttons(false);
    header.set_show_end_title_buttons(false);
    let title_label = gtk::Label::new(Some(title));
    title_label.add_css_class("title");
    header.set_title_widget(Some(&title_label));
    toolbar.add_top_bar(&header);
    let page = adw::PreferencesPage::new();
    toolbar.set_content(Some(&page));
    dialog.set_child(Some(&toolbar));
    FormDialog {
        dialog,
        header,
        page,
    }
}

pub fn form_button(label: &str, suggested: bool) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    if suggested {
        button.add_css_class("suggested-action");
    }
    button
}
