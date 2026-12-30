use crate::game::{EndReason, FoulReason, GameResult, PieceKind};
use gtk4 as gtk;
use libadwaita as adw;
use libadwaita::prelude::*;

use super::piece_draw::piece_glyph;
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
    dialog.add_response("cancel", "Cancel");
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

pub fn choose_promotion<F: Fn(bool) + 'static>(
    parent: &impl IsA<gtk::Widget>,
    kind: PieceKind,
    piece_theme: &str,
    on_choice: F,
) {
    let dialog = adw::AlertDialog::new(
        Some("Promote?"),
        Some("This move can promote. Choose whether to promote."),
    );
    let promoted = kind.promote().unwrap_or(kind);
    let preview = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    preview.set_halign(gtk::Align::Center);
    preview.set_margin_top(8);
    preview.set_margin_bottom(8);
    let option = |glyph: &str, caption: &str| {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 2);
        col.set_halign(gtk::Align::Center);
        let glyph_label = gtk::Label::new(Some(glyph));
        glyph_label.add_css_class("title-1");
        let caption_label = gtk::Label::new(Some(caption));
        caption_label.add_css_class("caption");
        caption_label.add_css_class("dim-label");
        col.append(&glyph_label);
        col.append(&caption_label);
        col
    };
    preview.append(&option(piece_glyph(kind, piece_theme), "Don't promote"));
    let arrow = gtk::Label::new(Some("→"));
    arrow.add_css_class("title-3");
    arrow.add_css_class("dim-label");
    arrow.set_valign(gtk::Align::Center);
    preview.append(&arrow);
    preview.append(&option(piece_glyph(promoted, piece_theme), "Promote"));
    dialog.set_extra_child(Some(&preview));
    dialog.add_response("promote", "Promote");
    dialog.add_response("no-promote", "Don't promote");
    dialog.set_response_appearance("promote", adw::ResponseAppearance::Suggested);
    // Keep "Don't promote" as the default so pressing Enter does not
    // accidentally promote a piece.
    dialog.set_default_response(Some("no-promote"));
    dialog.set_close_response("no-promote");
    dialog.connect_response(None, move |dialog, response| {
        dialog.close();
        on_choice(response == "promote");
    });
    dialog.present(Some(parent));
}

pub fn show_foul(parent: &impl IsA<gtk::Widget>, reason: FoulReason) {
    let body = format!(
        "A foul move was played. The game is lost without changing the board.\n\nReason: {}",
        foul_reason_text(reason)
    );
    show_alert(parent, "Foul loss", &body);
}

pub fn show_result(
    parent: &impl IsA<gtk::Widget>,
    result: GameResult,
    reason: &EndReason,
    human_won: bool,
) {
    let heading = if result == GameResult::Draw {
        "Draw"
    } else if human_won {
        "You win"
    } else {
        "You lose"
    };
    let body = format!("Result: {}", result_text(Some(result), Some(reason)));
    show_alert(parent, heading, &body);
}

pub fn show_engine_error(parent: &impl IsA<gtk::Widget>, detail: &str) {
    let body = format!("The game was aborted because of an engine problem.\n\n{detail}");
    show_alert(parent, "Engine error", &body);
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
