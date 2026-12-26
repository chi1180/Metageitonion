use gtk4 as gtk;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::db::EngineProfile;
use crate::engine::{ThinkConfig, ThinkMode, UsiOptionKind};
use libadwaita as adw;
use libadwaita::prelude::*;

use super::dialogs::{form_button, form_dialog, show_alert};

pub fn show_engine_editor<F: Fn(EngineProfile) + 'static>(
    parent: &impl IsA<gtk::Widget>,
    profile: EngineProfile,
    is_new: bool,
    on_save: F,
) {
    let form = form_dialog(if is_new {
        "Register Engine"
    } else {
        "Edit Engine"
    });
    let cancel_button = form_button("Cancel", false);
    form.header.pack_start(&cancel_button);
    let save_button = form_button("Save", true);
    form.header.pack_end(&save_button);
    let dialog_for_cancel = form.dialog.clone();
    cancel_button.connect_clicked(move |_| {
        dialog_for_cancel.close();
    });

    let basic_group = adw::PreferencesGroup::new();
    basic_group.set_title("Basic information");
    let name_row = adw::EntryRow::new();
    name_row.set_title("Profile name");
    name_row.set_text(&profile.name);
    basic_group.add(&name_row);
    let path_row = adw::EntryRow::new();
    path_row.set_title("Executable path");
    path_row.set_text(&profile.path);
    basic_group.add(&path_row);
    if let Some(usi_name) = &profile.usi_name {
        let row = adw::ActionRow::new();
        row.set_title("USI name");
        row.set_subtitle(usi_name);
        basic_group.add(&row);
    }
    if let Some(usi_author) = &profile.usi_author {
        let row = adw::ActionRow::new();
        row.set_title("Author");
        row.set_subtitle(usi_author);
        basic_group.add(&row);
    }
    form.page.add(&basic_group);

    let think_group = adw::PreferencesGroup::new();
    think_group.set_title("Search settings");
    let mode_row = adw::ComboRow::new();
    mode_row.set_title("Search mode");
    let mode_labels = ["Time (movetime)", "Depth (depth)", "Nodes (nodes)"];
    let mode_model = gtk::StringList::new(&mode_labels);
    mode_row.set_model(Some(&mode_model));
    let initial_mode_index = match profile.think.mode {
        ThinkMode::Movetime => 0,
        ThinkMode::Depth => 1,
        ThinkMode::Nodes => 2,
    };
    mode_row.set_selected(initial_mode_index);
    think_group.add(&mode_row);
    let value_row = adw::SpinRow::with_range(1.0, 600_000.0, 100.0);
    value_row.set_title("Value");
    value_row.set_digits(0);
    set_think_range(&value_row, profile.think.mode);
    value_row.set_value(profile.think.value as f64);
    think_group.add(&value_row);
    let value_for_mode = value_row.clone();
    mode_row.connect_selected_notify(move |row| {
        let mode = mode_from_index(row.selected());
        set_think_range(&value_for_mode, mode);
    });
    form.page.add(&think_group);

    let options_group = adw::PreferencesGroup::new();
    options_group.set_title("USI options");
    options_group.set_description(Some(
        "Generated automatically from the options published by the engine",
    ));
    let pressed: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let mut getters: Vec<(String, Box<dyn Fn() -> String>)> = Vec::new();
    for option in &profile.option_defs {
        let current = profile
            .options
            .get(&option.name)
            .cloned()
            .or_else(|| option.default_value())
            .unwrap_or_default();
        match &option.kind {
            UsiOptionKind::Check { default } => {
                let row = adw::SwitchRow::new();
                row.set_title(&option.name);
                row.set_active(if profile.options.contains_key(&option.name) {
                    current == "true"
                } else {
                    *default
                });
                let r = row.clone();
                getters.push((
                    option.name.clone(),
                    Box::new(move || r.is_active().to_string()),
                ));
                options_group.add(&row);
            }
            UsiOptionKind::Spin { min, max, .. } => {
                let row = adw::SpinRow::with_range(*min as f64, *max as f64, 1.0);
                row.set_title(&option.name);
                row.set_digits(0);
                if let Ok(value) = current.parse::<f64>() {
                    row.set_value(value);
                }
                let r = row.clone();
                getters.push((
                    option.name.clone(),
                    Box::new(move || format!("{}", r.value().round() as i64)),
                ));
                options_group.add(&row);
            }
            UsiOptionKind::Combo { default, vars } => {
                let row = adw::ComboRow::new();
                row.set_title(&option.name);
                let model =
                    gtk::StringList::new(&vars.iter().map(String::as_str).collect::<Vec<_>>());
                row.set_model(Some(&model));
                let selected = vars
                    .iter()
                    .position(|v| *v == current)
                    .or_else(|| vars.iter().position(|v| v == default))
                    .unwrap_or(0);
                row.set_selected(selected as u32);
                let r = row.clone();
                let vars = vars.clone();
                getters.push((
                    option.name.clone(),
                    Box::new(move || vars.get(r.selected() as usize).cloned().unwrap_or_default()),
                ));
                options_group.add(&row);
            }
            UsiOptionKind::String { .. } | UsiOptionKind::Filename { .. } => {
                let row = adw::EntryRow::new();
                row.set_title(&option.name);
                row.set_text(&current);
                let r = row.clone();
                getters.push((option.name.clone(), Box::new(move || r.text().to_string())));
                options_group.add(&row);
            }
            UsiOptionKind::Button => {
                let row = adw::ActionRow::new();
                row.set_title(&option.name);
                row.set_activatable(true);
                let play = gtk::Image::from_icon_name("media-playback-start-symbolic");
                row.add_suffix(&play);
                let pressed = Rc::clone(&pressed);
                let name = option.name.clone();
                row.connect_activated(move |_| {
                    pressed.borrow_mut().push(name.clone());
                });
                options_group.add(&row);
            }
        }
    }
    if profile.option_defs.is_empty() {
        let row = adw::ActionRow::new();
        row.set_title("No USI options");
        row.set_subtitle("The engine did not publish any option lines");
        options_group.add(&row);
    }
    form.page.add(&options_group);

    let dialog = form.dialog;
    let dialog_for_save = dialog.clone();
    let parent_widget: gtk::Widget = parent.as_ref().clone();
    save_button.connect_clicked(move |_| {
        let mut updated = profile.clone();
        updated.name = name_row.text().trim().to_string();
        updated.path = path_row.text().trim().to_string();
        if updated.name.is_empty() {
            show_alert(
                &parent_widget,
                "Input error",
                "Please enter a profile name.",
            );
            return;
        }
        if updated.path.is_empty() {
            show_alert(
                &parent_widget,
                "Input error",
                "Please enter the executable path.",
            );
            return;
        }
        let mode = mode_from_index(mode_row.selected());
        updated.think = ThinkConfig {
            mode,
            value: value_row.value().round().max(1.0) as u32,
        };
        let mut options: BTreeMap<String, String> = BTreeMap::new();
        for (name, getter) in &getters {
            options.insert(name.clone(), getter());
        }
        for name in pressed.borrow().iter() {
            options.insert(name.clone(), "1".to_string());
        }
        updated.options = options;
        dialog_for_save.close();
        on_save(updated);
    });

    dialog.present(Some(parent));
}

fn mode_from_index(index: u32) -> ThinkMode {
    match index {
        1 => ThinkMode::Depth,
        2 => ThinkMode::Nodes,
        _ => ThinkMode::Movetime,
    }
}

fn set_think_range(row: &adw::SpinRow, mode: ThinkMode) {
    match mode {
        ThinkMode::Movetime => row.set_range(100.0, 600_000.0),
        ThinkMode::Depth => row.set_range(1.0, 100.0),
        ThinkMode::Nodes => row.set_range(1_000.0, 100_000_000.0),
    }
    let value = row.value();
    let clamped = value.clamp(row.adjustment().lower(), row.adjustment().upper());
    if (clamped - value).abs() > f64::EPSILON {
        row.set_value(clamped);
    }
}
