use gtk4 as gtk;
use std::cell::RefCell;
use std::sync::OnceLock;

use crate::game::{Move, Position, Square};
use gtk::graphene;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{Snapshot, gdk, glib, gsk};

use super::piece_draw::{
    board_colors, board_frame_color, color_from_hex, draw_piece, draw_text_centered, square_rect,
};

#[derive(Default)]
pub(crate) struct BoardState {
    position: Option<Position>,
    flipped: bool,
    selected: Option<Square>,
    last_move: Option<Move>,
    interactive: bool,
    board_theme: String,
    piece_theme: String,
}

glib::wrapper! {
    pub struct BoardWidget(ObjectSubclass<imp::BoardWidget>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for BoardWidget {
    fn default() -> Self {
        glib::Object::new()
    }
}

impl BoardWidget {
    pub fn set_position(&self, position: Option<&Position>) {
        self.imp().state.borrow_mut().position = position.cloned();
        self.queue_draw();
    }

    pub fn set_flipped(&self, flipped: bool) {
        self.imp().state.borrow_mut().flipped = flipped;
        self.queue_draw();
    }

    pub fn set_selected(&self, selected: Option<Square>) {
        self.imp().state.borrow_mut().selected = selected;
        self.queue_draw();
    }

    pub fn set_last_move(&self, last_move: Option<Move>) {
        self.imp().state.borrow_mut().last_move = last_move;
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

    pub fn connect_square_clicked<F: Fn(&Self, u8, u8) + 'static>(
        &self,
        f: F,
    ) -> glib::SignalHandlerId {
        self.connect_local("square-clicked", false, move |values| {
            let obj = values[0].get::<BoardWidget>().unwrap_or_default();
            let file = values[1].get::<i32>().unwrap_or(0).clamp(1, 9) as u8;
            let rank = values[2].get::<i32>().unwrap_or(0).clamp(1, 9) as u8;
            f(&obj, file, rank);
            None
        })
    }

    pub fn connect_move_dragged<F: Fn(&Self, u8, u8, u8, u8) + 'static>(
        &self,
        f: F,
    ) -> glib::SignalHandlerId {
        self.connect_local("move-dragged", false, move |values| {
            let obj = values[0].get::<BoardWidget>().unwrap_or_default();
            let n = |i: usize| values[i].get::<i32>().unwrap_or(0).clamp(1, 9) as u8;
            f(&obj, n(1), n(2), n(3), n(4));
            None
        })
    }

    fn geometry(&self) -> (f32, f32, f32, f32) {
        let w = self.width() as f32;
        let h = self.height() as f32;
        let side = w.min(h).max(1.0);
        let pad = (side * 0.065).clamp(16.0, 40.0);
        let board = (side - pad * 2.0).max(1.0);
        let cell = board / 9.0;
        let ox = (w - board) / 2.0;
        let oy = (h - board) / 2.0;
        (ox, oy, cell, pad)
    }

    fn square_at(&self, x: f64, y: f64) -> Option<(u8, u8)> {
        let (ox, oy, cell, _) = self.geometry();
        let fx = (x as f32 - ox) / cell;
        let fy = (y as f32 - oy) / cell;
        if !(0.0..9.0).contains(&fx) || !(0.0..9.0).contains(&fy) {
            return None;
        }
        let col = fx.floor() as u8;
        let row = fy.floor() as u8;
        let flipped = self.imp().state.borrow().flipped;
        let (file, rank) = if flipped {
            (col + 1, 9 - row)
        } else {
            (9 - col, row + 1)
        };
        Some((file, rank))
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct BoardWidget {
        pub(crate) state: RefCell<BoardState>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for BoardWidget {
        const NAME: &'static str = "BoardWidget";
        type Type = super::BoardWidget;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for BoardWidget {
        fn signals() -> &'static [glib::subclass::Signal] {
            static SIGNALS: OnceLock<Vec<glib::subclass::Signal>> = OnceLock::new();
            SIGNALS
                .get_or_init(|| {
                    vec![
                        glib::subclass::Signal::builder("square-clicked")
                            .param_types([i32::static_type(), i32::static_type()])
                            .build(),
                        glib::subclass::Signal::builder("move-dragged")
                            .param_types([
                                i32::static_type(),
                                i32::static_type(),
                                i32::static_type(),
                                i32::static_type(),
                            ])
                            .build(),
                    ]
                })
                .as_slice()
        }

        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.set_hexpand(true);
            obj.set_vexpand(true);
            let drag = gtk::GestureDrag::new();
            drag.set_button(gdk::BUTTON_PRIMARY);
            drag.connect_drag_end(glib::clone!(
                #[weak(rename_to = widget)]
                obj,
                move |gesture, off_x, off_y| {
                    let Some((start_x, start_y)) = gesture.start_point() else {
                        return;
                    };
                    if !widget.imp().state.borrow().interactive {
                        return;
                    }
                    let distance = (off_x * off_x + off_y * off_y).sqrt();
                    if distance < 12.0 {
                        if let Some((file, rank)) = widget.square_at(start_x, start_y) {
                            let file_i = file as i32;
                            let rank_i = rank as i32;
                            widget.emit_by_name::<()>("square-clicked", &[&file_i, &rank_i]);
                        }
                    } else if let (Some((from_file, from_rank)), Some((to_file, to_rank))) = (
                        widget.square_at(start_x, start_y),
                        widget.square_at(start_x + off_x, start_y + off_y),
                    ) && (from_file, from_rank) != (to_file, to_rank)
                    {
                        let ff = from_file as i32;
                        let fr = from_rank as i32;
                        let tf = to_file as i32;
                        let tr = to_rank as i32;
                        widget.emit_by_name::<()>("move-dragged", &[&ff, &fr, &tf, &tr]);
                    }
                }
            ));
            obj.add_controller(drag);
        }
    }

    impl WidgetImpl for BoardWidget {
        fn measure(&self, _orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            (180, 560, -1, -1)
        }

        fn snapshot(&self, snapshot: &Snapshot) {
            let obj = self.obj();
            let (ox, oy, cell, pad) = obj.geometry();
            let state = self.state.borrow();
            let (board_bg, line_color, star_color) = board_colors(&state.board_theme);
            let frame_color = board_frame_color(&state.board_theme);
            let board_size = cell * 9.0;
            let frame = (cell * 0.13).clamp(3.0, 7.0);

            let shadow = graphene::Rect::new(
                ox - frame + 5.0,
                oy - frame + 7.0,
                board_size + frame * 2.0,
                board_size + frame * 2.0,
            );
            snapshot.append_color(&color_from_hex("rgba(0, 0, 0, 0.20)"), &shadow);
            let frame_rect = graphene::Rect::new(
                ox - frame,
                oy - frame,
                board_size + frame * 2.0,
                board_size + frame * 2.0,
            );
            snapshot.append_color(&frame_color, &frame_rect);
            let board_rect = graphene::Rect::new(ox, oy, board_size, board_size);
            snapshot.append_color(&board_bg, &board_rect);

            // Subtle wood grain so the board reads as a wooden board rather than flat fill.
            let grain = color_from_hex("rgba(95, 58, 20, 0.10)");
            let grain_builder = gsk::PathBuilder::new();
            for i in 1..=18 {
                let y = oy + board_size * (i as f32 / 19.0);
                grain_builder.move_to(ox, y);
                grain_builder.line_to(ox + board_size, y);
            }
            for i in 1..=6 {
                let x = ox + board_size * (i as f32 / 7.0);
                grain_builder.move_to(x, oy);
                grain_builder.line_to(x, oy + board_size);
            }
            let grain_path = grain_builder.to_path();
            snapshot.append_stroke(&grain_path, &gsk::Stroke::new(1.0), &grain);

            if let Some(mv) = state.last_move {
                let highlight = color_from_hex("rgba(255, 214, 0, 0.34)");
                for (file, rank) in square_pair(mv) {
                    let rect = square_rect(file, rank, ox, oy, cell, state.flipped);
                    snapshot.append_color(&highlight, &rect);
                }
            }
            if let Some(sel) = state.selected {
                let highlight = color_from_hex("rgba(48, 136, 240, 0.28)");
                let rect = square_rect(sel.file(), sel.rank(), ox, oy, cell, state.flipped);
                snapshot.append_color(&highlight, &rect);
                let border = square_outline(rect);
                snapshot.append_stroke(&border, &gsk::Stroke::new(2.4), &color_from_hex("#1c71d8"));
            }

            let line_w = (cell * 0.022).clamp(1.1, 1.8);
            let builder = gsk::PathBuilder::new();
            for i in 0..=9 {
                let t = i as f32 * cell;
                builder.move_to(ox + t, oy);
                builder.line_to(ox + t, oy + board_size);
                builder.move_to(ox, oy + t);
                builder.line_to(ox + board_size, oy + t);
            }
            let path = builder.to_path();
            snapshot.append_stroke(&path, &gsk::Stroke::new(line_w), &line_color);

            // Star dots sit on grid intersections.
            let dot = (cell * 0.055).clamp(2.4, 4.0);
            let star_builder = gsk::PathBuilder::new();
            for &(cx, cy) in &[(3.0f32, 3.0f32), (3.0, 6.0), (6.0, 3.0), (6.0, 6.0)] {
                star_builder.add_circle(&graphene::Point::new(ox + cx * cell, oy + cy * cell), dot);
            }
            let star_path = star_builder.to_path();
            snapshot.append_fill(&star_path, gsk::FillRule::Winding, &star_color);

            // Coordinate labels: files along the top, ranks along the right.
            let label_px = (cell * 0.28).clamp(10.0, 16.0);
            let top_y = (oy - pad * 0.55).max(label_px * 0.65);
            let right_x = ox + board_size + pad * 0.55;
            for col in 0..9u8 {
                let file = if state.flipped { col + 1 } else { 9 - col };
                draw_text_centered(
                    snapshot,
                    &*obj,
                    graphene::Point::new(ox + (col as f32 + 0.5) * cell, top_y),
                    &file.to_string(),
                    label_px,
                    &line_color,
                    true,
                );
            }
            for row in 0..9u8 {
                let rank = if state.flipped { 9 - row } else { row + 1 };
                draw_text_centered(
                    snapshot,
                    &*obj,
                    graphene::Point::new(right_x, oy + (row as f32 + 0.5) * cell),
                    rank_kanji(rank),
                    label_px,
                    &line_color,
                    true,
                );
            }

            if let Some(position) = &state.position {
                for rank in 1..=9u8 {
                    for file in 1..=9u8 {
                        let Some(sq) = Square::new(file, rank) else {
                            continue;
                        };
                        let Some(piece) = position.piece_at(sq) else {
                            continue;
                        };
                        let rect = square_rect(file, rank, ox, oy, cell, state.flipped);
                        let selected = state.selected == Some(sq);
                        draw_piece(
                            snapshot,
                            &*obj,
                            rect,
                            piece.kind,
                            piece.color,
                            &state.piece_theme,
                            selected,
                        );
                    }
                }
            }
        }
    }
}

fn square_outline(rect: graphene::Rect) -> gsk::Path {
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

fn rank_kanji(rank: u8) -> &'static str {
    match rank {
        1 => "一",
        2 => "二",
        3 => "三",
        4 => "四",
        5 => "五",
        6 => "六",
        7 => "七",
        8 => "八",
        _ => "九",
    }
}

fn square_pair(mv: Move) -> Vec<(u8, u8)> {
    match mv {
        Move::Normal { from, to, .. } => {
            vec![(from.file(), from.rank()), (to.file(), to.rank())]
        }
        Move::Drop { to, .. } => vec![(to.file(), to.rank())],
    }
}
