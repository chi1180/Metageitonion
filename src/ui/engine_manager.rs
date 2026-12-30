use gtk4 as gtk;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use crate::db::engine_repo::{delete_engine, insert_engine, list_engines, update_engine};
use crate::db::{DbHandle, EngineProfile};
use crate::engine::{ThinkConfig, probe_engine};
use gtk::gio;
use libadwaita as adw;
use libadwaita::prelude::*;

use super::dialogs::{confirm, form_button, form_dialog, show_alert};
use super::engine_editor::show_engine_editor;

struct ManagerCtx {
    db: Rc<DbHandle>,
    group: adw::PreferencesGroup,
    rows: RefCell<Vec<adw::ActionRow>>,
    parent_widget: gtk::Widget,
    parent_window: gtk::Window,
    default_think: ThinkConfig,
    on_changed: Rc<dyn Fn()>,
}

impl ManagerCtx {
    fn refresh(self: &Rc<Self>) {
        let ctx = Rc::clone(self);
        glib::spawn_future_local(async move {
            let result = ctx.db.call(|conn| list_engines(conn)).recv().await;
            match result {
                Ok(Ok(profiles)) => ctx.render(profiles),
                Ok(Err(err)) => show_alert(
                    &ctx.parent_widget,
                    "Database error",
                    &format!("Could not load engines: {err}"),
                ),
                Err(_) => {}
            }
        });
    }

    fn render(self: &Rc<Self>, profiles: Vec<EngineProfile>) {
        for row in self.rows.borrow_mut().drain(..) {
            self.group.remove(&row);
        }
        if profiles.is_empty() {
            let row = adw::ActionRow::new();
            row.set_title("No engines registered");
            row.set_subtitle("Use the + button above to register a USI engine");
            self.group.add(&row);
            self.rows.borrow_mut().push(row);
            return;
        }
        for profile in profiles {
            let row = adw::ActionRow::new();
            row.set_title(&profile.name);
            let think = format!("{} {}", profile.think.mode.as_str(), profile.think.value);
            let subtitle = format!(
                "{}\nSearch: {} / {}",
                profile
                    .usi_name
                    .clone()
                    .unwrap_or_else(|| profile.path.clone()),
                profile.path,
                think
            );
            row.set_subtitle(&subtitle);
            let edit_button = gtk::Button::from_icon_name("document-edit-symbolic");
            edit_button.set_tooltip_text(Some("Edit"));
            edit_button.add_css_class("flat");
            let delete_button = gtk::Button::from_icon_name("user-trash-symbolic");
            delete_button.set_tooltip_text(Some("Delete"));
            delete_button.add_css_class("flat");
            delete_button.add_css_class("destructive-action");
            row.add_suffix(&edit_button);
            row.add_suffix(&delete_button);

            let ctx_edit = Rc::clone(self);
            let profile_for_edit = profile.clone();
            edit_button.connect_clicked(move |_| {
                let ctx_save = Rc::clone(&ctx_edit);
                show_engine_editor(
                    &ctx_edit.parent_widget,
                    profile_for_edit.clone(),
                    false,
                    move |updated| {
                        let ctx = Rc::clone(&ctx_save);
                        let is_new = updated.id == 0;
                        glib::spawn_future_local(async move {
                            let result = ctx
                                .db
                                .call(move |conn| {
                                    if is_new {
                                        let _ = insert_engine(conn, &updated)?;
                                        Ok::<(), crate::db::DbError>(())
                                    } else {
                                        update_engine(conn, &updated)
                                    }
                                })
                                .recv()
                                .await;
                            match result {
                                Ok(Ok(())) => {
                                    ctx.refresh();
                                    (ctx.on_changed)();
                                }
                                Ok(Err(err)) => show_alert(
                                    &ctx.parent_widget,
                                    "Save error",
                                    &format!("Could not save engine: {err}"),
                                ),
                                Err(_) => {}
                            }
                        });
                    },
                );
            });

            let ctx_delete = Rc::clone(self);
            let profile_id = profile.id;
            let profile_name = profile.name.clone();
            delete_button.connect_clicked(move |_| {
                let ctx = Rc::clone(&ctx_delete);
                let id = profile_id;
                let name = profile_name.clone();
                let parent = ctx.parent_widget.clone();
                confirm(
                    &parent,
                    "Delete Engine",
                    &format!("Delete \"{name}\"? Game history will be kept."),
                    "Delete",
                    true,
                    move || {
                        let ctx = Rc::clone(&ctx);
                        glib::spawn_future_local(async move {
                            let result = ctx
                                .db
                                .call(move |conn| delete_engine(conn, id))
                                .recv()
                                .await;
                            match result {
                                Ok(Ok(())) => {
                                    ctx.refresh();
                                    (ctx.on_changed)();
                                }
                                Ok(Err(err)) => show_alert(
                                    &ctx.parent_widget,
                                    "Delete error",
                                    &format!("Could not delete engine: {err}"),
                                ),
                                Err(_) => {}
                            }
                        });
                    },
                );
            });

            self.group.add(&row);
            self.rows.borrow_mut().push(row);
        }
    }
}

pub fn show_engine_manager<F: Fn() + 'static>(
    parent: &impl IsA<gtk::Window>,
    db: Rc<DbHandle>,
    default_think: ThinkConfig,
    on_changed: F,
) {
    let form = form_dialog("Engine Manager");
    let close_button = form_button("Close", false);
    form.header.pack_start(&close_button);
    let add_button = gtk::Button::from_icon_name("list-add-symbolic");
    add_button.set_tooltip_text(Some("Add engine"));
    add_button.add_css_class("suggested-action");
    form.header.pack_end(&add_button);
    let dialog_for_close = form.dialog.clone();
    close_button.connect_clicked(move |_| {
        dialog_for_close.close();
    });

    let group = adw::PreferencesGroup::new();
    group.set_title("Registered engines");
    group.set_description(Some(
        "Registering an executable sends usi to read its name, author and option definitions",
    ));
    form.page.add(&group);

    let parent_window: gtk::Window = parent.as_ref().clone();
    let parent_widget: gtk::Widget = parent_window.clone().upcast();
    let ctx = Rc::new(ManagerCtx {
        db,
        group,
        rows: RefCell::new(Vec::new()),
        parent_widget: parent_widget.clone(),
        parent_window: parent_window.clone(),
        default_think,
        on_changed: Rc::new(on_changed),
    });

    let ctx_add = Rc::clone(&ctx);
    add_button.connect_clicked(move |_| {
        let file_dialog = gtk::FileDialog::new();
        file_dialog.set_title("Select USI Engine Executable");
        let ctx = Rc::clone(&ctx_add);
        let parent_window = ctx.parent_window.clone();
        file_dialog.open(
            Some(&parent_window),
            None::<&gio::Cancellable>,
            move |result| {
                let Ok(file) = result else {
                    return;
                };
                let Some(path) = file.path() else {
                    show_alert(
                        &ctx.parent_widget,
                        "Register Engine",
                        "Could not get the path of the selected file.",
                    );
                    return;
                };
                probe_and_edit(Rc::clone(&ctx), path);
            },
        );
    });

    ctx.refresh();
    form.dialog.present(Some(parent.as_ref()));
}

fn probe_and_edit(ctx: Rc<ManagerCtx>, path: PathBuf) {
    let progress = adw::Dialog::new();
    progress.set_title("Checking Engine");
    progress.set_content_width(340);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(24);
    content.set_margin_bottom(24);
    content.set_margin_start(24);
    content.set_margin_end(24);
    content.set_halign(gtk::Align::Center);
    let spinner = gtk::Spinner::new();
    spinner.set_size_request(32, 32);
    spinner.start();
    let label = gtk::Label::new(Some("Running the USI handshake…"));
    label.set_wrap(true);
    label.set_justify(gtk::Justification::Center);
    content.append(&spinner);
    content.append(&label);
    progress.set_child(Some(&content));
    progress.present(Some(&ctx.parent_window));

    let (tx, rx) = async_channel::bounded(1);
    let probe_path = path.clone();
    std::thread::spawn(move || {
        let result = probe_engine(&probe_path, Duration::from_secs(10));
        let _ = tx.send_blocking(result);
    });
    glib::spawn_future_local(async move {
        let result = rx.recv().await;
        progress.close();
        match result {
            Ok(Ok(probe)) => {
                let file_stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Engine")
                    .to_string();
                let mut profile = EngineProfile::new(
                    probe.usi_name.clone().unwrap_or(file_stem),
                    path.to_string_lossy().to_string(),
                );
                profile.usi_name = probe.usi_name;
                profile.usi_author = probe.usi_author;
                profile.option_defs = probe.options;
                profile.think = ctx.default_think;
                let ctx_save = Rc::clone(&ctx);
                show_engine_editor(&ctx.parent_widget, profile, true, move |updated| {
                    let ctx = Rc::clone(&ctx_save);
                    glib::spawn_future_local(async move {
                        let result = ctx
                            .db
                            .call(move |conn| insert_engine(conn, &updated))
                            .recv()
                            .await;
                        match result {
                            Ok(Ok(_)) => {
                                ctx.refresh();
                                (ctx.on_changed)();
                            }
                            Ok(Err(err)) => show_alert(
                                &ctx.parent_widget,
                                "Save error",
                                &format!("Could not save engine: {err}"),
                            ),
                            Err(_) => {}
                        }
                    });
                });
            }
            Ok(Err(err)) => show_alert(
                &ctx.parent_widget,
                "Could not verify engine",
                &format!(
                    "The usi handshake failed.\nCheck that the file is a USI-compatible engine.\n\n{err}"
                ),
            ),
            Err(_) => {}
        }
    });
}
