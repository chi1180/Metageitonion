use gtk4 as gtk;
use std::cell::RefCell;
use std::rc::Rc;

use crate::db::MoveRecord;
use crate::game::{Move, Position};
use crate::kifu::kif_notation::move_to_kif;
use gtk::prelude::*;

type ActivateCallback = Rc<RefCell<Option<Box<dyn Fn(usize)>>>>;

/// GtkListView を使った棋譜リストの管理ヘルパー。
pub struct MoveListView {
    view: gtk::ListView,
    selection: gtk::SingleSelection,
    on_activate: ActivateCallback,
}

impl MoveListView {
    pub fn new(view: gtk::ListView) -> Self {
        let store = gtk::StringList::new(&[]);
        let selection = gtk::SingleSelection::new(Some(store));
        selection.set_autoselect(false);
        selection.set_can_unselect(true);
        view.set_model(Some(&selection));

        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(|_factory, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let label = gtk::Label::new(None);
            label.set_halign(gtk::Align::Start);
            label.set_margin_start(8);
            label.set_margin_end(8);
            item.set_child(Some(&label));
        });
        factory.connect_bind(|_factory, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let Some(label) = item.child().and_downcast::<gtk::Label>() else {
                return;
            };
            let text = item
                .item()
                .and_downcast::<gtk::StringObject>()
                .map(|s| s.string().to_string())
                .unwrap_or_default();
            label.set_label(&text);
        });
        view.set_factory(Some(&factory));

        let on_activate: ActivateCallback = Rc::new(RefCell::new(None));
        let callback = Rc::clone(&on_activate);
        view.connect_activate(move |_view, position| {
            if let Some(f) = callback.borrow().as_ref() {
                f(position as usize);
            }
        });
        Self {
            view,
            selection,
            on_activate,
        }
    }

    pub fn set_on_activate<F: Fn(usize) + 'static>(&self, f: F) {
        *self.on_activate.borrow_mut() = Some(Box::new(f));
    }

    pub fn set_moves(&self, start_sfen: &str, moves: &[MoveRecord], start_ply: u32) {
        let mut lines = Vec::new();
        let mut pos = Position::from_sfen(start_sfen).ok();
        for (i, record) in moves.iter().enumerate() {
            let ply = start_ply as usize + i;
            let notation = match (Move::from_usi(&record.usi_move), pos.as_ref()) {
                (Some(mv), Some(p)) => move_to_kif(p, mv),
                _ => record.usi_move.clone(),
            };
            let eval = if let Some(cp) = record.eval_cp {
                format!("  {:+}", cp)
            } else if let Some(mate) = record.eval_mate {
                if mate > 0 {
                    format!("  mate {mate}")
                } else {
                    format!("  mated {}", -mate)
                }
            } else {
                String::new()
            };
            lines.push(format!("{ply}. {notation}{eval}"));
            if let (Some(mv), Some(p)) = (Move::from_usi(&record.usi_move), pos.as_mut())
                && let Ok(outcome) = p.try_move(mv)
            {
                *p = outcome.position;
            }
        }
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let store = gtk::StringList::new(&refs);
        self.selection.set_model(Some(&store));
        let _ = &self.view;
    }

    pub fn select(&self, index: Option<usize>) {
        match index {
            Some(i) => {
                let last = self.selection.n_items().saturating_sub(1);
                self.selection.set_selected(i as u32);
                if i as u32 == last && last > 0 {
                    // Keep the newest move visible during a live game; manual
                    // navigation to older moves does not force-scroll.
                    self.view
                        .scroll_to(i as u32, gtk::ListScrollFlags::SELECT, None);
                }
            }
            None => self.selection.set_selected(gtk::INVALID_LIST_POSITION),
        }
    }
}
