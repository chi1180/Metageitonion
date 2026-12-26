use gtk4 as gtk;
use std::cell::RefCell;
use std::sync::OnceLock;

use crate::game::{Move, Position, Square};
use gtk::graphene;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{Snapshot, gdk, glib, gsk};

use super::piece_draw::{board_colors, color_from_hex, draw_piece, square_rect};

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

    fn geometry(&self) -> (f32, f32, f32) {
        let w = self.width() as f32;
        let h = self.height() as f32;
        let size = w.min(h).max(1.0);
        let cell = size / 9.0;
        let ox = (w - cell * 9.0) / 2.0;
        let oy = (h - cell * 9.0) / 2.0;
        (ox, oy, cell)
    }

    fn square_at(&self, x: f64, y: f64) -> Option<(u8, u8)> {
        let (ox, oy, cell) = self.geometry();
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
            obj.set_hexpand(false);
            obj.set_vexpand(false);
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
            (300, 540, -1, -1)
        }

        fn snapshot(&self, snapshot: &Snapshot) {
            let obj = self.obj();
            let (ox, oy, cell) = obj.geometry();
            let state = self.state.borrow();
            let (board_bg, line_color, star_color) = board_colors(&state.board_theme);
            let board_rect = graphene::Rect::new(ox, oy, cell * 9.0, cell * 9.0);
            snapshot.append_color(&board_bg, &board_rect);

            if state.last_move.is_some() {
                let highlight = color_from_hex("rgba(255, 214, 0, 0.35)");
                if let Some(mv) = state.last_move {
                    for (file, rank) in square_pair(mv) {
                        let rect = square_rect(file, rank, ox, oy, cell, state.flipped);
                        snapshot.append_color(&highlight, &rect);
                    }
                }
            }
            if let Some(sel) = state.selected {
                let highlight = color_from_hex("rgba(28, 113, 216, 0.28)");
                let rect = square_rect(sel.file(), sel.rank(), ox, oy, cell, state.flipped);
                snapshot.append_color(&highlight, &rect);
            }

            let line_w = 1.2;
            let builder = gsk::PathBuilder::new();
            for i in 0..=9 {
                let t = i as f32 * cell;
                builder.move_to(ox + t, oy);
                builder.line_to(ox + t, oy + cell * 9.0);
                builder.move_to(ox, oy + t);
                builder.line_to(ox + cell * 9.0, oy + t);
            }
            let path = builder.to_path();
            snapshot.append_stroke(&path, &gsk::Stroke::new(line_w), &line_color);

            for &(file, rank) in &[(4u8, 4u8), (4, 7), (7, 4), (7, 7)] {
                let rect = square_rect(file, rank, ox, oy, cell, state.flipped);
                let star = graphene::Rect::new(
                    rect.x() + cell / 2.0 - 3.0,
                    rect.y() + cell / 2.0 - 3.0,
                    6.0,
                    6.0,
                );
                snapshot.append_color(&star_color, &star);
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

fn square_pair(mv: Move) -> Vec<(u8, u8)> {
    match mv {
        Move::Normal { from, to, .. } => {
            vec![(from.file(), from.rank()), (to.file(), to.rank())]
        }
        Move::Drop { to, .. } => vec![(to.file(), to.rank())],
    }
}
