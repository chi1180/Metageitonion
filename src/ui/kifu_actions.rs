use crate::kifu::{KifuFormat, KifuRecord, export, import};
use gtk::gio;
use gtk::gio::prelude::*;
use gtk4 as gtk;

use super::dialogs::show_alert;

/// 保存先を選んで棋譜を書き出す。
pub fn export_kifu(parent: &impl IsA<gtk::Window>, record: KifuRecord, default_name: &str) {
    let file_dialog = gtk::FileDialog::new();
    file_dialog.set_title("Save Kifu");
    file_dialog.set_initial_name(Some(default_name));
    file_dialog.set_modal(true);
    let parent_widget: gtk::Widget = parent.as_ref().clone().upcast();
    file_dialog.save(Some(parent), None::<&gio::Cancellable>, move |result| {
        let Ok(file) = result else {
            return;
        };
        let Some(path) = file.path() else {
            show_alert(&parent_widget, "Save Kifu", "Could not get the save path.");
            return;
        };
        let format = KifuFormat::from_extension(&path).unwrap_or(KifuFormat::Kif);
        if path.extension().is_some() && KifuFormat::from_extension(&path).is_none() {
            show_alert(
                &parent_widget,
                "Save Kifu",
                "Use one of the extensions .kif, .csa or .sfen.",
            );
            return;
        }
        match export(&record, format) {
            Ok(text) => {
                if let Err(err) = std::fs::write(&path, text) {
                    show_alert(
                        &parent_widget,
                        "Save Kifu",
                        &format!("Could not write file: {err}"),
                    );
                }
            }
            Err(err) => show_alert(
                &parent_widget,
                "Save Kifu",
                &format!("Could not export kifu: {err}"),
            ),
        }
    });
}

/// ファイルを選んで棋譜を読み込む。
pub fn import_kifu<F: Fn(KifuRecord) + 'static>(parent: &impl IsA<gtk::Window>, on_loaded: F) {
    let file_dialog = gtk::FileDialog::new();
    file_dialog.set_title("Open Kifu");
    file_dialog.set_modal(true);
    let parent_widget: gtk::Widget = parent.as_ref().clone().upcast();
    let on_loaded = std::rc::Rc::new(on_loaded);
    file_dialog.open(Some(parent), None::<&gio::Cancellable>, move |result| {
        let Ok(file) = result else {
            return;
        };
        let Some(path) = file.path() else {
            show_alert(&parent_widget, "Open Kifu", "Could not get the file path.");
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                show_alert(
                    &parent_widget,
                    "Open Kifu",
                    &format!("Could not read file: {err}"),
                );
                return;
            }
        };
        let format = KifuFormat::from_extension(&path).unwrap_or_else(|| detect_format(&text));
        match import(&text, format) {
            Ok(record) => on_loaded(record),
            Err(err) => show_alert(
                &parent_widget,
                "Open Kifu",
                &format!("Could not parse kifu: {err}"),
            ),
        }
    });
}

fn detect_format(text: &str) -> KifuFormat {
    let trimmed = text.trim_start();
    if trimmed.starts_with("V2.2") || trimmed.starts_with("V2.1") || trimmed.contains("+7776FU") {
        return KifuFormat::Csa;
    }
    if trimmed.starts_with("# KIF") || trimmed.contains("手合割") || trimmed.contains("手数 ----")
    {
        return KifuFormat::Kif;
    }
    KifuFormat::Sfen
}
