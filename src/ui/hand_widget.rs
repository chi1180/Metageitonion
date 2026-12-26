use gtk4 as gtk;
use std::cell::RefCell;
use std::sync::OnceLock;

use crate::game::{Color, HAND_ORDER, PieceKind};
use gtk::graphene;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{Snapshot, gdk, glib};

use super::piece_draw::{board_colors, color_from_hex, draw_piece};

const SLOT_SIZE: f32 = 46.0;

#[derive(Default)]
pub(crate) struct HandState {
    color: Option<Color>,
    counts: [u8; 7],
    selected: Option<usize>,
    piece_theme: String,
    board_theme: String,
    interactive: bool,
}

glib::wrapper! {
    pub struct HandWidget(ObjectSubclass<imp::HandWidget>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for HandWidget {
    fn default() -> Self {
        glib::Object::new()
    }
}

impl HandWidget {
    pub fn set_color(&self, color: Color) {
        self.imp().state.borrow_mut().color = Some(color);
        self.queue_draw();
    }

    pub fn set_counts(&self, counts: [u8; 7]) {
        self.imp().state.borrow_mut().counts = counts;
        self.queue_draw();
    }

    pub fn set_selected(&self, index: Option<usize>) {
        self.imp().state.borrow_mut().selected = index;
        self.queue_draw();
    }

    pub fn set_interactive(&self, interactive: bool) {
        self.imp().state.borrow_mut().interactive = interactive;
    }

    pub fn set_themes(&self, board_theme: &str, piece_theme: &str) {
        let mut state = self.imp().state.borrow_mut();
        state.board_theme = board_theme.to_string();
        state.piece_theme = piece_theme.to_string();
        drop(state);
        self.queue_draw();
    }

    pub fn connect_piece_clicked<F: Fn(&Self, i32) + 'static>(
        &self,
        f: F,
    ) -> glib::SignalHandlerId {
        self.connect_local("piece-clicked", false, move |values| {
            let obj = values[0].get::<HandWidget>().unwrap_or_default();
            let index = values[1].get::<i32>().unwrap_or(-1);
            f(&obj, index);
            None
        })
    }

    fn slot_indices(counts: [u8; 7]) -> Vec<usize> {
        HAND_ORDER
            .iter()
            .enumerate()
            .filter(|(i, _)| counts[*i] > 0)
            .map(|(i, _)| i)
            .collect()
    }

    fn slot_layout(&self) -> (Vec<(usize, f32)>, f32) {
        let counts = self.imp().state.borrow().counts;
        let indices = Self::slot_indices(counts);
        let width = self.width() as f32;
        let total = indices.len() as f32 * SLOT_SIZE;
        let start = ((width - total) / 2.0).max(0.0);
        let slots = indices
            .into_iter()
            .enumerate()
            .map(|(i, idx)| (idx, start + i as f32 * SLOT_SIZE))
            .collect();
        (slots, start)
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct HandWidget {
        pub(crate) state: RefCell<HandState>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for HandWidget {
        const NAME: &'static str = "HandWidget";
        type Type = super::HandWidget;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for HandWidget {
        fn signals() -> &'static [glib::subclass::Signal] {
            static SIGNALS: OnceLock<Vec<glib::subclass::Signal>> = OnceLock::new();
            SIGNALS
                .get_or_init(|| {
                    vec![
                        glib::subclass::Signal::builder("piece-clicked")
                            .param_types([i32::static_type()])
                            .build(),
                    ]
                })
                .as_slice()
        }

        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            let click = gtk::GestureClick::new();
            click.set_button(gdk::BUTTON_PRIMARY);
            click.connect_pressed(glib::clone!(
                #[weak(rename_to = widget)]
                obj,
                move |_gesture, _n, x, _y| {
                    if !widget.imp().state.borrow().interactive {
                        return;
                    }
                    let (slots, _) = widget.slot_layout();
                    for (idx, sx) in slots {
                        if x >= sx as f64 && x < (sx + SLOT_SIZE) as f64 {
                            let idx_i = idx as i32;
                            widget.emit_by_name::<()>("piece-clicked", &[&idx_i]);
                            return;
                        }
                    }
                }
            ));
            obj.add_controller(click);
        }
    }

    impl WidgetImpl for HandWidget {
        fn measure(&self, _orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            (SLOT_SIZE as i32 * 5, SLOT_SIZE as i32 * 9, -1, -1)
        }

        fn snapshot(&self, snapshot: &Snapshot) {
            let obj = self.obj();
            let state = self.state.borrow();
            let height = obj.height() as f32;
            let size = height.min(SLOT_SIZE);
            let y = (height - size) / 2.0;
            let (slots, start) = obj.slot_layout();
            let (_, _, accent) = board_colors(&state.board_theme);
            let bg = color_from_hex("rgba(120, 96, 60, 0.10)");
            let width = obj.width() as f32;
            let panel = graphene::Rect::new(
                (start - 8.0).max(0.0),
                y - 4.0,
                (width - 2.0 * (start - 8.0).max(0.0)).max(0.0),
                size + 8.0,
            );
            snapshot.append_color(&bg, &panel);

            let Some(color) = state.color else {
                return;
            };
            let _ = accent;
            for (idx, sx) in slots {
                let kind = HAND_ORDER[idx];
                let rect = graphene::Rect::new(sx + 2.0, y, size - 4.0, size - 4.0);
                if state.selected == Some(idx) {
                    let highlight = color_from_hex("rgba(28, 113, 216, 0.28)");
                    snapshot.append_color(&highlight, &rect);
                }
                draw_piece(
                    snapshot,
                    &*obj,
                    rect,
                    kind,
                    color,
                    &state.piece_theme,
                    state.selected == Some(idx),
                );
                let count = state.counts[idx];
                if count > 1 {
                    let text = format!("×{count}");
                    let layout = obj.create_pango_layout(Some(&text));
                    let mut desc = gtk::pango::FontDescription::new();
                    desc.set_weight(gtk::pango::Weight::Bold);
                    desc.set_absolute_size(size as f64 * 0.24 * gtk::pango::SCALE as f64);
                    layout.set_font_description(Some(&desc));
                    let (tw, th) = layout.pixel_size();
                    snapshot.save();
                    snapshot.translate(&graphene::Point::new(
                        sx + size - tw as f32 - 2.0,
                        y + size - th as f32 - 2.0,
                    ));
                    snapshot.append_layout(&layout, &color_from_hex("#ffffff"));
                    snapshot.restore();
                }
            }
        }
    }
}

#[allow(dead_code)]
fn _assert_hand_order(_: [PieceKind; 7]) {}
