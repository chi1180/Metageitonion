use gtk4 as gtk;
use std::rc::Rc;

use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use libadwaita as adw;

use crate::db::schema;
use crate::db::{AppSettings, DbHandle};
use crate::ui::window::MetageitonionWindow;

fn register_resources() -> anyhow::Result<()> {
    let bytes = glib::Bytes::from_static(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/resources.gresource"
    )));
    let resource = gio::Resource::from_data(&bytes)
        .map_err(|err| anyhow::anyhow!("Failed to load UI resources: {err}"))?;
    gio::resources_register(&resource);
    Ok(())
}

fn open_database() -> Option<DbHandle> {
    let path = schema::default_db_path();
    if let Some(parent) = path.parent()
        && let Err(err) = std::fs::create_dir_all(parent)
    {
        tracing::error!("Failed to create data directory: {err}");
    }
    match DbHandle::spawn(&path) {
        Ok(db) => Some(db),
        Err(err) => {
            tracing::error!("Failed to open database ({}): {err}", path.display());
            None
        }
    }
    .or_else(|| match DbHandle::spawn_in_memory() {
        Ok(db) => Some(db),
        Err(err) => {
            tracing::error!("Failed to open in-memory database: {err}");
            None
        }
    })
}

/// アプリケーションを起動する。
pub fn run() -> anyhow::Result<()> {
    register_resources()?;
    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .try_init();

    let app = adw::Application::builder()
        .application_id("io.github.chihiro.Metageitonion")
        .flags(gio::ApplicationFlags::empty())
        .build();
    crate::ui::shortcuts::install_accels(&app);

    app.connect_activate(|app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        let Some(db) = open_database() else {
            return;
        };
        let window = MetageitonionWindow::new();
        window.set_application(Some(app));
        window.init(Rc::new(db), AppSettings::default());
        window.present();
    });

    let _ = app.run();
    Ok(())
}
