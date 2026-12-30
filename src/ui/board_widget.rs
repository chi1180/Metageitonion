use gtk4 as gtk;
use std::cell::RefCell;
use std::sync::OnceLock;

use crate::game::{Color, Move, Position, Square};
use gtk::graphene;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{Snapshot, gdk, glib, gsk};

use super::piece_draw::{
    board_palette, color_from_hex, draw_piece, draw_text_centered, fill_rounded_gradient,
    rounded_rect_path, square_rect, stroke_rounded,
};

#[derive(Default)]
pub(crate) struct BoardState {
    position: Option<Position>,
    white_at_bottom: bool,
    selected: Option<Square>,
    last_move: Option<Move>,
    check: Option<Square>,
    drag_piece: Option<PieceGhost>,
    interactive: bool,
    board_theme: String,
    piece_theme: String,
}

/// A piece being dragged: what to draw and where the pointer is (widget coords).
#[derive(Clone)]
pub(crate) struct PieceGhost {
    kind: crate::game::PieceKind,
    color: crate::game::Color,
    from: Option<crate::game::Square>,
    x: f32,
    y: f32,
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

    pub fn set_white_at_bottom(&self, white_at_bottom: bool) {
        self.imp().state.borrow_mut().white_at_bottom = white_at_bottom;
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

    pub fn set_check(&self, check: Option<Square>) {
        self.imp().state.borrow_mut().check = check;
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
        let white_at_bottom = self.imp().state.borrow().white_at_bottom;
        let (file, rank) = if white_at_bottom {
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
            {
                drag.connect_drag_begin(glib::clone!(
                    #[weak(rename_to = widget)]
                    obj,
                    move |gesture, start_x, start_y| {
                        let _ = gesture;
                        if !widget.imp().state.borrow().interactive {
                            return;
                        }
                        let Some((file, rank)) = widget.square_at(start_x, start_y) else {
                            return;
                        };
                        let position = widget.imp().state.borrow().position.clone();
                        let piece = position.as_ref().and_then(|p| {
                            let sq = Square::new(file, rank)?;
                            p.piece_at(sq)
                        });
                        let Some(piece) = piece else {
                            return;
                        };
                        let mut st = widget.imp().state.borrow_mut();
                        st.drag_piece = Some(PieceGhost {
                            kind: piece.kind,
                            color: piece.color,
                            from: Square::new(file, rank),
                            x: start_x as f32,
                            y: start_y as f32,
                        });
                        drop(st);
                        widget.queue_draw();
                    }
                ));
                let weak = obj.downgrade();
                drag.connect_drag_update(glib::clone!(move |_gesture, off_x, off_y| {
                    let Some(widget) = weak.upgrade() else {
                        return;
                    };
                    let Some((start_x, start_y)) = _gesture.start_point() else {
                        return;
                    };
                    let mut st = widget.imp().state.borrow_mut();
                    if let Some(ghost) = st.drag_piece.as_mut() {
                        ghost.x = (start_x + off_x) as f32;
                        ghost.y = (start_y + off_y) as f32;
                    }
                    drop(st);
                    widget.queue_draw();
                }));
            }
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
                    widget.imp().state.borrow_mut().drag_piece = None;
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
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            match orientation {
                gtk::Orientation::Horizontal => (180, 560, -1, -1),
                gtk::Orientation::Vertical => (180, 320, -1, -1),
                _ => (180, 320, -1, -1),
            }
        }

        fn snapshot(&self, snapshot: &Snapshot) {
            let obj = self.obj();
            let (ox, oy, cell, pad) = obj.geometry();
            let state = self.state.borrow();
            let palette = board_palette(&state.board_theme);
            let board_size = cell * 9.0;
            let frame = (cell * 0.13).clamp(4.0, 8.5);
            let outer_radius = (cell * 0.18).clamp(8.0, 20.0);
            let inner_radius = (outer_radius - frame).max(4.0);

            let frame_rect = graphene::Rect::new(
                ox - frame,
                oy - frame,
                board_size + frame * 2.0,
                board_size + frame * 2.0,
            );
            for (spread, color) in [
                (9.0, "rgba(15, 8, 2, 0.04)"),
                (6.0, "rgba(15, 8, 2, 0.06)"),
                (3.5, "rgba(15, 8, 2, 0.08)"),
            ] {
                let shadow_rect = graphene::Rect::new(
                    frame_rect.x() - spread,
                    frame_rect.y() - spread + 4.0,
                    frame_rect.width() + spread * 2.0,
                    frame_rect.height() + spread * 2.0,
                );
                let path = rounded_rect_path(&shadow_rect, outer_radius + spread);
                snapshot.append_fill(&path, gsk::FillRule::Winding, &color_from_hex(color));
            }
            fill_rounded_gradient(
                snapshot,
                &frame_rect,
                outer_radius,
                &palette.frame_top,
                &palette.frame_bottom,
            );
            stroke_rounded(
                snapshot,
                &frame_rect,
                outer_radius,
                1.2,
                &palette.frame_border,
            );
            let bevel_rect = graphene::Rect::new(
                frame_rect.x() + 1.4,
                frame_rect.y() + 1.4,
                frame_rect.width() - 2.8,
                frame_rect.height() - 2.8,
            );
            stroke_rounded(
                snapshot,
                &bevel_rect,
                (outer_radius - 1.4).max(1.0),
                0.9,
                &palette.frame_highlight,
            );

            let board_rect = graphene::Rect::new(ox, oy, board_size, board_size);
            let board_clip = gsk::RoundedRect::from_rect(board_rect, inner_radius);
            snapshot.push_rounded_clip(&board_clip);

            snapshot.append_linear_gradient(
                &board_rect,
                &graphene::Point::new(ox, oy),
                &graphene::Point::new(ox + board_size, oy + board_size),
                &[
                    gsk::ColorStop::new(0.0, palette.board_top),
                    gsk::ColorStop::new(1.0, palette.board_bottom),
                ],
            );

            // Soft curved wood-grain lines give the board a crafted look.
            let grain_builder = gsk::PathBuilder::new();
            for i in 0..14 {
                let t = (i as f32 + 0.5) / 14.0;
                let y = oy + board_size * t;
                let a = (i as f32 * 1.7).sin() * cell * 0.10;
                let b = (i as f32 * 2.3).cos() * cell * 0.10;
                grain_builder.move_to(ox, y);
                grain_builder.cubic_to(
                    ox + board_size * 0.33,
                    y + a,
                    ox + board_size * 0.66,
                    y + b,
                    ox + board_size,
                    y,
                );
            }
            let grain_path = grain_builder.to_path();
            snapshot.append_stroke(
                &grain_path,
                &gsk::Stroke::new((cell * 0.018).clamp(0.8, 1.6)),
                &palette.grain,
            );
            snapshot.append_linear_gradient(
                &board_rect,
                &graphene::Point::new(ox, oy),
                &graphene::Point::new(ox + board_size, oy + board_size),
                &[
                    gsk::ColorStop::new(0.0, color_from_hex("rgba(255, 255, 250, 0.10)")),
                    gsk::ColorStop::new(0.45, color_from_hex("rgba(255, 255, 250, 0.0)")),
                    gsk::ColorStop::new(1.0, color_from_hex("rgba(50, 26, 4, 0.07)")),
                ],
            );

            let highlight_rect = |file: u8, rank: u8| {
                let rect = square_rect(file, rank, ox, oy, cell, state.white_at_bottom);
                let inset = cell * 0.05;
                graphene::Rect::new(
                    rect.x() + inset,
                    rect.y() + inset,
                    rect.width() - inset * 2.0,
                    rect.height() - inset * 2.0,
                )
            };
            if let Some(mv) = state.last_move {
                for (file, rank) in square_pair(mv) {
                    let rect = highlight_rect(file, rank);
                    let path = rounded_rect_path(&rect, cell * 0.10);
                    snapshot.append_fill(&path, gsk::FillRule::Winding, &palette.last_move_fill);
                    snapshot.append_stroke(
                        &path,
                        &gsk::Stroke::new(1.2),
                        &palette.last_move_stroke,
                    );
                }
            }
            if let Some(check) = state.check {
                let rect = highlight_rect(check.file(), check.rank());
                let path = rounded_rect_path(&rect, cell * 0.10);
                snapshot.append_fill(&path, gsk::FillRule::Winding, &palette.check_fill);
                snapshot.append_stroke(&path, &gsk::Stroke::new(1.6), &palette.check_stroke);
            }
            if let Some(sel) = state.selected {
                let rect = highlight_rect(sel.file(), sel.rank());
                let path = rounded_rect_path(&rect, cell * 0.10);
                snapshot.append_fill(&path, gsk::FillRule::Winding, &palette.selected_fill);
                snapshot.append_stroke(&path, &gsk::Stroke::new(2.2), &palette.selected_stroke);
            }

            let line_w = (cell * 0.018).clamp(1.0, 1.6);
            let builder = gsk::PathBuilder::new();
            for i in 0..=9 {
                let t = i as f32 * cell;
                builder.move_to(ox + t, oy);
                builder.line_to(ox + t, oy + board_size);
                builder.move_to(ox, oy + t);
                builder.line_to(ox + board_size, oy + t);
            }
            let path = builder.to_path();
            snapshot.append_stroke(&path, &gsk::Stroke::new(line_w), &palette.line);
            stroke_rounded(
                snapshot,
                &board_rect,
                inner_radius,
                line_w * 1.35,
                &palette.line,
            );

            // Star dots sit on grid intersections.
            let dot = (cell * 0.050).clamp(2.0, 3.8);
            let star_builder = gsk::PathBuilder::new();
            for &(cx, cy) in &[(3.0f32, 3.0f32), (3.0, 6.0), (6.0, 3.0), (6.0, 6.0)] {
                star_builder.add_circle(&graphene::Point::new(ox + cx * cell, oy + cy * cell), dot);
            }
            let star_path = star_builder.to_path();
            snapshot.append_fill(&star_path, gsk::FillRule::Winding, &palette.star);
            snapshot.pop();

            // Coordinate labels: files along the top, ranks along the right.
            let label_px = (cell * 0.27).clamp(10.0, 15.0);
            let top_y = (oy - pad * 0.55).max(label_px * 0.65);
            let right_x = ox + board_size + pad * 0.55;
            for col in 0..9u8 {
                let file = if state.white_at_bottom {
                    col + 1
                } else {
                    9 - col
                };
                draw_text_centered(
                    snapshot,
                    &*obj,
                    graphene::Point::new(ox + (col as f32 + 0.5) * cell, top_y),
                    &file.to_string(),
                    label_px,
                    &palette.coordinate,
                    true,
                );
            }
            for row in 0..9u8 {
                let rank = if state.white_at_bottom {
                    9 - row
                } else {
                    row + 1
                };
                draw_text_centered(
                    snapshot,
                    &*obj,
                    graphene::Point::new(right_x, oy + (row as f32 + 0.5) * cell),
                    rank_kanji(rank),
                    label_px,
                    &palette.coordinate,
                    true,
                );
            }

            if let Some(position) = &state.position {
                let bottom_color = if state.white_at_bottom {
                    Color::White
                } else {
                    Color::Black
                };
                for rank in 1..=9u8 {
                    for file in 1..=9u8 {
                        let Some(sq) = Square::new(file, rank) else {
                            continue;
                        };
                        let Some(piece) = position.piece_at(sq) else {
                            continue;
                        };
                        if state
                            .drag_piece
                            .as_ref()
                            .is_some_and(|ghost| ghost.from == Some(sq))
                        {
                            continue;
                        }
                        let rect = square_rect(file, rank, ox, oy, cell, state.white_at_bottom);
                        let selected = state.selected == Some(sq);
                        draw_piece(
                            snapshot,
                            &*obj,
                            rect,
                            piece.kind,
                            &state.piece_theme,
                            selected,
                            piece.color != bottom_color,
                            &palette,
                        );
                    }
                }
                if let Some(ghost) = &state.drag_piece {
                    let rect =
                        graphene::Rect::new(ghost.x - cell / 2.0, ghost.y - cell / 2.0, cell, cell);
                    draw_piece(
                        snapshot,
                        &*obj,
                        rect,
                        ghost.kind,
                        &state.piece_theme,
                        false,
                        ghost.color != bottom_color,
                        &palette,
                    );
                }
            }
        }
    }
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
