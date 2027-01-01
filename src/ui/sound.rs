use gtk::prelude::*;
use gtk4 as gtk;
use std::path::PathBuf;

use super::window::MetageitonionWindow;

const MOVE_SOUND: &[u8] = include_bytes!("../../assets/sounds/move.wav");

fn move_sound_path() -> Option<PathBuf> {
    let dir = glib::user_cache_dir().join("metageitonion");
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join("move.wav");
    let needs_write = std::fs::metadata(&path)
        .map(|meta| meta.len() != MOVE_SOUND.len() as u64)
        .unwrap_or(true);
    if needs_write {
        std::fs::write(&path, MOVE_SOUND).ok()?;
    }
    Some(path)
}

impl MetageitonionWindow {
    pub(crate) fn play_move_sound(&self) {
        if !self.state_ref().settings.move_sound {
            return;
        }
        let Some(path) = move_sound_path() else {
            return;
        };
        let file = gtk::MediaFile::for_filename(&path);
        file.set_volume(0.8);
        file.play();
        let mut st = self.state_mut();
        st.sound_players.push(file);
        if st.sound_players.len() > 8 {
            let excess = st.sound_players.len() - 8;
            st.sound_players.drain(..excess);
        }
    }
}
