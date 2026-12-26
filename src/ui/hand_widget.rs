use gtk4 as gtk;
use std::cell::RefCell;
use std::sync::OnceLock;

use crate::game::{Color, HAND_ORDER};
use gtk::graphene;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{Snapshot, gdk, glib, gsk};

use super::piece_draw::{board_colors, color_from_hex, draw_piece, draw_text_centered};

const PANEL_MARGIN: f32 = 3.0;

#[derive(Default)]
pub(crate) struct HandState {
    color: Option<Color>,
    counts: [u8; 7],
    selected: Option<usize>,
    piece_theme: String,
    board_theme: String,
    label: String,
    interactive: bool,
}

struct HandSlot {
    idx: usize,
    x: f32,
    y: f32,
    piece: f32,
    width: f32,
}

struct HandLayout {
    panel_x: f32,
    panel_y: f32,
    panel_w: f32,
    panel_h: f32,
    label_x: f32,
    label_w: f32,
    piece: f32,
    slots: Vec<HandSlot>,
    empty_x: f32,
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

    pub fn set_label(&self, label: &str) {
        let mut state = self.imp().state.borrow_mut();
        if state.label != label {
            state.label = label.to_string();
            drop(state);
            self.queue_draw();
        }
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

    fn layout(&self) -> HandLayout {
        let counts = self.imp().state.borrow().counts;
        let indices = Self::slot_indices(counts);
        let width = (self.width() as f32).max(1.0);
        let height = (self.height() as f32).max(1.0);
        let panel_x = PANEL_MARGIN;
        let panel_y = PANEL_MARGIN;
        let panel_w = (width - PANEL_MARGIN * 2.0).max(1.0);
        let panel_h = (height - PANEL_MARGIN * 2.0).max(1.0);
        let inset = (panel_h * 0.12).clamp(4.0, 8.0);
        let label_w = (width * 0.14).clamp(54.0, 80.0);
        let label_x = panel_x + 4.0;
        let start_x = panel_x + label_w + inset;

        let base_piece = (panel_h - inset * 2.0).clamp(20.0, 56.0);
        let gap = (base_piece * 0.14).clamp(3.0, 9.0);
        let count_space = (base_piece * 0.46).clamp(14.0, 30.0);
        let available = (panel_x + panel_w - inset - start_x).max(1.0);

        let mut piece = base_piece;
        let mut slot_width = piece + count_space + gap;
        let total = indices.len() as f32 * slot_width;
        if total > available && total > 0.0 {
            let scale = (available / total).max(0.0);
            piece = (piece * scale).clamp(16.0, base_piece);
            slot_width = piece + (piece * 0.46).clamp(12.0, 30.0) + (piece * 0.14).clamp(2.0, 9.0);
        }
        let y = panel_y + (panel_h - piece) / 2.0;
        let slots = indices
            .into_iter()
            .enumerate()
            .map(|(i, idx)| HandSlot {
                idx,
                x: start_x + i as f32 * slot_width,
                y,
                piece,
                width: slot_width,
            })
            .collect();
        HandLayout {
            panel_x,
            panel_y,
            panel_w,
            panel_h,
            label_x,
            label_w,
            piece,
            slots,
            empty_x: start_x,
        }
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
            obj.set_hexpand(true);
            obj.set_vexpand(false);
            let click = gtk::GestureClick::new();
            click.set_button(gdk::BUTTON_PRIMARY);
            click.connect_pressed(glib::clone!(
                #[weak(rename_to = widget)]
                obj,
                move |_gesture, _n, x, y| {
                    if !widget.imp().state.borrow().interactive {
                        return;
                    }
                    let layout = widget.layout();
                    if y < layout.panel_y as f64 || y > (layout.panel_y + layout.panel_h) as f64 {
                        return;
                    }
                    for slot in layout.slots {
                        if x >= slot.x as f64 && x < (slot.x + slot.width) as f64 {
                            let idx_i = slot.idx as i32;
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
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            match orientation {
                gtk::Orientation::Horizontal => (200, 520, -1, -1),
                _ => (56, 68, -1, -1),
            }
        }

        fn snapshot(&self, snapshot: &Snapshot) {
            let obj = self.obj();
            let state = self.state.borrow();
            let layout = obj.layout();
            let (board_bg, line_color, _) = board_colors(&state.board_theme);
            let (panel_bg, border_color) = match state.board_theme.as_str() {
                "light" => (color_from_hex("#ead9b3"), line_color),
                "dark" => (color_from_hex("#80603f"), line_color),
                _ => (board_bg, line_color),
            };

            let shadow = graphene::Rect::new(
                layout.panel_x + 2.0,
                layout.panel_y + 4.0,
                layout.panel_w,
                layout.panel_h,
            );
            snapshot.append_color(&color_from_hex("rgba(0, 0, 0, 0.16)"), &shadow);
            let panel = graphene::Rect::new(
                layout.panel_x,
                layout.panel_y,
                layout.panel_w,
                layout.panel_h,
            );
            snapshot.append_color(&panel_bg, &panel);
            let border = rect_outline(panel);
            snapshot.append_stroke(&border, &gsk::Stroke::new(1.4), &border_color);

            let label_rect = graphene::Rect::new(
                layout.label_x,
                layout.panel_y + 4.0,
                layout.label_w - 4.0,
                (layout.panel_h - 8.0).max(1.0),
            );
            snapshot.append_color(&border_color, &label_rect);
            let label_px = (layout.piece * 0.34).clamp(11.0, 15.0);
            draw_text_centered(
                snapshot,
                &*obj,
                graphene::Point::new(
                    label_rect.x() + label_rect.width() / 2.0,
                    label_rect.y() + label_rect.height() / 2.0,
                ),
                &state.label,
                label_px,
                &color_from_hex("#f8f0de"),
                true,
            );

            let Some(color) = state.color else {
                return;
            };
            if layout.slots.is_empty() {
                let text = "(no pieces)";
                draw_text_centered(
                    snapshot,
                    &*obj,
                    graphene::Point::new(
                        layout.empty_x + 64.0,
                        layout.panel_y + layout.panel_h / 2.0,
                    ),
                    text,
                    (layout.piece * 0.28).clamp(10.0, 14.0),
                    &border_color,
                    false,
                );
                return;
            }
            for slot in &layout.slots {
                let rect = graphene::Rect::new(slot.x, slot.y, slot.piece, slot.piece);
                if state.selected == Some(slot.idx) {
                    let highlight = color_from_hex("rgba(48, 136, 240, 0.26)");
                    snapshot.append_color(&highlight, &rect);
                }
                let kind = HAND_ORDER[slot.idx];
                draw_piece(
                    snapshot,
                    &*obj,
                    rect,
                    kind,
                    color,
                    &state.piece_theme,
                    state.selected == Some(slot.idx),
                );
                let count = state.counts[slot.idx];
                if count > 1 {
                    let text = format!("×{count}");
                    let count_px = (slot.piece * 0.34).clamp(10.0, 14.0);
                    let count_color = if state.board_theme == "dark" {
                        color_from_hex("#f8f0de")
                    } else {
                        color_from_hex("#5a2318")
                    };
                    draw_text_centered(
                        snapshot,
                        &*obj,
                        graphene::Point::new(
                            slot.x + slot.piece + (slot.width - slot.piece) / 2.0,
                            slot.y + slot.piece / 2.0,
                        ),
                        &text,
                        count_px,
                        &count_color,
                        true,
                    );
                }
            }
        }
    }
}

fn rect_outline(rect: graphene::Rect) -> gsk::Path {
    let builder = gsk::PathBuilder::new();
    builder.move_to(rect.x() + 1.0, rect.y() + 1.0);
    builder.line_to(rect.x() + rect.width() - 1.0, rect.y() + 1.0);
    builder.line_to(
        rect.x() + rect.width() - 1.0,
        rect.y() + rect.height() - 1.0,
    );
    builder.line_to(rect.x() + 1.0, rect.y() + rect.height() - 1.0);
    builder.close();
    builder.to_path()
}
