use gtk4 as gtk;
use std::rc::Rc;

use crate::db::{AppSettings, EngineProfile};
use crate::engine::{ThinkConfig, ThinkMode};
use crate::game::Color;
use libadwaita as adw;
use libadwaita::prelude::*;

use super::dialogs::{form_button, form_dialog, show_alert};

pub fn show_new_game<F: Fn(EngineProfile, Color, ThinkConfig) + 'static>(
    parent: &impl IsA<gtk::Widget>,
    profiles: Vec<EngineProfile>,
    defaults: AppSettings,
    on_start: F,
) {
    if profiles.is_empty() {
        show_alert(
            parent,
            "No engine registered",
            "To start a game, register a USI engine from \"Engine Manager\" in the menu.",
        );
        return;
    }
    let profiles = Rc::new(profiles);
    let form = form_dialog("New Game");
    let cancel_button = form_button("Cancel", false);
    form.header.pack_start(&cancel_button);
    let start_button = form_button("Start Game", true);
    form.header.pack_end(&start_button);
    let dialog_for_cancel = form.dialog.clone();
    cancel_button.connect_clicked(move |_| {
        dialog_for_cancel.close();
    });

    let basic_group = adw::PreferencesGroup::new();
    basic_group.set_title("Game settings");
    let side_row = adw::ComboRow::new();
    side_row.set_title("Your side");
    let side_model = gtk::StringList::new(&["Black", "White"]);
    side_row.set_model(Some(&side_model));
    side_row.set_selected(0);
    basic_group.add(&side_row);

    let engine_row = adw::ComboRow::new();
    engine_row.set_title("Engine");
    let engine_names: Vec<&str> = profiles.iter().map(|p| p.name.as_str()).collect();
    let engine_model = gtk::StringList::new(&engine_names);
    engine_row.set_model(Some(&engine_model));
    engine_row.set_selected(0);
    basic_group.add(&engine_row);
    form.page.add(&basic_group);

    let think_group = adw::PreferencesGroup::new();
    think_group.set_title("Search settings");
    think_group.set_description(Some("Choose how the engine's search should stop"));
    let mode_row = adw::ComboRow::new();
    mode_row.set_title("Search mode");
    let mode_model = gtk::StringList::new(&["Time (movetime)", "Depth (depth)", "Nodes (nodes)"]);
    mode_row.set_model(Some(&mode_model));
    think_group.add(&mode_row);
    let value_row = adw::SpinRow::with_range(1.0, 600_000.0, 100.0);
    value_row.set_title("Value");
    value_row.set_digits(0);
    think_group.add(&value_row);
    form.page.add(&think_group);

    let initial = profiles.first().map(|p| p.think).unwrap_or(defaults.think);
    mode_row.set_selected(mode_index(initial.mode));
    set_think_range(&value_row, initial.mode);
    value_row.set_value(initial.value as f64);

    {
        let profiles = Rc::clone(&profiles);
        let value_for_mode = value_row.clone();
        mode_row.connect_selected_notify(move |row| {
            let mode = mode_from_index(row.selected());
            set_think_range(&value_for_mode, mode);
        });
        let mode_for_engine = mode_row.clone();
        let value_for_engine = value_row.clone();
        engine_row.connect_selected_notify(move |row| {
            if let Some(profile) = profiles.get(row.selected() as usize) {
                mode_for_engine.set_selected(mode_index(profile.think.mode));
                set_think_range(&value_for_engine, profile.think.mode);
                value_for_engine.set_value(profile.think.value as f64);
            }
        });
    }

    let dialog = form.dialog;
    let dialog_for_start = dialog.clone();
    let parent_widget: gtk::Widget = parent.as_ref().clone();
    start_button.connect_clicked(move |_| {
        let Some(profile) = profiles.get(engine_row.selected() as usize).cloned() else {
            show_alert(&parent_widget, "New Game", "Please select an engine.");
            return;
        };
        let side = if side_row.selected() == 1 {
            Color::White
        } else {
            Color::Black
        };
        let think = ThinkConfig {
            mode: mode_from_index(mode_row.selected()),
            value: value_row.value().round().max(1.0) as u32,
        };
        dialog_for_start.close();
        on_start(profile, side, think);
    });

    dialog.present(Some(parent));
}

fn mode_index(mode: ThinkMode) -> u32 {
    match mode {
        ThinkMode::Movetime => 0,
        ThinkMode::Depth => 1,
        ThinkMode::Nodes => 2,
    }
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
