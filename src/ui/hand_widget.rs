use gtk4 as gtk;
use std::cell::RefCell;
use std::sync::OnceLock;

use crate::game::{Color, HAND_ORDER};
use gtk::graphene;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{Snapshot, gdk, glib, gsk};

use super::piece_draw::{
    board_palette, color_from_hex, draw_piece, draw_text_centered, fill_rounded_gradient,
    rounded_rect_path, stroke_rounded,
};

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
    rotated: bool,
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

    pub fn set_rotated(&self, rotated: bool) {
        let mut state = self.imp().state.borrow_mut();
        if state.rotated != rotated {
            state.rotated = rotated;
            drop(state);
            self.queue_draw();
        }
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
            let palette = board_palette(&state.board_theme);

            let panel = graphene::Rect::new(
                layout.panel_x,
                layout.panel_y,
                layout.panel_w,
                layout.panel_h,
            );
            let panel_radius = (layout.panel_h * 0.24).clamp(8.0, 18.0);
            let shadow_rect =
                graphene::Rect::new(panel.x(), panel.y() + 2.0, panel.width(), panel.height());
            let shadow_path = rounded_rect_path(&shadow_rect, panel_radius);
            snapshot.append_fill(&shadow_path, gsk::FillRule::Winding, &palette.shadow);
            fill_rounded_gradient(
                snapshot,
                &panel,
                panel_radius,
                &palette.panel_top,
                &palette.panel_bottom,
            );
            stroke_rounded(snapshot, &panel, panel_radius, 1.2, &palette.panel_border);

            let chip_h = (layout.panel_h * 0.64).clamp(20.0, 38.0);
            let chip_w = (layout.label_w - 6.0).max(32.0);
            let chip = graphene::Rect::new(
                layout.label_x,
                layout.panel_y + (layout.panel_h - chip_h) / 2.0,
                chip_w,
                chip_h,
            );
            fill_rounded_gradient(
                snapshot,
                &chip,
                chip_h / 2.0,
                &palette.label_bg,
                &palette.frame_bottom,
            );
            stroke_rounded(snapshot, &chip, chip_h / 2.0, 1.0, &palette.frame_highlight);
            let label_px = (layout.piece * 0.34).clamp(11.0, 15.0);
            draw_text_centered(
                snapshot,
                &*obj,
                graphene::Point::new(
                    chip.x() + chip.width() / 2.0,
                    chip.y() + chip.height() / 2.0,
                ),
                &state.label,
                label_px,
                &palette.label_fg,
                true,
            );

            if state.color.is_none() {
                return;
            }
            if layout.slots.is_empty() {
                draw_text_centered(
                    snapshot,
                    &*obj,
                    graphene::Point::new(
                        layout.empty_x + 64.0,
                        layout.panel_y + layout.panel_h / 2.0,
                    ),
                    "(no pieces)",
                    (layout.piece * 0.28).clamp(10.0, 14.0),
                    &palette.coordinate,
                    false,
                );
                return;
            }
            for slot in &layout.slots {
                let selected = state.selected == Some(slot.idx);
                if selected {
                    let highlight = graphene::Rect::new(
                        slot.x - 2.0,
                        slot.y - 2.0,
                        slot.piece + 4.0,
                        slot.piece + 4.0,
                    );
                    let path = rounded_rect_path(&highlight, slot.piece * 0.14);
                    snapshot.append_fill(&path, gsk::FillRule::Winding, &palette.selected_fill);
                    snapshot.append_stroke(&path, &gsk::Stroke::new(1.6), &palette.selected_stroke);
                }
                let rect = graphene::Rect::new(slot.x, slot.y, slot.piece, slot.piece);
                let kind = HAND_ORDER[slot.idx];
                draw_piece(
                    snapshot,
                    &*obj,
                    rect,
                    kind,
                    &state.piece_theme,
                    selected,
                    state.rotated,
                    &palette,
                );
                let count = state.counts[slot.idx];
                if count > 1 {
                    let text = format!("×{count}");
                    let count_px = (slot.piece * 0.34).clamp(10.0, 14.0);
                    let center_x = slot.x + slot.piece + (slot.width - slot.piece) / 2.0;
                    let center_y = slot.y + slot.piece * 0.5;
                    let pill_h = (count_px * 1.45).max(14.0);
                    let pill_w = (count_px * 0.62 * text.chars().count() as f32 + 8.0).max(pill_h);
                    let pill = graphene::Rect::new(
                        center_x - pill_w / 2.0,
                        center_y - pill_h / 2.0,
                        pill_w,
                        pill_h,
                    );
                    let path = rounded_rect_path(&pill, pill_h / 2.0);
                    let pill_bg = if state.board_theme == "dark" {
                        color_from_hex("rgba(0, 0, 0, 0.35)")
                    } else {
                        color_from_hex("rgba(60, 35, 10, 0.18)")
                    };
                    snapshot.append_fill(&path, gsk::FillRule::Winding, &pill_bg);
                    draw_text_centered(
                        snapshot,
                        &*obj,
                        graphene::Point::new(center_x, center_y),
                        &text,
                        count_px,
                        &palette.count_fg,
                        true,
                    );
                }
            }
        }
    }
}
