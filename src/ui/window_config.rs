use gtk4 as gtk;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use crate::db::engine_repo::{get_engine, list_engines, update_engine};
use crate::db::{DbHandle, EngineProfile};
use crate::engine::{
    EngineProbe, StrengthLevel, ThinkConfig, ThinkMode, UsiOptionKind, probe_engine,
};
use crate::game::Color;
use gtk::glib;
use libadwaita as adw;
use libadwaita::prelude::*;

use super::text::{strength_level_help, strength_level_label, think_mode_label};
use super::window::MetageitonionWindow;

impl MetageitonionWindow {
    pub(crate) fn selected_profile(&self) -> Option<EngineProfile> {
        let st = self.state_ref();
        if let Some(id) = st.settings.selected_engine_id
            && let Some(profile) = st.profiles.iter().find(|profile| profile.id == id)
        {
            return Some(profile.clone());
        }
        st.profiles.first().cloned()
    }

    /// Load engine profiles from the database, then re-probe each engine in the
    /// background so option definitions (for example SkillLevel) stay in sync
    /// with the installed engine build.
    pub(crate) fn load_engines_and_refresh_async(&self) {
        let Some(db) = self.state_ref().db() else {
            return;
        };
        let weak = self.downgrade();
        let db_for_load = Rc::clone(&db);
        glib::spawn_future_local(async move {
            let rx = db_for_load.call(|conn| list_engines(conn));
            let Ok(Ok(profiles)) = rx.recv().await else {
                return;
            };
            let Some(window) = weak.upgrade() else {
                return;
            };
            window.apply_engine_profiles(profiles.clone());
            window.refresh_engine_metadata_async(db, profiles);
        });
    }

    fn apply_engine_profiles(&self, profiles: Vec<EngineProfile>) {
        {
            let mut st = self.state_mut();
            st.profiles = profiles.clone();
        }
        let needs_default = {
            let st = self.state_ref();
            match st.settings.selected_engine_id {
                Some(id) => !profiles.iter().any(|profile| profile.id == id),
                None => true,
            }
        };
        if needs_default {
            let selected = profiles.first().map(|profile| profile.id);
            let should_save = self.state_ref().settings_loaded;
            {
                let mut st = self.state_mut();
                st.settings.selected_engine_id = selected;
            }
            if should_save {
                self.save_setting(
                    "selected_engine_id",
                    selected.map(|id| id.to_string()).unwrap_or_default(),
                );
            }
        }
        self.rebuild_config_panel();
    }

    fn refresh_engine_metadata_async(&self, db: Rc<DbHandle>, profiles: Vec<EngineProfile>) {
        if profiles.is_empty() {
            return;
        }
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let mut results: Vec<(i64, EngineProbe)> = Vec::new();
            for profile in &profiles {
                let path = PathBuf::from(&profile.path);
                if let Ok(probe) = probe_engine(&path, Duration::from_secs(8)) {
                    results.push((profile.id, probe));
                }
            }
            let _ = tx.send_blocking(results);
        });

        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let Ok(results) = rx.recv().await else {
                return;
            };
            if results.is_empty() {
                return;
            }
            let probes_for_db = results.clone();
            let rx = db.call(move |conn| {
                for (id, probe) in probes_for_db {
                    if let Some(mut profile) = get_engine(conn, id)? {
                        let changed = profile.option_defs != probe.options
                            || profile.usi_name != probe.usi_name
                            || profile.usi_author != probe.usi_author;
                        if changed {
                            profile.option_defs = probe.options;
                            profile.usi_name = probe.usi_name;
                            profile.usi_author = probe.usi_author;
                            update_engine(conn, &profile)?;
                        }
                    }
                }
                Ok::<(), crate::db::DbError>(())
            });
            let Ok(Ok(())) = rx.recv().await else {
                return;
            };
            let Some(window) = weak.upgrade() else {
                return;
            };
            let mut changed = false;
            {
                let mut st = window.state_mut();
                for (id, probe) in results {
                    let Some(profile) = st.profiles.iter_mut().find(|p| p.id == id) else {
                        continue;
                    };
                    let differs = profile.option_defs != probe.options
                        || profile.usi_name != probe.usi_name
                        || profile.usi_author != probe.usi_author;
                    if differs {
                        profile.option_defs = probe.options;
                        profile.usi_name = probe.usi_name;
                        profile.usi_author = probe.usi_author;
                        changed = true;
                        let updated = profile.clone();
                        if let Some(active) = st.active.as_mut()
                            && active.profile.id == updated.id
                        {
                            active.profile.option_defs = updated.option_defs;
                            active.profile.usi_name = updated.usi_name;
                            active.profile.usi_author = updated.usi_author;
                        }
                    }
                }
            }
            if changed {
                window.rebuild_config_panel();
            }
        });
    }

    fn mutate_selected_profile<F: FnOnce(&mut EngineProfile)>(&self, mutate: F) {
        let updated = {
            let mut st = self.state_mut();
            let Some(id) = st.settings.selected_engine_id else {
                return;
            };
            let Some(profile) = st.profiles.iter_mut().find(|profile| profile.id == id) else {
                return;
            };
            mutate(profile);
            let updated = profile.clone();
            if let Some(active) = st.active.as_mut()
                && active.profile.id == updated.id
            {
                active.profile = updated.clone();
            }
            updated
        };
        let Some(db) = self.state_ref().db() else {
            return;
        };
        glib::spawn_future_local(async move {
            let rx = db.call(move |conn| update_engine(conn, &updated));
            if let Ok(Err(err)) = rx.recv().await {
                tracing::error!("Failed to save engine profile: {err}");
            }
        });
    }

    pub(crate) fn rebuild_config_panel(&self) {
        let imp = self.imp_ref();
        let old_groups = std::mem::take(&mut self.state_mut().config_groups);
        for group in old_groups {
            imp.config_page.remove(&group);
        }

        let (profiles, settings) = {
            let st = self.state_ref();
            (st.profiles.clone(), st.settings.clone())
        };
        let mut groups: Vec<adw::PreferencesGroup> = Vec::new();

        let game_group = adw::PreferencesGroup::new();
        game_group.set_title("Game");

        let side_row = adw::ComboRow::new();
        side_row.set_title("Your side");
        let side_model = gtk::StringList::new(&["Black", "White"]);
        side_row.set_model(Some(&side_model));
        side_row.set_selected(if settings.human_side == Color::White {
            1
        } else {
            0
        });
        {
            let weak = self.downgrade();
            side_row.connect_selected_notify(move |row| {
                let Some(window) = weak.upgrade() else {
                    return;
                };
                let side = if row.selected() == 1 {
                    Color::White
                } else {
                    Color::Black
                };
                window.state_mut().settings.human_side = side;
                window.save_setting(
                    "human_side",
                    match side {
                        Color::Black => "black",
                        Color::White => "white",
                    }
                    .to_string(),
                );
                window.refresh_board();
            });
        }
        game_group.add(&side_row);

        let engine_row = adw::ComboRow::new();
        engine_row.set_title("Engine");
        let engine_names: Vec<&str> = profiles.iter().map(|p| p.name.as_str()).collect();
        let engine_model = gtk::StringList::new(&engine_names);
        engine_row.set_model(Some(&engine_model));
        let selected_index = profiles
            .iter()
            .position(|profile| Some(profile.id) == settings.selected_engine_id)
            .unwrap_or(0);
        engine_row.set_selected(selected_index as u32);
        let profiles_for_select = profiles.clone();
        {
            let weak = self.downgrade();
            engine_row.connect_selected_notify(move |row| {
                let Some(window) = weak.upgrade() else {
                    return;
                };
                let Some(profile) = profiles_for_select.get(row.selected() as usize) else {
                    return;
                };
                let id = profile.id;
                window.state_mut().settings.selected_engine_id = Some(id);
                window.save_setting("selected_engine_id", id.to_string());
                window.rebuild_config_panel();
            });
        }
        game_group.add(&engine_row);
        groups.push(game_group);

        let selected_profile = self.selected_profile();

        let strength_group = adw::PreferencesGroup::new();
        strength_group.set_title("Strength");
        strength_group.set_description(Some(
            "Rewrites SkillLevel, DepthLimit and NodesLimit on the selected engine profile",
        ));
        let strength_row = adw::ComboRow::new();
        strength_row.set_title("Kyu / dan level");
        let strength_labels: Vec<&str> = StrengthLevel::ALL
            .iter()
            .map(|level| strength_level_label(*level))
            .collect();
        let strength_model = gtk::StringList::new(&strength_labels);
        strength_row.set_model(Some(&strength_model));
        if let Some(profile) = selected_profile.as_ref() {
            if let Some(level) = StrengthLevel::from_options(&profile.option_defs, &profile.options)
            {
                if let Some(index) = StrengthLevel::ALL.iter().position(|l| *l == level) {
                    strength_row.set_selected(index as u32);
                }
                strength_row.set_subtitle(&format!(
                    "{} — {}",
                    strength_values_summary(level),
                    strength_level_help(level)
                ));
            } else {
                strength_row.set_selected(gtk::INVALID_LIST_POSITION);
                strength_row.set_subtitle(
                    "Current options match no preset; choosing a level overwrites SkillLevel, DepthLimit and NodesLimit",
                );
            }
        } else {
            strength_row.set_selected(gtk::INVALID_LIST_POSITION);
            strength_row.set_sensitive(false);
            strength_row.set_subtitle("Select an engine first");
        }
        {
            let weak = self.downgrade();
            strength_row.connect_selected_notify(move |row| {
                let Some(window) = weak.upgrade() else {
                    return;
                };
                let Some(level) = StrengthLevel::ALL.get(row.selected() as usize).copied() else {
                    return;
                };
                if window.selected_profile().is_none() {
                    return;
                }
                window.mutate_selected_profile(|profile| {
                    let defs = profile.option_defs.clone();
                    level.apply(&mut profile.options, &defs);
                });
                window.rebuild_config_panel();
            });
        }
        strength_group.add(&strength_row);
        groups.push(strength_group);

        if let Some(profile) = selected_profile {
            let think_group = adw::PreferencesGroup::new();
            think_group.set_title("Search settings");
            think_group.set_description(Some("Used for the next game with this engine"));

            let mode_row = adw::ComboRow::new();
            mode_row.set_title("Search mode");
            let mode_model = gtk::StringList::new(&[
                think_mode_label(ThinkMode::Movetime),
                think_mode_label(ThinkMode::Depth),
                think_mode_label(ThinkMode::Nodes),
            ]);
            mode_row.set_model(Some(&mode_model));
            mode_row.set_selected(think_mode_index(profile.think.mode));
            think_group.add(&mode_row);

            let value_row = adw::SpinRow::with_range(1.0, 600_000.0, 100.0);
            value_row.set_title("Value");
            value_row.set_digits(0);
            configure_think_range(&value_row, profile.think.mode);
            value_row.set_value(profile.think.value as f64);
            think_group.add(&value_row);

            {
                let weak = self.downgrade();
                let value_for_mode = value_row.clone();
                mode_row.connect_selected_notify(move |row| {
                    let Some(window) = weak.upgrade() else {
                        return;
                    };
                    let mode = think_mode_from_index(row.selected());
                    configure_think_range(&value_for_mode, mode);
                    let value = value_for_mode.value().round().max(1.0) as u32;
                    window.mutate_selected_profile(|profile| {
                        profile.think = ThinkConfig { mode, value };
                    });
                });
            }
            {
                let weak = self.downgrade();
                let mode_for_value = mode_row.clone();
                value_row.connect_value_notify(move |row| {
                    let Some(window) = weak.upgrade() else {
                        return;
                    };
                    let mode = think_mode_from_index(mode_for_value.selected());
                    let value = row.value().round().max(1.0) as u32;
                    window.mutate_selected_profile(|profile| {
                        profile.think = ThinkConfig { mode, value };
                    });
                });
            }
            groups.push(think_group);

            let options_group = adw::PreferencesGroup::new();
            options_group.set_title(&format!("Engine options ({})", profile.name));
            options_group.set_description(Some(
                "Saved to the engine profile and sent with setoption before the next game",
            ));
            let mut option_count = 0usize;
            for option in &profile.option_defs {
                let current = profile
                    .options
                    .get(&option.name)
                    .cloned()
                    .or_else(|| option.default_value())
                    .unwrap_or_default();
                let name = option.name.clone();
                match &option.kind {
                    UsiOptionKind::Check { default } => {
                        let row = adw::SwitchRow::new();
                        row.set_title(&name);
                        row.set_active(if profile.options.contains_key(&name) {
                            current == "true"
                        } else {
                            *default
                        });
                        {
                            let weak = self.downgrade();
                            let name = name.clone();
                            row.connect_active_notify(move |row| {
                                let Some(window) = weak.upgrade() else {
                                    return;
                                };
                                let value = row.is_active().to_string();
                                let name = name.clone();
                                window.mutate_selected_profile(|profile| {
                                    profile.options.insert(name.clone(), value.clone());
                                });
                            });
                        }
                        options_group.add(&row);
                        option_count += 1;
                    }
                    UsiOptionKind::Spin { min, max, .. } => {
                        let row = adw::SpinRow::with_range(*min as f64, *max as f64, 1.0);
                        row.set_title(&name);
                        row.set_digits(0);
                        if let Ok(value) = current.parse::<f64>() {
                            row.set_value(value);
                        }
                        {
                            let weak = self.downgrade();
                            let name = name.clone();
                            row.connect_value_notify(move |row| {
                                let Some(window) = weak.upgrade() else {
                                    return;
                                };
                                let value = format!("{}", row.value().round() as i64);
                                let name = name.clone();
                                window.mutate_selected_profile(|profile| {
                                    profile.options.insert(name.clone(), value.clone());
                                });
                            });
                        }
                        options_group.add(&row);
                        option_count += 1;
                    }
                    UsiOptionKind::Combo { default, vars } => {
                        let row = adw::ComboRow::new();
                        row.set_title(&name);
                        let model = gtk::StringList::new(
                            &vars.iter().map(String::as_str).collect::<Vec<_>>(),
                        );
                        row.set_model(Some(&model));
                        let selected = vars
                            .iter()
                            .position(|value| *value == current)
                            .or_else(|| vars.iter().position(|value| value == default))
                            .unwrap_or(0);
                        row.set_selected(selected as u32);
                        {
                            let weak = self.downgrade();
                            let name = name.clone();
                            let vars = vars.clone();
                            row.connect_selected_notify(move |row| {
                                let Some(window) = weak.upgrade() else {
                                    return;
                                };
                                let Some(value) = vars.get(row.selected() as usize).cloned() else {
                                    return;
                                };
                                let name = name.clone();
                                window.mutate_selected_profile(|profile| {
                                    profile.options.insert(name.clone(), value.clone());
                                });
                            });
                        }
                        options_group.add(&row);
                        option_count += 1;
                    }
                    UsiOptionKind::String { .. } | UsiOptionKind::Filename { .. } => {
                        let row = adw::EntryRow::new();
                        row.set_title(&name);
                        row.set_text(&current);
                        {
                            let weak = self.downgrade();
                            let name = name.clone();
                            row.connect_changed(move |row| {
                                let Some(window) = weak.upgrade() else {
                                    return;
                                };
                                let value = row.text().to_string();
                                let name = name.clone();
                                window.mutate_selected_profile(|profile| {
                                    profile.options.insert(name.clone(), value.clone());
                                });
                            });
                        }
                        options_group.add(&row);
                        option_count += 1;
                    }
                    UsiOptionKind::Button => {}
                }
            }
            if option_count == 0 {
                let row = adw::ActionRow::new();
                row.set_title("No configurable options");
                row.set_subtitle("The engine did not publish any persistent options");
                options_group.add(&row);
            }
            groups.push(options_group);
        } else {
            let engine_group = adw::PreferencesGroup::new();
            let row = adw::ActionRow::new();
            row.set_title("No engine registered");
            row.set_subtitle("Register a USI engine from Engine Manager in the main menu");
            engine_group.add(&row);
            groups.push(engine_group);
        }

        self.state_mut().config_groups = groups.clone();
        for group in &groups {
            imp.config_page.add(group);
        }
    }
}

fn strength_values_summary(level: StrengthLevel) -> String {
    format!(
        "SkillLevel {} · DepthLimit {} · NodesLimit {}",
        level.skill_level(),
        level.depth_limit(),
        level.nodes_limit()
    )
}

fn think_mode_index(mode: ThinkMode) -> u32 {
    match mode {
        ThinkMode::Movetime => 0,
        ThinkMode::Depth => 1,
        ThinkMode::Nodes => 2,
    }
}

fn think_mode_from_index(index: u32) -> ThinkMode {
    match index {
        1 => ThinkMode::Depth,
        2 => ThinkMode::Nodes,
        _ => ThinkMode::Movetime,
    }
}

fn configure_think_range(row: &adw::SpinRow, mode: ThinkMode) {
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
