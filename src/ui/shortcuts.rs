//! Keyboard shortcuts shared by the accelerator table and the shortcuts dialog.

use gtk4 as gtk;
use libadwaita as adw;
use libadwaita::prelude::*;

pub struct Shortcut {
    /// Detailed window action name when the shortcut is registered as an
    /// application accelerator; `None` for keys handled directly by the window
    /// or focused widgets.
    pub action: Option<&'static str>,
    pub title: &'static str,
    pub accelerator: &'static str,
}

const fn action(action: &'static str, title: &'static str, accelerator: &'static str) -> Shortcut {
    Shortcut {
        action: Some(action),
        title,
        accelerator,
    }
}

const fn key(title: &'static str, accelerator: &'static str) -> Shortcut {
    Shortcut {
        action: None,
        title,
        accelerator,
    }
}

pub const SECTIONS: &[(&str, &[Shortcut])] = &[
    (
        "General",
        &[
            action("win.new-game", "New Game", "<Control>n"),
            action("win.import-kifu", "Open Kifu", "<Control>o"),
            action("win.export-kifu", "Save Kifu", "<Control>s"),
            action("win.preferences", "Preferences", "<Control>comma"),
            action("win.manage-engines", "Engine Manager", "<Control>e"),
            action("win.show-game", "Game page", "<Control>1"),
            action("win.show-history", "History page", "<Control>2"),
            action(
                "win.toggle-left-sidebar",
                "Toggle left sidebar",
                "<Control>b",
            ),
            action(
                "win.toggle-right-sidebar",
                "Toggle right sidebar",
                "<Control><Alt>b",
            ),
            action("win.show-kifu-tab", "Kifu tab", "<Alt>1"),
            action("win.show-config-tab", "Config tab", "<Alt>2"),
            action("win.show-shortcuts", "Keyboard shortcuts", "<Control>slash"),
        ],
    ),
    (
        "Move navigation and replay",
        &[
            key("Previous move", "Left"),
            key("Next move", "Right"),
            key("First position", "Home"),
            key("Last position", "End"),
            key("Play / pause replay (review mode)", "p"),
        ],
    ),
    (
        "Game actions",
        &[
            action("win.takeback", "Take back", "<Control>z"),
            action("win.resign", "Resign", "<Control><Shift>r"),
            action("win.abort", "Abort game", "<Control><Shift>a"),
        ],
    ),
    (
        "History search",
        &[
            action("win.focus-history-search", "Focus search", "<Control>f"),
            key("Select previous suggestion", "Up"),
            key("Select next suggestion", "Down"),
            key("Accept suggestion", "Return"),
            key("Dismiss suggestions", "Escape"),
        ],
    ),
];

pub fn install_accels(app: &impl IsA<gtk::Application>) {
    for (_, shortcuts) in SECTIONS {
        for shortcut in *shortcuts {
            if let Some(action) = shortcut.action {
                app.set_accels_for_action(action, &[shortcut.accelerator]);
            }
        }
    }
}

pub fn build_dialog() -> adw::Dialog {
    let dialog = adw::Dialog::new();
    dialog.set_title("Keyboard Shortcuts");
    dialog.set_content_width(560);
    dialog.set_content_height(640);

    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_show_start_title_buttons(false);
    header.set_show_end_title_buttons(false);
    let title = gtk::Label::new(Some("Keyboard Shortcuts"));
    title.add_css_class("title");
    header.set_title_widget(Some(&title));
    let close_button = gtk::Button::with_label("Close");
    let dialog_for_close = dialog.clone();
    close_button.connect_clicked(move |_| {
        dialog_for_close.close();
    });
    header.pack_start(&close_button);
    toolbar.add_top_bar(&header);

    let page = adw::PreferencesPage::new();
    for (section_title, shortcuts) in SECTIONS {
        let group = adw::PreferencesGroup::new();
        group.set_title(section_title);
        for shortcut in *shortcuts {
            let row = adw::ActionRow::new();
            row.set_title(shortcut.title);
            let accel = gtk::Label::new(Some(&format_accelerator(shortcut.accelerator)));
            accel.add_css_class("dim-label");
            row.add_suffix(&accel);
            group.add(&row);
        }
        page.add(&group);
    }
    toolbar.set_content(Some(&page));
    dialog.set_child(Some(&toolbar));
    dialog
}

pub fn format_accelerator(accelerator: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut rest = accelerator;
    while let Some(stripped) = rest.strip_prefix('<') {
        let Some(end) = stripped.find('>') else {
            break;
        };
        let modifier = &stripped[..end];
        let label = match modifier {
            "Control" | "Primary" => "Ctrl",
            "Shift" => "Shift",
            "Alt" => "Alt",
            "Super" | "Meta" => "Super",
            other => other,
        };
        parts.push(label.to_string());
        rest = &stripped[end + 1..];
    }
    let key = match rest {
        "comma" => ",",
        "slash" => "/",
        "Return" => "Enter",
        "Escape" => "Esc",
        "Left" => "←",
        "Right" => "→",
        "Up" => "↑",
        "Down" => "↓",
        "space" => "Space",
        other if other.chars().count() == 1 => {
            parts.push(other.to_ascii_uppercase());
            return parts.join("+");
        }
        other => other,
    };
    parts.push(key.to_string());
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use super::format_accelerator;

    #[test]
    fn formats_accelerators_for_display() {
        assert_eq!(format_accelerator("<Control>n"), "Ctrl+N");
        assert_eq!(format_accelerator("<Control><Shift>r"), "Ctrl+Shift+R");
        assert_eq!(format_accelerator("<Control>comma"), "Ctrl+,");
        assert_eq!(format_accelerator("<Alt>1"), "Alt+1");
        assert_eq!(format_accelerator("<Shift>F9"), "Shift+F9");
        assert_eq!(format_accelerator("Left"), "←");
        assert_eq!(format_accelerator("p"), "P");
    }
}
